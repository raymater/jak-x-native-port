//! The picture halfway between two of the game's, for screens faster than the console: the game's own triangles, drawn again
//! where they were in between. Nothing here reaches the game: it works on what was already sent to be drawn.
//!
//! What the game draws comes in small bunches of vertices, the same ones from one picture to the next, only moved. Each bunch
//! is found again in the picture before by its drawing state and texture coordinates; then every vertex is put at the middle of
//! its way, in space and not on the screen, so that perspective stays right. What cannot be found again (new, or cut
//! differently at the edge of the view) follows its neighbours, or the game's own camera.
use crate::core::locks::Hold;
use crate::core::{crew::share, hash::Map64, simd::*};
use crate::gs::gs::Eye;
/// One vertex, in console pixels; z: 1 is the nearest.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Point { pub x: f32, pub y: f32, pub z: f32, pub s: f32, pub t: f32, pub q: f32, pub c: [u8; 4], pub fog: f32 }
/// Vertices sent together. key: everything they share, and how many there are; paint: what they are painted with (see `Habits`); view: the part of the picture they go to.
#[derive(Clone, Copy, Default)]
pub struct Bunch { pub key: u64, pub paint: u64, pub view: u32, pub at: u32, pub n: u32, pub kind: Kind }
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Kind { #[default] Textured, Plain, /// The volumes that make shadows: their outline changes all the time.
    Shadow }
/// A part of the picture, where it is (left, top, right, bottom), and what the console subtracts from positions there.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct View { pub part: u64, pub from: [f32; 2], pub area: [f32; 4], pub page: u32 } // page: of the console's memory, where that part begins
/// All that one picture is made of.
#[derive(Default)]
pub struct List { pub bunches: Vec<Bunch>, pub points: Vec<Point>, pub views: Vec<View>, spaces: Vec<V3>, placed: bool, keys: Chains, cells: [Chains; 2], shadows: Map64<Vec<V3>> } // shadows: the corners of their volumes, by where they are
impl List {
    pub fn clear(&mut self) { self.bunches.clear(); self.points.clear(); self.views.clear(); self.placed = false; }
    pub fn of(&self, b: &Bunch) -> &[Point] { &self.points[b.at as usize..][..b.n as usize] }
    fn at(&self, b: &Bunch) -> &[V3] { &self.spaces[b.at as usize..][..b.n as usize] }
    fn place(&mut self) { if !std::mem::replace(&mut self.placed, true) { self.spaces.resize(self.points.len(), [0.0; 3]); share(self.points.chunks(8192).zip(self.spaces.chunks_mut(8192)), |(p, s)| for (p, s) in p.iter().zip(s) { *s = space(p); }); } }
    /// To be called once it is complete, before it serves as the picture before.
    pub fn index(&mut self) {
        self.place(); self.keys.start(self.bunches.len()); for c in &mut self.cells { c.start(self.bunches.len()); }
        for i in (0..self.bunches.len()).rev() { let b = self.bunches[i]; self.keys.add(b.key, i); if let Some(m) = mark(&self.points[b.at as usize..][..b.n as usize]) { for (c, size) in self.cells.iter_mut().zip(CELLS) { c.add(cell(b.key, (m.x / size).floor() as i32, (m.y / size).floor() as i32), i); } } }
        self.shadows.clear(); for b in self.bunches.iter().filter(|b| b.kind == Kind::Shadow) { let r = b.at as usize..(b.at + b.n) as usize; for (p, v) in self.points[r.clone()].iter().zip(&self.spaces[r]) { if flat(p) { continue; } let k = Shades::key(self.views[b.view as usize].part, *v); let c = self.shadows.entry(cell(k.0, k.1, k.2)).or_default(); if !c.contains(v) { c.push(*v); } } }
    }
}
/// Bunches that share something, in the order they were drawn.
#[derive(Default)]
struct Chains { first: Map64<(u32, u32)>, next: Vec<u32> }
impl Chains {
    fn start(&mut self, n: usize) { self.first.clear(); self.next.clear(); self.next.resize(n, NONE); }
    fn add(&mut self, key: u64, i: usize) { let f = self.first.entry(key).or_insert((NONE, 0)); self.next[i] = f.0; *f = (i as u32, f.1 + 1); }
    fn count(&self, key: u64) -> u32 { self.first.get(&key).map_or(0, |f| f.1) }
    fn of(&self, key: u64) -> impl Iterator<Item = u32> + '_ { let mut i = self.first.get(&key).map_or(NONE, |f| f.0); std::iter::from_fn(move || (i != NONE).then(|| { let o = i; i = self.next[i as usize]; o })) }
}
pub type V3 = [f32; 3];
/// What the game makes of a distance (1: the nearest that shows, 25 centimetres): depth = NEAR / distance - FAR, the same everywhere.
const NEAR: f32 = 0.99901;
const FAR: f32 = 1.9e-5;
/// From here on, not a depth: flat pieces laid over the picture, or points behind the camera.
const FLAT: f32 = 0.9;
fn flat(p: &Point) -> bool { p.z >= FLAT }
fn behind(p: &Point) -> bool { p.q <= 0.0 }
/// Where a point is in space, seen from the camera (stretched: only straight lines and middles matter here).
#[inline] pub fn space(p: &Point) -> V3 { let w = NEAR / (p.z + FAR); [p.x * w, p.y * w, w] }
#[inline] fn screen(v: V3, p: &mut Point) { let i = 1.0 / v[2]; p.x = v[0] * i; p.y = v[1] * i; p.z = ((i * NEAR - FAR) * 16777216.0).round().clamp(0.0, 16777215.0) / 16777216.0; }
#[inline] fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
#[inline] fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
#[inline] fn mul(a: V3, k: f32) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
/// How far apart two points are, as seen on the screen at the distance of the first (console pixels).
#[inline] pub fn apart(a: V3, b: V3) -> f32 { let d = sub(a, b); let i = 1.0 / a[2].abs().max(1e-6); let (x, y) = (a[0] * i, a[1] * i); let z = d[2] * i; let (dx, dy) = (d[0] * i - x * z, d[1] * i - y * z); (dx * dx + dy * dy + z * z * 40000.0).sqrt() }
/// How the still world moved, seen from the camera, from the present picture back to the one before.
#[derive(Clone, Copy, Debug)]
pub struct Camera { pub m: [V3; 3], pub t: V3 }
impl Camera {
    pub const STILL: Camera = Camera { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };
    #[inline] pub fn back(&self, p: V3) -> V3 { std::array::from_fn(|i| self.m[i][0] * p[0] + self.m[i][1] * p[1] + self.m[i][2] * p[2] + self.t[i]) }
    /// The other way: from the picture before to the present one.
    fn forth(&self) -> Option<Camera> {
        let m = &self.m; let c = |i: usize, j: usize| { let (a, b, d, e) = ((j + 1) % 3, (j + 2) % 3, (i + 1) % 3, (i + 2) % 3); m[a][d] * m[b][e] - m[a][e] * m[b][d] }; let size = m[0][0] * c(0, 0) + m[0][1] * c(1, 0) + m[0][2] * c(2, 0); if size == 0.0 || !size.is_finite() { return None; }
        let i = Camera { m: std::array::from_fn(|i| std::array::from_fn(|j| c(i, j) / size)), t: [0.0; 3] }; Some(Camera { t: mul(i.back(self.t), -1.0), ..i })
    }
    /// From where the game had its camera for each: back to the place in the world, then to what the camera saw of it before.
    fn between(now: &Eye, was: &Eye, from: [f32; 2]) -> Option<Camera> {
        let see = |e: &Eye| -> [[f64; 3]; 4] { std::array::from_fn(|i| { let v = |j: usize| e.m[i * 4 + j] as f64; let w = v(3) * e.far as f64; [v(0) + w * (e.centre[0] - from[0]) as f64, v(1) + w * (e.centre[1] - from[1]) as f64, w] }) };
        let (n, o) = (see(now), see(was)); if n.iter().chain(&o).flatten().any(|v| !v.is_finite()) { return None; }
        let c = |a: usize, b: usize, i: usize, j: usize| n[a][i] * n[b][j] - n[a][j] * n[b][i]; let minor = |a, b| [c(a, b, 1, 2), c(a, b, 2, 0), c(a, b, 0, 1)]; let (x, y, z) = (minor(1, 2), minor(2, 0), minor(0, 1)); let size = n[0][0] * x[0] + n[0][1] * x[1] + n[0][2] * x[2]; if size == 0.0 || !size.is_finite() { return None; }
        let m: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| (x[i] * o[0][j] + y[i] * o[1][j] + z[i] * o[2][j]) / size)); // of the former, by column j, from the present, by line i
        let t: [f64; 3] = std::array::from_fn(|j| o[3][j] - (0..3).map(|i| n[3][i] * m[i][j]).sum::<f64>());
        Some(Camera { m: std::array::from_fn(|j| std::array::from_fn(|i| m[i][j] as f32)), t: t.map(|v| v as f32) })
    }
}
/// The same point in both pictures.
#[derive(Clone, Copy, Default)]
pub struct Pair { pub view: u32, pub now: V3, pub was: V3 }
/// Console pixels.
const AGREE: f32 = 0.25;
pub const NONE: u32 = !0;
/// Movements this close to the camera's are those of still things (console pixels).
const STILL: f32 = 1.0;
/// Faster than that, a thing must not be alone (console pixels per picture).
const FAST: f32 = 3.0;
/// Text (console pixels): the next letter is no further than this, a line slides by no more than that, and its letters all by the
/// same, or nearly. There are no more letters than that on the screen.
const LETTER: f32 = 40.0;
const SLIDE: f32 = 64.0;
const ALIKE: f32 = 1.5;
const FONT: u32 = 2048;
/// Further than this from where it was expected, it is something else.
const LOST: f32 = 64.0;
/// Bunches are looked for close by first, then further.
const CELLS: [f32; 2] = [6.0, 32.0];
fn cell(key: u64, x: i32, y: i32) -> u64 { (key ^ (x as u32 as u64 | (y as u32 as u64) << 32).wrapping_mul(0x9e3779b97f4a7c15)).wrapping_mul(0xd6e8feb86659fd93) }
/// A point by which to look for a bunch.
fn mark(v: &[Point]) -> Option<&Point> { v.iter().find(|p| flat(p) || !behind(p)) }
/// Finds one picture's bunches in the one before.
#[derive(Default)]
pub struct Matcher { pub found: Vec<u32>, /// One for each view, if it is known.
    pub cameras: Vec<Option<Camera>>, /// How many points agreed on it.
    pub sure: Vec<u32>, /// The game's cameras at the last pictures, the latest first.
    pub eyes: Vec<[Eye; 2]>, pub pairs: Vec<Pair>, own: Vec<V3>, places: Places, sieve: Vec<u64>, marks: Vec<u32>, early: Vec<u32>, hard: Vec<bool>, off: Vec<f32>, claims: Vec<u32>, /// For each point of the picture before, where `leaving` put it.
    pub gone: Vec<u32> } // own: how each bunch moved by itself; early: from which one it was put halfway before all was settled, and marks, by which its points are found in the sieve; off: how far that is; claims: for each bunch of the picture before, the one that comes from it
