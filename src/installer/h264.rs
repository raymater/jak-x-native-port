//! Decodes H.264 with the processor alone, for a video made for it: one slice per picture, each picture referring only to the one before,
//! variable-length codes, 4x4 transforms (what the standard calls "constrained baseline"). Written from the standard (ITU-T H.264); its pictures
//! are the same, point for point, as those of other decoders.
/// The bits of one unit, whose escape bytes have been taken out; eight zeros follow the last byte.
struct Bits { b: Vec<u8>, at: usize, end: usize }
impl Bits {
    fn new(d: &[u8]) -> Bits { let mut b = Vec::with_capacity(d.len() + 8); let mut zeros = 0; for v in d { if zeros >= 2 && *v == 3 { zeros = 0; continue; } zeros = if *v == 0 { zeros + 1 } else { 0 }; b.push(*v); } while b.last() == Some(&0) { b.pop(); } let end = b.last().map_or(0, |v| b.len() * 8 - 1 - v.trailing_zeros() as usize); b.extend([0; 8]); Bits { b, at: 0, end } }
    /// The next 32.
    #[inline] fn peek(&self) -> u32 { let i = (self.at >> 3).min(self.b.len() - 8); let v = u64::from_be_bytes(self.b[i..i + 8].try_into().unwrap()); (v << (self.at & 7) >> 32) as u32 }
    #[inline] fn u(&mut self, n: u32) -> u32 { if n == 0 { return 0; } let v = self.peek() >> (32 - n); self.at += n as usize; v }
    #[inline] fn ue(&mut self) -> u32 { let z = self.peek().leading_zeros().min(16); self.at += z as usize; self.u(z + 1).wrapping_sub(1) }
    #[inline] fn se(&mut self) -> i32 { let v = self.ue() as i32; if v & 1 != 0 { (v + 1) / 2 } else { -v / 2 } }
    fn more(&self) -> bool { self.at < self.end }
}
type Code = (u8, u8);
/// How many coefficients there are, and how many of the last are ones: lengths and values of the codes, by [neighbours][total * 4 + ones].
const COUNT_LONG: [[u8; 68]; 3] = [
    [1, 0, 0, 0, 6, 2, 0, 0, 8, 6, 3, 0, 9, 8, 7, 5, 10, 9, 8, 6, 11, 10, 9, 7, 13, 11, 10, 8, 13, 13, 11, 9, 13, 13, 13, 10, 14, 14, 13, 11, 14, 14, 14, 13, 15, 15, 14, 14, 15, 15, 15, 14, 16, 15, 15, 15, 16, 16, 16, 15, 16, 16, 16, 16, 16, 16, 16, 16],
    [2, 0, 0, 0, 6, 2, 0, 0, 6, 5, 3, 0, 7, 6, 6, 4, 8, 6, 6, 4, 8, 7, 7, 5, 9, 8, 8, 6, 11, 9, 9, 6, 11, 11, 11, 7, 12, 11, 11, 9, 12, 12, 12, 11, 12, 12, 12, 11, 13, 13, 13, 12, 13, 13, 13, 13, 13, 14, 13, 13, 14, 14, 14, 13, 14, 14, 14, 14],
    [4, 0, 0, 0, 6, 4, 0, 0, 6, 5, 4, 0, 6, 5, 5, 4, 7, 5, 5, 4, 7, 5, 5, 4, 7, 6, 6, 4, 7, 6, 6, 4, 8, 7, 7, 5, 8, 8, 7, 6, 9, 8, 8, 7, 9, 9, 8, 8, 9, 9, 9, 8, 10, 9, 9, 9, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10]];
const COUNT_CODE: [[u8; 68]; 3] = [
    [1, 0, 0, 0, 5, 1, 0, 0, 7, 4, 1, 0, 7, 6, 5, 3, 7, 6, 5, 3, 7, 6, 5, 4, 15, 6, 5, 4, 11, 14, 5, 4, 8, 10, 13, 4, 15, 14, 9, 4, 11, 10, 13, 12, 15, 14, 9, 12, 11, 10, 13, 8, 15, 1, 9, 12, 11, 14, 13, 8, 7, 10, 9, 12, 4, 6, 5, 8],
    [3, 0, 0, 0, 11, 2, 0, 0, 7, 7, 3, 0, 7, 10, 9, 5, 7, 6, 5, 4, 4, 6, 5, 6, 7, 6, 5, 8, 15, 6, 5, 4, 11, 14, 13, 4, 15, 10, 9, 4, 11, 14, 13, 12, 8, 10, 9, 8, 15, 14, 13, 12, 11, 10, 9, 12, 7, 11, 6, 8, 9, 8, 10, 1, 7, 6, 5, 4],
    [15, 0, 0, 0, 15, 14, 0, 0, 11, 15, 13, 0, 8, 12, 14, 12, 15, 10, 11, 11, 11, 8, 9, 10, 9, 14, 13, 9, 8, 10, 9, 8, 15, 14, 13, 13, 11, 14, 10, 12, 15, 10, 13, 12, 11, 14, 9, 12, 8, 10, 13, 8, 13, 7, 9, 12, 9, 12, 11, 10, 5, 8, 7, 6, 1, 4, 3, 2]];
