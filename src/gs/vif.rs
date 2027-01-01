//! VIF command stream decoder: uploads vector unit code/data and starts micro-programs; VIF1 also forwards direct packets to the GIF.
use super::gif::Port;
use crate::core::hash::hash_bytes;
use crate::core::stop::env_on;
use crate::ee::vu::{VuCore, VuUnit};
use crate::jit::vu_jit::VuJit;
use crate::stop;
use crate::core::simd::*;
use std::collections::BTreeMap;
/// Packets VU1 sends to the GS.
pub struct Path1 { pub port: Port, pub watch: bool, exact: bool, fine: Vec<u8>, vertices: u64, refined: u64, kicks: u64, sent: u64 } // `watch`: keep a fingerprint of every packet
pub struct Vif {
    pub vu: Box<VuUnit>, out: Option<*mut Path1>,
    unit: i32, code: *mut u8, data: *mut u8, code_mask: u32, quad_mask: u32,
    base: u32, ofst: u32, tops: u32, itops: u32, mode: u32, mask: u32, row: [u32; 4], col: [u32; 4], dbf: bool, cl: u32, wl: u32,
    q: Vec<u8>, direct: usize,                   // `direct`: bytes of a direct packet still to come
    count: [u64; 128], starts: u64, entry: BTreeMap<u32, u64>,
}
unsafe impl Send for Vif {} // belongs to one thread at a time; the EE waits for it before it touches VU1
fn word(p: &[u8], i: usize) -> u32 { u32::from_le_bytes(p[i * 4..i * 4 + 4].try_into().unwrap()) }
impl Vif {
    pub fn new(unit: i32, port: Option<Port>, code: *mut u8, data: *mut u8, native: bool) -> Box<Vif> {
        let mut vu = Box::new(VuUnit::new(unit, code, data)); if native { vu.jit = Some(VuJit::new(&vu)); }
        let out = port.map(|port| Box::into_raw(Box::new(Path1 { port, watch: false, exact: native && !env_on("PS2RT_WOBBLE"), fine: vec![], vertices: 0, refined: 0, kicks: 0, sent: 0 })));
        if let Some(o) = out { vu.kick = Some(Box::new(move |u, quad| unsafe { (*o).send(u, quad) })); }
        Box::new(Vif { vu, out, unit, code, data, code_mask: if unit != 0 { 0x3fff } else { 0xfff }, quad_mask: if unit != 0 { 0x3ff } else { 0xff }, base: 0, ofst: 0, tops: 0, itops: 0, mode: 0, mask: 0, row: [0; 4], col: [0; 4], dbf: false, cl: 1, wl: 1, q: vec![], direct: 0, count: [0; 128], starts: 0, entry: BTreeMap::new() })
    }
    pub fn out(&mut self) -> &mut Path1 { match self.out { Some(o) => unsafe { &mut *o }, None => stop!("direct packet sent through VIF0") } }
    pub fn hash(&self, h: u64) -> u64 { self.vu.hash(h ^ self.out.map_or(0, |o| unsafe { (*o).sent })) }
    /// VCALLMS, on the registers shared with the EE core.
    pub fn call(&mut self, regs: *mut VuCore, pc: u32) { self.vu.run_on(regs, pc, self.itops); }
    /// Bytes following a command.
    fn need(&self, c: u32) -> usize {
        let (cmd, num, imm) = (c >> 24 & 0x7f, c >> 16 & 0xff, c & 0xffff); let n = if num != 0 { num } else { 256 };
        4 * match cmd {
            0x60.. => { let (vn, vl) = (cmd >> 2 & 3, cmd & 3); let bits = if vn == 3 && vl == 3 { 16 } else { (32 >> vl) * (vn + 1) }; let n = if self.wl > self.cl { self.cl * (n / self.wl) + (n % self.wl).min(self.cl) } else { n }; (bits as usize * n as usize).div_ceil(32) }
            0x20 => 1, 0x30 | 0x31 => 4, 0x4a => n as usize * 2, 0x50 | 0x51 => if imm != 0 { imm as usize * 4 } else { 65536 * 4 }, _ => 0,
        }
    }
    fn run(&mut self, w: &[u8], regs: *mut VuCore) {
        let c = word(w, 0); let cmd = c >> 24 & 0x7f; self.count[cmd as usize] += 1;
        match cmd {
            0x00 | 0x06 | 0x07 | 0x10 | 0x11 | 0x13 => {} // units run to completion, so flushes have nothing to wait for
            0x02 => { self.ofst = c & 0x3ff; self.dbf = false; self.tops = self.base; }
            0x03 => self.base = c & 0x3ff, 0x04 => self.itops = c & 0x3ff, 0x05 => self.mode = c & 3, 0x20 => self.mask = word(w, 1),
            0x30 => self.row = std::array::from_fn(|i| word(w, i + 1)), 0x31 => self.col = std::array::from_fn(|i| word(w, i + 1)),
            0x4a => { self.vu.loads += 1; let at = (c & 0xffff) * 8; for (i, d) in w[4..].chunks_exact(4).enumerate() { unsafe { self.code.add(((at + i as u32 * 4) & self.code_mask) as usize).cast::<[u8; 4]>().write(d.try_into().unwrap()); } } }
            0x01 => { self.cl = c & 0xff; self.wl = c >> 8 & 0xff; if self.wl == 0 { self.wl = 256; } }
            0x14 | 0x15 => { *self.entry.entry(c & 0xffff).or_default() += 1; self.start(Some((c & 0xffff) * 8), regs); }
            0x17 => self.start(None, regs),
            0x50 | 0x51 => self.out().port.feed(1, &w[4..]),
            0x60.. => self.unpack(w),
            _ => stop!("invalid VIF command {c:08x}"),
        }
    }
    /// Data for the GS that is still on its way: passes on what is here instead of gathering it.
    fn stream(&mut self, w: &[u8]) -> bool {
        let c = word(w, 0); let cmd = c >> 24 & 0x7f; if self.unit == 0 || cmd | 1 != 0x51 || (w.len() - 4) % 16 != 0 { return false; }
        self.count[cmd as usize] += 1; self.out().port.feed(1, &w[4..]); self.direct = self.need(c) - (w.len() - 4); true
    }
    /// `regs`: the registers VU0 shares with the EE core; unused by VIF1.
    pub fn feed(&mut self, mut p: &[u8], regs: *mut VuCore) {
        if self.direct != 0 { let n = self.direct.min(p.len()); self.out().port.feed(1, &p[..n]); self.direct -= n; p = &p[n..]; if p.is_empty() { return; } }
        let mut held = std::mem::take(&mut self.q); let whole = held.is_empty(); if !whole { held.extend_from_slice(p); } // commands that arrived whole run straight from the source
        let all: &[u8] = if whole { p } else { &held }; let mut at = 0;
        while at < all.len() { let k = self.need(word(&all[at..], 0)) + 4; if at + k > all.len() { if self.stream(&all[at..]) { at = all.len(); } break; } self.run(&all[at..at + k], regs); at += k; }
        if whole { held.extend_from_slice(&p[at..]); } else { held.drain(..at); } self.q = held;
    }
    pub fn report(&self) {
        let u = self.unit; let mut kicks = 0; if let Some(o) = self.out { let o = unsafe { &*o }; kicks = o.kicks; if o.vertices != 0 { eprintln!("[vu1] vertices={}, with their exact position={:.1}%", o.vertices, 100.0 * o.refined as f64 / o.vertices as f64); } }
        eprintln!("[vif{u}] commands:{}", self.count.iter().enumerate().filter(|c| *c.1 != 0).map(|(i, n)| format!(" {i:02x}={n}")).collect::<String>());
        eprintln!("[vu{u}] instructions={} packets-to-GS={kicks}\n[vif{u}] micro-program starts={} entries:{}", self.vu.pairs, self.starts, self.entry.iter().map(|(k, n)| format!(" {k:x}={n}")).collect::<String>());
        if let Some(j) = &self.vu.jit { j.report(u); }
    }
    fn start(&mut self, pc: Option<u32>, regs: *mut VuCore) {
        self.starts += 1; let (top, itop) = (self.tops, self.itops); let pc = pc.unwrap_or(self.vu.pc());
        if self.unit == 0 { self.vu.run_on(regs, pc, itop); return; }
        self.tops = if self.dbf { self.base } else { (self.base + self.ofst) & 0x3ff }; self.dbf = !self.dbf; self.vu.run(pc, top, itop); // swaps the halves of the double buffer
    }
    fn unpack(&mut self, w: &[u8]) {
        let c = word(w, 0); let cmd = c >> 24 & 0x7f; let (vn, vl) = ((cmd >> 2 & 3) as usize, cmd & 3); let num = if c >> 16 & 0xff != 0 { c >> 16 & 0xff } else { 256 };
        let (usn, masked) = (c >> 14 & 1 != 0, cmd & 0x10 != 0); let mut addr = (c & 0x3ff) + if c & 0x8000 != 0 { self.tops } else { 0 }; let p = &w[4..]; let size = 4usize >> vl; let mut cycle = 0; let (cl, wl) = (self.cl, self.wl);
        if !masked && self.mode == 0 && cl >= wl && vn == 3 && vl < 3 { // four components, stored as they come
            for q in p.chunks_exact(4 * size).take(num as usize) { unsafe {
                let q = q.as_ptr(); let x = match (vl, usn) { (0, _) => _mm_loadu_si128(q.cast()), (1, true) => wide_u16(_mm_loadl_epi64(q.cast())), (1, false) => wide_i16(_mm_loadl_epi64(q.cast())), (_, true) => wide_u8(_mm_loadu_si32(q)), _ => wide_i8(_mm_loadu_si32(q)) };
                _mm_storeu_si128(self.data.add((addr & self.quad_mask) as usize * 16).cast(), x); addr += 1; cycle += 1; if cycle == wl { addr += cl - wl; cycle = 0; }
            } }
            return;
        }
        if !masked && self.mode < 2 && cl >= wl && vn >= 2 && vl < 3 { // three or four components, with an offset
            let step = (vn + 1) * size; let mut at = 0; let row = unsafe { if self.mode == 1 { _mm_loadu_si128(self.row.as_ptr().cast()) } else { _mm_setzero_si128() } };
            for _ in 0..num { unsafe {
                let mut own = [0u8; 16]; let q = if at + 16 <= p.len() { p.as_ptr().add(at) } else { let n = p.len() - at; own[..n].copy_from_slice(&p[at..]); own.as_ptr() }; at += step;
                let x = match (vl, usn) { (0, _) => _mm_loadu_si128(q.cast()), (1, true) => wide_u16(_mm_loadl_epi64(q.cast())), (1, false) => wide_i16(_mm_loadl_epi64(q.cast())), (_, true) => wide_u8(_mm_loadu_si32(q)), _ => wide_i8(_mm_loadu_si32(q)) };
                let x = if vn == 2 { without_last(x) } else { x };
                _mm_storeu_si128(self.data.add((addr & self.quad_mask) as usize * 16).cast(), _mm_add_epi32(x, row)); addr += 1; cycle += 1; if cycle == wl { addr += cl - wl; cycle = 0; }
            } }
            return;
        }
        let item = |at: usize| match vl { 0 => u32::from_le_bytes(p[at..at + 4].try_into().unwrap()), 1 => { let v = u16::from_le_bytes([p[at], p[at + 1]]); if usn { v as u32 } else { v as i16 as u32 } } _ => if usn { p[at] as u32 } else { p[at] as i8 as u32 } };
        let mut at = 0;
        for _ in 0..num {
            let mut v = [0u32; 4];
            if wl <= cl || cycle < cl {
                if vn == 3 && vl == 3 { let x = u16::from_le_bytes([p[at], p[at + 1]]) as u32; at += 2; v = [(x & 31) << 3, (x >> 5 & 31) << 3, (x >> 10 & 31) << 3, (x >> 15) << 7]; }
                else { match vn { 0 => v = [item(at); 4], 1 => { let (a, b) = (item(at), item(at + size)); v = [a, b, a, b]; } _ => for k in 0..=vn { v[k] = item(at + k * size); } } at += size * (vn + 1); }
            }
            let line = cycle.min(3) as usize; let dst = unsafe { &mut *self.data.add((addr & self.quad_mask) as usize * 16).cast::<[u32; 4]>() };
            for k in 0..4 {
                dst[k] = match if masked { self.mask >> (line * 8 + k * 2) & 3 } else { 0 } {
                    0 => match self.mode { 1 => v[k].wrapping_add(self.row[k]), 2 => { self.row[k] = self.row[k].wrapping_add(v[k]); self.row[k] } _ => v[k] },
                    1 => self.row[k], 2 => self.col[line], _ => continue,
                };
            }
            addr += 1; cycle += 1; if cycle == wl { if cl >= wl { addr += cl - wl; } cycle = 0; }
        }
    }
}
impl Drop for Vif { fn drop(&mut self) { self.vu.kick = None; if let Some(o) = self.out.take() { unsafe { drop(Box::from_raw(o)); } } } }
impl Path1 {
    pub fn kicks(&self) -> u64 { self.kicks }
    /// Gathers a packet and adds, in bits the console ignores, how far each vertex was from its rounded position.
    fn refine(&mut self, u: &VuUnit, quad: u32, count: u32, regs: u32, names: u64) {
        let data = unsafe { std::slice::from_raw_parts(u.v.data, 0x4000) }; self.fine.clear(); let mut done = 0;
        while done <= count { let at = (quad + done) & 0x3ff; let run = (count + 1 - done).min(0x400 - at); self.fine.extend_from_slice(&data[at as usize * 16..(at + run) as usize * 16]); done += run; }
        for r in 0..regs { if !matches!(names >> (r * 4) & 15, 4 | 5) { continue; } for i in (r..count).step_by(regs as usize) {
            let p = &mut self.fine[(i as usize + 1) * 16..][..8]; let e = &u.exact_mem[((quad + 1 + i) & 0x3ff) as usize].w; self.vertices += 1;
            unsafe { // the fine position counts if it rounds to the one the game sends
                let (w, x) = (_mm_loadl_epi64(p.as_ptr().cast()), _mm_castsi128_ps(_mm_loadl_epi64(e.as_ptr().cast()))); let t = _mm_cvttps_epi32(x); let low = _mm_set1_epi32(0xffff);
                let ok = _mm_and_si128(_mm_and_si128(_mm_cmpeq_epi32(t, w), _mm_cmpeq_epi32(_mm_and_si128(w, low), w)), _mm_castps_si128(_mm_cmpge_ps(x, _mm_setzero_ps()))); let mut v = _mm_and_si128(w, low);
                if _mm_movemask_epi8(ok) as u8 == 0xff { self.refined += 1; v = _mm_or_si128(v, _mm_slli_epi32(_mm_cvttps_epi32(_mm_mul_ps(_mm_sub_ps(x, _mm_cvtepi32_ps(t)), _mm_set1_ps(65536.0))), 16)); }
                _mm_storel_epi64(p.as_mut_ptr().cast(), v);
            }
        } }
    }
    /// One GIF packet from VU1 memory, which wraps at 16 KB.
    fn send(&mut self, u: &mut VuUnit, mut quad: u32) {
        self.kicks += 1; let mut total = 0; let data = unsafe { std::slice::from_raw_parts(u.v.data, 0x4000) }; let at = |q: u32| (q & 0x3ff) as usize * 16;
        while total < 1024 {
            let tag = &data[at(quad)..][..16]; let lo = u64::from_le_bytes(tag[..8].try_into().unwrap()); let names = u64::from_le_bytes(tag[8..].try_into().unwrap());
            let (loops, regs, flg) = (lo as u32 & 0x7fff, if lo >> 60 != 0 { (lo >> 60) as u32 } else { 16 }, lo >> 58 & 3); let n = match flg { 0 => loops * regs, 1 => (loops * regs).div_ceil(2), _ => loops };
            if self.watch { for i in 0..=n { self.sent = hash_bytes(&data[at(quad + i)..][..16], self.sent); } }
            if self.exact && flg == 0 && n != 0 { self.refine(u, quad, n, regs, names); self.port.feed(3, &self.fine); quad += n + 1; total += n + 1; }
            else { let mut left = n + 1; while left > 0 { let a = quad & 0x3ff; let run = left.min(0x400 - a); self.port.feed(0, &data[a as usize * 16..(a + run) as usize * 16]); quad += run; total += run; left -= run; } }
            if lo >> 15 & 1 != 0 { return; }
        }
    }
}
