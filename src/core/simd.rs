//! The processor's instructions for several numbers at once, 32 and 64 bits alike; what SSE2 lacks is made of what it has.
#[cfg(target_arch = "x86")]
pub use std::arch::x86::*;
#[cfg(target_arch = "x86_64")]
pub use std::arch::x86_64::*;
macro_rules! either { ($($n:ident($x:ident) = $new:expr, $old:expr;)*) => { $(#[inline(always)] pub fn $n($x: __m128i) -> __m128i { #[cfg(target_feature = "sse4.1")] unsafe { $new } #[cfg(not(target_feature = "sse4.1"))] unsafe { $old } })* } }
either! {
    wide_u16(x) = _mm_cvtepu16_epi32(x), _mm_unpacklo_epi16(x, _mm_setzero_si128());
    wide_i16(x) = _mm_cvtepi16_epi32(x), _mm_srai_epi32(_mm_unpacklo_epi16(x, x), 16);
    wide_u8(x) = _mm_cvtepu8_epi32(x), _mm_unpacklo_epi16(_mm_unpacklo_epi8(x, _mm_setzero_si128()), _mm_setzero_si128());
    wide_i8(x) = _mm_cvtepi8_epi32(x), { let y = _mm_unpacklo_epi8(x, x); _mm_srai_epi32(_mm_unpacklo_epi16(y, y), 24) };
    without_last(x) = _mm_blend_epi16(x, _mm_setzero_si128(), 0xc0), _mm_srli_si128(_mm_slli_si128(x, 4), 4);
}
