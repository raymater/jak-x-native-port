//! The same assembler for 32-bit processors that know SSE2 (SSE3 is what the port asks for), so that the recompilers are the same everywhere:
//! they go on speaking of sixteen registers of 64 bits and of instructions with three operands, and it is made of what there is here.
//! rax, rcx and rdx live in eax:esi, ecx:edi and edx; the others in memory, or stand for an address that never changes; ebx and ebp carry things about.
//! xmm0 to xmm6 are what they are, xmm7 carries things about, the others live in memory.
use super::arena::Pool;
use crate::stop;
use std::cell::{Cell, RefCell};
pub const RAX: i32 = 0; pub const RCX: i32 = 1; pub const RDX: i32 = 2; pub const RBX: i32 = 3; pub const RSP: i32 = 4; pub const RBP: i32 = 5; pub const RSI: i32 = 6; pub const RDI: i32 = 7;
pub const R8: i32 = 8; pub const R9: i32 = 9; pub const R10: i32 = 10; pub const R11: i32 = 11; pub const R12: i32 = 12; pub const R13: i32 = 13; pub const R14: i32 = 14; pub const R15: i32 = 15;
#[derive(Clone, Copy, PartialEq)]
#[repr(i32)]
pub enum Cc { O, No, B, Ae, E, Ne, Be, A, S, Ns, P, Np, L, Ge, Le, G }
#[derive(Clone, Copy, PartialEq)]
#[repr(i32)]
pub enum Alu { Add, Or, Adc, Sbb, And, Sub, Xor, Cmp }
use Alu::*;
pub const SHL: i32 = 4; pub const SHR: i32 = 5; pub const SAR: i32 = 7;
/// A memory operand; `scale` is a power of two, `index` is negative when there is none.
#[derive(Clone, Copy, PartialEq)]
pub struct M { pub base: i32, pub disp: i32, pub index: i32, pub scale: i32 }
pub const fn m(base: i32, disp: i32) -> M { M { base, disp, index: -1, scale: 0 } }
pub const fn mx(base: i32, disp: i32, index: i32, scale: i32) -> M { M { base, disp, index, scale } }
/// A place in the code, known now or later. `lost`: registers whose upper half was not there where a jump to it was made.
#[derive(Default)]
pub struct Label { at: Cell<usize>, uses: RefCell<Vec<usize>>, lost: Cell<u32> }
/// Room below the locals for what a function is given.
const ARGS: i32 = 16;
pub const FRAME: i32 = 92;
const EAX: i32 = 0; const EBX: i32 = 3; const ESP: i32 = 4; const EBP: i32 = 5; const ESI: i32 = 6; const EDI: i32 = 7; const T: i32 = 7; // xmm7
/// Where half a register is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum L { R(i32), At(u32), Is(u32) }
/// An address as the processor takes it; -1: none.
#[derive(Clone, Copy)]
struct Ad { base: i32, index: i32, scale: i32, disp: i32 }
/// What is known of the upper half of rax, rcx and rdx without having written it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Up { There, Zero, Sign, Lost }
#[repr(C, align(16))]
struct Slots { x: [[u32; 4]; 16], keep: [[u32; 4]; 16], drop: [[u32; 4]; 16], exp: [u32; 4], spare: [[u32; 4]; 2], r: [[u32; 2]; 16] }
/// Writes at `p`; the caller makes sure there is room.
pub struct Asm { p: Cell<*mut u8>, s: Box<Slots>, home: [Cell<u32>; 16], fixed: [Cell<Option<u32>>; 16], up: [Cell<Up>; 3], asked: Cell<Option<[L; 4]>>, test: Cell<bool> }
fn aligned(a: Ad) -> bool { a.base != ESP && a.disp & 15 == 0 }
impl Asm {
    pub fn new(p: *mut u8) -> Asm {
        let lanes = |k: usize, on: u32| std::array::from_fn(|i| if k >> i & 1 == on as usize { !0 } else { 0 }); let s = Box::new(Slots { x: [[0; 4]; 16], keep: std::array::from_fn(|k| lanes(k, 1)), drop: std::array::from_fn(|k| lanes(k, 0)), exp: [0x7f800000; 4], spare: [[0; 4]; 2], r: [[0; 2]; 16] });
        let home = std::array::from_fn(|i| Cell::new(&raw const s.r[i] as u32)); Asm { p: Cell::new(p), s, home, fixed: std::array::from_fn(|_| Cell::new(None)), up: std::array::from_fn(|_| Cell::new(Up::There)), asked: Cell::new(None), test: Cell::new(false) }
    }
    pub fn at(&self) -> *mut u8 { self.p.get() }
    pub fn seek(&self, p: *mut u8) { self.p.set(p); }
    /// From now on this register stands for a value that never changes.
    pub fn fix(&self, r: i32, v: u32) -> bool { self.fixed[r as usize].replace(Some(v)) != Some(v) }
    /// The register stands for this place in memory, where a register of the console is.
    pub fn alias(&self, r: i32, a: M) { let a = self.ad(a); debug_assert!(a.base < 0 && a.index < 0); self.home[r as usize].set(a.disp as u32); }
    /// The register is its own again.
    pub fn own(&self, r: i32) { self.home[r as usize].set(&raw const self.s.r[r as usize] as u32); }
    #[inline] pub fn b(&self, v: i32) { unsafe { let p = self.p.get(); *p = v as u8; self.p.set(p.add(1)); } }
    pub fn d(&self, v: u32) { unsafe { let p = self.p.get(); p.cast::<u32>().write_unaligned(v); self.p.set(p.add(4)); } }
    fn here(&self) -> usize { self.p.get() as usize }
    /// Its upper half will be asked for after a jump.
    pub fn whole(&self, r: i32) { self.settle(r); }
    // --- halves of registers
    fn lo(&self, r: i32) -> L { if r < 3 { L::R(r) } else if let Some(v) = self.fixed[r as usize].get() { L::Is(v) } else { L::At(self.home[r as usize].get()) } }
    fn hi_place(&self, r: i32) -> L { match r { 0 => L::R(ESI), 1 => L::R(EDI), _ if self.fixed[r as usize].get().is_some() => L::Is(0), _ => L::At(self.home[r as usize].get() + 4) } }
    fn know(&self, r: i32, u: Up) { if r < 3 { self.up[r as usize].set(u); } else if u == Up::Zero { self.put(self.hi_place(r), 0); } else if u == Up::Sign { self.mv(EBX, self.lo(r)); self.sh(SAR, EBX, 31); self.keep(self.hi_place(r), EBX); } }
    /// The upper half, to be read. A half that was lost would be a mistake of the recompiler.
    fn hi(&self, r: i32) -> L { if r < 3 { match self.up[r as usize].get() { Up::Zero => return L::Is(0), Up::Lost => stop!("a register's upper half is not known here {}", std::backtrace::Backtrace::force_capture()), Up::Sign => self.settle(r), Up::There => {} } } self.hi_place(r) }
    /// Writes the upper half if it was only known.
    fn settle(&self, r: i32) {
        if r >= 3 { return; } let u = self.up[r as usize].replace(Up::There); let h = self.hi_place(r);
        match u { Up::Zero => self.put(h, 0), Up::Sign => if let L::R(x) = h { self.mv(x, L::R(r)); self.sh(SAR, x, 31); } else { self.mv(EBX, L::R(r)); self.sh(SAR, EBX, 31); self.keep(h, EBX); }, Up::Lost => self.up[r as usize].set(Up::Lost), Up::There => {} }
    }
    fn lost(&self) -> u32 { (0..3).filter(|i| self.up[*i].get() != Up::There).fold(0, |a, i| a | 1 << i) }
    // --- plain instructions on 32 bits
    fn modrm(&self, reg: i32, a: Ad) {
        let rg = (reg & 7) << 3; if a.base < 0 && a.index < 0 { self.b(rg | 5); self.d(a.disp as u32); return; }
        if a.base < 0 { self.b(rg | 4); self.b(a.scale << 6 | a.index << 3 | 5); self.d(a.disp as u32); return; }
        let small = a.disp == a.disp as i8 as i32; let mode = if a.disp == 0 && a.base != EBP { 0 } else if small { 1 } else { 2 }; let sib = a.index >= 0 || a.base == ESP;
        self.b(mode << 6 | rg | if sib { 4 } else { a.base }); if sib { self.b(a.scale << 6 | (if a.index < 0 { 4 } else { a.index }) << 3 | a.base); } if mode == 1 { self.b(a.disp); } else if mode == 2 { self.d(a.disp as u32); }
    }
    fn code(&self, o: i32) { if o > 0xff { self.b(0x0f); } self.b(o & 0xff); }
    fn op(&self, o: i32, reg: i32, l: L) { self.code(o); match l { L::R(r) => self.b(0xc0 | (reg & 7) << 3 | r), L::At(d) => { self.b((reg & 7) << 3 | 5); self.d(d); } L::Is(_) => unreachable!() } }
    fn om(&self, o: i32, reg: i32, a: Ad) { self.code(o); self.modrm(reg, a); }
    fn mv(&self, r: i32, l: L) { match l { L::R(s) if s == r => {} L::Is(v) => { self.b(0xb8 | r); self.d(v); } l => self.op(0x8b, r, l) } }
    fn keep(&self, l: L, r: i32) { if l != L::R(r) { self.op(0x89, r, l); } }
    fn put(&self, l: L, v: u32) { match l { L::R(r) => self.mv(r, L::Is(v)), l => { self.op(0xc7, 0, l); self.d(v); } } }
    fn sh(&self, o: i32, r: i32, n: i32) { if n != 0 { self.op(0xc1, o, L::R(r)); self.b(n); } }
    /// d = d o s, wherever they are; ebx is lost if both are in memory.
    fn al(&self, o: Alu, d: L, s: L) {
        let k = o as i32 * 8; match (d, s) { (d, L::Is(v)) => { let v = v as i32; if v == v as i8 as i32 { self.op(0x83, o as i32, d); self.b(v); } else { self.op(0x81, o as i32, d); self.d(v as u32); } } (L::R(r), s) => self.op(k + 3, r, s), (d, L::R(r)) => self.op(k + 1, r, d), (d, s) => { self.mv(EBX, s); self.op(k + 1, EBX, d); } }
    }
    /// Copies half a register; ebx is lost between two places in memory.
    fn cp(&self, d: L, s: L) { if d == s { return; } match (d, s) { (L::R(r), s) => self.mv(r, s), (d, L::R(r)) => self.keep(d, r), (d, L::Is(v)) => self.put(d, v), (d, s) => { self.mv(EBX, s); self.keep(d, EBX); } } }
    /// The address: what is in memory of it goes through ebx (base) and ebp (index).
    fn ad(&self, a: M) -> Ad {
        let mut o = Ad { base: -1, index: -1, scale: a.scale, disp: a.disp };
        if a.base == RSP { o.base = ESP; o.disp += ARGS; } else { match self.lo(a.base) { L::R(r) => o.base = r, L::Is(v) => o.disp = o.disp.wrapping_add(v as i32), l => { self.mv(EBX, l); o.base = EBX; } } }
        if a.index >= 0 { match self.lo(a.index) { L::R(r) => o.index = r, L::Is(v) => o.disp = o.disp.wrapping_add((v << a.scale) as i32), l => { self.mv(EBP, l); o.index = EBP; } } } o
    }
    fn free(a: Ad) -> i32 { if a.base == EBX { if a.index == EBP { stop!("no register left for an address"); } EBP } else { EBX } }
    // --- comparisons of 64 bits: only remembered, then made for the condition that is asked for
    fn ask(&self, c: Cc) -> Cc {
        let Some([al, ah, bl, bh]) = self.asked.take() else { return c }; let zero = self.test.get();
        let less = |al: L, ah: L, bl: L, bh: L| { let al = if let L::R(r) = al { r } else { self.mv(EBP, al); EBP }; self.al(Cmp, L::R(al), bl); self.mv(EBP, ah); self.al(Sbb, L::R(EBP), bh); };
        match c {
            Cc::E | Cc::Ne => { if zero || (bl == L::Is(0) && bh == L::Is(0)) { self.mv(EBP, al); self.al(Or, L::R(EBP), ah); } else { self.mv(EBP, al); self.al(Xor, L::R(EBP), bl); if let (L::R(x), L::Is(0)) = (ah, bh) { self.al(Or, L::R(EBP), L::R(x)); } else { self.mv(EBX, ah); self.al(Xor, L::R(EBX), bh); self.al(Or, L::R(EBP), L::R(EBX)); } } c }
            Cc::S | Cc::Ns if zero => { if let L::R(r) = ah { self.op(0x85, r, L::R(r)); } else if let L::Is(v) = ah { self.mv(EBP, L::Is(v)); self.op(0x85, EBP, L::R(EBP)); } else { self.al(Cmp, ah, L::Is(0)); } c }
            Cc::L | Cc::Ge | Cc::B | Cc::Ae => { less(al, ah, bl, bh); c }
            Cc::G | Cc::Le | Cc::A | Cc::Be => { less(bl, bh, al, ah); match c { Cc::G => Cc::L, Cc::Le => Cc::Ge, Cc::A => Cc::B, _ => Cc::Ae } }
            _ => stop!("a condition of 64 bits that is not made"),
        }
    }
    // --- control flow
    pub fn bind(&self, l: &Label) {
        for r in 0..3 { if self.up[r as usize].get() != Up::Lost { self.settle(r); } } l.at.set(self.here()); for u in l.uses.borrow_mut().drain(..) { unsafe { (u as *mut i32).write_unaligned(self.here().wrapping_sub(u + 4) as i32); } }
        for r in 0..3 { if l.lost.get() >> r & 1 != 0 { self.up[r].set(Up::Lost); } }
    }
    fn rel(&self, l: &Label) { if l.at.get() != 0 { self.d(l.at.get().wrapping_sub(self.here() + 4) as u32); } else { l.uses.borrow_mut().push(self.here()); self.d(0); } }
    pub fn jmp(&self, l: &Label) { for r in 0..3 { self.settle(r); } l.lost.set(l.lost.get() | self.lost()); self.b(0xe9); self.rel(l); }
    pub fn jcc(&self, c: Cc, l: &Label) { let c = self.ask(c); l.lost.set(l.lost.get() | self.lost()); self.b(0x0f); self.b(0x80 | c as i32); self.rel(l); }
    pub fn jmp_to(&self, t: *const u8) { self.b(0xe9); self.d((t as usize).wrapping_sub(self.here() + 4) as u32); }
    pub fn jcc_to(&self, c: Cc, t: *const u8) { let c = self.ask(c); self.b(0x0f); self.b(0x80 | c as i32); self.d((t as usize).wrapping_sub(self.here() + 4) as u32); }
    pub fn jmp_mem(&self, a: M) { let a = self.ad(a); self.om(0xff, 4, a); }
    pub fn jmp_reg(&self, r: i32) { self.op(0xff, 4, self.lo(r)); }
    /// Calls with what rdi, rsi and rdx hold.
    pub fn call_reg(&self, r: i32) { for (i, g) in [RDI, RSI, RDX].into_iter().enumerate() { let s = self.lo(g); let to = Ad { base: ESP, index: -1, scale: 0, disp: i as i32 * 4 }; match s { L::R(x) => self.om(0x89, x, to), L::Is(v) => { self.om(0xc7, 0, to); self.d(v); } s => { self.mv(EBX, s); self.om(0x89, EBX, to); } } } self.op(0xff, 2, self.lo(r)); self.know(RAX, Up::Zero); for r in [1, 2] { self.up[r].set(Up::Lost); } }
    pub fn ret(&self) { self.b(0xc3); }
    pub fn prologue(&self) { for r in [EBP, EBX, ESI, EDI] { self.b(0x50 | r); } self.al(Sub, L::R(ESP), L::Is(FRAME as u32)); }
    pub fn epilogue(&self) { self.al(Add, L::R(ESP), L::Is(FRAME as u32)); for r in [EDI, ESI, EBX, EBP] { self.b(0x58 | r); } self.ret(); }
    // --- integer instructions (w: 1 for 64 bits)
    pub fn mov(&self, w: i32, dst: i32, src: i32) { if w != 0 { let h = self.hi(src); if dst < 3 && h == L::Is(0) { self.know(dst, Up::Zero); } else { self.cp(self.hi_place(dst), h); if dst < 3 { self.up[dst as usize].set(Up::There); } } self.cp(self.lo(dst), self.lo(src)); } else { self.cp(self.lo(dst), self.lo(src)); self.know(dst, Up::Zero); } }
    pub fn movi(&self, dst: i32, v: u64) { self.put(self.lo(dst), v as u32); if v >> 32 == 0 { self.know(dst, Up::Zero); } else { self.put(self.hi_place(dst), (v >> 32) as u32); if dst < 3 { self.up[dst as usize].set(Up::There); } } }
    pub fn load(&self, w: i32, dst: i32, a: M) {
        let a = self.ad(a); let t = Self::free(a); let get = |l: L, a: Ad| if let L::R(r) = l { self.om(0x8b, r, a); } else { self.om(0x8b, t, a); self.keep(l, t); };
        if w != 0 { get(self.hi_place(dst), Ad { disp: a.disp.wrapping_add(4), ..a }); if dst < 3 { self.up[dst as usize].set(Up::There); } get(self.lo(dst), a); } else { get(self.lo(dst), a); self.know(dst, Up::Zero); }
    }
    pub fn store(&self, w: i32, a: M, src: i32) {
        let h = if w != 0 { self.hi(src) } else { L::Is(0) }; let a = self.ad(a); let t = Self::free(a); let set = |l: L, a: Ad| match l { L::R(r) => self.om(0x89, r, a), L::Is(v) => { self.om(0xc7, 0, a); self.d(v); } l => { self.mv(t, l); self.om(0x89, t, a); } };
        set(self.lo(src), a); if w != 0 { set(h, Ad { disp: a.disp.wrapping_add(4), ..a }); }
    }
    pub fn store8(&self, a: M, src: i32) { let a = self.ad(a); let r = if let L::R(r) = self.lo(src) { r } else { debug_assert!(a.base != EBX); self.mv(EBX, self.lo(src)); EBX }; self.om(0x88, r, a); }
    pub fn store16(&self, a: M, src: i32) { let a = self.ad(a); let r = if let L::R(r) = self.lo(src) { r } else { let t = Self::free(a); self.mv(t, self.lo(src)); t }; self.b(0x66); self.om(0x89, r, a); }
    pub fn storei(&self, w: i32, a: M, v: i32) { let a = self.ad(a); self.om(0xc7, 0, a); self.d(v as u32); if w != 0 { self.om(0xc7, 0, Ad { disp: a.disp.wrapping_add(4), ..a }); self.d((v >> 31) as u32); } }
    pub fn storei8(&self, a: M, v: i32) { let a = self.ad(a); self.om(0xc6, 0, a); self.b(v); }
    fn fetch(&self, o: i32, dst: i32, a: M, u: Up) { let a = self.ad(a); if let L::R(r) = self.lo(dst) { self.om(o, r, a); } else { self.om(o, EBX, a); self.keep(self.lo(dst), EBX); } self.know(dst, u); }
    pub fn movzx8(&self, dst: i32, a: M) { self.fetch(0x1b6, dst, a, Up::Zero); }
    pub fn movzx16(&self, dst: i32, a: M) { self.fetch(0x1b7, dst, a, Up::Zero); }
    pub fn movsx8(&self, dst: i32, a: M) { self.fetch(0x1be, dst, a, Up::Sign); }
    pub fn movsx16(&self, dst: i32, a: M) { self.fetch(0x1bf, dst, a, Up::Sign); }
    pub fn movsxd(&self, dst: i32, a: M) { self.fetch(0x8b, dst, a, Up::Sign); }
    pub fn movsxdr(&self, dst: i32, src: i32) { self.cp(self.lo(dst), self.lo(src)); self.know(dst, Up::Sign); }
    fn narrow(&self, o: i32, dst: i32, src: i32, u: Up) { let r = if let L::R(r) = self.lo(dst) { r } else { EBX }; self.op(o, r, self.lo(src)); self.keep(self.lo(dst), r); self.know(dst, u); }
    pub fn movzx8r(&self, dst: i32, src: i32) { self.narrow(0x1b6, dst, src, Up::Zero); }
    pub fn movsx16r(&self, dst: i32, src: i32) { self.narrow(0x1bf, dst, src, Up::Sign); }
    pub fn movzx16r(&self, dst: i32, src: i32) { self.narrow(0x1b7, dst, src, Up::Zero); }
    pub fn lea(&self, w: i32, dst: i32, a: M) {
        if w != 0 {
            debug_assert!(a.index < 0); let (l, h) = (self.lo(dst), self.hi_place(dst)); let up = if a.disp < 0 { !0 } else { 0 }; if a.base == dst { self.settle(dst); self.al(Add, l, L::Is(a.disp as u32)); self.al(Adc, h, L::Is(up)); return; }
            let (sl, sh) = (self.lo(a.base), self.hi(a.base)); self.cp(h, sh); self.cp(l, sl); if dst < 3 { self.up[dst as usize].set(Up::There); } if a.disp != 0 { self.al(Add, l, L::Is(a.disp as u32)); self.al(Adc, h, L::Is(up)); } return;
        }
        if let (L::R(r), true, L::At(_)) = (self.lo(dst), a.index < 0, self.lo(a.base)) { self.mv(r, self.lo(a.base)); if a.disp != 0 { self.om(0x8d, r, Ad { base: r, index: -1, scale: 0, disp: a.disp }); } self.know(dst, Up::Zero); return; }
        let a = self.ad(a); if let L::R(r) = self.lo(dst) { self.om(0x8d, r, a); } else { self.om(0x8d, EBX, a); self.keep(self.lo(dst), EBX); } self.know(dst, Up::Zero);
    }
    fn wide(&self, o: Alu, dst: i32, sl: L, sh: L) {
        if o == Cmp { self.asked.set(Some([self.lo(dst), self.hi(dst), sl, sh])); self.test.set(false); return; }
        self.settle(dst); self.al(o, self.lo(dst), sl); if matches!((o, sh), (Or | Xor, L::Is(0)) | (And, L::Is(0xffffffff))) { return; } self.al(match o { Add => Adc, Sub => Sbb, o => o }, self.hi_place(dst), sh);
    }
    fn thin(&self, o: Alu, dst: i32, s: L) { self.asked.set(None); self.al(o, self.lo(dst), s); if o != Cmp { let f = self.up.each_ref().map(|u| u.get()); if dst < 3 { self.know(dst, Up::Zero); } else { let _ = f; self.put(self.hi_place(dst), 0); } } } // the store keeps the flags
    pub fn alu(&self, o: Alu, w: i32, dst: i32, src: i32) { if w != 0 { let h = self.hi(src); self.wide(o, dst, self.lo(src), h); } else { self.thin(o, dst, self.lo(src)); } }
    pub fn alum(&self, o: Alu, w: i32, dst: i32, a: M) { let a = self.ad(a); if w != 0 { debug_assert!(a.base < 0 && a.index < 0); self.wide(o, dst, L::At(a.disp as u32), L::At(a.disp as u32 + 4)); } else if let L::R(r) = self.lo(dst) { self.asked.set(None); self.om(o as i32 * 8 + 3, r, a); if o != Cmp { self.know(dst, Up::Zero); } } else { stop!("an instruction that is not made"); } }
    pub fn alui(&self, o: Alu, w: i32, dst: i32, v: i32) { if w != 0 { self.wide(o, dst, L::Is(v as u32), L::Is((v >> 31) as u32)); } else { self.thin(o, dst, L::Is(v as u32)); } }
    pub fn alumi(&self, o: Alu, w: i32, a: M, v: i32) {
        let a = self.ad(a); self.asked.set(None); let go = |o: Alu, a: Ad, v: i32| if v == v as i8 as i32 { self.om(0x83, o as i32, a); self.b(v); } else { self.om(0x81, o as i32, a); self.d(v as u32); };
        go(o, a, v); if w != 0 { go(match o { Add => Adc, Sub => Sbb, Cmp => stop!("a comparison that is not made"), o => o }, Ad { disp: a.disp.wrapping_add(4), ..a }, v >> 31); }
    }
    pub fn cmpi8(&self, a: M, v: i32) { self.asked.set(None); let a = self.ad(a); self.om(0x80, 7, a); self.b(v); }
    pub fn test(&self, w: i32, x: i32, y: i32) { debug_assert!(x == y); if w != 0 { self.asked.set(Some([self.lo(x), self.hi(x), L::Is(0), L::Is(0)])); self.test.set(true); } else { self.asked.set(None); match self.lo(x) { L::R(r) => self.op(0x85, r, L::R(r)), l => self.al(Cmp, l, L::Is(0)) } } }
    pub fn testi(&self, r: i32, v: u32) { self.asked.set(None); self.op(0xf7, 0, self.lo(r)); self.d(v); }
    /// The two halves in registers of their own while something is done with them.
    fn halves(&self, r: i32, f: impl FnOnce(i32, i32)) { self.settle(r); let (l, h) = (self.lo(r), self.hi_place(r)); let (a, b) = (if let L::R(x) = l { x } else { self.mv(EBP, l); EBP }, if let L::R(x) = h { x } else { self.mv(EBX, h); EBX }); f(a, b); self.keep(l, a); self.keep(h, b); }
    pub fn shift(&self, o: i32, w: i32, r: i32, n: i32) {
        if n == 0 { return; } if w == 0 { let l = self.lo(r); self.op(0xc1, o, l); self.b(n); self.know(r, Up::Zero); return; } let n = n & 63;
        if n >= 32 && r < 3 && o != SHL { let h = self.hi(r); self.cp(L::R(r), h); self.sh(o, r, n - 32); self.know(r, if o == SAR { Up::Sign } else { Up::Zero }); return; }
        self.halves(r, |l, h| match (o, n < 32) {
            (SHL, true) => { self.op(0x1a4, l, L::R(h)); self.b(n); self.sh(SHL, l, n); } (SHL, false) => { self.mv(h, L::R(l)); self.sh(SHL, h, n - 32); self.mv(l, L::Is(0)); }
            (_, true) => { self.op(0x1ac, h, L::R(l)); self.b(n); self.sh(o, h, n); } _ => { self.mv(l, L::R(h)); self.sh(o, l, n - 32); if o == SAR { self.sh(SAR, h, 31); } else { self.mv(h, L::Is(0)); } }
        });
    }
    pub fn shiftcl(&self, o: i32, w: i32, r: i32) {
        if w == 0 { self.op(0xd3, o, self.lo(r)); self.know(r, Up::Zero); return; }
        self.halves(r, |l, h| { if o == SHL { self.op(0x1a5, l, L::R(h)); } else { self.op(0x1ad, h, L::R(l)); } self.op(0xd3, o, L::R(if o == SHL { l } else { h })); self.b(0xf6); self.b(0xc1); self.b(32); self.b(0x74); let at = self.at(); self.b(0);
            if o == SHL { self.mv(h, L::R(l)); self.mv(l, L::Is(0)); } else { self.mv(l, L::R(h)); if o == SAR { self.sh(SAR, h, 31); } else { self.mv(h, L::Is(0)); } } unsafe { *at = (self.here() - at as usize - 1) as u8; } });
    }
    pub fn idiv(&self, signed: bool, by: i32) { if signed { self.b(0x99); } else { self.op(0x31, 2, L::R(2)); } self.op(0xf7, if signed { 7 } else { 6 }, self.lo(by)); self.know(RAX, Up::Zero); self.know(RDX, Up::Zero); } // eax:edx = eax divided by a register
    pub fn imul(&self, w: i32, dst: i32, src: i32) {
        debug_assert!(w == 1 && dst == RAX && src == RCX); let u = [self.up[0].get(), self.up[1].get()]; let one = match u { [Up::Sign, Up::Sign] => 5, [Up::Zero, Up::Zero] => 4, _ => 0 };
        if one == 0 { self.settle(RAX); self.settle(RCX); self.mv(EBX, L::R(ESI)); self.op(0x1af, EBX, L::R(RCX)); self.mv(EBP, L::R(EDI)); self.op(0x1af, EBP, L::R(EAX)); self.al(Add, L::R(EBX), L::R(EBP)); } self.mv(EBP, L::R(2)); self.op(0xf7, if one == 5 { 5 } else { 4 }, L::R(RCX)); self.mv(ESI, L::R(2)); self.mv(2, L::R(EBP)); if one == 0 { self.al(Add, L::R(ESI), L::R(EBX)); } self.up[0].set(Up::There);
    }
    pub fn not(&self, w: i32, r: i32) { debug_assert!(w != 0); self.settle(r); self.op(0xf7, 2, self.lo(r)); self.op(0xf7, 2, self.hi_place(r)); }
    pub fn setcc(&self, c: Cc, r: i32) { let c = self.ask(c); self.op(0x190 | c as i32, 0, self.lo(r)); }
    pub fn setccm(&self, c: Cc, a: M) { let c = self.ask(c); let a = self.ad(a); self.om(0x190 | c as i32, 0, a); }
    pub fn cmov(&self, c: Cc, w: i32, dst: i32, src: i32) { debug_assert!(w != 0 && dst < 3 && src >= 3); self.settle(dst); let c = self.ask(c) as i32; for (d, s) in [(self.lo(dst), self.lo(src)), (self.hi_place(dst), self.hi_place(src))] { let L::R(d) = d else { stop!("an instruction that is not made") }; self.op(0x140 | c, d, s); } }
    // --- vector instructions; map 1 = 0F, 2 = 0F38, 3 = 0F3A; pp 0 = none, 1 = 66, 2 = F3, 3 = F2
    fn x(&self, r: i32) -> L { if r < 7 { L::R(r) } else { L::At(&raw const self.s.x[r as usize] as u32) } }
    fn sse(&self, pp: i32, o: i32, d: i32, s: L) { if pp != 0 { self.b([0, 0x66, 0xf3, 0xf2][pp as usize]); } self.op(0x100 | o, d, s); }
    fn ssem(&self, pp: i32, o: i32, d: i32, a: Ad) { if pp != 0 { self.b([0, 0x66, 0xf3, 0xf2][pp as usize]); } self.om(0x100 | o, d, a); }
    fn xm(&self, d: i32, s: L) { if s != L::R(d) { self.sse(0, 0x28, d, s); } } // movaps
    fn xs(&self, d: L, s: i32) { if d != L::R(s) { if let L::R(d) = d { self.sse(0, 0x28, d, L::R(s)); } else { self.sse(0, 0x29, s, d); } } }
    fn c(&self, v: &[u32; 4]) -> L { L::At(v.as_ptr() as u32) }
    /// Whether the instruction takes one operand only, beside where the result goes.
    fn alone(pp: i32, o: i32) -> bool { matches!(o, 0x10 | 0x11 | 0x28 | 0x5b | 0x70 | 0x6e | 0x7e | 0x2e | 0x50 | 0x2c) || (o == 0x51 && pp == 0) }
    /// d = s1 o s2; `imm`: -1 when there is none.
    fn three(&self, pp: i32, o: i32, d: i32, s1: L, s2: L, imm: i32) {
        let to = if d < 7 { d } else { T }; let end = |x: i32| { if imm >= 0 { self.b(imm); } if d >= 7 { self.xs(self.x(d), x); } };
        if Self::alone(pp, o) { self.sse(pp, o, to, s2); end(to); return; }
        if s2 == L::R(to) && s1 != s2 { let swaps = pp < 2 && matches!(o, 0x54 | 0x56 | 0x57 | 0x58 | 0x59 | 0xdb | 0xeb | 0xef | 0xfc..=0xfe | 0xd4 | 0x74..=0x76 | 0xf4 | 0xd5 | 0xe5) || (o == 0xc2 && pp == 0 && imm == 0); if swaps { self.sse(pp, o, to, s1); } else { self.xm(T, s2); self.xm(to, s1); self.sse(pp, o, to, L::R(T)); } end(to); return; }
        self.xm(to, s1); self.sse(pp, o, to, s2); end(to);
    }
    /// The rarer ones, made of several.
    fn made(&self, map: i32, o: i32, d: i32, s1: L, s2: L, imm: i32) {
        let and = |x, s| self.sse(0, 0x54, x, s); let or = |x, s| self.sse(0, 0x56, x, s); let andn = |x, s| self.sse(0, 0x55, x, s); let gt = |x, s| self.sse(1, 0x66, x, s); let r = |x| L::R(x);
        match (map, o) {
            (2, 0x39 | 0x3d) => { self.xm(d, s1); self.xm(T, if o == 0x3d { r(d) } else { s2 }); gt(T, if o == 0x3d { s2 } else { r(d) }); and(d, r(T)); andn(T, s2); or(d, r(T)); } // the smaller, the larger, with their signs
            (2, 0x00) => { self.sse(3, 0x70, d, s1); self.b(0xd8); self.sse(2, 0x70, d, r(d)); self.b(0xd8); self.sse(1, 0x70, d, r(d)); self.b(0xf8); } // only to gather the low halves
            (2, 0x25) => { self.xm(T, s2); self.sse(1, 0x72, 4, r(T)); self.b(31); self.xm(d, s2); self.sse(1, 0x62, d, r(T)); }
            (2, 0x28) => { // products of signed words 0 and 2, from unsigned ones
                let (a, b) = (self.c(&self.s.spare[0]), self.c(&self.s.spare[1])); self.xm(d, s1); self.xm(T, r(d)); self.sse(1, 0x72, 4, r(T)); self.b(31); and(T, s2); self.xs(a, T); self.xm(T, s2); self.sse(1, 0x72, 4, r(T)); self.b(31); and(T, r(d)); self.sse(1, 0xfe, T, a); self.sse(1, 0x73, 6, r(T)); self.b(32); self.xs(b, T); self.sse(1, 0xf4, d, s2); self.sse(1, 0xfb, d, b);
            }
            (3, 0x04) => { self.sse(1, 0x70, d, s2); self.b(imm); }
            (3, 0x0c) => { let k = imm as usize & 15; let to = if d < 7 { d } else { T }; if s2 == r(to) { and(to, self.c(&self.s.keep[k])); let t = T; self.xm(t, s1); and(t, self.c(&self.s.drop[k])); or(to, r(t)); } else if d < 7 { self.xm(T, s2); and(T, self.c(&self.s.keep[k])); self.xm(d, s1); and(d, self.c(&self.s.drop[k])); or(d, r(T)); } else { stop!("a vector instruction that is not made"); } }
            _ => stop!("vector instruction {map}/{o:x} is not made"),
        }
    }
    pub fn vm(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, a: M) { self.vmi(map, pp, opc, dst, src1, a, -1); }
    pub fn vmi(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, a: M, imm: i32) {
        let a = self.ad(a); if map == 2 && opc == 0x18 { let d = if dst < 7 { dst } else { T }; self.ssem(2, 0x10, d, a); self.sse(1, 0x70, d, L::R(d)); self.b(0); self.xs(self.x(dst), d); return; }
        if map == 1 && pp >= 2 { debug_assert!(dst < 7); self.xm(dst, self.x(src1)); self.ssem(pp, opc, dst, a); if imm >= 0 { self.b(imm); } return; }
        let s = if a.base < 0 && a.index < 0 && aligned(a) { L::At(a.disp as u32) } else if map == 1 { let still = self.x(src1); let to = if dst < 7 { dst } else { T }; if to == T { stop!("a vector instruction that is not made"); } self.fetchx(T, a); self.three(pp, opc, dst, still, L::R(T), imm); return; } else { self.fetchx(T, a); self.xs(self.c(&self.s.x[7]), T); self.c(&self.s.x[7]) };
        if map == 1 { self.three(pp, opc, dst, self.x(src1), s, imm); } else { self.made(map, opc, dst, self.x(src1), s, imm); }
    }
    fn fetchx(&self, x: i32, a: Ad) { self.ssem(0, if aligned(a) { 0x28 } else { 0x10 }, x, a); }
    pub fn vr(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, src2: i32) { self.vri(map, pp, opc, dst, src1, src2, -1); }
    pub fn vri(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, src2: i32, imm: i32) {
        if map != 1 { self.made(map, opc, dst, self.x(src1), self.x(src2), imm); return; }
        match opc { // a register of the other kind on one side
            0x2a => { self.xm(dst, self.x(src1)); self.sse(pp, opc, dst, self.lo(src2)); }
            0x73 => { self.xm(src1, self.x(src2)); self.sse(pp, opc, dst, L::R(src1)); self.b(imm); }
            0x2e => { self.asked.set(None); let L::R(d) = self.x(dst) else { stop!("a vector instruction that is not made") }; self.sse(pp, opc, d, self.x(src2)); }
            0x57 | 0xef if src1 == src2 && dst == src1 && dst < 7 => self.sse(pp, opc, dst, L::R(dst)),
            _ => self.three(pp, opc, dst, self.x(src1), self.x(src2), imm),
        }
    }
    pub fn vload(&self, x: i32, a: M) { let a = self.ad(a); if x < 7 { self.fetchx(x, a); } else { self.fetchx(T, a); self.xs(self.x(x), T); } }
    pub fn vstore(&self, a: M, x: i32) { let a = self.ad(a); let s = if x < 7 { x } else { self.xm(T, self.x(x)); T }; self.ssem(0, if aligned(a) { 0x29 } else { 0x11 }, s, a); }
    pub fn vmov(&self, d: i32, s: i32) { if d < 7 { self.xm(d, self.x(s)); } else { let t = if s < 7 { s } else { self.xm(T, self.x(s)); T }; self.xs(self.x(d), t); } }
    pub fn vloadss(&self, x: i32, a: M) { let a = self.ad(a); self.ssem(2, 0x10, x, a); }
    pub fn vstoress(&self, a: M, x: i32) { let a = self.ad(a); self.ssem(2, 0x11, x, a); }
    pub fn vbroadcast(&self, x: i32, a: M) { self.vm(2, 1, 0x18, x, 0, a); }
    pub fn vmovd(&self, x: i32, r: i32) { self.sse(1, 0x6e, x, self.lo(r)); }
    pub fn vmovdr(&self, r: i32, x: i32) { self.sse(1, 0x7e, x, self.lo(r)); self.know(r, Up::Zero); }
    pub fn vshufi(&self, d: i32, s: i32, imm: i32) { self.sse(1, 0x70, d, self.x(s)); self.b(imm); }
    pub fn vperm(&self, d: i32, s: i32, imm: i32) { self.sse(1, 0x70, d, self.x(s)); self.b(imm); }
    pub fn vblend(&self, d: i32, s1: i32, s2: i32, imm: i32) { self.vri(3, 1, 0x0c, d, s1, s2, imm); }
    /// mask lane set takes s2; the mask is not the result's place, nor is either source.
    pub fn vblendv(&self, d: i32, s1: i32, s2: i32, mask: i32) { self.xm(T, L::R(mask)); self.sse(0, 0x54, T, self.x(s2)); self.xm(d, L::R(mask)); self.sse(0, 0x55, d, self.x(s1)); self.sse(0, 0x56, d, L::R(T)); }
    pub fn vmask(&self, r: i32, x: i32) { let s = if x < 7 { x } else { self.xm(T, self.x(x)); T }; self.sse(0, 0x50, r, L::R(s)); self.know(r, Up::Zero); }
    pub fn vcmp(&self, d: i32, s1: i32, s2: i32, pred: i32) { self.three(0, 0xc2, d, self.x(s1), self.x(s2), pred); }
    pub fn vcvttss2si(&self, r: i32, x: i32) { self.sse(2, 0x2c, r, L::R(x)); self.know(r, Up::Zero); }
    pub fn vshiftd(&self, kind: i32, d: i32, s: i32, n: i32) { self.xm(d, self.x(s)); self.sse(1, 0x72, kind, L::R(d)); self.b(n); }
    pub fn vshiftw(&self, kind: i32, d: i32, s: i32, n: i32) { self.xm(d, self.x(s)); self.sse(1, 0x71, kind, L::R(d)); self.b(n); }
    /// Infinities and what is no number become the largest number of their sign.
    pub fn clamp(&self, x: i32, _pool: i32, _at: i32) { let r = |x| L::R(x); self.xm(T, r(x)); self.sse(0, 0x54, T, self.c(&self.s.exp)); self.sse(1, 0x76, T, self.c(&self.s.exp)); for (k, n) in [(2, 1)] { self.sse(1, 0x72, k, r(T)); self.b(n); } self.sse(0, 0x56, x, r(T)); self.sse(1, 0x72, 2, r(T)); self.b(30); self.sse(1, 0x72, 6, r(T)); self.b(23); self.sse(1, 0xfa, x, r(T)); }
}
const _: usize = size_of::<Pool>();
