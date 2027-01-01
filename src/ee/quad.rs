//! A 128-bit register seen as lanes of any size.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
#[repr(C, align(16))]
pub struct Quad { pub w: [u32; 4] }
macro_rules! lanes { ($($get:ident $set:ident $t:ty;)*) => { impl Quad { $(
    #[inline(always)] pub fn $get(self) -> $t { unsafe { std::mem::transmute(self) } }
    #[inline(always)] pub fn $set(v: $t) -> Quad { unsafe { std::mem::transmute(v) } }
)* } } }
lanes! { d of_d [u64; 2]; sd of_sd [i64; 2]; sw of_sw [i32; 4]; h of_h [u16; 8]; sh of_sh [i16; 8]; b of_b [u8; 16]; sb of_sb [i8; 16]; x of_x u128; }
impl Quad {
    #[inline(always)] pub fn splat(v: u32) -> Quad { Quad { w: [v; 4] } }
    #[inline(always)] pub fn set_d0(&mut self, v: u64) { self.w[0] = v as u32; self.w[1] = (v >> 32) as u32; }
    #[inline(always)] pub fn set_d1(&mut self, v: u64) { self.w[2] = v as u32; self.w[3] = (v >> 32) as u32; }
    #[inline(always)] pub fn d0(&self) -> u64 { self.w[0] as u64 | (self.w[1] as u64) << 32 }
    #[inline(always)] pub fn d1(&self) -> u64 { self.w[2] as u64 | (self.w[3] as u64) << 32 }
}
