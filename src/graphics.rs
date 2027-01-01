//! The graphics half of the console: VIF1 and VU1 on one core, the GS on another, both fed by the main processor.
use crate::core::locks::Hold;
use crate::core::hash::{bytes_of, hash_bytes};
use crate::core::stop::{env, env_number, env_on};
use crate::ee::ee::Ee;
use crate::gs::blobs::{self, Blobs};
use crate::gs::gif::{Gif, Port};
use crate::gs::gs::{Eye, Gs, Sink};
use crate::gs::queue::{DRAWING, GIF, RenderQueue, VIF1, VSYNC};
use crate::gs::vif::Vif;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
// Commands besides those of the queue itself; all pass from the first core to the second.
const SYNC: u32 = 18;                            // the second core has done all that came before
const CLEAR: u32 = 19;                           // data given by address is about to go
const HASH: u32 = 20;
const REPORT: u32 = 21;
const SHOT: u32 = 22;
pub const CYCLES_PER_PICTURE: u64 = 4920120;
/// What the display circuits are set to at a vertical blank.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Vsync { pub cycle: u64, pub pmode: u64, pub fb: [u64; 2], pub disp: [u64; 2], pub eyes: [Eye; 2], pub tick: i64 } // eyes: the game's cameras, if known; tick: when that is by the computer's clock, 0 if the game is not held to it
impl Vsync {
    pub fn of(ee: &Ee) -> Vsync { let r = |o| ee.mem.gs_reg(o); Vsync { cycle: ee.time(), pmode: r(0), fb: [r(0x70), r(0x90)], disp: [r(0x80), r(0xa0)], eyes: Default::default(), tick: 0 } }
    /// The display circuit in use, 0 or 1.
    pub fn circuit(&self) -> usize { (self.pmode & 1 == 0) as usize }
}
/// The end of the chain: draws, shows, and takes the pictures the tests ask for.
pub struct Picture { shots: std::collections::VecDeque<u64>, folder: String, trace_from: u64, tracing: bool, asked: bool, answer: Arc<Mutex<[u64; 2]>> }
pub fn save(path: &str, px: &[u32], w: u32, h: u32) {
    if env_on("PS2RT_SHOT_HDR") { let mut o = format!("P6\n{w} {h}\n1023\n").into_bytes(); o.extend(px.iter().flat_map(|p| [p >> 8 & 3, p & 255, p >> 18 & 3, p >> 10 & 255, p >> 28 & 3, p >> 20 & 255].map(|v| v as u8))); if let Err(e) = std::fs::write(path, o) { eprintln!("[shot] {path}: {e}"); } return; } // ten bits per colour
    let mut o = format!("P6\n{w} {h}\n255\n").into_bytes(); o.extend(px.iter().flat_map(|p| { let b = p.to_le_bytes(); [b[0], b[1], b[2]] })); if let Err(e) = std::fs::write(path, o) { eprintln!("[shot] {path}: {e}"); }
}
impl Picture {
    fn new(answer: Arc<Mutex<[u64; 2]>>) -> Picture {
        // PS2RT_SHOTS=folder:cycles,cycles...: pictures taken along the way, in millions of cycles.
        let v = env("PS2RT_SHOTS").unwrap_or_default(); let (folder, times) = v.rsplit_once(':').unwrap_or(("", ""));
        Picture { shots: times.split(',').filter(|t| !t.is_empty()).map(crate::core::stop::number).collect(), folder: folder.into(), trace_from: if env_on("PS2RT_GS_TRACE_FILE") { env_number("PS2RT_GS_TRACE").unwrap_or(!0) } else { !0 }, tracing: false, asked: env_on("PS2RT_REMOTE"), answer }
    }
    fn capture(gs: &mut Gs, v: &Vsync) -> (Vec<u32>, u32, u32) { if gs.hard() { return gs.with_sink(|g, s| s.capture(g, false)); } let c = v.circuit(); gs.settle(); gs.scanout(v.fb[c], v.disp[c]) }
    fn handle(&mut self, gif: &mut Gif, cmd: u32, p: &[u8]) {
        let vsync = || unsafe { p.as_ptr().cast::<Vsync>().read_unaligned() }; let gs = &mut gif.gs;
        match cmd {
            1..=4 => gif.decode(cmd as usize - 1, p),
            DRAWING => gs.drawing = p[0] != 0,
            VSYNC => {
                let v = vsync(); gs.eyes = v.eyes; gs.tick = v.tick; if gs.hard() { gs.with_sink(|g, s| s.vsync(g, v.pmode, v.fb, v.disp)); }
                if self.asked && std::fs::remove_file(format!("{}/now", self.folder)).is_ok() { let (px, w, h) = Self::capture(gs, &v); save(&format!("{}/now.part", self.folder), &px, w, h); let _ = std::fs::rename(format!("{}/now.part", self.folder), format!("{}/now.ppm", self.folder)); }
                if self.shots.front().is_some_and(|s| v.cycle >= s * 1000000) { let n = self.shots.pop_front().unwrap(); let (px, w, h) = Self::capture(gs, &v); save(&format!("{}/{n}.ppm", self.folder), &px, w, h); if gs.hard() && env_on("PS2RT_SHOTS_BETWEEN") { let (px, w, h) = gs.with_sink(|g, s| s.capture(g, true)); if w > 0 { save(&format!("{}/{n}b.ppm", self.folder), &px, w, h); } } }
                if self.tracing { gs.trace_end(); if let Some(t) = &mut gs.trace { let _ = writeln!(t, "vsync cycle={} pmode={:x} fb1={:x} d1={:x} fb2={:x} d2={:x}", v.cycle, v.pmode, v.fb[0], v.disp[0], v.fb[1], v.disp[1]); } if v.cycle > self.trace_from + 5 * CYCLES_PER_PICTURE { gs.trace = None; self.tracing = false; self.trace_from = !0; } }
                else if v.cycle >= self.trace_from { gs.trace = env("PS2RT_GS_TRACE_FILE").and_then(|f| std::fs::File::create(f).ok()).map(|f| Box::new(std::io::BufWriter::new(f)) as Box<dyn Write + Send>); self.tracing = true; }
            }
            CLEAR => gs.hashes.clear(),
            HASH => { gs.settle(); self.answer.hold()[1] = hash_bytes(&gs.vram.mem[..], 1); }
            SHOT => { let v = vsync(); let (px, w, h) = Self::capture(gs, &v); let c = v.circuit(); eprintln!("[shot] pmode={:x} circuit={} dispfb={:x} display={:x} size={w}x{h} non-black={}", v.pmode, c + 1, v.fb[c], v.disp[c], px.iter().filter(|p| **p & 0xffffff != 0).count()); save(&env("PS2RT_SCREENSHOT").unwrap_or_default(), &px, w, h); }
            REPORT => { gif.report(); if gif.gs.hard() { gif.gs.with_sink(|_, s| s.report()); } for (k, t) in &gif.gs.tally { eprintln!("[fb] page={:03x} width={} prims={} drawn={} lit={} tex-lit={} | last prim={:x} rgba={:08x} tex0={:x} alpha={:x} test={:x}", k & 0x1ff, (k >> 9) * 64, t.prims, t.drawn, t.lit, t.tex_lit, t.prim, t.rgba, t.tex0, t.alpha, t.test); } }
            _ => {}
        }
    }
}
/// The first core's work.
struct Engine { vif: Box<Vif>, picture: Option<Picture>, answer: Arc<Mutex<[u64; 2]>> } // picture: here when there is only one thread
impl Engine {
    fn handle(&mut self, cmd: u32, p: &[u8]) {
        match cmd {
            VIF1 => self.vif.feed(p, std::ptr::null_mut()),
            GIF => self.vif.out().port.feed(2, p),
            _ => {
                if cmd == HASH { let h = self.vif.hash(u64::from_le_bytes(p.try_into().unwrap())); self.answer.hold()[0] = h; } if cmd == REPORT { self.vif.report(); }
                match &mut self.vif.out().port { Port::Direct(g) => { if let Some(s) = &mut self.picture { s.handle(g, cmd, p); } } Port::Queue { queue, .. } => { queue.add(cmd, p); if matches!(cmd, SYNC | CLEAR | HASH | REPORT | SHOT) { queue.sync(); } } }
            }
        }
        if let Port::Queue { queue, .. } = &mut self.vif.out().port { queue.flush(); }
    }
}
enum Side { Here(Box<Engine>), Queue(RenderQueue) }
/// The main processor's end.
pub struct Graphics { side: Side, blobs: Blobs, drawing: bool, draw_from: u64, answer: Arc<Mutex<[u64; 2]>>, every: Option<u64> }
impl Graphics {
    /// `native`: with the recompiler; `threads`: each half on a core of its own. Connects itself to the machine's memory.
    pub fn connect(ee: &mut Ee, native: bool, threads: bool, sink: Option<Box<dyn Sink>>) -> Rc<RefCell<Graphics>> {
        let every = env_number("PS2RT_HASH"); let answer = Arc::new(Mutex::new([0; 2])); let picture = Picture::new(answer.clone());
        let mut gs = Gs::new(); gs.drawing = false; if let Some((x, y)) = env("PS2RT_GS_PROBE").as_deref().and_then(|p| p.split_once(',')) { gs.probe = (x.parse().unwrap_or(-1), y.parse().unwrap_or(-1)); } if let Some(s) = sink { gs.attach(s); } let gif = Box::new(Gif::new(gs));
        let [code0, data0, code1, data1] = [0x11000000, 0x11004000, 0x11008000, 0x1100c000].map(|a| ee.mem.ptr(a)); let mut vif0 = Vif::new(0, None, code0, data0, native); vif0.vu.stores = &ee.mem.vu_writes[0];
        let stores = &raw const ee.mem.vu_writes[1] as usize; let watch = every.is_some(); let place = (code1 as usize, data1 as usize);
        let engine = move |port: Port, picture, answer| { let mut vif = Vif::new(1, Some(port), place.0 as *mut u8, place.1 as *mut u8, native); vif.vu.stores = stores as *const u64; vif.out().watch = watch; Engine { vif, picture, answer } }; let a = answer.clone();
        let side = if threads {
            Side::Queue(RenderQueue::new("graphics", move |source| {
                let source = source.clone(); let mut parts = Some((gif, picture));
                let queue = RenderQueue::new("picture", move |own| { let (mut gif, mut picture) = parts.take().unwrap(); gif.gs.source = Some(own.clone()); move |cmd, p: &[u8]| picture.handle(&mut gif, cmd, p) });
                let mut e = engine(Port::Queue { queue: Box::new(queue), source: Some(source) }, None, a); move |cmd, p: &[u8]| e.handle(cmd, p)
            }))
        } else { Side::Here(Box::new(engine(Port::Direct(gif), Some(picture), a))) };
        let g = Rc::new(RefCell::new(Graphics { side, blobs: Blobs::default(), drawing: false, draw_from: env_number("PS2RT_DRAW_FROM").unwrap_or(0), answer, every })); let vif0 = Rc::new(RefCell::new(vif0)); let regs = &raw mut ee.s.vu; let clock = &raw const ee.cycles;
        let (v, s) = (vif0.clone(), g.clone()); ee.mem.dma_sink = Some(Box::new(move |ch, p, n| { let p = unsafe { std::slice::from_raw_parts(p, n) }; if ch == 0 { v.borrow_mut().feed(p, regs); } else { s.borrow_mut().take(ch, p, unsafe { *clock }); } }));
        ee.call_vu0 = Some(Box::new(move |v, pc| vif0.borrow_mut().call(v, pc)));
        if threads { let s = g.clone(); ee.mem.dma_done = Some(Box::new(move || s.borrow_mut().flush())); let s = g.clone(); ee.mem.vu1_access = Some(Box::new(move || s.borrow_mut().catch_up())); }
        g
    }
    fn send(&mut self, cmd: u32, p: &[u8]) { match &mut self.side { Side::Here(e) => e.handle(cmd, p), Side::Queue(q) => q.add(cmd, p) } }
    fn take(&mut self, ch: u32, p: &[u8], now: u64) {
        if !self.drawing && now >= self.draw_from { self.drawing = true;  crate::ee::vu::CHECKING.store(true, std::sync::atomic::Ordering::Relaxed); self.send(DRAWING, &[1]); }
        if let Side::Queue(q) = &mut self.side { if p.len() >= blobs::LEAST { if let Some(b) = self.blobs.find(p, &mut || { q.add(CLEAR, &[]); q.sync(); }) { q.refer(ch, b); return; } } } self.send(ch, p);
    }
    pub fn flush(&mut self) { if let Side::Queue(q) = &mut self.side { q.flush(); } }
    /// The first core has done all it was given: VU1 memory is what the console's would be.
    fn catch_up(&mut self) { if let Side::Queue(q) = &mut self.side { q.sync(); } }
    /// Both cores have.
    pub fn sync(&mut self) { self.send(SYNC, &[]); self.catch_up(); }
    pub fn vsync(&mut self, v: &Vsync) { self.blobs.next(); self.send(VSYNC, bytes_of(&[*v])); self.flush(); }
    /// Fingerprints of the vector unit side, continuing `h`, and of the picture memory.
    pub fn hash(&mut self, h: u64) -> [u64; 2] { self.send(HASH, &h.to_le_bytes()); self.sync(); *self.answer.hold() }
    pub fn every(&self) -> Option<u64> { self.every }
    pub fn report(&mut self, v: &Vsync) { self.send(REPORT, &[]); if env_on("PS2RT_SCREENSHOT") { self.send(SHOT, bytes_of(&[*v])); } self.sync(); if let Side::Queue(q) = &self.side { eprintln!("[queue] waits for room={}, for results={}", q.waits, q.syncs); } }
}
