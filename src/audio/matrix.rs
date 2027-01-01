//! Dolby Pro Logic II, the listener's half: finds in two channels the five that the game's sound driver folded into them.
//! The driver turns a sound around the player by its share in each channel: left alone, both alike (in front), right alone, both but opposed
//! (behind). Here the sound is cut into bands, and in each band the shares say where the main sound of that instant comes from: it goes to the
//! two loudspeakers on either side of that direction, and what is left, without any direction, around the listener. The power stays the same.
//! As in Dolby's decoder there is no low effects channel to find: the amplifier sends the bass of the five to the subwoofer.
use super::fourier::{Complex, Fourier, complex};
/// Left, centre, right, left surround, right surround, low effects: the order of Dolby Digital.
pub type Six = [f32; 6];
const SIZE: usize = 1024;
/// Samples handled at a time; what comes out is `SIZE - HOP` samples late.
pub const HOP: usize = SIZE / 4;
/// The two channels alike make one that is 3 dB louder: room for it.
pub const ROOM: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// Where the encoder puts the left surround, in degrees from the left towards the opposed right (shares 0.872 and -0.490); the right one is its mirror.
const SURROUND: f32 = 29.33;
/// First line of each band: narrow in the bass, about a third of an octave above.
const BANDS: [usize; 28] = [0, 2, 3, 4, 5, 6, 8, 10, 12, 15, 18, 22, 27, 33, 40, 49, 60, 73, 89, 109, 133, 163, 200, 245, 300, 368, 452, SIZE / 2 + 1];
const COUNT: usize = BANDS.len() - 1;
/// What each of the five receives of the left and of the right channel.
type Shares = [[f32; 2]; 5];
/// Sound without a direction: two thirds in front, a third behind.
const AROUND: Shares = [[0.8165, 0.0], [0.0, 0.0], [0.0, 0.8165], [0.5774, 0.0], [0.0, -0.5774]];
/// `ll`, `rr`: power of each channel; `lr`: what they have in common, negative when opposed.
fn shares([ll, rr, lr]: [f32; 3]) -> Shares {
    let all = ll + rr; if all < 1e-12 { return AROUND; } let clear = ((ll - rr).hypot(2.0 * lr) / all).min(1.0); // 1: a single sound; 0: nothing in common
    let angle = 0.5 * (2.0 * lr).atan2(ll - rr); let (b, a) = angle.sin_cos(); let at = angle.to_degrees(); // the main sound is a * left + b * right, a >= 0
    let (one, two, part) = if at >= 45.0 { (1, 2, at / 45.0 - 1.0) } else if at >= 0.0 { (0, 1, at / 45.0) } else if at > -SURROUND { (0, 3, -at / SURROUND) } else if at > SURROUND - 90.0 { (3, 4, (-at - SURROUND) / (90.0 - 2.0 * SURROUND)) } else { (4, 2, (-at - 90.0 + SURROUND) / SURROUND) };
    let mut main = [0f32; 5]; let (s, c) = (part * std::f32::consts::FRAC_PI_2).sin_cos(); main[one] = c; main[two] = s; if at < 0.0 { main[2] = -main[2]; } // the right channel is then the opposed one
    let mut m: Shares = std::array::from_fn(|i| {
        let d = AROUND[i]; let along = d[0] * a + d[1] * b; // of the rest, only what is not the main sound
        [clear * (main[i] * a - along * a) + d[0], clear * (main[i] * b - along * b) + d[1]]
    });
    let out: f32 = m.iter().map(|[l, r]| l * l * ll + r * r * rr + 2.0 * l * r * lr).sum(); let k = (all / out.max(all * 0.25)).sqrt(); for v in m.iter_mut().flatten() { *v *= k; } m
}
pub struct Decoder { fourier: Fourier, window: Vec<f32>, last: Vec<[f32; 2]>, power: [[f32; 3]; COUNT], sum: Vec<[f32; 5]>, work: [Vec<Complex>; 4] }
impl Default for Decoder {
    fn default() -> Self {
        Decoder { fourier: Fourier::new(SIZE), window: (0..SIZE).map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / SIZE as f32).sin()).collect(), last: vec![[0.0; 2]; SIZE], power: [[0.0; 3]; COUNT], sum: vec![[0.0; 5]; SIZE], work: std::array::from_fn(|_| vec![Complex::default(); SIZE]) }
    }
}
impl Decoder {
    /// `HOP` samples in, as many out.
    pub fn run(&mut self, input: &[[f32; 2]], out: &mut Vec<Six>) {
        assert_eq!(input.len(), HOP); self.last.drain(..HOP); self.last.extend_from_slice(input); let [z, front, side, back] = &mut self.work;
        for (z, (s, w)) in z.iter_mut().zip(self.last.iter().zip(&self.window)) { *z = complex(s[0] * w, s[1] * w); } self.fourier.run(z); // both channels at once
        let two = |k: usize| { let (a, b) = (z[k], z[(SIZE - k) % SIZE].conj()); let d = a - b; [(a + b).times(0.5), complex(d.im * 0.5, -d.re * 0.5)] };
        let mut all = [AROUND; COUNT];
        for (b, m) in all.iter_mut().enumerate() {
            let mut now = [0f32; 3]; for k in BANDS[b]..BANDS[b + 1] { let [l, r] = two(k); now[0] += l.re * l.re + l.im * l.im; now[1] += r.re * r.re + r.im * r.im; now[2] += l.re * r.re + l.im * r.im; }
            let p = &mut self.power[b]; for i in 0..3 { p[i] += (now[i] - p[i]) * 0.2; } *m = shares(*p); // over some 25 ms: a direction does not flicker
        }
        let mut b = 0;
        for k in 0..=SIZE / 2 {
            while BANDS[b + 1] <= k { b += 1; } let middle = |b: usize| (BANDS[b] + BANDS[b + 1] - 1) as f32 / 2.0; let near = if k as f32 >= middle(b) { (b + 1).min(COUNT - 1) } else { b.saturating_sub(1) }; // from one band's middle to the next one's
            let t = if near == b { 0.0 } else { (k as f32 - middle(b)) / (middle(near) - middle(b)) }; let [l, r] = two(k);
            let v: [Complex; 5] = std::array::from_fn(|i| { let s: [f32; 2] = std::array::from_fn(|j| all[b][i][j] + (all[near][i][j] - all[b][i][j]) * t); l.times(s[0]) + r.times(s[1]) });
            let quarter = |v: Complex| if k == 0 || k == SIZE / 2 { Complex::default() } else { complex(-v.im, v.re) }; // the surrounds are a quarter turn off: neither with nor against the front ones
            let pack = |x: &mut [Complex], a: Complex, b: Complex| { x[k] = complex(a.re - b.im, a.im + b.re); let (a, b) = (a.conj(), b.conj()); x[(SIZE - k) % SIZE] = complex(a.re - b.im, a.im + b.re); };
            pack(front, v[0], v[2]); pack(side, quarter(v[3]), quarter(v[4])); pack(back, v[1], Complex::default());
        }
        let k = ROOM * 0.5 / SIZE as f32; // the windows overlap four times and add up to two
        for x in [&mut *front, side, back] { for v in x.iter_mut() { *v = v.conj(); } self.fourier.run(x); }
        for i in 0..SIZE { let w = self.window[i] * k; let s = &mut self.sum[i]; s[0] += front[i].re * w; s[2] -= front[i].im * w; s[3] += side[i].re * w; s[4] -= side[i].im * w; s[1] += back[i].re * w; }
        out.extend(self.sum.drain(..HOP).map(|[l, c, r, ls, rs]| [l, c, r, ls, rs, 0.0])); self.sum.resize(SIZE, [0.0; 5]);
    }
}
