//! Recompiles EE code in main memory, one basic block at a time. A block only runs when all of it fits before the next
//! moment the kernel must act, so the machine state is the interpreter's at every such moment, bit for bit.
use super::arena::{Arena, Pool, reserve};
use super::vu_emit::{Flags, Made, VuEmit};
use super::x64::{Alu::*, Cc::*, *};
use crate::core::memory::{CodePages, Memory};
use crate::ee::ee::{Ee, EeState};
use crate::ee::vu::{VuCore, extended};
use std::mem::offset_of;
/// On 32 bits a register of the console is used where it is: there is none to keep it in.
const THIN: bool = cfg!(target_arch = "x86");
// Register use inside blocks: rbx = Ee (its state comes first), r12 = cycle counter, r13 = Env, r14 = page table, r15 = entry table.
const WORDS: usize = Memory::RAM_SIZE as usize / 4;
const MAX_OPS: usize = 48;
const HOT: usize = 64 << 20; // what usually runs; the rest of the arena holds what rarely does
const COLD: usize = 96 << 20;
const READY: usize = 24 << 20; // of the first part, before the game starts: what the menus take
const PAGES: usize = 1 << 18;
const KEEP: [i32; 7] = [RSI, RDI, R8, R9, R10, R11, RBP]; // hold guest registers
#[repr(C)]
struct Env { pool: Pool, ee: *mut Ee, jit: *mut EeJit, until: u64 }
struct Jump { site: *mut u8, stub: *const u8, next: i32 }
impl Jump { fn aim(&self, t: *const u8) { unsafe { self.site.cast::<i32>().write_unaligned((t as usize).wrapping_sub(self.site as usize + 4) as i32); } } }
struct Block { pc: u32, words: usize, src: usize, next: i32, entry: usize }
pub struct EeJit {
    env: Box<Env>, arena: Arena, a: Asm, enter: usize, leave_synced: *const u8, give_up: *const u8, go: *const u8, indirect: *const u8, code: *mut u8, cold: *mut u8, // `code`: first byte after the stubs; `cold`: next free byte of the second part
    entries: *mut u64, heads: *mut i32,          // native address for every instruction word of main memory; newest block starting there, plus one
    blocks: Vec<Block>, live: Vec<Vec<u32>>, source: Vec<u32>, // open blocks by page; original instructions of every block
    // Jumps from block to block go straight to the target while it is open, else through a stub that looks it up: every such jump, by target
    jumps: Vec<Jump>, to: *mut i32,
    #[cfg_attr(target_arch = "x86", allow(dead_code))] pages: Vec<u64>,                             // host minus guest address per 16 KB page, 0 where a device must be asked; then the same for stores
    // For each page: what its instructions looked like when last checked, which of its 256 lines hold some, and whether blocks were opened after a write
    shadow: *mut u8, cover: Vec<[u64; 4]>, unsure: Vec<bool>,
    flushes: u64, translated: u64, verified: Option<std::collections::HashMap<u32, u32>>,
}
called! {
    fn execute(ee: *mut Ee, op: u32, at: u32) { unsafe { (*ee).exec(op, at) } }
    fn find_block(j: *mut EeJit, pc: u32) -> usize { unsafe { let j = &mut *j; let ram = (*j.env.ee).mem.ram(); j.find(ram, pc) } }
}
/// Conditional branches with no other effect: translation continues with the instructions that follow, and leaves the block if they are taken.
fn goes_on(op: u32) -> bool { let (k, rs, rt) = (op >> 26, op >> 21 & 31, op >> 16 & 31); match k { 1 => rt < 2, 4 => rs != rt, 5..=7 => true, 0x11 => rt < 2, _ => false } }
/// Adds the lines of 64 bytes that a block occupies in one page.
fn hold(cover: &mut [u64; 4], page: usize, pc: u32, words: usize) -> std::ops::Range<usize> {
    let (a, b) = ((pc as usize).max(page << 14) - (page << 14), (pc as usize + words * 4).min((page + 1) << 14) - (page << 14)); let r = a / 64..b.div_ceil(64); for l in r.clone() { cover[l / 64] |= 1 << (l % 64); } r
}
fn is_branch(op: u32) -> bool {
    let (k, rt, rs, f) = (op >> 26, op >> 16 & 31, op >> 21 & 31, op & 63);
    match k { 0 => f == 8 || f == 9, 1 => rt < 4 || (0x10..0x14).contains(&rt), 2..=7 | 0x14..=0x17 => true, 0x11 | 0x12 => rs == 8, _ => false }
}
/// Instructions after which the kernel must look at the machine: SYSCALL and ERET.
fn is_stop(op: u32) -> bool { (op >> 26 == 0 && op & 63 == 0x0c) || (op >> 26 == 0x10 && op >> 21 & 31 == 0x10 && op & 63 == 0x18) }
macro_rules! st { ($($f:tt)*) => { m(RBX, offset_of!(EeState, $($f)*) as i32) } }
macro_rules! env { ($($f:tt)*) => { m(R13, offset_of!(Env, $($f)*) as i32) } }
const CYCLES: M = m(RBX, offset_of!(Ee, cycles) as i32);
impl EeJit {
    pub fn new(ee: &mut Ee) -> Box<EeJit> {
        let mut pages = vec![0u64; PAGES];
        for (p, to) in pages.iter_mut().enumerate() {
            let g = (p as u32) << 14; let dev = g & 0x1fffffff; if g >> 28 != 7 && dev >> 16 == 0x1100 && dev & 0xffff != 0xc000 { continue; } // vector unit programs and the mirrored VU0 memory go through the interpreter
            let h = ee.mem.ptr(g); if !h.is_null() { *to = (h as u64).wrapping_sub(g as u64); }
        }
        pages.extend_from_within(..); ee.mem.code.guard = unsafe { pages.as_mut_ptr().add(PAGES) };
        let arena = Arena::new(HOT + COLD, READY); let a = Asm::new(arena.begin()); let mut env = Box::new(Env { pool: Pool::default(), ee, jit: std::ptr::null_mut(), until: 0 }); ee.mem.until = &raw mut env.until;
        let entries = reserve(WORDS * 8, false).cast::<u64>(); let enter = a.at() as usize;
        #[cfg(target_arch = "x86_64")] { arena.prologue(&a); a.mov(1, RBX, RDI); a.mov(1, R13, RSI); a.mov(1, R14, RDX); a.mov(1, R15, RCX); a.mov(1, R12, R8); } // rdi = Ee, rsi = Env, rdx = pages, rcx = entries, r8 = cycles
        #[cfg(target_arch = "x86")] { for (r, v) in [(RBX, &raw const *ee as u32), (R13, &raw const *env as u32), (R14, pages.as_ptr() as u32), (R15, entries as u32)] { a.fix(r, v); } arena.prologue(&a); a.load(1, R12, CYCLES); }
        a.load(0, RAX, st!(pc)); let (go, out, none) = (Label::default(), Label::default(), Label::default()); a.jmp(&go);
        let indirect = a.at(); a.alui(Cmp, 0, RAX, Memory::RAM_SIZE as i32); a.jcc(Ae, &out); a.testi(RAX, 3); a.jcc(Ne, &out); a.bind(&go); let go = a.at(); a.load((usize::BITS == 64) as i32, RCX, mx(R15, 0, RAX, 1)); a.test((usize::BITS == 64) as i32, RCX, RCX); a.jcc(E, &none); a.jmp_reg(RCX); a.bind(&out); // most of the table is never written, and so takes no memory
        let give_up = a.at(); a.store(0, st!(pc), RAX); a.alui(Add, 0, RAX, 4); a.store(0, st!(npc), RAX); a.store(1, CYCLES, R12);
        let leave_synced = a.at(); arena.epilogue(&a);
        a.bind(&none); a.store(0, m(RSP, 24), RAX); a.load(1, RDI, env!(jit)); a.mov(0, RSI, RAX); a.movi(RAX, find_block as *const () as u64); a.call_reg(RAX); a.mov(1, RCX, RAX); a.load(0, RAX, m(RSP, 24)); a.test(1, RCX, RCX); a.jcc_to(E, give_up); a.jmp_reg(RCX);
        let cold = unsafe { arena.begin().add(HOT) }; let code = a.at();
        Box::new(EeJit { env, arena, a, enter, leave_synced, give_up, go, indirect, code, cold, jumps: vec![], to: reserve(WORDS * 4, false).cast(), entries, heads: reserve(WORDS * 4, false).cast(), blocks: vec![], live: vec![vec![]; CodePages::COUNT], source: vec![], pages, shadow: reserve(Memory::RAM_SIZE as usize, false), cover: vec![[0; 4]; CodePages::COUNT], unsure: vec![false; CodePages::COUNT], flushes: 0, translated: 0, verified: crate::core::stop::env_on("PS2RT_VERIFY_EE").then(Default::default) })
    }
    /// The game says that it has written instructions, without saying where (while loading, up to 76 times per picture): the
    /// blocks of the pages written since the last time are compared with memory, and closed if they have changed.
    pub fn flush(&mut self, mem: &mut Memory) {
        self.flushes += 1;
        for page in std::mem::take(&mut mem.code.written) {
            let page = page as usize; let ram = mem.ram(); let now = &ram[page << 14..(page + 1) << 14]; let seen = unsafe { std::slice::from_raw_parts_mut(self.shadow.add(page << 14), 1 << 14) }; let cover = self.cover[page];
            let changed = self.unsure[page] || cover.iter().enumerate().any(|(i, &c)| { let mut c = c; while c != 0 { let l = (i * 64 + c.trailing_zeros() as usize) * 64; c &= c - 1; let (a, b): (&[u8; 64], &[u8; 64]) = (now[l..l + 64].try_into().unwrap(), seen[l..l + 64].try_into().unwrap()); if a != b { return true; } } false });
            if changed {
                let mut live = std::mem::take(&mut self.live[page]); let mut cover = [0u64; 4];
                live.retain(|&b| { let b = &self.blocks[b as usize]; let same = ram.get(b.pc as usize..b.pc as usize + b.words * 4) == Some(crate::core::hash::bytes_of(&self.source[b.src..b.src + b.words])); if same { hold(&mut cover, page, b.pc, b.words); } else { self.shut(b.pc); } same });
                self.live[page] = live; self.cover[page] = cover; self.unsure[page] = false; seen.copy_from_slice(now);
            }
            mem.code.forget(page); if !self.live[page].is_empty() { mem.code.watch(page); }
        }
    }
    fn shut(&self, pc: u32) { unsafe { self.entries.add(pc as usize / 4).write(0); } self.aim(pc, None); }
    /// Sends every jump to `pc` to the block that is there now, or to its stub.
    fn aim(&self, pc: u32, entry: Option<*const u8>) { let mut k = unsafe { *self.to.add(pc as usize / 4) } - 1; while k >= 0 { let j = &self.jumps[k as usize]; j.aim(entry.unwrap_or(j.stub)); k = j.next; } }
    fn reset(&mut self) { for live in &mut self.live { live.clear(); } self.cover.fill([0; 4]); for b in &self.blocks { self.shut(b.pc); unsafe { self.heads.add(b.pc as usize / 4).write(0); } } self.blocks.clear(); self.source.clear(); self.a.seek(self.code); self.cold = unsafe { self.arena.begin().add(HOT) }; self.jumps.clear(); unsafe { self.to.write_bytes(0, WORDS); } }
    fn open(&mut self, block: usize, pc: u32, words: usize, entry: usize) {
        unsafe { self.entries.add(pc as usize / 4).write(entry as u64); } self.aim(pc, Some(entry as *const u8));
        let mem = unsafe { &mut (*self.env.ee).mem }; let last = (pc as usize + words * 4 - 1) >> 14; for page in pc as usize >> 14..=last { if self.live[page].last() != Some(&(block as u32)) { self.live[page].push(block as u32); } let lines = hold(&mut self.cover[page], page, pc, words); if mem.code.is_written(page) { self.unsure[page] = true; } else { let r = (page << 14) + lines.start * 64..(page << 14) + lines.end * 64; unsafe { std::ptr::copy_nonoverlapping(mem.ram()[r.clone()].as_ptr(), self.shadow.add(r.start), r.len()); } } mem.code.watch(page); }
    }
    fn find(&mut self, ram: &[u8], pc: u32) -> usize {
        let mut k = unsafe { *self.heads.add(pc as usize / 4) } - 1; let at = |i: usize| match ram.get(pc as usize + i * 4..pc as usize + i * 4 + 4) { Some(b) => u32::from_le_bytes(b.try_into().unwrap()), None => 0 };
        while k >= 0 { let i = k as usize; let b = &self.blocks[i]; k = b.next; if self.source[b.src..b.src + b.words].iter().enumerate().any(|(i, &w)| at(i) != w) { continue; } let (entry, words) = (b.entry, b.words); if entry != 0 { self.open(i, pc, words, entry); } return entry; }
        let _t = crate::core::spent::on(crate::core::spent::On::Ee);
        // a new block; instructions none may contain: a branch inside a delay slot is left to the interpreter
        if self.arena.left(self.a.at()) < COLD + (1 << 20) || self.arena.left(self.cold) < 1 << 20 { self.reset(); } // never happens while a block that could return here is on the stack: blocks only jump
        self.arena.keep_ready(self.a.at()); let room = WORDS - pc as usize / 4; let mut n = 0;
        while n < MAX_OPS && n + 2 < room { let op = at(n); if is_branch(op) { let d = at(n + 1); if !is_branch(d) && !is_stop(d) { n += 2; if goes_on(op) { continue; } } break; } n += 1; if is_stop(op) { break; } }
        let words = if n > 0 { n } else { 2 }; let code: Vec<u32> = (0..words).map(at).collect(); let mut entry = 0; let before = if pc >= 8 { let w = |o: usize| u32::from_le_bytes(ram[o..o + 4].try_into().unwrap()); [w(pc as usize - 8), w(pc as usize - 4)] } else { [0; 2] };
        if n > 0 { entry = self.a.at() as usize; let mut g = Gen::new(self, pc, &code, before); g.block(); let (cold, out) = (g.cold, std::mem::take(&mut g.out)); self.cold = cold;
            for (t, site, stub) in out { let head = unsafe { &mut *self.to.add(t as usize / 4) }; let j = Jump { site, stub, next: *head - 1 }; let now = unsafe { *self.entries.add(t as usize / 4) }; j.aim(if now != 0 { now as *const u8 } else { stub }); self.jumps.push(j); *head = self.jumps.len() as i32; }
            self.translated += 1; self.open(self.blocks.len(), pc, words, entry); }
        let head = unsafe { &mut *self.heads.add(pc as usize / 4) }; self.blocks.push(Block { pc, words, src: self.source.len(), next: *head - 1, entry }); *head = self.blocks.len() as i32; self.source.extend(code); entry
    }
    /// PS2RT_VERIFY_EE: whatever runs for the first time is run again by the interpreter, and both must leave the same machine.
    fn verify(&mut self, ee: &mut Ee, until: u64) {
        if ee.cycles < crate::core::stop::env_number("PS2RT_VERIFY_FROM").unwrap_or(0) { return self.go(ee, until); } let pc = ee.s.pc; let c0 = crate::core::stop::env_number("PS2RT_VERIFY_EE").unwrap_or(0).max(50); if { let n = self.verified.as_mut().unwrap().entry(pc).or_insert(0u32); *n += 1; *n > 12 && c0 == 50 } { return self.go(ee, until); } let (s, c) = (ee.s, ee.cycles); let ram = ee.mem.ram().to_vec(); let spr0 = unsafe { std::slice::from_raw_parts(ee.mem.ptr(0x70000000), 0x4000) }.to_vec(); self.go(ee, until.min(c + c0)); if ee.cycles == c { return; }
        let (now, end) = (ee.s, ee.cycles); let spr = unsafe { std::slice::from_raw_parts(ee.mem.ptr(0x70000000), 0x4000) }.to_vec(); let made = ee.mem.ram().to_vec(); ee.mem.ram_mut().copy_from_slice(&ram); (ee.s, ee.cycles) = (s, c); unsafe { std::ptr::copy_nonoverlapping(spr0.as_ptr(), ee.mem.ptr(0x70000000), 0x4000); } while ee.cycles < end { ee.step(); }
        let words = |s: &EeState| -> Vec<u32> { unsafe { std::slice::from_raw_parts((&raw const *s).cast::<u32>(), size_of::<EeState>() / 4) }.to_vec() }; let (a, b) = (words(&now), words(&ee.s)); let known = offset_of!(EeState, vu) / 4 + offset_of!(VuCore, data) / 4;
        let bad: Vec<String> = (0..known).filter(|&i| a[i] != b[i] && i != offset_of!(EeState, fcc) / 4).map(|i| format!("{} {:x}: {:08x}, not {:08x} (before {:08x})", if i < 128 { format!("r{}.{}", i / 4, i % 4) } else { "state".into() }, i * 4, a[i], b[i], words(&s)[i])).collect(); let mut bad = bad; if now.fcc != ee.s.fcc { bad.push(format!("fcc: {}", now.fcc)); } let spr1 = unsafe { std::slice::from_raw_parts(ee.mem.ptr(0x70000000), 0x4000) }; if spr != spr1 { bad.push("scratchpad".into()); } let far = made.iter().zip(ee.mem.ram()).position(|(a, b)| a != b);
        if let Some(f) = far { let f = f & !15; eprintln!("  at {f:x}: {:02x?}\n  not {:02x?}", &made[f..f + 16], &ee.mem.ram()[f..f + 16]); } if !bad.is_empty() || far.is_some() { let pc = if pc >> 16 != now.pc >> 16 { now.pc & !255 } else { pc }; let at = |i: u32| u32::from_le_bytes(ram[(pc + i * 4) as usize..][..4].try_into().unwrap()); eprintln!("[verify] from {pc:08x}, {} instructions: {}; memory {far:x?}\n  {}", end - c, bad.join("; "), (0..(end - c) as u32 + 2).map(|i| format!("{:08x}", at(i))).collect::<Vec<_>>().join(" ")); }
    }
    /// Runs whole blocks that end by `until`; may return without progress, and the caller then interprets one instruction.
    pub fn run(&mut self, ee: &mut Ee, until: u64) { if self.verified.is_some() { self.verify(ee, until); } else { self.go(ee, until); } }
    fn go(&mut self, ee: &mut Ee, until: u64) {
        self.env.until = until; if ee.s.pc >= Memory::RAM_SIZE || ee.s.pc & 3 != 0 { return; }
        self.env.jit = self; #[cfg(target_arch = "x86")] assert!(std::ptr::eq(self.env.ee, ee), "the machine has moved"); self.env.ee = ee;
        #[cfg(target_arch = "x86_64")] { let enter: extern "sysv64-unwind" fn(*mut Ee, *mut Env, *const u64, *const u64, u64) = unsafe { std::mem::transmute(self.enter) }; let cycles = ee.cycles; enter(ee, &mut *self.env, self.pages.as_ptr(), self.entries, cycles); }
        #[cfg(target_arch = "x86")] { let enter: extern "C" fn() = unsafe { std::mem::transmute(self.enter) }; enter(); }
    }
    pub fn report(&self) { eprintln!("[jit] EE blocks={} live={} code={} KB flushes={}", self.translated, self.live.iter().map(Vec::len).sum::<usize>(), format!("{}+{}", (self.a.at() as usize - self.arena.begin() as usize) / 1024, (self.cold as usize - self.arena.begin() as usize - HOT) / 1024), self.flushes); }
}
impl Drop for EeJit { fn drop(&mut self) { { crate::sys::release(self.entries.cast(), WORDS * 8); crate::sys::release(self.heads.cast(), WORDS * 4); crate::sys::release(self.to.cast(), WORDS * 4); crate::sys::release(self.shadow.cast(), Memory::RAM_SIZE as usize); } } }
/// Code placed after the block because it rarely runs.
enum Cold { Late(Label), Taken { at: Label, dest: u32, left: i32 }, Slow { at: Label, back: Label, host: [i32; 32], op: u32, k: usize } }
struct Gen<'a> {
    a: &'a Asm, j: &'a EeJit, vu: VuEmit<'a>, pc: u32, code: &'a [u32], before: [u32; 2], n: usize, i: usize,
    host: [i32; 32], owner: [i32; 16], stamp: [u64; 16], clock: u64, pin: u64, // read cache of guest registers
    clean_f: u32, clean_acc: bool, slow: Label, colds: Vec<Cold>, cold: *mut u8, out: Vec<(u32, *mut u8, *const u8)>, // `out`: jumps to other blocks, with their stubs
}
const TAKEN: M = m(RSP, 8);
const TARGET: M = m(RSP, 16);
const MEM: M = mx(RCX, 0, RAX, 0);
fn gpr(g: i32) -> M { let b = st!(r); m(b.base, b.disp + g * 16) }
fn fpr(f: i32) -> M { let b = st!(f); m(b.base, b.disp + f * 4) }
fn flip(c: Cc) -> Cc { [No, O, Ae, B, Ne, E, A, Be, Ns, S, Np, P, Ge, L, G, Le][c as usize] }
/// True if instruction `d` certainly leaves the registers a branch on `op` reads alone.
fn independent(op: u32, d: u32) -> bool {
    if d == 0 { return true; }
    let k = d >> 26; if op >> 26 == 0x11 { return !matches!(k, 0x10..=0x12); }
    let w = match k { 0 => { if d & 63 == 0x0c { return false; } d >> 11 & 31 } 0x1c => d >> 11 & 31, 0x08..=0x0f | 0x18..=0x1b | 0x1d..=0x27 | 0x37 => d >> 16 & 31, 0x31 | 0x33 | 0x36 => return k != 0x33, 0x28..=0x3f => return true, _ => return false };
    w == 0 || (w != op >> 21 & 31 && w != op >> 16 & 31)
}
impl<'a> Gen<'a> {
    fn new(j: &'a EeJit, pc: u32, code: &'a [u32], before: [u32; 2]) -> Self {
        Gen { a: &j.a, j, vu: VuEmit::new(&j.a, RBX, offset_of!(EeState, vu) as i32, R13), pc, code, before, n: code.len(), i: 0, host: [-1; 32], owner: [-1; 16], stamp: [0; 16], clock: 0, pin: !0, clean_f: 0, clean_acc: false, slow: Label::default(), colds: vec![], cold: j.cold, out: vec![] }
    }
    fn at(&self, k: usize) -> u32 { self.pc + k as u32 * 4 }
    fn lea1(&self, d: i32, s: i32, k: i32) { self.a.lea(1, d, m(s, k)); }
    /// Instructions of the block that come after instruction `k`.
    fn after(&self, k: usize) -> i32 { (self.n - 1 - k) as i32 }
    fn block(&mut self) {
        let a = self.a; let late = Label::default(); self.lea1(RCX, R12, self.n as i32); a.alum(Cmp, 1, RCX, env!(until)); a.jcc(A, &late); a.mov(1, R12, RCX); self.colds.push(Cold::Late(late));
        for i in 0..self.n {
            self.i = i; let op = self.code[i];
            if i > 0 && is_branch(self.code[i - 1]) { if i == self.n - 1 { self.leave_to(self.at(self.n)); } continue; } // a delay slot, done with its branch
            if is_branch(op) { self.branch(op); if i + 2 < self.n || goes_on(op) { continue; } break; } if is_stop(op) { self.stop(op); break; }
            self.plain(op, i); if i == self.n - 1 { self.leave_to(self.at(self.n)); }
        }
        let mut colds = std::mem::take(&mut self.colds); colds.retain_mut(|c| if let Cold::Taken { at, dest, left } = c { a.bind(at); if *left != 0 { a.alui(Sub, 1, R12, *left); } self.leave_to(*dest); false } else { true });
        let hot = a.at(); a.seek(self.cold);
        for c in colds {
            match c {
                Cold::Taken { .. } => {}
                Cold::Late(l) => { a.bind(&l); a.movi(RAX, self.pc as u64); a.jmp_to(self.j.give_up); }
                Cold::Slow { at, back, host, op, k } => {
                    a.bind(&at); self.call_out(op, k); self.leave_early(k);
                    for (g, &h) in host.iter().enumerate() { if h >= 0 { if g == 0 { a.own(h); a.movi(h, 0); } else if !THIN { a.load(1, h, gpr(g as i32)); } } }
                    a.jmp(&back);
                }
            }
        }
        for (t, _, stub) in &mut self.out { *stub = a.at(); a.movi(RAX, *t as u64); a.jmp_to(self.j.go); }
        self.cold = a.at(); a.seek(hot);
    }
    // --- read cache of guest registers; every write also goes to memory, so blocks can be left at any point
    fn drop_all(&mut self) { self.host = [-1; 32]; self.owner = [-1; 16]; }
    fn touch(&mut self, h: i32) { self.clock += 1; self.stamp[h as usize] = self.clock; }
    fn take(&mut self, g: i32) -> i32 {
        let free = KEEP.into_iter().find(|&h| self.owner[h as usize] < 0); let h = free.or_else(|| KEEP.into_iter().filter(|&h| self.stamp[h as usize] < self.pin).min_by_key(|&h| self.stamp[h as usize])).unwrap();
        if self.owner[h as usize] >= 0 { self.host[self.owner[h as usize] as usize] = -1; } self.owner[h as usize] = g; self.host[g as usize] = h; self.touch(h); h
    }
    fn using(&mut self, g: i32) -> i32 { let h = self.host[g as usize]; if h >= 0 { self.touch(h); return h; } let h = self.take(g); if g != 0 { if THIN { self.a.alias(h, gpr(g)); } else { self.a.load(1, h, gpr(g)); } } else { self.a.own(h); self.a.movi(h, 0); } h }
    /// rax becomes the low half of guest register g.
    fn set(&mut self, g: i32) { if g == 0 { return; } let h = if self.host[g as usize] >= 0 { self.host[g as usize] } else { self.take(g) }; self.touch(h); if THIN { self.a.alias(h, gpr(g)); } else { self.a.mov(1, h, RAX); } self.a.store(1, gpr(g), RAX); }
    fn forget(&mut self, g: i32) { let h = self.host[g as usize]; if h >= 0 { self.owner[h as usize] = -1; self.host[g as usize] = -1; } }
    fn sx32(&mut self, g: i32) { self.a.movsxdr(RAX, RAX); self.set(g); }
    /// Two register operands that must both stay loaded.
    fn both(&mut self, x: i32, y: i32) -> (i32, i32) { let h = self.using(x); self.pin = self.stamp[h as usize]; let g = self.using(y); self.pin = !0; (h, g) }
    // --- running one instruction in the interpreter
    fn call_out(&self, op: u32, k: usize) { let a = self.a; self.lea1(RAX, R12, -self.after(k)); a.store(1, CYCLES, RAX); a.own(RDI); a.own(RSI); a.load(1, RDI, env!(ee)); a.movi(RSI, op as u64); a.movi(RDX, self.at(k) as u64); a.movi(RAX, execute as *const () as u64); a.call_reg(RAX); }
    /// The instruction that just ran may have brought the next event before the end of the block.
    fn leave_early(&self, k: usize) {
        if k >= self.n - 1 || (k > 0 && is_branch(self.code[k - 1])) { return; } self.check_out(k); // after a delay slot, the branch does it
    }
    fn check_out(&self, k: usize) {
        let a = self.a; let stay = Label::default(); a.alum(Cmp, 1, R12, env!(until)); a.jcc(Be, &stay);
        self.lea1(R12, R12, -self.after(k)); a.movi(RAX, self.at(k + 1) as u64); a.jmp_to(self.j.give_up); a.bind(&stay);
    }
    fn interpret(&mut self, op: u32, k: usize) { self.call_out(op, k); if op >> 26 >= 0x1a && op >> 26 != 0x1c { self.leave_early(k); } self.drop_all(); self.clean_f = 0; self.clean_acc = false; self.vu.forget(); }
    // --- memory
    /// eax = guest address, rcx = page delta; jumps to `slow` for devices.
    fn address(&mut self, op: u32, align: i32) {
        let a = self.a; let (rs, imm) = ((op >> 21 & 31) as i32, op as i16 as i32); if rs != 0 { let b = self.using(rs); a.lea(0, RAX, m(b, imm)); } else { a.movi(RAX, imm as u32 as u64); }
        if align != 0 { a.alui(And, 0, RAX, -align); } a.mov(0, RCX, RAX); a.shift(SHR, 0, RCX, 14); let store = matches!(op >> 26, 31 | 40..=47 | 57 | 62 | 63); a.load(1, RCX, mx(R14, if store { PAGES as i32 * 8 } else { 0 }, RCX, 3)); a.test(1, RCX, RCX); a.jcc(E, &self.slow);
    }
    /// Common tail of memory instructions.
    fn finish(&mut self, op: u32, k: usize) { let back = Label::default(); self.a.bind(&back); let at = std::mem::take(&mut self.slow); self.colds.push(Cold::Slow { at, back, host: self.host, op, k }); }
    // --- leaving the block
    fn leave_to(&mut self, t: u32) { let a = self.a; if t < Memory::RAM_SIZE && t & 3 == 0 { a.b(0xe9); self.out.push((t, a.at(), a.at())); a.d(0); } else { a.movi(RAX, t as u64); a.jmp_to(self.j.give_up); } }
    fn stop(&mut self, op: u32) { let a = self.a; a.storei(0, st!(pc), self.at(self.i + 1) as i32); a.storei(0, st!(npc), self.at(self.i + 2) as i32); self.call_out(op, self.i); a.jmp_to(self.j.leave_synced); }
    /// Evaluates a branch condition into the flags.
    fn condition(&mut self, op: u32) -> Cc {
        let a = self.a; let (rs, rt) = ((op >> 21 & 31) as i32, (op >> 16 & 31) as i32);
        match op >> 26 {
            0x04 | 0x14 | 0x05 | 0x15 => { let (x, y) = self.both(rs, rt); a.alu(Cmp, 1, x, y); if op >> 26 & 1 != 0 { Ne } else { E } }
            0x06 | 0x16 | 0x07 | 0x17 => { let x = self.using(rs); a.test(1, x, x); if op >> 26 & 1 != 0 { G } else { Le } }
            0x01 => { let x = self.using(rs); a.test(1, x, x); if rt & 1 != 0 { Ns } else { S } }
            _ => { a.cmpi8(st!(fcc), 0); if rt & 1 != 0 { Ne } else { E } } // BC1
        }
    }
    fn slot_op(&mut self) { self.plain(self.code[self.i + 1], self.i + 1); }
    fn link(&mut self, r: i32) { self.a.movi(RAX, (self.at(self.i) + 8) as i32 as i64 as u64); self.set(r); }
    fn branch(&mut self, op: u32) {
        let a = self.a; let (k, rs, rt, here) = (op >> 26, op >> 21 & 31, op >> 16 & 31, self.at(self.i)); let dest = (here + 4).wrapping_add((op as i16 as i32 as u32) << 2); let after = here + 8;
        if k == 0 { let t = self.using(rs as i32); a.store(0, TARGET, t); if op & 63 == 9 { self.link((op >> 11 & 31) as i32); } self.slot_op(); a.load(0, RAX, TARGET); a.jmp_to(self.j.indirect); return; } // JR, JALR
        if k == 2 || k == 3 { if k == 3 { self.link(31); } self.slot_op(); self.leave_to(((here + 4) & 0xf0000000) | (op & 0x3ffffff) << 2); return; }
        let likely = if matches!(k, 1 | 0x11 | 0x12) { rt & 2 != 0 } else { k >= 0x14 }; let linked = k == 1 && rt >= 0x10;
        if k == 0x12 && rt & 1 != 0 { if likely { a.alui(Sub, 1, R12, 1); } else { self.slot_op(); } self.leave_to(after); return; } // VU0 is never busy, so the condition is known
        if k == 0x12 || ((k == 4 || k == 0x14) && rs == rt) { self.slot_op(); self.leave_to(dest); return; }
        let other = Label::default();
        if likely {
            let mut c = self.condition(op); if linked { a.setccm(c, TAKEN); self.link(31); a.cmpi8(TAKEN, 0); c = Ne; }
            a.jcc(flip(c), &other); self.slot_op(); self.leave_to(dest); a.bind(&other); a.alui(Sub, 1, R12, 1); self.leave_to(after); return; // the skipped slot costs nothing, as in the interpreter
        }
        let c = if !linked && independent(op, self.code[self.i + 1]) { self.slot_op(); self.condition(op) } else { let c = self.condition(op); a.setccm(c, TAKEN); if linked { self.link(31); } self.slot_op(); a.cmpi8(TAKEN, 0); Ne };
        a.jcc(c, &other); if goes_on(op) { let left = (self.n - self.i - 2) as i32; self.colds.push(Cold::Taken { at: other, dest, left }); if left != 0 && matches!(self.code[self.i + 1] >> 26, 0x1a | 0x1b | 0x1e..) { self.check_out(self.i + 1); } return; } // what follows comes next
        self.leave_to(after); a.bind(&other); self.leave_to(dest);
    }
    // --- floating point
    fn clamp_f(&self, x: i32) { self.a.clamp(x, R13, offset_of!(Env, pool) as i32); }
    fn load_f(&self, x: i32, f: i32) { self.a.vloadss(x, fpr(f)); if self.clean_f >> f & 1 == 0 { self.clamp_f(x); } }
    fn mark_f(&mut self, f: i32, clean: bool) { self.clean_f = (self.clean_f & !(1 << f)) | (clean as u32) << f; }
    fn save_f(&mut self, f: i32, x: i32) { self.a.vstoress(fpr(f), x); self.mark_f(f, true); }
    fn save_acc(&mut self) { self.a.vstoress(st!(acc), 0); self.clean_acc = true; }
    fn cop1(&mut self, op: u32, k: usize) -> bool {
        let a = self.a; let (ft, fs, fd) = ((op >> 16 & 31) as i32, (op >> 11 & 31) as i32, (op >> 6 & 31) as i32); let ss = |opc, d, x, y| a.vr(1, 2, opc, d, x, y);
        match op >> 21 & 31 {
            0x00 => { if ft != 0 { a.movsxd(RAX, fpr(fs)); self.set(ft); } return true; }
            0x04 => { let v = self.using(ft); a.store(0, fpr(fs), v); self.mark_f(fs, false); return true; }
            0x14 if op & 63 == 0x20 => { a.load(0, RAX, fpr(fs)); a.vr(1, 1, 0xef, 0, 0, 0); a.vr(1, 2, 0x2a, 0, 0, RAX); self.save_f(fd, 0); return true; }
            0x10 => {}
            _ => return false,
        }
        let f = op & 63;
        match f {
            0x00..=0x02 | 0x18..=0x1a => { self.load_f(0, fs); self.load_f(1, ft); ss([0x58, 0x5c, 0x59][f as usize & 3], 0, 0, 1); self.clamp_f(0); if f < 3 { self.save_f(fd, 0); } else { self.save_acc(); } }
            0x1c..=0x1f => { self.load_f(0, fs); self.load_f(1, ft); ss(0x59, 1, 0, 1); self.clamp_f(1); a.vloadss(0, st!(acc)); if !self.clean_acc { self.clamp_f(0); } ss(if f & 1 != 0 { 0x5c } else { 0x58 }, 0, 0, 1); self.clamp_f(0); if f < 0x1e { self.save_f(fd, 0); } else { self.save_acc(); } }
            0x03 => { self.load_f(0, fs); self.load_f(1, ft); a.vr(1, 1, 0xef, 2, 2, 2); a.vr(1, 0, 0x2e, 1, 0, 2); a.jcc(E, &self.slow); ss(0x5e, 0, 0, 1); self.clamp_f(0); self.save_f(fd, 0); self.finish(op, k); } // a zero divisor is left to the interpreter
            0x04 => { self.load_f(0, ft); a.vm(1, 0, 0x54, 0, 0, env!(pool.absolute)); ss(0x51, 0, 0, 0); self.save_f(fd, 0); }
            0x16 => { self.load_f(0, fs); self.load_f(1, ft); a.vm(1, 0, 0x54, 1, 1, env!(pool.absolute)); ss(0x51, 1, 1, 1); a.vr(1, 1, 0xef, 2, 2, 2); a.vr(1, 0, 0x2e, 1, 0, 2); a.jcc(E, &self.slow); ss(0x5e, 0, 0, 1); self.clamp_f(0); self.save_f(fd, 0); self.finish(op, k); }
            0x05..=0x07 => { a.load(0, RAX, fpr(fs)); if f == 5 { a.alui(And, 0, RAX, 0x7fffffff); } else if f == 7 { a.alui(Xor, 0, RAX, i32::MIN); } a.store(0, fpr(fd), RAX); self.mark_f(fd, self.clean_f >> fs & 1 != 0); }
            0x24 => { let ok = Label::default(); a.vloadss(0, fpr(fs)); a.vcvttss2si(RAX, 0); a.alui(Cmp, 0, RAX, i32::MIN); a.jcc(Ne, &ok); a.load(0, RAX, fpr(fs)); a.shift(SHR, 0, RAX, 31); a.alui(Add, 0, RAX, 0x7fffffff); a.bind(&ok); a.store(0, fpr(fd), RAX); self.mark_f(fd, false); }
            0x28 | 0x29 => { self.load_f(0, fs); self.load_f(1, ft); ss(if f == 0x28 { 0x5f } else { 0x5d }, 0, 0, 1); self.save_f(fd, 0); }
            0x30 => a.storei8(st!(fcc), 0),
            0x32 | 0x34 | 0x36 => { self.load_f(0, fs); self.load_f(1, ft); a.vr(1, 0, 0x2e, 1, 0, 0); a.setccm(match f { 0x32 => E, 0x34 => A, _ => Ae }, st!(fcc)); }
            _ => return false,
        }
        true
    }
    // --- 128-bit integer instructions
    fn mmi(&mut self, op: u32) -> bool {
        let a = self.a; let (rs, rt, rd, sa) = ((op >> 21 & 31) as i32, (op >> 16 & 31) as i32, (op >> 11 & 31) as i32, (op >> 6 & 31) as i32); let f = op & 63; let (hi, lo) = (st!(hi), st!(lo)); let (s, t) = (gpr(rs), gpr(rt));
        if rd == 0 && !matches!((f, sa), (9, 0x10 | 0x1c | 0 | 4 | 0x0c) | (0x29, 0 | 0x0c)) { return false; } // the multiply family still writes HI and LO
        if f == 0x18 || f == 0x19 { // MULT1, MULTU1
            let (x, y) = self.both(rs, rt); if f == 0x18 { a.movsxdr(RAX, x); a.movsxdr(RCX, y); } else { a.mov(0, RAX, x); a.mov(0, RCX, y); }
            a.imul(1, RAX, RCX); a.mov(1, RCX, RAX); a.shift(SAR, 1, RCX, 32); a.store(1, m(hi.base, hi.disp + 8), RCX); a.movsxdr(RAX, RAX); a.store(1, m(lo.base, lo.disp + 8), RAX); self.set(rd); return true;
        }
        let two = |map, opc| { a.vload(0, s); a.vm(map, 1, opc, 0, 0, t); 0 }; let swapped = |opc| { a.vload(0, t); a.vm(1, 1, opc, 0, 0, s); 0 }; // rs op rt, rt op rs; the result's register is returned
        let shift = |wide: bool, kind, n| { a.vload(0, t); if wide { a.vshiftd(kind, 0, 0, n); } else { a.vshiftw(kind, 0, 0, n); } 0 }; let shuffle = |i| { a.vload(0, t); a.vshufi(0, 0, i); 0 };
        let halves = |i| { a.vload(0, t); a.vri(1, 3, 0x70, 0, 0, 0, i); a.vri(1, 2, 0x70, 0, 0, 0, i); 0 };
        let x = match (f, sa) {
            (0x34, _) => shift(false, 6, sa & 15), (0x36, _) => shift(false, 2, sa & 15), (0x37, _) => shift(false, 4, sa & 15), (0x3c, _) => shift(true, 6, sa), (0x3e, _) => shift(true, 2, sa), (0x3f, _) => shift(true, 4, sa),
            (0x10 | 0x12, _) => { let r = if f == 0x10 { hi } else { lo }; a.load(1, RAX, m(r.base, r.disp + 8)); self.set(rd); return true; }
            (0x30, 3) => { a.vload(0, lo); a.vload(1, hi); a.vr(1, 1, 0x6c, 2, 0, 1); a.vr(1, 1, 0x6d, 3, 0, 1); a.vm(2, 1, 0x00, 2, 2, env!(pool.low_halves)); a.vm(2, 1, 0x00, 3, 3, env!(pool.low_halves)); a.vr(1, 1, 0x6c, 2, 2, 3); 2 } // PMFHL.LH
            (0x08, 0x00) => two(1, 0xfe), (0x08, 0x01) => two(1, 0xfa), (0x08, 0x04) => two(1, 0xfd), (0x08, 0x05) => two(1, 0xf9), (0x08, 0x08) => two(1, 0xfc), (0x08, 0x09) => two(1, 0xf8), (0x08, 0x02) => two(1, 0x66), (0x08, 0x06) => two(1, 0x65),
            (0x08, 0x0a) => two(1, 0x64), (0x08, 0x03) => two(2, 0x3d), (0x08, 0x07) => two(1, 0xee), (0x08, 0x14) => two(1, 0xed), (0x08, 0x15) => two(1, 0xe9), (0x08, 0x18) => two(1, 0xec), (0x08, 0x19) => two(1, 0xe8),
            (0x08, 0x12) => swapped(0x62), (0x08, 0x16) => swapped(0x61), (0x08, 0x1a) => swapped(0x60), (0x08, 0x13) => { a.vload(0, t); a.vmi(1, 0, 0xc6, 0, 0, s, 0x88); 0 }
            (0x08, 0x17) => { a.vload(0, t); a.vload(1, s); for x in 0..2 { a.vshiftd(6, x, x, 16); a.vshiftd(4, x, x, 16); } a.vr(1, 1, 0x6b, 0, 0, 1); 0 } // keep the low half of every element, then pack
            (0x08, 0x1b) => { a.vload(0, t); a.vload(1, s); for x in 0..2 { a.vshiftw(6, x, x, 8); a.vshiftw(2, x, x, 8); } a.vr(1, 1, 0x67, 0, 0, 1); 0 }
            (0x28, 0x02) => two(1, 0x76), (0x28, 0x06) => two(1, 0x75), (0x28, 0x0a) => two(1, 0x74), (0x28, 0x03) => two(2, 0x39), (0x28, 0x07) => two(1, 0xea), (0x28, 0x14) => two(1, 0xdd), (0x28, 0x15) => two(1, 0xd9), (0x28, 0x18) => two(1, 0xdc), (0x28, 0x19) => two(1, 0xd8),
            (0x28, 0x1b) => { a.vload(0, t); a.vload(1, s); a.vstore(m(RSP, 32), 0); a.vstore(m(RSP, 48), 1); a.load(0, RAX, st!(sa)); a.vload(0, mx(RSP, 32, RAX, 0)); 0 } // QFSRV
            (0x28, 0x12) => swapped(0x6a), (0x28, 0x16) => swapped(0x69), (0x28, 0x1a) => swapped(0x68),
            (0x09, 0x0e) => swapped(0x6c), (0x09, 0x12) => two(1, 0xdb), (0x09, 0x13) => two(1, 0xef), (0x09, 0x08) => { a.vload(0, hi); 0 } (0x09, 0x09) => { a.vload(0, lo); 0 }
            (0x09, 0x10 | 0x1c) => { // PMADDH, PMULTH: eight products, in the lane order of HI and LO
                a.vload(0, s); a.vload(1, t); a.vr(1, 1, 0xd5, 2, 0, 1); a.vr(1, 1, 0xe5, 3, 0, 1); a.vr(1, 1, 0x61, 0, 2, 3); a.vr(1, 1, 0x69, 1, 2, 3); a.vr(1, 1, 0x6c, 2, 0, 1); a.vr(1, 1, 0x6d, 3, 0, 1);
                if sa == 0x10 { a.vm(1, 1, 0xfe, 2, 2, lo); a.vm(1, 1, 0xfe, 3, 3, hi); } a.vstore(lo, 2); a.vstore(hi, 3); a.vri(1, 0, 0xc6, 2, 2, 3, 0x88); a.vshufi(2, 2, 0xd8); 2
            }
            (0x09 | 0x29, 0x00 | 0x0c) | (0x09, 0x04) => { // two 64-bit products from words 0 and 2, optionally added to or taken from HI:LO
                a.vload(0, s); if f == 9 { a.vm(2, 1, 0x28, 0, 0, t); } else { a.vm(1, 1, 0xf4, 0, 0, t); }
                if sa != 0x0c { a.vload(1, lo); a.vload(2, hi); a.vri(1, 1, 0x73, 6, 2, 2, 32); a.vblend(1, 2, 1, 5); a.vr(1, 1, if sa != 0 { 0xfb } else { 0xd4 }, 0, 1, 0); }
                a.vshufi(1, 0, 0x08); a.vr(2, 1, 0x25, 1, 0, 1); a.vstore(lo, 1); a.vshufi(1, 0, 0x0d); a.vr(2, 1, 0x25, 1, 0, 1); a.vstore(hi, 1); 0
            }
            (0x09, 0x1b) => halves(0x1b), (0x09, 0x1e) => shuffle(0xc6), (0x09, 0x1f) => shuffle(0xc9),
            (0x29, 0x0e) => two(1, 0x6d), (0x29, 0x12) => two(1, 0xeb), (0x29, 0x13) => { two(1, 0xeb); a.vr(1, 1, 0x76, 1, 1, 1); a.vr(1, 1, 0xef, 0, 0, 1); 0 } (0x29, 0x1b) => halves(0), (0x29, 0x1e) => shuffle(0xd8),
            _ => return false,
        };
        if rd != 0 { a.vstore(gpr(rd), x); self.forget(rd); } true
    }
    fn cop2(&mut self, op: u32, k: usize) -> bool {
        let a = self.a; let (rs, ft, fs) = (op >> 21 & 31, (op >> 16 & 31) as i32, (op >> 11 & 31) as i32);
        if rs == 1 { if ft != 0 { a.vload(0, self.vu.vf(fs, 0)); a.vstore(gpr(ft), 0); self.forget(ft); } return true; }
        if rs == 5 { if fs != 0 { a.vload(0, gpr(ft)); a.vstore(self.vu.vf(fs, 0), 0); self.vu.mark(fs, false); } return true; }
        if rs == 2 { if fs < 16 { a.movzx16(RAX, self.vu.vi(fs)); } else { a.movsxd(RAX, self.vu.vi(fs)); } self.set(ft); return true; } // CFC2
        if rs == 6 { match fs { 0 | 17 | 26 | 29 => {} 20 | 28 => return false, _ => { let v = self.using(ft); if fs < 16 { a.movzx16r(RAX, v); a.store(0, self.vu.vi(fs), RAX); } else { a.store(0, self.vu.vi(fs), v); } } } return true; } // CTC2
        if rs < 16 { return false; }
        if let Some(r) = self.vu.upper(op, true) {
            match self.vu.flags { Flags::Mac => { a.store(0, self.vu.vi(17), RAX); a.load(0, RDX, self.vu.vi(16)); self.vu.status(); a.store(0, self.vu.vi(16), RDX); } Flags::Clip => a.store(0, self.vu.vi(18), RAX), Flags::None => {} }
            self.vu.commit(r); return true;
        }
        let (f, dest) = (extended(op), op >> 21 & 15); if op & 63 < 0x3c { return false; }
        match f {
            0x30 | 0x31 => {}
            0x38..=0x3a => { // the result may have to wait for the instructions that read Q too early
                let (Some(&next), Some(&then)) = (self.code.get(k + 1), self.code.get(k + 2)) else { return false }; let late = VuCore::early(next, then);
                self.vu.divide(f - 0x38, self.vu.vf(fs, (op >> 21 & 3) as i32), self.vu.vf(ft, (op >> 23 & 3) as i32), if late { st!(vu.held_q) } else { self.vu.vi(22) }); if late { a.storei(0, st!(vu.held), 1); } return true;
            }
            0x3b => return true, // WAITQ
            0x40 | 0x41 => { // the random register
                if f == 0x40 { a.load(0, RAX, self.vu.vi(20)); a.mov(0, RCX, RAX); a.mov(0, RDX, RAX); a.shift(SHR, 0, RCX, 4); a.shift(SHR, 0, RDX, 22); a.alu(Xor, 0, RCX, RDX); a.alui(And, 0, RCX, 1); a.alu(Add, 0, RAX, RAX); a.alu(Xor, 0, RAX, RCX); a.alui(And, 0, RAX, 0x7fffff); a.alui(Or, 0, RAX, 0x3f800000); a.store(0, self.vu.vi(20), RAX); }
                if ft != 0 { let clean = dest == 15 && f == 0x40; a.vbroadcast(6, self.vu.vi(20)); self.vu.merge(6, self.vu.vf(ft, 0), dest); self.vu.commit(Made { reg: ft, clean }); } return true;
            }
            _ => return false, // the rest goes to the interpreter
        }
        if ft != 0 { let clean = self.vu.is_clean(fs) && (dest == 15 || self.vu.is_clean(ft)); a.vload(6, self.vu.vf(fs, 0)); if f == 0x31 { a.vperm(6, 6, 0x39); } self.vu.merge(6, self.vu.vf(ft, 0), dest); self.vu.commit(Made { reg: ft, clean }); }
        true
    }
    // --- everything that is not a branch
    /// Uses the previous result of a division started just before; the new one shows after it.
    fn late_q(&self, op: u32, k: usize) -> bool {
        if !VuCore::reads_q(op) { return false; } let w = |back: usize| if k >= back { self.code[k - back] } else { self.before[2 + k - back] }; let (p1, p2) = (w(1), w(2));
        VuCore::divides(p1) || (VuCore::divides(p2) && VuCore::early(p1, op))
    }
    fn plain(&mut self, op: u32, k: usize) { if op == 0 { return; } self.pin = !0; let late = self.late_q(op, k); if !self.native(op, k) { self.interpret(op, k); return; }
        if late { let a = self.a; let no = Label::default(); a.alumi(Cmp, 0, st!(vu.held), 0); a.jcc(E, &no); a.load(0, RAX, st!(vu.held_q)); a.store(0, self.vu.vi(22), RAX); a.storei(0, st!(vu.held), 0); a.bind(&no); }
    }
    fn put(&mut self, w: i32, rd: i32) -> bool { if w != 0 { self.set(rd); } else { self.sx32(rd); } true }
    fn alu(&mut self, o: Alu, w: i32, op: u32) -> bool { let (x, y) = self.both((op >> 21 & 31) as i32, (op >> 16 & 31) as i32); self.a.mov(w, RAX, x); self.a.alu(o, w, RAX, y); self.put(w, (op >> 11 & 31) as i32) }
    fn less(&mut self, c: Cc, op: u32) -> bool { let (x, y) = self.both((op >> 21 & 31) as i32, (op >> 16 & 31) as i32); self.a.alu(Cmp, 1, x, y); self.a.setcc(c, RAX); self.a.movzx8r(RAX, RAX); self.put(1, (op >> 11 & 31) as i32) }
    fn shift(&mut self, o: i32, w: i32, n: i32, op: u32) -> bool { let t = self.using((op >> 16 & 31) as i32); self.a.mov(w, RAX, t); self.a.shift(o, w, RAX, n); self.put(w, (op >> 11 & 31) as i32) }
    fn shiftv(&mut self, o: i32, w: i32, op: u32) -> bool { let (x, y) = self.both((op >> 21 & 31) as i32, (op >> 16 & 31) as i32); self.a.mov(0, RCX, x); self.a.mov(w, RAX, y); self.a.shiftcl(o, w, RAX); self.put(w, (op >> 11 & 31) as i32) }
    fn special(&mut self, op: u32, k: usize) -> bool {
        let a = self.a; let (rs, rt, rd, sa) = ((op >> 21 & 31) as i32, (op >> 16 & 31) as i32, (op >> 11 & 31) as i32, (op >> 6 & 31) as i32);
        match op & 63 {
            0x00 => self.shift(SHL, 0, sa, op), 0x02 => self.shift(SHR, 0, sa, op), 0x03 => self.shift(SAR, 0, sa, op), 0x04 => self.shiftv(SHL, 0, op), 0x06 => self.shiftv(SHR, 0, op), 0x07 => self.shiftv(SAR, 0, op),
            0x0a | 0x0b => { if rd != 0 { let (x, y) = self.both(rs, rt); a.test(1, y, y); let d = self.host[rd as usize]; if d >= 0 { a.mov(1, RAX, d); } else { a.load(1, RAX, gpr(rd)); } a.cmov(if op & 1 != 0 { Ne } else { E }, 1, RAX, x); self.set(rd); } true }
            0x0f => true,
            0x10 => { a.load(1, RAX, st!(hi)); self.set(rd); true } 0x12 => { a.load(1, RAX, st!(lo)); self.set(rd); true }
            0x11 => { let v = self.using(rs); a.store(1, st!(hi), v); true } 0x13 => { let v = self.using(rs); a.store(1, st!(lo), v); true }
            0x14 => self.shiftv(SHL, 1, op), 0x16 => self.shiftv(SHR, 1, op), 0x17 => self.shiftv(SAR, 1, op),
            0x18 | 0x19 => {
                let (x, y) = self.both(rs, rt); if op & 1 == 0 { a.movsxdr(RAX, x); a.movsxdr(RCX, y); } else { a.mov(0, RAX, x); a.mov(0, RCX, y); }
                a.imul(1, RAX, RCX); a.mov(1, RCX, RAX); a.shift(SAR, 1, RCX, 32); a.store(1, st!(hi), RCX); a.movsxdr(RAX, RAX); a.store(1, st!(lo), RAX); self.set(rd); true
            }
            0x1a | 0x1b => { // a divisor of 0 or -1 is left to the interpreter
                let (x, y) = self.both(rs, rt); a.test(0, y, y); a.jcc(E, &self.slow); let signed = op & 1 == 0; if signed { a.alui(Cmp, 0, y, -1); a.jcc(E, &self.slow); }
                a.mov(0, RAX, x); a.idiv(signed, y); a.movsxdr(RAX, RAX); a.movsxdr(RDX, RDX); a.store(1, st!(lo), RAX); a.store(1, st!(hi), RDX); self.finish(op, k); true
            }
            0x20 | 0x21 => self.alu(Add, 0, op), 0x22 | 0x23 => self.alu(Sub, 0, op), 0x24 => self.alu(And, 1, op), 0x25 => self.alu(Or, 1, op), 0x26 => self.alu(Xor, 1, op),
            0x27 => { let (x, y) = self.both(rs, rt); a.mov(1, RAX, x); a.alu(Or, 1, RAX, y); a.not(1, RAX); self.set(rd); true }
            0x2a => self.less(L, op), 0x2b => self.less(B, op), 0x2c | 0x2d => self.alu(Add, 1, op), 0x2e | 0x2f => self.alu(Sub, 1, op),
            0x38 => self.shift(SHL, 1, sa, op), 0x3a => self.shift(SHR, 1, sa, op), 0x3b => self.shift(SAR, 1, sa, op), 0x3c => self.shift(SHL, 1, sa + 32, op), 0x3e => self.shift(SHR, 1, sa + 32, op), 0x3f => self.shift(SAR, 1, sa + 32, op),
            _ => false,
        }
    }
    fn native(&mut self, op: u32, k: usize) -> bool {
        let a = self.a; let (rs, rt, rd) = ((op >> 21 & 31) as i32, (op >> 16 & 31) as i32, (op >> 11 & 31) as i32); let imm = op as i16 as i32; let z = (op & 0xffff) as i32; let main = op >> 26;
        match main {
            0x00 => return self.special(op, k),
            0x08 | 0x09 => if rs != 0 { let b = self.using(rs); a.lea(0, RAX, m(b, imm)); self.sx32(rt); } else { a.movi(RAX, imm as i64 as u64); self.set(rt); },
            0x18 | 0x19 => { if rs != 0 { let b = self.using(rs); a.lea(1, RAX, m(b, imm)); } else { a.movi(RAX, imm as i64 as u64); } self.set(rt); }
            0x0a | 0x0b => { let b = self.using(rs); a.alui(Cmp, 1, b, imm); a.setcc(if main & 1 != 0 { B } else { L }, RAX); a.movzx8r(RAX, RAX); self.set(rt); }
            0x0c => { let b = self.using(rs); a.mov(0, RAX, b); a.alui(And, 0, RAX, z); self.set(rt); }
            0x0d | 0x0e => { let b = self.using(rs); a.mov(1, RAX, b); a.alui(if main == 0x0d { Or } else { Xor }, 1, RAX, z); self.set(rt); }
            0x0f => { a.movi(RAX, (op << 16) as i32 as i64 as u64); self.set(rt); }
            0x10 => { // COP0: the counter is the cycle count
                let reg = |n: i32| { let b = st!(cop0); m(b.base, b.disp + n * 4) };
                match rs { 0 => { if rd == 9 { a.lea(0, RAX, m(R12, -self.after(k))); a.movsxdr(RAX, RAX); } else { a.movsxd(RAX, reg(rd)); } self.set(rt); } 4 => { let v = self.using(rt); a.store(0, reg(rd), v); }
                    0x10 if op & 63 == 0x38 => a.alumi(Or, 0, reg(12), 0x10000), 0x10 if op & 63 == 0x39 => a.alumi(And, 0, reg(12), !0x10000), _ => return false }
            }
            0x01 => { // MTSAB, MTSAH
                if rt != 0x18 && rt != 0x19 { return false; } let b = self.using(rs); a.mov(0, RAX, b); a.alui(Xor, 0, RAX, imm); a.alui(And, 0, RAX, if rt == 0x18 { 15 } else { 7 }); if rt == 0x19 { a.alu(Add, 0, RAX, RAX); } a.store(0, st!(sa), RAX);
            }
            0x11 => return self.cop1(op, k), 0x12 => return self.cop2(op, k), 0x1c => return self.mmi(op),
            0x20 | 0x21 | 0x23 | 0x24 | 0x25 | 0x27 | 0x37 => {
                self.address(op, 0); match main { 0x20 => a.movsx8(RAX, MEM), 0x21 => a.movsx16(RAX, MEM), 0x23 => a.movsxd(RAX, MEM), 0x24 => a.movzx8(RAX, MEM), 0x25 => a.movzx16(RAX, MEM), 0x27 => a.load(0, RAX, MEM), _ => a.load(1, RAX, MEM) }
                self.set(rt); self.finish(op, k);
            }
            0x22 | 0x26 | 0x1a | 0x1b => { // LWL, LWR, LDL, LDR: part of an unaligned value; ecx = its place in bits
                if rt == 0 { return false; } let wide = main < 0x20; let w = wide as i32; let top = if wide { 56 } else { 24 };
                let v = self.using(rt); self.pin = self.stamp[v as usize]; self.address(op, 0); self.pin = !0; a.mov(0, RDX, RAX); a.alui(And, 0, RAX, if wide { -8 } else { -4 }); a.load(w, RAX, MEM);
                a.mov(0, RCX, RDX); a.alui(And, 0, RCX, if wide { 7 } else { 3 }); a.shift(SHL, 0, RCX, 3);
                if main & 0x3f == 0x22 || main == 0x1a { a.movi(RDX, if wide { 0x00ffffffffffffff } else { 0x00ffffff }); a.shiftcl(SHR, w, RDX); a.alu(And, w, RDX, v); a.alui(Xor, 0, RCX, top); a.shiftcl(SHL, w, RAX); a.alu(Or, w, RAX, RDX); if !wide { a.movsxdr(RAX, RAX); } }
                else {
                    a.alui(Xor, 0, RCX, top); if wide { a.movi(RDX, -256i64 as u64); } else { a.movi(RDX, 0xffffff00); } a.shiftcl(SHL, w, RDX); a.alu(And, w, RDX, v); a.alui(Xor, 0, RCX, top); a.shiftcl(SHR, w, RAX); a.alu(Or, w, RAX, RDX);
                    if !wide { let (part, done) = (Label::default(), Label::default()); a.whole(RAX); a.test(0, RCX, RCX); a.jcc(Ne, &part); a.movsxdr(RAX, RAX); a.jmp(&done); a.bind(&part); a.mov(1, RDX, v); a.shift(SHR, 1, RDX, 32); a.shift(SHL, 1, RDX, 32); a.alu(Or, 1, RAX, RDX); a.bind(&done); }
                }
                self.set(rt); self.finish(op, k);
            }
            0x28 | 0x29 | 0x2b | 0x3f => { let v = self.using(rt); self.pin = self.stamp[v as usize]; self.address(op, 0); self.pin = !0; match main { 0x28 => a.store8(MEM, v), 0x29 => a.store16(MEM, v), 0x2b => a.store(0, MEM, v), _ => a.store(1, MEM, v) } self.finish(op, k); }
            0x1e => { self.address(op, 16); a.vload(0, MEM); if rt != 0 { a.vstore(gpr(rt), 0); self.forget(rt); } self.finish(op, k); }
            0x1f => { self.address(op, 16); a.vload(0, gpr(rt)); a.vstore(MEM, 0); self.finish(op, k); }
            0x31 => { self.address(op, 0); a.load(0, RAX, MEM); a.store(0, fpr(rt), RAX); self.mark_f(rt, false); self.finish(op, k); }
            0x39 => { self.address(op, 0); a.load(0, RDX, fpr(rt)); a.store(0, MEM, RDX); self.finish(op, k); }
            0x36 => { self.address(op, 16); a.vload(0, MEM); if rt != 0 { a.vstore(self.vu.vf(rt, 0), 0); self.vu.mark(rt, false); } self.finish(op, k); }
            0x3e => { self.address(op, 16); a.vload(0, self.vu.vf(rt, 0)); a.vstore(MEM, 0); self.finish(op, k); }
            0x2f | 0x33 => {}
            _ => return false,
        }
        true
    }
}
