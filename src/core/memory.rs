//! Main memory, scratchpad, vector unit memories, timers and device registers as the EE sees them.
use crate::ee::ipu::Ipu;
use crate::stop;
use std::collections::HashSet;
use std::io::Write;
/// Values the machine reads and writes as plain bytes.
pub trait Plain: Copy + 'static {}
impl Plain for u8 {} impl Plain for i8 {} impl Plain for u16 {} impl Plain for i16 {} impl Plain for u32 {} impl Plain for u64 {} impl Plain for u128 {}
#[derive(Clone, Copy, Default)]
struct Timer { mode: u32, comp: u32, hold: u32, base: u64, last: u64 }
/// Zeroed memory whose address never changes: generated code and the graphics threads point into it.
pub(super) struct Block { p: *mut u8, layout: std::alloc::Layout }
impl Block {
    fn new(n: usize) -> Block { let layout = std::alloc::Layout::from_size_align(n, if n >= 1 << 21 { 1 << 21 } else { 4096 }).unwrap(); let p = unsafe { std::alloc::alloc_zeroed(layout) }; crate::sys::wide_pages(p, n); if p.is_null() { stop!("not enough memory"); } Block { p, layout } }
}
impl Drop for Block { fn drop(&mut self) { unsafe { std::alloc::dealloc(self.p, self.layout) } } }
pub struct Memory {
    ram: Block, pub(super) spr: Block, pub(super) io: Block, gs: Block,
    vu: Block, // VU0 code/data (4 KB each, mirrored to 16 KB) then VU1 code/data (16 KB each)
    timers: [Timer; 4], line_cycles: u32, pub speed: u32, pub(super) chained4: bool, seen: HashSet<u32>, pub(super) trace_ipu: bool,
    // The kernel looks for events every 256 cycles counted from `anchor`. Looks that cannot find anything are skipped:
    // `wake` is the next useful one. Whatever may create an event calls `disturb`, which brings `wake` forward.
    pub anchor: u64, pub wake: u64, pub until: *mut u64, // `until`: how far the recompiled code may go, if it is running
    pub vu_writes: [u64; 2],                     // stores by the EE into the memory of each vector unit, which may change a program
    pub vu1_access: Option<Box<dyn FnMut()>>,    // called before the EE touches VU1 memory
    pub code: CodePages,
    pub clock: *const u64,                       // EE cycle counter
    pub intc_stat: u32, pub intc_mask: u32, pub gs_csr: u64,
    pub dma_stat: u32,                           // low half: finished channels, high half: interrupt enables
    pub dma_quads: [u64; 10],
    pub ipu: *mut Ipu,                           // owned; apart, because it draws its input from this very memory
    pub dma_sink: Option<Box<dyn FnMut(u32, *const u8, usize)>>, // receives VIF0 (0), VIF1 (1) and GIF (2) data
    pub dma_done: Option<Box<dyn FnMut()>>,      // one of these transfers is complete
}
/// Pages of 16 KB that hold translated instructions. The first write to one of them is noted, so that only the pages really
/// written are compared when the game says that it has changed instructions.
pub struct CodePages { state: Vec<u8>, pub written: Vec<u16>, pub guard: *mut u64 } // guard: the translator's table for stores; 0 for a page sends the store here
const WATCHED: u8 = 1;
const WRITTEN: u8 = 2;
impl CodePages {
    pub const COUNT: usize = Memory::RAM_SIZE as usize >> 14;
    /// Main memory appears once in every 512 MB; `delta` is host minus guest address in the first of them.
    fn allow(&mut self, page: usize, host: *mut u8) { for i in 0..8u64 { let g = i << 29 | (page as u64) << 14; unsafe { self.guard.add((g >> 14) as usize).write(if host.is_null() { 0 } else { (host as u64).wrapping_sub(g) }); } } }
    pub fn watch(&mut self, page: usize) { if self.state[page] == 0 { self.state[page] = WATCHED; self.allow(page, std::ptr::null_mut()); } }
    pub fn is_written(&self, page: usize) -> bool { self.state[page] == WRITTEN }
    pub fn forget(&mut self, page: usize) { self.state[page] = 0; }
    #[cold] fn note(&mut self, page: usize, ram: *mut u8) { self.state[page] = WRITTEN; self.written.push(page as u16); self.allow(page, unsafe { ram.add(page << 14) }); }
}
static NEVER: u64 = 0;
// EE cycles per timer tick, at the speed of the console: bus clock, /16, /256; the fourth source is the h-blank, which follows the video mode
const CLOCK_DIV: [u32; 3] = [2, 32, 512];
#[cold]
fn bad(k: &str, a: u32, n: u32) -> ! { stop!("unmapped {k}{} at {a:08x}", n * 8) }
impl Default for Memory { fn default() -> Self { Self::new() } }
impl Memory {
    pub const RAM_SIZE: u32 = 32 << 20;
    pub fn new() -> Memory {
        let speed = crate::core::stop::env_number("PS2RT_SPEED").unwrap_or(2).clamp(1, 8) as u32;
        Memory {
            ram: Block::new(Self::RAM_SIZE as usize), spr: Block::new(0x4000 + 16), io: Block::new(0x10000), gs: Block::new(0x2000), vu: Block::new(0x10000 + 16),
            timers: [Timer::default(); 4], line_cycles: 18743 * speed, speed, chained4: false, seen: HashSet::new(), trace_ipu: crate::core::stop::env_on("PS2RT_TRACE_IPU"), anchor: 0, wake: 0, until: std::ptr::null_mut(), vu_writes: [0; 2], vu1_access: None, clock: &NEVER, code: CodePages { state: vec![0; CodePages::COUNT], written: vec![], guard: std::ptr::null_mut() },
            intc_stat: 0, intc_mask: 0, gs_csr: 0, dma_stat: 0, dma_quads: [0; 10], ipu: Box::into_raw(Box::new(Ipu::new())), dma_sink: None, dma_done: None,
        }
    }
    #[inline] pub fn now(&self) -> u64 { unsafe { *self.clock } }
    /// Host address of guest address `a`, null for device registers.
    #[inline(always)] pub fn ptr(&mut self, a: u32) -> *mut u8 {
        unsafe {
            if a >> 28 == 7 { return self.spr.p.add((a & 0x3fff) as usize); }
            let p = a & 0x1fffffff;
            if p < Self::RAM_SIZE { return self.ram.p.add(p as usize); }
        }
        self.vu_ptr(a)
    }
    /// To be called before writing through a pointer.
    pub fn will_write(&mut self, p: *mut u8, n: usize) {
        let o = (p as usize).wrapping_sub(self.ram.p as usize); if o >= Self::RAM_SIZE as usize || n == 0 { return; }
        for page in o >> 14..=(o + n - 1).min(Self::RAM_SIZE as usize - 1) >> 14 { if self.code.state[page] == WATCHED { self.code.note(page, self.ram.p); } }
    }
    #[cold] fn vu_ptr(&mut self, a: u32) -> *mut u8 {
        let p = a & 0x1fffffff; if p >> 16 != 0x1100 { return std::ptr::null_mut(); }
        if p & 0x8000 != 0 { if let Some(f) = &mut self.vu1_access { f(); } } // the graphics side must have caught up
        let o = p & 0xffff; unsafe { self.vu.p.add(if o < 0x8000 { o & 0x4fff } else { o } as usize) }
    }
    #[inline(always)] pub fn read<T: Plain>(&mut self, a: u32) -> T {
        let p = self.ptr(a); if !p.is_null() { return unsafe { p.cast::<T>().read_unaligned() }; }
        let mut v = [0u8; 16]; let n = size_of::<T>(); self.io_read(a, &mut v[..n]); unsafe { v.as_ptr().cast::<T>().read_unaligned() }
    }
    #[inline(always)] pub fn write<T: Plain>(&mut self, a: u32, v: T) {
        let p = self.ptr(a);
        if !p.is_null() { let o = (p as usize).wrapping_sub(self.vu.p as usize); if o < 0x10000 { self.vu_writes[o >> 15] += 1; } let o = (p as usize).wrapping_sub(self.ram.p as usize); if o < Self::RAM_SIZE as usize && self.code.state[o >> 14] == WATCHED { self.code.note(o >> 14, self.ram.p); } unsafe { p.cast::<T>().write_unaligned(v) }; return; }
        self.io_write(a, unsafe { std::slice::from_raw_parts((&v as *const T).cast(), size_of::<T>()) });
    }
    /// Guest memory as bytes; `None` when it does not lie wholly in one block of memory.
    pub fn bytes(&mut self, a: u32, n: usize) -> Option<&mut [u8]> {
        let p = a & 0x1fffffff; let fits = if a >> 28 == 7 { (a & 0x3fff) as usize + n <= 0x4000 } else if p < Self::RAM_SIZE { p as usize + n <= Self::RAM_SIZE as usize } else { p >> 16 == 0x1100 && (p & 0xffff) as usize + n <= 0x10000 };
        if !fits { return None; } let p = self.ptr(a); self.will_write(p, n); Some(unsafe { std::slice::from_raw_parts_mut(p, n) })
    }
    pub fn ram_mut(&mut self) -> &mut [u8] { let r = self.ram(); unsafe { std::slice::from_raw_parts_mut(r.as_ptr().cast_mut(), r.len()) } }
    pub fn ram(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.ram.p, Self::RAM_SIZE as usize) } }
    pub fn copy_in(&mut self, a: u32, from: &[u8]) { match self.bytes(a, from.len()) { Some(b) => b.copy_from_slice(from), None => stop!("{} bytes do not fit in memory at {a:08x}", from.len()) } }
    /// A zero-terminated string.
    pub fn text(&mut self, a: u32, most: usize) -> String {
        let mut o = vec![]; for i in 0..most as u32 { let p = (a & 0x1fffffff) + i; if p >= Self::RAM_SIZE { break; } let c: u8 = self.read(p); if c == 0 { break; } o.push(c); }
        String::from_utf8_lossy(&o).into_owned()
    }
    pub fn gs_reg(&self, o: u32) -> u64 { unsafe { self.gs.p.add((o & 0x1ff8) as usize).cast::<u64>().read() } }
    pub fn raise(&mut self, cause: u32) { self.intc_stat |= 1 << cause; }
    pub fn look_at(&self, t: u64) -> u64 { if t <= self.anchor { self.anchor } else { self.anchor + ((t - self.anchor + 255) & !255) } }
    #[inline] pub fn disturb(&mut self) {
        let g = self.look_at(self.now()); if g < self.wake { self.wake = g; }
        unsafe { if !self.until.is_null() && self.wake < *self.until { *self.until = self.wake; } }
    }
    pub(super) fn dreg(&self, at: u32) -> u32 { unsafe { self.io.p.add(at as usize & 0xffff).cast::<u32>().read_unaligned() } }
    pub(super) fn set_dreg(&mut self, at: u32, v: u32) { unsafe { self.io.p.add(at as usize & 0xffff).cast::<u32>().write_unaligned(v) } }
    pub(super) fn spr_ptr(&self, at: u32) -> *mut u8 { unsafe { self.spr.p.add(at as usize & 0x3fff) } }
    /// Each register is reported once per direction so missing devices stay visible.
    fn note(&mut self, write: bool, p: u32, n: u32, v: u64) {
        if self.seen.insert(p << 1 | write as u32) { eprintln!("[io] {}{} {p:08x} {v:x}", if write { "write" } else { "read" }, n * 8); }
    }
    // ---- timers
    fn divider(&self, t: &Timer) -> u32 { if t.mode & 3 == 3 { self.line_cycles } else { CLOCK_DIV[(t.mode & 3) as usize] * self.speed } }
    fn ticks(&self, t: &Timer) -> u64 { self.now().wrapping_sub(t.base) / self.divider(t) as u64 }
    /// First tick after `last` at which the counter equals the compare value.
    fn first_hit(t: &Timer) -> u64 { let hit = (t.last & !0xffff) + t.comp as u64; if hit <= t.last { hit + 0x10000 } else { hit } }
    /// Cycle at which a timer will next ask for an interrupt.
    pub fn next_timer(&self) -> u64 {
        let mut best = !0;
        for t in &self.timers {
            if t.mode & 0x80 == 0 { continue; }
            if t.mode & 0x500 == 0x100 { best = best.min(t.base + Self::first_hit(t) * self.divider(t) as u64); }
            if t.mode & 0xa00 == 0x200 { best = best.min(t.base + ((t.last >> 16) + 1) * 0x10000 * self.divider(t) as u64); }
        }
        best
    }
    pub fn set_line_cycles(&mut self, n: u32) { // counters driven by the h-blank keep their value across the change
        let at: [u64; 4] = std::array::from_fn(|i| self.ticks(&self.timers[i])); let now = self.now(); let n = n * self.speed; self.line_cycles = n;
        for i in 0..4 { if self.timers[i].mode & 3 == 3 { self.timers[i].base = now - now.min(at[i] * n as u64); } }
    }
    pub fn update_timers(&mut self) {
        for i in 0..4 {
            let mut t = self.timers[i]; if t.mode & 0x80 == 0 { continue; }
            let now = self.ticks(&t); if now == t.last { continue; }
            if Self::first_hit(&t) <= now && t.mode & 0x100 != 0 && t.mode & 0x400 == 0 { t.mode |= 0x400; self.raise(9 + i as u32); }
            if now >> 16 != t.last >> 16 && t.mode & 0x200 != 0 && t.mode & 0x800 == 0 { t.mode |= 0x800; self.raise(9 + i as u32); }
            t.last = now; self.timers[i] = t;
        }
    }
    // ---- device registers
    #[cold] #[inline(never)] fn io_read(&mut self, a: u32, out: &mut [u8]) {
        let (p, n) = (a & 0x1fffffff, out.len() as u32); let mut special = None;
        if (0x10000000..0x10002000).contains(&p) {
            let t = self.timers[(p >> 11 & 3) as usize];
            special = match p & 0x7ff { 0x00 => Some(if t.mode & 0x80 != 0 { self.ticks(&t) } else { t.last } & 0xffff), 0x10 => Some(t.mode as u64), 0x20 => Some(t.comp as u64), 0x30 => Some(t.hold as u64), _ => None };
        } else if (0x10002000..0x10008000).contains(&p) { // the IPU may finish or move data when it is read
            self.disturb(); let ipu = self.ipu;
            unsafe {
                special = match p {
                    0x10002000 => Some((*ipu).read_cmd()), 0x10002010 => Some((*ipu).read_ctrl() as u64), 0x10002020 => Some((*ipu).read_bp() as u64),
                    0x10002030 => Some((*ipu).read_top(&mut |q| self.ipu_pull(q))),
                    0x10007000 if n == 16 && (*ipu).out_ready() > 0 => { (*ipu).take(out); return; }
                    _ => None,
                };
            }
        } else { match p { 0x1000f000 => special = Some(self.intc_stat as u64), 0x1000f010 => special = Some(self.intc_mask as u64), 0x1000e010 => special = Some(self.dma_stat as u64), 0x12001000 => special = Some(self.gs_csr), _ => {} } }
        if let Some(v) = special { let k = out.len().min(8); out[..k].copy_from_slice(&v.to_le_bytes()[..k]); return; }
        let from = if p >= 0x10000000 && p + n <= 0x10010000 { unsafe { self.io.p.add(p as usize & 0xffff) } } else if p >= 0x12000000 && p + n <= 0x12002000 { unsafe { self.gs.p.add(p as usize & 0x1fff) } } else { bad("read", a, n) };
        unsafe { std::ptr::copy_nonoverlapping(from, out.as_mut_ptr(), out.len()); }
        let mut v = [0u8; 8]; let k = out.len().min(8); v[..k].copy_from_slice(&out[..k]); self.note(false, p, n, u64::from_le_bytes(v));
    }
    #[cold] #[inline(never)] fn io_write(&mut self, a: u32, input: &[u8]) {
        let (p, n) = (a & 0x1fffffff, input.len() as u32); let mut v = [0u8; 8]; let k = input.len().min(8); v[..k].copy_from_slice(&input[..k]); let v = u64::from_le_bytes(v);
        if (0x10000000..0x10002000).contains(&p) {
            let i = (p >> 11 & 3) as usize; let mut t = self.timers[i]; let now = self.now();
            if t.mode & 0x80 != 0 && now > self.anchor { let seen = self.anchor + ((now - 1 - self.anchor) & !255); if seen > t.base { t.last = t.last.max((seen - t.base) / self.divider(&t) as u64); } } // as of the last look
            self.disturb();
            match p & 0x7ff {
                0x00 => t.last = v & 0xffff,
                0x10 => { if t.mode & 0x80 != 0 { t.last = self.ticks(&t) & 0xffff; } t.mode = (v as u32 & 0x3ff) | (t.mode & 0xc00 & !(v as u32)); }
                0x20 => { t.comp = v as u32 & 0xffff; self.timers[i] = t; return; }
                0x30 => { t.hold = v as u32 & 0xffff; self.timers[i] = t; return; }
                _ => bad("write", a, n),
            }
            // a counter driven by the h-blank counts lines
            t.base = now.wrapping_sub(t.last * if t.mode & 3 == 3 { self.line_cycles } else { CLOCK_DIV[(t.mode & 3) as usize] * self.speed } as u64); self.timers[i] = t; return;
        }
        self.disturb(); let ipu = self.ipu;
        match p {
            0x1000f180 => { let _ = std::io::stderr().write_all(&[v as u8]); return; } // debug serial port
            0x1000f000 => { self.intc_stat &= !(v as u32); return; }
            0x1000f010 => { self.intc_mask ^= v as u32; return; }
            0x1000e010 => { self.dma_stat &= !(v as u32 & 0xffff); self.dma_stat ^= v as u32 & 0xffff0000; return; }
            0x12001000 => { self.gs_csr &= !(v & 0x1f); return; }
            0x10002000 => { if unsafe { (*ipu).command(v as u32, &mut |q| self.ipu_pull(q)) } { self.raise(8); } self.ipu_drain(); return; }
            0x10002010 => { unsafe { (*ipu).control(v as u32); } return; }
            0x10007010 if n == 16 => { if unsafe { (*ipu).push(input.try_into().unwrap(), &mut |q| self.ipu_pull(q)) } { self.raise(8); } self.ipu_drain(); return; }
            _ => {}
        }
        let to = if p >= 0x10000000 && p + n <= 0x10010000 { unsafe { self.io.p.add(p as usize & 0xffff) } } else if p >= 0x12000000 && p + n <= 0x12002000 { unsafe { self.gs.p.add(p as usize & 0x1fff) } } else { bad("write", a, n) };
        unsafe { std::ptr::copy_nonoverlapping(input.as_ptr(), to, input.len()); }
        self.note(true, p, n, v);
        if v & 0x100 != 0 && (0x10008000..0x1000d800).contains(&p) && p & 0x3ff == 0 {
            if let Some(c) = super::dma::BASE.iter().position(|&b| b == p & 0xffff) { if !(5..=7).contains(&c) { self.dma_start(c as u32); } }
        }
    }
}
impl Drop for Memory { fn drop(&mut self) { unsafe { drop(Box::from_raw(self.ipu)); } } }