/// The same piece of the texture, point by point.
fn same_paint(kind: Kind, a: &[Point], b: &[Point]) -> bool {
    kind != Kind::Textured || a.iter().zip(b).all(|(p, q)| unsafe {
        let (u, v) = (_mm_loadu_ps(&p.s), _mm_loadu_ps(&q.s)); let (pq, qq) = (_mm_shuffle_ps::<0xaa>(u, u), _mm_shuffle_ps::<0xaa>(v, v)); let e = _mm_mul_ps(_mm_set1_ps(1e-3), size4(_mm_mul_ps(pq, qq))); // s, t, q and the colour, which does not count
        _mm_movemask_ps(_mm_cmple_ps(size4(_mm_sub_ps(_mm_mul_ps(u, qq), _mm_mul_ps(v, pq))), e)) & 3 == 3
    })
}
#[inline] fn size4(v: __m128) -> __m128 { unsafe { _mm_andnot_ps(_mm_set1_ps(-0.0), v) } }
#[inline] fn load3(v: &V3) -> __m128 { unsafe { _mm_movelh_ps(_mm_castpd_ps(_mm_load_sd(v.as_ptr().cast())), _mm_load_ss(&v[2])) } }
/// How different two colours are: the sum of the differences.
#[inline] fn hues(a: &[u8; 4], b: &[u8; 4]) -> f32 { unsafe { _mm_cvtsi128_si32(_mm_sad_epu8(_mm_cvtsi32_si128(i32::from_ne_bytes(*a)), _mm_cvtsi32_si128(i32::from_ne_bytes(*b)))) as f32 } }
fn good(p: &Point, q: &Point) -> bool { !flat(p) && !flat(q) && !behind(p) && !behind(q) }
/// The work is shared by pieces of so many bunches.
const PIECE: usize = 128;
/// Console pixels between two pictures: more than that, a thing moves by itself.
const ITSELF: f32 = 0.4;
/// What moves by itself, and what never does, by what it is painted with: a car's texture is never a wall's. Learnt from one picture to the next. What is known
/// to be still is hardly looked at any more: two pictures in a row out of `EACH`, a part of it each time, by which the camera is found, and to see whether it has changed.
#[derive(Default)]
pub struct Habits { of: Map64<u32>, turn: u32 }
impl Habits {
    const EACH: u32 = 12;
    const LONG: u32 = 180;
    pub fn next(&mut self) { self.turn = self.turn.wrapping_add(1).max(1000); if self.turn % 4096 == 0 { self.of.clear(); } }
    pub fn worth(&self, paint: u64) -> bool { match self.of.get(&paint) { Some(moved) => self.turn - *moved < Self::LONG || (self.turn.wrapping_add((paint.wrapping_mul(0x9e3779b97f4a7c15) >> 40) as u32)) % Self::EACH < 2, None => true } }
    pub fn learn(&mut self, told: &[(u64, bool)]) { for (p, moves) in told { let m = self.of.entry(*p).or_insert(0); if *moves { *m = self.turn; } } }
}
/// A letter of the picture before: where it was, and which piece of the texture it shows.
struct Glyph { o: u32, at: [f32; 2], piece: [f32; 2] }
impl Matcher {
    fn camera(&self, view: u32) -> Option<Camera> { self.cameras.get(view as usize).copied().flatten() }
    /// With which of the game's cameras was each part of the picture drawn, and how did that one move?
    fn watch(&mut self, was: &List, now: &List) {
        let n = now.bunches.len(); self.own.clear(); self.own.resize(n, [0.0; 3]); self.found.clear(); self.found.resize(n, NONE); self.hard.clear(); self.hard.resize(n, false); self.off.clear(); self.off.resize(n, 0.0); self.cameras.clear(); self.sure.clear(); self.pairs.clear();
        // What exists only once in both tells which of the game's cameras it was drawn with.
        let all = std::sync::Mutex::new(std::mem::take(&mut self.pairs)); share(now.bunches.chunks(PIECE * 2), |bunches| { let mut pairs = vec![]; for b in bunches {
            if b.kind != Kind::Textured || !(1..=8).contains(&was.keys.count(b.key)) { continue; } let v = now.of(b); if !mark(v).is_some_and(|m| !flat(m)) { continue; }
            let mut one = was.keys.of(b.key).map(|i| &was.bunches[i as usize]).filter(|o| same_paint(b.kind, was.of(o), v)); let (Some(o), None) = (one.next(), one.next()) else { continue };
            let (w, a, c) = (was.of(o), now.at(b), was.at(o)); let mut both = (0..v.len()).filter(|i| good(&v[*i], &w[*i])).map(|i| Pair { view: b.view, now: a[i], was: c[i] }); if let Some(p) = both.next() { pairs.push(p); } if let Some(p) = both.last() { pairs.push(p); }
        } all.hold().append(&mut pairs); }); self.pairs = all.into_inner().unwrap(); self.pairs.sort_unstable_by_key(|p| (p.view, p.now.map(f32::to_bits))); // whoever came first
        for (v, view) in now.views.iter().enumerate() {
            let count = self.pairs.iter().filter(|p| p.view == v as u32).count(); let few: Vec<Pair> = self.pairs.iter().filter(|p| p.view == v as u32).step_by(count / 500 + 1).copied().collect(); let mut best = (0, None);
            for eye in 0..2 { for late in 0..self.eyes.len() { for gap in 1..=2 {
                let (Some(n), Some(o)) = (self.eyes.get(late), self.eyes.get(late + gap)) else { continue }; let Some(c) = Camera::between(&n[eye], &o[eye], view.from) else { continue };
                let k = few.iter().filter(|p| apart(p.was, c.back(p.now)) < AGREE).count(); if k > best.0 { best = (k, Some(c)); }
            } } }
            self.cameras.push(best.1); self.sure.push(best.0 as u32);
        }
    }
    pub fn run(&mut self, was: &List, now: &List, mid: &mut Vec<Point>) {
        self.watch(was, now); let n = now.bunches.len();
        // Then all of them, by pieces for whoever is free.
        mid.resize(now.points.len(), Point::default()); self.marks.resize(now.points.len(), NONE); self.early.clear(); self.early.resize(n, NONE);
        let cameras = &self.cameras; let pieces = self.found.chunks_mut(PIECE).zip(self.own.chunks_mut(PIECE)).zip(self.hard.chunks_mut(PIECE)).zip(self.off.chunks_mut(PIECE)).zip(self.early.chunks_mut(PIECE)).zip(Spots::cut(now, mid, &mut self.marks));
        share(pieces, |(((((found, own), hard), off), early), mut to)| { find(was, now, to.k, cameras, found, own, hard, off); to.follow(was, now, found, hard, early); }); // at once: it is all still at hand
        self.lines(was, now); self.settle(was, now); self.words(was, now);
    }
    /// Takes back what cannot be. The same tile repeats along a wall: when one is cut differently at the edge of the view, the next
    /// one looks just like it. So each bunch of the picture before serves only once, for the one that moved the least; and what goes
    /// far by itself, with nothing around going the same way, was mistaken for something else.
    fn settle(&mut self, was: &List, now: &List) {
        self.claims.clear(); self.claims.resize(was.bunches.len(), NONE);
        for i in 0..self.found.len() { let o = self.found[i]; if o == NONE { continue; } let c = self.claims[o as usize]; let lose = if c == NONE { None } else if self.off[i] < self.off[c as usize] { Some(c as usize) } else { Some(i) }; if lose != Some(i) { self.claims[o as usize] = i as u32; } if let Some(l) = lose { self.found[l] = NONE; self.hard[l] = true; } }
        let n = self.found.len(); let mut lone = vec![];
        for i in 0..n {
            if self.found[i] == NONE || self.off[i] < FAST || was.keys.count(now.bunches[i].key) < 2 { continue; } let limit = self.off[i] * 0.3; let Some(k) = now.of(&now.bunches[i]).iter().position(|p| !flat(p) && !behind(p)) else { continue }; let p = now.at(&now.bunches[i])[k];
            if !(i.saturating_sub(8)..(i + 9).min(n)).any(|j| j != i && self.found[j] != NONE && self.off[j] > 0.0 && now.bunches[j].view == now.bunches[i].view && apart(add(p, self.own[i]), add(p, self.own[j])) < limit) { lone.push(i); }
        }
        for i in lone { let (b, o) = (&now.bunches[i], self.found[i]); if was.keys.of(b.key).any(|k| k != o && same_paint(b.kind, now.of(b), was.of(&was.bunches[k as usize]))) { self.found[i] = NONE; self.hard[i] = true; } }
    }
    /// Text that slides by more than half a letter: each letter would be taken for the nearest that looks like it. So the letters of
    /// a line choose their movement together, the one that suits most of them.
    fn lines(&mut self, was: &List, now: &List) {
        let at = |p: &Point| if p.q == 0.0 { [p.s, p.t] } else { [p.s / p.q, p.t / p.q] };
        // Cut out of its texture along both sides.
        let letter = |i: usize| { let v = now.of(&now.bunches[i]); (0..v.len()).all(|k| { let (a, b) = (at(&v[k]), at(&v[(k + 1) % v.len()])); let c = at(&v[(k + 2) % v.len()]); let same = |x: f32, y: f32| (x - y).abs() < 1e-3; [0, 1].iter().all(|j| same(a[*j], b[*j]) || same(b[*j], c[*j]) || same(a[*j], c[*j])) }) };
        let small = |b: &Bunch| b.n <= 6 && b.kind == Kind::Textured; let place = |l: &List, b: &Bunch| { let p = &l.points[b.at as usize]; [p.x, p.y] }; let mut i = 0; let mut last = (0, [0.0; 2]); self.claims.clear(); self.claims.resize(was.bunches.len(), NONE);
        let mut font: (u64, Vec<Glyph>) = (0, vec![]);
        while i < now.bunches.len() {
            let b = now.bunches[i]; if !small(&b) { i += 1; continue; } let mut n = 1; while let Some(c) = now.bunches.get(i + n) && n < 256 && c.key == b.key && small(c) { let (p, q) = (place(now, &now.bunches[i + n - 1]), place(now, c)); if (p[0] - q[0]).abs() > LETTER || (p[1] - q[1]).abs() > LETTER * 0.5 { break; } n += 1; }
            let line = i..i + n; i += n; if n < 6 && last.0 != b.key || !(6..=FONT).contains(&was.keys.count(b.key)) { continue; }
            let shift = |i: usize, o: u32| { let (p, q) = (place(now, &now.bunches[i]), place(was, &was.bunches[o as usize])); [q[0] - p[0], q[1] - p[1]] }; let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < ALIKE && (a[1] - b[1]).abs() < ALIKE;
            // Most are at rest in the world, or all go the same way already: nothing to say.
            let still = line.clone().filter(|i| self.found[*i] != NONE && self.off[*i] < STILL && !flat(&now.of(&now.bunches[*i])[0])).count(); if still * 10 >= n * 9 { continue; }
            let ways: Vec<Option<[f32; 2]>> = line.clone().map(|i| { let o = self.found[i]; (o != NONE).then(|| shift(i, o)) }).collect();
            let agree = |d: &[f32; 2]| ways.iter().flatten().filter(|e| near(*d, **e)).count(); let most = ways.iter().step_by(n.div_ceil(4)).flatten().map(|d| (agree(d), *d)).max_by_key(|m| m.0).unwrap_or_default(); if line.clone().filter(|i| !same_paint(b.kind, now.of(&now.bunches[*i]), now.of(&b))).count() * 3 < n * 2 || line.clone().filter(|i| letter(*i)).count() * 4 < n * 3 { continue; } if n >= 6 && most.0 == n { last = (b.key, most.1); continue; }
            if font.0 != b.key || font.1.is_empty() { font.0 = b.key; font.1.clear(); font.1.extend(was.keys.of(b.key).map(|o| { let p = &was.points[was.bunches[o as usize].at as usize]; Glyph { o, at: [p.x, p.y], piece: at(p) } })); }
            // The same letters, near enough.
            let glyphs = |i: usize| { let v = now.of(&now.bunches[i]); let (p, piece) = ([v[0].x, v[0].y], at(&v[0])); font.1.iter().filter(move |g| (g.piece[0] - piece[0]).abs() < 2e-3 && (g.piece[1] - piece[1]).abs() < 2e-3 && (g.at[0] - p[0]).abs() < SLIDE && (g.at[1] - p[1]).abs() < SLIDE && same_paint(Kind::Textured, v, was.of(&was.bunches[g.o as usize]))).map(move |g| (g.o, [g.at[0] - p[0], g.at[1] - p[1]])) };
            // Too short to tell: as the line before, which is the same text in another colour, or the one next to it.
            let way = if n < 6 { last.1 } else if most.0 * 10 >= n * 9 { most.1 } else {
                // A few letters say where they may come from; then the movement that most of them allow.
                let mut voters: Vec<Vec<[f32; 2]>> = line.clone().step_by(n.div_ceil(8)).map(|i| glyphs(i).map(|g| g.1).collect()).collect();
                voters.sort_by_key(|v| if v.is_empty() { usize::MAX } else { v.len() }); // the rarest letters first
                let votes = |d: [f32; 2]| voters.iter().filter(|v| v.iter().any(|e| near(d, *e))).count(); let mut best = (0, 0.0, [0.0; 2]); for d in voters.iter().take(5).filter(|v| v.len() <= 64).flatten() { let (k, far) = (votes(*d), d[0].hypot(d[1])); if k > best.0 || k == best.0 && far < best.1 { best = (k, far, *d); } }
                if last.0 == b.key && votes(last.1) * 3 >= voters.len() * 2 { last.1 } else if best.0 < 3 || best.0 * 3 < voters.len() * 2 || n < 12 && last.0 == b.key { last = (0, [0.0; 2]); continue; } else { best.2 }
            };
            last = (b.key, way); let mut next = NONE;
            for i in line {
                let v = now.of(&now.bunches[i]); let far = |d: [f32; 2]| (d[0] - way[0]).hypot(d[1] - way[1]); let unlike = |o: u32, d: [f32; 2]| if o == next { -1.0 } else { let w = &was.points[was.bunches[o as usize].at as usize]; far(d) + (0..3).map(|k| v[0].c[k].abs_diff(w.c[k]) as f32).sum::<f32>() * 0.02 };
                let o = glyphs(i).filter(|g| self.claims[g.0 as usize] == NONE && far(g.1) < ALIKE * 2.0).map(|g| (unlike(g.0, g.1), g.0)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|g| g.1);
                if let Some(o) = o { self.claims[o as usize] = i as u32; next = o + 1; } self.found[i] = o.unwrap_or(NONE); self.off[i] = 0.0; self.hard[i] = o.is_none_or(|o| !v.iter().zip(was.of(&was.bunches[o as usize])).all(|(p, q)| good(p, q) || flat(p)));
            }
        }
    }
    /// Letters and figures only move with their word: a figure that changes would otherwise be taken for the one next to it.
    fn words(&mut self, was: &List, now: &List) {
        let shift = |i: usize, o: u32| { let (p, q) = (now.of(&now.bunches[i])[0], was.of(&was.bunches[o as usize])[0]); [q.x - p.x, q.y - p.y] }; let mut lone = vec![];
        for (i, b) in now.bunches.iter().enumerate() {
            let o = self.found[i]; if o == NONE || b.n > 6 || b.kind != Kind::Textured || !flat(&now.of(b)[0]) { continue; } let d = shift(i, o); if d == [0.0; 2] { continue; }
            let v = now.of(b); let (mut next, mut with) = (false, false); let size = |v: &[Point]| { let (a, b) = v.iter().fold((v[0], v[0]), |(mut a, mut b), p| { a.x = a.x.min(p.x); a.y = a.y.min(p.y); b.x = b.x.max(p.x); b.y = b.y.max(p.y); (a, b) }); (b.x - a.x, b.y - a.y) }; let (new, old) = (size(v), size(was.of(&was.bunches[o as usize])));
            if (new.0 - old.0).abs() > 0.2 + new.0 * 0.05 || (new.1 - old.1).abs() > 0.2 + new.1 * 0.05 { lone.push(i); continue; }
            for k in i.saturating_sub(12)..(i + 13).min(now.bunches.len()) {
                let c = &now.bunches[k]; if k == i || c.key != b.key { continue; } let w = now.of(c); if w.iter().any(|p| v.iter().any(|q| (p.x, p.y) == (q.x, q.y) || (p.s, p.t) == (q.s, q.t))) { continue; } // the other half of the same letter, or its shadow
                next = true; if self.found[k] != NONE { let e = shift(k, self.found[k]); with |= (d[0] - e[0]).abs() < 0.4 && (d[1] - e[1]).abs() < 0.4; }
            }
            if next && !with { lone.push(i); }
        }
        for i in lone { self.found[i] = NONE; }
    }
}
/// In the order they were drawn: what follows one another mostly did so before, and what belongs to the same thing moves alike.
#[allow(clippy::too_many_arguments)]
fn find(was: &List, now: &List, from: usize, cameras: &[Option<Camera>], found: &mut [u32], own_: &mut [V3], hard: &mut [bool], off: &mut [f32]) {
    let mut next = NONE; let mut own = [0.0; 3]; let (mut view, mut camera) = (NONE, Camera::STILL);
    for (i, b) in now.bunches[from..].iter().take(found.len()).enumerate() {
        hard[i] = true; if b.kind == Kind::Shadow { continue; } if b.view != view { view = b.view; camera = cameras.get(view as usize).copied().flatten().unwrap_or(Camera::STILL); own = [0.0; 3]; } let (v, a) = (now.of(b), now.at(b)); let few = v.len().min(8);
        let back: [V3; 8] = std::array::from_fn(|k| if k < few { camera.back(a[k]) } else { [0.0; 3] });
        let fits = |o: u32, limit: f32| -> Option<f32> { let o = was.bunches.get(o as usize)?; if o.key != b.key { return None; } let w = was.of(o); let d = own_way(v, a, &back[..few], w, was.at(o), own); (d < limit && same_paint(b.kind, v, w)).then_some(d) };
        let mut best = (if v.first().is_some_and(flat) { LOST * 0.6 } else { LOST }, NONE); if let Some(d) = fits(next, LOST * 4.0) { best = (d * 0.25, next); }
        if best.0 > STILL * 0.25 && let Some(k) = v.iter().position(|p| flat(p) || !behind(p)) {
            let m = &v[k]; let (x, y) = if flat(m) || k >= few { (m.x, m.y) } else { (back[k][0] / back[k][2], back[k][1] / back[k][2]) }; let mut tried = 0;
            for (cells, size) in was.cells.iter().zip(CELLS) {
                let (x, y) = ((x / size).floor() as i32, (y / size).floor() as i32);
                'near: for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] { for o in cells.of(cell(b.key, x.saturating_add(dx), y.saturating_add(dy))) { tried += 1; if let Some(d) = fits(o, best.0) { best = (d, o); if d < 0.2 { break 'near; } } if tried > 40 { break 'near; } } }
                if best.0 < size * 0.7 { break; }
            }
            if tried == 0 && was.keys.count(b.key) <= 32 { for o in was.keys.of(b.key) { if let Some(d) = fits(o, best.0) { best = (d, o); } } }
        }
        if best.1 == NONE { continue; } found[i] = best.1; next = best.1 + 1; let o = &was.bunches[best.1 as usize]; let (w, c) = (was.of(o), was.at(o));
        if let Some(k) = (0..v.len()).find(|k| good(&v[*k], &w[*k])) { let back = camera.back(a[k]); own = sub(c[k], back); own_[i] = own; off[i] = apart(c[k], back); }
        hard[i] = !v.iter().zip(w).all(|(p, q)| good(p, q) || flat(p)) || spins(v, a, w, c).is_some();
    }
}
/// What spins fast (wheels) would shrink towards its middle, halfway: the way it goes as a whole, if so.
fn spins(v: &[Point], a: &[V3], w: &[Point], c: &[V3]) -> Option<V3> {
    unsafe {
        let (mut m, mut o, mut n) = (_mm_setzero_ps(), _mm_setzero_ps(), 0.0f32); for i in 0..v.len() { if good(&v[i], &w[i]) { m = _mm_add_ps(m, load3(&a[i])); o = _mm_add_ps(o, load3(&c[i])); n += 1.0; } } if n < 4.0 { return None; }
        let k = _mm_set1_ps(1.0 / n); m = _mm_mul_ps(m, k); o = _mm_mul_ps(o, k); let middle = _mm_setr_ps(256.0, 208.0, 0.0, 0.0); let weight = _mm_setr_ps(1.0, 1.0, 60000.0, 0.0);
        let size = |d: __m128| { let e = _mm_sub_ps(d, _mm_mul_ps(middle, _mm_shuffle_ps::<0xaa>(d, d))); let q = _mm_mul_ps(_mm_mul_ps(e, e), weight); _mm_cvtss_f32(_mm_add_ss(_mm_add_ss(q, _mm_shuffle_ps::<0x55>(q, q)), _mm_movehl_ps(q, q))) }; let (mut whole, mut half) = (0.0, 0.0);
        for i in 0..v.len() { if good(&v[i], &w[i]) { let (d, e) = (_mm_sub_ps(load3(&a[i]), m), _mm_sub_ps(load3(&c[i]), o)); whole += size(d) + size(e); half += size(_mm_add_ps(d, e)) * 0.5; } }
        (half < whole * 0.96).then(|| { let mut t = [0.0f32; 4]; _mm_storeu_ps(t.as_mut_ptr(), _mm_sub_ps(o, m)); [t[0], t[1], t[2]] })
    }
}
/// Where each point already placed was put, by its exact position: the game draws the same surface several times over (paint, then
/// shine), and neighbours share their edges. The same point must go to the same place each time.
#[derive(Default)]
struct Places { slots: Vec<(u32, u32)>, turn: u32 }
impl Places {
    const BITS: u32 = 17;
    #[inline] fn hash(p: &Point) -> u64 { ((p.x.to_bits() as u64 | (p.y.to_bits() as u64) << 32) ^ (p.z.to_bits() as u64) << 21).wrapping_mul(0x9e3779b97f4a7c15) }
    fn start(&mut self) { if self.slots.is_empty() { self.slots.resize(1 << Self::BITS, (0, 0)); } self.turn = self.turn.wrapping_add(1); if self.turn == 0 { self.slots.fill((0, 0)); self.turn = 1; } }
    /// The first point placed at that very position, or a free slot for this one.
    #[inline] fn of(&self, p: &Point, points: &[Point]) -> Result<usize, usize> {
        let mut at = (Self::hash(p) >> (64 - Self::BITS)) as usize;
        for _ in 0..64 { let (turn, i) = self.slots[at]; if turn != self.turn { return Err(at); } let o = &points[i as usize]; if o.x == p.x && o.y == p.y && o.z == p.z { return Ok(i as usize); } at = (at + 1) & ((1 << Self::BITS) - 1); } Err(usize::MAX)
    }
    #[inline] fn keep(&mut self, slot: usize, i: usize) { if slot != usize::MAX { self.slots[slot] = (self.turn, i as u32); } }
}
/// A point halfway between two places in space; its texture follows the perspective.
#[inline] fn halfway(p: &Point, now: V3, was: V3) -> Point {
    let mut o = *p; let m = mul(add(now, was), 0.5); if !(m[2] > 0.25) { return o; } screen(m, &mut o);
    if (p.q * now[2] - 1.0).abs() < 0.05 { let k = now[2] / m[2]; o.s *= k; o.t *= k; o.q *= k; } o
}
/// The point `p`, put where `k` is.
#[inline] fn at_place(p: &Point, k: &Point) -> Point { let mut o = *p; (o.x, o.y, o.z) = (k.x, k.y, k.z); let w = space(p)[2]; if (p.q * w - 1.0).abs() < 0.05 { let r = w / space(k)[2]; o.s *= r; o.t *= r; o.q *= r; } o }
fn tint(o: &mut Point, a: &Point, b: &Point) { o.c = unsafe { _mm_cvtsi128_si32(_mm_avg_epu8(_mm_cvtsi32_si128(i32::from_ne_bytes(a.c)), _mm_cvtsi32_si128(i32::from_ne_bytes(b.c)))) }.to_ne_bytes(); o.fog = (a.fog + b.fog) * 0.5; }
impl Matcher {
    /// For the portable mode: only what moves by itself is looked for, as `Habits` tells, and put in `mid` as `halfway` does. The still world follows from the
    /// camera alone, point by point of the picture (still.frag). told: what moved, and what did not.
    pub fn lightly(&mut self, was: &List, now: &mut List, mid: &mut Vec<Point>, told: &mut Vec<(u64, bool)>) -> bool {
        now.place(); let now = &*now; self.watch(was, now); mid.clear(); mid.extend_from_slice(&now.points); let known = self.sure.iter().any(|s| *s >= 6);
        for (v, c) in self.cameras.iter_mut().enumerate() { if self.sure[v] < 6 { *c = None; continue; } let Some(c) = c else { continue }; let mut d: Vec<f32> = self.pairs.iter().filter(|p| p.view == v as u32).map(|p| { let b = c.back(p.now); (b[0] / b[2] - p.now[0] / p.now[2]).hypot(b[1] / b[2] - p.now[1] / p.now[2]) }).collect(); let m = d.len() / 2; if *d.select_nth_unstable_by(m, f32::total_cmp).1 > CUT { return false; } }
        let cameras = &self.cameras; let pieces = self.found.chunks_mut(PIECE).zip(self.own.chunks_mut(PIECE)).zip(self.hard.chunks_mut(PIECE)).zip(self.off.chunks_mut(PIECE)).enumerate(); for (k, (((found, own), hard), off)) in pieces { find(was, now, k * PIECE, cameras, found, own, hard, off); }
        let mut votes: Map64<(u32, u32)> = Default::default(); // a few tiles of a wall are taken for one another: what is painted alike decides together
        for (i, b) in now.bunches.iter().enumerate() {
            let o = self.found[i]; let camera = self.camera(b.view); let (v, a) = (now.of(b), now.at(b)); let r = b.at as usize..(b.at + b.n) as usize; if v.iter().all(flat) { continue; }
            if o == NONE { if let Some(c) = camera { for (m, (p, a)) in mid[r].iter_mut().zip(v.iter().zip(a)) { if !flat(p) { *m = halfway(p, *a, add(c.back(*a), self.own[i.saturating_sub(1)])); } } } continue; } // new: with the world, or with what came just before
            let t = votes.entry(b.paint).or_insert((0, 0)); t.0 += b.n; if !known || camera.is_none() || self.off[i] > ITSELF { t.1 += b.n; } let (w, c) = (was.of(&was.bunches[o as usize]), was.at(&was.bunches[o as usize])); for (j, m) in mid[r].iter_mut().enumerate() { if good(&v[j], &w[j]) { *m = halfway(&v[j], a[j], c[j]); } }
        }
        told.extend(votes.iter().map(|(p, (all, moved))| (*p, moved * 3 > *all))); true
    }
    /// Puts in `mid` every point of `now`, halfway back to where it was in `was`. False: the two do not follow each other (another
    /// camera, another scene), and there is nothing to show in between.
    pub fn halfway(&mut self, was: &List, now: &mut List, mid: &mut Vec<Point>) -> bool {
        now.place(); let now = &*now; self.run(was, now, mid); let (mut solid, mut known) = (0, 0); for (b, f) in now.bunches.iter().zip(&self.found) { if b.kind == Kind::Textured && b.n > 3 { solid += 1; known += (*f != NONE) as usize; } } if known * 2 < solid { return false; }
        for (v, c) in self.cameras.iter().enumerate() { let Some(c) = c else { continue }; let mut d: Vec<f32> = self.pairs.iter().filter(|p| p.view == v as u32).step_by(7).map(|p| { let b = c.back(p.now); (b[0] / b[2] - p.now[0] / p.now[2]).hypot(b[1] / b[2] - p.now[1] / p.now[2]) }).collect(); if d.len() > 4 { let m = d.len() / 2; if *d.select_nth_unstable_by(m, f32::total_cmp).1 > CUT { return false; } } }
        // The points of what needs thought; the rest only has to say where it put those.
        self.sieve.clear(); self.sieve.resize(1 << (Self::SIEVE - 6), 0); for (b, h) in now.bunches.iter().zip(&self.hard) { if *h { for p in now.of(b) { let k = Places::hash(p) >> (64 - Self::SIEVE); self.sieve[(k >> 6) as usize] |= 1 << (k & 63); } } }
        self.places.start(); let told = std::sync::Mutex::new(vec![]); let mut marks = std::mem::take(&mut self.marks); let me = &*self;
        let shades = Shades::new(was, now, self); let mut groups = vec![]; let mut i = 0;
        while i < now.bunches.len() { let b = &now.bunches[i]; if b.kind != Kind::Shadow { i += 1; continue; } let n = now.bunches[i..].iter().take(Shades::GROUP).take_while(|o| o.kind == Kind::Shadow && o.view == b.view).count(); if let Some(c) = self.camera(b.view) { groups.push((i..i + n, c, vec![])); } i += n; }
        share(groups.chunks_mut(8).map(Part::Shadows).chain(Spots::cut(now, mid, &mut marks).into_iter().map(Part::Points)), |p| match p { // the longest first
            Part::Shadows(groups) => { let mut last = [0.0; 3]; for (group, c, to) in groups { shades.look(now, group.clone(), c, &mut last, to); } }
            Part::Points(mut to) => { let some = to.settle(was, now, me); if !some.is_empty() { told.hold().push((to.k, some)); } }
        }); self.marks = marks;
        let mut told = told.into_inner().unwrap(); told.sort_unstable_by_key(|t| t.0);
        for i in told.iter().flat_map(|t| &t.1) { if let Err(slot) = self.places.of(&now.points[*i as usize], &now.points) { self.places.keep(slot, *i as usize); } }
        for (i, b) in now.bunches.iter().enumerate() { if self.hard[i] && self.found[i] != NONE { self.turn(i, b, was, now, mid); } }
        for (group, _, to) in &groups { Shades::place(now, group.clone(), to, &mut self.places, mid); }
        for (i, b) in now.bunches.iter().enumerate() {
            if self.found[i] != NONE || b.kind == Kind::Shadow { continue; } let camera = self.camera(b.view); let at = b.at as usize; let (v, a) = (now.of(b), now.at(b)); if v.iter().all(flat) { continue; }
            // The same surface as something already placed, or a neighbour? Then it moves with it; otherwise with the world.
            let (mut own, mut n) = ([0.0; 3], 0.0); let c = camera.unwrap_or(Camera::STILL);
            for (p, s) in v.iter().zip(a) { if flat(p) { continue; } if let Ok(k) = self.places.of(p, &now.points) && !flat(&mid[k]) { own = add(own, sub(sub(mul(space(&mid[k]), 2.0), *s), c.back(*s))); n += 1.0; } }
            if n > 0.0 { own = mul(own, 1.0 / n); } else if camera.is_none() { continue; }
            for (j, p) in v.iter().enumerate() { if flat(p) { continue; } match self.places.of(p, &now.points) { Ok(k) => mid[at + j] = at_place(p, &mid[k]), Err(slot) => { mid[at + j] = halfway(p, a[j], add(c.back(a[j]), own)); self.places.keep(slot, at + j); } } }
        }
        true
    }
    /// The game no longer draws what has just left the view; halfway, a part of it still shows. So these pieces come from the picture
    /// before, a hair further away than they were: where the game did draw something, that is what one sees.
    pub fn leaving(&mut self, was: &List, now: &List, mid: &mut Vec<Point>) {
        self.gone.clear(); self.gone.resize(was.points.len(), NONE);
        let ways: Vec<Option<(Camera, [f32; 4])>> = was.views.iter().map(|v| { let i = now.views.iter().position(|n| n == v)?; Some((self.camera(i as u32)?.forth()?, v.area)) }).collect();
        for (i, b) in was.bunches.iter().enumerate() {
            if self.claims[i] != NONE || b.kind != Kind::Textured { continue; } let Some((camera, e)) = &ways[b.view as usize] else { continue }; let (v, a) = (was.of(b), was.at(b)); let out = |s: &V3| { let n = camera.back(*s); let (x, y) = (n[0] / n[2], n[1] / n[2]); n[2] <= 0.25 || x < e[0] || y < e[1] || x > e[2] || y > e[3] };
            if v.iter().any(flat) || !a.iter().any(out) { continue; }
            for (j, (p, s)) in v.iter().zip(a).enumerate() { let n = camera.back(*s); if (s[2] + n[2]) * 0.5 <= 0.25 { continue; } self.gone[b.at as usize + j] = mid.len() as u32; let mut m = halfway(p, *s, n); m.z *= 0.9995; mid.push(m); }
        }
    }
    const SIEVE: u32 = 18;
    /// One that spins, or that was partly out of sight.
    fn turn(&mut self, i: usize, b: &Bunch, was: &List, now: &List, mid: &mut [Point]) {
        let o = &was.bunches[self.found[i] as usize]; let (v, a, w, c) = (now.of(b), now.at(b), was.of(o), was.at(o)); let spin = spins(v, a, w, c); let camera = self.camera(b.view).unwrap_or(Camera::STILL);
        for j in 0..v.len() {
            let (p, q) = (&v[j], &w[j]); let k = b.at as usize + j;
            if flat(p) { if flat(q) { mid[k].x = (p.x + q.x) * 0.5; mid[k].y = (p.y + q.y) * 0.5; } } else { match self.places.of(p, &now.points) { Ok(o) => mid[k] = at_place(p, &mid[o]), Err(slot) => { let to = if let Some(way) = spin { add(a[j], way) } else if good(p, q) { c[j] } else { add(camera.back(a[j]), self.own[i]) }; mid[k] = halfway(p, a[j], to); self.places.keep(slot, k); } } } tint(&mut mid[k], p, q);
        }
    }
}
/// The points of one piece of the bunches, which start with number `k`: where they go halfway, and their marks. first: which point comes first.
struct Spots<'a> { k: usize, first: usize, mid: &'a mut [Point], marks: &'a mut [u32] }
impl<'a> Spots<'a> {
    fn cut(now: &List, mut mid: &'a mut [Point], mut marks: &'a mut [u32]) -> Vec<Spots<'a>> {
        let mut first = 0; (0..now.bunches.len()).step_by(PIECE).map(|k| { let end = now.bunches.get(k + PIECE).map_or(now.points.len(), |b| b.at as usize); let (a, b) = std::mem::take(&mut mid).split_at_mut(end - first); let (c, d) = std::mem::take(&mut marks).split_at_mut(end - first); (mid, marks) = (b, d); let s = Spots { k, first, mid: a, marks: c }; first = end; s }).collect()
    }
    /// What was found, all of it, goes halfway back to where it was; the rest stays where it is for now.
    fn follow(&mut self, was: &List, now: &List, found: &[u32], hard: &[bool], early: &mut [u32]) {
        self.mid.copy_from_slice(&now.points[self.first..][..self.mid.len()]); self.marks.fill(NONE); for (i, e) in early.iter_mut().enumerate() { if found[i] != NONE && !hard[i] { *e = found[i]; self.one(&now.bunches[self.k + i], *e, was, now); } }
    }
    /// A bunch that was found, all of it: each point goes halfway back to its own former place.
    fn one(&mut self, b: &Bunch, o: u32, was: &List, now: &List) {
        let o = &was.bunches[o as usize]; let (v, a, w, c) = (now.of(b), now.at(b), was.of(o), was.at(o)); let at = b.at as usize - self.first; let (mid, marks) = (&mut self.mid[at..][..v.len()], &mut self.marks[at..][..v.len()]);
        for j in 0..v.len() {
            let (p, q) = (&v[j], &w[j]); let m = &mut mid[j]; if flat(p) { if flat(q) { m.x = (p.x + q.x) * 0.5; m.y = (p.y + q.y) * 0.5; } } else { *m = halfway(p, a[j], c[j]); marks[j] = (Places::hash(p) >> (64 - Matcher::SIEVE)) as u32; } tint(m, p, q);
        }
    }
    /// Now that all is settled: does again those that changed their mind, and returns the points that others need to know of.
    fn settle(&mut self, was: &List, now: &List, m: &Matcher) -> Vec<u32> {
        let n = (now.bunches.len() - self.k).min(PIECE); for i in self.k..self.k + n {
            let o = if m.hard[i] { NONE } else { m.found[i] }; if o == m.early[i] { continue; }
            let b = &now.bunches[i]; let r = b.at as usize - self.first..(b.at + b.n) as usize - self.first; self.mid[r.clone()].copy_from_slice(now.of(b)); self.marks[r].fill(NONE); if o != NONE { self.one(b, o, was, now); }
        }
        self.marks.iter().enumerate().filter(|(_, k)| **k != NONE && m.sieve[(**k >> 6) as usize] >> (**k & 63) & 1 != 0).map(|(i, _)| (self.first + i) as u32).collect()
    }
}
/// A piece of what `halfway` shares once all is settled.
enum Part<'a, 'b> { Points(Spots<'a>), Shadows(&'b mut [(std::ops::Range<usize>, Camera, Vec<V3>)]) }
/// If half of the still world moved further than that on the screen, it is another shot (console pixels).
const CUT: f32 = 110.0;
/// The volumes of the shadows. Their outline is computed anew for each picture, so that there is nothing to recognise; but they move
/// with what casts them: of all the movements seen in the picture, theirs is the one that brings them onto the former volumes.
struct Shades<'a> { cells: &'a Map64<Vec<V3>>, ways: Vec<Vec<V3>> }
impl<'a> Shades<'a> {
    const CELL: f32 = 4.0;
    /// Console pixels.
    const NEAR: f32 = 3.0;
    /// This many bunches are taken to belong to the same thing.
    const GROUP: usize = 24;
    fn key(view: u64, p: V3) -> (u64, i32, i32) { (view, (p[0] / p[2] / Self::CELL).floor() as i32, (p[1] / p[2] / Self::CELL).floor() as i32) }
    fn new(was: &'a List, now: &List, m: &Matcher) -> Shades<'a> {
        let mut s = Shades { cells: &was.shadows, ways: vec![vec![[0.0; 3]]; now.views.len()] }; if !now.bunches.iter().any(|b| b.kind == Kind::Shadow) { return s; }
        for (i, b) in now.bunches.iter().enumerate() { // the movements of all that is not still
            if m.found[i] == NONE || b.n < 4 || m.own[i] == [0.0; 3] { continue; } let Some(p) = mark(now.of(b)).filter(|p| !flat(p)).map(space) else { continue }; let w = &mut s.ways[b.view as usize]; if w.len() < 24 && p[2] < 600.0 && w.iter().all(|o| apart(p, add(p, sub(*o, m.own[i]))) > 1.5) { w.push(m.own[i]); }
        }
        s
    }
    fn nearest(&self, view: u64, p: V3) -> Option<(f32, V3)> {
        let i = 1.0 / p[2]; let at = |v: f32| (v / Self::CELL).floor() as i32; let (x, y) = (p[0] * i, p[1] * i); let mut best: Option<(f32, V3)> = None;
        for cx in at(x - Self::NEAR)..=at(x + Self::NEAR) { for cy in at(y - Self::NEAR)..=at(y + Self::NEAR) { if let Some(c) = self.cells.get(&cell(view, cx, cy)) { for o in c { let d = apart(p, *o); if d < Self::NEAR && best.is_none_or(|b| d < b.0) { best = Some((d, *o)); } } } } } best
    }
    /// Where each point of these bunches was. last: the movement of the ones before, tried first.
    fn look(&self, now: &List, group: std::ops::Range<usize>, c: &Camera, last: &mut V3, to: &mut Vec<V3>) {
        let first = &now.bunches[group.start]; let part = now.views[first.view as usize].part; let all = &now.bunches[group]; let end = all.last().map_or(first, |b| b); let v = first.at as usize..(end.at + end.n) as usize;
        let some: Vec<V3> = v.clone().step_by(v.len() / 12 + 1).filter(|i| !flat(&now.points[*i])).map(|i| c.back(now.spaces[i])).collect(); let miss = |way: &V3, most: f32| { let mut sum = 0.0; for p in &some { sum += self.nearest(part, add(*p, *way)).map_or(Self::NEAR, |n| n.0); if sum >= most { break; } } sum }; // no need to know by how much it is worse
        let mut best = (miss(last, f32::MAX), *last); if best.0 > some.len() as f32 * 0.5 { best.0 *= 0.8; for w in &self.ways[first.view as usize] { let m = miss(w, best.0); if m < best.0 { best = (m, *w); } } } *last = best.1;
        for b in all { for i in b.at as usize..(b.at + b.n) as usize { to.push(if flat(&now.points[i]) { [0.0; 3] } else { let t = add(c.back(now.spaces[i]), best.1); self.nearest(part, t).map_or(t, |n| n.1) }); } }
    }
    fn place(now: &List, group: std::ops::Range<usize>, to: &[V3], places: &mut Places, mid: &mut [Point]) {
        let mut to = to.iter(); for b in &now.bunches[group] { for i in b.at as usize..(b.at + b.n) as usize {
            let (p, Some(t)) = (&now.points[i], to.next()) else { return }; if flat(p) { continue; } match places.of(p, &now.points) { Ok(k) => mid[i] = at_place(p, &mid[k]), Err(slot) => { mid[i] = halfway(p, now.spaces[i], *t); places.keep(slot, i); } }
            if p.q == 1.0 { mid[i].s = p.s + (mid[i].x - p.x) / 512.0; mid[i].t = p.t + (mid[i].y - p.y) / 512.0; } // they show the picture itself, at the same spot
        } }
    }
}
/// How far a bunch would have moved by itself, or away from the thing it seems to belong to, or on the screen: the smallest. back: where its points
/// would have been, if still.
fn own_way(now: &[Point], here: &[V3], back: &[V3], was: &[Point], old: &[V3], own: V3) -> f32 {
    let mut n = 0.0f32; unsafe {
        let own = load3(&own); let mut all = _mm_setzero_ps(); // the three distances at once: if still, with the others, held to the screen
        for (i, b) in back.iter().enumerate() {
            let (p, q) = (&now[i], &was[i]); if flat(p) != flat(q) || behind(p) != behind(q) { all = _mm_add_ps(all, _mm_set1_ps(4.0)); continue; } if behind(p) && !flat(p) { continue; }
            let tint = _mm_set1_ps(hues(&p.c, &q.c) * 0.01); n += 1.0; if flat(p) { all = _mm_add_ps(all, _mm_add_ps(_mm_set1_ps((p.x - q.x).hypot(p.y - q.y)), tint)); continue; }
            let o = &old[i]; let a = load3(o); let b = load3(b); let (d, e, f) = (_mm_sub_ps(a, b), _mm_sub_ps(a, _mm_add_ps(b, own)), _mm_sub_ps(a, load3(&here[i]))); let k = 1.0 / o[2].abs().max(1e-6); let (x, y, k) = (_mm_set1_ps(o[0] * k), _mm_set1_ps(o[1] * k), _mm_set1_ps(k));
            let (l, h) = (_mm_unpacklo_ps(d, e), _mm_unpackhi_ps(d, e)); let (dx, dy, dz) = (_mm_movelh_ps(l, f), _mm_shuffle_ps::<0x5e>(l, f), _mm_movelh_ps(h, _mm_shuffle_ps::<0xaa>(f, f)));
            let z = _mm_mul_ps(dz, k); let (dx, dy) = (_mm_sub_ps(_mm_mul_ps(dx, k), _mm_mul_ps(x, z)), _mm_sub_ps(_mm_mul_ps(dy, k), _mm_mul_ps(y, z)));
            all = _mm_add_ps(all, _mm_add_ps(_mm_sqrt_ps(_mm_add_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)), _mm_mul_ps(_mm_mul_ps(z, z), _mm_set1_ps(40000.0)))), tint));
        }
        let mut v = [0.0f32; 4]; _mm_storeu_ps(v.as_mut_ptr(), all); v[0].min(v[1]).min(v[2]) / n.max(1.0)
    }
}
