//! Executable memory shared by the blocks of one recompiler. Every block runs inside the same fixed stack frame, which is
//! described to the unwinder so that an error raised in a helper unwinds normally through generated code.
use super::x64::*;
use crate::stop;
#[cfg(target_arch = "x86_64")]
use crate::sys::Unwind;
use crate::sys::{release, wide_pages};
const WIDE: usize = 2 << 20;
#[cfg(target_arch = "x86_64")]
const LOCALS: i32 = 72;
#[cfg(target_arch = "x86_64")]
const SAVED: [i32; 6] = [RBP, RBX, R12, R13, R14, R15];
pub struct Arena { code: *mut u8, ready: std::cell::Cell<usize>, size: usize, whole: *mut u8, #[cfg(target_arch = "x86_64")] _unwind: Unwind }
pub fn reserve(bytes: usize, exec: bool) -> *mut u8 { let m = crate::sys::reserve(bytes, exec); if m.is_null() { stop!("the system refuses memory for generated code"); } m }
impl Arena {
    /// `ready`: how much of the beginning is made ready at once, in large pages. Done later, during the game, it can take a tenth of a second.
    pub fn new(size: usize, ready: usize) -> Arena { let whole = reserve(size + WIDE, true); let code = unsafe { whole.add(whole.align_offset(WIDE)) }; wide_pages(code, ready); Arena { code, ready: std::cell::Cell::new(ready), size, whole, #[cfg(target_arch = "x86_64")] _unwind: Unwind::new(code, size, LOCALS) } }
    /// Called from Rust: saves registers and opens the frame.
    #[cfg(target_arch = "x86")] pub fn prologue(&self, a: &Asm) { a.prologue(); }
    #[cfg(target_arch = "x86")] pub fn epilogue(&self, a: &Asm) { a.epilogue(); }
    #[cfg(target_arch = "x86_64")]
    pub fn prologue(&self, a: &Asm) { for r in SAVED { a.push(r); } a.alui(Alu::Sub, 1, RSP, LOCALS); }
    #[cfg(target_arch = "x86_64")]
    pub fn epilogue(&self, a: &Asm) { a.alui(Alu::Add, 1, RSP, LOCALS); for r in SAVED.into_iter().rev() { a.pop(r); } a.ret(); }
    /// Makes the next large page ready before `p` gets there: a fraction of a millisecond each time.
    pub fn keep_ready(&self, p: *const u8) { let at = p as usize - self.code as usize; let r = self.ready.get(); if at + (WIDE >> 1) > r && at <= r && r + WIDE <= self.size { wide_pages(unsafe { self.code.add(r) }, WIDE); self.ready.set(r + WIDE); } }
    pub fn begin(&self) -> *mut u8 { self.code }
    /// Bytes still free after `p`.
    pub fn left(&self, p: *const u8) -> usize { self.code as usize + self.size - p as usize }
}
impl Drop for Arena { fn drop(&mut self) { release(self.whole, self.size + WIDE); } }
/// Constants used by generated code, addressed from one register.
#[repr(C, align(16))]
pub struct Pool {
    pub max_pos: [u32; 4], pub max_neg: [u32; 4], pub absolute: [u32; 4], pub sign: [u32; 4], pub one31: [u32; 4], // largest magnitudes, bit masks, 2^31
    pub to_fixed: [[f32; 4]; 4], pub from_fixed: [[f32; 4]; 4], pub low_halves: [u8; 16],
    pub status: [u16; 256], // VU status bits produced by a MAC flag value
    pub spread: [u8; 8],
}
impl Default for Pool {
    fn default() -> Pool {
        const S: [f32; 4] = [1.0, 16.0, 4096.0, 32768.0];
        Pool {
            max_pos: [0x7f7fffff; 4], max_neg: [0xff7fffff; 4], absolute: [0x7fffffff; 4], sign: [0x80000000; 4], one31: [0x4f000000; 4], to_fixed: S.map(|s| [s; 4]), from_fixed: S.map(|s| [1.0 / s; 4]),
            low_halves: std::array::from_fn(|i| if i < 8 { (i / 2 * 4 + (i & 1)) as u8 } else { 0x80 }),
            status: std::array::from_fn(|m| { let now = (m & 15 != 0) as u16 | (m & 0xf0 != 0) as u16 * 2; now | now << 6 }), spread: std::array::from_fn(|i| (i & 1 | (i & 2) << 1 | (i & 4) << 2) as u8),
        }
    }
}
