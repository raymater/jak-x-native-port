//! Recompiles the micro-programs of one vector unit. Blocks are specific to a start address and to how many instructions remain
//! before a pending Q or P result shows, which makes all pipeline timing known when code is generated.
use super::arena::{Arena, Pool, reserve};
use super::vu_emit::{Flags, VuEmit, lanes};
use super::x64::{Alu::*, Cc::*, *};
use crate::ee::quad::Quad;
use crate::ee::vu::{VuCore, VuUnit, efu, extended, un, waits_q};
use crate::core::stop::env_on;
use crate::stop;
use std::mem::offset_of;
// Register use inside blocks: rbx = VuUnit, r12 = its registers (VuCore), r13 = Env, r14 = data memory, r15 = entry table.
const MAX_PAIRS: usize = 64;
const KEYS: usize = 1 << 21; // address (11 bits), Q delay (4), P delay (6)
fn key_of(pc: u32, q: u32, p: u32) -> u32 { (pc >> 3 & 0x7ff) | q << 11 | p << 15 }
/// An instruction that reads flags gathered since the program last cleared them.
fn adds_up(w: &[u8]) -> bool { let w = u64::from_le_bytes(w.try_into().unwrap()); let lo = w as u32; w >> 63 == 0 && match lo >> 25 { 0x14 | 0x17 => true, 0x16 => lo & 0x2007c0 != 0, _ => false } }
/// The status flags that were not kept, from the arithmetic flags they come from.
fn settle(u: &mut VuUnit) { let s = |m: u32| (m & 15 != 0) as u32 | (m & 0xf0 != 0) as u32 * 2; u.status = u.mac.map(s); u.status_now = s(u.mac_now); u.v.vi[16] = u.status_now; }
fn is_jump(lo: u32, hi: u32) -> bool { hi >> 31 == 0 && matches!(lo >> 25, 0x20 | 0x21 | 0x24 | 0x25 | 0x28 | 0x29 | 0x2c..=0x2f) }
#[repr(C)]
struct Env { pool: Pool, spill: Quad, seen_sign: Quad, seen_zero: Quad, unit: *mut VuUnit, jit: *mut VuJit, core: *mut VuCore, budget: i32, key: u32, flags: [[u32; MAX_PAIRS + 4]; 3] }
struct Block { key: u32, pairs: usize, src: usize, next: i32, entry: usize }
pub struct VuJit {
    env: Box<Env>, arena: Arena, a: Asm, enter: usize, finish: *const u8, missing: usize, over: *const u8, foreign: *const u8, code: *mut u8,
    filled: std::cell::Cell<u64>, entries: *mut u64, heads: *mut i32,          // native address per key, newest block per key plus one
    blocks: Vec<Block>, live: Vec<u32>, source: Vec<u64>, seen: Vec<u8>, // `seen`: the program memory the live blocks were checked against
    sticky: bool,                                // some program reads the flags that add up; until one does, they are not kept
    loads: u64, stores: u64, translated: u64, changes: u64, interpreted: u64,
}
called! {
    fn find_block(j: *mut VuJit, key: u32) -> usize { unsafe { let j = &mut *j; let u = j.env.unit; j.find(&*u, key) } }
    fn runaway(e: *const Env) { let u = unsafe { &*(*e).unit }; stop!("VU{} micro-program does not end", u.unit) }
    fn foreign() { stop!("VU0 access to VU1 registers is not supported") }
    fn kick_out(u: *mut VuUnit, quad: u32) { unsafe { (*u).send(quad) } }
    fn efu_out(u: *mut VuUnit, op: u32) { let u = unsafe { &mut *u }; if let Some((r, _)) = efu(&u.v, op) { u.p_next = un(r); } }
    fn other_out(c: *mut VuCore, op: u32) { unsafe { (*c).exec(op); } }
}
impl VuJit {
    pub fn new(u: &VuUnit) -> Box<VuJit> {
        let arena = Arena::new(32 << 20, 4 << 20); let a = Asm::new(arena.begin()); let z = Quad::default(); let n = std::ptr::null_mut();
        let env = Box::new(Env { pool: Pool::default(), spill: z, seen_sign: z, seen_zero: z, unit: n, jit: std::ptr::null_mut(), core: std::ptr::null_mut(), budget: 0, key: 0, flags: [[0; MAX_PAIRS + 4]; 3] });
        let e = |o: usize| m(R13, o as i32);
        let entries = reserve(KEYS * 8, false).cast::<u64>(); let enter = a.at() as usize;
        #[cfg(target_arch = "x86")] { a.fix(R13, &raw const *env as u32); a.fix(R15, entries as u32); Self::place(&a, u); arena.prologue(&a); a.load(0, RAX, e(offset_of!(Env, key))); }
        #[cfg(target_arch = "x86_64")] { arena.prologue(&a); a.mov(1, RBX, RDI); a.mov(1, R13, RSI); a.mov(1, R14, RDX); a.mov(1, R15, RCX); a.load(1, R12, e(offset_of!(Env, core))); a.mov(0, RAX, R8); }
         a.jmp_mem(mx(R15, 0, RAX, 3)); // rdi = unit, rsi = Env, rdx = data, rcx = entries, r8 = key
        let finish = a.at(); a.alui(Or, 0, RAX, i32::MIN); // program ended; bit 31 tells it from a hand-over
        let give_up = a.at(); arena.epilogue(&a);
        let missing = a.at() as usize; a.store(0, m(RSP, 24), RAX); a.load(1, RDI, e(offset_of!(Env, jit))); a.mov(0, RSI, RAX); a.movi(RAX, find_block as *const () as u64); a.call_reg(RAX);
        a.mov(1, RCX, RAX); a.load(0, RAX, m(RSP, 24)); a.test(1, RCX, RCX); a.jcc_to(E, give_up); a.jmp_reg(RCX);
        let over = a.at(); a.mov(1, RDI, R13); a.movi(RAX, runaway as *const () as u64); a.call_reg(RAX);
        let foreign_ = a.at(); a.movi(RAX, foreign as *const () as u64); a.call_reg(RAX);
        let code = a.at();
        let seen = unsafe { std::slice::from_raw_parts(u.code, u.code_mask as usize + 1) }.to_vec();
        Box::new(VuJit { env, arena, a, enter, finish, missing, over, foreign: foreign_, code, filled: Default::default(), entries, heads: reserve(KEYS * 4, false).cast(), blocks: vec![], live: vec![], source: vec![], seen, sticky: u.unit == 0 || env_on("PS2RT_VERIFY_VU") || env_on("PS2RT_ALL_FLAGS"), loads: !0, stores: !0, translated: 0, changes: 0, interpreted: 0 })
    }
    /// The part of the table for that P delay: few of the 64 are ever met, and the others take no memory.
    fn fill(&self, key: u32) { let p = key >> 15 & 63; let f = self.filled.get(); if f >> p & 1 == 0 { self.filled.set(f | 1 << p); for k in 0..1usize << 15 { unsafe { self.entries.add((p as usize) << 15 | k).write(self.missing as u64); } } } }
    /// Tells the assembler where the unit is; true if it has moved.
    #[cfg(target_arch = "x86")]
    fn place(a: &Asm, u: &VuUnit) -> bool { let mut moved = false; for (r, v) in [(RBX, &raw const *u as u32), (R12, &raw const u.v as u32), (R14, u.v.data as u32)] { moved |= a.fix(r, v); } moved }
    fn flush(&mut self) { for k in self.live.drain(..) { unsafe { self.entries.add(k as usize).write(self.missing as u64); } } }
    fn reset(&mut self) { self.flush(); for b in &self.blocks { unsafe { self.heads.add(b.key as usize).write(0); } } self.blocks.clear(); self.source.clear(); self.a.seek(self.code); }
    fn open(&mut self, key: u32, entry: usize) { unsafe { self.entries.add(key as usize).write(entry as u64); } self.live.push(key); }
    fn find(&mut self, u: &VuUnit, key: u32) -> usize {
        let first = key & 0x7ff; let mut k = unsafe { *self.heads.add(key as usize) } - 1;
        while k >= 0 {
            let b = &self.blocks[k as usize]; k = b.next; if (0..b.pairs).any(|i| u.word((first + i as u32) * 8) != self.source[b.src + i]) { continue; }
            let entry = b.entry; if entry != 0 { self.open(key, entry); } return entry;
        }
        self.translate(u, key)
    }
    fn translate(&mut self, u: &VuUnit, key: u32) -> usize {
        let _t = crate::core::spent::on(crate::core::spent::On::Vu); if self.arena.left(self.a.at()) < 1 << 20 { self.reset(); }
        let (first, count) = (key & 0x7ff, (u.code_mask + 1) / 8); let mut code: Vec<u64> = vec![]; let mut open = false; let mut k = first; // open: the next instruction is a delay slot
        while k < count && code.len() < MAX_PAIRS {
            let w = u.word(k * 8); let jump = is_jump(w as u32, (w >> 32) as u32); let end = w >> 62 & 1 != 0;
            if open { let p = *code.last().unwrap(); if jump || (end && is_jump(p as u32, (p >> 32) as u32) && p >> 62 & 1 == 0) { code.pop(); } else { code.push(w); } open = false; break; }
            code.push(w); open = jump || end; k += 1;
        }
        if open { code.pop(); } // no room for its delay slot
        let mut entry = 0;
        if code.is_empty() { code = (0..if first < count - 1 { 2 } else { 1 }).map(|i| u.word((first + i) * 8)).collect(); }
        else { entry = self.a.at() as usize; Gen::new(self, u, key, &code).block(); self.translated += 1; self.open(key, entry); }
        let head = unsafe { &mut *self.heads.add(key as usize) }; self.blocks.push(Block { key, pairs: code.len(), src: self.source.len(), next: *head - 1, entry }); *head = self.blocks.len() as i32; self.source.extend(code); entry
    }
    /// From the unit's current address to the end of the program, on the registers `core`.
    pub fn run(&mut self, u: &mut VuUnit, core: *mut VuCore) {
        let stores = unsafe { *u.stores };
        if self.loads != u.loads || self.stores != stores {
            self.loads = u.loads; self.stores = stores; let now = unsafe { std::slice::from_raw_parts(u.code, self.seen.len()) }; if self.seen != now { self.seen.copy_from_slice(now); self.flush(); self.changes += 1; if !self.sticky && now.chunks_exact(8).any(adds_up) { settle(u); self.reset(); self.sticky = true; } }
        }
        self.env.jit = self; self.env.unit = u; self.env.budget = 2_000_000; self.env.core = core;
        let key = key_of(u.pc, u.q_left, u.p_left); self.fill(key);
        #[cfg(target_arch = "x86_64")] let key = { let enter: extern "sysv64-unwind" fn(*mut VuUnit, *mut Env, *mut u8, *const u64, u32) -> u32 = unsafe { std::mem::transmute(self.enter) }; enter(u, &mut *self.env, u.v.data, self.entries, key) };
        #[cfg(target_arch = "x86")] let key = { // the unit's own registers are the ones the code knows
            if Self::place(&self.a, u) { self.reset(); } self.env.key = key; let own = &raw mut u.v; self.env.core = own; let enter: extern "C" fn() -> u32 = unsafe { std::mem::transmute(self.enter) };
            if own == core { enter() } else { unsafe { std::ptr::swap(own, core); (*own).data = (*core).data; let k = enter(); let data = (*own).data; std::ptr::swap(own, core); (*own).data = data; k } }
        };
        u.pc = (key & 0x7ff) * 8; u.q_left = key >> 11 & 15; u.p_left = key >> 15 & 63;
        if key >> 31 == 0 { if !self.sticky { settle(u); } // control flow no block can express
            self.interpreted += 1; if core == &mut u.v as *mut VuCore { u.interpret(); } else { let own = u.v; unsafe { u.v = *core; u.v.data = own.data; u.interpret(); *core = u.v; } }
        }
    }
    pub fn report(&self, unit: i32) { eprintln!("[jit] VU{unit} blocks={} code={} KB program changes={} runs finished by the interpreter={}", self.translated, (self.a.at() as usize - self.arena.begin() as usize) / 1024, self.changes, self.interpreted); }
}
impl Drop for VuJit { fn drop(&mut self) { { crate::sys::release(self.entries.cast(), KEYS * 8); crate::sys::release(self.heads.cast(), KEYS * 4); } } }
const TAKEN: M = m(RSP, 8);
const TARGET: M = m(RSP, 16);
/// Instructions that produced a value of one flag register; `sets` take effect at once.
struct Flag { kind: usize, at: Vec<usize>, sets: Vec<usize>, last: Option<usize> }
impl Flag { fn new(kind: usize) -> Flag { Flag { kind, at: vec![], sets: vec![], last: None } } fn made(&mut self, i: usize) { self.last = Some(i); self.at.push(i); } }
struct Gen<'a> {
    a: &'a Asm, j: &'a VuJit, u: &'a VuUnit, e: VuEmit<'a>, pc: u32, code: &'a [u64], n: usize, i: usize,
    q_at: i32, p_at: i32,                        // instruction at whose start the pending Q or P result shows, -1 if none
    up: i32, wrote: i32, before: i32,            // vector register the upper half writes; integer registers written by this and the previous instruction
    always: bool, indirect: bool, target: u32,
    need_mac: Vec<bool>, need_later: [u32; 3], sticky: bool, eager: bool, last_fmac: Option<usize>, mac: Flag, clip: Flag, status: Flag,
}
macro_rules! at { ($f:ident) => { m(RBX, offset_of!(VuUnit, $f) as i32) }; ($f:ident, $k:expr) => { m(RBX, offset_of!(VuUnit, $f) as i32 + $k as i32 * 4) } }
macro_rules! env { ($($f:tt)*) => { m(R13, offset_of!(Env, $($f)*) as i32) } }
fn slot(kind: usize, k: usize) -> M { m(R13, (offset_of!(Env, flags) + (kind * (MAX_PAIRS + 4) + k) * 4) as i32) }
fn entry_now(kind: usize) -> M { [at!(mac_now), at!(clip_now), at!(status_now)][kind] }
fn entry_array(kind: usize, k: usize) -> M { [at!(mac, k), at!(clip, k), at!(status, k)][kind] }
fn latest(f: &Flag) -> M { f.last.map_or(entry_now(f.kind), |k| slot(f.kind, k)) }
/// The value the lower pipe sees at instruction k: what was produced four instructions earlier.
fn visible(f: &Flag, k: usize) -> M {
    let w = f.at.iter().filter(|&&x| x + 4 <= k).chain(f.sets.iter().filter(|&&x| x < k)).max();
    if let Some(&w) = w { slot(f.kind, w) } else if k >= 3 { entry_now(f.kind) } else { entry_array(f.kind, k + 1) }
}
/// Arithmetic that updates the MAC and status flags.
fn is_fmac(hi: u32) -> bool { let f = hi & 63; if f < 0x3c { return !((0x10..0x18).contains(&f) || matches!(f, 0x1d | 0x1f | 0x2b | 0x2f)); } let f = extended(hi); f < 0x10 || (0x18..0x1d).contains(&f) || f == 0x1e || (0x20..0x2f).contains(&f) }
fn result_mask(hi: u32) -> u32 { if hi & 63 == 0x2e || (hi & 63 >= 0x3c && extended(hi) == 0x2e) { 14 } else { hi >> 21 & 15 } }
fn last_lane(dest: u32) -> i32 { (0..4).rev().find(|k| dest >> (3 - k) & 1 != 0).unwrap_or(-1) }
fn mem(lane: i32) -> M { mx(R14, lane * 4, RAX, 0) }
fn near(op: u32) -> u32 { ((op << 21) as i32 >> 21) as u32 }
impl<'a> Gen<'a> {
    fn new(j: &'a VuJit, u: &'a VuUnit, key: u32, code: &'a [u64]) -> Gen<'a> {
        Gen { a: &j.a, j, u, e: VuEmit::new(&j.a, R12, 0, R13), pc: (key & 0x7ff) * 8, code, n: code.len(), i: 0, q_at: (key >> 11 & 15) as i32 - 1, p_at: (key >> 15 & 63) as i32 - 1, up: 0, wrote: 0, before: 0, always: false, indirect: false, target: 0,
            need_mac: vec![false; code.len()], need_later: [0; 3], sticky: j.sticky, eager: false, last_fmac: None, mac: Flag::new(0), clip: Flag::new(1), status: Flag::new(2) }
    }
    fn block(&mut self) {
        let (a, n) = (self.a, self.n); if self.u.unit != 0 { self.e.exact = offset_of!(VuUnit, exact_reg) as i32; } self.e.holds = if cfg!(target_arch = "x86") { 0 } else if self.sticky { 6 } else { 8 }; self.e.trunc = self.u.unit != 0 && !env_on("PS2RT_ALL_CLAMPS");
        a.alumi(Sub, 0, env!(budget), n as i32); a.jcc_to(S, self.j.over); self.plan();
        let (mut jump, mut end) = (false, false);
        for i in 0..n {
            self.i = i; let (lo, hi) = (self.code[i] as u32, (self.code[i] >> 32) as u32);
            if i as i32 == self.q_at || (self.q_at >= 0 && waits_q(lo, hi)) { self.commit_q(); }
            if i as i32 == self.p_at { self.commit_p(); }
            let wanted = self.eager || self.need_mac[i]; let Some(r) = self.e.upper(hi & 0x01ffffff, wanted) else { self.u.bad("upper", hi, self.pc + i as u32 * 8) };
            if is_fmac(hi) && !self.eager { if self.sticky { self.gather(result_mask(hi)); } self.last_fmac = Some(i); if wanted { a.store(0, slot(0, i), RAX); self.mac.last = Some(i); } self.mac.at.push(i); }
            else if self.e.flags == Flags::Mac { a.store(0, slot(0, i), RAX); a.load(0, RDX, latest(&self.status)); self.e.status(); a.store(0, slot(2, i), RDX); self.mac.made(i); self.status.made(i); }
            else if self.e.flags == Flags::Clip { a.store(0, slot(1, i), RAX); a.store(0, self.e.vi(18), RAX); self.clip.made(i); }
            self.up = r.reg; self.wrote = 0;
            if hi >> 31 != 0 { a.storei(0, self.e.vi(21), lo as i32); } else { jump |= is_jump(lo, hi); self.lower(lo); }
            self.e.commit(r); self.before = self.wrote; if hi >> 30 & 1 != 0 && i < n - 1 { end = true; }
        }
        if self.before == 0 { a.storei(0, at!(old_valid), 0); }
        if self.sticky && !self.eager && self.last_fmac.is_some() { self.leave_sticky(); }
        for (f, reg) in [(&self.mac, 17), (&self.clip, 18), (&self.status, 16)] {
            for k in 1..4 { if self.need_later[f.kind] >> k & 1 == 0 { continue; } let (s, d) = (visible(f, n - 1 + k), entry_array(f.kind, k)); if s != d { a.load(0, RAX, s); a.store(0, d, RAX); } }
            if let Some(l) = f.last { a.load(0, RAX, slot(f.kind, l)); a.store(0, entry_now(f.kind), RAX); a.store(0, self.e.vi(reg), RAX); }
        }
        a.alumi(Add, 1, at!(pairs), n as i32);
        let left = |at: i32| if at < 0 { 0 } else { (at - (n as i32 - 1)) as u32 }; let (q, p, next) = (left(self.q_at), left(self.p_at), (self.pc + n as u32 * 8) & self.u.code_mask);
        self.j.fill(key_of(0, q, p)); let leave = |to: u32| { let k = key_of(to, q, p); a.movi(RAX, k as u64); if end { a.jmp_to(self.j.finish); } else { a.jmp_mem(m(R15, k as i32 * 8)); } };
        if !jump { leave(next); }
        else if self.indirect { // the target address was saved before the delay slot
            a.load(0, RAX, TARGET); a.alui(And, 0, RAX, (self.u.code_mask >> 3) as i32); a.alui(Or, 0, RAX, key_of(0, q, p) as i32); if end { a.jmp_to(self.j.finish); } else { a.jmp_mem(mx(R15, 0, RAX, 3)); }
        } else if self.always { leave(self.target); }
        else { let taken = Label::default(); a.cmpi8(TAKEN, 0); a.jcc(Ne, &taken); leave(next); a.bind(&taken); leave(self.target); }
    }
    fn commit_q(&mut self) { self.a.load(0, RAX, at!(q_next)); self.a.store(0, self.e.vi(22), RAX); self.q_at = -1; }
    fn commit_p(&mut self) { self.a.load(0, RAX, at!(p_next)); self.a.store(0, self.e.vi(23), RAX); self.p_at = -1; }
    // --- integer registers: a branch right after a write still sees the old value
    fn keep_old(&mut self, r: i32) {
        if r == 0 { return; } let last = self.i == self.n - 1; let mut read = false;
        if !last { let w = self.code[self.i + 1]; let (lo, k) = (w as u32, w as u32 >> 25); read = w >> 63 == 0 && (0x28..=0x2f).contains(&k) && ((lo >> 16 & 15) as i32 == r || (lo >> 11 & 15) as i32 == r); }
        self.wrote = r; if !last && !read { return; }
        self.a.load(0, RCX, self.e.vi(r)); self.a.store(0, at!(old_val), RCX); if last { self.a.storei(0, at!(old_reg), r); self.a.storei(0, at!(old_valid), 1); }
    }
    fn seti(&mut self, r: i32, from: i32) { if r != 0 { self.keep_old(r); self.a.store(0, self.e.vi(r), from); } }
    fn cut(&self, r: i32) { self.a.movzx16r(r, r); }
    /// Sign-extended value of an integer register as a branch reads it.
    fn branch_value(&self, d: i32, r: i32) {
        let a = self.a;
        if self.i > 0 { a.load(0, d, if self.before == r && r != 0 { at!(old_val) } else { self.e.vi(r) }); }
        else { a.load(0, d, self.e.vi(r)); if r != 0 { let no = Label::default(); a.alumi(Cmp, 0, at!(old_valid), 0); a.jcc(E, &no); a.alumi(Cmp, 0, at!(old_reg), r); a.jcc(Ne, &no); a.load(0, d, at!(old_val)); a.bind(&no); } }
        a.movsx16r(d, d);
    }
    // --- data memory
    fn address(&self, r: i32, add: i32) {
        let a = self.a; a.load(0, RAX, self.e.vi(r)); if add != 0 { a.alui(Add, 0, RAX, add); }
        if self.u.unit == 0 { a.testi(RAX, 0x400); a.jcc_to(Ne, self.j.foreign); } // VU1 registers seen from VU0: not supported
        a.alui(And, 0, RAX, self.u.v.quad_mask as i32); a.shift(SHL, 0, RAX, 4);
    }
    /// xmm0 to register lanes.
    fn to_lanes(&mut self, ft: i32, dest: u32, clean: bool) { if ft == 0 || ft == self.up || dest == 0 { return; } let clean = clean && (dest == 15 || self.e.is_clean(ft)); self.e.merge_with(0, ft, dest); self.e.put(ft, 0); self.e.mark(ft, clean); }
    fn to_memory(&self, fs: i32, dest: u32) {
        if dest == 0 { return; } let a = self.a; let x = self.e.raw(0, fs); if dest == 15 { a.vstore(mem(0), x); } else { a.vmi(3, 1, 0x0c, 0, x, mem(0), !lanes(dest) & 15); a.vstore(mem(0), 0); }
        if self.e.exact >= 0 && fs != 0 && dest & 12 == 12 { a.vload(0, m(RBX, self.e.exact + fs * 16)); a.vstore(mx(RBX, offset_of!(VuUnit, exact_mem) as i32, RAX, 0), 0); }
    }
    /// Positions already rounded, read back.
    fn exact_load(&self, ft: i32, dest: u32) { if self.e.exact >= 0 && ft != 0 && ft != self.up && dest & 12 == 12 { self.a.vload(0, mx(RBX, offset_of!(VuUnit, exact_mem) as i32, RAX, 0)); self.a.vstore(m(RBX, self.e.exact + ft * 16), 0); } }
    fn read_lanes(&mut self, r: i32, imm: i32, ft: i32, dest: u32) { self.address(r, imm); self.a.vload(0, mem(0)); self.to_lanes(ft, dest, false); self.exact_load(ft, dest); }
    fn store_int(&self, r: i32, it: i32, imm: i32, dest: u32) { self.address(r, imm); self.a.load(0, RCX, self.e.vi(it)); for k in 0..4 { if dest >> (3 - k) & 1 != 0 { self.a.store(0, mem(k), RCX); } } }
    /// Calls out of generated code, first argument in `first`, the instruction in rsi: the pending upper result survives in memory.
    fn call(&self, f: *const (), first: i32) {
        let a = self.a; let busy = self.sticky && self.last_fmac.is_some(); if busy { a.vstore(env!(seen_sign), 15); a.vstore(env!(seen_zero), 14); }
        if self.up != 0 { a.vstore(env!(spill), 6); } a.mov(1, RDI, first); a.movi(RAX, f as u64); a.call_reg(RAX); self.e.drop_held(); if self.up != 0 { a.vload(6, env!(spill)); }
        if busy { a.vload(15, env!(seen_sign)); a.vload(14, env!(seen_zero)); a.vr(1, 0, 0x57, 13, 13, 13); }
    }
    fn lower(&mut self, op: u32) {
        let a = self.a; self.e.next(); let (kind, dest, ft, fs) = (op >> 25, op >> 21 & 15, (op >> 16 & 31) as i32, (op >> 11 & 31) as i32); let (it, is) = (ft & 15, fs & 15); let imm = near(op) as i32; let i = self.i; let here = self.pc + i as u32 * 8;
        let (wide, twelve, clip_bits) = (((op & 0x7ff) | (op >> 10 & 0x7800)) as i32, ((op & 0x7ff) | (op >> 10 & 0x800)) as i32, (op & 0xffffff) as i32); let vi = self.e.vi(0); let vi = |r: i32| m(vi.base, vi.disp + r * 4);
        let bool_to = |c: Cc, r: i32| { a.setcc(c, RAX); a.movzx8r(RAX, RAX); if r != 0 { a.store(0, vi(r), RAX); } }; let flag_to = |r: i32| { a.movzx16r(RAX, RAX); if r != 0 { a.store(0, vi(r), RAX); } };
        let near = (here + 8).wrapping_add((imm as u32).wrapping_mul(8)) & self.u.code_mask;
        match kind {
            0x00 => { if ft != 0 && ft != self.up { self.read_lanes(is, imm, ft, dest); } return; }
            0x01 => { self.address(it, imm); self.to_memory(fs, dest); return; }
            0x04 => { if it != 0 && dest != 0 { self.address(is, imm); a.movzx16(RAX, mem(last_lane(dest))); a.store(0, vi(it), RAX); } return; }
            0x05 => { self.store_int(is, it, imm, dest); return; }
            0x08 | 0x09 => { a.load(0, RAX, vi(is)); a.alui(if kind == 8 { Add } else { Sub }, 0, RAX, wide); self.cut(RAX); self.seti(it, RAX); return; }
            0x10 => { a.load(0, RAX, visible(&self.clip, i)); a.alui(And, 0, RAX, 0xffffff); a.alui(Cmp, 0, RAX, clip_bits); bool_to(E, 1); return; }
            0x11 => { a.storei(0, slot(1, i), clip_bits); a.storei(0, vi(18), clip_bits); self.clip.last = Some(i); self.clip.sets.push(i); return; }
            0x12 => { a.load(0, RAX, visible(&self.clip, i)); a.alui(And, 0, RAX, clip_bits); bool_to(Ne, 1); return; }
            0x13 => { a.load(0, RAX, visible(&self.clip, i)); a.alui(Or, 0, RAX, clip_bits); a.alui(And, 0, RAX, 0xffffff); a.alui(Cmp, 0, RAX, 0xffffff); bool_to(E, 1); return; }
            0x14 => { a.load(0, RAX, visible(&self.status, i)); a.alui(And, 0, RAX, 0xfff); a.alui(Cmp, 0, RAX, twelve); bool_to(E, it); return; }
            0x15 => { if !self.sticky { return; } a.load(0, RAX, latest(&self.status)); a.alui(And, 0, RAX, 0x3f); a.alui(Or, 0, RAX, twelve & 0xfc0); a.store(0, slot(2, i), RAX); if self.status.last != Some(i) { self.status.at.push(i); } self.status.last = Some(i); return; }
            0x16 => { if self.sticky { a.load(0, RAX, visible(&self.status, i)); } else { a.load(0, RAX, visible(&self.mac, i)); a.movzx16(RAX, mx(R13, offset_of!(Env, pool.status) as i32, RAX, 1)); } a.alui(And, 0, RAX, twelve); flag_to(it); return; }
            0x17 => { a.load(0, RAX, visible(&self.status, i)); a.alui(Or, 0, RAX, twelve); flag_to(it); return; }
            0x18 => { a.load(0, RAX, visible(&self.mac, i)); self.cut(RAX); a.alum(Cmp, 0, RAX, vi(is)); bool_to(E, it); return; }
            0x1a => { a.load(0, RAX, visible(&self.mac, i)); a.alum(And, 0, RAX, vi(is)); flag_to(it); return; }
            0x1b => { a.load(0, RAX, visible(&self.mac, i)); a.alum(Or, 0, RAX, vi(is)); flag_to(it); return; }
            0x1c => { a.load(0, RAX, visible(&self.clip, i)); a.alui(And, 0, RAX, 0xfff); if it != 0 { a.store(0, vi(it), RAX); } return; }
            0x20 | 0x21 => { self.always = true; self.target = near; if kind == 0x21 && it != 0 { a.storei(0, vi(it), (here as i32 + 16) / 8); } return; }
            0x24 | 0x25 => { self.indirect = true; a.load(0, RAX, vi(is)); a.store(0, TARGET, RAX); if kind == 0x25 && it != 0 { a.storei(0, vi(it), (here as i32 + 16) / 8); } return; }
            0x28 | 0x29 => { self.branch_value(RDX, is); self.branch_value(RAX, it); a.alu(Cmp, 0, RAX, RDX); a.setccm(if kind == 0x28 { E } else { Ne }, TAKEN); self.target = near; return; }
            0x2c..=0x2f => { self.branch_value(RAX, is); a.test(0, RAX, RAX); a.setccm([L, G, Le, Ge][kind as usize & 3], TAKEN); self.target = near; return; }
            0x40 => {}
            _ => self.u.bad("lower", op, here),
        }
        let f = op & 63;
        if f < 0x3c {
            a.load(0, RAX, vi(is));
            match f {
                0x30 => a.alum(Add, 0, RAX, vi(it)), 0x31 => a.alum(Sub, 0, RAX, vi(it)), 0x34 => a.alum(And, 0, RAX, vi(it)), 0x35 => a.alum(Or, 0, RAX, vi(it)),
                0x32 => { a.alui(Add, 0, RAX, (op << 21) as i32 >> 27); self.cut(RAX); self.seti(it, RAX); return; }
                _ => self.u.bad("lower", op, here),
            }
            self.cut(RAX); self.seti((op >> 6 & 15) as i32, RAX); return;
        }
        let f = extended(op); if self.u.unit == 0 && f >= 0x64 && f != 0x69 { self.u.bad("lower", op, here); } // no GIF path, P register or TOP on VU0
        let step = |s: &mut Self, r: i32, by: i32| if r != 0 { a.load(0, RDX, vi(r)); a.alui(Add, 0, RDX, by); s.cut(RDX); s.seti(r, RDX); }; let open = ft != 0 && ft != self.up;
        match f {
            0x30 => if open { let x = self.e.raw(0, fs); if x != 0 { a.vmov(0, x); } let c = self.e.is_clean(fs); self.to_lanes(ft, dest, c); if self.e.exact >= 0 && dest & 12 == 12 { a.vload(0, m(RBX, self.e.exact + fs * 16)); a.vstore(m(RBX, self.e.exact + ft * 16), 0); } },
            0x31 => if open { let x = self.e.raw(0, fs); a.vperm(0, x, 0x39); let c = self.e.is_clean(fs); self.to_lanes(ft, dest, c); },
            0x34 => { self.read_lanes(is, 0, ft, dest); step(self, is, 1); }
            0x35 => { self.address(it, 0); self.to_memory(fs, dest); step(self, it, 1); }
            0x36 => { step(self, is, -1); self.read_lanes(is, 0, ft, dest); }
            0x37 => { step(self, it, -1); self.address(it, 0); self.to_memory(fs, dest); }
            0x38 | 0x3a => { if self.q_at >= 0 { self.commit_q(); } self.e.divide(f - 0x38, self.e.vf(fs, (op >> 21 & 3) as i32), self.e.vf(ft, (op >> 23 & 3) as i32), at!(q_next)); self.q_at = i as i32 + if f == 0x3a { 13 } else { 7 }; }
            0x39 => { if self.q_at >= 0 { self.commit_q(); } self.e.divide(1, self.e.vf(fs, 0), self.e.vf(ft, (op >> 23 & 3) as i32), at!(q_next)); self.q_at = i as i32 + 7; }
            0x3b => if self.q_at >= 0 { self.commit_q(); },
            0x3c => { a.movzx16(RAX, self.e.vf(fs, (op >> 21 & 3) as i32)); self.seti(it, RAX); }
            0x3d => { a.load(0, RAX, vi(is)); a.movsx16r(RAX, RAX); a.vmovd(0, RAX); a.vshufi(0, 0, 0); self.to_lanes(ft, dest, false); }
            0x3e => if it != 0 && dest != 0 { self.address(is, 0); a.movzx16(RAX, mem(last_lane(dest))); a.store(0, vi(it), RAX); },
            0x3f => self.store_int(is, it, 0, dest),
            0x40..=0x43 => { a.movi(RSI, op as u64); self.call(other_out as *const (), R12); if open { self.e.mark(ft, false); } }
            0x64 => { a.vbroadcast(0, vi(23)); self.to_lanes(ft, dest, false); }
            0x68 | 0x69 => { a.load(0, RAX, if f == 0x68 { at!(top) } else { at!(itop) }); self.cut(RAX); self.seti(it, RAX); }
            0x6c => { a.load(0, RSI, vi(is)); a.alui(And, 0, RSI, 0x3ff); self.call(kick_out as *const (), RBX); }
            0x7b => if self.p_at >= 0 { self.commit_p(); },
            _ => {
                let Some((_, delay)) = efu(&self.u.v, op) else { self.u.bad("lower", op, here) };
                if self.p_at >= 0 { self.commit_p(); }
                if self.e.trunc && (0x70..0x74).contains(&f) { // x²+y²+z², its inverse, its root and the inverse of its root, by far the most used
                    let x = self.e.input(0, fs); a.vr(1, 0, 0x59, 0, x, x); a.vperm(1, 0, 0x55); a.vperm(2, 0, 0xaa); a.vr(1, 2, 0x58, 0, 0, 1); a.vr(1, 2, 0x58, 0, 0, 2); if f >= 0x72 { a.vr(1, 2, 0x51, 0, 0, 0); }
                    if f & 1 != 0 { a.movi(RAX, 0x3f800000); a.vmovd(1, RAX); a.vr(1, 2, 0x5e, 1, 1, 0); a.vr(1, 0, 0x57, 2, 2, 2); a.vri(1, 2, 0xc2, 2, 0, 2, 0); a.vr(1, 0, 0x55, 0, 2, 1); } // 0 for 0
                    a.vstoress(at!(p_next), 0); self.p_at = (i as u32 + delay) as i32; return;
                }
                a.movi(RSI, op as u64); self.call(efu_out as *const (), RBX); self.p_at = (i as u32 + delay) as i32;
            }
        }
    }
    // --- which flag values can be observed
    /// Bits 1-3 (MAC and status): the block starting at `to` may read the value still k instructions down the pipe.
    fn look_ahead(&mut self, to: u32) {
        for p in 0..3 {
            let w = self.u.word(to.wrapping_add(p * 8)); if let Some(r) = self.reads(w) { self.need_later[r] |= 2 << p; }
            if p < 1 && (is_jump(w as u32, (w >> 32) as u32) || w >> 62 & 1 != 0) { self.need_later = [14; 3]; } // control leaves after its delay slot
        }
    }
    /// Which flags the instruction reads: 0 MAC, 1 clip, 2 status (which comes from MAC when it is not gathered).
    fn reads(&self, w: u64) -> Option<usize> { if w >> 63 != 0 { return None; } match (w as u32) >> 25 { 0x18 | 0x1a | 0x1b => Some(0), 0x10 | 0x12 | 0x13 | 0x1c => Some(1), 0x14 | 0x16 | 0x17 => Some(if self.sticky { 2 } else { 0 }), _ => None } }
    /// Whether the MAC flags may still be read once control is at `to`; `left`: how many more jumps to follow.
    fn wanted_at(&self, to: u32, left: u32) -> bool {
        let mut until = 64; let mut p = 0;
        while p < until {
            let at = to.wrapping_add(p * 8); let w = self.u.word(at); let (lo, hi) = (w as u32, (w >> 32) as u32); if self.reads(w) == Some(0) || w >> 62 & 1 != 0 { return true; }
            if is_fmac(hi) { until = until.min(p + 4); }
            if is_jump(lo, hi) {
                let slot = self.u.word(at.wrapping_add(8)); if left == 0 || matches!(lo >> 25, 0x24 | 0x25) || self.reads(slot) == Some(0) || slot >> 62 & 1 != 0 { return true; }
                if p + 1 < until && self.wanted_at(at.wrapping_add(8).wrapping_add(near(lo).wrapping_mul(8)), left - 1) { return true; }
                if matches!(lo >> 25, 0x20 | 0x21) { return false; }
            }
            p += 1;
        }
        until == 64
    }
    fn plan(&mut self) {
        let n = self.n; let (mut end, mut jump, mut known, mut to, mut always) = (false, false, true, 0, false); let mut fmacs = vec![];
        for (k, &w) in self.code.iter().enumerate() {
            let (lo, hi) = (w as u32, (w >> 32) as u32); if hi >> 30 & 1 != 0 && k < n - 1 { end = true; } if is_fmac(hi) { fmacs.push(k); } if hi >> 31 != 0 { continue; }
            if self.sticky && (self.reads(w) == Some(2) || lo >> 25 == 0x15) { self.eager = true; }
            if is_jump(lo, hi) { jump = true; always = matches!(lo >> 25, 0x20 | 0x21); if matches!(lo >> 25, 0x24 | 0x25) { known = false; } else { to = (self.pc + k as u32 * 8 + 8).wrapping_add(near(lo).wrapping_mul(8)); } }
        }
        let next = self.pc + n as u32 * 8; let blind = end || !known;
        if blind { self.need_later = [14; 3]; } else { if !always { self.look_ahead(next); } if jump { self.look_ahead(to); } }
        if self.sticky { if self.need_later[2] != 0 { self.eager = true; } if self.eager { self.need_later[0] = 14; self.need_later[2] = 14; } } else { self.need_later[2] = 0; }
        let mut source = |k: usize| if let Some(&w) = fmacs.iter().filter(|&&x| x + 4 <= k).max() { self.need_mac[w] = true; };
        for k in 0..n { if self.code[k] >> 63 == 0 && matches!((self.code[k] as u32) >> 25, 0x18 | 0x1a | 0x1b | 0x14 | 0x16 | 0x17) { source(k); } } for k in 1..4 { if self.need_later[0] >> k & 1 != 0 { source(n - 1 + k); } }
        if let Some(&l) = fmacs.last() { if self.sticky || blind || (!always && self.wanted_at(next, 3)) || (jump && self.wanted_at(to, 3)) { self.need_mac[l] = true; } }
    }
    /// xmm15 gathers signs, xmm14 zeros, xmm13 is zero.
    fn gather(&self, dest: u32) {
        let a = self.a; if self.last_fmac.is_none() { for x in 13..16 { a.vr(1, 0, 0x57, x, x, x); } }
        let l = lanes(dest); a.vcmp(4, 6, 13, 0); // xmm6 holds the result in every lane `dest` selects
        if l == 15 { a.vr(1, 0, 0x56, 15, 15, 6); a.vr(1, 0, 0x56, 14, 14, 4); } else { a.vblend(5, 13, 6, l); a.vr(1, 0, 0x56, 15, 15, 5); a.vblend(4, 13, 4, l); a.vr(1, 0, 0x56, 14, 14, 4); }
    }
    /// status = old without the current bits, plus the last result's bits, plus everything seen
    fn leave_sticky(&self) {
        let a = self.a; let Some(l) = self.last_fmac else { return };
        a.vmask(RCX, 15); a.alu(Xor, 0, RAX, RAX); a.test(0, RCX, RCX); a.setcc(Ne, RAX); a.vmask(RCX, 14); a.test(0, RCX, RCX); a.setcc(Ne, RDX); a.movzx8r(RDX, RDX); a.lea(0, RDX, mx(RDX, 0, RAX, 1)); a.shift(SHL, 0, RDX, 6);
        a.load(0, RAX, slot(0, l)); a.movzx16(RCX, mx(R13, offset_of!(Env, pool.status) as i32, RAX, 1)); a.alu(Or, 0, RDX, RCX); a.load(0, RAX, at!(status_now)); a.alui(And, 0, RAX, !3); a.alu(Or, 0, RAX, RDX); a.store(0, at!(status_now), RAX); a.store(0, self.e.vi(16), RAX);
    }
}
