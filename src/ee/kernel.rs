//! High-level replacement for the console's kernel services; no BIOS image is needed.
use super::ee::{Ee, EeState};
use super::memcard::MemoryCard;
use super::quad::Quad;
use crate::core::iso::Iso;
use crate::core::memory::Memory;
use crate::core::stop::env;
use crate::input::{Input, PadState};
use crate::jit::ee_jit::EeJit;
use crate::stop;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
/// What surrounds the console: the picture, the sound, the window, and what the port adds to the game.
pub trait Host {
    /// Just before the controllers are read: the place to wait for real time.
    fn frame(&mut self, k: &mut Kernel);
    /// The start of every vertical blank, before the game sees it.
    fn vblank(&mut self, k: &mut Kernel);
    /// Eight times per picture; 0 = vertical blank.
    fn audio(&mut self, k: &mut Kernel, phase: u32);
    /// What a controller is about to tell the game.
    fn pad(&mut self, k: &mut Kernel, player: u32, p: &mut PadState);
    /// A driver is loaded into the I/O processor.
    fn module(&mut self, name: &str, args: &[u8]);
    fn sound(&mut self, k: &mut Kernel, sid: u32, fun: u32, data: &[u8]);
    /// A request to the memory card library, see game/card_link.
    fn card(&mut self, k: &mut Kernel);
    /// A call to the network, see game/net_link.
    fn net(&mut self, k: &mut Kernel, call: u32);
}
pub const CARD_CALL: u32 = 0x4d43;               // service numbers the game never uses
pub const NET_CALL: u32 = 0x4e00;                // and those above, one per function
const RETURN_TRAP: u32 = 0x81fff000;
const INTR_TRAP: u32 = 0x81fff010;
const THREAD_TRAP: u32 = 0x81fff020;
const SYSCALL_TABLE: u32 = 0x80015000;
const IOP_CMD: usize = 0x1f0000;
const CDVD_MODULE: u32 = 0x20;
const CONNECTED: u32 = 3;
#[derive(Clone, Copy, PartialEq, Debug)]
enum St { Dormant, Ready, Sleep, Sema, Held }
#[derive(Clone)]
struct Thread { used: bool, st: St, ctx: EeState, entry: u32, stack: u32, stack_size: u32, gp: u32, init_prio: i32, prio: i32, wait_sema: usize, wakeups: i32, suspend: bool }
impl Default for Thread { fn default() -> Self { Thread { used: false, st: St::Dormant, ctx: EeState::default(), entry: 0, stack: 0, stack_size: 0, gp: 0, init_prio: 0, prio: 0, wait_sema: 0, wakeups: 0, suspend: false } } }
#[derive(Default)]
struct Sema { used: bool, count: i32, max: i32, waiters: VecDeque<usize> }
#[derive(Clone, Copy)]
struct Handler { id: i32, fun: u32, arg: u32, gp: u32 }
type Handlers = BTreeMap<u32, Vec<Handler>>;
#[derive(Default)]
struct Loader { name: String, data: Vec<u8>, pos: usize, left: u32, buf: [u32; 2], top: u32, turn: usize }
struct Socket { name: String, kind: u32, port: u32, slot: u32, buf: [u32; 2], count: u32 } // controller and memory card channels
/// Diagnosis (PS2RT_TRACE_CALLS=millions of cycles): from then on, which functions of the game run, how often, for how many instructions.
pub struct Watch { from: u64, seen: HashMap<u32, (u64, u64)>, stack: HashMap<u32, Vec<(u32, u32)>>, now: u32 }
impl Watch {
    fn new() -> Watch { Watch { from: env("PS2RT_TRACE_CALLS").and_then(|v| v.parse::<u64>().ok()).map_or(u64::MAX, |v| v * 1_000_000), seen: HashMap::new(), stack: HashMap::new(), now: 0 } }
    fn step(&mut self, ee: &mut Ee) {
        let (pc, c) = (ee.s.pc, ee.cycles); let op: u32 = ee.mem.read(pc); ee.step(); self.seen.entry(self.now).or_default().1 += ee.cycles - c;
        let sp = ee.s.r[29].w[0] >> 14; let stack = self.stack.entry(sp).or_default();
        if op & 0xfc00003f == 9 || op >> 26 == 3 { let to = ee.s.npc; stack.push((pc + 8, self.now)); self.now = to; self.seen.entry(to).or_default().0 += 1; if stack.len() > 4096 { stack.clear(); } }
        else if op == 0x03e00008 { let to = ee.s.npc; if let Some(i) = stack.iter().rposition(|s| s.0 == to) { self.now = stack[i].1; stack.truncate(i); } }
    }
    fn report(&self) { let mut v: Vec<_> = self.seen.iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1.1)); for (a, (n, c)) in v { eprintln!("[calls] {a:x} {n} {c}"); } }
}
pub struct Kernel {
    watch: Watch,
    pub ee: Box<Ee>, pub jit: Option<Box<EeJit>>, pub host: Option<Box<dyn Host>>, iso: Arc<Iso>, pub card: MemoryCard, pub input: Input, pub frames: u64,
    threads: Vec<Thread>, ready: BTreeMap<i32, VecDeque<usize>>, cur: usize, idle: bool, in_intr: bool, resched: bool,
    saved: Box<EeState>, calls: VecDeque<(u32, Handler)>, intc: Handlers, dmac: Handlers, returns: Vec<(u32, Quad)>, semas: Vec<Sema>, histogram: BTreeMap<i32, u64>,
    heap_end: u32, dmac_mask: u32, gs_imr: u64, next_ve: u64, next_audio: u64, audio_phase: u32, frame_cycles: u64, next_vs: u64, round: u64, pause: u64, film: (u64, u64), handlers: i32,
    sif_queue: VecDeque<[u32; 16]>, servers: Vec<u32>, sif_regs: BTreeMap<u32, u32>, sif_dma: i64, iop_ram: Vec<u8>, ee_cmd: u32, iop_heap: u32, modules: u32, loaded: BTreeMap<String, u32>, cdvd_resident: bool,
    loader: Loader, archives: std::collections::BTreeSet<String>, sockets: Vec<Socket>, second: bool, pad_status: u32, last_call: u64, repeat: u32, trace_rpc: bool, trace_load: bool, trace_card: bool, pub language: u32, // language: the console's own, by its number
}
#[inline] fn sx(v: u32) -> u64 { v as i32 as i64 as u64 }
/// Console settings as the system menu would store them: 16:9 screen, this language.
fn osd_config(language: u32) -> u32 { 2 << 1 | 1 << 4 | 1 << 13 | language << 16 }
/// The disc's drivers abbreviate names to 8 characters: two letters, one per middle word, then the whole last word.
fn short_name(n: &str) -> String {
    let b = n.as_bytes(); let mut r: Vec<u8> = b[..b.len().min(2)].to_vec(); let find = |from: usize| b.iter().skip(from).position(|c| *c == b'-').map(|i| i + from); let mut p = find(2);
    while let Some(at) = p { if r.len() >= 8 { break; }
        let q = find(at + 1); let w = &b[at + 1..q.unwrap_or(b.len())]; if q.is_none() { r.extend_from_slice(w); break; }
        r.push(match w { b"resolution" | b"res" => b'z', b"accept" => b'y', b"reject" => b'n', b"keira" => b'i', [] => b'-', _ => { let l = w[w.len() - 1]; if l.is_ascii_digit() { l } else { w[0] } } }); p = q;
    }
    r.truncate(8); String::from_utf8_lossy(&r).to_ascii_uppercase()
}
/// PS2RT_CARD: another folder, or nothing for an empty slot.
fn card_folder() -> String {
    if let Some(v) = env("PS2RT_CARD") { return v; }
    crate::sys::data().join("card1").to_string_lossy().into_owned()
}
fn word(b: &[u8], i: usize) -> u32 { b.get(i * 4..i * 4 + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap())) }
fn text(b: &[u8], at: usize) -> String { let b = b.get(at..).unwrap_or(&[]); String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).into_owned() }
fn cut(s: String, n: usize) -> String { s.chars().take(n).collect() }
/// Answer to a service call: words that fall outside what the caller asked for are dropped.
struct Reply(Vec<u32>, usize);
impl Reply {
    fn put(&mut self, i: usize, v: u32) { if let Some(o) = self.0.get_mut(i) { *o = v; } }
    fn bytes(&mut self) -> &mut [u8] { let n = self.0.len() * 4; unsafe { std::slice::from_raw_parts_mut(self.0.as_mut_ptr().cast(), n) } }
    fn echo(&mut self, data: &[u8]) { let n = data.len().min(self.1); self.bytes()[..n].copy_from_slice(&data[..n]); }
}
impl Kernel {
    pub fn new(mut ee: Box<Ee>, iso: Arc<Iso>) -> Kernel {
        ee.s.cop0[12] = 0x70030c11; let mut threads = vec![Thread::default(); 2]; threads[1].used = true; threads[1].st = St::Ready;
        Kernel {
            watch: Watch::new(),
            ee, jit: None, host: None, iso, card: MemoryCard::new(card_folder()), input: Input::new(), frames: 0, threads, ready: BTreeMap::new(), cur: 1, idle: false, in_intr: false, resched: false, saved: Default::default(), calls: VecDeque::new(), intc: Handlers::new(), dmac: Handlers::new(),
            returns: vec![], semas: vec![], histogram: BTreeMap::new(), heap_end: 0, dmac_mask: 0, gs_imr: 0x7f00, next_ve: 0, next_audio: 0, audio_phase: 0, frame_cycles: 4920120, next_vs: 4920120, round: 0, pause: crate::core::stop::env_number("PS2RT_FILM_ROUNDS").unwrap_or(48).max(4), film: (0, 0), handlers: 0, // 294.912 MHz / 59.94 Hz until a video mode is set
            sif_queue: VecDeque::new(), servers: vec![], sif_regs: BTreeMap::new(), sif_dma: 0, iop_ram: vec![0; 2 << 20], ee_cmd: 0, iop_heap: 0x190000, modules: 0, loaded: BTreeMap::new(), cdvd_resident: true,
            loader: Loader::default(), archives: Default::default(), sockets: vec![], second: false, pad_status: 0, last_call: 0, repeat: 0, trace_rpc: env("PS2RT_TRACE_RPC").is_some(), trace_load: env("PS2RT_TRACE_LOAD").is_some(), trace_card: env("PS2RT_TRACE_CARD").is_some(), language: crate::game::language::ENGLISH,
        }
    }
    /// The guest's code in memory may have changed.
    pub fn flush(&mut self) { if let Some(j) = &mut self.jit { j.flush(&mut self.ee.mem); } }
    /// True once the game has received the whole archive.
    pub fn archive_loaded(&self, name: &str) -> bool { self.archives.contains(name) }
    pub fn hold(&mut self) -> usize { let id = self.cur; self.block(St::Held); id } // stops the calling thread until release()
    pub fn release(&mut self, id: usize) { self.make_ready(id); }
    fn tell(&mut self, f: impl FnOnce(&mut dyn Host, &mut Kernel)) { if let Some(mut h) = self.host.take() { f(&mut *h, self); self.host = Some(h); } }
    fn interrupts_on(&self) -> bool { let st = self.ee.s.cop0[12]; st & 0x10001 == 0x10001 && st & 6 == 0 && self.returns.is_empty() && !self.in_intr }
    /// A thread woken between the moment it stops and the next one's turn is still on the processor: it must not queue as well, or
    /// its later waits would end at once.
    fn make_ready(&mut self, id: usize) { let t = &mut self.threads[id]; t.st = St::Ready; t.wait_sema = 0; if !t.suspend && id != self.cur { self.ready.entry(t.prio).or_default().push_back(id); } self.resched = true; }
    fn block(&mut self, st: St) { self.threads[self.cur].st = st; self.resched = true; }
    /// Puts another thread on the processor; the status registers are common to all.
    fn change(&mut self, to: usize) { let c0 = self.ee.s.cop0; self.cur = to; self.ee.s = self.threads[to].ctx; self.ee.s.cop0 = c0; }
    /// The running thread is never in a ready queue; it yields only to a strictly better priority.
    fn schedule(&mut self) {
        self.resched = false; let c = &self.threads[self.cur]; let running = self.cur != 0 && c.used && c.st == St::Ready && !c.suspend; let prio = c.prio;
        let best = self.ready.iter_mut().find(|(_, q)| !q.is_empty()).and_then(|(p, q)| if !running || *p < prio { q.pop_front() } else { None });
        let Some(best) = best else { if !running && self.cur != 0 { self.threads[self.cur].ctx = self.ee.s; self.cur = 0; } self.idle = !running; return; };
        if self.cur != 0 { self.threads[self.cur].ctx = self.ee.s; if running { self.ready.entry(prio).or_default().push_front(self.cur); } }
        self.change(best); self.idle = false;
    }
    fn exit_thread(&mut self, delete: bool) { let t = &mut self.threads[self.cur]; t.st = St::Dormant; if delete { t.used = false; } self.resched = true; }
    fn next_handler(&mut self) {
        let Some((cause, h)) = self.calls.pop_front() else { self.ee.s = *self.saved; self.in_intr = false; self.resched = true; return; }; let r = &mut self.ee.s.r;
        r[4].set_d0(cause as u64); r[5].set_d0(sx(h.arg)); r[28].set_d0(sx(h.gp)); r[29].set_d0(sx(0x8007f000)); r[31].set_d0(sx(INTR_TRAP)); self.ee.jump(h.fun);
    }
    fn interrupt(&mut self) { *self.saved = self.ee.s; self.in_intr = true; self.next_handler(); }
    /// Finished DMA channels the program wants to hear about; the SIF ones are delivered on their own.
    fn dma_ready(&self) -> u32 { self.ee.mem.dma_stat & self.dmac_mask & 0x3ff & !0xe0 }
    fn events(&mut self) {
        if self.ee.cycles >= self.next_vs {
            // what the game has drawn leaves at once; then the clock is waited for, and only then are the gamepads read
            self.tell(|h, k| { h.vblank(k); h.frame(k); }); self.ee.mem.raise(2); let m = &mut self.ee.mem; m.gs_csr = (m.gs_csr | 8) ^ 0x2000; self.frames += 1; let q = self.ee.mem.dma_quads[4]; if q != self.film.0 { self.film = (q, self.next_vs + 2 * self.frame_cycles); } self.publish_pads();
            self.tell(|h, k| h.audio(k, 0)); self.audio_phase = 1; self.next_audio = self.next_vs + self.frame_cycles / 8; self.next_ve = self.next_vs + self.frame_cycles / 12; self.next_vs += self.frame_cycles;
        }
        if self.next_audio != 0 && self.ee.cycles >= self.next_audio { let p = self.audio_phase; self.tell(|h, k| h.audio(k, p)); self.audio_phase += 1; self.next_audio = if self.audio_phase < 8 { self.next_audio + self.frame_cycles / 8 } else { 0 }; }
        if self.next_ve != 0 && self.ee.cycles >= self.next_ve { self.ee.mem.raise(3); self.next_ve = 0; }
        self.ee.mem.update_timers(); if !self.interrupts_on() { return; }
        if !self.sif_queue.is_empty() && self.ee_cmd != 0 && self.dmac_mask >> 5 & 1 != 0 && self.dmac.get(&5).is_some_and(|h| !h.is_empty()) {
            let p = self.sif_queue.pop_front().unwrap(); for (i, v) in p.into_iter().enumerate() { self.ee.mem.write((self.ee_cmd & 0x1fffffff) + i as u32 * 4, v); }
            self.calls.extend(self.dmac[&5].iter().map(|h| (5, *h))); self.interrupt(); return;
        }
        let done = self.dma_ready(); if done != 0 { self.ee.mem.dma_stat &= !done; for c in 0..10 { if done >> c & 1 != 0 { self.calls.extend(self.dmac.get(&c).into_iter().flatten().map(|h| (c, *h))); } } if !self.calls.is_empty() { self.interrupt(); return; } }
        let m = &mut self.ee.mem; let pend = m.intc_stat & m.intc_mask; if pend == 0 { return; } m.intc_stat &= !pend;
        for c in 0..15 { if pend >> c & 1 != 0 { self.calls.extend(self.intc.get(&c).into_iter().flatten().map(|h| (c, *h))); } } if !self.calls.is_empty() { self.interrupt(); }
    }
    pub fn run(&mut self, limit: u64) { let limit = limit.saturating_mul(self.ee.mem.speed as u64);
        self.ee.mem.wake = 0;
        while self.ee.cycles < limit {
            if self.ee.cycles >= self.ee.mem.wake { self.ee.mem.anchor = self.ee.cycles; self.events(); self.plan(); }
            if self.resched && !self.in_intr && self.returns.is_empty() { self.schedule(); }
            if self.idle && !self.in_intr { let e = &mut self.ee; e.cycles += 256; if e.cycles < e.mem.wake && (e.cycles - e.mem.anchor) & 255 != 0 { e.mem.anchor = e.cycles; self.plan(); } continue; }
            if self.ee.s.pc & 0xffffff00 == RETURN_TRAP {
                match self.ee.s.pc { INTR_TRAP => { self.next_handler(); continue; } THREAD_TRAP => { self.exit_thread(false); continue; } _ => {} }
                let Some((pc, ra)) = self.returns.pop() else { stop!("kernel return trap without a frame") }; self.ee.jump(pc); self.ee.s.r[31] = ra; continue;
            }
            let c = self.ee.cycles;
            if c >= self.watch.from { self.watch.step(&mut self.ee); } else if let Some(j) = &mut self.jit { if self.ee.s.npc == self.ee.s.pc.wrapping_add(4) { let until = self.ee.mem.wake.min(limit); j.run(&mut self.ee, until); } }
            if self.ee.cycles == c { self.ee.step(); }
            if self.ee.syscall { self.ee.syscall = false; self.call(); }
        }
    }
    /// During a film the game goes round its main loop without waiting for the screen, more than a hundred times per picture. The time of most of
    /// these rounds (each creates one semaphore) is let go by. A round that comes with the screen, as in a race, is never touched.
    fn unhurry(&mut self) {
        let now = self.ee.cycles; if now < self.film.1 && now - self.round < self.frame_cycles / 4 { self.ee.cycles += self.frame_cycles / self.pause; } self.round = self.ee.cycles;
    }
    /// Decides when to look for events next.
    fn plan(&mut self) {
        let m = &self.ee.mem; let soon = m.anchor + 256; let mut t = self.ee.cycles;
        if self.sif_queue.is_empty() && self.dma_ready() == 0 && m.intc_stat & m.intc_mask == 0 { let or = |t: u64| if t != 0 { t } else { !0 }; t = t.max(self.next_vs.min(m.next_timer()).min(or(self.next_ve)).min(or(self.next_audio))); }
        self.ee.mem.wake = soon.max(m.look_at(t));
    }
    pub fn report(&self) {
        self.watch.report();
        const REGS: [&str; 32] = ["0", "at", "v0", "v1", "a0", "a1", "a2", "a3", "t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "t8", "t9", "k0", "k1", "gp", "sp", "fp", "ra"];
        let s = &self.ee.s; eprintln!("[regs]{}", (1..32).map(|i| format!(" {}={:08x}", REGS[i], s.r[i].w[0])).collect::<String>()); eprintln!("[stat] vblanks={} current-thread={} idle={}", self.frames, self.cur, self.idle);
        for (i, t) in self.threads.iter().enumerate().skip(1).filter(|t| t.1.used) { let c = if i == self.cur { s } else { &t.ctx }; eprintln!("[thr] {i} {:?} prio={} entry={:08x} pc={:08x} ra={:08x} sema={}", t.st, t.prio, t.entry, c.pc, c.r[31].w[0], t.wait_sema); }
        eprintln!("[dma] quadwords per channel: {:?}", self.ee.mem.dma_quads); eprintln!("[jmp] last register jumps (from>to):{}", (0..16).map(|i| { let j = self.ee.jumps[(self.ee.jump_at + i) & 15]; format!(" {:08x}>{:08x}", j.0, j.1) }).collect::<String>());
        for (n, c) in self.histogram.iter().filter(|h| *h.1 > 1000) { eprintln!("[hot] syscall {n} x{c}"); }
    }
    // ---- services
    fn a(&self, i: usize) -> u32 { self.ee.s.r[4 + i].w[0] }
    fn r(&mut self, v: i64) { self.ee.s.r[2].set_d0(v as u64); }
    fn thread(&self, id: u32) -> Option<usize> { let id = id as usize; (id != 0 && id < self.threads.len() && self.threads[id].used).then_some(id) }
    fn thread_or_self(&self, id: u32) -> Option<usize> { self.thread(if id != 0 { id } else { self.cur as u32 }) }
    fn unqueue(&mut self, id: usize) { let p = self.threads[id].prio; self.ready.entry(p).or_default().retain(|x| *x != id); }
    fn toggle(&mut self, dma: bool, on: bool) { let b = 1u32 << (self.a(0) & 31); let m = if dma { &mut self.dmac_mask } else { &mut self.ee.mem.intc_mask }; let was = *m & b != 0; if on { *m |= b } else { *m &= !b } self.r((was != on) as i64); }
    fn add_handler(&mut self, dma: bool) { self.handlers += 1; let h = Handler { id: self.handlers, fun: self.a(1), arg: self.a(3), gp: self.ee.s.r[28].w[0] }; let (c, first) = (self.a(0), self.a(2) == 0); let v = if dma { &mut self.dmac } else { &mut self.intc }.entry(c).or_default(); if first { v.insert(0, h) } else { v.push(h) } self.r(h.id as i64); }
    fn del_handler(&mut self, dma: bool) { let (c, id) = (self.a(0), self.a(1) as i32); let v = if dma { &mut self.dmac } else { &mut self.intc }.entry(c).or_default(); v.retain(|h| h.id != id); let n = v.len(); self.r(n as i64); }
    fn call(&mut self) {
        self.ee.mem.disturb(); // most services may create an event or let one through
        let n = self.ee.s.r[3].w[0] as i32; let [a0, a1, a2, a3] = std::array::from_fn(|i| self.a(i)); let id0 = a0 as usize; let ra = self.ee.s.r[31].w[0];
        let h = self.histogram.entry(n).or_default(); *h += 1; if *h == 1 { eprintln!("[sys] {n:4} ({a0:08x} {a1:08x} {a2:08x} {a3:08x}) ra={ra:08x} thr={}", self.cur); }
        let idx = n.unsigned_abs(); if idx == 100 || idx == 104 { self.flush(); }
        // The guest locates and edits this table itself, so it lives in guest memory.
        let target: u32 = if idx < 256 { self.ee.mem.read(SYSCALL_TABLE + idx * 4) } else { 0 };
        if target != 0 { self.returns.push((self.ee.s.pc, self.ee.s.r[31])); self.ee.s.r[31].set_d0(sx(RETURN_TRAP)); self.ee.jump(target); return; }
        match idx {
            1 => { eprintln!("[sys] ResetEE mask={a0:x}"); self.r(0); } // devices hold no state of their own yet
            2 => {
                eprintln!("[gs] SetGsCrt interlace={} mode={a1:x} field={}", a0 & 1, a2 & 1);
                let (frame, line) = match a1 { 2 => (4920120, 18743), 3 => (5898240, 18874), 0x50 => (4920120, 9371), _ => stop!("unknown video mode") }; // NTSC 59.94 Hz, 525 lines; PAL 50 Hz, 625; 480p 59.94 Hz, 525 per picture
                self.frame_cycles = frame * self.ee.mem.speed as u64; self.ee.mem.set_line_cycles(line); self.r(0);
            }
            7 => { // ExecPS2: replace the running program, keeping memory
                self.flush(); eprintln!("[boot] ExecPS2 entry={a0:08x} gp={a1:08x} argc={a2}"); let c0 = self.ee.s.cop0;
                self.threads = vec![Thread::default(); 2]; self.threads[1].used = true; self.threads[1].st = St::Ready; self.cur = 1;
                self.ready.clear(); self.semas.clear(); self.intc.clear(); self.dmac.clear(); self.calls.clear(); self.returns.clear(); self.histogram.clear(); self.ee.mem.intc_mask = 0; self.dmac_mask = 0;
                self.ee.s = EeState { cop0: c0, ..Default::default() }; let r = &mut self.ee.s.r; r[4].set_d0(sx(a2)); r[5].set_d0(sx(a3)); r[28].set_d0(sx(a1)); self.ee.jump(a0);
            }
            4 => { // Exit: show who gave up, following plausible return addresses on the stack
                let sp = self.ee.s.r[29].w[0]; let m = &mut self.ee.mem; let mut at = String::new();
                for k in 0..256 { let p = sp + k * 4; if p >= Memory::RAM_SIZE { break; } let v: u32 = m.read(p); if (0x100080..0x143000).contains(&v) && v & 3 == 0 && m.read::<u32>(v - 8) >> 26 == 3 { at += &format!(" {v:08x}"); } }
                eprintln!("[exit] code={} ra={ra:08x} stack:{at}", a0 as i32); stop!("guest called Exit");
            }
            16 => self.add_handler(false), 17 => self.del_handler(false), 18 => self.add_handler(true), 19 => self.del_handler(true),
            20 | 26 => self.toggle(false, true), 21 | 27 => self.toggle(false, false), 22 | 28 => self.toggle(true, true), 23 | 29 => self.toggle(true, false),
            32 => { // CreateThread
                let [entry, stack, stack_size, gp, prio] = [4, 8, 12, 16, 20].map(|o| self.ee.mem.read::<u32>(a0 + o)); let id = (1..self.threads.len()).find(|i| !self.threads[*i].used).unwrap_or_else(|| { self.threads.push(Thread::default()); self.threads.len() - 1 });
                self.threads[id] = Thread { used: true, entry, stack, stack_size, gp, init_prio: prio as i32, prio: prio as i32, ..Default::default() }; self.r(id as i64);
            }
            33 => match self.thread(a0) { Some(t) if self.threads[t].st == St::Dormant => { self.threads[t].used = false; self.r(a0 as i64); } _ => self.r(-1) },
            34 => { // StartThread
                let Some(i) = self.thread(a0).filter(|t| self.threads[*t].st == St::Dormant) else { self.r(-1); return; }; let t = &mut self.threads[i]; t.ctx = EeState::default(); let c = &mut t.ctx;
                c.r[4].set_d0(sx(a1)); c.r[28].set_d0(sx(t.gp)); c.r[29].set_d0(sx((t.stack + t.stack_size - 0x2a0) & !15)); c.r[31].set_d0(sx(THREAD_TRAP)); c.pc = t.entry; c.npc = t.entry + 4; t.prio = t.init_prio; t.wakeups = 0; t.suspend = false;
                self.r(a0 as i64); self.make_ready(i);
            }
            35 => self.exit_thread(false), 36 => self.exit_thread(true),
            37 => match self.thread(a0) { Some(t) if t != self.cur => { self.unqueue(t); let w = self.threads[t].wait_sema; if w != 0 { self.semas[w - 1].waiters.retain(|x| *x != t); } self.threads[t].wait_sema = 0; self.threads[t].st = St::Dormant; self.r(a0 as i64); } _ => self.r(-1) },
            41 | 42 => { // ChangeThreadPriority
                let Some(t) = self.thread_or_self(a0) else { self.r(-1); return; }; let old = self.threads[t].prio; let queued = t != self.cur && self.threads[t].st == St::Ready && !self.threads[t].suspend; if queued { self.unqueue(t); }
                self.threads[t].prio = a1 as i32; if queued { self.ready.entry(a1 as i32).or_default().push_back(t); } self.resched = true; self.r(old as i64);
            }
            43 | 44 => { // RotateThreadReadyQueue
                let p = a0 as i32; self.r(p as i64); let mine = self.cur != 0 && self.threads[self.cur].prio == p && !self.in_intr; let cur = self.cur; let q = self.ready.entry(p).or_default();
                if mine && !q.is_empty() { q.push_back(cur); let next = q.pop_front().unwrap(); self.threads[cur].ctx = self.ee.s; self.change(next); return; }
                if q.len() > 1 { q.rotate_left(1); }
            }
            47 => self.r(self.cur as i64),
            48 | 49 => { // ReferThreadStatus
                let Some(i) = self.thread_or_self(a0) else { self.r(-1); return; }; let t = &self.threads[i]; let ready = t.st == St::Ready;
                let st = if t.st == St::Dormant { 0x10 } else { (if t.suspend { 8 } else { 0 }) | if !ready { 4 } else if i == self.cur { 1 } else if t.suspend { 0 } else { 2 } };
                if a1 != 0 { for (k, v) in [st, t.entry, t.stack, t.stack_size, t.gp, t.init_prio as u32, t.prio as u32].into_iter().enumerate() { self.ee.mem.write(a1 + k as u32 * 4, v); } } self.r(st as i64);
            }
            50 => { self.r(self.cur as i64); let t = &mut self.threads[self.cur]; if t.wakeups != 0 { t.wakeups -= 1; } else { self.block(St::Sleep); } }
            51 | 52 => match self.thread(a0) { // a thread cannot wake itself: the frame wait of the disc relies on the refusal
                Some(t) if self.threads[t].st != St::Dormant && !(n == 51 && t == self.cur) => { if self.threads[t].st == St::Sleep { self.make_ready(t); } else { self.threads[t].wakeups += 1; } self.r(a0 as i64); } _ => self.r(-1) },
            53 | 54 => match self.thread_or_self(a0) { Some(t) => { let w = std::mem::take(&mut self.threads[t].wakeups); self.r(w as i64); } None => self.r(-1) },
            55 | 56 => match self.thread(a0) { Some(t) => { if self.threads[t].st == St::Ready && t != self.cur { self.unqueue(t); } self.threads[t].suspend = true; self.resched = true; self.r(a0 as i64); } None => self.r(-1) },
            57 | 58 => match self.thread(a0) { Some(t) if self.threads[t].suspend => { self.threads[t].suspend = false; if self.threads[t].st == St::Ready && t != self.cur { self.make_ready(t); } self.r(a0 as i64); } _ => self.r(-1) },
            60 => { let top = if a1 == !0 { Memory::RAM_SIZE } else { a1 + a2 }; let t = &mut self.threads[1]; t.gp = a0; t.stack_size = a2; t.stack = top - a2; self.r(sx((top & !15) - 0x2a0) as i64); }
            61 => { self.heap_end = if a1 == !0 { self.threads[1].stack } else { a0 + a1 }; self.r(sx(self.heap_end) as i64); } 62 => self.r(sx(self.heap_end) as i64),
            64 => { self.unhurry(); let (max, count) = (self.ee.mem.read::<u32>(a0 + 4) as i32, self.ee.mem.read::<u32>(a0 + 8) as i32); let i = self.semas.iter().position(|s| !s.used).unwrap_or_else(|| { self.semas.push(Sema::default()); self.semas.len() - 1 }); self.semas[i] = Sema { used: true, count, max, waiters: VecDeque::new() }; self.r(i as i64 + 1); }
            65..=72 => {
                if id0 == 0 || id0 > self.semas.len() || !self.semas[id0 - 1].used { self.r(-1); return; } self.r(a0 as i64); let cur = self.cur; let m = &mut self.semas[id0 - 1];
                match idx {
                    65 => { m.used = false; for w in std::mem::take(&mut m.waiters) { self.threads[w].ctx.r[2].set_d0(!0); self.make_ready(w); } }
                    66 | 67 => match m.waiters.pop_front() { Some(w) => self.make_ready(w), None => m.count += 1 },
                    71 | 72 => if a1 != 0 { let v = [(0, m.count as u32), (4, m.max as u32), (12, m.waiters.len() as u32)]; for (o, v) in v { self.ee.mem.write(a1 + o, v); } },
                    _ if m.count > 0 => m.count -= 1,
                    68 => { m.waiters.push_back(cur); self.threads[cur].wait_sema = id0; self.block(St::Sema); }
                    _ => self.r(-1),
                }
            }
            74 | 76..=79 | 110 | 100 | 104 | 120 => self.r(0), // SetOsdConfigParam, SetOsdConfigParam2, FlushCache, SifSetDChain
            75 => { self.ee.mem.write(a0, osd_config(self.language)); self.r(0); }
            111 => { let cfg = [0, 2 << 6, 2, (osd_config(self.language) >> 16 & 31) as u8]; for k in 0..a1.min(128) { self.ee.mem.write(a0 + k, cfg.get((a2 + k) as usize).copied().unwrap_or(0)); } self.r(0); } // GetOsdConfigParam2(buffer, size, offset): 24-hour clock, day/month/year, no summer time
            CARD_CALL => self.tell(|h, k| h.card(k)), NET_CALL..0x4e40 => self.tell(|h, k| h.net(k, idx - NET_CALL)),
            112 => self.r(self.gs_imr as i64), 113 => { let o = std::mem::replace(&mut self.gs_imr, self.ee.s.r[4].d0()); self.r(o as i64); }
            116 => { if a0 < 256 { self.ee.mem.write(SYSCALL_TABLE + a0 * 4, a1); } self.r(0); } // SetSyscall
            107 => { self.sif_queue.clear(); self.ee_cmd = 0; self.r(0); } // SifStopDma
            118 => self.r(-1), // SifDmaStat: transfers complete immediately
            119 => { for i in 0..a1 { let [src, dst, size] = [0, 4, 8].map(|o| self.ee.mem.read::<u32>(a0 + i * 16 + o)); self.sif_send(src, dst, size); } self.sif_dma += 1; self.r(self.sif_dma); }
            121 => { self.sif_regs.insert(a0, a1); self.r(0); }
            122 => { let v = match a0 { 4 => 0x70000, 2 => IOP_CMD as u32, _ => self.sif_regs.get(&a0).copied().unwrap_or(0) }; self.r(sx(v) as i64); } // SifGetReg: register 2 is the IOP command buffer, 4 the IOP status flags
            124 => { if a0 == 0x10 { let s: u32 = self.ee.mem.read(a1); let t = self.ee.mem.text(s, 512); eprint!("[guest] {t}"); self.r(0); } else { self.r(-1); } } // Deci2Call: no development host is attached; only direct kernel text is shown
            127 => self.r(Memory::RAM_SIZE as i64),
            _ => stop!("unimplemented kernel call {n} from {ra:08x}"),
        }
    }
    // ---- SIF: link to the I/O processor services
    fn sif_send(&mut self, src: u32, dst: u32, size: u32) {
        let (to, n) = (dst as usize & 0x1fffff, size as usize); if to + n > self.iop_ram.len() { stop!("SIF transfer outside IOP memory"); }
        for i in 0..n { self.iop_ram[to + i] = self.ee.mem.read(src + i as u32); } if to == IOP_CMD { self.sif_command(); }
    }
    fn sif_command(&mut self) {
        let p: [u32; 16] = std::array::from_fn(|i| word(&self.iop_ram[IOP_CMD..], i)); let packet = |v: &[u32]| { let mut o = [0; 16]; o[..v.len()].copy_from_slice(v); o[0] = 64; o }; let end = |cid, sd, buf| packet(&[0, 0, 0x80000008, 0, p[4], p[5], p[6], p[7], cid, sd, buf, buf]);
        match p[2] {
            0x80000000 => self.ee_cmd = p[4],        // change receive buffer
            0x80000002 => { if p[3] != 0 { self.sif_queue.push_back(packet(&[0, 0, 0x80000001, 0, 0, 1])); } else { self.ee_cmd = p[4]; } eprintln!("[sif] init opt={} ee-buffer={:08x}", p[3], self.ee_cmd); }
            0x80000003 => { // a rebooted IOP forgets its servers, memory and the EE's receive buffer
                eprintln!("[sif] IOP reset: {}", cut(text(&self.iop_ram, IOP_CMD + 24), 79)); self.servers.clear(); self.sif_queue.clear(); self.sif_regs.clear(); self.iop_heap = 0x190000; self.modules = 0; self.loaded.clear(); self.cdvd_resident = true; self.ee_cmd = 0;
            }
            0x80000009 => { // bind
                let sid = p[8]; let slot = self.servers.iter().position(|s| *s == sid).unwrap_or_else(|| { self.servers.push(sid); eprintln!("[rpc] bind {sid:08x}"); self.servers.len() - 1 }) as u32; if slot >= 24 { stop!("too many RPC servers"); }
                self.sif_queue.push_back(end(0x80000009, 0x1000 + slot * 16, 0x10000 + slot * 0x10000));
            }
            0x8000000a => { // call
                let slot = (p[13].wrapping_sub(0x1000) / 16) as usize; let Some(&sid) = self.servers.get(slot) else { stop!("RPC call to unknown server") }; let at = 0x10000 + slot * 0x10000; let Some(data) = self.iop_ram.get(at..at + p[9] as usize) else { stop!("RPC data outside IOP memory") };
                let data = data.to_vec(); self.rpc(sid, p[8], &data, p[10], p[11] as usize); self.sif_queue.push_back(end(0x8000000a, p[13], 0));
            }
            c => stop!("unimplemented SIF command {c:08x}"),
        }
    }
    fn rpc(&mut self, sid: u32, fun: u32, data: &[u8], out: u32, out_size: usize) {
        // Boot-time services are never polled thousands of times in a row: that means a reply was wrong.
        let key = (sid as u64) << 32 | fun as u64; self.repeat = if key == self.last_call { self.repeat + 1 } else { 0 }; self.last_call = key; if self.repeat > 5000 { stop!("service {sid:08x} function {fun:x} repeated endlessly: reply not accepted"); }
        let mut o = Reply(vec![0; out_size.div_ceil(4)], out_size);
        let _t = matches!(sid, 0xfab2..=0xfab4).then(|| crate::core::spent::on(crate::core::spent::On::File));
        let from = (self.trace_load && matches!(sid, 0xfab2..=0xfab4)).then(crate::sys::now);
        if !self.serve(sid, fun, data, &mut o) { eprintln!("[rpc] call {sid:08x} fn={fun:x} send={:x} recv={out_size:x} : {:02x?}", data.len(), &data[..data.len().min(96)]); stop!("unimplemented I/O service {sid:08x} function {fun:x}"); }
        if let Some(f) = from { let n = crate::sys::now(); eprintln!("[file] at {:.3} s of the game, {:.3} s here: {:.2} ms", self.ee.time() as f64 / 294912000.0, n as f64 / 1e9 % 10000.0, (n - f) as f64 / 1e6); }
        if matches!(sid, 0xfab0 | 0xfab1 | 0xfab5) { self.tell(|h, k| h.sound(k, sid, fun, data)); }
        if self.trace_rpc { let n = (data.len() / 4).min(if sid >> 4 == 0xfab { 64 } else { 12 }); eprintln!("[rpc] {sid:08x} fn={fun:x} in({:x}): {:08x?} out({out_size:x}): {:08x?}", data.len(), (0..n).map(|k| word(data, k)).collect::<Vec<_>>(), &o.0[..o.0.len().min(4)]); }
        if out != 0 && out_size <= o.1 {
            let n = out_size.min(o.0.len().saturating_mul(4));
            if n != 0 && (out & 0x1fffffff) as usize <= Memory::RAM_SIZE as usize && n <= Memory::RAM_SIZE as usize - (out & 0x1fffffff) as usize {
                if let Some(to) = self.ee.mem.bytes(out & 0x1fffffff, n) { to.copy_from_slice(&o.bytes()[..n]); }
            } else { stop!("RPC reply outside memory"); }
        }
    }
    fn log_load(&self, name: &str, what: &str) { eprintln!("[load] {name}: {what}"); }
    /// Main memory for a transfer the program asked for; `None` if it does not fit.
    fn room(&mut self, at: u32, n: usize) -> Option<&mut [u8]> { let at = at & 0x1fffffff; let n = n.min(Memory::RAM_SIZE as usize); let end = (at as usize).checked_add(n)?; if end <= Memory::RAM_SIZE as usize { self.ee.mem.bytes(at, n) } else { None } }
    /// Answers one request; false when the function is not known.
    fn serve(&mut self, sid: u32, fun: u32, data: &[u8], o: &mut Reply) -> bool {
        let i = |k: usize| word(data, k); let iso = self.iso.clone(); let first = |dirs: &[&str], name: &str| dirs.iter().find_map(|d| iso.find(&format!("{d}{name}")));
        match sid {
            0x80000592 => o.put(0, 1),               // drive init
            0x8000059a | 0x8000059c => o.put(0, 2),  // disc ready: complete
            0x80000593 => match fun { 0x03 => o.put(0, 0x14), 0x22 => o.put(0, 1), _ => return false }, // disc type: PS2 DVD; media mode accepted
            0x80000003 => match fun { 1 => { let a = (self.iop_heap + 255) & !255; if a + i(0) > 0x1f0000 { o.put(0, 0); } else { self.iop_heap = a + i(0); o.put(0, a); } } 2 => o.put(0, 0), _ => return false }, // IOP heap
            0x80000006 => match fun { // module loader
                0 | 6 => {
                    let mut path = text(data, 8);
                    if fun == 6 { // the name comes from the .iopmod section of the image the program uploaded
                        path = "(embedded)".into(); let at = i(0) as usize & 0x1fffff; let r32 = |o: usize| self.iop_ram.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap())) as usize; let (sh, n) = (at + r32(at + 32), r32(at + 48) & 0xffff);
                        for k in 0..n.min(32) { if r32(sh + k * 40 + 4) == 0x70000080 { path = "embedded:".to_string() + &cut(text(&self.iop_ram, at + r32(sh + k * 40 + 16) + 26), 32); } }
                    }
                    let n = i(if fun != 0 { 1 } else { 0 }) as usize; let args = &data[260.min(data.len())..(260 + n).min(data.len())]; if let Some(h) = &mut self.host { h.module(&path, args); }
                    eprintln!("[iop] load module {path} args=\"{}\" at={:08x}", String::from_utf8_lossy(args).replace('\0', " "), i(0)); self.modules += 1; o.put(0, self.modules); o.put(1, 0); self.loaded.insert(path, self.modules);
                }
                7 | 8 => { eprintln!("[iop] {} module {}", if fun == 7 { "stop" } else { "unload" }, i(0)); if fun == 8 { self.loaded.retain(|_, m| *m != i(0)); if i(0) == CDVD_MODULE { self.cdvd_resident = false; } } o.put(0, i(0)); o.put(1, 0); }
                9 => { let name = text(data, 8); let id = if name == "cdvd_ee_driver" && self.cdvd_resident { CDVD_MODULE } else { self.loaded.get(&format!("embedded:{name}")).copied().unwrap_or(-202i32 as u32) }; eprintln!("[iop] find module {name} -> {}", id as i32); o.put(0, id); } // resident driver, or "unknown module"
                0xff => o.put(0, 0x30303033),        // "3000": matches the IOP 3.0.0 image the disc boots
                _ => return false,
            },
            0x80000001 => if fun != 0xff { return false; }, // file service: buffers for later replies
            0xbabe => match fun { // game utility driver (UNDERLRD)
                0 => { // getstat: path at 4, 64-byte record at 0x100; 0 = success
                    let path = text(data, 4); let f = iso.len_of(path.split_once(':').map_or(&path, |p| p.1)); eprintln!("[fs] stat {path} -> {}", f.map_or(-1, |n| n as i64)); o.echo(data); o.put(0, if f.is_some() { 0 } else { -2i32 as u32 });
                    if let Some(f) = f { for k in 0..16 { o.put(64 + k, 0); } o.put(64, 0x2124); o.put(66, f as u32); } // regular, read-only
                }
                1 => { // real-time clock: 1 = success, then BCD fields; consoles keep Japan time. PS2RT_CLOCK: fixed, only to compare runs
                    let now = crate::core::stop::env_number("PS2RT_CLOCK").unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())) as i64 + 9 * 3600; let (y, mo, d) = super::memcard::date(now.div_euclid(86400)); let s = now.rem_euclid(86400) as u32;
                    let bcd = |v: u32| v / 10 << 4 | v % 10; o.put(0, 1); o.put(1, bcd(s % 60) << 8 | bcd(s / 60 % 60) << 16 | bcd(s / 3600) << 24); o.put(2, bcd(d as u32) << 8 | bcd(mo as u32) << 16 | bcd((y % 100) as u32) << 24);
                }
                2 => { o.put(0, 1); for k in 0..4 { o.put(1 + k, word(b"0200EC20040614\0\0", k)); } } // console version: 1 = success, then 14 characters; retail European console
                3 => match iso.find("SYSTEM.CNF") { Some(c) if c.len() <= 1024 && o.1 >= 8 + c.len() => { o.put(0, 1); o.put(1, c.len() as u32); o.bytes()[8..8 + c.len()].copy_from_slice(&c); } _ => o.put(0, 0) }, // 1 = success, length, text
                _ => return false,
            },
            0x80001300 => match fun { // controller manager (DBCMAN)
                0x80001363 => o.put(0, 0x320),       // module version 3.20
                0x80001301 => { // open channel: name at 0x14, two guest buffers at 0x28; id returned in word 9, channels are numbered from zero
                    o.echo(data); let s = Socket { name: cut(text(data, 20), 16), kind: i(0), port: i(1), slot: i(2), buf: [i(10) & 0x1fffffff, i(11) & 0x1fffffff], count: 0 }; let id = self.sockets.len() as u32; o.put(9, id);
                    eprintln!("[dbc] open {} type={} port={} slot={} buffers={:08x},{:08x} -> {id}", s.name, s.kind, s.port, s.slot, i(10), i(11)); self.sockets.push(s); self.publish_sockets();
                }
                0x80001304 => { self.pad_status = i(1) & 0x1fffffff; o.put(0, 1); self.publish_sockets(); } // guest table: 1 for each channel with a device
                0x80001303 => { o.echo(data); o.put(1, self.slot(i(0)).unwrap_or(-12i32 as u32)); } // device behind a channel
                0x8000131a => { // question to the controller driver (DS2O_D): code in word 1; length in word 2, data from word 3, result in word 35
                    o.echo(data); if self.slot(i(0)).is_none() { o.put(35, -23i32 as u32); return true; }
                    let v = match i(1) { 0x0101800c => [1, 1], 0x01038002 => [1, 3], 0x01028002 => [4, !0], _ => return false }; o.put(2, v[0]); o.put(3, v[1]); o.put(35, 1); // state: stable; motors present: both; which inputs exist: all of a DualShock 2
                }
                _ => return false,
            },
            0x8000131e | 0x8000131f => { // order to the controller driver, sent without waiting
                o.echo(data); let Some(slot) = self.slot(i(0)) else { o.put(35, -23i32 as u32); return true; }; if i(1) != 0x0103400b || i(4) != 2 || data[22] != 3 { return false; }
                self.input.rumble(slot, data[20] & 1 != 0, data[20] >> 1 | data[21] << 7); o.put(35, 1); // motors: bit 0 small, next 8 bits large
            }
            0xfab1 => { let c = i(0) >> 16; o.echo(data); if c == 13 { o.put(1, 4); o.put(2, 0); } else if c > 21 { return false; } } // sound loader (OVERLRD2): 16-bit command at offset 2; 13 = driver version, every other command is answered through the status block
            0xfab0 | 0xfab5 => o.echo(data),         // sound player, stream player: the disc's driver does the work (see src/iop)
            0x50494c42 => match fun { 0x10 => o.put(2, 0x010a0800), 0x17 if o.1 == 0 => {} _ => return false }, // USB headset driver (LGAUD) 1.10: no headset is attached, so its notification buffer never receives anything
            0x80000211 => return fun == 1,           // USB keyboard driver: none attached (the PC keyboard acts as a controller), every count stays zero
            0xfab2 => { // plain file read (the icon shown beside the saves): address at 4, size limit at 12, name at 16
                if fun != 4 { return false; } let name = cut(text(data, 16), 16); let f = first(&["DRIVERS/", "CNF/", "RES/", ""], &name).unwrap_or_default(); let f = &f[..f.len().min(i(3) as usize)]; let n = match self.room(i(1), f.len()) { Some(b) => { b.copy_from_slice(&f); f.len() } None => 0 };
                self.log_load(&name, &format!("{n} bytes")); o.echo(data);
            }
            0xfab4 => { // single file loader (OVERLRD2): address, section, size limit, name at 32; result in the upper half of word 0: 0 = done, 1 = error
                if fun != 0 || o.0.len() < 4 { return false; } let name = cut(text(data, 32), 48); let (to, sec, limit) = (i(1), i(2), i(3) as usize); o.echo(data); const ERROR: u32 = 1 << 16;
                if sec <= 0x3fffffff { // one section of a sector-aligned file: 512 start sectors, then 512 sizes
                    let file = format!("STR/{}.STR", short_name(&name)); let part = iso.part(&file, 0, 4096).filter(|f| sec < 512 && f.len() >= 4096).and_then(|f| { let (at, n) = (word(&f, sec as usize) as usize * 2048, word(&f, 512 + sec as usize) as usize); if n != 0 { iso.part(&file, at, n).filter(|p| p.len() == n) } else { None } });
                    let ok = part.as_ref().is_some_and(|p| self.room(to, p.len()).is_some_and(|b| { b.copy_from_slice(p); true })); let n = part.map_or(0, |p| p.len()); self.log_load(&format!("{file} section {sec}"), &if ok { format!("{n} bytes") } else { "not found".into() }); o.put(0, if ok { 0 } else { ERROR }); if ok { o.put(3, n as u32); }
                } else if sec >> 30 == 1 { // part of a file, position in 32 KB units
                    let block = sec & 0x3fffffff; let f = iso.part(&format!("STR/{name}"), (block as usize) << 15, limit).unwrap_or_default(); let n = match self.room(to, f.len()) { Some(b) => { b.copy_from_slice(&f); f.len() } None => 0 };
                    if block == 0 && name.to_ascii_uppercase().ends_with(".M2V") { crate::films::started(&name); } if block == 0 || n == 0 { self.log_load(&format!("{name} from block {block}"), &format!("{n} bytes")); } o.put(0, if n != 0 { 0 } else { ERROR }); o.put(3, n as u32);
                } else {
                    let f = first(&["TEXT/", "STR/", "RES/", ""], &name); let d = f.as_ref().map(|f| crate::core::lzo::expand_archive(f)).unwrap_or_default(); let fits = f.is_some() && d.len() <= limit && self.room(to, d.len()).is_some_and(|b| { b.copy_from_slice(&d); true });
                    self.log_load(&name, &if f.is_none() { "not found".into() } else if fits { format!("{} bytes", d.len()) } else { "larger than the guest buffer".into() }); o.put(0, if fits { 0 } else { ERROR }); o.put(3, if fits { d.len() as u32 } else { 0 });
                }
            }
            0xfab3 => { // data loader (OVERLRD2): archive objects, one per request; native code asks for 64 bytes back, game code for 32
                if fun > 2 || o.0.len() < 4 { return false; } o.echo(data);
                if fun == 0 {
                    let name = cut(text(data, 16), 16); let Some(f) = first(&["CGO/", "DGO/"], &name) else { self.log_load(&name, "not found"); self.loader = Loader { name, ..Default::default() }; o.put(0, 1 << 16); return true; };
                    let d = crate::core::lzo::expand_archive(&f); let left = word(&d, 0); self.log_load(&name, &format!("{} bytes, {left} objects", d.len())); self.loader = Loader { name, data: d, pos: 64, left, ..Default::default() };
                } else if fun == 2 { self.loader = Loader::default(); o.put(0, 3 << 16); return true; } // cancelled
                self.loader.buf = [i(1), i(2)]; self.loader.top = i(3); self.load_next(o); // the driver takes all three again with every request
            }
            0x80000400 => return self.card_service(fun, data, o),
            _ => return false,
        }
        true
    }
    /// Memory card: requests carry (fd, port, slot, size, offset, origin, buffer, param, 16 bytes) or (port, slot, flags, count, table, name).
    fn card_service(&mut self, fun: u32, data: &[u8], o: &mut Reply) -> bool {
        use super::memcard::NO_ENTRY;
        let i = |k: usize| word(data, k); let named = data.len() > 0x100; let port = if named { i(0) } else { i(1) }; let name = if named { text(data, 20) } else { String::new() }; let there = self.card.present() && port & 0xffff == 0; let fd = i(0) as i32;
        if fun == 0xfe { o.put(0, 0); o.put(1, 0x210); o.put(2, 0x230); return true; } // init: mcserv and mcman versions
        fn at(k: &mut Kernel, a: u32, n: usize) -> &mut [u8] { match k.room(a, n) { Some(b) => b, None => stop!("memory card buffer outside memory") } }
        let read = |k: &mut Kernel, to: u32| match k.card.read(fd, i(3)) { Ok(d) => { at(k, to, d.len()).copy_from_slice(&d); k.flush(); d.len() as i32 } Err(e) => { k.flush(); e } };
        let r = match fun {
            0x01 => { let (r, room) = if there { self.card.info() } else { (-11, 0) }; let to = i(7); if to != 0 { for (a, v) in [(0, if there { 2 } else { 0 }), (4, room), (144, there as u32)] { at(self, to + a, 4).copy_from_slice(&v.to_le_bytes()); } } r } // type, room in KB, formatted
            0x02 => if there { self.card.open(&name, i(2)) } else { NO_ENTRY }, 0x03 => self.card.close(fd), 0x04 => self.card.seek(fd, i(4) as i32, i(5)), 0x0a => self.card.flush(fd),
            0x05 => { let r = read(self, i(6)); if i(7) != 0 { at(self, i(7), 16).fill(0); } r } // no loose ends to copy afterwards
            0x06 => { let mut d = data[32..32 + i(5).min(16) as usize].to_vec(); if i(3) != 0 { d.extend_from_slice(at(self, i(6), i(3) as usize)); } self.card.write(fd, &d) }
            // read without waiting, used at start-up only: the real driver calls the program back with each piece, and the program copies it to the address it keeps here
            0x16 => { if self.ee.mem.read::<u32>(0x10492c) != 0xac519240 { return false; } let to = self.ee.mem.read(0x1f9240); read(self, to) }
            0x0c => if there { self.card.change(&name) } else { NO_ENTRY },
            0x0d => match if there { self.card.list(&name, i(2) & 0xffff != 0, i(3)) } else { Err(NO_ENTRY) } { Ok(e) => { let b = e.concat(); if !b.is_empty() { at(self, i(4), b.len()).copy_from_slice(&b); } e.len() as i32 } Err(e) => e },
            0x0e => if there && i(2) & 0x10 != 0 { let to = text(&at(self, i(4), 64)[32..], 0); self.card.rename(&name, &to) } else { 0 }, // dates and attributes are not kept
            0x0f => if there { self.card.remove(&name) } else { NO_ENTRY },
            _ => return false,
        };
        if self.trace_card { eprintln!("[mc] {:.2} fn={fun:x} port={port} {name} flags={:x} size={} offset={} -> {r}", self.ee.time() as f64 / 294.912e6, i(2), i(3), i(4) as i32); }
        o.put(0, r as u32); true
    }
    /// Result codes in the upper half of word 0: 0 = last object, 1 = error, 2 = more follow. Word 1 = object address.
    fn load_next(&mut self, o: &mut Reply) {
        let mut l = std::mem::take(&mut self.loader); if l.left == 0 || l.pos + 64 > l.data.len() { o.put(0, 1 << 16); self.loader = l; return; }
        let size_word = l.data.get(l.pos..l.pos + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0);
        let Some(extra) = (size_word as usize).checked_add(15) else { stop!("archive object size overflows {}", l.name) };
        let len = 64usize.saturating_add(extra & !15);
        let Some(object) = l.data.get(l.pos..l.pos.saturating_add(len)) else { stop!("archive object overruns {}", l.name) };
        let last = l.left == 1; let to = (if last { l.top } else { l.buf[l.turn] }) & 0x1fffffff; l.turn ^= 1; // the final object goes to the heap top, where the program links it in place
        match self.room(to, len) { Some(b) => b.copy_from_slice(object), None => stop!("archive object outside memory") } l.pos += len; l.left -= 1; self.flush(); o.put(0, if last { 0 } else { 2 << 16 }); o.put(1, to);
        if last { l.data = vec![]; self.archives.insert(l.name.to_ascii_uppercase()); } self.loader = l;
    }
    // ---- controllers
    /// Player whose controller is behind a channel, if it is plugged in.
    fn slot(&self, id: u32) -> Option<u32> { self.sockets.get(id as usize).filter(|s| s.kind == CONNECTED && s.port == 1 && self.input.present(s.slot)).map(|s| s.slot) }
    fn publish_sockets(&mut self) { if self.pad_status != 0 { for i in 0..32 { let v = self.slot(i).is_some() as u32; self.ee.mem.write(self.pad_status + i * 4, v); } } }
    /// Once per vertical blank the disc's driver sends each controller's state into one of two buffers, in turn; a growing count marks the newest.
    fn publish_pads(&mut self) {
        self.input.listen(self.ee.time()); self.input.update(); let two = self.input.present(1); if two != self.second { self.second = two; self.publish_sockets(); }
        for id in 0..self.sockets.len() {
            let Some(slot) = self.slot(id as u32) else { continue }; let mut b = [0u8; 128]; b[..5].copy_from_slice(&[1, 22, 18, 4, 1]); // stable; 18 bytes of data then 4 describing the available inputs; last exchange succeeded
            let mut p = self.input.read(slot, self.ee.time()); self.tell(|h, k| h.pad(k, slot, &mut p)); b[28..46].copy_from_slice(&p.raw()); b[46..50].fill(0xff); let s = &mut self.sockets[id]; b[124..].copy_from_slice(&s.count.to_le_bytes()); let to = s.buf[(s.count & 1) as usize]; s.count += 1; self.ee.mem.copy_in(to, &b);
        }
    }
}
