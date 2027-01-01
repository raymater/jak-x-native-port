//! The console's second processor, reduced to what the disc's own sound driver needs. It runs that driver exactly as found
//! on the disc, receives the game's sound commands and produces the sound. The only thing the game gets back is the driver's
//! status block, exactly as on the console.
use super::spu2::Spu2;
use crate::core::iso::Iso;
use crate::core::stop::env;
use crate::input::haptics;
use crate::stop;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
const CYCLES: u64 = 768; // per sample: 36.864 MHz / 48 kHz
const HZ: u64 = 36864000;
const TRAP: u32 = 0x3f000000;
const RETURN: u32 = 0x1ffff0;
const RPC_RETURN: u32 = 0x1ffff4;
const RAM: usize = 2 << 20;
#[derive(Clone, Copy, PartialEq, Debug)]
enum St { Dormant, Ready, Wait, Sleep, Delay, Rpc, Vblank }
#[derive(Clone, Copy)]
struct Regs { r: [u32; 32], hi: u32, lo: u32, pc: u32, npc: u32, masked: bool } // masked: interrupts held back by the running thread
impl Default for Regs { fn default() -> Self { Regs { r: [0; 32], hi: 0, lo: 0, pc: 0, npc: 4, masked: false } } }
#[derive(Clone)]
struct Thread { used: bool, regs: Regs, st: St, entry: u32, stack: u32, size: u32, gp: u32, prio: i32, base: i32, wakeups: u32, obj: u32, bits: u32, mode: u32, result: u32, due: u64 }
impl Default for Thread { fn default() -> Self { Thread { used: false, regs: Regs::default(), st: St::Dormant, entry: 0, stack: 0, size: 0, gp: 0, prio: 0, base: 0, wakeups: 0, obj: 0, bits: 0, mode: 0, result: 0, due: 0 } } }
#[derive(Default, Clone)]
struct Sema { used: bool, count: i32, max: i32, wait: VecDeque<usize> }
#[derive(Default, Clone)]
struct Flag { used: bool, bits: u32, wait: VecDeque<usize> }
#[derive(Default, Clone)]
struct Mail { used: bool, mail: VecDeque<u32>, wait: VecDeque<usize> }
#[derive(Clone, Copy, PartialEq)]
enum What { Irq(u32), Call(u32, u32), Dma(u32), Timer(usize) }
#[derive(Clone, Copy, Default)]
struct Timer { used: bool, on: bool, period: f64, fun: u32, arg: u32, compare: u32, plain: bool } // plain: set by hand, interrupts again and again
struct Server { sid: u32, fun: u32, buf: u32, queue: u32 }
struct Request { fun: u32, data: Vec<u8>, to: usize }
/// The line each of the hardware timers interrupts by.
const LINES: [u32; 7] = [0, 4, 5, 6, 14, 15, 16];
/// The console's system modules the driver calls.
#[derive(Clone, Copy, PartialEq)]
enum Lib { Thread, Sema, Event, Mail, Memory, Interrupt, C, SifCmd, Sif, Disc, Timer, Core, Stdio, Vblank, File, Other }
fn library(n: &str) -> Lib { match n { "thbase" => Lib::Thread, "thsemap" => Lib::Sema, "thevent" => Lib::Event, "thmsgbx" => Lib::Mail, "sysmem" => Lib::Memory, "intrman" => Lib::Interrupt, "sysclib" => Lib::C, "sifcmd" => Lib::SifCmd, "sifman" => Lib::Sif, "cdvdman" => Lib::Disc, "timrman" => Lib::Timer, "loadcore" => Lib::Core, "stdio" => Lib::Stdio, "vblank" => Lib::Vblank, "ioman" => Lib::File, _ => Lib::Other } }
struct Import { name: String, lib: Lib, id: u32 }
pub struct Iop {
    iso: Arc<Iso>, pub spu: Spu2, ram: Box<[u8; RAM]>, pad: [u8; 0x400], hw: HashMap<u32, u32>, cpu: Regs, threads: Vec<Thread>, ready: BTreeMap<i32, VecDeque<usize>>, cur: usize, intr: bool, resched: bool,
    semas: Vec<Sema>, flags: Vec<Flag>, boxes: Vec<Mail>, events: Vec<(u64, What)>, timers: [Timer; 7], handlers: HashMap<u32, (u32, u32)>, enabled: HashMap<u32, bool>,
    servers: Vec<Server>, requests: VecDeque<Request>, imports: Vec<Import>, exports: HashMap<String, Vec<u32>>, free: BTreeMap<u32, u32>, used: BTreeMap<u32, u32>, intr_stack: u32, now: u64, looked: u64, made: u64, instr: u64, due: u64, out: Vec<i16>,
    busy: Option<usize>,
    pub to_main: Vec<(u32, Vec<u8>)>,            // blocks of memory sent to the main processor
    trace: bool, trace_game: bool,               // PS2RT_TRACE_IOP; "game": only what the game sends and receives
}
/// A free place in one of the tables of kernel objects; number 0 is never given.
fn place<T: Default>(list: &mut Vec<T>, free: impl Fn(&T) -> bool) -> usize { match (1..list.len()).find(|i| free(&list[*i])) { Some(i) => { list[i] = T::default(); i } None => { list.push(T::default()); list.len() - 1 } } }
fn matches(have: u32, want: u32, mode: u32) -> bool { if mode & 1 != 0 { have & want != 0 } else { have & want == want } }
impl Iop {
    pub fn new(iso: Arc<Iso>) -> Iop {
        let t = env("PS2RT_TRACE_IOP"); let bottom = 0x10000;
        Iop { iso, spu: Spu2::new(), ram: vec![0; RAM].into_boxed_slice().try_into().unwrap(), pad: [0; 0x400], hw: HashMap::new(), cpu: Regs::default(), threads: vec![Thread::default()], ready: BTreeMap::new(), cur: 0, intr: false, resched: false, semas: vec![Sema::default()], flags: vec![Flag::default()], boxes: vec![Mail::default()], events: vec![], timers: Default::default(), handlers: HashMap::new(), enabled: HashMap::new(),
            servers: vec![], requests: VecDeque::new(), imports: vec![], exports: HashMap::new(), free: BTreeMap::from([(bottom, 0x1f0000 - bottom - 0x4000)]), used: BTreeMap::new(), intr_stack: 0x1efff0, now: 0, looked: 0, made: 0, instr: 0, due: 0, out: vec![], busy: None, to_main: vec![], trace: t.as_deref().is_some_and(|t| t != "game"), trace_game: t.is_some() }
    }
    #[cold] fn stop(&self, why: &str) -> ! { stop!("{why} (sound processor pc={:06x} ra={:06x} thread={})", self.cpu.pc, self.cpu.r[31], self.cur) }
    fn seconds(&self) -> f64 { self.now as f64 / HZ as f64 }
    fn text(&self, a: u32) -> Vec<u8> { let m = &self.ram[a as usize & 0x1fffff..]; m[..m.iter().position(|c| *c == 0).unwrap_or(m.len())].to_vec() }
    fn put_text(&mut self, a: u32, s: &[u8]) { self.room(a, s.len() as u32 + 1).copy_from_slice(&[s, &[0]].concat()); }
    fn room(&mut self, a: u32, n: u32) -> &mut [u8] { let a = a as usize & 0x1fffff; if a + n as usize > RAM { self.stop("copy outside memory"); } &mut self.ram[a..a + n as usize] }
    // ---- memory
    fn irqs(&mut self) { for _ in 0..std::mem::take(&mut self.spu.irqs) { self.events.push((self.now, What::Irq(9))); } }
    /// The driver reads the places of the left and right voices one after the other, and restarts the stream, with a silence of a whole
    /// picture, when they differ by one block. Places read together are therefore those of one and the same instant.
    #[inline(never)] fn hw_read(&mut self, a: u32) -> u32 { if (0x1f900000..0x1f900800).contains(&a) { let place = (0x1c0..0x2e0).contains(&(a & 0x3ff)); if !place || self.now >= self.looked + 2048 { self.sound(); if place { self.looked = self.now; } } let v = self.spu.read(a & 0x7ff); self.irqs(); return v as u32; } self.hw.get(&a).copied().unwrap_or(0) }
    #[inline(never)] fn hw_write(&mut self, a: u32, v: u32) {
        if (0x1f900000..0x1f900800).contains(&a) { self.sound(); self.spu.write(a & 0x7ff, v as u16); self.irqs(); return; } self.hw.insert(a, v);
        if (a == 0x1f8010c8 || a == 0x1f801508) && v & 0x01000000 != 0 { // sound memory transfer
            let core = (a == 0x1f801508) as u32; let b = a & !15; let bcr = self.hw_read(b + 4); let bytes = (bcr & 0xffff) * (bcr >> 16).max(1) * 4; let at = self.hw_read(b); self.sound();
            let from = at as usize & 0x1fffff; if from + bytes as usize > RAM { self.stop("sound transfer outside memory"); } if self.trace { eprintln!("[spu] {:.3} core {core} {} {bytes} bytes from {from:06x}", self.seconds(), if v & 1 != 0 { "takes" } else { "gives" }); }
            self.spu.transfer(core as usize, &mut self.ram[from..from + bytes as usize], v & 1 != 0); self.irqs(); self.hw.insert(b, at + bytes); self.events.push((self.now + 200 + bytes as u64 / 4, What::Dma(core)));
        }
    }
    /// Plain memory at an address without its segment bits; `None` for devices.
    #[inline(always)] fn plain(&mut self, a: u32) -> Option<&mut [u8]> { if a < 0x800000 { Some(&mut self.ram[a as usize & 0x1fffff..]) } else if (0x1f800000..0x1f800400).contains(&a) { Some(&mut self.pad[a as usize & 0x3ff..]) } else { None } }
    #[inline(always)] fn rd8(&mut self, a: u32) -> u32 { self.plain(a & 0x1fffffff).map_or(0, |m| m[0] as u32) }
    #[inline(always)] fn wr8(&mut self, a: u32, v: u32) { if let Some(m) = self.plain(a & 0x1fffffff) { m[0] = v as u8; } }
    #[inline(always)] fn rd16(&mut self, a: u32) -> u32 { let a = a & 0x1fffffff; if a & 1 != 0 { self.stop("odd address"); } if let Some(m) = self.plain(a) { return u16::from_le_bytes([m[0], m[1]]) as u32; } if a >= 0x1f900000 { self.hw_read(a) & 0xffff } else { self.hw_read(a & !3) >> ((a & 2) * 8) & 0xffff } }
    fn wr16(&mut self, a: u32, v: u32) {
        let a = a & 0x1fffffff; if a & 1 != 0 { self.stop("odd address"); } if let Some(m) = self.plain(a) { m[..2].copy_from_slice(&(v as u16).to_le_bytes()); return; }
        if a >= 0x1f900000 { self.hw_write(a, v & 0xffff); } else { let (w, k) = (a & !3, (a & 2) * 8); let old = self.hw_read(w); self.hw_write(w, (old & (0xffff0000 >> k)) | (v & 0xffff) << k); }
    }
    #[inline(always)] fn rd32(&mut self, a: u32) -> u32 { let a = a & 0x1fffffff; if a & 3 != 0 { self.stop("unaligned address"); } if let Some(m) = self.plain(a) { return u32::from_le_bytes([m[0], m[1], m[2], m[3]]); } let v = self.hw_read(a); if (0x1f900000..0x1f900800).contains(&a) { v | self.hw_read(a + 2) << 16 } else { v } }
    #[inline(always)] fn wr32(&mut self, a: u32, v: u32) { let a = a & 0x1fffffff; if a & 3 != 0 { self.stop("unaligned address"); } if let Some(m) = self.plain(a) { m[..4].copy_from_slice(&v.to_le_bytes()); return; } if (0x1f900000..0x1f900800).contains(&a) { self.hw_write(a, v & 0xffff); self.hw_write(a + 2, v >> 16); } else { self.hw_write(a, v); } }
    /// Argument `i` of the routine being called: four registers, then the stack.
    fn arg(&mut self, i: u32) -> u32 { if i < 4 { self.cpu.r[4 + i as usize] } else { self.rd32(self.cpu.r[29] + i * 4) } }
    /// First fit from the bottom, last fit from the top, or a fixed place; 0 if there is none.
    fn alloc(&mut self, size: u32, top: bool, fixed: u32) -> u32 {
        let size = (size + 255) & !255; if size == 0 { return 0; } let mut it = self.free.iter().map(|(a, n)| (*a, *n)); let fits = |b: &(u32, u32)| b.1 >= size;
        let Some(((a, n), at)) = (if fixed != 0 { it.find(|b| b.0 <= fixed && fixed + size <= b.0 + b.1).map(|b| (b, fixed)) } else if top { it.rfind(fits).map(|b| (b, b.0 + b.1 - size)) } else { it.find(fits).map(|b| (b, b.0)) }) else { return 0 };
        self.free.remove(&a); if at > a { self.free.insert(a, at - a); } if at + size < a + n { self.free.insert(at + size, a + n - at - size); } self.used.insert(at, size); at
    }
    // ---- instructions
    /// A routine of the console's system, done here.
    #[inline(never)] fn trap(&mut self, op: u32) { let ra = self.cpu.r[31]; self.cpu.pc = ra; self.cpu.npc = ra + 4; self.call(op as usize & 0xffffff); self.cpu.r[0] = 0; }
    /// One instruction. Part of the loops that run it: called as a function it would cost more than what most instructions do.
    /// Where the program is goes in and comes out by hand (`self.cpu` is only told by the loops, when they end or hand over).
    #[inline(always)] fn step(&mut self, pc: u32, next: u32) -> (u32, u32) {
        let op = unsafe { self.ram.as_ptr().add(pc as usize & 0x1ffffc).cast::<u32>().read_unaligned() }; self.instr += 1; // never outside: the mask leaves room for one word
        if op >> 24 == TRAP >> 24 { self.trap(op); return (self.cpu.pc, self.cpu.npc); }
        let mut then = next.wrapping_add(4); let (s, t, d, sh) = ((op >> 21 & 31) as usize, (op >> 16 & 31) as usize, (op >> 11 & 31) as usize, op >> 6 & 31); let (ui, si) = (op & 0xffff, op as i16 as i32); let (a, b) = (self.cpu.r[s], self.cpu.r[t]); let at = a.wrapping_add(si as u32); let k = (at & 3) * 8;
        let jump = (pc & 0xf0000000) | (op & 0x3ffffff) << 2; let taken = pc.wrapping_add(4).wrapping_add((si as u32) << 2);
        match op >> 26 {
            0 => { let c = &mut self.cpu; let v = match op & 63 {
                0 => b << sh, 2 => b >> sh, 3 => (b as i32 >> sh) as u32, 4 => b << (a & 31), 6 => b >> (a & 31), 7 => (b as i32 >> (a & 31)) as u32,
                8 => { return (next, a); } 9 => { then = a; pc + 8 }
                16 => c.hi, 17 => { c.hi = a; return (next, then); } 18 => c.lo, 19 => { c.lo = a; return (next, then); }
                24 => { let v = a as i32 as i64 * b as i32 as i64; c.lo = v as u32; c.hi = (v >> 32) as u32; return (next, then); } 25 => { let v = a as u64 * b as u64; c.lo = v as u32; c.hi = (v >> 32) as u32; return (next, then); }
                26 => { (c.lo, c.hi) = if b == 0 { (if (a as i32) < 0 { 1 } else { !0 }, a) } else { ((a as i32).wrapping_div(b as i32) as u32, (a as i32).wrapping_rem(b as i32) as u32) }; return (next, then); }
                27 => { (c.lo, c.hi) = if b == 0 { (!0, a) } else { (a / b, a % b) }; return (next, then); }
                32 | 33 => a.wrapping_add(b), 34 | 35 => a.wrapping_sub(b), 36 => a & b, 37 => a | b, 38 => a ^ b, 39 => !(a | b), 42 => ((a as i32) < b as i32) as u32, 43 => (a < b) as u32,
                _ => { c.pc = pc; self.stop("unknown instruction") }
            }; c.r[d] = v; }
            1 => { if t & 16 != 0 { self.cpu.r[31] = pc + 8; } if ((a as i32) < 0) != (t & 1 != 0) { then = taken; } }
            2 => then = jump, 3 => { self.cpu.r[31] = pc + 8; then = jump; }
            4 => if a == b { then = taken; }, 5 => if a != b { then = taken; }, 6 => if a as i32 <= 0 { then = taken; }, 7 => if a as i32 > 0 { then = taken; },
            8 | 9 => self.cpu.r[t] = at, 10 => self.cpu.r[t] = ((a as i32) < si) as u32, 11 => self.cpu.r[t] = (a < si as u32) as u32, 12 => self.cpu.r[t] = a & ui, 13 => self.cpu.r[t] = a | ui, 14 => self.cpu.r[t] = a ^ ui, 15 => self.cpu.r[t] = ui << 16,
            16 => if s == 0 { self.cpu.r[t] = 0; }, // status register: nothing reads it for effect
            32 => self.cpu.r[t] = self.rd8(at) as i8 as u32, 33 => self.cpu.r[t] = self.rd16(at) as i16 as u32, 35 => self.cpu.r[t] = self.rd32(at), 36 => self.cpu.r[t] = self.rd8(at), 37 => self.cpu.r[t] = self.rd16(at),
            34 => { let v = self.rd32(at & !3); self.cpu.r[t] = (b & (0x00ffffff >> k)) | v << (24 - k); } 38 => { let v = self.rd32(at & !3); self.cpu.r[t] = if k != 0 { (b & (0xffffff00 << (24 - k))) | v >> k } else { v }; }
            40 => self.wr8(at, b), 41 => self.wr16(at, b), 43 => self.wr32(at, b),
            42 => { let v = self.rd32(at & !3); self.wr32(at & !3, (v & if k == 24 { 0 } else { 0xffffff00 << k }) | b >> (24 - k)); } 46 => { let v = self.rd32(at & !3); self.wr32(at & !3, (v & ((1 << k) - 1)) | b << k); }
            _ => { self.cpu.pc = pc; self.stop("unknown instruction"); }
        }
        self.cpu.r[0] = 0; (next, then)
    }
    // ---- threads and time
    fn make_ready(&mut self, id: usize) { let t = &mut self.threads[id]; t.st = St::Ready; let p = t.prio; self.ready.entry(p).or_default().push_back(id); if self.cur == 0 || p < self.threads[self.cur].prio { self.resched = true; } }
    fn block(&mut self, st: St) { if self.intr || self.cur == 0 { self.stop("waiting inside an interrupt"); } self.threads[self.cur].st = st; self.resched = true; }
    /// The most urgent thread runs; a running one is only replaced by a more urgent one.
    #[inline(never)] fn pick(&mut self) {
        self.resched = false; if self.cur != 0 { let t = &mut self.threads[self.cur]; t.regs = self.cpu; if t.used && t.st == St::Ready { self.ready.entry(t.prio).or_default().push_front(self.cur); } }
        self.cur = self.ready.values_mut().find_map(|q| q.pop_front()).unwrap_or(0); if self.cur != 0 { self.cpu = self.threads[self.cur].regs; }
    }
    /// Runs a routine at interrupt level, to its end. Time goes on here too: the driver measures pauses inside interrupts.
    #[inline(never)] fn guest(&mut self, fun: u32, a0: u32) -> u32 {
        let (keep, was, sp) = (self.cpu, self.intr, self.intr_stack); self.intr = true; self.intr_stack -= 0x800; let c = &mut self.cpu; c.masked = false; c.r[4] = a0; c.r[5] = 0; c.r[29] = self.intr_stack + 0x700; c.r[31] = RETURN; c.pc = fun; c.npc = fun + 4;
        let mut n = 0; let mut at = (fun, fun + 4); while at.0 != RETURN { n += 1; if n > 20_000_000 { self.stop("sound interrupt does not end"); } at = self.step(at.0, at.1); self.now += 1; }
        let v = self.cpu.r[2]; self.cpu = keep; self.intr = was; self.intr_stack = sp; v
    }
    fn fire(&mut self, irq: u32) { if self.enabled.get(&irq) == Some(&true) { if let Some(&(f, a)) = self.handlers.get(&irq) { self.guest(f, a); } } }
    /// Brings the sound up to the present.
    #[inline(never)] fn sound(&mut self) { let due = self.now / CYCLES; let felt = haptics::wanted(); self.spu.effects = felt.then_some([0; 2]); while self.made < due { let s = self.spu.sample(); if let Some(e) = self.spu.effects { haptics::push(e); } self.made += 1; self.out.extend_from_slice(&s); if self.spu.irqs != 0 { self.irqs(); } } }
    /// The next moment something is planned, at the latest `end`.
    fn next(&self, end: u64) -> u64 { let e = self.events.iter().map(|e| e.0); let t = self.threads.iter().skip(1).filter(|t| t.used && t.st == St::Delay).map(|t| t.due); e.chain(t).fold(end, u64::min) }
    fn until(&mut self, end: u64) {
        while self.now < end {
            let mut next = self.next(end);
            if next <= self.now {
                for i in 1..self.threads.len() { let t = &self.threads[i]; if t.used && t.st == St::Delay && t.due <= self.now { self.make_ready(i); } }
                if self.cur == 0 || !self.cpu.masked {
                    let mut i = 0; while i < self.events.len() { if self.events[i].0 > self.now { i += 1; continue; } let (at, what) = self.events.remove(i);
                        match what {
                            What::Irq(n) => self.fire(n), What::Call(f, a) => { self.guest(f, a); } What::Dma(c) => { let v = self.hw.entry(if c != 0 { 0x1f801508 } else { 0x1f8010c8 }).or_default(); *v &= !0x01000000; self.fire(if c != 0 { 40 } else { 36 }); }
                            What::Timer(n) if self.timers[n].plain => { let t = self.timers[n]; if t.on { self.fire(LINES[n]); self.events.push((at + ((t.compare as f64 * t.period) as u64).max(64), what)); } }
                            What::Timer(n) => { let t = self.timers[n]; if t.on { let c = self.guest(t.fun, t.arg); if c != 0 { self.events.push((at + ((c as f64 * self.timers[n].period) as u64).max(64), what)); } else { self.timers[n].on = false; } } }
                        } }
                } else { next = self.now + 16; }
            }
            if self.resched || self.cur == 0 { self.pick(); } if self.cur == 0 { self.now = self.now.max(self.next(end)); continue; } if next <= self.now { continue; }
            let mut from = self.instr; let mut room = next - self.now; let pending = self.events.len(); let mut at = (self.cpu.pc, self.cpu.npc);
            while !self.resched && self.instr - from < room && self.events.len() == pending {
                if at.0 == RPC_RETURN { (self.cpu.pc, self.cpu.npc) = at; self.serve(); at = (self.cpu.pc, self.cpu.npc); continue; } if at.0 == RETURN { self.threads[self.cur].st = St::Dormant; self.resched = true; break; }
                at = self.step(at.0, at.1); if self.instr & 63 == 0 { self.now += 64; from += 64; room = next.saturating_sub(self.now); }
            }
            (self.cpu.pc, self.cpu.npc) = at; self.now = self.now.wrapping_add(self.instr.wrapping_sub(from));
        }
    }
    /// Advances time and appends stereo samples.
    pub fn run(&mut self, samples: u64, out: &mut Vec<i16>) { std::mem::swap(&mut self.out, out); self.due += samples * CYCLES; self.until(self.due); self.sound(); std::mem::swap(&mut self.out, out); }
    /// The picture ends: threads waiting for it go on.
    pub fn vblank(&mut self) { for i in 1..self.threads.len() { if self.threads[i].used && self.threads[i].st == St::Vblank { self.threads[i].regs.r[2] = 0; self.make_ready(i); } } }
    /// A server thread takes its next request.
    #[inline(never)] fn serve(&mut self) {
        let queue = self.threads[self.cur].obj; self.busy = None; let c = &mut self.cpu;
        if let Some(i) = self.requests.iter().position(|q| self.servers[q.to].queue == queue) {
            let q = self.requests.remove(i).unwrap(); self.busy = Some(self.cur); let s = &self.servers[q.to]; c.r[4] = q.fun; c.r[5] = s.buf; c.r[6] = q.data.len() as u32; c.r[31] = RPC_RETURN; c.pc = s.fun; c.npc = s.fun + 4; let to = s.buf; self.room(to, q.data.len() as u32).copy_from_slice(&q.data); return;
        }
        c.pc = RPC_RETURN; c.npc = RPC_RETURN + 4; self.block(St::Rpc);
    }
    pub fn rpc(&mut self, sid: u32, fun: u32, data: Vec<u8>) {
        if self.trace_game { eprintln!("[game] {:.3} {sid:x} ({} bytes){}", self.seconds(), data.len(), data.chunks_exact(4).take(64).map(|w| format!(" {:x}", u32::from_le_bytes(w.try_into().unwrap()))).collect::<String>()); }
        let Some(to) = self.servers.iter().position(|s| s.sid == sid) else { eprintln!("[iop] no server {sid:x}"); return; }; let queue = self.servers[to].queue; self.requests.push_back(Request { fun, data, to });
        if let Some(i) = (1..self.threads.len()).find(|i| { let t = &self.threads[*i]; t.used && t.st == St::Rpc && t.obj == queue }) { self.make_ready(i); }
    }
    // ---- modules
    /// Name under /DRIVERS, without extension.
    pub fn load(&mut self, name: &str, args: &[u8]) { let iso = self.iso.clone(); let Some(e) = iso.find(&format!("DRIVERS/{name}.IRX")) else { stop!("sound driver missing on the disc: {name}") }; self.start(name, &e, args); }
    fn start(&mut self, name: &str, e: &[u8], args: &[u8]) {
        let w = |o: u32| match e.get(o as usize..o as usize + 4) { Some(b) => u32::from_le_bytes(b.try_into().unwrap()), None => stop!("truncated sound driver") };
        let (mut off, mut fsz, mut msz, mut gp) = (0, 0, 0, 0); for i in 0..w(44) & 0xffff { let ph = w(28) + i * 32; if w(ph) == 0x70000080 { gp = w(w(ph + 4) + 8); } if w(ph) == 1 { off = w(ph + 4); fsz = w(ph + 16); msz = w(ph + 20); } }
        let base = self.alloc(msz, false, 0); if base == 0 { stop!("no room for a sound driver"); } let Some(image) = e.get(off as usize..off as usize + fsz as usize) else { stop!("truncated sound driver") }; self.room(base, msz).fill(0); self.room(base, fsz).copy_from_slice(image);
        for i in 0..w(48) & 0xffff { let s = w(32) + i * 40; if w(s + 4) != 9 { continue; } let (o, n) = (w(s + 16), w(s + 20) / 8);
            for k in 0..n { let (a, kind) = (w(o + k * 8), w(o + k * 8 + 4) & 255); if a + 4 > msz { continue; } let v = self.rd32(base + a);
                let new = match kind { 2 => v + base, 4 => (v & 0xfc000000) | ((((v & 0x3ffffff) << 2) + base) >> 2 & 0x3ffffff), 6 => (v & 0xffff0000) | (v.wrapping_add(base) & 0xffff),
                    5 => { let low = (k + 1..n).find(|j| w(o + j * 8 + 4) & 255 == 6).map_or(0, |j| self.rd32(base + w(o + j * 8)) as i16 as u32); let full = (v << 16).wrapping_add(low).wrapping_add(base); (v & 0xffff0000) | (full.wrapping_add(0x8000) >> 16 & 0xffff) } _ => continue };
                self.wr32(base + a, new); } }
        let mut a = 0; while a + 20 < fsz { // tables of the routines taken from, or offered to, other modules
            let m = self.rd32(base + a); let mut k = base + a + 20; a += 4; if m != 0x41e00000 && m != 0x41c00000 { continue; }
            let lib = self.text(base + a + 8); let lib = String::from_utf8_lossy(&lib[..lib.len().min(8)]).into_owned();
            if m == 0x41c00000 { let mut f = vec![]; loop { let v = self.rd32(k); if v == 0 { break; } f.push(v); k += 4; } self.exports.insert(lib, f); continue; }
            while self.rd32(k) == 0x03e00008 { let id = self.rd32(k + 4) & 0xffff; match self.exports.get(&lib) { Some(x) => { let Some(&to) = x.get(id as usize) else { stop!("sound driver wants an unknown routine of {lib}") }; self.wr32(k, 0x08000000 | (to >> 2 & 0x3ffffff)); self.wr32(k + 4, 0); } None => { let n = self.imports.len() as u32; self.wr32(k, TRAP | n); self.imports.push(Import { lib: library(&lib), name: lib.clone(), id }); } } k += 8; }
        }
        // the module's start routine runs in a thread of its own
        let sp = self.alloc(0x2000, true, 0); let argv = self.alloc(256 + args.len() as u32, true, 0); let mut p = argv + 64; let mut n = 0; for w in std::iter::once(name.as_bytes()).chain(args.split(|c| *c == 0).filter(|w| !w.is_empty())) { self.wr32(argv + n * 4, p); self.put_text(p, w); p += w.len() as u32 + 1; n += 1; }
        let mut t = Thread { used: true, prio: 8, base: 8, ..Default::default() }; let r = &mut t.regs; r.pc = base + w(24); r.npc = r.pc + 4; r.r[4] = n; r.r[5] = argv; r.r[28] = base + gp; r.r[29] = sp + 0x2000 - 32; r.r[31] = RETURN; self.threads.push(t); let id = self.threads.len() - 1; self.make_ready(id);
        let limit = self.now + HZ * 5; while self.threads[id].st != St::Dormant && self.now < limit { self.until(self.now + 36864); } self.due = self.due.max(self.now); let t = &self.threads[id];
        eprintln!("[iop] {name} at {base:06x}: {}", if t.st != St::Dormant { "does not finish starting" } else if t.regs.r[2] & 3 == 1 { "leaves at once" } else { "running" });
    }
    /// The C library's text formatting; values are the arguments from number `n` on.
    fn format(&mut self, f: u32, mut n: u32) -> Vec<u8> {
        let f = self.text(f); let mut out = vec![]; let mut i = 0;
        while i < f.len() {
            if f[i] != b'%' { out.push(f[i]); i += 1; continue; } i += 1; let (mut flags, mut width, mut most, mut dot) = (vec![], 0usize, None, false);
            while i < f.len() && b"0123456789.-+ #l".contains(&f[i]) { let c = f[i]; i += 1; match c { b'.' => { dot = true; most = Some(0); } b'0'..=b'9' if dot => most = Some(most.unwrap_or(0) * 10 + (c - b'0') as usize), b'0'..=b'9' if width != 0 || c != b'0' => width = width * 10 + (c - b'0') as usize, b'l' => {} _ => flags.push(c) } }
            let Some(&c) = f.get(i) else { break }; i += 1; if c == b'%' { out.push(c); continue; } let v = self.arg(n); n += 1; let has = |c| flags.contains(&c);
            let (sign, body) = match c {
                b's' => ("", { let mut s = self.text(v); s.truncate(most.unwrap_or(s.len())); s }), b'c' => ("", vec![v as u8]), b'x' | b'p' => (if has(b'#') || c == b'p' { "0x" } else { "" }, format!("{v:x}").into_bytes()), b'X' => (if has(b'#') { "0X" } else { "" }, format!("{v:X}").into_bytes()), b'o' => ("", format!("{v:o}").into_bytes()), b'u' => ("", v.to_string().into_bytes()),
                _ => (if (v as i32) < 0 { "-" } else if has(b'+') { "+" } else if has(b' ') { " " } else { "" }, (v as i32).unsigned_abs().to_string().into_bytes()),
            };
            let text = matches!(c, b's' | b'c'); let zeros = if text { 0 } else { most.unwrap_or(if has(b'0') && !has(b'-') { width.saturating_sub(sign.len()) } else { 0 }).saturating_sub(body.len()) }; let blank = vec![b' '; width.saturating_sub(sign.len() + zeros + body.len())];
            if !has(b'-') { out.extend_from_slice(&blank); } out.extend_from_slice(sign.as_bytes()); out.extend(std::iter::repeat_n(b'0', zeros)); out.extend_from_slice(&body); if has(b'-') { out.extend_from_slice(&blank); }
        }
        out
    }
    // ---- services of the console's system modules
    fn wake(&mut self, id: usize) { self.threads[id].regs.r[2] = 0; self.make_ready(id); }
    fn thread(&self, id: u32) -> Option<usize> { let id = if id != 0 { id as usize } else { self.cur }; (id < self.threads.len() && self.threads[id].used).then_some(id) }
    fn call(&mut self, index: usize) {
        let Some(m) = self.imports.get(index) else { self.stop("unknown system routine") }; let (lib, id) = (m.lib, m.id); let r = &self.cpu.r; let (a, b, c, d, ra) = (r[4], r[5], r[6], r[7], r[31]); let me = self.cur; self.cpu.r[2] = 0;
        if self.trace { eprintln!("[iop] {:8.3} {}.{id}({a:x}, {b:x}, {c:x}, {d:x}) ra={ra:06x} thread {me}{}", self.seconds(), m.name, if self.intr { " int" } else { "" }); }
        let v = self.service(lib, id, a, b, c, d, index); let Some(v) = v else { return }; self.cpu.r[2] = v; if me != 0 && self.threads[me].st != St::Ready && me == self.cur { self.threads[me].regs.r[2] = v; }
    }
    /// The routine's result, or `None` when the thread has gone on elsewhere.
    #[allow(clippy::too_many_arguments)]
    fn service(&mut self, lib: Lib, id: u32, a: u32, b: u32, c: u32, d: u32, index: usize) -> Option<u32> {
        let no = |v: i32| Some(v as u32); let now = self.now; let at = a as usize;
        match (lib, id) {
            // threads
            (Lib::Thread, 4) => { let [entry, size, prio] = [8, 12, 16].map(|o| self.rd32(a + o)); let size = (size + 255) & !255; let stack = self.alloc(size, true, 0); if stack == 0 { self.stop("no room for a thread"); } let gp = self.cpu.r[28]; let n = place(&mut self.threads, |t| !t.used); self.threads[n] = Thread { used: true, entry, size, stack, gp, prio: prio as i32, base: prio as i32, ..Default::default() }; return Some(n as u32); }
            (Lib::Thread, 5) => if let Some(t) = self.thread(a) { let s = self.threads[t].stack; if let Some(n) = self.used.remove(&s) { self.free.insert(s, n); } self.threads[t].used = false; },
            (Lib::Thread, 6 | 7) => { let Some(i) = self.thread(a) else { return no(-407) }; let t = &mut self.threads[i]; t.regs = Regs { pc: t.entry, npc: t.entry + 4, ..Default::default() }; let r = &mut t.regs.r; r[4] = b; r[28] = t.gp; r[29] = t.stack + t.size - 32; r[31] = RETURN; t.prio = t.base; t.wakeups = 0; self.make_ready(i); }
            (Lib::Thread, 8 | 9) => { let t = &mut self.threads[self.cur]; t.st = St::Dormant; if id == 9 { t.used = false; } self.resched = true; }
            (Lib::Thread, 10) => if let Some(t) = self.thread(a) { for q in self.ready.values_mut() { q.retain(|x| *x != at); } self.threads[t].st = St::Dormant; },
            (Lib::Thread, 14) => if let Some(i) = self.thread(a) { let t = &mut self.threads[i]; let old = std::mem::replace(&mut t.prio, b as i32); if t.st == St::Ready && i != self.cur { self.ready.entry(old).or_default().retain(|x| *x != i); self.make_ready(i); } else { self.resched = true; } },
            (Lib::Thread, 20) => return Some(self.cur as u32),
            (Lib::Thread, 24) => { let t = &mut self.threads[self.cur]; if t.wakeups != 0 { t.wakeups -= 1; } else { self.block(St::Sleep); } }
            (Lib::Thread, 25 | 26) => if let Some(t) = self.thread(a) { if self.threads[t].st == St::Sleep { self.wake(t); } else { self.threads[t].wakeups += 1; } },
            (Lib::Thread, 33) => { self.threads[self.cur].due = now + (a as u64 * 36864 / 1000).max(1); self.block(St::Delay); }
            (Lib::Thread, 34) => { self.wr32(a, now as u32); self.wr32(a + 4, (now >> 32) as u32); }
            (Lib::Thread, 39) => { let t = a as u64 * 36864 / 1000; self.wr32(b, t as u32); self.wr32(b + 4, (t >> 32) as u32); }
            (Lib::Thread, 40) => { let t = ((self.rd32(a + 4) as u64) << 32 | self.rd32(a) as u64) * 1000 / 36864; self.wr32(b, (t / 1000000) as u32); self.wr32(c, (t % 1000000) as u32); }
            (Lib::Thread, 42) => return Some(self.threads[self.cur].prio as u32), (Lib::Thread, 43) => return Some(now as u32),
            // semaphores
            (Lib::Sema, 4) => { let (count, max) = (self.rd32(a + 8) as i32, self.rd32(a + 12) as i32); let n = place(&mut self.semas, |s| !s.used); self.semas[n] = Sema { used: true, count, max, ..Default::default() }; return Some(n as u32); }
            (Lib::Sema, 5..=9) => {
                let Some(s) = self.semas.get_mut(at).filter(|s| s.used) else { return no(-408) };
                match id { 5 => s.used = false, 6 | 7 => if let Some(w) = s.wait.pop_front() { self.wake(w); } else if s.count < s.max { s.count += 1; } else { return no(-420); }, _ => if s.count > 0 { s.count -= 1; } else if id == 9 { return no(-419); } else { s.wait.push_back(self.cur); self.block(St::Wait); } }
            }
            // event flags
            (Lib::Event, 4) => { let bits = self.rd32(a + 8); let n = place(&mut self.flags, |f| !f.used); self.flags[n] = Flag { used: true, bits, ..Default::default() }; return Some(n as u32); }
            (Lib::Event, 5..=11) => {
                let cur = self.cur; let Some(f) = self.flags.get_mut(at).filter(|f| f.used) else { return no(-409) };
                match id {
                    5 => f.used = false, 8 | 9 => f.bits &= b,
                    6 | 7 => { f.bits |= b; let mut i = 0; while i < self.flags[at].wait.len() { let w = self.flags[at].wait[i]; let (bits, mode, result) = { let t = &self.threads[w]; (t.bits, t.mode, t.result) }; let have = self.flags[at].bits; if !matches(have, bits, mode) { i += 1; continue; } if result != 0 { self.wr32(result, have); } if mode & 16 != 0 { self.flags[at].bits &= !bits; } self.flags[at].wait.remove(i); self.wake(w); } }
                    _ if matches(f.bits, b, c) => { let have = f.bits; if c & 16 != 0 { f.bits &= !b; } if d != 0 { self.wr32(d, have); } }
                    11 => return no(-421),
                    _ => { f.wait.push_back(cur); let t = &mut self.threads[cur]; t.bits = b; t.mode = c; t.result = d; self.block(St::Wait); }
                }
            }
            // message boxes
            (Lib::Mail, 4) => { let n = place(&mut self.boxes, |x| !x.used); self.boxes[n].used = true; return Some(n as u32); }
            (Lib::Mail, 5..=9) => {
                let take = id >= 8; let cur = self.cur; let Some(x) = self.boxes.get_mut(if take { b } else { a } as usize).filter(|x| x.used) else { return no(-410) };
                if id == 5 { x.used = false; } else if !take { if let Some(w) = x.wait.pop_front() { let to = self.threads[w].result; self.wr32(to, b); self.wake(w); } else { x.mail.push_back(b); } } else if let Some(m) = x.mail.pop_front() { self.wr32(a, m); } else if id == 9 { return no(-424); } else { x.wait.push_back(cur); self.threads[cur].result = a; self.block(St::Wait); }
            }
            // memory
            (Lib::Memory, 4) => return Some(self.alloc(b, a == 1, if a == 2 { c } else { 0 })),
            (Lib::Memory, 5) => { // neighbours are joined again
                let at = a & 0x1fffff; let Some(mut n) = self.used.remove(&at) else { return no(-1) }; if let Some(m) = self.free.remove(&(at + n)) { n += m; }
                match self.free.range_mut(..at).next_back() { Some((p, m)) if p + *m == at => *m += n, _ => { self.free.insert(at, n); } }
            }
            (Lib::Memory, 6) => return Some(RAM as u32), (Lib::Memory, 7) => return Some(self.free.values().copied().max().unwrap_or(0)), (Lib::Memory, 8) => return Some(self.free.values().sum()),
            (Lib::Memory, 14) => if self.trace { let s = self.format(a, 1); eprint!("[iop] {}", String::from_utf8_lossy(&s)); },
            // interrupts
            (Lib::Interrupt, 4) => { self.handlers.insert(a, (c, d)); } (Lib::Interrupt, 5) => { self.handlers.remove(&a); } (Lib::Interrupt, 6) => { self.enabled.insert(a & 255, true); } (Lib::Interrupt, 7) => { self.enabled.insert(a & 255, false); if b != 0 { self.wr32(b, a); } }
            (Lib::Interrupt, 8) => self.cpu.masked = true, (Lib::Interrupt, 9) => self.cpu.masked = false, (Lib::Interrupt, 17) => { let was = std::mem::replace(&mut self.cpu.masked, true); if a != 0 { self.wr32(a, !was as u32); } return no(if was { -102 } else { 0 }); } (Lib::Interrupt, 18) => self.cpu.masked = a == 0, (Lib::Interrupt, 23) => return Some(self.intr as u32),
            // the C library
            (Lib::C, 6) => return Some((a as u8).to_ascii_uppercase() as u32),
            (Lib::C, 11) => { let x = self.room(a, c).to_vec(); let y = self.room(b, c); return no(x.as_slice().cmp(y) as i32); }
            (Lib::C, 12) => { self.room(a, c); self.room(b, c); let from = b as usize & 0x1fffff; self.ram.copy_within(from..from + c as usize, at & 0x1fffff); return Some(a); }
            (Lib::C, 14) => { self.room(a, c).fill(b as u8); return Some(a); } (Lib::C, 17) => self.room(a, b).fill(0),
            (Lib::C, 19) => { let s = self.format(b, 2); self.put_text(a, &s); return Some(s.len() as u32); }
            (Lib::C, 20) => { let s = [self.text(a), self.text(b)].concat(); self.put_text(a, &s); return Some(a); } (Lib::C, 22) => return no(self.text(a).cmp(&self.text(b)) as i32), (Lib::C, 23) => { let s = self.text(b); self.put_text(a, &s); return Some(a); }
            (Lib::C, 27) => return Some(self.text(a).len() as u32), (Lib::C, 29) => { let cut = |mut s: Vec<u8>| { s.truncate(c as usize); s }; return no(cut(self.text(a)).cmp(&cut(self.text(b))) as i32); }
            (Lib::C, 30) => { let mut s = self.text(b); s.resize(c as usize, 0); self.room(a, c).copy_from_slice(&s); return Some(a); }
            (Lib::C, 36) => { let s = self.text(a); let (v, n) = to_number(&s, c); if b != 0 { self.wr32(b, a + n as u32); } return Some(v); }
            // calls from the main processor
            (Lib::SifCmd, 17) => { let queue = self.arg(6); self.servers.push(Server { sid: b, fun: c, buf: d, queue }); } (Lib::SifCmd, 22) => { let c = self.cur; self.threads[c].obj = a; self.serve(); return None; } (Lib::SifCmd, 14 | 16 | 19 | 23) => {} (Lib::SifCmd, 15) => self.wr32(a + 36, 1), // nobody listens over there: said to be present, and never heard
            // to the main processor: done at once
            (Lib::Sif, 5 | 7 | 8 | 29 | 32) => {
                if id == 32 && c != 0 { self.events.push((now + 2000, What::Call(c, d))); }
                if id == 7 || id == 32 { for i in 0..b { let [from, to, n] = [0, 4, 8].map(|o| self.rd32(a + i * 16 + o)); let block = self.room(from, n).to_vec(); if self.trace_game { eprintln!("[back] {:.3} to {to:x} size {n:x}:{}", self.seconds(), block.chunks_exact(4).take(0xb0).map(|w| format!(" {:x}", u32::from_le_bytes(w.try_into().unwrap()))).collect::<String>()); } self.to_main.push((to, block)); } }
                return no(if id == 8 { -1 } else { 1 });
            }
            // disc
            (Lib::Disc, 6) => { let iso = self.iso.clone(); let s = iso.sectors(a, b); let to = c as usize & 0x1fffff; if to + s.len() > RAM { return Some(0); } self.ram[to..to + s.len()].copy_from_slice(&s); return Some(1); }
            (Lib::Disc, 8 | 11) => {} (Lib::Disc, 12) => return Some(0x14), (Lib::Disc, 13) => return Some(2), (Lib::Disc, 14) => { if b != 0 { self.wr32(b, 0); } return Some(1); } (Lib::Disc, 4 | 24 | 39) => return Some(1),
            // hardware timers
            (Lib::Timer, 4) => { let Some(n) = (1..7).find(|n| !self.timers[*n].used) else { return no(-150) }; self.timers[n] = Timer { used: true, period: 1.0, ..Default::default() }; return Some(n as u32); }
            (Lib::Timer, _) if at >= 7 => {}
            (Lib::Timer, 6) => self.timers[at] = Timer { period: 1.0, ..Default::default() }, (Lib::Timer, 20) => { let t = &mut self.timers[at]; t.compare = b; t.fun = c; t.arg = d; }
            (Lib::Timer, 7) => { let t = &mut self.timers[at]; t.plain = true; t.on = b & 0x50 == 0x50; if b & 0x100 != 0 { t.period = 36864000.0 / 15734.26; } let first = now + (t.compare as f64 * t.period) as u64; self.events.retain(|e| e.1 != What::Timer(at)); if t.on { self.events.push((first, What::Timer(at))); } } // counts, interrupts at the value to reach, starts again
            (Lib::Timer, 8) => return Some(0x800), (Lib::Timer, 10) => {} (Lib::Timer, 11) => self.timers[at].compare = b, (Lib::Timer, 16) => return Some(LINES[at]),
            (Lib::Timer, 22) => self.timers[at].period = match b { 1 => d.max(1) as f64, 2 => 36.864 / 13.5 * d.max(1) as f64, _ => 36864000.0 / 15734.26 }, // cycles per count
            (Lib::Timer, 23 | 24) => { let t = &mut self.timers[at]; t.on = id == 23; let first = now + (t.compare as f64 * t.period) as u64; self.events.retain(|e| e.1 != What::Timer(at)); if id == 23 { self.events.push((first, What::Timer(at))); } }
            (Lib::Core, 5 | 6 | 12) => {}
            (Lib::Stdio, 4) => { let s = self.format(a, 1); let s = String::from_utf8_lossy(&s); eprint!("[iop] says: {s}{}", if s.ends_with('\n') { "" } else { "\n" }); }
            (Lib::Vblank, 5) => self.block(St::Vblank),
            (Lib::File, 4) => { eprintln!("[iop] open {}", String::from_utf8_lossy(&self.text(a))); return no(-2); } (Lib::File, 5 | 6 | 8) => {}
            _ => { let n = self.imports[index].name.clone(); self.stop(&format!("system routine {n} {id} not provided")) }
        }
        Some(0)
    }
    pub fn report(&self) { eprintln!("[iop] instructions={} ({:.1}% of its time), threads={}, voices sounding={}", self.instr, 100.0 * self.instr as f64 / self.now.max(1) as f64, self.threads.len() - 1, self.spu.voices_on()); }
}
/// strtol: the value, and how many characters were used.
fn to_number(s: &[u8], base: u32) -> (u32, usize) {
    let mut i = s.iter().take_while(|c| c.is_ascii_whitespace()).count(); let neg = s.get(i) == Some(&b'-'); if neg || s.get(i) == Some(&b'+') { i += 1; } let hex = s.get(i) == Some(&b'0') && matches!(s.get(i + 1), Some(b'x' | b'X')) && s.get(i + 2).is_some_and(|c| c.is_ascii_hexdigit());
    let base = match base { 0 | 16 if hex => { i += 2; 16 } 0 if s.get(i) == Some(&b'0') => 8, 0 => 10, b => b.clamp(2, 36) }; let from = i; let mut v = 0i64; while let Some(d) = s.get(i).and_then(|c| (*c as char).to_digit(base)) { v = v.saturating_mul(base as i64).saturating_add(d as i64); i += 1; } if i == from { return (0, 0); }
    (if neg { -v } else { v } as u32, i)
}
