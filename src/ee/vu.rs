//! The vector units: arithmetic shared by VU0 (issued by the EE core) and VU1 (micro-programs), and the interpreter of micro-programs.
use super::quad::Quad;
use crate::core::hash::{bytes_of, hash_bytes};
use crate::core::stop::env;
use crate::jit::vu_jit::VuJit;
use crate::stop;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
// VU floats share the EE rules: no infinities, NaNs or denormals.
#[inline(always)] pub fn fl(v: u32) -> f32 { let e = v & 0x7f800000; f32::from_bits(if e == 0 { v & 0x80000000 } else if e == 0x7f800000 { (v & 0x80000000) | 0x7f7fffff } else { v }) }
#[inline(always)] pub fn un(x: f32) -> u32 { fl(x.to_bits()).to_bits() }
#[inline] fn order(v: u32) -> i32 { if (v as i32) < 0 { 0x80000000u32.wrapping_sub(v) as i32 } else { v as i32 } } // MAX/MINI compare raw sign-magnitude
/// Index of the instructions whose low bits are 0x3c to 0x3f.
#[inline] pub fn extended(op: u32) -> u32 { (op & 3) | (op >> 4 & 0x7c) }
/// Registers and instructions common to both vector units.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct VuCore {
    pub vf: [Quad; 32], pub acc: Quad,
    // The divider needs several cycles. Macro code that reads Q one or two instructions after starting a division, without waiting,
    // gets the previous result (the game's random numbers and its interleaved projections rely on it).
    pub held_q: u32, pub held: u32,              // result on its way
    pub vi: [u32; 32],                           // 0-15 integers, 16 status, 17 mac, 18 clip, 20 R, 21 I, 22 Q, 23 P
    pub data: *mut u8, pub quad_mask: u32,
}
#[derive(Clone, Copy, PartialEq)]
enum K { Add, Sub, Mul, Madd, Msub }
const FOUR: [K; 4] = [K::Add, K::Sub, K::Madd, K::Msub];
const SEQ: [K; 8] = [K::Add, K::Madd, K::Add, K::Madd, K::Sub, K::Msub, K::Sub, K::Msub]; // 0x20..0x27, Q on even pairs, I on odd
const SCALE: [f32; 4] = [1.0, 16.0, 4096.0, 32768.0];
#[inline(always)] fn on(dest: u32, i: usize) -> bool { dest >> (3 - i) & 1 != 0 }
impl Default for VuCore { fn default() -> Self { VuCore { vf: [Quad::default(); 32], acc: Quad::default(), held_q: 0, held: 0, vi: [0; 32], data: std::ptr::null_mut(), quad_mask: 0xff } } }
impl VuCore {
    pub fn divides(op: u32) -> bool { op >> 25 == 0x25 && op & 63 >= 0x3c && (0x38..=0x3a).contains(&extended(op)) }
    pub fn reads_q(op: u32) -> bool { if op >> 25 != 0x25 { return false; } let mut f = op & 63; if f >= 0x3c { f = extended(op); } matches!(f, 0x1c | 0x20 | 0x21 | 0x24 | 0x25) }
    pub fn early(next: u32, after: u32) -> bool { let n = next >> 26; Self::reads_q(next) || (n != 0x12 && n > 7 && next >> 28 != 5 && Self::reads_q(after)) || (n == 0 && next & 63 != 8 && next & 63 != 9 && Self::reads_q(after)) }
    fn check(&self, a: u32) { if self.quad_mask == 0xff && a & 0x400 != 0 { stop!("VU0 access to VU1 registers is not supported"); } }
    pub fn load(&self, a: u32) -> Quad { self.check(a); unsafe { self.data.add((a & self.quad_mask) as usize * 16).cast::<[u32; 4]>().read_unaligned().into() } }
    pub fn store(&mut self, a: u32, q: Quad) { self.check(a); unsafe { self.data.add((a & self.quad_mask) as usize * 16).cast::<[u32; 4]>().write_unaligned(q.w) } }
    /// Flags follow the last arithmetic result: sign and zero per lane, x in the highest bit.
    fn arith(&mut self, k: K, a: Quad, r: Quad, dest: u32, old: Quad) -> Quad {
        let (mut mac, mut q) = (0, old);
        for i in 0..4 { if on(dest, i) {
            let (x, y, sum) = (fl(a.w[i]), fl(r.w[i]), fl(self.acc.w[i]));
            let v = un(match k { K::Add => x + y, K::Sub => x - y, K::Mul => x * y, K::Madd => sum + fl(un(x * y)), K::Msub => sum - fl(un(x * y)) });
            q.w[i] = v; mac |= ((v & 0x7fffffff == 0) as u32) << (3 - i) | (v >> 31) << (7 - i);
        } }
        self.vi[17] = mac; let now = (mac & 15 != 0) as u32 | (mac & 0xf0 != 0) as u32 * 2; self.vi[16] = (self.vi[16] & !3) | now | now << 6; q
    }
    fn lanes(&mut self, r: usize, dest: u32, v: Quad) { if r != 0 { for i in 0..4 { if on(dest, i) { self.vf[r].w[i] = v.w[i]; } } } }
    fn put(&mut self, a: u32, dest: u32, v: Quad) { let mut m = self.load(a); for i in 0..4 { if on(dest, i) { m.w[i] = v.w[i]; } } self.store(a, m); }
    /// Executes one arithmetic or move instruction; false if the encoding is not handled here.
    pub fn exec(&mut self, op: u32) -> bool {
        let (rs, ft, fs, fd) = (op >> 21 & 31, (op >> 16 & 31) as usize, (op >> 11 & 31) as usize, (op >> 6 & 31) as usize); let dest = rs & 15;
        let (a, b) = (self.vf[fs], self.vf[ft]); let (bc, q, i) = (Quad::splat(b.w[op as usize & 3]), Quad::splat(self.vi[22]), Quad::splat(self.vi[21]));
        let low = op & 63 < 0x3c; let f = if low { op & 63 } else { extended(op) };
        // the arithmetic, whose result goes to a register or to the accumulator
        let sum = match f {
            0x00..=0x0f => Some((FOUR[f as usize >> 2], bc)), 0x18..=0x1b => Some((K::Mul, bc)), 0x20..=0x27 => Some((SEQ[f as usize & 7], if f & 2 != 0 { i } else { q })),
            0x1c => Some((K::Mul, q)), 0x1e => Some((K::Mul, i)), 0x28 => Some((K::Add, b)), 0x29 => Some((K::Madd, b)), 0x2a => Some((K::Mul, b)), 0x2c => Some((K::Sub, b)), 0x2d => Some((K::Msub, b)), _ => None,
        };
        if let Some((k, r)) = sum { let old = if low { self.vf[fd] } else { self.acc }; let v = self.arith(k, a, r, dest, old); if !low { self.acc = v; } else if fd != 0 { self.vf[fd] = v; } return true; }
        if f == 0x2e { // outer product: x=y*z, y=z*x, z=x*y
            let l = Quad { w: [a.w[1], a.w[2], a.w[0], a.w[3]] }; let r = Quad { w: [b.w[2], b.w[0], b.w[1], 0] }; let old = if low { self.vf[fd] } else { self.acc };
            let v = self.arith(if low { K::Msub } else { K::Mul }, l, r, 14, old); if !low { self.acc = v; } else if fd != 0 { self.vf[fd] = v; } return true;
        }
        let (is, it) = (fs & 15, ft & 15);
        if low {
            let minmax = match f { 0x10..=0x13 => Some((bc, true)), 0x14..=0x17 => Some((bc, false)), 0x1d => Some((i, true)), 0x1f => Some((i, false)), 0x2b => Some((b, true)), 0x2f => Some((b, false)), _ => None };
            if let Some((r, mx)) = minmax { let v = Quad { w: std::array::from_fn(|n| if (order(a.w[n]) > order(r.w[n])) == mx { a.w[n] } else { r.w[n] }) }; self.lanes(fd, dest, v); return true; }
            let (x, y) = (self.vi[is], self.vi[it]); let id = fd & 15;
            let r = match f { 0x30 => x.wrapping_add(y), 0x31 => x.wrapping_sub(y), 0x34 => x & y, 0x35 => x | y, 0x32 => { if it != 0 { self.vi[it] = x.wrapping_add(((op << 21) as i32 >> 27) as u32) & 0xffff; } return true; } _ => return false };
            if id != 0 { self.vi[id] = r & 0xffff; } return true;
        }
        let (fsf, ftf) = (rs as usize & 3, rs as usize >> 2 & 3); let step = |v: u32, by: i32| v.wrapping_add(by as u32) & 0xffff;
        match f {
            0x10..=0x13 => { let v = Quad { w: a.sw().map(|x| un(x as f32 / SCALE[f as usize & 3])) }; self.lanes(ft, dest, v); }
            0x14..=0x17 => { let v = Quad::of_sw(a.w.map(|x| (fl(x) as f64 * SCALE[f as usize & 3] as f64).clamp(-2147483648.0, 2147483647.0) as i32)); self.lanes(ft, dest, v); }
            0x1d => self.lanes(ft, dest, Quad { w: a.w.map(|x| x & 0x7fffffff) }),
            0x1f => { let w = fl(b.w[3]).abs(); let mut c = self.vi[18] << 6; for i in 0..3 { let v = fl(a.w[i]); c |= ((v > w) as u32) << (i * 2) | ((v < -w) as u32) << (i * 2 + 1); } self.vi[18] = c & 0xffffff; } // CLIP
            0x2f | 0x3b => {} // NOP, WAITQ
            0x30 => self.lanes(ft, dest, a),
            0x31 => self.lanes(ft, dest, Quad { w: [a.w[1], a.w[2], a.w[3], a.w[0]] }),
            0x34 => { let v = self.load(self.vi[is]); self.lanes(ft, dest, v); if is != 0 { self.vi[is] = step(self.vi[is], 1); } }
            0x35 => { self.put(self.vi[it], dest, a); if it != 0 { self.vi[it] = step(self.vi[it], 1); } }
            0x36 => { if is != 0 { self.vi[is] = step(self.vi[is], -1); } let v = self.load(self.vi[is]); self.lanes(ft, dest, v); }
            0x37 => { if it != 0 { self.vi[it] = step(self.vi[it], -1); } self.put(self.vi[it], dest, a); }
            0x38 | 0x3a => { let n = fl(a.w[fsf]); let mut d = fl(b.w[ftf]); if f == 0x3a { d = d.abs().sqrt(); } self.vi[22] = if d == 0.0 { ((a.w[fsf] ^ b.w[ftf]) & 0x80000000) | 0x7f7fffff } else { un(n / d) }; }
            0x39 => self.vi[22] = un(fl(b.w[ftf]).abs().sqrt()),
            0x3c => if it != 0 { self.vi[it] = a.w[fsf] & 0xffff; },
            0x3d => self.lanes(ft, dest, Quad::splat(self.vi[is] as i16 as i32 as u32)),
            0x3e => { let m = self.load(self.vi[is]); for i in 0..4 { if on(dest, i) && it != 0 { self.vi[it] = m.w[i] & 0xffff; } } }
            0x3f => self.put(self.vi[is], dest, Quad::splat(self.vi[it] & 0xffff)),
            0x40 => { let r = self.vi[20]; self.vi[20] = ((r << 1 ^ (r >> 4 & 1) ^ (r >> 22 & 1)) & 0x7fffff) | 0x3f800000; self.lanes(ft, dest, Quad::splat(self.vi[20])); }
            0x41 => self.lanes(ft, dest, Quad::splat(self.vi[20])),
            0x42 => self.vi[20] = (a.w[fsf] & 0x7fffff) | 0x3f800000,
            0x43 => self.vi[20] = ((self.vi[20] ^ a.w[fsf]) & 0x7fffff) | 0x3f800000,
            _ => return false,
        }
        true
    }
}
impl From<[u32; 4]> for Quad { fn from(w: [u32; 4]) -> Quad { Quad { w } } }
/// Elementary functions: result and delay; `None` if `op` is not one.
pub fn efu(v: &VuCore, op: u32) -> Option<(f32, u32)> {
    let a = v.vf[(op >> 11 & 31) as usize].w; let (x, y, z, e) = (fl(a[0]), fl(a[1]), fl(a[2]), fl(a[(op >> 21 & 3) as usize])); let s = x * x + y * y + z * z; let inv = |s: f32| if s != 0.0 { 1.0 / s } else { 0.0 };
    Some(match extended(op) {
        0x70 => (s, 11), 0x71 => (inv(s), 18), 0x72 => (s.sqrt(), 18), 0x73 => (inv(s.sqrt()), 24), 0x74 => ((if x != 0.0 { y / x } else { 0.0 }).atan(), 54), 0x75 => ((if x != 0.0 { z / x } else { 0.0 }).atan(), 54),
        0x76 => (x + y + z + fl(a[3]), 12), 0x78 => (e.abs().sqrt(), 12), 0x79 => (inv(e.abs().sqrt()), 18), 0x7a => (inv(e), 12), 0x7c => (e.sin(), 29), 0x7d => (e.atan(), 54), 0x7e => ((-e).exp(), 44), _ => return None,
    })
}
/// DIV, SQRT, RSQRT, WAITQ.
pub fn waits_q(lo: u32, hi: u32) -> bool { hi >> 31 == 0 && lo >> 25 == 0x40 && lo & 0x3c == 0x3c && lo >> 6 & 31 == 14 }
/// XGKICK: address of a GIF packet in VU1 data memory. The unit itself is passed so that its owner can be found.
pub type Kick = Box<dyn FnMut(&mut VuUnit, u32)>;
/// Micro-program interpreter for VU1 (16 KB code and data) and VU0 (4 KB each).
#[repr(C)]
pub struct VuUnit {
    pub v: VuCore,
    // Display only, never seen by the game: what each register and each quadword held just before the programs rounded it to
    // sixteenths of a pixel (kept by the recompiler, checked against the rounded value before use).
    pub exact_reg: [Quad; 32], pub exact_mem: [Quad; 1024],
    pub pairs: u64, pub programs: u64, pub loads: u64, pub stores: *const u64, // loads, stores: signs that the program memory may have changed
    pub jit: Option<Box<VuJit>>, pub kick: Option<Kick>,
    pub(crate) unit: i32, pub(crate) code_mask: u32, pub(crate) code: *mut u8,
    pub(crate) pc: u32, target: u32, pub(crate) top: u32, pub(crate) itop: u32, branch: bool,
    pub(crate) mac: [u32; 4], pub(crate) clip: [u32; 4], pub(crate) status: [u32; 4], pub(crate) mac_now: u32, pub(crate) clip_now: u32, pub(crate) status_now: u32,
    pub(crate) q_left: u32, pub(crate) p_left: u32, pub(crate) q_next: u32, pub(crate) p_next: u32, // instructions until the pending Q or P result shows (0: none pending)
    pub(crate) old_reg: u32, pub(crate) old_val: u32, pub(crate) old_valid: u32,                    // a branch right after an integer write sees the old value
}
static NEVER: u64 = 0;
static VERIFY: LazyLock<Option<String>> = LazyLock::new(|| env("PS2RT_VERIFY_VU"));
/// Set when drawing starts (PS2RT_DRAW_FROM), so that a check can bear on a chosen moment.
pub static CHECKING: AtomicBool = AtomicBool::new(false);
fn checking() -> bool { CHECKING.load(Relaxed) && VERIFY.is_some() }
impl VuUnit {
    pub fn new(unit: i32, code: *mut u8, data: *mut u8) -> VuUnit {
        let mut v = VuCore { data, quad_mask: if unit != 0 { 0x3ff } else { 0xff }, ..Default::default() }; v.vf[0].w[3] = 0x3f800000;
        VuUnit { v, exact_reg: [Quad::default(); 32], exact_mem: [Quad::default(); 1024], pairs: 0, programs: 0, loads: 0, stores: &NEVER, jit: None, kick: None, unit, code_mask: if unit != 0 { 0x3fff } else { 0xfff }, code,
            pc: 0, target: 0, top: 0, itop: 0, branch: false, mac: [0; 4], clip: [0; 4], status: [0; 4], mac_now: 0, clip_now: 0, status_now: 0, q_left: 0, p_left: 0, q_next: 0, p_next: 0, old_reg: 0, old_val: 0, old_valid: 0 }
    }
    pub fn pc(&self) -> u32 { self.pc }
    pub(crate) fn word(&self, at: u32) -> u64 { unsafe { self.code.add((at & self.code_mask) as usize).cast::<u64>().read_unaligned() } }
    #[cold] pub(crate) fn bad(&self, what: &str, op: u32, at: u32) -> ! { stop!("unimplemented VU{} {what} {op:08x} at {at:04x}", self.unit) }
    pub fn send(&mut self, quad: u32) { if let Some(mut k) = self.kick.take() { k(self, quad); self.kick = Some(k); } }
    fn native(&mut self, regs: *mut VuCore) { let mut j = self.jit.take().unwrap(); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| j.run(self, regs))); self.jit = Some(j); if let Err(e) = r { std::panic::resume_unwind(e); } }
    fn lower(&mut self, op: u32, at: u32) {
        let (kind, dest, ft, fs) = (op >> 25, op >> 21 & 15, (op >> 16 & 31) as usize, (op >> 11 & 31) as usize); let (it, is) = (ft & 15, fs & 15); let imm = ((op << 21) as i32 >> 21) as u32;
        let old = (self.old_valid != 0).then_some((self.old_reg as usize, self.old_val)); self.old_valid = 0; // valid again only if this very instruction writes an integer register
        let (wide, twelve) = ((op & 0x7ff) | (op >> 10 & 0x7800), (op & 0x7ff) | (op >> 10 & 0x800)); let (mac, clip, status) = (self.mac[0], self.clip[0], self.status[0]); let ivs = self.v.vi[is];
        macro_rules! was { ($r:expr, $x:expr) => { if $r != 0 { self.old_reg = $r as u32; self.old_val = $x; self.old_valid = 1; } } }
        macro_rules! seti { ($r:expr, $x:expr) => { { let x = $x; if $r != 0 { was!($r, self.v.vi[$r]); self.v.vi[$r] = x & 0xffff; } } } }
        macro_rules! flag { ($r:expr, $x:expr) => { { let x = $x as u32; if $r != 0 { self.v.vi[$r] = x & 0xffff; } } } } // flag readers stall, so a following branch sees the new value
        macro_rules! link { () => { if it != 0 { self.v.vi[it] = (at + 16) / 8; } } }
        let near = (at + 8).wrapping_add(imm.wrapping_mul(8)) & self.code_mask;
        match kind {
            0x00 => { let q = self.v.load(ivs.wrapping_add(imm)); self.v.lanes(ft, dest, q); return; }
            0x01 => { let q = self.v.vf[fs]; self.v.put(self.v.vi[it].wrapping_add(imm), dest, q); return; }
            0x04 => { let q = self.v.load(ivs.wrapping_add(imm)); for i in 0..4 { if on(dest, i) && it != 0 { self.v.vi[it] = q.w[i] & 0xffff; } } return; }
            0x05 => { let q = Quad::splat(self.v.vi[it]); self.v.put(ivs.wrapping_add(imm), dest, q); return; }
            0x08 => { seti!(it, ivs.wrapping_add(wide)); return; }
            0x09 => { seti!(it, ivs.wrapping_sub(wide)); return; }
            0x10 => { flag!(1, clip & 0xffffff == op & 0xffffff); return; }
            0x11 => { self.clip_now = op & 0xffffff; self.v.vi[18] = self.clip_now; self.clip = [self.clip_now; 4]; return; }
            0x12 => { flag!(1, clip & op & 0xffffff != 0); return; }
            0x13 => { flag!(1, (clip | op) & 0xffffff == 0xffffff); return; }
            0x14 => { flag!(it, status & 0xfff == twelve); return; }
            0x15 => { self.status_now = (self.status_now & 0x3f) | (twelve & 0xfc0); self.v.vi[16] = self.status_now; return; }
            0x16 => { flag!(it, status & twelve); return; }
            0x17 => { flag!(it, status | twelve); return; }
            0x18 => { flag!(it, mac & 0xffff == ivs); return; }
            0x1a => { flag!(it, mac & ivs); return; }
            0x1b => { flag!(it, mac | ivs); return; }
            0x1c => { flag!(it, clip & 0xfff); return; }
            0x20 | 0x21 => { self.target = near; self.branch = true; if kind == 0x21 { link!(); } return; }
            0x24 | 0x25 => { self.target = ivs * 8 & self.code_mask; self.branch = true; if kind == 0x25 { link!(); } return; }
            0x28 | 0x29 | 0x2c..=0x2f => {
                let rd = |r: usize| (match old { Some((o, v)) if o == r => v, _ => self.v.vi[r] }) as i16; let (a, b) = (rd(is), rd(it));
                if match kind { 0x28 => a == b, 0x29 => a != b, 0x2c => a < 0, 0x2d => a > 0, 0x2e => a <= 0, _ => a >= 0 } { self.target = near; self.branch = true; }
                return;
            }
            0x40 => {}
            _ => self.bad("lower", op, at),
        }
        let f = op & 63;
        if f >= 0x3c {
            let f = extended(op); if self.unit == 0 && f >= 0x64 && f != 0x69 { self.bad("lower", op, at); } // no GIF path, P register or TOP on VU0
            if let Some((r, n)) = efu(&self.v, op) { if self.p_left != 0 { self.v.vi[23] = self.p_next; } self.p_next = un(r); self.p_left = n; return; }
            match f {
                0x38..=0x3a => { let keep = if self.q_left != 0 { self.q_next } else { self.v.vi[22] }; self.v.exec(op); self.q_next = self.v.vi[22]; self.v.vi[22] = keep; self.q_left = if f == 0x3a { 13 } else { 7 }; return; }
                0x3b => { if self.q_left != 0 { self.v.vi[22] = self.q_next; self.q_left = 0; } return; }
                0x64 => { let p = Quad::splat(self.v.vi[23]); self.v.lanes(ft, dest, p); return; }
                0x68 => { seti!(it, self.top); return; }
                0x69 => { seti!(it, self.itop); return; }
                0x6c => { self.send(ivs & 0x3ff); return; }
                0x7b => { if self.p_left != 0 { self.v.vi[23] = self.p_next; self.p_left = 0; } return; }
                0x3c => { seti!(it, self.v.vf[fs].w[(op >> 21 & 3) as usize]); return; } // MTIR
                0x34..=0x37 => { let r = if f & 1 == 0 { is } else { it }; let b = self.v.vi[r]; if self.v.exec(op) { was!(r, b); return; } }
                0x30..=0x43 => if self.v.exec(op) { return; },
                _ => {}
            }
        } else if (0x30..=0x35).contains(&f) {
            let r = if f == 0x32 { it } else { (op >> 6 & 15) as usize }; let b = self.v.vi[r]; if self.v.exec(op) { was!(r, b); return; }
        }
        self.bad("lower", op, at);
    }
    pub fn run(&mut self, pc: u32, top: u32, itop: u32) {
        self.pc = pc & self.code_mask; self.top = top; self.itop = itop; self.programs += 1; let _as_the_console = (self.unit != 0).then(crate::sys::Truncate::new);
        if self.jit.is_none() { self.interpret(); } else if checking() { self.verify(); } else { let v: *mut VuCore = &mut self.v; self.native(v); }
    }
    pub fn resume(&mut self, top: u32, itop: u32) { self.run(self.pc, top, itop); }
    /// From `pc` to the end of the program.
    pub(crate) fn interpret(&mut self) {
        self.branch = false; let mut ending = false; let mut guard = 0u32;
        loop {
            guard += 1; if guard > 2_000_000 { stop!("VU{} micro-program does not end", self.unit); }
            let at = self.pc; let w = self.word(at); let (lo, hi) = (w as u32, (w >> 32) as u32); self.pairs += 1;
            if self.q_left != 0 { self.q_left -= 1; if self.q_left == 0 { self.v.vi[22] = self.q_next; } }
            if self.p_left != 0 { self.p_left -= 1; if self.p_left == 0 { self.v.vi[23] = self.p_next; } }
            if self.q_left != 0 && waits_q(lo, hi) { self.v.vi[22] = self.q_next; self.q_left = 0; } // the whole pair stalls until the divider is free, so its upper half sees the result
            // flags become visible to the lower pipe four instructions after they are produced
            let s = |a: &mut [u32; 4], n: u32| *a = [a[1], a[2], a[3], n]; s(&mut self.mac, self.mac_now); s(&mut self.clip, self.clip_now); s(&mut self.status, self.status_now);
            let (slot, last, dst) = (self.branch, ending, self.target); self.branch = false; let v = &mut self.v;
            v.vf[0] = Quad { w: [0, 0, 0, 0x3f800000] }; v.vi[0] = 0; v.vi[16] = self.status_now; v.vi[17] = self.mac_now; v.vi[18] = self.clip_now;
            let (f, x) = (hi & 63, extended(hi)); let up = (if f < 0x3c { hi >> 6 & 31 } else if (0x10..0x18).contains(&x) || x == 0x1d { hi >> 16 & 31 } else { 0 }) as usize;
            let before = v.vf[up]; // both halves read the registers as they were
            if !v.exec(hi & 0x01ffffff) { self.bad("upper", hi, at); }
            self.mac_now = v.vi[17]; self.clip_now = v.vi[18]; self.status_now = v.vi[16];
            if hi >> 31 != 0 { v.vi[21] = lo; self.old_valid = 0; }
            else { let after = v.vf[up]; v.vf[up] = before; self.lower(lo, at); if up != 0 { self.v.vf[up] = after; } }
            self.pc = if slot { dst } else { (at + 8) & self.code_mask };
            if last { return; } ending = hi >> 30 & 1 != 0;
        }
    }
    /// VU0: works on the registers it shares with the EE core.
    pub fn run_on(&mut self, regs: *mut VuCore, pc: u32, itop: u32) {
        let r = unsafe { &mut *regs }; let fast = self.jit.is_some() && !checking();
        self.q_left = 0; self.p_left = 0; self.old_valid = 0; self.mac_now = r.vi[17]; self.clip_now = r.vi[18]; self.status_now = r.vi[16]; self.mac = [self.mac_now; 4]; self.clip = [self.clip_now; 4]; self.status = [self.status_now; 4];
        if fast { // same steps, without copying the registers
            r.vf[0] = Quad { w: [0, 0, 0, 0x3f800000] }; r.vi[0] = 0; r.data = self.v.data; r.quad_mask = 0xff; self.pc = pc & self.code_mask; self.top = 0; self.itop = itop; self.programs += 1; self.native(regs);
            if self.q_left != 0 { r.vi[22] = self.q_next; self.q_left = 0; }
            r.vi[26] = self.pc / 8; return;
        }
        let data = self.v.data; self.v = *r; self.v.data = data; self.v.quad_mask = 0xff; self.run(pc, 0, itop);
        if self.q_left != 0 { self.v.vi[22] = self.q_next; self.q_left = 0; }
        self.v.vi[26] = self.pc / 8; *r = self.v; // TPC: where MSCNT would continue
    }
    pub fn hash(&self, h: u64) -> u64 {
        let mut h = hash_bytes(unsafe { std::slice::from_raw_parts(self.v.vf.as_ptr().cast(), 33 * 16) }, h); h = hash_bytes(bytes_of(&self.v.vi[..24]), h);
        for f in [&self.mac, &self.clip, &self.status] { h = hash_bytes(bytes_of(&f[1..]), h); }
        hash_bytes(bytes_of(&[self.pairs, self.programs, (self.q_left as u64) << 32 | self.p_left as u64, (self.pc as u64) << 32 | self.mac_now as u64]), h)
    }
    /// Everything a program may change besides memory, as words with their names.
    fn state(&self) -> Vec<(String, u32)> {
        let mut s = vec![]; let mut add = |n: &str, v: &[u32]| for (i, &x) in v.iter().enumerate() { s.push((format!("{n}{i}"), x)); };
        for (i, q) in self.v.vf.iter().enumerate() { add(&format!("vf{i}."), &q.w); } add("acc.", &self.v.acc.w); add("vi", &self.v.vi); add("mac", &self.mac[1..]); add("clip", &self.clip[1..]); add("status", &self.status[1..]);
        let on = |c: u32, v: u32| if c != 0 { v } else { 0 };
        add("now", &[self.mac_now, self.clip_now, self.status_now, self.pc]); add("delay", &[self.q_left, self.p_left, on(self.q_left, self.q_next), on(self.p_left, self.p_next)]); add("old", &[self.old_valid, on(self.old_valid, self.old_reg), on(self.old_valid, self.old_val)]); add("pairs", &[self.pairs as u32]);
        s
    }
    /// Runs the program with both engines and stops at the first difference. The units run on different threads: each keeps to its own memory.
    fn verify(&mut self) {
        let size = self.code_mask as usize + 1; let data = |u: &VuUnit| unsafe { std::slice::from_raw_parts_mut(u.v.data, size) };
        let before = data(self).to_vec(); let entry = self.pc; let real = self.kick.take(); let sent = std::rc::Rc::new(std::cell::RefCell::new([vec![], vec![]]));
        let start = (self.v, self.pc, self.mac, self.clip, self.status, [self.mac_now, self.clip_now, self.status_now, self.q_left, self.p_left, self.q_next, self.p_next, self.old_reg, self.old_val, self.old_valid], self.pairs);
        let note = |pass: usize| -> Kick { let s = sent.clone(); Box::new(move |u, quad| s.borrow_mut()[pass].push((quad, hash_bytes(unsafe { std::slice::from_raw_parts(u.v.data, u.code_mask as usize + 1) }, 1)))) };
        self.kick = Some(note(0)); let v: *mut VuCore = &mut self.v; self.native(v); let (a, after) = (self.state(), data(self).to_vec());
        let n; (self.v, self.pc, self.mac, self.clip, self.status, n, self.pairs) = start; [self.mac_now, self.clip_now, self.status_now, self.q_left, self.p_left, self.q_next, self.p_next, self.old_reg, self.old_val, self.old_valid] = n;
        data(self).copy_from_slice(&before); let mut second = note(1); let mut real = real;
        let shared = std::rc::Rc::new(std::cell::RefCell::new(real.take())); let keep = shared.clone();
        self.kick = Some(Box::new(move |u, q| { second(u, q); if let Some(r) = &mut *shared.borrow_mut() { r(u, q); } })); self.interpret(); let b = self.state(); self.kick = keep.borrow_mut().take();
        let mut bad = 0; let mut say = |t: String| { bad += 1; if bad < 24 { eprintln!("[verify] VU{} program {:03x} {t}", self.unit, entry / 8); } };
        for (x, y) in a.iter().zip(&b) { if x != y { say(format!("{} native={:08x} interpreter={:08x}", x.0, x.1, y.1)); } }
        for (k, (x, y)) in after.chunks_exact(4).zip(data(self).chunks_exact(4)).enumerate() { if x != y { say(format!("data {:03x}.{} native={x:02x?} interpreter={y:02x?}", k / 4, k & 3)); } }
        let s = sent.borrow(); if s[0] != s[1] { say(format!("packets differ ({}, {})", s[0].len(), s[1].len())); }
        if bad > 0 { stop!("VU{} engines disagree", self.unit); }
    }
}
