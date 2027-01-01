//! The discrete Fourier transform, for sizes that are powers of two.
use std::ops::{Add, Mul, Sub};
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Complex { pub re: f32, pub im: f32 }
pub const fn complex(re: f32, im: f32) -> Complex { Complex { re, im } }
/// The point of the unit circle at this angle, in turns.
pub fn turn(t: f64) -> Complex { let (s, c) = (t * std::f64::consts::TAU).sin_cos(); complex(c as f32, s as f32) }
impl Add for Complex { type Output = Self; #[inline] fn add(self, o: Self) -> Self { complex(self.re + o.re, self.im + o.im) } }
impl Sub for Complex { type Output = Self; #[inline] fn sub(self, o: Self) -> Self { complex(self.re - o.re, self.im - o.im) } }
impl Mul for Complex { type Output = Self; #[inline] fn mul(self, o: Self) -> Self { complex(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re) } }
impl Complex { pub fn conj(self) -> Self { complex(self.re, -self.im) } pub fn times(self, k: f32) -> Self { complex(self.re * k, self.im * k) } }
pub struct Fourier { turns: Vec<Complex>, order: Vec<u32> }
impl Fourier {
    pub fn new(n: usize) -> Fourier { assert!(n.is_power_of_two() && n > 1); let bits = n.trailing_zeros(); Fourier { turns: (0..n / 2).map(|i| turn(-(i as f64) / n as f64)).collect(), order: (0..n as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect() } }
    /// In place, without scaling. The inverse is `conj`, this, `conj`, divided by the size.
    pub fn run(&self, x: &mut [Complex]) {
        let n = self.order.len(); assert_eq!(x.len(), n); for i in 0..n { let j = self.order[i] as usize; if i < j { x.swap(i, j); } }
        let mut half = 1; while half < n { let step = n / 2 / half; for part in x.chunks_exact_mut(half * 2) { let (a, b) = part.split_at_mut(half); for i in 0..half { let t = b[i] * self.turns[i * step]; (a[i], b[i]) = (a[i] + t, a[i] - t); } } half *= 2; }
    }
}
