//! EE DMA controller.
use super::memory::Memory;
use crate::stop;
pub(super) const BASE: [u32; 10] = [0x8000, 0x9000, 0xa000, 0xb000, 0xb400, 0xc000, 0xc400, 0xc800, 0xd000, 0xd400];
fn addr(a: u32) -> u32 { if a & 0x80000000 != 0 { 0x70000000 | (a & 0x3ff0) } else { a & 0x1ffffff0 } } // bit 31 selects the scratchpad
impl Memory {
    // IPU channels run on demand: their registers always show how far the transfer has really gone.
    /// Channel 4 supplies the IPU one quadword at a time.
    pub(super) fn ipu_pull(&mut self, q: &mut [u8; 16]) -> bool {
        const R: u32 = 0xb400; let mut chcr = self.dreg(R); if chcr & 0x100 == 0 { return false; }
        let finish = |m: &mut Memory| { let v = m.dreg(R) & !0x100; m.set_dreg(R, v); m.dma_stat |= 1 << 4; };
        let ends = |chcr: u32| { let id = chcr >> 28 & 7; id == 0 || id == 7 || (chcr & 0x80 != 0 && chcr >> 31 != 0) };
        let chain = chcr >> 2 & 3 == 1; let mut guard = 0;
        while self.dreg(R + 0x20) & 0xffff == 0 { // nothing left in this block: next chain tag
            if !chain || (self.chained4 && ends(chcr)) { finish(self); return false; }
            guard += 1; if guard > 1 << 16 { stop!("endless IPU DMA chain"); }
            let tadr = self.dreg(R + 0x30); let tag: u64 = self.read(addr(tadr)); let (n, to, body) = (tag as u32 & 0xffff, (tag >> 32) as u32, tadr + 16);
            chcr = (chcr & 0xffff) | (tag as u32 & 0xffff0000); self.set_dreg(R, chcr); self.chained4 = true;
            match tag >> 28 & 7 {
                0 | 3 | 4 => { self.set_dreg(R + 0x10, to); self.set_dreg(R + 0x30, body); }
                1 => { self.set_dreg(R + 0x10, body); self.set_dreg(R + 0x30, body + n * 16); }
                2 => { self.set_dreg(R + 0x10, body); self.set_dreg(R + 0x30, to); }
                7 => self.set_dreg(R + 0x10, body),
                _ => stop!("unexpected IPU DMA tag"),
            }
            self.set_dreg(R + 0x20, n);
        }
        let (madr, left) = (self.dreg(R + 0x10), (self.dreg(R + 0x20) & 0xffff) - 1); let src = self.ptr(addr(madr)); if src.is_null() { stop!("IPU DMA source outside memory"); }
        unsafe { std::ptr::copy_nonoverlapping(src, q.as_mut_ptr(), 16); } self.set_dreg(R + 0x10, madr + 16); self.set_dreg(R + 0x20, left); self.dma_quads[4] += 1;
        if left == 0 && (chcr >> 2 & 3 != 1 || ends(chcr)) { finish(self); }
        true
    }
    /// Channel 3 empties the IPU output.
    pub(super) fn ipu_drain(&mut self) {
        const R: u32 = 0xb000; if self.dreg(R) & 0x100 == 0 { return; }
        let ipu = self.ipu; let (mut left, mut madr) = (self.dreg(R + 0x20) & 0xffff, self.dreg(R + 0x10));
        while left > 0 && unsafe { (*ipu).out_ready() } > 0 {
            let d = self.ptr(addr(madr)); if d.is_null() { stop!("IPU DMA target outside memory"); } self.will_write(d, 16);
            unsafe { (*ipu).take(std::slice::from_raw_parts_mut(d, 16)); } left -= 1; madr += 16; self.dma_quads[3] += 1;
        }
        self.set_dreg(R + 0x10, madr); self.set_dreg(R + 0x20, left);
        if left == 0 { let v = self.dreg(R) & !0x100; self.set_dreg(R, v); self.dma_stat |= 1 << 3; }
    }
    pub(super) fn dma_start(&mut self, ch: u32) {
        let r = BASE[ch as usize];
        if self.trace_ipu && (ch == 3 || ch == 4) { eprintln!("[ipu-dma] ch{ch} chcr={:08x} madr={:08x} qwc={:x} tadr={:08x}", self.dreg(r), self.dreg(r + 0x10), self.dreg(r + 0x20), self.dreg(r + 0x30)); }
        if ch == 3 { self.ipu_drain(); return; }
        if ch == 4 { // a transfer stopped in mid-block resumes under its last tag
            self.chained4 = self.dreg(0xb420) & 0xffff != 0; let ipu = self.ipu; if unsafe { (*ipu).run(&mut |q| self.ipu_pull(q)) } { self.raise(8); } self.ipu_drain(); return;
        }
        let mut chcr = self.dreg(r); let mode = chcr >> 2 & 3; let qwc = self.dreg(r + 0x20) & 0xffff; let mut tadr = self.dreg(r + 0x30);
        let mut stack = [self.dreg(r + 0x40), self.dreg(r + 0x50)]; let mut depth = (chcr >> 4 & 3) as usize;
        let mut run = Run { ch, madr: self.dreg(r + 0x10), sadr: self.dreg(r + 0x80) & 0x3ff0 };
        if mode == 2 { // interleave: in main memory, transfer TQWC quadwords then skip SQWC, until QWC are moved
            let sq = self.dreg(0xe030); let (skip, take) = (sq & 0xff, sq >> 16 & 0xff);
            if ch < 8 || take == 0 { stop!("unexpected interleaved DMA"); }
            let mut left = qwc; while left > 0 { let n = left.min(take); self.dma_move(&mut run, None, n); run.madr += skip * 16; left -= n; }
        } else { self.dma_move(&mut run, None, qwc); }
        let mut links = [(0u32, 0u64); 8]; let mut guard = 0usize;
        while mode == 1 && ch != 5 {
            if guard > 1 << 20 { stop!("endless DMA chain"); }
            let at = if ch == 8 { 0x70000000 | run.sadr } else { addr(tadr) }; let p = self.ptr(at);
            if p.is_null() { // report the last links: the fault lies in whoever wrote them
                let l: String = (guard.saturating_sub(8)..guard).map(|i| format!(" {:08x}:{:016x}", links[i & 7].0, links[i & 7].1)).collect();
                stop!("DMA channel {ch} chain leaves memory at {at:08x} after{l}");
            }
            let tag: u64 = self.read(at); links[guard & 7] = (at, tag); guard += 1; let (n, id, to) = (tag as u32 & 0xffff, tag >> 28 & 7, (tag >> 32) as u32); chcr = (chcr & 0xffff) | (tag as u32 & 0xffff0000);
            if ch <= 1 && chcr & 0x40 != 0 { if let Some(f) = &mut self.dma_sink { f(ch, unsafe { p.add(8) }, 8); } } // tag transfer enabled
            if ch == 9 && chcr & 0x40 != 0 { let q: u128 = self.read(at); self.write(0x70000000 | run.sadr, q); run.sadr = (run.sadr + 16) & 0x3ff0; } // to scratchpad: the whole tag comes first
            if ch == 8 { // destination chain: tag precedes its data in the scratchpad
                run.sadr = (run.sadr + 16) & 0x3ff0; self.dma_move(&mut run, Some(to), n); if id == 7 { break; }
            } else {
                let body = tadr + 16;
                match id {
                    0 => { self.dma_move(&mut run, Some(to), n); tadr = body; break; }              // refe
                    1 => { self.dma_move(&mut run, Some(body), n); tadr = body + n * 16; }          // cnt
                    2 => { self.dma_move(&mut run, Some(body), n); tadr = to; }                     // next
                    3 | 4 => { self.dma_move(&mut run, Some(to), n); tadr = body; }                 // ref, refs
                    5 => { if depth >= 2 { stop!("DMA call stack overflow"); } stack[depth] = body + n * 16; depth += 1; self.dma_move(&mut run, Some(body), n); tadr = to; } // call
                    6 => { self.dma_move(&mut run, Some(body), n); if depth == 0 { break; } depth -= 1; tadr = stack[depth & 1]; } // ret
                    _ => { self.dma_move(&mut run, Some(body), n); break; }                         // end
                }
            }
            if chcr & 0x80 != 0 && tag >> 31 & 1 != 0 { break; } // tag interrupt request
        }
        self.set_dreg(r, (chcr & !0x130) | (depth as u32) << 4); self.set_dreg(r + 0x10, run.madr); self.set_dreg(r + 0x20, 0); self.set_dreg(r + 0x30, tadr);
        if ch >= 8 { self.set_dreg(r + 0x80, run.sadr); }
        self.dma_stat |= 1 << ch;
        if ch <= 2 { if let Some(f) = &mut self.dma_done { f(); } }
    }
    fn dma_move(&mut self, run: &mut Run, from: Option<u32>, n: u32) {
        let mut from = from.unwrap_or(run.madr); let ch = run.ch;
        if ch <= 2 && n > 0 && self.dma_sink.is_some() {
            let src = self.ptr(addr(from)); if src.is_null() || self.ptr(addr(from + n * 16 - 16)).is_null() { stop!("DMA source outside memory"); }
            if let Some(f) = &mut self.dma_sink { f(ch, src, n as usize * 16); }
        }
        if ch >= 8 && n > 0 { // plain memory on both sides: copy at once
            let at = addr(from); let (a, b) = (self.ptr(at), self.ptr(at + n * 16 - 16));
            if !a.is_null() && !b.is_null() && at as u64 + n as u64 * 16 <= Self::RAM_SIZE as u64 && run.sadr + n * 16 <= 0x4000 {
                let s = self.spr_ptr(run.sadr); if ch == 8 { self.will_write(a, n as usize * 16); } unsafe { if ch == 8 { std::ptr::copy(s, a, n as usize * 16); } else { std::ptr::copy(a, s, n as usize * 16); } }
                run.sadr = (run.sadr + n * 16) & 0x3ff0; self.dma_quads[ch as usize] += n as u64; run.madr = from + n * 16; return;
            }
            for _ in 0..n {
                let s = 0x70000000 | run.sadr;
                if ch == 8 { let q: u128 = self.read(s); self.write(addr(from), q); } else { let q: u128 = self.read(addr(from)); self.write(s, q); }
                run.sadr = (run.sadr + 16) & 0x3ff0; from += 16;
            }
        } else { from += n * 16; }
        self.dma_quads[ch as usize] += n as u64; run.madr = from;
    }
}
/// Where a running transfer stands: main memory and scratchpad addresses.
struct Run { ch: u32, madr: u32, sadr: u32 }
