//! Fast fingerprints, to compare two runs of the machine and to recognise large data.
use crate::core::simd::*;
const K1: u64 = 0x9e3779b97f4a7c15;
pub fn hash_bytes(data: &[u8], mut h: u64) -> u64 {
    let mut c = data.chunks_exact(8);
    for v in &mut c { h = (h ^ u64::from_le_bytes(v.try_into().unwrap())).wrapping_mul(K1); h ^= h >> 32; }
    for &b in c.remainder() { h = (h ^ b as u64).wrapping_mul(0x100000001b3); }
    h
}
/// The bytes of plain values.
pub fn bytes_of<T: Copy>(v: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) } }
const fn keys() -> [u64; 32] {
    let mut k = [0; 32]; let mut x = 0x2545f4914f6cdd1du64; let mut i = 0;
    while i < 32 {
        x = x.wrapping_add(K1); let mut z = x;
        z = (z ^ z >> 30).wrapping_mul(0xbf58476d1ce4e5b9); z = (z ^ z >> 27).wrapping_mul(0x94d049bb133111eb);
        k[i] = z ^ z >> 31; i += 1;
    }
    k
}
static KEYS: [u64; 32] = keys();
/// For large data: accumulates 32x32-bit products over 64 bytes at a time (the principle of XXH3).
#[cfg(target_feature = "avx2")]
pub fn hash_wide(data: &[u8], mut h: u64) -> u64 {
    let mut p = data;
    if p.len() >= 64 {
        unsafe {
            let k = |i: usize| _mm256_loadu_si256(KEYS.as_ptr().add(i).cast());
            let mix = |s, v, k| { let x = _mm256_xor_si256(v, k); _mm256_add_epi64(_mm256_add_epi64(s, _mm256_shuffle_epi32(v, 0x4e)), _mm256_mul_epu32(x, _mm256_srli_epi64(x, 32))) };
            let stir = |s, k| {
                let s = _mm256_xor_si256(_mm256_xor_si256(s, _mm256_srli_epi64(s, 47)), k); let m = _mm256_set1_epi64x(0x9e3779b1);
                _mm256_add_epi64(_mm256_mul_epu32(s, m), _mm256_slli_epi64(_mm256_mul_epu32(_mm256_srli_epi64(s, 32), m), 32))
            };
            let seed = _mm256_set1_epi64x(h as i64); let mut a = _mm256_add_epi64(k(24), seed); let mut b = _mm256_xor_si256(k(28), seed); let mut n = 0;
            while p.len() >= 64 {
                a = mix(a, _mm256_loadu_si256(p.as_ptr().cast()), k(n)); b = mix(b, _mm256_loadu_si256(p.as_ptr().add(32).cast()), k(n + 4));
                n += 1; if n == 16 { n = 0; a = stir(a, k(20)); b = stir(b, k(24)); }
                p = &p[64..];
            }
            let mut l = [0u64; 8]; _mm256_storeu_si256(l.as_mut_ptr().cast(), stir(a, k(16))); _mm256_storeu_si256(l.as_mut_ptr().add(4).cast(), stir(b, k(12)));
            h = hash_bytes(bytes_of(&l), h);
        }
    }
    hash_bytes(p, h)
}
/// The same, two lanes at a time, for the program made for Macs: Rosetta's wide instructions are not relied on.
#[cfg(not(target_feature = "avx2"))]
fn hash_wide_plain(data: &[u8], mut h: u64) -> u64 {
    let mut p = data;
    if p.len() >= 64 {
        unsafe {
            type V = [__m128i; 4]; let k = |i: usize| -> V { std::array::from_fn(|j| _mm_loadu_si128(KEYS.as_ptr().add(i + j * 2).cast())) };
            let mix = |s: V, v: V, k: V| -> V { std::array::from_fn(|j| { let x = _mm_xor_si128(v[j], k[j]); _mm_add_epi64(_mm_add_epi64(s[j], _mm_shuffle_epi32(v[j], 0x4e)), _mm_mul_epu32(x, _mm_srli_epi64(x, 32))) }) };
            let m = _mm_set1_epi64x(0x9e3779b1); let stir = |s: V, k: V| -> V { std::array::from_fn(|j| { let s = _mm_xor_si128(_mm_xor_si128(s[j], _mm_srli_epi64(s[j], 47)), k[j]); _mm_add_epi64(_mm_mul_epu32(s, m), _mm_slli_epi64(_mm_mul_epu32(_mm_srli_epi64(s, 32), m), 32)) }) };
            let seed = _mm_set1_epi64x(h as i64); let s = k(24); let mut a: V = [_mm_add_epi64(s[0], seed), _mm_add_epi64(s[1], seed), _mm_xor_si128(s[2], seed), _mm_xor_si128(s[3], seed)]; let mut n = 0;
            while p.len() >= 64 { a = mix(a, std::array::from_fn(|j| _mm_loadu_si128(p.as_ptr().add(j * 16).cast())), k(n)); n += 1; if n == 16 { n = 0; a = stir(a, k(20)); } p = &p[64..]; }
            let (x, y) = (k(16), k(12)); let l: [u64; 8] = std::mem::transmute(stir(a, [x[0], x[1], y[0], y[1]])); h = hash_bytes(bytes_of(&l), h);
        }
    }
    hash_bytes(p, h)
}
#[cfg(not(target_feature = "avx2"))]
pub fn hash_wide(data: &[u8], h: u64) -> u64 { hash_wide_plain(data, h) }
/// Tables indexed by fingerprints, which need no further mixing worth its cost.
#[derive(Default, Clone, Copy)]
pub struct Plain64(u64);
impl std::hash::Hasher for Plain64 {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) { self.0 = hash_bytes(b, self.0); }
    fn write_u64(&mut self, v: u64) { let h = (v ^ self.0).wrapping_mul(K1); self.0 = h ^ h >> 32; }
    fn write_u32(&mut self, v: u32) { self.write_u64(v as u64); }
}
pub type Map64<V> = std::collections::HashMap<u64, V, std::hash::BuildHasherDefault<Plain64>>;
