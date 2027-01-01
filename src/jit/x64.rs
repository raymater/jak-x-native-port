//! Minimal x86-64 assembler: only the encodings the recompilers need. Vector code always uses VEX (AVX2 is required).
use std::cell::{Cell, RefCell};
pub const RAX: i32 = 0; pub const RCX: i32 = 1; pub const RDX: i32 = 2; pub const RBX: i32 = 3; pub const RSP: i32 = 4; pub const RBP: i32 = 5; pub const RSI: i32 = 6; pub const RDI: i32 = 7;
pub const R8: i32 = 8; pub const R9: i32 = 9; pub const R10: i32 = 10; pub const R11: i32 = 11; pub const R12: i32 = 12; pub const R13: i32 = 13; pub const R14: i32 = 14; pub const R15: i32 = 15;
#[derive(Clone, Copy, PartialEq)]
#[repr(i32)]
pub enum Cc { O, No, B, Ae, E, Ne, Be, A, S, Ns, P, Np, L, Ge, Le, G }
#[derive(Clone, Copy, PartialEq)]
#[repr(i32)]
pub enum Alu { Add, Or, Adc, Sbb, And, Sub, Xor, Cmp }
pub const SHL: i32 = 4; pub const SHR: i32 = 5; pub const SAR: i32 = 7;
/// A memory operand; `scale` is a power of two, `index` is negative when there is none.
#[derive(Clone, Copy, PartialEq)]
pub struct M { pub base: i32, pub disp: i32, pub index: i32, pub scale: i32 }
pub const fn m(base: i32, disp: i32) -> M { M { base, disp, index: -1, scale: 0 } }
pub const fn mx(base: i32, disp: i32, index: i32, scale: i32) -> M { M { base, disp, index, scale } }
/// A place in the code, known now or later.
#[derive(Default)]
pub struct Label { at: Cell<usize>, uses: RefCell<Vec<usize>> }
/// Writes at `p`; the caller makes sure there is room.
pub struct Asm { p: Cell<*mut u8> }
impl Asm {
    pub fn new(p: *mut u8) -> Asm { Asm { p: Cell::new(p) } }
    pub fn at(&self) -> *mut u8 { self.p.get() }
    pub fn seek(&self, p: *mut u8) { self.p.set(p); }
    #[inline] pub fn b(&self, v: i32) { unsafe { let p = self.p.get(); *p = v as u8; self.p.set(p.add(1)); } }
    pub fn d(&self, v: u32) { unsafe { let p = self.p.get(); p.cast::<u32>().write_unaligned(v); self.p.set(p.add(4)); } }
    pub fn q(&self, v: u64) { unsafe { let p = self.p.get(); p.cast::<u64>().write_unaligned(v); self.p.set(p.add(8)); } }
    fn here(&self) -> usize { self.p.get() as usize }
    // --- control flow
    pub fn bind(&self, l: &Label) { l.at.set(self.here()); for u in l.uses.borrow_mut().drain(..) { unsafe { (u as *mut i32).write_unaligned((self.here() - (u + 4)) as i32); } } }
    fn rel(&self, l: &Label) { if l.at.get() != 0 { self.d(l.at.get().wrapping_sub(self.here() + 4) as u32); } else { l.uses.borrow_mut().push(self.here()); self.d(0); } }
    pub fn jmp(&self, l: &Label) { self.b(0xe9); self.rel(l); }
    pub fn jcc(&self, c: Cc, l: &Label) { self.b(0x0f); self.b(0x80 | c as i32); self.rel(l); }
    pub fn jmp_to(&self, t: *const u8) { self.b(0xe9); self.d((t as usize).wrapping_sub(self.here() + 4) as u32); }
    pub fn jcc_to(&self, c: Cc, t: *const u8) { self.b(0x0f); self.b(0x80 | c as i32); self.d((t as usize).wrapping_sub(self.here() + 4) as u32); }
    pub fn jmp_mem(&self, a: M) { self.rm(0, 0xff, 4, a, 0, false); }
    pub fn jmp_reg(&self, r: i32) { self.rr(0, 0xff, 4, r, 0, false); }
    pub fn call_reg(&self, r: i32) { self.rr(0, 0xff, 2, r, 0, false); }
    pub fn ret(&self) { self.b(0xc3); }
    pub fn push(&self, r: i32) { if r > 7 { self.b(0x41); } self.b(0x50 | (r & 7)); }
    pub fn pop(&self, r: i32) { if r > 7 { self.b(0x41); } self.b(0x58 | (r & 7)); }
    // --- generic encodings: opcodes above 0xff carry the 0F escape
    pub fn rm(&self, w: i32, opc: i32, reg: i32, a: M, pre: i32, low8: bool) { if pre != 0 { self.b(pre); } self.rex(w, reg, a.index.max(0), a.base, low8 && reg > 3); self.opcode(opc); self.modrm(reg, a); }
    pub fn rr(&self, w: i32, opc: i32, reg: i32, rm: i32, pre: i32, low8: bool) { if pre != 0 { self.b(pre); } self.rex(w, reg, 0, rm, low8 && (reg > 3 || rm > 3)); self.opcode(opc); self.b(0xc0 | (reg & 7) << 3 | (rm & 7)); }
    // --- integer instructions (w: 1 for 64 bits)
    pub fn mov(&self, w: i32, dst: i32, src: i32) { self.rr(w, 0x89, src, dst, 0, false); }
    pub fn movi(&self, dst: i32, v: u64) {
        if v == 0 { self.rr(0, 0x31, dst, dst, 0, false); }
        else if v <= 0xffffffff { if dst > 7 { self.b(0x41); } self.b(0xb8 | (dst & 7)); self.d(v as u32); }
        else if v as i64 == v as i32 as i64 { self.rr(1, 0xc7, 0, dst, 0, false); self.d(v as u32); }
        else { self.b(0x48 | (dst > 7) as i32); self.b(0xb8 | (dst & 7)); self.q(v); }
    }
    pub fn load(&self, w: i32, dst: i32, a: M) { self.rm(w, 0x8b, dst, a, 0, false); }
    pub fn store(&self, w: i32, a: M, src: i32) { self.rm(w, 0x89, src, a, 0, false); }
    pub fn store8(&self, a: M, src: i32) { self.rm(0, 0x88, src, a, 0, true); }
    pub fn store16(&self, a: M, src: i32) { self.rm(0, 0x89, src, a, 0x66, false); }
    pub fn storei(&self, w: i32, a: M, v: i32) { self.rm(w, 0xc7, 0, a, 0, false); self.d(v as u32); }
    pub fn storei8(&self, a: M, v: i32) { self.rm(0, 0xc6, 0, a, 0, false); self.b(v); }
    pub fn movzx8(&self, dst: i32, a: M) { self.rm(0, 0x1b6, dst, a, 0, false); }
    pub fn movzx16(&self, dst: i32, a: M) { self.rm(0, 0x1b7, dst, a, 0, false); }
    pub fn movsx8(&self, dst: i32, a: M) { self.rm(1, 0x1be, dst, a, 0, false); }
    pub fn movsx16(&self, dst: i32, a: M) { self.rm(1, 0x1bf, dst, a, 0, false); }
    pub fn movsxd(&self, dst: i32, a: M) { self.rm(1, 0x63, dst, a, 0, false); }
    pub fn movsxdr(&self, dst: i32, src: i32) { self.rr(1, 0x63, dst, src, 0, false); }
    pub fn movzx8r(&self, dst: i32, src: i32) { self.rr(0, 0x1b6, dst, src, 0, true); }
    pub fn movsx16r(&self, dst: i32, src: i32) { self.rr(1, 0x1bf, dst, src, 0, false); }
    pub fn movzx16r(&self, dst: i32, src: i32) { self.rr(0, 0x1b7, dst, src, 0, false); }
    pub fn lea(&self, w: i32, dst: i32, a: M) { self.rm(w, 0x8d, dst, a, 0, false); }
    pub fn alu(&self, o: Alu, w: i32, dst: i32, src: i32) { self.rr(w, o as i32 * 8 + 1, src, dst, 0, false); }
    pub fn alum(&self, o: Alu, w: i32, dst: i32, a: M) { self.rm(w, o as i32 * 8 + 3, dst, a, 0, false); }
    pub fn alui(&self, o: Alu, w: i32, dst: i32, v: i32) { if v == v as i8 as i32 { self.rr(w, 0x83, o as i32, dst, 0, false); self.b(v); } else { self.rr(w, 0x81, o as i32, dst, 0, false); self.d(v as u32); } }
    pub fn alumi(&self, o: Alu, w: i32, a: M, v: i32) { if v == v as i8 as i32 { self.rm(w, 0x83, o as i32, a, 0, false); self.b(v); } else { self.rm(w, 0x81, o as i32, a, 0, false); self.d(v as u32); } }
    pub fn cmpi8(&self, a: M, v: i32) { self.rm(0, 0x80, 7, a, 0, false); self.b(v); }
    pub fn test(&self, w: i32, x: i32, y: i32) { self.rr(w, 0x85, y, x, 0, false); }
    pub fn testi(&self, r: i32, v: u32) { self.rr(0, 0xf7, 0, r, 0, false); self.d(v); }
    pub fn shift(&self, o: i32, w: i32, r: i32, n: i32) { if n != 0 { self.rr(w, 0xc1, o, r, 0, false); self.b(n); } }
    pub fn shiftcl(&self, o: i32, w: i32, r: i32) { self.rr(w, 0xd3, o, r, 0, false); }
    pub fn idiv(&self, signed: bool, by: i32) { if signed { self.b(0x99); } else { self.rr(0, 0x31, RDX, RDX, 0, false); } self.rr(0, 0xf7, if signed { 7 } else { 6 }, by, 0, false); } // eax:edx = eax divided by a register
    pub fn imul(&self, w: i32, dst: i32, src: i32) { self.rr(w, 0x1af, dst, src, 0, false); }
    pub fn not(&self, w: i32, r: i32) { self.rr(w, 0xf7, 2, r, 0, false); }
    pub fn setcc(&self, c: Cc, r: i32) { self.rr(0, 0x190 | c as i32, 0, r, 0, true); }
    pub fn setccm(&self, c: Cc, a: M) { self.rm(0, 0x190 | c as i32, 0, a, 0, false); }
    pub fn cmov(&self, c: Cc, w: i32, dst: i32, src: i32) { self.rr(w, 0x140 | c as i32, dst, src, 0, false); }
    pub fn cmovm(&self, c: Cc, w: i32, dst: i32, a: M) { self.rm(w, 0x140 | c as i32, dst, a, 0, false); }
    // --- vector instructions; map 1 = 0F, 2 = 0F38, 3 = 0F3A; pp 0 = none, 1 = 66, 2 = F3, 3 = F2
    pub fn vm(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, a: M) { self.vmw(map, pp, opc, dst, src1, a, 0); }
    pub fn vmi(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, a: M, imm: i32) { self.vm(map, pp, opc, dst, src1, a); self.b(imm); }
    pub fn vri(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, src2: i32, imm: i32) { self.vr(map, pp, opc, dst, src1, src2); self.b(imm); }
    /// Infinities and what is no number become the largest number of their sign; `pool`: the register that tells where the constants are, and how far they are from there.
    pub fn clamp(&self, x: i32, pool: i32, at: i32) { self.vm(2, 1, 0x39, x, x, m(pool, at + std::mem::offset_of!(super::arena::Pool, max_pos) as i32)); self.vm(2, 1, 0x3b, x, x, m(pool, at + std::mem::offset_of!(super::arena::Pool, max_neg) as i32)); } // min signed, min unsigned
    /// Registers that stand for a place in memory: only on 32 bits.
    pub fn alias(&self, _r: i32, _a: M) {}
    pub fn own(&self, _r: i32) {}
    pub fn whole(&self, _r: i32) {}
    pub fn vmw(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, a: M, w: i32) { self.vex(map, pp, w, dst, src1, a.index.max(0), a.base); self.b(opc); self.modrm(dst, a); }
    pub fn vr(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, src2: i32) { self.vrw(map, pp, opc, dst, src1, src2, 0); }
    pub fn vrw(&self, map: i32, pp: i32, opc: i32, dst: i32, src1: i32, src2: i32, w: i32) { self.vex(map, pp, w, dst, src1, 0, src2); self.b(opc); self.b(0xc0 | (dst & 7) << 3 | (src2 & 7)); }
    pub fn vload(&self, x: i32, a: M) { self.vm(1, 0, 0x10, x, 0, a); } // movups
    pub fn vstore(&self, a: M, x: i32) { self.vm(1, 0, 0x11, x, 0, a); }
    pub fn vmov(&self, d: i32, s: i32) { self.vr(1, 0, 0x28, d, 0, s); }
    pub fn vloadss(&self, x: i32, a: M) { self.vm(1, 2, 0x10, x, 0, a); }
    pub fn vstoress(&self, a: M, x: i32) { self.vm(1, 2, 0x11, x, 0, a); }
    pub fn vbroadcast(&self, x: i32, a: M) { self.vm(2, 1, 0x18, x, 0, a); }
    pub fn vmovd(&self, x: i32, r: i32) { self.vr(1, 1, 0x6e, x, 0, r); }
    pub fn vmovdr(&self, r: i32, x: i32) { self.vr(1, 1, 0x7e, x, 0, r); }
    pub fn vshufi(&self, d: i32, s: i32, imm: i32) { self.vr(1, 1, 0x70, d, 0, s); self.b(imm); } // pshufd
    pub fn vperm(&self, d: i32, s: i32, imm: i32) { self.vr(3, 1, 0x04, d, 0, s); self.b(imm); } // permilps
    pub fn vblend(&self, d: i32, s1: i32, s2: i32, imm: i32) { self.vr(3, 1, 0x0c, d, s1, s2); self.b(imm); } // blendps: bit set takes s2
    pub fn vblendv(&self, d: i32, s1: i32, s2: i32, mask: i32) { self.vr(3, 1, 0x4a, d, s1, s2); self.b(mask << 4); } // mask lane set takes s2
    pub fn vmask(&self, r: i32, x: i32) { self.vr(1, 0, 0x50, r, 0, x); } // movmskps
    pub fn vcmp(&self, d: i32, s1: i32, s2: i32, pred: i32) { self.vr(1, 0, 0xc2, d, s1, s2); self.b(pred); }
    pub fn vcvttss2si(&self, r: i32, x: i32) { self.vr(1, 2, 0x2c, r, 0, x); }
    pub fn vshiftd(&self, kind: i32, d: i32, s: i32, n: i32) { self.vr(1, 1, 0x72, kind, d, s); self.b(n); } // kind: 2 srl, 4 sra, 6 sll (32-bit lanes)
    pub fn vshiftw(&self, kind: i32, d: i32, s: i32, n: i32) { self.vr(1, 1, 0x71, kind, d, s); self.b(n); }
    // --- encoding
    fn rex(&self, w: i32, reg: i32, index: i32, base: i32, force: bool) { let r = 0x40 | (w != 0) as i32 * 8 | (reg > 7) as i32 * 4 | (index > 7) as i32 * 2 | (base > 7) as i32; if r != 0x40 || force { self.b(r); } }
    fn opcode(&self, o: i32) { if o > 0xff { self.b(0x0f); } self.b(o & 0xff); }
    fn vex(&self, map: i32, pp: i32, w: i32, reg: i32, vvvv: i32, index: i32, base: i32) {
        let r = if reg > 7 { 0 } else { 0x80 }; let x = if index > 7 { 0 } else { 0x40 }; let bb = if base > 7 { 0 } else { 0x20 }; let v = (!vvvv & 15) << 3;
        if x != 0 && bb != 0 && map == 1 && w == 0 { self.b(0xc5); self.b(r | v | pp); } else { self.b(0xc4); self.b(r | x | bb | map); self.b((w != 0) as i32 * 0x80 | v | pp); }
    }
    fn modrm(&self, reg: i32, a: M) {
        let (rg, bs) = ((reg & 7) << 3, a.base & 7); let sib = a.index >= 0 || bs == 4; let small = a.disp == a.disp as i8 as i32;
        let mode = if a.disp == 0 && bs != 5 { 0 } else if small { 1 } else { 2 };
        self.b(mode << 6 | rg | if sib { 4 } else { bs });
        if sib { self.b(a.scale << 6 | (if a.index < 0 { 4 } else { a.index & 7 }) << 3 | bs); }
        if mode == 1 { self.b(a.disp); } else if mode == 2 { self.d(a.disp as u32); }
    }
}
