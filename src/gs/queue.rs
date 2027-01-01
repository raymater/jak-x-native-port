//! Hands graphics data to a second core. The EE never sees a result of that work except through VU1 memory, so running it
//! later changes nothing as long as the order is kept and `sync` is called before the EE touches that memory.
use crate::core::locks::Hold;
use crate::core::stop::{guard, raise};
use crate::stop;
use crate::sys::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex};
// Commands; the first two are DMA channel numbers.
pub const VIF1: u32 = 1;
pub const GIF: u32 = 2;
pub const VSYNC: u32 = 16;
pub const DRAWING: u32 = 17;
const REF: u32 = 256;
const SIZE: u64 = 16 << 20;
const MOST: usize = 1 << 20;
#[repr(C)]
#[derive(Clone, Copy)]
struct Head { cmd: u32, bytes: u32, pad: u64 }
const HEAD: u64 = 16;
/// Some memory mapped twice in a row: a packet is always contiguous.
struct Ring(*mut u8);
unsafe impl Send for Ring {}
unsafe impl Sync for Ring {}
impl Ring {
    fn new() -> Ring { let p = reserve_twice(SIZE as usize); if p.is_null() { stop!("cannot create the graphics queue"); } Ring(p) }
    fn at(&self, pos: u64) -> *mut u8 { unsafe { self.0.add((pos % SIZE) as usize) } }
}
impl Drop for Ring { fn drop(&mut self) { release_twice(self.0, SIZE as usize); } }
pub struct Shared { ring: Ring, head: Mark, tail: Mark, failed: AtomicBool, stop: AtomicBool, error: Mutex<Option<String>>, from: AtomicUsize, to: AtomicUsize }
impl Shared {
    /// Worker side: do these bytes stay in place after the call?
    pub fn lasting(&self, p: &[u8]) -> bool { let a = p.as_ptr() as usize; a >= self.from.load(Relaxed) && a + p.len() <= self.to.load(Relaxed) }
}
pub struct RenderQueue { pub shared: Arc<Shared>, open: u64, at: u64, cmd: u32, pub waits: u64, pub syncs: u64, thread: Option<std::thread::JoinHandle<()>> }
impl RenderQueue {
    /// `make` receives the shared part, so that the handler can ask which data stays in place.
    pub fn new<H: FnMut(u32, &[u8]) + Send + 'static>(name: &'static str, make: impl FnOnce(&Arc<Shared>) -> H) -> RenderQueue {
        let shared = Arc::new(Shared { ring: Ring::new(), head: Mark::default(), tail: Mark::default(), failed: AtomicBool::new(false), stop: AtomicBool::new(false), error: Mutex::new(None), from: AtomicUsize::new(0), to: AtomicUsize::new(0) });
        let (mut handler, s) = (make(&shared), shared.clone());
        let thread = std::thread::Builder::new().name(name.into()).stack_size(16 << 20).spawn(move || { enter_thread(name); work(&s, &mut handler); }).unwrap_or_else(|e| stop!("cannot start a thread: {e}"));
        RenderQueue { shared, open: 0, at: 0, cmd: 0, waits: 0, syncs: 0, thread: Some(thread) }
    }
    fn check(&self) { if self.shared.failed.load(Acquire) { if let Some(e) = self.shared.error.hold().take() { raise(e); } } }
    fn room(&mut self, bytes: u64) { loop { let t = self.shared.tail.get(); if self.at + bytes - t <= SIZE { return; } self.waits += 1; let _t = crate::core::spent::on(crate::core::spent::On::Room); self.shared.tail.wait(t); } }
    /// Appended to the packet being built when the command is the same.
    pub fn add(&mut self, cmd: u32, mut p: &[u8]) {
        if self.at != self.open && (cmd != self.cmd || cmd >= VSYNC || self.at - self.open > MOST as u64) { self.flush(); }
        while p.len() > MOST { self.add(cmd, &p[..MOST]); self.flush(); p = &p[MOST..]; }
        let n = p.len() as u64;
        if self.at == self.open { self.room(HEAD + n + 16); self.cmd = cmd; self.at += HEAD; } else { self.room(n + 16); }
        unsafe { std::ptr::copy_nonoverlapping(p.as_ptr(), self.shared.ring.at(self.at), p.len()); } self.at += n;
    }
    /// The same by address, for data that stays in place.
    pub fn refer(&mut self, cmd: u32, p: &[u8]) { self.add(cmd | REF, crate::core::hash::bytes_of(&[p.as_ptr() as usize as u64, p.len() as u64])); }
    /// Hands over what was added; raises what the other side raised.
    pub fn flush(&mut self) {
        if self.at != self.open {
            let h = Head { cmd: self.cmd, bytes: (self.at - self.open - HEAD) as u32, pad: 0 }; unsafe { self.shared.ring.at(self.open).cast::<Head>().write(h); }
            self.at = (self.at + 15) & !15; self.open = self.at; self.shared.head.set(self.at);
        }
        self.check();
    }
    /// Waits until everything handed over is done.
    pub fn sync(&mut self) { self.flush(); self.syncs += 1; let _t = crate::core::spent::on(crate::core::spent::On::Results); loop { let t = self.shared.tail.get(); if t == self.at { break; } self.shared.tail.wait(t); } self.check(); }
}
impl Drop for RenderQueue {
    fn drop(&mut self) { self.shared.stop.store(true, SeqCst); self.shared.head.set(self.open + 1); if let Some(t) = self.thread.take() { let _ = t.join(); } } // an odd position wakes the worker to leave
}
fn work(s: &Shared, handler: &mut dyn FnMut(u32, &[u8])) {
    let mut t = 0;
    loop {
        let h = s.head.get(); if s.stop.load(SeqCst) { return; }
        if h == t { s.head.wait(t); continue; }
        while t != h && !s.stop.load(Relaxed) {
            let k = unsafe { s.ring.at(t).cast::<Head>().read() };
            if !s.failed.load(Relaxed) {
                let (mut p, mut n) = (unsafe { s.ring.at(t).add(HEAD as usize) as *const u8 }, k.bytes as usize); let mut keep = (0, 0);
                if k.cmd & REF != 0 { let r = unsafe { p.cast::<[u64; 2]>().read() }; p = r[0] as usize as *const u8; n = r[1] as usize; keep = (p as usize, p as usize + n); }
                s.from.store(keep.0, Relaxed); s.to.store(keep.1, Relaxed);
                if let Err(e) = guard(|| handler(k.cmd & !REF, unsafe { std::slice::from_raw_parts(p, n) })) { *s.error.hold() = Some(e); s.failed.store(true, Release); }
            }
            t += (HEAD + k.bytes as u64 + 15) & !15; s.tail.set(t);
        }
    }
}
