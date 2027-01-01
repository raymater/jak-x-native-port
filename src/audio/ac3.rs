//! Dolby Digital (AC-3, ATSC A/52), the encoder: five channels and the low effects one, 48 kHz, 640 kbit/s, the most an amplifier takes.
//! A frame holds six blocks of 256 lines per channel. Each line is a power of two (the exponent) times a fraction, written with as many bits as
//! the ear needs there: encoder and decoder work that out from the exponents by the same rules, in whole numbers.
use super::fourier::{Complex, Fourier, turn};
use super::matrix::Six;
pub const SAMPLES: usize = 1536;                  // per channel and frame
pub const BYTES: usize = 2560;
const BLOCKS: usize = 6;
const LINES: usize = 256;
const WIDTH: usize = 48;                          // code of the last line kept...
const END: usize = (WIDTH + 12) * 3 + 37;         // ...which is at 20.3 kHz
const LOW_END: usize = 7;                         // of the low effects
fn end(channel: usize) -> usize { if channel == 5 { LOW_END } else { END } }
/// First line of each of the 50 bands of hearing.
const fn bands() -> [usize; 51] { let mut b = [0; 51]; let mut i = 0; while i < 50 { b[i + 1] = b[i] + if i < 28 { 1 } else if i < 35 { 3 } else if i < 41 { 6 } else if i < 45 { 12 } else { 24 }; i += 1; } b }
const BAND: [usize; 51] = bands();
/// Faintest level heard in each band, at 48 kHz.
const QUIET: [i32; 50] = [0x4d0, 0x4d0, 0x440, 0x400, 0x3e0, 0x3c0, 0x3b0, 0x3b0, 0x3a0, 0x3a0, 0x3a0, 0x3a0, 0x3a0, 0x390, 0x390, 0x390, 0x380, 0x380, 0x370, 0x370, 0x360, 0x360, 0x350, 0x350, 0x340, 0x340, 0x330, 0x320, 0x310, 0x300, 0x2f0, 0x2f0, 0x2f0, 0x2f0, 0x300, 0x310, 0x340, 0x390, 0x3e0, 0x420, 0x460, 0x490, 0x4a0, 0x460, 0x440, 0x440, 0x520, 0x800, 0x840, 0x840];
/// What to add to the greater of two levels to have their sum, by half their difference.
const ADD: [u8; 256] = {
    let runs: [(u8, u8); 65] = [(64, 1), (63, 1), (62, 1), (61, 1), (60, 1), (59, 1), (58, 1), (57, 1), (56, 1), (55, 1), (54, 1), (53, 1), (52, 2), (51, 1), (50, 1), (49, 1), (48, 1), (47, 2), (46, 1), (45, 1), (44, 2), (43, 1), (42, 1), (41, 2), (40, 1), (39, 1), (38, 2), (37, 1), (36, 2), (35, 2), (34, 1), (33, 2), (32, 2), (31, 1), (30, 2), (29, 2), (28, 2), (27, 2), (26, 2), (25, 2), (24, 2), (23, 2), (22, 2), (21, 3), (20, 2), (19, 3), (18, 3), (17, 3), (16, 3), (15, 3), (14, 3), (13, 4), (12, 4), (11, 4), (10, 5), (9, 5), (8, 6), (7, 6), (6, 8), (5, 8), (4, 11), (3, 14), (2, 19), (1, 32), (0, 46)];
    let mut t = [0; 256]; let (mut i, mut at) = (0, 0); while i < 65 { let mut n = 0; while n < runs[i].1 && at < 256 { t[at] = runs[i].0; at += 1; n += 1; } i += 1; } t
};
/// Fineness given to a line by how far it rises above what is masked.
const FINENESS: [u8; 64] = [0, 1, 1, 1, 1, 1, 2, 2, 3, 3, 3, 4, 4, 5, 5, 6, 6, 6, 6, 7, 7, 7, 7, 8, 8, 8, 8, 9, 9, 9, 9, 10, 10, 10, 10, 11, 11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 13, 14, 14, 14, 14, 14, 14, 14, 14, 15, 15, 15, 15, 15, 15, 15, 15, 15];
/// Bits of a line by itself; those of fineness 1, 2 and 4 go by three, three and two.
const BITS: [u32; 16] = [0, 0, 0, 3, 0, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16];
// The masking curve: codes written in the frame, then their values.
const SHAPE: [(u32, u32); 5] = [(2, 2), (1, 2), (1, 2), (2, 2), (7, 3)]; // slow decay, fast decay, slow gain, level of the knee, floor
const SLOW_DECAY: i32 = 0x13; const FAST_DECAY: i32 = 0x53; const SLOW_GAIN: i32 = 0x4d8; const KNEE: i32 = 0x900; const FLOOR: i32 = -2048;
const GAIN_CODE: u32 = 4; const FAST_GAIN: i32 = 128 * (GAIN_CODE as i32 + 1);
struct Bits { data: Vec<u8>, at: usize }
impl Bits { fn put(&mut self, v: u32, n: u32) { for i in (0..n).rev() { if v >> i & 1 != 0 { self.data[self.at / 8] |= 128 >> (self.at % 8); } self.at += 1; } } }
/// Exponents of one channel for a run of blocks. code: 1, 2 or 3 for lines by one, two or four.
#[derive(Clone)]
struct Run { from: usize, code: u32, values: [u8; LINES], groups: Vec<u32>, masks: [i32; 50] }
pub struct Encoder { fourier: Fourier, window: Vec<f32>, twist: Vec<Complex>, tilt: Vec<Complex>, last: [Vec<f32>; 6], work: Vec<Complex>, fine: i32 }
/// The window of the format: a Kaiser-Bessel derived one, of parameter 5.
fn window() -> Vec<f32> {
    let bessel = |x: f64| { let (mut sum, mut term) = (1.0, 1.0); for i in 1..60 { term *= (x / 2.0 / i as f64).powi(2); sum += term; } sum };
    let k: Vec<f64> = (0..=LINES).map(|i| { let r = 2.0 * i as f64 / LINES as f64 - 1.0; bessel(std::f64::consts::PI * 5.0 * (1.0 - r * r).max(0.0).sqrt()) }).collect(); let all: f64 = k.iter().sum(); let mut so_far = 0.0;
    let half: Vec<f32> = k[..LINES].iter().map(|v| { so_far += v; (so_far / all).sqrt() as f32 }).collect(); half.iter().chain(half.iter().rev()).copied().collect()
}
fn exponent(v: f32) -> u8 { let n = (v.abs() * 16777216.0) as u32; if n == 0 { 24 } else { (n.leading_zeros() as i32 - 8).clamp(0, 24) as u8 } }
impl Run {
    /// The loudest of the blocks decides; neighbours may only differ by two steps.
    fn new(blocks: &[[f32; LINES]], from: usize, end: usize) -> Run {
        let code = match blocks.len() { 1 => 3, 2 | 3 => 2, _ => 1 }; let by = 1usize << (code - 1); let count = if end == LOW_END { 2 } else { (end - 1 + 3 * (by - 1)) / (3 * by) }; let code = if end == LOW_END { 1 } else { code }; let by = if end == LOW_END { 1 } else { by };
        let least = |i: usize| if i < end { blocks.iter().map(|b| exponent(b[i])).min().unwrap() } else { 24 };
        let mut v = vec![least(0).min(15)]; for g in 0..count * 3 { v.push((0..by).map(|j| least(1 + g * by + j)).min().unwrap()); }
        for i in 1..v.len() { v[i] = v[i].min(v[i - 1] + 2); } for i in (1..v.len()).rev() { v[i - 1] = v[i - 1].min(v[i] + 2); }
        let mut groups = vec![v[0] as u32]; for g in 0..count { let d = |i: usize| (v[g * 3 + i + 1] as i32 - v[g * 3 + i] as i32 + 2) as u32; groups.push(d(0) * 25 + d(1) * 5 + d(2)); }
        let mut values = [24; LINES]; values[0] = v[0]; for i in 1..end { values[i] = v[1 + (i - 1) / by]; } let masks = masks(&values, end); Run { from, code, values, groups, masks }
    }
    /// Fineness of each line, for this much finer than the masking asks.
    fn fineness(&self, end: usize, fine: i32) -> [u8; LINES] {
        let mut f = [0; LINES]; let offset = (fine - 15 * 16) * 4;
        for b in 0..50 { if BAND[b] >= end { break; } let mask = ((self.masks[b] - offset - FLOOR).max(0) & 0x1fe0) + FLOOR; for i in BAND[b]..BAND[b + 1].min(end) { f[i] = FINENESS[((level(self.values[i]) - mask) >> 5).clamp(0, 63) as usize]; } } f
    }
}
fn level(e: u8) -> i32 { 3072 - e as i32 * 128 }
fn masks(values: &[u8; LINES], end: usize) -> [i32; 50] {
    let mut p = [0i32; 51]; let mut n = 0; while n < 50 && BAND[n] < end { p[n] = level(values[BAND[n]]); for i in BAND[n] + 1..BAND[n + 1].min(end) { let v = level(values[i]); p[n] = p[n].max(v) + ADD[((p[n] - v).abs() >> 1).min(255) as usize] as i32; } n += 1; }
    let bass = |a: i32, b: usize| if b < 7 { if p[b] + 256 == p[b + 1] { 384 } else if p[b] > p[b + 1] { (a - 64).max(0) } else { a } } else if b < 20 { if p[b] + 256 == p[b + 1] { 320 } else if p[b] > p[b + 1] { (a - 64).max(0) } else { a } } else { (a - 128).max(0) };
    let last = |b: usize| n == 7 && b == 6; // of the low effects: nothing follows it
    let mut heard = [0i32; 50]; let mut a = 0; for b in 0..2 { a = bass(a, b); heard[b] = p[b] - FAST_GAIN - a; } let (mut fast, mut slow, mut from) = (0, 0, 7);
    for b in 2..7 { if !last(b) { a = bass(a, b); } fast = p[b] - FAST_GAIN; slow = p[b] - SLOW_GAIN; heard[b] = fast - a; if !last(b) && p[b] <= p[b + 1] { from = b + 1; break; } }
    for b in from..n { if b < 22 { if !last(b) { a = bass(a, b); } } else { a = 0; } fast = (fast - FAST_DECAY).max(p[b] - FAST_GAIN); slow = (slow - SLOW_DECAY).max(p[b] - SLOW_GAIN); heard[b] = (fast - a).max(slow); }
    std::array::from_fn(|b| { let mut h = heard[b]; if b < n && p[b] < KNEE { h += (KNEE - p[b]) >> 2; } h.max(QUIET[b]) })
}
/// Bits taken by the lines of one block, all channels together.
fn weight(f: &[&[u8; LINES]]) -> usize { let mut n = [0usize; 16]; for (c, f) in f.iter().enumerate() { for v in &f[..end(c)] { n[*v as usize] += 1; } } n[1].div_ceil(3) * 5 + n[2].div_ceil(3) * 7 + n[4].div_ceil(2) * 7 + (3..16).map(|i| n[i] * BITS[i] as usize).sum::<usize>() }
/// CRC of the format: x^16 + x^15 + x^2 + 1.
fn check(d: &[u8]) -> u16 { d.iter().fold(0u16, |mut s, b| { s ^= (*b as u16) << 8; for _ in 0..8 { s = s << 1 ^ if s & 0x8000 != 0 { 0x8005 } else { 0 }; } s }) }
/// The two bytes to put before `d` for the check of all to give zero.
fn check_before(d: &[u8]) -> u16 {
    let mut s = check(d); s = { let back = |s: u16| if s & 1 != 0 { (s ^ 0x8005) >> 1 | 0x8000 } else { s >> 1 }; for _ in 0..d.len() * 8 + 16 { s = back(s); } s }; s // taken back over as many bits
}
impl Default for Encoder {
    fn default() -> Self { let n = LINES * 2; Encoder { fourier: Fourier::new(n), window: window(), twist: (0..n).map(|i| turn(-(i as f64) / (2 * n) as f64)).collect(), tilt: (0..LINES).map(|k| { let t = turn(-((2 * k + 1) as f64) / (4 * n) as f64 - (2 * k + 1) as f64 / 8.0); t.times(-2.0 / n as f32) }).collect(), last: std::array::from_fn(|_| vec![0.0; LINES]), work: vec![], fine: 400 } }
}
impl Encoder {
    /// The spectrum of the last 256 samples and of these.
    fn lines(&mut self, channel: usize, new: &[f32]) -> [f32; LINES] {
        let x = self.last[channel].iter().chain(new).zip(&self.window).zip(&self.twist).map(|((s, w), t)| t.times(s * w)); self.work.clear(); self.work.extend(x); self.last[channel].copy_from_slice(new);
        self.fourier.run(&mut self.work); std::array::from_fn(|k| (self.work[k] * self.tilt[k]).re.clamp(-0.999999, 0.999999))
    }
    pub fn frame(&mut self, sound: &[Six]) -> Vec<u8> {
        assert_eq!(sound.len(), SAMPLES);
        let lines: Vec<Vec<[f32; LINES]>> = (0..6).map(|c| (0..BLOCKS).map(|b| { let new: Vec<f32> = sound[b * LINES..][..LINES].iter().map(|s| s[c]).collect(); self.lines(c, &new) }).collect()).collect();
        // new exponents whenever a channel's spectrum changes enough
        let runs: Vec<Vec<Run>> = lines.iter().enumerate().map(|(c, l)| {
            let e: Vec<Vec<i32>> = l.iter().map(|b| b[..end(c)].iter().map(|v| exponent(*v) as i32).collect()).collect(); let mut from = vec![0]; if c < 5 { for b in 1..BLOCKS { let a = &e[*from.last().unwrap()]; let apart: i32 = a.iter().zip(&e[b]).map(|(a, b)| (a - b).abs()).sum(); if apart > 2 * END as i32 { from.push(b); } } } from.push(BLOCKS);
            from.windows(2).map(|w| Run::new(&l[w[0]..w[1]], w[0], end(c))).collect()
        }).collect();
        let of = |c: usize, b: usize| runs[c].iter().rposition(|r| r.from <= b).unwrap(); let starts = |c: usize, b: usize| runs[c].iter().find(|r| r.from == b);
        let side: usize = 40 + 29 + 18 + (0..BLOCKS).map(|b| 5 + 5 + 1 + 1 + (b == 0) as usize + 10 + 1 + 4 + if b == 0 { 11 + 6 + 42 } else { 0 } + (0..6).filter_map(|c| starts(c, b).map(|r| r.groups.len() * 7 - 3 + if c < 5 { 8 } else { 0 })).sum::<usize>()).sum::<usize>();
        let room = BYTES * 8 - side; let all = |fine: i32| -> Vec<Vec<[u8; LINES]>> { runs.iter().enumerate().map(|(c, r)| r.iter().map(|r| r.fineness(end(c), fine)).collect()).collect() };
        let fits = |f: &Vec<Vec<[u8; LINES]>>| (0..BLOCKS).map(|b| { let l: [&[u8; LINES]; 6] = std::array::from_fn(|c| &f[c][of(c, b)]); weight(&l) }).sum::<usize>() <= room;
        // the finest that fits, looked for from the last frame's
        let (mut lo, mut hi, mut step) = (0, 1024, 8); let mut at = self.fine; let mut best = None; while hi - lo > 1 { let f = all(at); if fits(&f) { lo = at; best = Some(f); at = (at + step).min((lo + hi) / 2).max(lo + 1); } else { hi = at; at = (at - step).max((lo + hi) / 2).min(hi - 1); } step *= 2; } let f = best.unwrap_or_else(|| all(0)); self.fine = lo.max(1);
        let mut o = Bits { data: vec![0; BYTES], at: 0 }; o.put(0x0b77, 16); o.put(0, 16); o.put(36, 8); // 48 kHz, 640 kbit/s
        for (v, n) in [(8, 5), (0, 3), (7, 3), (0, 2), (0, 2), (1, 1), (31, 5), (0, 3), (0, 1), (1, 1), (0, 3)] { o.put(v, n); } // version; complete; three in front and two behind; how to fold them into two; low effects; at full level, nothing compressed
        for b in 0..BLOCKS {
            o.put(0, 5); o.put(0x1f, 5); o.put(0, 1); if b == 0 { o.put(2, 2); } else { o.put(0, 1); } // long blocks, noise for the lines left out, no coupling
            for c in 0..5 { o.put(starts(c, b).map_or(0, |r| r.code), 2); } o.put(starts(5, b).is_some() as u32, 1); for c in 0..5 { if starts(c, b).is_some() { o.put(WIDTH as u32, 6); } }
            for c in 0..6 { if let Some(r) = starts(c, b) { o.put(r.groups[0], 4); for g in &r.groups[1..] { o.put(*g, 7); } if c < 5 { o.put(0, 2); } } }
            if b == 0 { o.put(1, 1); for (v, n) in SHAPE { o.put(v, n); } o.put(1, 1); o.put(lo as u32 >> 4, 6); for _ in 0..6 { o.put(lo as u32 & 15, 4); o.put(GAIN_CODE, 3); } } else { o.put(0, 2); } o.put(0, 2);
            let l: [&[u8; LINES]; 6] = std::array::from_fn(|c| &f[c][of(c, b)]); let mut sets: [Vec<u32>; 3] = Default::default(); let mut items: Vec<(u32, u32)> = vec![]; let mut places: [Vec<usize>; 3] = Default::default();
            for c in 0..6 { let r = &runs[c][of(c, b)]; for i in 0..end(c) {
                let v = lines[c][b][i] * (1u32 << r.values[i]) as f32; let even = |n: i32| ((v * n as f32 + (n - 1) as f32) / 2.0).round().clamp(0.0, (n - 1) as f32) as u32;
                match l[c][i] { 0 => {} 3 => items.push((even(7), 3)), 5 => items.push((even(15), 4)),
                    q @ (1 | 2 | 4) => { let (s, n) = match q { 1 => (0, 3), 2 => (1, 5), _ => (2, 11) }; let by = if s == 2 { 2 } else { 3 }; if sets[s].len() % by == 0 { places[s].push(items.len()); items.push((0, [5, 7, 7][s])); } sets[s].push(even(n)); }
                    q => { let n = BITS[q as usize]; let h = (1i32 << (n - 1)) as f32; items.push(((v * h).round().clamp(-h, h - 1.0) as i32 as u32 & ((1 << n) - 1), n)); } }
            } }
            for (s, n, by) in [(0, 3, 3), (1, 5, 3), (2, 11, 2)] { for (g, place) in sets[s].chunks(by).zip(&places[s]) { items[*place].0 = (0..by).fold(0, |a, i| a * n + g.get(i).copied().unwrap_or(n / 2)); } } // the first line of a group carries it
            for (v, n) in items { o.put(v, n); }
        }
        debug_assert_eq!(o.at + 18, side + (0..BLOCKS).map(|b| weight(&std::array::from_fn::<_, 6, _>(|c| &f[c][of(c, b)]))).sum::<usize>()); assert!(o.at <= BYTES * 8 - 18, "the frame overflows"); let mut d = o.data; let first = BYTES / 8 * 5; let c = check_before(&d[4..first]); d[2..4].copy_from_slice(&c.to_be_bytes());
        let mut c = check(&d[first..BYTES - 2]); if c == 0x0b77 { d[BYTES - 3] ^= 1; c = check(&d[first..BYTES - 2]); } d[BYTES - 2..].copy_from_slice(&c.to_be_bytes()); d // never the mark that starts a frame
    }
}
/// A frame dressed as two channels of 16 bits, as digital links carry it (IEC 61937).
pub fn dressed(frame: &[u8]) -> Vec<i16> { let mut v = vec![0xf872u16 as i16, 0x4e1f, 1, (frame.len() * 8) as i16]; v.extend(frame.as_chunks::<2>().0.iter().map(|b| i16::from_be_bytes(*b))); v.resize(SAMPLES * 2, 0); v }
