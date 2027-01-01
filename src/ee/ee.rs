//! The main processor: a plain interpreter, the yardstick for the recompiler.
use super::quad::Quad;
use super::vu::{VuCore, fl, un};
use crate::core::memory::Memory;
use crate::stop;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EeState { pub r: [Quad; 32], pub hi: [u64; 2], pub lo: [u64; 2], pub sa: u32, pub pc: u32, pub npc: u32, pub f: [u32; 32], pub acc: u32, pub fcc: bool, pub cop0: [u32; 32], pub vu: VuCore }
impl Default for EeState { fn default() -> Self { EeState { r: [Quad::default(); 32], hi: [0; 2], lo: [0; 2], sa: 0, pc: 0, npc: 4, f: [0; 32], acc: 0, fcc: false, cop0: [0; 32], vu: VuCore::default() } } }
#[repr(C)]
pub struct Ee {
    pub s: EeState, pub cycles: u64, pub mem: Memory,
    pub syscall: bool,                           // the last instruction asked for the kernel, which must act before the next one
    pub jumps: [(u32, u32); 16], pub jump_at: usize, // recent register jumps, for crash reports
    pub call_vu0: Option<Box<dyn FnMut(&mut VuCore, u32)>>, // VCALLMS: runs a VU0 micro-program to its end
}
#[inline(always)] fn sx(v: u32) -> u64 { v as i32 as i64 as u64 }
#[inline] fn each<T: Copy, const N: usize>(a: [T; N], b: [T; N], f: impl Fn(T, T) -> T) -> [T; N] { std::array::from_fn(|i| f(a[i], b[i])) }
const VF0: Quad = Quad { w: [0, 0, 0, 0x3f800000] };
/// What a division by zero gives.
fn endless(a: u32, b: u32) -> u32 { ((a ^ b) & 0x80000000) | 0x7f7fffff }
fn divide(x: i32, y: i32) -> (u64, u64) { if y == 0 { (if x < 0 { 1 } else { !0 }, sx(x as u32)) } else { (sx(x.wrapping_div(y) as u32), sx(x.wrapping_rem(y) as u32)) } }
fn divide_u(x: u32, y: u32) -> (u64, u64) { if y == 0 { (!0, sx(x)) } else { (sx(x / y), sx(x % y)) } }
impl Ee {
    /// Boxed: the clock and generated code keep its address.
    pub fn new(mem: Memory) -> Box<Ee> {
        let mut e = Box::new(Ee { s: EeState::default(), cycles: 0, mem, syscall: false, jumps: [(0, 0); 16], jump_at: 0, call_vu0: None });
        e.s.cop0[15] = 0x2e20; e.s.vu.vf[0] = VF0; e.mem.clock = &raw const e.cycles; e
    }
    pub fn jump(&mut self, a: u32) { self.s.pc = a; self.s.npc = a.wrapping_add(4); }
    #[cold] fn unknown(&self, k: &str, op: u32, at: u32) -> ! { stop!("unimplemented {k} opcode {op:08x} at {at:08x}") }
    #[inline] fn g(&self, n: u32) -> u64 { self.s.r[n as usize & 31].d0() }
    #[inline] fn w(&self, n: u32) -> u32 { self.s.r[n as usize & 31].w[0] }
    #[inline] fn set(&mut self, n: u32, v: u64) { self.s.r[n as usize & 31].set_d0(v); }
    fn branch(&mut self, t: bool, at: u32, op: u32, likely: bool) { if t { self.s.npc = (at + 4).wrapping_add((op as i16 as i32 as u32) << 2); } else if likely { self.s.pc = at + 8; self.s.npc = at + 12; } }
    /// The console's time, in its 294.912 MHz cycles. The processor is made faster than the original (`speed`: `cycles` counts instructions), which
    /// leaves the game more work per picture; pictures, timers, sound and controllers all follow this clock and keep their pace.
    #[inline] pub fn time(&self) -> u64 { self.cycles / self.mem.speed as u64 }
    pub fn step(&mut self) { let at = self.s.pc; let op: u32 = self.mem.read(at); self.s.pc = self.s.npc; self.s.npc = self.s.pc.wrapping_add(4); self.cycles += 1; self.exec(op, at); }
    /// One instruction, without advancing the program counter.
    pub fn exec(&mut self, op: u32, at: u32) {
        let (rs, rt) = (op >> 21 & 31, op >> 16 & 31); let imm = op as i16 as i64; let ea = self.w(rs).wrapping_add(imm as u32); let (a, b) = (self.g(rs), self.g(rt)); let z = (op & 0xffff) as u64;
        match op >> 26 {
            0x00 => self.special(op, at),
            0x01 => self.regimm(op, at),
            0x02 | 0x03 => { if op >> 26 == 3 { self.set(31, sx(at + 8)); } self.s.npc = ((at + 4) & 0xf0000000) | (op & 0x3ffffff) << 2; }
            k @ (0x04..=0x07 | 0x14..=0x17) => { let t = match k & 3 { 0 => a == b, 1 => a != b, 2 => a as i64 <= 0, _ => a as i64 > 0 }; self.branch(t, at, op, k & 0x10 != 0); }
            0x08 | 0x09 => self.set(rt, sx(ea)),
            0x0a => self.set(rt, ((a as i64) < imm) as u64),
            0x0b => self.set(rt, (a < imm as u64) as u64),
            0x0c => self.set(rt, a & z), 0x0d => self.set(rt, a | z), 0x0e => self.set(rt, a ^ z), 0x0f => self.set(rt, sx(op << 16)),
            0x10 => self.cop0(op, at),
            0x11 => self.cop1(op, at),
            0x12 => { self.s.vu.vf[0] = VF0; self.s.vu.data = self.mem.ptr(0x11004000); self.cop2(op, at); }
            0x36 => if rt != 0 { self.s.vu.vf[rt as usize] = Quad::of_x(self.mem.read(ea & !15)); },
            0x3e => { let v = if rt != 0 { self.s.vu.vf[rt as usize] } else { VF0 }; self.mem.write(ea & !15, v.x()); }
            0x18 | 0x19 => self.set(rt, a.wrapping_add(imm as u64)),
            0x1a => { let h = (ea & 7) * 8; let m: u64 = self.mem.read(ea & !7); self.set(rt, (b & (0x00ffffffffffffff >> h)) | m << (56 - h)); }
            0x1b => { let h = (ea & 7) * 8; let m: u64 = self.mem.read(ea & !7); self.set(rt, (b & (0xffffffffffffff00 << (56 - h))) | m >> h); }
            0x1c => self.mmi(op, at),
            0x1e => self.s.r[rt as usize] = Quad::of_x(self.mem.read(ea & !15)),
            0x1f => self.mem.write(ea & !15, self.s.r[rt as usize].x()),
            0x20 => { let v: i8 = self.mem.read(ea); self.set(rt, v as i64 as u64); }
            0x21 => { let v: i16 = self.mem.read(ea); self.set(rt, v as i64 as u64); }
            0x22 => { let h = (ea & 3) * 8; let m: u32 = self.mem.read(ea & !3); self.set(rt, sx((b as u32 & (0x00ffffff >> h)) | m << (24 - h))); }
            0x23 => { let v = self.mem.read(ea); self.set(rt, sx(v)); }
            0x24 => { let v: u8 = self.mem.read(ea); self.set(rt, v as u64); }
            0x25 => { let v: u16 = self.mem.read(ea); self.set(rt, v as u64); }
            0x26 => { let h = (ea & 3) * 8; let m: u32 = self.mem.read(ea & !3); if h == 0 { self.set(rt, sx(m)); } else { self.s.r[rt as usize].w[0] = (b as u32 & (0xffffff00 << (24 - h))) | m >> h; } }
            0x27 => { let v: u32 = self.mem.read(ea); self.set(rt, v as u64); }
            0x28 => self.mem.write(ea, b as u8), 0x29 => self.mem.write(ea, b as u16), 0x2b => self.mem.write(ea, b as u32), 0x3f => self.mem.write(ea, b),
            0x2a => { let h = (ea & 3) * 8; let m: u32 = self.mem.read(ea & !3); self.mem.write(ea & !3, (m & (0xffffff00 << h)) | b as u32 >> (24 - h)); }
            0x2c => { let h = (ea & 7) * 8; let m: u64 = self.mem.read(ea & !7); self.mem.write(ea & !7, (m & (0xffffffffffffff00 << h)) | b >> (56 - h)); }
            0x2d => { let h = (ea & 7) * 8; let m: u64 = self.mem.read(ea & !7); self.mem.write(ea & !7, (m & (0x00ffffffffffffff >> (56 - h))) | b << h); }
            0x2e => { let h = (ea & 3) * 8; let m: u32 = self.mem.read(ea & !3); self.mem.write(ea & !3, (m & (0x00ffffff >> (24 - h))) | (b as u32) << h); }
            0x2f | 0x33 => {} // CACHE, PREF: no guest cache is modelled
            0x31 => self.s.f[rt as usize] = self.mem.read(ea),
            0x39 => self.mem.write(ea, self.s.f[rt as usize]),
            0x37 => { let v = self.mem.read(ea); self.set(rt, v); }
            _ => self.unknown("main", op, at),
        }
        self.s.r[0] = Quad::default();
    }
    fn note(&mut self, at: u32, to: u32) { self.jumps[self.jump_at] = (at, to); self.jump_at = (self.jump_at + 1) & 15; self.s.npc = to; }
    fn special(&mut self, op: u32, at: u32) {
        let (rs, rt, rd, sa) = (op >> 21 & 31, op >> 16 & 31, op >> 11 & 31, op >> 6 & 31); let (a, b) = (self.g(rs), self.g(rt)); let (x, y) = (a as u32, b as u32); let n = a as u32 & 63; let s = &mut self.s;
        let v = match op & 63 {
            0x00 => sx(y << sa), 0x02 => sx(y >> sa), 0x03 => sx((y as i32 >> sa) as u32), 0x04 => sx(y << (x & 31)), 0x06 => sx(y >> (x & 31)), 0x07 => sx((y as i32 >> (x & 31)) as u32),
            0x08 => { self.note(at, x); return; }
            0x09 => { self.set(rd, sx(at + 8)); self.note(at, x); return; }
            0x0a => { if b != 0 { return; } a } 0x0b => { if b == 0 { return; } a }
            0x0c => { self.syscall = true; return; }
            0x0f => return, // SYNC
            0x10 => s.hi[0], 0x11 => { s.hi[0] = a; return; } 0x12 => s.lo[0], 0x13 => { s.lo[0] = a; return; }
            0x14 => b << n, 0x16 => b >> n, 0x17 => (b as i64 >> n) as u64,
            0x18 => { let p = x as i32 as i64 * y as i32 as i64; s.lo[0] = sx(p as u32); s.hi[0] = sx((p >> 32) as u32); s.lo[0] }
            0x19 => { let p = x as u64 * y as u64; s.lo[0] = sx(p as u32); s.hi[0] = sx((p >> 32) as u32); s.lo[0] }
            0x1a => { (s.lo[0], s.hi[0]) = divide(x as i32, y as i32); return; } 0x1b => { (s.lo[0], s.hi[0]) = divide_u(x, y); return; }
            0x20 | 0x21 => sx(x.wrapping_add(y)), 0x22 | 0x23 => sx(x.wrapping_sub(y)), 0x24 => a & b, 0x25 => a | b, 0x26 => a ^ b, 0x27 => !(a | b),
            0x28 => s.sa as u64, 0x29 => { s.sa = x & 15; return; }
            0x2a => ((a as i64) < b as i64) as u64, 0x2b => (a < b) as u64, 0x2c | 0x2d => a.wrapping_add(b), 0x2e | 0x2f => a.wrapping_sub(b),
            0x38 => b << sa, 0x3a => b >> sa, 0x3b => (b as i64 >> sa) as u64, 0x3c => b << (sa + 32), 0x3e => b >> (sa + 32), 0x3f => (b as i64 >> (sa + 32)) as u64,
            _ => self.unknown("SPECIAL", op, at),
        };
        self.set(rd, v);
    }
    fn regimm(&mut self, op: u32, at: u32) {
        let (rs, k) = (op >> 21 & 31, op >> 16 & 31); let v = self.g(rs) as i64; let w = v as u32;
        match k {
            0x00..=0x03 | 0x10..=0x13 => { if k & 0x10 != 0 { self.set(31, sx(at + 8)); } self.branch(if k & 1 != 0 { v >= 0 } else { v < 0 }, at, op, k & 2 != 0); }
            0x18 => self.s.sa = (w ^ op) & 15, 0x19 => self.s.sa = ((w ^ op) & 7) * 2,
            _ => self.unknown("REGIMM", op, at),
        }
    }
    fn cop0(&mut self, op: u32, at: u32) {
        let (rt, rd) = (op >> 16 & 31, (op >> 11 & 31) as usize);
        match (op >> 21 & 31, op & 63) {
            (0, _) => { let v = if rd == 9 { self.cycles as u32 } else { self.s.cop0[rd] }; self.set(rt, sx(v)); }
            (4, _) => self.s.cop0[rd] = self.w(rt),
            (0x10, 0x02 | 0x06) => {} // TLB writes: the fixed EE memory map is used
            (0x10, 0x18) => { let erl = self.s.cop0[12] & 4 != 0; self.s.cop0[12] &= if erl { !4 } else { !2 }; self.jump(self.s.cop0[if erl { 30 } else { 14 }]); } // ERET: no delay slot; ERL takes priority over EXL
            (0x10, 0x38) => self.s.cop0[12] |= 0x10000,
            (0x10, 0x39) => self.s.cop0[12] &= !0x10000,
            _ => self.unknown("COP0", op, at),
        }
    }
    /// EE floats have no infinities, NaNs or denormals: inputs and results are clamped.
    fn cop1(&mut self, op: u32, at: u32) {
        let (ft, fs, fd) = ((op >> 16 & 31) as usize, (op >> 11 & 31) as usize, (op >> 6 & 31) as usize); let s = &mut self.s; let (vs, vt) = (s.f[fs], s.f[ft]); let (x, y, acc) = (fl(vs), fl(vt), fl(s.acc));
        match op >> 21 & 31 {
            0x00 => { self.set(ft as u32, sx(vs)); return; }
            0x02 => { let v = if fs == 31 { sx(if s.fcc { 0x01800001 } else { 0x01000001 }) } else { 0x2e30 }; self.set(ft as u32, v); return; }
            0x04 => { s.f[fs] = s.r[ft].w[0]; return; }
            0x06 => { if fs == 31 { s.fcc = s.r[ft].w[0] >> 23 & 1 != 0; } return; }
            0x08 => { let t = s.fcc == (ft & 1 != 0); self.branch(t, at, op, ft & 2 != 0); return; }
            0x14 if op & 63 == 0x20 => { s.f[fd] = un(vs as i32 as f32); return; }
            0x10 => {}
            _ => self.unknown("COP1", op, at),
        }
        let product = || fl(un(x * y));
        s.f[fd] = match op & 63 {
            0x00 => un(x + y), 0x01 => un(x - y), 0x02 => un(x * y), 0x03 => if y == 0.0 { endless(vs, vt) } else { un(x / y) }, 0x04 => un(y.abs().sqrt()),
            0x05 => vs & 0x7fffffff, 0x06 => vs, 0x07 => vs ^ 0x80000000, 0x16 => if y == 0.0 { endless(vs, vt) } else { un(x / y.abs().sqrt()) },
            0x18 => { s.acc = un(x + y); return; } 0x19 => { s.acc = un(x - y); return; } 0x1a => { s.acc = un(x * y); return; }
            0x1c => un(acc + product()), 0x1d => un(acc - product()), 0x1e => { s.acc = un(acc + product()); return; } 0x1f => { s.acc = un(acc - product()); return; }
            0x24 => if vs & 0x7f800000 <= 0x4e800000 { x as i32 as u32 } else if vs >> 31 != 0 { 0x80000000 } else { 0x7fffffff },
            0x28 => un(if x > y { x } else { y }), 0x29 => un(if x < y { x } else { y }),
            0x30 => { s.fcc = false; return; } 0x32 => { s.fcc = x == y; return; } 0x34 => { s.fcc = x < y; return; } 0x36 => { s.fcc = x <= y; return; }
            _ => self.unknown("COP1", op, at),
        };
    }
    /// VU0 macro mode: register moves between the EE core and VU0; arithmetic lives in vu.rs.
    fn cop2(&mut self, op: u32, at: u32) {
        let (rs, ft, fs) = (op >> 21 & 31, op >> 16 & 31, (op >> 11 & 31) as usize); let r = ft as usize;
        if rs < 16 {
            let s = &mut self.s;
            match rs {
                1 => s.r[r] = s.vu.vf[fs],                                               // QMFC2
                5 => if fs != 0 { s.vu.vf[fs] = s.r[r]; },                               // QMTC2
                2 => { let v = s.vu.vi[fs]; self.set(ft, sx(if fs < 16 { v & 0xffff } else { v })); } // CFC2
                6 => { let v = s.r[r].w[0]; match fs { // CTC2
                    0 | 17 | 26 | 29 => {} // read-only registers
                    28 => { if v & 2 != 0 { s.vu.vi[16..20].fill(0); } s.vu.vi[28] = v & 0x0c0c; }
                    _ => s.vu.vi[fs] = if fs < 16 { v & 0xffff } else if fs == 20 { (v & 0x7fffff) | 0x3f800000 } else { v },
                } }
                8 => self.branch(ft & 1 == 0, at, op, ft & 2 != 0), // BC2: VU0 is never busy
                _ => self.unknown("COP2", op, at),
            }
            return;
        }
        if op & 63 == 0x38 || op & 63 == 0x39 { // VCALLMS, VCALLMSR
            let pc = if op & 63 == 0x38 { (op >> 6 & 0x7fff) * 8 } else { (self.s.vu.vi[27] & 0xffff) * 8 }; let Some(f) = &mut self.call_vu0 else { stop!("VU0 programs are not connected") }; f(&mut self.s.vu, pc); return;
        }
        let late = VuCore::divides(op) && VuCore::early(self.mem.read(at + 4), self.mem.read(at + 8)); let v = &mut self.s.vu; let done = v.held != 0 && VuCore::reads_q(op); let q = v.vi[22];
        if !v.exec(op) { self.unknown("VU0 macro", op, at); }
        if late { v.held_q = v.vi[22]; v.vi[22] = q; v.held = 1; } else if done { v.vi[22] = v.held_q; v.held = 0; }
    }
    fn mmi(&mut self, op: u32, at: u32) {
        let (rs, rt, rd, sa) = (op >> 21 & 31, op >> 16 & 31, op >> 11 & 31, op >> 6 & 31); let (a, b) = (self.s.r[rs as usize], self.s.r[rt as usize]); let s = &mut self.s;
        let (aw, bw, asw, bsw, ah, bh, ash, bsh, ab, bb, asb, bsb) = (a.w, b.w, a.sw(), b.sw(), a.h(), b.h(), a.sh(), b.sh(), a.b(), b.b(), a.sb(), b.sb()); let (ad, bd) = (a.d(), b.d());
        let (w4, d2) = (|w| Quad { w }, Quad::of_d); let (h8, sh8, b16, sb16, sw4) = (Quad::of_h, Quad::of_sh, Quad::of_b, Quad::of_sb, Quad::of_sw);
        // HI and LO as 32-bit lanes, for the parallel multiply family; `at_lane` finds product k of eight halfwords
        let mut lo = Quad::of_d(s.lo).w; let mut hi = Quad::of_d(s.hi).w; let at_lane = |k: usize| (k & 2 != 0, (k >> 2) * 2 + (k & 1)); let wide = |i: usize| (hi[i * 2] as u64) << 32 | lo[i * 2] as u64;
        let split = |s: &mut EeState, i: usize, v: u64| { s.lo[i] = sx(v as u32); s.hi[i] = sx((v >> 32) as u32); };
        let mask = |t: bool| if t { !0u32 } else { 0 }; let kind = (op & 63, sa);
        let q = match kind {
            (0x30, 0) => w4([lo[0], hi[0], lo[2], hi[2]]), (0x30, 1) => w4([lo[1], hi[1], lo[3], hi[3]]),
            (0x30, 2) => d2([0, 1].map(|i| (wide(i) as i64).clamp(i32::MIN as i64, i32::MAX as i64) as u64)),
            (0x30, 3) => h8(std::array::from_fn(|k| { let (h, i) = at_lane(k); (if h { hi[i] } else { lo[i] }) as u16 })),
            (0x30, 4) => sh8(std::array::from_fn(|k| { let (h, i) = at_lane(k); (if h { hi[i] } else { lo[i] } as i32).clamp(-32768, 32767) as i16 })),
            (0x31, 0) => { lo[0] = aw[0]; hi[0] = aw[1]; lo[2] = aw[2]; hi[2] = aw[3]; s.lo = Quad { w: lo }.d(); s.hi = Quad { w: hi }.d(); return; }
            (0x00 | 0x01 | 0x20 | 0x21, _) => { // MADD, MADDU, MADD1, MADDU1
                let p = (op >> 5 & 1) as usize; let c = (s.hi[p] as u32 as u64) << 32 | s.lo[p] as u32 as u64; let v = if op & 1 != 0 { aw[0] as u64 * bw[0] as u64 } else { (asw[0] as i64 * bsw[0] as i64) as u64 };
                split(s, p, c.wrapping_add(v)); let v = s.lo[p]; self.set(rd, v); return;
            }
            (0x04, _) => { for i in 0..2 { s.r[rd as usize].w[i] = (if asw[i] < 0 { !aw[i] } else { aw[i] }).leading_zeros() - 1; } return; } // PLZCW
            (0x1a, _) => { (s.lo[1], s.hi[1]) = divide(asw[0], bsw[0]); return; } (0x1b, _) => { (s.lo[1], s.hi[1]) = divide_u(aw[0], bw[0]); return; }
            (0x34, _) => h8(bh.map(|x| x << (sa & 15))), (0x36, _) => h8(bh.map(|x| x >> (sa & 15))), (0x37, _) => sh8(bsh.map(|x| x >> (sa & 15))),
            (0x3c, _) => w4(bw.map(|x| x << sa)), (0x3e, _) => w4(bw.map(|x| x >> sa)), (0x3f, _) => sw4(bsw.map(|x| x >> sa)),
            (0x10, _) => { let v = s.hi[1]; self.set(rd, v); return; } (0x11, _) => { s.hi[1] = ad[0]; return; } (0x12, _) => { let v = s.lo[1]; self.set(rd, v); return; } (0x13, _) => { s.lo[1] = ad[0]; return; }
            (0x18 | 0x19, _) => { let v = if op & 1 == 0 { (asw[0] as i64 * bsw[0] as i64) as u64 } else { aw[0] as u64 * bw[0] as u64 }; split(s, 1, v); let v = s.lo[1]; self.set(rd, v); return; }
            // MMI0
            (0x08, 0x00) => w4(each(aw, bw, u32::wrapping_add)), (0x08, 0x01) => w4(each(aw, bw, u32::wrapping_sub)), (0x08, 0x04) => h8(each(ah, bh, u16::wrapping_add)), (0x08, 0x05) => h8(each(ah, bh, u16::wrapping_sub)),
            (0x08, 0x08) => b16(each(ab, bb, u8::wrapping_add)), (0x08, 0x09) => b16(each(ab, bb, u8::wrapping_sub)),
            (0x08, 0x12) => w4([bw[0], aw[0], bw[1], aw[1]]), (0x08, 0x16) => h8(std::array::from_fn(|i| if i & 1 == 0 { bh[i / 2] } else { ah[i / 2] })), (0x08, 0x1a) => b16(std::array::from_fn(|i| if i & 1 == 0 { bb[i / 2] } else { ab[i / 2] })),
            (0x08, 0x02) => w4(std::array::from_fn(|i| mask(asw[i] > bsw[i]))), (0x08, 0x03) => sw4(each(asw, bsw, i32::max)), (0x08, 0x06) => h8(std::array::from_fn(|i| mask(ash[i] > bsh[i]) as u16)), (0x08, 0x07) => sh8(each(ash, bsh, i16::max)), (0x08, 0x0a) => b16(std::array::from_fn(|i| mask(asb[i] > bsb[i]) as u8)),
            (0x08, 0x10) => sw4(each(asw, bsw, i32::saturating_add)), (0x08, 0x11) => sw4(each(asw, bsw, i32::saturating_sub)), (0x08, 0x14) => sh8(each(ash, bsh, i16::saturating_add)), (0x08, 0x15) => sh8(each(ash, bsh, i16::saturating_sub)),
            (0x08, 0x18) => sb16(each(asb, bsb, i8::saturating_add)), (0x08, 0x19) => sb16(each(asb, bsb, i8::saturating_sub)),
            (0x08, 0x13) => w4([bw[0], bw[2], aw[0], aw[2]]), (0x08, 0x17) => h8(std::array::from_fn(|i| if i < 4 { bh[i * 2] } else { ah[(i - 4) * 2] })), (0x08, 0x1b) => b16(std::array::from_fn(|i| if i < 8 { bb[i * 2] } else { ab[(i - 8) * 2] })),
            (0x08, 0x1e) => w4(bw.map(|v| (v & 31) << 3 | (v & 0x3e0) << 6 | (v & 0x7c00) << 9 | (v & 0x8000) << 16)), (0x08, 0x1f) => w4(bw.map(|v| (v >> 3 & 31) | (v >> 6 & 0x3e0) | (v >> 9 & 0x7c00) | (v >> 16 & 0x8000))),
            // MMI1
            (0x28, 0x01) => sw4(bsw.map(i32::saturating_abs)), (0x28, 0x02) => w4(std::array::from_fn(|i| mask(aw[i] == bw[i]))), (0x28, 0x03) => sw4(each(asw, bsw, i32::min)),
            (0x28, 0x04) => h8(std::array::from_fn(|i| if i < 4 { ah[i].wrapping_sub(bh[i]) } else { ah[i].wrapping_add(bh[i]) })), (0x28, 0x05) => sh8(bsh.map(i16::saturating_abs)), (0x28, 0x06) => h8(std::array::from_fn(|i| mask(ah[i] == bh[i]) as u16)), (0x28, 0x07) => sh8(each(ash, bsh, i16::min)), (0x28, 0x0a) => b16(std::array::from_fn(|i| mask(ab[i] == bb[i]) as u8)),
            (0x28, 0x10) => w4(each(aw, bw, u32::saturating_add)), (0x28, 0x11) => w4(each(aw, bw, u32::saturating_sub)), (0x28, 0x14) => h8(each(ah, bh, u16::saturating_add)), (0x28, 0x15) => h8(each(ah, bh, u16::saturating_sub)), (0x28, 0x18) => b16(each(ab, bb, u8::saturating_add)), (0x28, 0x19) => b16(each(ab, bb, u8::saturating_sub)),
            (0x28, 0x12) => w4([bw[2], aw[2], bw[3], aw[3]]), (0x28, 0x16) => h8(std::array::from_fn(|i| if i & 1 == 0 { bh[i / 2 + 4] } else { ah[i / 2 + 4] })), (0x28, 0x1a) => b16(std::array::from_fn(|i| if i & 1 == 0 { bb[i / 2 + 8] } else { ab[i / 2 + 8] })),
            (0x28, 0x1b) => { let k = s.sa as usize; b16(std::array::from_fn(|i| if i + k < 16 { bb[i + k] } else { ab[i + k - 16] })) } // QFSRV
            // MMI2
            (0x09, 0x0e) => d2([bd[0], ad[0]]),
            (0x09, 0x00 | 0x04 | 0x0c) => { let mut q = [0; 2]; for i in 0..2 { let p = (asw[i * 2] as i64 * bsw[i * 2] as i64) as u64; let v = match sa { 0 => wide(i).wrapping_add(p), 4 => wide(i).wrapping_sub(p), _ => p }; split(s, i, v); q[i] = v; } d2(q) }
            (0x09, 0x0d) => { for i in 0..2 { (s.lo[i], s.hi[i]) = divide(asw[i * 2], bsw[i * 2]); } return; }
            (0x09, 0x1d) => { for i in 0..4 { let (d, r) = divide(asw[i], bsh[0] as i32); lo[i] = d as u32; hi[i] = r as u32; } s.lo = Quad { w: lo }.d(); s.hi = Quad { w: hi }.d(); return; }
            (0x09, 0x10 | 0x14 | 0x1c | 0x11 | 0x15) => {
                let p: [u32; 8] = std::array::from_fn(|k| (ash[k] as i32 * bsh[k] as i32) as u32);
                for k in 0..8 { let (h, i) = at_lane(k); let l = if h { &mut hi[i] } else { &mut lo[i] }; let odd = p[k | 1]; *l = match sa { 0x10 => l.wrapping_add(p[k]), 0x14 => l.wrapping_sub(p[k]), 0x1c => p[k], _ if k & 1 != 0 => odd, 0x11 => odd.wrapping_add(p[k]), _ => odd.wrapping_sub(p[k]) }; }
                s.lo = Quad { w: lo }.d(); s.hi = Quad { w: hi }.d(); w4([lo[0], hi[0], lo[2], hi[2]])
            }
            (0x09, 0x12) => d2([ad[0] & bd[0], ad[1] & bd[1]]), (0x09, 0x13) => d2([ad[0] ^ bd[0], ad[1] ^ bd[1]]),
            (0x09, 0x02) => d2([0, 2].map(|i| sx(bw[i] << (aw[i] & 31)))), (0x09, 0x03) => d2([0, 2].map(|i| sx(bw[i] >> (aw[i] & 31)))), (0x09, 0x08) => d2(s.hi), (0x09, 0x09) => d2(s.lo),
            (0x09, 0x0a) => h8(std::array::from_fn(|i| if i & 1 == 0 { bh[i / 2] } else { ah[i / 2 + 4] })),
            (0x09, 0x1a) => h8([bh[2], bh[1], bh[0], bh[3], bh[6], bh[5], bh[4], bh[7]]), (0x09, 0x1b) => h8(std::array::from_fn(|i| bh[i ^ 3])), (0x09, 0x1e) => w4([bw[2], bw[1], bw[0], bw[3]]), (0x09, 0x1f) => w4([bw[1], bw[2], bw[0], bw[3]]),
            // MMI3
            (0x29, 0x0e) => d2([ad[1], bd[1]]),
            (0x29, 0x00 | 0x0c) => { let mut q = [0; 2]; for i in 0..2 { let p = aw[i * 2] as u64 * bw[i * 2] as u64; let v = if sa == 0 { wide(i).wrapping_add(p) } else { p }; split(s, i, v); q[i] = v; } d2(q) }
            (0x29, 0x0d) => { for i in 0..2 { (s.lo[i], s.hi[i]) = divide_u(aw[i * 2], bw[i * 2]); } return; }
            (0x29, 0x12) => d2([ad[0] | bd[0], ad[1] | bd[1]]), (0x29, 0x13) => d2([!(ad[0] | bd[0]), !(ad[1] | bd[1])]), (0x29, 0x1b) => h8(std::array::from_fn(|i| bh[i & 4])), (0x29, 0x03) => d2([0, 2].map(|i| sx((bsw[i] >> (aw[i] & 31)) as u32))),
            (0x29, 0x08) => { s.hi = ad; return; } (0x29, 0x09) => { s.lo = ad; return; }
            (0x29, 0x0a) => h8(std::array::from_fn(|i| if i & 1 == 0 { bh[i] } else { ah[i - 1] })),
            (0x29, 0x1a) => h8([bh[0], bh[2], bh[1], bh[3], bh[4], bh[6], bh[5], bh[7]]), (0x29, 0x1e) => w4([bw[0], bw[2], bw[1], bw[3]]),
            _ => self.unknown(match op & 63 { 0x08 => "MMI0", 0x28 => "MMI1", 0x09 => "MMI2", 0x29 => "MMI3", 0x30 => "PMFHL", 0x31 => "PMTHL", _ => "MMI" }, op, at),
        };
        s.r[rd as usize] = q;
    }
}
