//! Generates the arithmetic both vector units share, mirroring `VuCore::exec` exactly. Uses xmm0-xmm5; the new value of a
//! vector register is left in xmm6 so the caller decides when it becomes visible. eax, ecx and edx are scratch.
use super::arena::Pool;
use super::x64::{Alu::*, *};
use crate::ee::vu::{VuCore, extended};
use std::cell::Cell;
use std::mem::offset_of;
/// The host registers that keep vector registers between instructions; the last two only when the status flags need no gathering.
const HELD: [i32; 8] = [7, 8, 9, 10, 11, 12, 14, 15];
const ACC: i32 = 64; // the accumulator, among vector registers
const CUT: i32 = 32; // added to a register's number: its value without infinities
/// What the last instruction left in eax: MAC flags or the new clip word.
#[derive(Clone, Copy, PartialEq)]
pub enum Flags { None, Mac, Clip }
/// `reg`: register to store from xmm6 (0: none).
#[derive(Clone, Copy)]
pub struct Made { pub reg: i32, pub clean: bool }
pub struct VuEmit<'a> {
    a: &'a Asm, base: i32, core: i32, pool: i32, pub flags: Flags,
    pub exact: i32,                               // offset from rbx of the unrounded values, -1 when they are not kept
    pub clean: u32, pub clean_acc: bool,          // values known to hold no infinity or NaN pattern
    pub trunc: bool,                              // the host rounds towards zero, as the console does: no result can be infinite
    pub holds: usize, held: [Cell<i32>; 8], turn: Cell<usize>, pins: Cell<u32>, // how many host registers also keep vector registers, and which (-1: none); memory always has them too, so a call only has to forget them
}
#[derive(Clone, Copy, PartialEq)]
enum K { Add, Sub, Mul, Madd, Msub }
#[derive(Clone, Copy)]
enum Src { Bc, Full, Q, I }
const FOUR: [K; 4] = [K::Add, K::Sub, K::Madd, K::Msub];
const SEQ: [K; 8] = [K::Add, K::Madd, K::Add, K::Madd, K::Sub, K::Msub, K::Sub, K::Msub];
/// x is the top bit of `dest` but lane 0 here.
pub fn lanes(dest: u32) -> i32 { (dest >> 3 & 1 | dest >> 1 & 2 | dest << 1 & 4 | dest << 3 & 8) as i32 }
impl<'a> VuEmit<'a> {
    pub fn new(a: &'a Asm, base: i32, core: i32, pool: i32) -> Self { VuEmit { a, base, core, pool, flags: Flags::None, exact: -1, clean: 1, clean_acc: false, trunc: false, holds: 0, held: std::array::from_fn(|_| Cell::new(-1)), turn: Cell::new(0), pins: Cell::new(0) } }
    pub fn vf(&self, r: i32, lane: i32) -> M { m(self.base, self.core + offset_of!(VuCore, vf) as i32 + r * 16 + lane * 4) }
    pub fn acc(&self) -> M { m(self.base, self.core + offset_of!(VuCore, acc) as i32) }
    pub fn vi(&self, r: i32) -> M { m(self.base, self.core + offset_of!(VuCore, vi) as i32 + r * 4) }
    fn pool(&self, off: usize) -> M { m(self.pool, off as i32) }
    pub fn forget(&mut self) { self.clean = 1; self.clean_acc = false; self.drop_held(); }
    pub fn drop_held(&self) { for h in &self.held { h.set(-1); } }
    fn home(&self, r: i32) -> M { if r & 31 == 0 && r & ACC != 0 { self.acc() } else { self.vf(r & 31, 0) } }
    fn place(&self, r: i32) -> Option<i32> { self.held.iter().position(|h| h.get() == r).map(|i| { self.pins.set(self.pins.get() | 1 << i); HELD[i] }) }
    /// The host register to keep this one in from now on: its own, or the one taken longest ago that the current instruction does not use.
    fn take(&self, r: i32) -> i32 { if let Some(x) = self.place(r) { return x; } loop { let i = self.turn.get(); self.turn.set((i + 1) % self.holds); if self.pins.get() >> i & 1 == 0 { self.held[i].set(r); self.pins.set(self.pins.get() | 1 << i); return HELD[i]; } } }
    /// Where a vector register can be read as it is; xmm `x` if it has to be loaded.
    pub fn raw(&self, x: i32, r: i32) -> i32 { if self.holds == 0 { self.a.vload(x, self.home(r)); return x; } self.place(r).unwrap_or_else(|| { let k = self.take(r); self.a.vload(k, self.home(r)); k }) }
    /// Gives it a new value, from a scratch register.
    pub fn put(&self, r: i32, x: i32) { self.a.vstore(self.home(r), x); if self.holds != 0 { if let Some(i) = self.held.iter().position(|h| h.get() == r | CUT) { self.held[i].set(-1); } let k = self.take(r); self.a.vmov(k, x); } }
    /// Keeps the lanes of a vector register that `dest` does not select.
    pub fn merge_with(&self, x: i32, r: i32, dest: u32) { if dest == 15 { return; } match self.place(r) { Some(k) => self.a.vblend(x, x, k, !lanes(dest) & 15), None => self.merge(x, self.home(r), dest) } }
    /// A new instruction: nothing is in use.
    pub fn next(&self) { self.pins.set(0); }
    pub fn is_clean(&self, r: i32) -> bool { self.clean >> r & 1 != 0 }
    /// Upper-pipe instruction (also the macro forms); `None` if unknown. `want`: leave the MAC flags in eax.
    pub fn upper(&mut self, op: u32, want: bool) -> Option<Made> {
        let a = self.a; let (dest, ft, fs, fd) = (op >> 21 & 15, (op >> 16 & 31) as i32, (op >> 11 & 31) as i32, (op >> 6 & 31) as i32); let bc = op as i32 & 3; self.flags = Flags::None; self.next();
        let low = op & 63 < 0x3c; let f = if low { op & 63 } else { extended(op) }; use Src::*;
        let sum = match f {
            0x00..=0x0f => Some((FOUR[f as usize >> 2], Bc)), 0x18..=0x1b => Some((K::Mul, Bc)), 0x20..=0x27 => Some((SEQ[f as usize & 7], if f & 2 != 0 { I } else { Q })),
            0x1c => Some((K::Mul, Q)), 0x1e => Some((K::Mul, I)), 0x28 => Some((K::Add, Full)), 0x29 => Some((K::Madd, Full)), 0x2a => Some((K::Mul, Full)), 0x2c => Some((K::Sub, Full)), 0x2d => Some((K::Msub, Full)), _ => None,
        };
        if let Some((k, src)) = sum { let x = self.input(0, fs); let y = self.rhs(src, ft, bc); self.combine(k, x, y, dest, !low, fd, want); return Some(Made { reg: if low { fd } else { 0 }, clean: dest == 15 || self.is_clean(fd) }); }
        if f == 0x2e { // outer product on x, y and z
            let (x, y) = (self.input(0, fs), self.input(1, ft)); a.vperm(0, x, 0xc9); a.vperm(1, y, 0xd2); self.combine(if low { K::Msub } else { K::Mul }, 0, 1, 14, !low, fd, want); return Some(Made { reg: if low { fd } else { 0 }, clean: self.is_clean(fd) });
        }
        if low {
            let (src, mx) = match f { 0x10..=0x13 => (Bc, true), 0x14..=0x17 => (Bc, false), 0x1d => (I, true), 0x1f => (I, false), 0x2b => (Full, true), 0x2f => (Full, false), _ => return None };
            if fd != 0 { self.minmax(src, mx, dest, ft, fs, bc, fd); } return Some(Made { reg: fd, clean: !matches!(src, I) && self.is_clean(fs) && self.is_clean(ft) && (dest == 15 || self.is_clean(fd)) });
        }
        let k = f as usize & 3; let none = Some(Made { reg: 0, clean: false });
        match f {
            0x10..=0x13 => { // integer to float
                if ft == 0 { return none; }
                let x = self.raw(6, fs); a.vr(1, 0, 0x5b, 6, 0, x); if k != 0 { a.vm(1, 0, 0x59, 6, 6, self.pool(offset_of!(Pool, from_fixed) + k * 16)); }
                self.merge_with(6, ft, dest); Some(Made { reg: ft, clean: dest == 15 || self.is_clean(ft) })
            }
            0x14..=0x17 => { // float to integer, saturating
                if ft == 0 { return none; }
                let x = self.input(0, fs); if k != 0 { a.vm(1, 0, 0x59, 0, x, self.pool(offset_of!(Pool, to_fixed) + k * 16)); } else if x != 0 { a.vmov(0, x); }
                if self.exact >= 0 && k == 1 { a.vstore(m(RBX, self.exact + ft * 16), 0); }
                a.vload(1, self.pool(offset_of!(Pool, one31))); a.vcmp(1, 1, 0, 2); a.vr(1, 2, 0x5b, 6, 0, 0); a.vr(1, 0, 0x57, 6, 6, 1); // 2^31 <= x: flip 80000000 to 7fffffff
                self.merge_with(6, ft, dest); Some(Made { reg: ft, clean: false })
            }
            0x1d => { if ft != 0 { let x = self.raw(6, fs); a.vm(1, 0, 0x54, 6, x, self.pool(offset_of!(Pool, absolute))); self.merge_with(6, ft, dest); } Some(Made { reg: ft, clean: false }) }
            0x1f => { // CLIP: leaves the new clip word in eax
                let x = self.input(0, fs); self.lane(1, ft, 3); a.vm(1, 0, 0x54, 1, 1, self.pool(offset_of!(Pool, absolute))); a.vm(1, 0, 0x57, 2, 1, self.pool(offset_of!(Pool, sign)));
                a.vcmp(3, 1, x, 1); a.vcmp(4, x, 2, 1); a.vmask(RCX, 3); a.vmask(RDX, 4); a.alui(And, 0, RCX, 7); a.alui(And, 0, RDX, 7); // w < v, v < -w
                let s = offset_of!(Pool, spread) as i32; a.movzx8(RCX, mx(self.pool, s, RCX, 0)); a.movzx8(RDX, mx(self.pool, s, RDX, 0));
                a.load(0, RAX, self.vi(18)); a.shift(SHL, 0, RAX, 6); a.alu(Or, 0, RAX, RCX); a.lea(0, RDX, mx(RDX, 0, RDX, 0)); a.alu(Or, 0, RAX, RDX); a.alui(And, 0, RAX, 0xffffff);
                self.flags = Flags::Clip; none
            }
            0x2f => none,
            _ => None,
        }
    }
    /// Makes a result visible.
    pub fn commit(&mut self, r: Made) { if r.reg != 0 { self.put(r.reg, 6); self.mark(r.reg, r.clean); } }
    pub fn mark(&mut self, r: i32, clean: bool) { self.clean = (self.clean & !(1 << r)) | (clean as u32) << r | 1; }
    pub fn clamp(&self, x: i32) { self.a.clamp(x, self.pool, 0); }
    /// Where a vector register can be read without infinities; xmm `x` if it has to be loaded.
    pub fn input(&self, x: i32, r: i32) -> i32 {
        if if r == ACC { self.clean_acc } else { self.is_clean(r) } { return self.raw(x, r); }
        if self.holds == 0 { self.a.vload(x, self.home(r)); self.clamp(x); return x; }
        self.place(r | CUT).unwrap_or_else(|| { let from = self.place(r); let k = self.take(r | CUT); if let Some(f) = from { self.a.vmov(k, f); } else { self.a.vload(k, self.home(r)); } self.clamp(k); k })
    }
    /// One lane, everywhere in xmm `x`.
    fn lane(&self, x: i32, r: i32, k: i32) { let clean = self.is_clean(r); match self.place(if clean { r } else { r | CUT }) { Some(p) => self.a.vperm(x, p, k * 0x55), None => { self.a.vbroadcast(x, self.vf(r, k)); if !clean { self.clamp(x); } } } }
    /// Keeps the lanes of `keep` that `dest` does not select.
    pub fn merge(&self, x: i32, keep: M, dest: u32) { if dest != 15 { self.a.vmi(3, 1, 0x0c, x, x, keep, !lanes(dest) & 15); } }
    /// eax = MAC flags of the result in xmm `x`.
    fn mac(&self, x: i32, dest: u32) {
        let a = self.a; a.vperm(4, x, 0x1b); a.vr(1, 0, 0x57, 5, 5, 5); a.vmask(RAX, 4); a.vcmp(5, 4, 5, 0); a.vmask(RCX, 5);
        if dest != 15 { a.alui(And, 0, RAX, dest as i32); a.alui(And, 0, RCX, dest as i32); }
        a.shift(SHL, 0, RAX, 4); a.alu(Or, 0, RAX, RCX);
    }
    /// edx = status word `edx` updated by the MAC flags in eax.
    pub fn status(&self) { let a = self.a; a.alui(And, 0, RDX, !3); a.movzx16(RCX, mx(self.pool, offset_of!(Pool, status) as i32, RAX, 1)); a.alu(Or, 0, RDX, RCX); }
    fn rhs(&self, src: Src, ft: i32, bc: i32) -> i32 {
        match src { Src::Bc => self.lane(1, ft, bc), Src::Full => return self.input(1, ft), Src::Q => { self.a.vbroadcast(1, self.vi(22)); if !self.trunc { self.clamp(1); } } Src::I => { self.a.vbroadcast(1, self.vi(21)); self.clamp(1); } } 1
    }
    /// x op y -> xmm6
    fn combine(&mut self, k: K, x: i32, y: i32, dest: u32, to_acc: bool, fd: i32, want: bool) {
        let a = self.a;
        match k {
            K::Add => a.vr(1, 0, 0x58, 6, x, y), K::Sub => a.vr(1, 0, 0x5c, 6, x, y), K::Mul => a.vr(1, 0, 0x59, 6, x, y),
            _ => { a.vr(1, 0, 0x59, 1, x, y); if !self.trunc { self.clamp(1); } let sum = self.input(0, ACC); a.vr(1, 0, if k == K::Madd { 0x58 } else { 0x5c }, 6, sum, 1); }
        }
        if !self.trunc { self.clamp(6); }
        if want { self.mac(6, dest); self.flags = Flags::Mac; }
        if to_acc { self.merge_with(6, ACC, dest); self.put(ACC, 6); self.clean_acc |= dest == 15; } else if fd != 0 { self.merge_with(6, fd, dest); }
    }
    /// The divider: n / d (0), sqrt|d| (1) or n / sqrt|d| (2), left in memory.
    pub fn divide(&self, kind: u32, n: M, d: M, to: M) {
        let a = self.a; let absolute = |x: i32| a.vm(1, 0, 0x54, x, x, self.pool(offset_of!(Pool, absolute)));
        if kind == 1 { a.vloadss(0, d); self.clamp(0); absolute(0); a.vr(1, 2, 0x51, 0, 0, 0); a.vstoress(to, 0); return; }
        let (zero, done) = (Label::default(), Label::default()); a.vloadss(0, n); self.clamp(0); a.vloadss(1, d); self.clamp(1); if kind == 2 { absolute(1); a.vr(1, 2, 0x51, 1, 1, 1); }
        a.vr(1, 0, 0x57, 2, 2, 2); a.vr(1, 0, 0x2e, 1, 0, 2); a.jcc(Cc::E, &zero); a.vr(1, 2, 0x5e, 0, 0, 1); self.clamp(0); a.vstoress(to, 0); a.jmp(&done);
        a.bind(&zero); a.load(0, RAX, n); a.alum(Xor, 0, RAX, d); a.alui(And, 0, RAX, i32::MIN); a.alui(Or, 0, RAX, 0x7f7fffff); a.store(0, to, RAX); a.bind(&done);
    }
    /// Sign-magnitude to ordered integer.
    fn order(&self, d: i32, s: i32, t: i32) { let a = self.a; a.vshiftd(4, t, s, 31); a.vm(1, 1, 0xdb, d, s, self.pool(offset_of!(Pool, absolute))); a.vr(1, 1, 0xef, d, d, t); a.vr(1, 1, 0xfa, d, d, t); }
    fn minmax(&self, src: Src, mx: bool, dest: u32, ft: i32, fs: i32, bc: i32, fd: i32) { // compares raw patterns, no clamping
        let a = self.a; let x = self.raw(0, fs); let y = match src { Src::Bc => { match self.place(ft) { Some(k) => a.vperm(1, k, bc * 0x55), None => a.vbroadcast(1, self.vf(ft, bc)) } 1 } Src::Full => self.raw(1, ft), _ => { a.vbroadcast(1, self.vi(21)); 1 } };
        self.order(2, x, 4); self.order(3, y, 4); a.vr(1, 1, 0x66, 2, 2, 3); // a > b
        if mx { a.vblendv(6, y, x, 2); } else { a.vblendv(6, x, y, 2); }
        self.merge_with(6, fd, dest);
    }
}