const FEW_LONG: [u8; 20] = [2, 0, 0, 0, 6, 1, 0, 0, 6, 6, 3, 0, 6, 7, 7, 6, 6, 8, 8, 7];
const FEW_CODE: [u8; 20] = [1, 0, 0, 0, 7, 1, 0, 0, 4, 6, 1, 0, 3, 3, 2, 5, 2, 3, 2, 0];
/// How many zeros there are before the last coefficient, by [how many coefficients - 1].
const ZEROS_LONG: [&[u8]; 15] = [&[1, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 9], &[3, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 6, 6, 6, 6], &[4, 3, 3, 3, 4, 4, 3, 3, 4, 5, 5, 6, 5, 6], &[5, 3, 4, 4, 3, 3, 3, 4, 3, 4, 5, 5, 5], &[4, 4, 4, 3, 3, 3, 3, 3, 4, 5, 4, 5], &[6, 5, 3, 3, 3, 3, 3, 3, 4, 3, 6], &[6, 5, 3, 3, 3, 2, 3, 4, 3, 6], &[6, 4, 5, 3, 2, 2, 3, 3, 6], &[6, 6, 4, 2, 2, 3, 2, 5], &[5, 5, 3, 2, 2, 2, 4], &[4, 4, 3, 3, 1, 3], &[4, 4, 2, 1, 3], &[3, 3, 1, 2], &[2, 2, 1], &[1, 1]];
const ZEROS_CODE: [&[u8]; 15] = [&[1, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 1], &[7, 6, 5, 4, 3, 5, 4, 3, 2, 3, 2, 3, 2, 1, 0], &[5, 7, 6, 5, 4, 3, 4, 3, 2, 3, 2, 1, 1, 0], &[3, 7, 5, 4, 6, 5, 4, 3, 3, 2, 2, 1, 0], &[5, 4, 3, 7, 6, 5, 4, 3, 2, 1, 1, 0], &[1, 1, 7, 6, 5, 4, 3, 2, 1, 1, 0], &[1, 1, 5, 4, 3, 3, 2, 1, 1, 0], &[1, 1, 1, 3, 3, 2, 2, 1, 0], &[1, 0, 1, 3, 2, 1, 1, 1], &[1, 0, 1, 3, 2, 1, 1], &[0, 1, 1, 2, 1, 3], &[0, 1, 1, 1, 1], &[0, 1, 1, 1], &[0, 1, 1], &[0, 1]];
const FEW_ZEROS_LONG: [&[u8]; 3] = [&[1, 2, 3, 3], &[1, 2, 2], &[1, 1]];
const FEW_ZEROS_CODE: [&[u8]; 3] = [&[1, 1, 1, 0], &[1, 1, 0], &[1, 0]];
/// How many of them are just before a coefficient, by [how many are left - 1], up to six.
const RUN_LONG: [&[u8]; 6] = [&[1, 1], &[1, 2, 2], &[2, 2, 2, 2], &[2, 2, 2, 3, 3], &[2, 2, 3, 3, 3, 3], &[2, 3, 3, 3, 3, 3, 3]];
const RUN_CODE: [&[u8]; 6] = [&[1, 0], &[1, 1, 0], &[3, 2, 1, 0], &[3, 2, 1, 1, 0], &[3, 2, 3, 2, 1, 0], &[3, 0, 1, 3, 2, 5, 4]];
/// Codes as what the next `n` bits say: (value, length).
fn table(long: &[u8], code: &[u8], n: u32) -> Vec<Code> { let mut t = vec![(0, 0); 1 << n]; for (i, (l, c)) in long.iter().zip(code).enumerate() { if *l > 0 { let k = n - *l as u32; for r in 0..1usize << k { t[(*c as usize) << k | r] = (i as u8, *l); } } } t }
struct Tables { count: [Vec<Code>; 3], few: Vec<Code>, zeros: Vec<Vec<Code>>, few_zeros: Vec<Vec<Code>>, run: Vec<Vec<Code>> }
impl Tables { fn new() -> Tables { let all = |l: &[&[u8]], c: &[&[u8]], n| l.iter().zip(c).map(|(l, c)| table(l, c, n)).collect(); Tables { count: std::array::from_fn(|i| table(&COUNT_LONG[i], &COUNT_CODE[i], 16)), few: table(&FEW_LONG, &FEW_CODE, 8), zeros: all(&ZEROS_LONG, &ZEROS_CODE, 9), few_zeros: all(&FEW_ZEROS_LONG, &FEW_ZEROS_CODE, 3), run: all(&RUN_LONG, &RUN_CODE, 3) } } }
/// Which blocks have coefficients, by [intra, inter][code].
const PATTERN: [[u8; 48]; 2] = [[47, 31, 15, 0, 23, 27, 29, 30, 7, 11, 13, 14, 39, 43, 45, 46, 16, 3, 5, 10, 12, 19, 21, 26, 28, 35, 37, 42, 44, 1, 2, 4, 8, 17, 18, 20, 24, 6, 9, 22, 25, 32, 33, 34, 36, 40, 38, 41], [0, 16, 1, 2, 4, 8, 32, 3, 5, 10, 12, 15, 47, 7, 11, 13, 14, 6, 9, 31, 35, 37, 42, 44, 33, 34, 36, 40, 39, 43, 45, 46, 17, 18, 20, 24, 19, 21, 26, 28, 23, 27, 29, 30, 22, 25, 38, 41]];
const SCAN: [u8; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
const SCALE: [[i32; 3]; 6] = [[10, 13, 16], [11, 14, 18], [13, 16, 20], [14, 18, 23], [16, 20, 25], [18, 23, 29]];
/// Where each block of a large one is, in the order they come, and the other way round.
const PLACE: [(usize, usize); 16] = [(0, 0), (1, 0), (0, 1), (1, 1), (2, 0), (3, 0), (2, 1), (3, 1), (0, 2), (1, 2), (0, 3), (1, 3), (2, 2), (3, 2), (2, 3), (3, 3)];
const RANK: [[u8; 4]; 4] = [[0, 1, 4, 5], [2, 3, 6, 7], [8, 9, 12, 13], [10, 11, 14, 15]];
fn chroma_step(q: i32) -> i32 { const T: [u8; 22] = [29, 30, 31, 32, 32, 33, 34, 34, 35, 35, 36, 36, 37, 37, 37, 38, 38, 38, 39, 39, 39, 39]; let q = q.clamp(0, 51); if q < 30 { q } else { T[q as usize - 30] as i32 } }
const ALPHA: [u8; 36] = [4, 4, 5, 6, 7, 8, 9, 10, 12, 13, 15, 17, 20, 22, 25, 28, 32, 36, 40, 45, 50, 56, 63, 71, 80, 90, 101, 113, 127, 144, 162, 182, 203, 226, 255, 255];
const BETA: [u8; 36] = [2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15, 16, 16, 17, 17, 18, 18];
const LIMIT: [[u8; 3]; 35] = [[0, 0, 1], [0, 0, 1], [0, 0, 1], [0, 0, 1], [0, 1, 1], [0, 1, 1], [1, 1, 1], [1, 1, 1], [1, 1, 1], [1, 1, 1], [1, 1, 2], [1, 1, 2], [1, 1, 2], [1, 1, 2], [1, 2, 3], [1, 2, 3], [2, 2, 3], [2, 2, 4], [2, 3, 4], [2, 3, 4], [3, 3, 5], [3, 4, 6], [3, 4, 6], [4, 5, 7], [4, 5, 8], [4, 6, 9], [5, 7, 10], [6, 8, 11], [6, 8, 13], [7, 10, 14], [8, 11, 16], [9, 12, 18], [10, 13, 20], [11, 15, 23], [13, 17, 25]];
/// So many points are kept around a picture, the same as those of its edge.
const PAD: usize = 32;
/// One of the three planes.
#[derive(Clone, Default)]
pub struct Plane { pub w: usize, pub h: usize, pub across: usize, pub p: Vec<u8> }
impl Plane {
    fn new(w: usize, h: usize) -> Plane { let across = w + PAD * 2; Plane { w, h, across, p: vec![0; across * (h + PAD * 2)] } }
    #[inline] fn at(&self, x: isize, y: isize) -> usize { ((y + PAD as isize) * self.across as isize + x + PAD as isize) as usize }
    pub fn row(&self, y: usize) -> &[u8] { let a = self.at(0, y as isize); &self.p[a..a + self.w] }
    fn widen(&mut self) {
        for y in 0..self.h { let a = self.at(0, y as isize); let (l, r) = (self.p[a], self.p[a + self.w - 1]); self.p[a - PAD..a].fill(l); self.p[a + self.w..a + self.w + PAD].fill(r); }
        let n = self.across; for y in 0..PAD { self.p.copy_within(PAD * n..PAD * n + n, y * n); self.p.copy_within((PAD + self.h - 1) * n..(PAD + self.h) * n, (PAD + self.h + y) * n); }
    }
}
pub type Picture = [Plane; 3];
#[inline] fn six(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) -> i32 { a - 5 * b + 20 * c + 20 * d - 5 * e + f }
#[inline] fn byte(v: i32) -> u8 { v.clamp(0, 255) as u8 }
#[inline] fn mean(a: u8, b: u8) -> u8 { ((a as u16 + b as u16 + 1) >> 1) as u8 }
type Patch = [[u8; 16]; 16];
/// Between two points of a row; of a column; of both.
fn along<const W: usize>(s: &[u8], at: usize, n: usize, h: usize, o: &mut Patch) { for y in 0..h { let r: &[u8] = &s[at + y * n - 2..][..W + 6]; let o = &mut o[y][..W]; for x in 0..W { o[x] = byte((six(r[x] as i32, r[x + 1] as i32, r[x + 2] as i32, r[x + 3] as i32, r[x + 4] as i32, r[x + 5] as i32) + 16) >> 5); } } }
fn down<const W: usize>(s: &[u8], at: usize, n: usize, h: usize, o: &mut Patch) { for y in 0..h { let r: [&[u8]; 6] = std::array::from_fn(|k| &s[at + (y + k) * n - 2 * n..][..W]); let o = &mut o[y][..W]; for x in 0..W { o[x] = byte((six(r[0][x] as i32, r[1][x] as i32, r[2][x] as i32, r[3][x] as i32, r[4][x] as i32, r[5][x] as i32) + 16) >> 5); } } }
fn both<const W: usize>(s: &[u8], at: usize, n: usize, h: usize, o: &mut Patch) {
    let mut t = [[0i32; 16]; 21]; for (y, t) in t[..h + 5].iter_mut().enumerate() { let r: &[u8] = &s[at + y * n - 2 * n - 2..][..W + 6]; for x in 0..W { t[x] = six(r[x] as i32, r[x + 1] as i32, r[x + 2] as i32, r[x + 3] as i32, r[x + 4] as i32, r[x + 5] as i32); } }
    for y in 0..h { for x in 0..W { o[y][x] = byte((six(t[y][x], t[y + 1][x], t[y + 2][x], t[y + 3][x], t[y + 4][x], t[y + 5][x]) + 512) >> 10); } }
}
/// A block of the picture before, moved by quarters of a point.
fn bright<const W: usize>(from: &Plane, x: isize, y: isize, (fx, fy): (usize, usize), h: usize, o: &mut Patch) {
    let (s, n, at) = (&from.p[..], from.across, from.at(x, y)); let plain = |at: usize, o: &mut Patch| for y in 0..h { o[y][..W].copy_from_slice(&s[at + y * n..][..W]); }; let mut b = [[0u8; 16]; 16];
    match (fx, fy) {
        (0, 0) => return plain(at, o), (2, 0) => return along::<W>(s, at, n, h, o), (0, 2) => return down::<W>(s, at, n, h, o), (2, 2) => return both::<W>(s, at, n, h, o),
        (_, 0) => { along::<W>(s, at, n, h, o); plain(at + fx / 2, &mut b); } (0, _) => { down::<W>(s, at, n, h, o); plain(at + fy / 2 * n, &mut b); }
        (2, _) => { both::<W>(s, at, n, h, o); along::<W>(s, at + fy / 2 * n, n, h, &mut b); } (_, 2) => { both::<W>(s, at, n, h, o); down::<W>(s, at + fx / 2, n, h, &mut b); }
        _ => { along::<W>(s, at + fy / 2 * n, n, h, o); down::<W>(s, at + fx / 2, n, h, &mut b); }
    }
    for (o, b) in o[..h].iter_mut().zip(&b) { for x in 0..W { o[x] = mean(o[x], b[x]); } }
}
fn colour(from: &Plane, x: isize, y: isize, (fx, fy): (i32, i32), w: usize, h: usize, o: &mut Patch) {
    let (n, at) = (from.across, from.at(x, y)); let (a, b, c, d) = ((8 - fx) * (8 - fy), fx * (8 - fy), (8 - fx) * fy, fx * fy);
    for y in 0..h { let (r, s) = (&from.p[at + y * n..][..w + 1], &from.p[at + y * n + n..][..w + 1]); let o = &mut o[y][..w]; for x in 0..w { o[x] = ((a * r[x] as i32 + b * r[x + 1] as i32 + c * s[x] as i32 + d * s[x + 1] as i32 + 32) >> 6) as u8; } }
}
/// Adds what a block of coefficients stands for, and clears them.
fn add(p: &mut Plane, at: usize, c: &mut [i32; 16]) {
    for i in 0..4 { let r = &mut c[i * 4..i * 4 + 4]; let (a, b, d, e) = (r[0] + r[2], r[0] - r[2], (r[1] >> 1) - r[3], r[1] + (r[3] >> 1)); r[0] = a + e; r[1] = b + d; r[2] = b - d; r[3] = a - e; }
    let n = p.across; for i in 0..4 { let (a, b, d, e) = (c[i] + c[8 + i], c[i] - c[8 + i], (c[4 + i] >> 1) - c[12 + i], c[4 + i] + (c[12 + i] >> 1)); for (y, v) in [a + e, b + d, b - d, a - e].into_iter().enumerate() { let q = &mut p.p[at + y * n + i]; *q = byte(*q as i32 + ((v + 32) >> 6)); } } *c = [0; 16];
}
/// The four points across an edge, on `n` lines, softened: `s` from one to the next across, `l` along. `k`: lines for each strength; `wide`: brightness.
fn soften(p: &mut [u8], at: usize, s: usize, l: usize, strength: [u8; 4], k: usize, wide: bool, (index, second): (i32, i32)) {
    let (ia, ib) = (index.clamp(0, 51), second.clamp(0, 51)); if ia < 16 || ib < 16 { return; } let (alpha, beta) = (ALPHA[ia as usize - 16] as i32, BETA[ib as usize - 16] as i32);
    for i in 0..4 * k {
        let b = strength[i / k]; if b == 0 { continue; } let o = at + i * l; let g = |j: isize| p[(o as isize + j * s as isize) as usize] as i32; let (p2, p1, p0, q0, q1, q2) = (if wide { g(-3) } else { 0 }, g(-2), g(-1), g(0), g(1), if wide { g(2) } else { 0 });
        if (p0 - q0).abs() >= alpha || (p1 - p0).abs() >= beta || (q1 - q0).abs() >= beta { continue; }
        if b < 4 {
            let most = if ia < 17 { 0 } else { LIMIT[ia as usize - 17][b as usize - 1] as i32 }; let mut t = most + !wide as i32;
            if wide { if (p2 - p0).abs() < beta { t += 1; p[o - 2 * s] = (p1 + ((p2 + ((p0 + q0 + 1) >> 1) - 2 * p1) >> 1).clamp(-most, most)) as u8; } if (q2 - q0).abs() < beta { t += 1; p[o + s] = (q1 + ((q2 + ((p0 + q0 + 1) >> 1) - 2 * q1) >> 1).clamp(-most, most)) as u8; } }
            let d = ((((q0 - p0) << 2) + (p1 - q1) + 4) >> 3).clamp(-t, t); p[o - s] = byte(p0 + d); p[o] = byte(q0 - d);
        } else {
            let near = (p0 - q0).abs() < (alpha >> 2) + 2;
            if wide && near && (p2 - p0).abs() < beta { let p3 = g(-4); p[o - s] = ((p2 + 2 * p1 + 2 * p0 + 2 * q0 + q1 + 4) >> 3) as u8; p[o - 2 * s] = ((p2 + p1 + p0 + q0 + 2) >> 2) as u8; p[o - 3 * s] = ((2 * p3 + 3 * p2 + p1 + p0 + q0 + 4) >> 3) as u8; } else { p[o - s] = ((2 * p1 + p0 + q1 + 2) >> 2) as u8; }
            if wide && near && (q2 - q0).abs() < beta { let q3 = p[o + 3 * s] as i32; p[o] = ((p1 + 2 * p0 + 2 * q0 + 2 * q1 + q2 + 4) >> 3) as u8; p[o + s] = ((p0 + q0 + q1 + q2 + 2) >> 2) as u8; p[o + 2 * s] = ((2 * q3 + 3 * q2 + q1 + q0 + p0 + 4) >> 3) as u8; } else { p[o] = ((2 * q1 + q0 + p1 + 2) >> 2) as u8; }
        }
    }
}
/// Decodes one picture after another. mode: how each small block was guessed from its neighbours, 2 if it was not; count: how many coefficients it has, by plane;
/// way: how it moved, whole: not guessed from the picture before; step: how coarse each large block is.
pub struct Decoder { t: Tables, w: usize, h: usize, frame_bits: u32, order_kind: u32, order_bits: u32, first_step: i32, shift: i32, control: bool, now: Picture, was: Picture, mode: Vec<u8>, count: [Vec<u8>; 3], way: Vec<[i16; 2]>, whole: Vec<bool>, step: Vec<i8>, soft: (bool, i32, i32) }
/// Which of the units, separated by 0 0 1, starts where.
pub fn units(d: &[u8]) -> Vec<&[u8]> { let mut at = vec![]; let mut i = 0; while i + 3 < d.len() { if d[i + 2] > 1 { i += 3; } else if d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 1 { at.push(i + 3); i += 3; } else { i += 1; } } (0..at.len()).map(|k| &d[at[k]..at.get(k + 1).map_or(d.len(), |e| e - 3)]).collect() }
impl Decoder {
    pub fn new() -> Decoder { Decoder { t: Tables::new(), w: 0, h: 0, frame_bits: 0, order_kind: 0, order_bits: 0, first_step: 26, shift: 0, control: false, now: Default::default(), was: Default::default(), mode: vec![], count: Default::default(), way: vec![], whole: vec![], step: vec![], soft: (false, 0, 0) } }
    /// Takes one unit. Some: a picture is ready. Err: this is not a video of the kind described above.
    pub fn take(&mut self, unit: &[u8]) -> Result<Option<&Picture>, &'static str> {
        let Some(head) = unit.first() else { return Ok(None) }; let mut b = Bits::new(&unit[1..]);
        match head & 31 {
            7 => {
                let profile = b.u(8); b.u(16); b.ue(); if !matches!(profile, 66 | 77) { return Err("profile"); } self.frame_bits = b.ue() + 4; self.order_kind = b.ue(); if self.order_kind == 0 { self.order_bits = b.ue() + 4; } else if self.order_kind == 1 { return Err("order"); } b.ue(); b.u(1);
                let (w, h) = (b.ue() as usize + 1, b.ue() as usize + 1); if b.u(1) == 0 || w > 256 || h > 256 { return Err("fields"); } (self.w, self.h) = (w, h); let new = || [Plane::new(w * 16, h * 16), Plane::new(w * 8, h * 8), Plane::new(w * 8, h * 8)]; (self.now, self.was) = (new(), new());
                self.mode = vec![2; w * h * 16]; self.count = [vec![0; w * h * 16], vec![0; w * h * 4], vec![0; w * h * 4]]; self.way = vec![[0; 2]; w * h * 16]; self.whole = vec![false; w * h]; self.step = vec![0; w * h]; Ok(None)
            }
            8 => { b.ue(); b.ue(); if b.u(2) != 0 || b.ue() != 0 { return Err("codes"); } b.ue(); b.ue(); b.u(3); self.first_step = 26 + b.se(); b.se(); self.shift = b.se(); self.control = b.u(1) != 0; Ok(None) }
            k @ (1 | 5) => { if self.w == 0 { return Err("no size"); } self.slice(b, k == 5, head >> 5 != 0)?; Ok(Some(&self.now)) }
            _ => Ok(None),
        }
    }
    fn slice(&mut self, mut b: Bits, first: bool, kept: bool) -> Result<(), &'static str> {
        std::mem::swap(&mut self.now, &mut self.was); if b.ue() != 0 { return Err("several slices"); } let kind = b.ue() % 5; if kind != 0 && kind != 2 { return Err("slice"); } b.ue(); b.u(self.frame_bits); if first { b.ue(); } if self.order_kind == 0 { b.u(self.order_bits); }
        if kind == 0 { if b.u(1) != 0 && b.ue() != 0 { return Err("references"); } if b.u(1) != 0 { return Err("their order"); } } if first { b.u(2); } else if kept && b.u(1) != 0 { return Err("marking"); }
        let mut q = self.first_step + b.se(); self.soft = (true, 0, 0); if self.control { let off = b.ue(); self.soft.0 = off != 1; if off != 1 { self.soft.1 = b.se() * 2; self.soft.2 = b.se() * 2; } }
        let mut m = 0; let all = self.w * self.h;
        while m < all {
            if kind == 0 { for _ in 0..(b.ue() as usize).min(all - m) { self.same(m, q); m += 1; } if m >= all || !b.more() { break; } }
            self.block(&mut b, m, kind == 2, &mut q)?; m += 1; if !b.more() && m < all && kind == 2 { return Err("cut short"); }
        }
        if self.soft.0 { for m in 0..all { self.edges(m); } } for p in &mut self.now { p.widen(); } Ok(())
    }
    /// How the neighbours of a block moved: left, above, and above to the right or, if there is none, to the left. None: outside. True: it moved from the picture before.
    fn beside(&self, m: usize, x: usize, y: usize, w: usize) -> [Option<(bool, [i16; 2])>; 3] {
        let (mx, my) = (m % self.w, m / self.w); let (gx, gy) = (mx * 4 + x, my * 4 + y); let at = |gx: usize, gy: usize| Some((!self.whole[gy / 4 * self.w + gx / 4], self.way[gy * self.w * 4 + gx])); let left = if gx > 0 { at(gx - 1, gy) } else { None }; let above = if gy > 0 { at(gx, gy - 1) } else { None };
        let corner = if self.after(m, x, y, w) { at(gx + w, gy - 1) } else if gx > 0 && gy > 0 { at(gx - 1, gy - 1) } else { None }; [left, above, corner]
    }
    /// Is the block above to the right already there?
    fn after(&self, m: usize, x: usize, y: usize, w: usize) -> bool { let (mx, my) = (m % self.w, m / self.w); if y == 0 { my > 0 && (x + w < 4 || mx + 1 < self.w) } else { x + w < 4 && RANK[y - 1][x + w] < RANK[y][x] } }
    /// The middle one, but if only one of them moved, that one. `first`: the one to prefer.
    fn guess(&self, m: usize, (x, y, w): (usize, usize, usize), first: Option<usize>) -> [i16; 2] {
        let n = self.beside(m, x, y, w); if let Some((true, v)) = first.and_then(|f| n[f]) { return v; } let of = |i: usize| n[i].filter(|v| v.0).map_or([0; 2], |v| v.1); let moved: Vec<usize> = (0..3).filter(|i| n[*i].is_some_and(|v| v.0)).collect();
        if moved.len() == 1 { return of(moved[0]); } if n[1].is_none() && n[2].is_none() && n[0].is_some() { return of(0); } let (a, b, c) = (of(0), of(1), of(2)); std::array::from_fn(|k| a[k].max(b[k]).min(a[k].min(b[k]).max(c[k])))
    }
    fn set(&mut self, m: usize, (x, y, w, h): (usize, usize, usize, usize), v: [i16; 2]) { let (gx, gy) = (m % self.w * 4 + x, m / self.w * 4 + y); for r in gy..gy + h { let a = r * self.w * 4 + gx; self.way[a..a + w].fill(v); } }
    /// Copies the block that moved there.
    fn copy(&mut self, m: usize, (x, y, w, h): (usize, usize, usize, usize), v: [i16; 2]) {
        let (px, py) = ((m % self.w * 16 + x * 4) as i32 * 4 + v[0] as i32, (m / self.w * 16 + y * 4) as i32 * 4 + v[1] as i32); let (w, h) = (w * 4, h * 4); let mut o = [[0u8; 16]; 16]; let inside = |v: i32, n: usize, most: usize| v.clamp(-(n as i32) - 6, most as i32 + 6) as isize;
        let from = &self.was[0]; let (ix, iy, f) = (inside(px >> 2, w, from.w), inside(py >> 2, h, from.h), ((px & 3) as usize, (py & 3) as usize)); match w { 16 => bright::<16>(from, ix, iy, f, h, &mut o), 8 => bright::<8>(from, ix, iy, f, h, &mut o), _ => bright::<4>(from, ix, iy, f, h, &mut o) }
        let to = &mut self.now[0]; let at = to.at((m % self.w * 16 + x * 4) as isize, (m / self.w * 16 + y * 4) as isize); for (r, o) in o[..h].iter().enumerate() { to.p[at + r * to.across..][..w].copy_from_slice(&o[..w]); }
        for k in 1..3 { let from = &self.was[k]; let (w, h) = (w / 2, h / 2); let (ix, iy) = (inside(px >> 3, w, from.w), inside(py >> 3, h, from.h)); colour(from, ix, iy, (px & 7, py & 7), w, h, &mut o); let to = &mut self.now[k]; let at = to.at((m % self.w * 8 + x * 2) as isize, (m / self.w * 8 + y * 2) as isize); for (r, o) in o[..h].iter().enumerate() { to.p[at + r * to.across..][..w].copy_from_slice(&o[..w]); } }
    }
    fn clear(&mut self, m: usize, mode: u8, count: u8) { let (mx, my, n) = (m % self.w, m / self.w, self.w); for y in 0..4 { let a = (my * 4 + y) * n * 4 + mx * 4; self.mode[a..a + 4].fill(mode); self.count[0][a..a + 4].fill(count); } for k in 1..3 { for y in 0..2 { let a = (my * 2 + y) * n * 2 + mx * 2; self.count[k][a..a + 2].fill(count); } } }
    /// Nothing is said of this block: it moves as its neighbours do.
    fn same(&mut self, m: usize, q: i32) {
        self.whole[m] = false; self.step[m] = q as i8; self.clear(m, 2, 0); let n = self.beside(m, 0, 0, 4); let still = |n: Option<(bool, [i16; 2])>| n.is_none_or(|n| n == (true, [0; 2])); let v = if still(n[0]) || still(n[1]) { [0; 2] } else { self.guess(m, (0, 0, 4), None) }; self.set(m, (0, 0, 4, 4), v); self.copy(m, (0, 0, 4, 4), v);
    }
    /// Reads a block of up to `most` coefficients into `o`, each multiplied by what `scale` says for its place. How many?
    fn read(t: &Tables, b: &mut Bits, near: Option<i32>, most: usize, scale: impl Fn(usize) -> i32, o: &mut [i32]) -> Result<u8, &'static str> {
        let (total, ones) = match near { None => { let (v, n) = t.few[(b.peek() >> 24) as usize]; b.at += n as usize; if n == 0 { return Err("count"); } (v >> 2, v & 3) } Some(8..) => { let v = b.u(6); if v == 3 { (0, 0) } else { ((v >> 2) as u8 + 1, (v & 3) as u8) } } Some(n) => { let (v, n) = t.count[if n < 2 { 0 } else if n < 4 { 1 } else { 2 }][(b.peek() >> 16) as usize]; b.at += n as usize; if n == 0 { return Err("count"); } (v >> 2, v & 3) } };
        if total == 0 { return Ok(0); } let (all, ones) = (total as usize, ones as usize); if all > most { return Err("too many"); } let mut level = [0i32; 16]; for l in &mut level[..ones] { *l = 1 - 2 * b.u(1) as i32; } let mut long = (all > 10 && ones < 3) as u32;
        for i in ones..all {
            let zeros = b.peek().leading_zeros().min(25); b.at += zeros as usize + 1; let size = if zeros == 14 && long == 0 { 4 } else if zeros >= 15 { zeros - 3 } else { long }; let mut c = ((zeros.min(15) << long) + b.u(size)) as i32; if zeros >= 15 && long == 0 { c += 15; } if zeros >= 16 { c += (1 << (zeros - 3)) - 4096; } if i == ones && ones < 3 { c += 2; }
            let v = if c & 1 == 0 { (c + 2) >> 1 } else { (-c - 1) >> 1 }; level[i] = v; if long == 0 { long = 1; } if v.abs() > 3 << (long - 1) && long < 6 { long += 1; }
        }
        let mut left = if all == most { 0 } else { let (v, n) = if near.is_none() { t.few_zeros[all - 1][(b.peek() >> 29) as usize] } else { t.zeros[all - 1][(b.peek() >> 23) as usize] }; b.at += n as usize; v as usize }; let mut at = left + all - 1; if at >= most { return Err("zeros"); }
        for (i, l) in level[..all].iter().enumerate() {
            o[at] = l * scale(at); if i + 1 == all { break; } let run = if left == 0 { 0 } else if left <= 6 { let (v, n) = t.run[left - 1][(b.peek() >> 29) as usize]; b.at += n as usize; v as usize } else { let v = b.peek() >> 29; if v != 0 { b.at += 3; 7 - v as usize } else { let z = b.peek().leading_zeros() as usize; b.at += z + 1; z + 4 } }; if run > left || at < run + 1 { return Err("run"); } left -= run; at -= 1 + run;
        } Ok(total)
    }
    /// How many coefficients the neighbours have, on average.
    fn near(&self, plane: usize, m: usize, x: usize, y: usize) -> i32 { let n = if plane == 0 { 4 } else { 2 }; let (gx, gy, across) = (m % self.w * n + x, m / self.w * n + y, self.w * n); let c = &self.count[plane]; let a = (gx > 0).then(|| c[gy * across + gx - 1] as i32); let b = (gy > 0).then(|| c[(gy - 1) * across + gx] as i32); match (a, b) { (Some(a), Some(b)) => (a + b + 1) >> 1, (Some(v), None) | (None, Some(v)) => v, _ => 0 } }
    fn block(&mut self, b: &mut Bits, m: usize, alone: bool, q: &mut i32) -> Result<(), &'static str> {
        let mut kind = b.ue(); let inter = !alone && kind < 5; if !alone && !inter { kind -= 5; } self.whole[m] = !inter; let (mx, my, across) = (m % self.w, m / self.w, self.w * 4); let mut large = None; let pattern;
        if inter {
            self.clear(m, 2, 0); let mut parts: Vec<((usize, usize, usize, usize), Option<usize>)> = vec![];
            match kind { 0 => parts.push(((0, 0, 4, 4), None)), 1 => parts.extend([((0, 0, 4, 2), Some(1)), ((0, 2, 4, 2), Some(0))]), 2 => parts.extend([((0, 0, 2, 4), Some(0)), ((2, 0, 2, 4), Some(2))]), _ => for (i, k) in [b.ue(), b.ue(), b.ue(), b.ue()].into_iter().enumerate() { let (x, y) = (i % 2 * 2, i / 2 * 2); match k { 0 => parts.push(((x, y, 2, 2), None)), 1 => parts.extend([((x, y, 2, 1), None), ((x, y + 1, 2, 1), None)]), 2 => parts.extend([((x, y, 1, 2), None), ((x + 1, y, 1, 2), None)]), _ => parts.extend([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, c)| ((x + a, y + c, 1, 1), None))) } } }
            for (p, first) in parts { let g = self.guess(m, (p.0, p.1, p.2), first); let v = [g[0].wrapping_add(b.se() as i16), g[1].wrapping_add(b.se() as i16)]; self.set(m, p, v); self.copy(m, p, v); }
            pattern = PATTERN[1][(b.ue() as usize).min(47)];
        } else {
            self.set(m, (0, 0, 4, 4), [0; 2]);
            if kind == 25 { b.at = b.at.next_multiple_of(8); for k in 0..3 { let n = if k == 0 { 16 } else { 8 }; for y in 0..n { let at = self.now[k].at((mx * n) as isize, (my * n + y) as isize); for x in 0..n { self.now[k].p[at + x] = b.u(8) as u8; } } } self.clear(m, 2, 16); self.step[m] = 0; return Ok(()); }
            if kind == 0 { // sixteen small ones, each guessed in its own way
                let mut said = [0u8; 16]; for s in &mut said { *s = if b.u(1) != 0 { 255 } else { b.u(3) as u8 }; }
                self.clear(m, 2, 0); for (s, (x, y)) in said.into_iter().zip(PLACE) { let (gx, gy) = (mx * 4 + x, my * 4 + y); let g = if gx == 0 || gy == 0 { 2 } else { self.mode[gy * across + gx - 1].min(self.mode[(gy - 1) * across + gx]) }; self.mode[gy * across + gx] = if s == 255 { g } else { s + (s >= g) as u8 }; }
            } else { self.clear(m, 2, 0); large = Some((kind - 1) % 4); }
            let how = b.ue(); pattern = if kind == 0 { PATTERN[0][(b.ue() as usize).min(47)] } else { ((kind - 1) / 4 % 3) as u8 * 16 + if kind >= 13 { 15 } else { 0 } }; self.guess_colour(m, how);
        }
        if pattern != 0 || large.is_some() { *q = (*q + b.se() + 52) % 52; } self.step[m] = *q as i8; let step = *q as usize; let by = |step: usize| move |at: usize| { let s = SCAN[at] as usize; SCALE[step % 6][(s & 1) + (s >> 2 & 1)] << (step / 6) }; let mut c = [[0i32; 16]; 16];
        if let Some(how) = large { self.guess_large(m, how); let mut d = [0i32; 16]; let near = self.near(0, m, 0, 0); Self::read(&self.t, b, Some(near), 16, |_| 1, &mut d)?; let mut f = [0i32; 16]; for i in 0..16 { f[SCAN[i] as usize] = d[i]; } turn(&mut f); let (v, s) = (SCALE[step % 6][0] * 16, step / 6); for (i, (x, y)) in PLACE.into_iter().enumerate() { let f = f[y * 4 + x]; c[i][0] = if s >= 6 { (f * v) << (s - 6) } else { (f * v + (1 << (5 - s))) >> (6 - s) }; } }
        for (i, (x, y)) in PLACE.into_iter().enumerate() {
            let some = pattern >> (i / 4) & 1 != 0; let mut n = 0; if some { let near = self.near(0, m, x, y); let mut d = [0i32; 16]; let scale = by(step); n = if large.is_some() { Self::read(&self.t, b, Some(near), 15, |at| scale(at + 1), &mut d[1..])? } else { Self::read(&self.t, b, Some(near), 16, scale, &mut d)? }; self.count[0][(my * 4 + y) * across + mx * 4 + x] = n; if n > 0 { for k in large.is_some() as usize..16 { c[i][SCAN[k] as usize] = d[k]; } } }
            if !inter && large.is_none() { // each needs the one before to be finished: what follows of it has already been read into `later`
                continue;
            } if n > 0 || c[i][0] != 0 { let at = self.now[0].at((mx * 16 + x * 4) as isize, (my * 16 + y * 4) as isize); add(&mut self.now[0], at, &mut c[i]); }
        }
        if !inter && large.is_none() { for (i, (x, y)) in PLACE.into_iter().enumerate() { self.guess_small(m, x, y); if c[i] != [0; 16] { let at = self.now[0].at((mx * 16 + x * 4) as isize, (my * 16 + y * 4) as isize); add(&mut self.now[0], at, &mut c[i]); } } }
        if pattern >> 4 != 0 {
            let step = chroma_step(*q + self.shift) as usize; let mut c = [[[0i32; 16]; 4]; 2]; for c in &mut c { let mut d = [0i32; 4]; Self::read(&self.t, b, None, 4, |_| 1, &mut d)?; let (s, t, u, v) = (d[0] + d[1], d[0] - d[1], d[2] + d[3], d[2] - d[3]); for (i, f) in [s + u, t + v, s - u, t - v].into_iter().enumerate() { c[i][0] = ((f * SCALE[step % 6][0]) << (step / 6)) >> 1; } }
            for (k, c) in c.iter_mut().enumerate() { for i in 0..4 { let (x, y) = (i % 2, i / 2); if pattern >> 4 == 2 { let near = self.near(k + 1, m, x, y); let scale = by(step); let mut d = [0i32; 16]; let n = Self::read(&self.t, b, Some(near), 15, |at| scale(at + 1), &mut d[1..])?; self.count[k + 1][(my * 2 + y) * self.w * 2 + mx * 2 + x] = n; for j in 1..16 { c[i][SCAN[j] as usize] = d[j]; } } if c[i] != [0; 16] { let p = &mut self.now[k + 1]; let at = p.at((mx * 8 + x * 4) as isize, (my * 8 + y * 4) as isize); add(p, at, &mut c[i]); } } }
        } Ok(())
    }
    /// A small block, from the points around it.
    fn guess_small(&mut self, m: usize, x: usize, y: usize) {
        let (gx, gy) = (m % self.w * 4 + x, m / self.w * 4 + y); let mode = self.mode[gy * self.w * 4 + gx]; let after = self.after(m, x, y, 1); let p = &mut self.now[0]; let (n, at) = (p.across, p.at(gx as isize * 4, gy as isize * 4)); let (left, above) = (gx > 0, gy > 0);
        let mut e = [128i32; 13]; if left { for i in 0..4 { e[3 - i] = p.p[at + i * n - 1] as i32; } } if left && above { e[4] = p.p[at - n - 1] as i32; } if above { for i in 0..8 { e[5 + i] = p.p[at - n + if after { i } else { i.min(3) }] as i32; } } // from the bottom left, up, then to the right
        let two = |i: usize| (e[i] + e[i + 1] + 1) >> 1; let three = |i: usize| (e[i - 1] + 2 * e[i] + e[i + 1] + 2) >> 2; let l = |i: usize| e[3 - i];
        let even = { let (a, b): (i32, i32) = (e[0..4].iter().sum(), e[5..9].iter().sum()); match (left, above) { (true, true) => (a + b + 4) >> 3, (true, false) => (a + 2) >> 2, (false, true) => (b + 2) >> 2, _ => 128 } };
        for y in 0..4usize { for x in 0..4usize { p.p[at + y * n + x] = match mode {
            0 => e[5 + x], 1 => l(y), 2 => even,
            3 => if x + y == 6 { (e[11] + 3 * e[12] + 2) >> 2 } else { three(6 + x + y) },
            4 => three(4 + x - y),
            5 => { let z = 2 * x as i32 - y as i32; if z >= 0 && z & 1 == 0 { two(4 + x - y / 2) } else if z >= 0 { three(4 + x - y / 2) } else if z == -1 { three(4) } else { three(4 - (y - 1)) } }
            6 => { let z = 2 * y as i32 - x as i32; if z >= 0 && z & 1 == 0 { two(3 - (y - x / 2)) } else if z >= 0 { three(4 - (y - x / 2)) } else if z == -1 { three(4) } else { three(3 + x) } }
            7 => { let i = 5 + x + y / 2; if y & 1 == 0 { two(i) } else { three(i + 1) } }
            _ => { let z = x + 2 * y; if z > 5 { l(3) } else if z == 5 { (l(2) + 3 * l(3) + 2) >> 2 } else { let i = y + x / 2; if z & 1 == 0 { (l(i) + l(i + 1) + 1) >> 1 } else { (l(i) + 2 * l(i + 1) + l(i + 2) + 2) >> 2 } } }
        } as u8; } }
    }
    /// A slope through the points around; `half`: 8 for brightness, 4 for colour.
    fn slope(p: &mut Plane, at: usize, half: usize) {
        let n = p.across; let g = |x: isize, y: isize| p.p[(at as isize + y * n as isize + x) as usize] as i32; let k = half as isize; let (mut h, mut v) = (0, 0); for i in 1..=k { h += i as i32 * (g(k - 1 + i, -1) - g(k - 1 - i, -1)); v += i as i32 * (g(-1, k - 1 + i) - g(-1, k - 1 - i)); }
        let (h, v) = if half == 8 { ((5 * h + 32) >> 6, (5 * v + 32) >> 6) } else { ((34 * h + 32) >> 6, (34 * v + 32) >> 6) }; let a = 16 * (g(-1, 2 * k - 1) + g(2 * k - 1, -1)); for y in 0..2 * half { for x in 0..2 * half { p.p[at + y * n + x] = byte((a + h * (x as i32 - k as i32 + 1) + v * (y as i32 - k as i32 + 1) + 16) >> 5); } }
    }
    fn guess_large(&mut self, m: usize, how: u32) {
        let (left, above) = (m % self.w > 0, m >= self.w); let p = &mut self.now[0]; let (n, at) = (p.across, p.at((m % self.w * 16) as isize, (m / self.w * 16) as isize));
        match how { 0 => for y in 0..16 { p.p.copy_within(at - n..at - n + 16, at + y * n); }, 1 => for y in 0..16 { let v = p.p[at + y * n - 1]; p.p[at + y * n..][..16].fill(v); }, 3 => Self::slope(p, at, 8), _ => { let a: i32 = if left { (0..16).map(|y| p.p[at + y * n - 1] as i32).sum() } else { 0 }; let b: i32 = if above { p.p[at - n..][..16].iter().map(|v| *v as i32).sum() } else { 0 }; let v = match (left, above) { (true, true) => (a + b + 16) >> 5, (false, false) => 128, _ => (a + b + 8) >> 4 } as u8; for y in 0..16 { p.p[at + y * n..][..16].fill(v); } } }
    }
    fn guess_colour(&mut self, m: usize, how: u32) {
        let (left, above) = (m % self.w > 0, m >= self.w); for k in 1..3 {
            let p = &mut self.now[k]; let (n, at) = (p.across, p.at((m % self.w * 8) as isize, (m / self.w * 8) as isize));
            match how { 1 => for y in 0..8 { let v = p.p[at + y * n - 1]; p.p[at + y * n..][..8].fill(v); }, 2 => for y in 0..8 { p.p.copy_within(at - n..at - n + 8, at + y * n); }, 3 => Self::slope(p, at, 4), _ => { let mut v = [0u8; 4]; for (i, v) in v.iter_mut().enumerate() { let (x, y) = (i % 2 * 4, i / 2 * 4); let a: i32 = if left { (0..4).map(|r| p.p[at + (y + r) * n - 1] as i32).sum() } else { 0 }; let b: i32 = if above { p.p[at - n + x..][..4].iter().map(|v| *v as i32).sum() } else { 0 }; // on the diagonal both; elsewhere the nearer, if there is one
                *v = match (left, above) { (false, false) => 128, (true, true) if x == y => (a + b + 4) >> 3, (true, true) if x > y => (b + 2) >> 2, (true, true) => (a + 2) >> 2, _ => (a + b + 2) >> 2 } as u8; } for y in 0..8 { for x in 0..8 { p.p[at + y * n + x] = v[y / 4 * 2 + x / 4]; } } } }
        }
    }
    /// Softens the edges of a large block and of the small ones in it, where they would show.
    fn edges(&mut self, m: usize) {
        let (mx, my, across) = (m % self.w, m / self.w, self.w * 4); let whole = self.whole[m]; let q = self.step[m] as i32;
        for side in 0..2 { for e in 0..4 { // side: 0 upright edges, 1 level ones
            let outer = e == 0; if outer && (if side == 0 { mx } else { my }) == 0 { continue; } let other = if !outer { m } else if side == 0 { m - 1 } else { m - self.w }; let q2 = self.step[other] as i32;
            let strength: [u8; 4] = if whole || self.whole[other] { [if outer { 4 } else { 3 }; 4] } else { std::array::from_fn(|i| { let (gx, gy) = if side == 0 { (mx * 4 + e, my * 4 + i) } else { (mx * 4 + i, my * 4 + e) }; let a = gy * across + gx; let b = if side == 0 { a - 1 } else { a - across }; if self.count[0][a] != 0 || self.count[0][b] != 0 { 2 } else { let (v, w) = (self.way[a], self.way[b]); ((v[0] - w[0]).abs() >= 4 || (v[1] - w[1]).abs() >= 4) as u8 } }) };
            if strength == [0; 4] { continue; } let (sa, sb) = (self.soft.1, self.soft.2); let mean = (q + q2 + 1) >> 1; let p = &mut self.now[0]; let n = p.across; let (s, l) = if side == 0 { (1, n) } else { (n, 1) }; let at = p.at((mx * 16) as isize, (my * 16) as isize) + e * 4 * s; soften(&mut p.p, at, s, l, strength, 4, true, (mean + sa, mean + sb));
            if e % 2 == 0 { let mean = (chroma_step(q + self.shift) + chroma_step(q2 + self.shift) + 1) >> 1; for p in &mut self.now[1..] { let n = p.across; let (s, l) = if side == 0 { (1, n) } else { (n, 1) }; let at = p.at((mx * 8) as isize, (my * 8) as isize) + e * 2 * s; soften(&mut p.p, at, s, l, strength, 2, false, (mean + sa, mean + sb)); } }
        } }
    }
}
fn turn(f: &mut [i32; 16]) { for k in [(1, 4), (4, 1)] { for i in 0..4 { let at = |j: usize| i * k.1 + j * k.0; let (a, b, c, d) = (f[at(0)], f[at(1)], f[at(2)], f[at(3)]); f[at(0)] = a + b + c + d; f[at(1)] = a + b - c - d; f[at(2)] = a - b - c + d; f[at(3)] = a - b + c - d; } } }
