//! The sound a DualShock 4 takes by radio: SBC, the plain coding of Bluetooth. Only the one shape it wants: 32 kHz, 16 blocks, two channels of their own,
//! loudness, 8 bands, 25 bits a block. Both channels carry the same sound here.
const BANDS: usize = 8;
const BLOCKS: usize = 16;
const POOL: i32 = 25;
/// How many samples make a frame, and how many bytes it takes.
pub const SAMPLES: usize = BANDS * BLOCKS;
pub const FRAME: usize = 112;
/// The first half of the filter and its middle; the rest is the same backwards.
const HALF: [f64; 41] = [0.0, 1.56575398e-04, 3.43256425e-04, 5.54620202e-04, 8.23919506e-04, 1.13992507e-03, 1.47640169e-03, 1.78371725e-03, 2.01182542e-03, 2.10371989e-03, 1.99454554e-03, 1.61656283e-03, 9.02154502e-04, -1.78805361e-04, -1.64973098e-03, -3.49717454e-03, 5.65949473e-03, 8.02941163e-03, 1.04584443e-02, 1.27472335e-02, 1.46525263e-02, 1.59045603e-02, 1.62208471e-02, 1.53184106e-02, 1.29371806e-02, 8.85757540e-03, 2.92408442e-03, -4.91578024e-03, -1.46404076e-02, -2.61098752e-02, -3.90751381e-02, -5.31873032e-02, 6.79989431e-02, 8.29847578e-02, 9.75753918e-02, 1.11196689e-01, 1.23264548e-01, 1.33264415e-01, 1.40753505e-01, 1.45389847e-01, 1.46955068e-01];
/// How much less each band matters to the ear, at 32 kHz.
const OFFSET: [i32; BANDS] = [-3, 0, 0, 0, 0, 0, 1, 2];
pub struct Coder { window: [f32; 80], turn: [[f32; 16]; BANDS], past: [f32; 80] }
impl Default for Coder { fn default() -> Self { Self::new() } }
impl Coder {
    pub fn new() -> Coder {
        let window = std::array::from_fn(|i| { let j = if i <= 40 { i } else { 80 - i }; let v = HALF[j]; (if i > 40 && j / 16 != i / 16 && (i / 16 + j / 16) % 2 == 1 { -v } else { v }) as f32 });
        let turn = std::array::from_fn(|b| std::array::from_fn(|k| ((b as f64 + 0.5) * (k as f64 - 4.0) * std::f64::consts::PI / BANDS as f64).cos() as f32)); Coder { window, turn, past: [0.0; 80] }
    }
    /// The bands of the next eight samples.
    fn split(&mut self, s: &[f32]) -> [f32; BANDS] {
        self.past.copy_within(..80 - BANDS, BANDS); for (p, v) in self.past[..BANDS].iter_mut().zip(s.iter().rev()) { *p = *v; }
        let y: [f32; 16] = std::array::from_fn(|k| (0..5).map(|j| self.past[k + j * 16] * self.window[k + j * 16]).sum()); std::array::from_fn(|b| (0..16).map(|k| self.turn[b][k] * y[k]).sum())
    }
    /// `s`: `SAMPLES` samples, from -1 to 1.
    pub fn frame(&mut self, s: &[f32]) -> [u8; FRAME] {
        let mut b = [[0f32; BANDS]; BLOCKS]; for (b, s) in b.iter_mut().zip(s.chunks_exact(BANDS)) { *b = self.split(s).map(|v| v * 32767.0); }
        let scale: [i32; BANDS] = std::array::from_fn(|k| { let most = b.iter().map(|b| b[k].abs()).fold(0.0, f32::max); (0..15).find(|f| most < (2u32 << f) as f32).unwrap_or(15) }); let bits = share(&scale);
        let mut o = Bits::default(); o.put(0x9c, 8); o.put(0x75, 8); o.put(POOL as u32, 8); o.put(0, 8); for _ in 0..2 { for f in scale { o.put(f as u32, 4); } }
        o.bytes[3] = o.bytes[1..3].iter().chain(&o.bytes[4..12]).fold(0x0f, |c, v| (0..8).fold(c ^ v, |c, _| if c & 0x80 != 0 { c << 1 ^ 0x1d } else { c << 1 }));
        for b in &b { for _ in 0..2 { for k in 0..BANDS { if bits[k] > 0 { let steps = ((1u32 << bits[k]) - 1) as f32; o.put((((b[k] / (2u32 << scale[k]) as f32 + 1.0) * steps / 2.0) as u32).min(steps as u32), bits[k] as u32); } } } } o.bytes
    }
}
/// How many bits each band gets: those that need them most first.
fn share(scale: &[i32; BANDS]) -> [i32; BANDS] {
    let need: [i32; BANDS] = std::array::from_fn(|k| if scale[k] == 0 { -5 } else { let l = scale[k] - OFFSET[k]; if l > 0 { l / 2 } else { l } });
    let (mut count, mut slice, mut level) = (0, 0, need.iter().max().unwrap() + 1); loop { level -= 1; count += slice; slice = need.iter().map(|n| if *n > level + 1 && *n < level + 16 { 1 } else if *n == level + 1 { 2 } else { 0 }).sum(); if count + slice >= POOL { break; } }
    if count + slice == POOL { count += slice; level -= 1; } let mut bits = need.map(|n| if n < level + 2 { 0 } else { (n - level).min(16) });
    for k in 0..BANDS { if count >= POOL { break; } if (2..16).contains(&bits[k]) { bits[k] += 1; count += 1; } else if need[k] == level + 1 && POOL > count + 1 { bits[k] = 2; count += 2; } }
    for b in &mut bits { if count >= POOL { break; } if *b < 16 { *b += 1; count += 1; } } bits
}
struct Bits { bytes: [u8; FRAME], at: usize }
impl Default for Bits { fn default() -> Self { Bits { bytes: [0; FRAME], at: 0 } } }
impl Bits { fn put(&mut self, v: u32, n: u32) { for i in (0..n).rev() { self.bytes[self.at / 8] |= ((v >> i & 1) as u8) << (7 - self.at % 8); self.at += 1; } } }
