//! Draws shapes by the processor: filled outlines, lines, discs and words, with smooth edges. The gamepads, their buttons and the keys are all drawn with it,
//! at the size they are shown, so that they stay sharp from 720p to 4K. Outlines are written as in SVG (M, L, H, V, C, Q, Z).
use crate::video::overlay::letter;
/// Colours are 0xAARRGGBB; without the first two figures, opaque.
pub type Tone = u32;
fn tone(c: Tone) -> [f32; 4] { let a = if c >> 24 == 0 { 255 } else { c >> 24 } as f32 / 255.0; let f = |s: u32| (c >> s & 255) as f32 / 255.0 * a; [f(16), f(8), f(0), a] }
/// A colour that lets what is behind show.
pub fn thin(c: Tone, a: f32) -> Tone { (c & 0xffffff) | ((a * 255.0) as u32).clamp(1, 255) << 24 }
pub struct Ink { pub w: usize, pub h: usize, dots: Vec<[f32; 4]>, k: f32, at: [f32; 2], both: bool }
type Line = Vec<[f32; 2]>;
/// The outline as straight pieces, and whether each is closed.
pub fn outline(d: &str) -> Vec<(Line, bool)> {
    let mut all: Vec<(Line, bool)> = vec![]; let (mut p, mut n) = ([0f32; 2], vec![]); let mut kind = ' '; let mut word = String::new();
    let mut act = |kind: char, n: &mut Vec<f32>, p: &mut [f32; 2]| {
        let step = match kind.to_ascii_uppercase() { 'M' | 'L' => 2, 'H' | 'V' => 1, 'Q' => 4, 'C' => 6, _ => 0 }; if kind.eq_ignore_ascii_case(&'Z') { if let Some(l) = all.last_mut() { l.1 = true; *p = l.0[0]; } n.clear(); return; } if step == 0 { return; }
        for (i, v) in n.chunks_exact(step).enumerate() {
            let from = if kind.is_lowercase() { *p } else { [0.0; 2] }; let at = |j: usize| [from[0] + v[j], from[1] + v[j + 1]];
            let to = match kind.to_ascii_uppercase() { 'H' => [from[0] + v[0], p[1]], 'V' => [p[0], from[1] + v[0]], _ => at(step - 2) };
            if kind.eq_ignore_ascii_case(&'M') && i == 0 { all.push((vec![to], false)); *p = to; continue; } let l = &mut all.last_mut().expect("a line begins with M").0; let a = *p;
            match kind.to_ascii_uppercase() {
                'Q' | 'C' => { let (b, c) = if step == 4 { let q = at(0); (std::array::from_fn(|i| a[i] + (q[i] - a[i]) * 2.0 / 3.0), std::array::from_fn(|i| to[i] + (q[i] - to[i]) * 2.0 / 3.0)) } else { (at(0), at(2)) }; for s in 1..=24 { let t = s as f32 / 24.0; let u = 1.0 - t; l.push(std::array::from_fn(|i: usize| u * u * u * a[i] + 3.0 * u * u * t * b[i] + 3.0 * u * t * t * c[i] + t * t * t * to[i])); } }
                _ => l.push(to),
            } *p = to;
        } n.clear();
    };
    for c in d.chars().chain(['Z', ' ']) {
        if c.is_ascii_digit() || c == '.' { word.push(c); continue; } if !word.is_empty() && word != "-" { n.push(word.parse().expect("a number")); word.clear(); }
        if c == '-' { word.push(c); } else if c.is_ascii_alphabetic() { act(kind, &mut n, &mut p); kind = c; }
    } all // the Z added at the end only makes what stands before it act
}
impl Ink {
    /// A picture of so many pixels; `tall`: how many units of the drawing its height is.
    pub fn new(w: usize, h: usize, tall: f32) -> Ink { Ink { w, h, dots: vec![[0.0; 4]; w * h], k: h as f32 / tall, at: [0.0; 2], both: false } }
    /// Where the drawing's zero is, in units.
    pub fn from(&mut self, x: f32, y: f32) -> &mut Self { self.at = [x, y]; self }
    /// Draws the next shapes twice, the second time as in a mirror.
    pub fn both(&mut self, on: bool) -> &mut Self { self.both = on; self }
    /// What `f` draws, moved to x, y and made `k` times as large.
    pub fn zoomed(&mut self, x: f32, y: f32, k: f32, f: impl FnOnce(&mut Ink)) { let (old, at) = (self.k, self.at); self.k *= k; self.at = [(at[0] + x) / k, (at[1] + y) / k]; f(self); self.k = old; self.at = at; }
    pub fn from_here(&mut self, x: f32, y: f32, f: impl FnOnce(&mut Ink)) { self.zoomed(x, y, 1.0, f); }
    fn put(&mut self, i: usize, c: [f32; 4], much: f32) { let d = &mut self.dots[i]; let keep = 1.0 - c[3] * much; for (d, c) in d.iter_mut().zip(c) { *d = c * much + *d * keep; } }
    fn placed(&self, l: &[(Line, bool)]) -> Vec<(Line, bool)> {
        let f = |side: f32| l.iter().map(move |(l, z)| (l.iter().map(|p| [(self.at[0] + p[0] * side) * self.k, (self.at[1] + p[1]) * self.k]).collect::<Line>(), *z)); let mut v: Vec<_> = f(1.0).collect(); if self.both { v.extend(f(-1.0)); } v
    }
    fn span(l: &[(Line, bool)], more: f32, w: usize, h: usize) -> Option<[usize; 4]> {
        let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]); for p in l.iter().flat_map(|l| &l.0) { for i in 0..2 { a[i] = a[i].min(p[i]); b[i] = b[i].max(p[i]); } } let f = |v: f32, n: usize| (v.max(0.0) as usize).min(n); let o = [f((a[0] - more).floor(), w), f((a[1] - more).floor(), h), f((b[0] + more).ceil(), w), f((b[1] + more).ceil(), h)]; (o[0] < o[2] && o[1] < o[3]).then_some(o)
    }
    /// How much of each pixel the shapes cover: exact, by the surface each side of the outline leaves to its right.
    fn cover(&self, l: &[(Line, bool)], [x0, y0, x1, y1]: [usize; 4]) -> Vec<f32> {
        let (w, h) = (x1 - x0, y1 - y0); let mut a = vec![0f32; (w + 2) * h]; let wide = w + 2;
        for (l, _) in l { for i in 0..l.len() {
            let (p, q) = (l[i], l[(i + 1) % l.len()]); let (p, q) = ([p[0] - x0 as f32, p[1] - y0 as f32], [q[0] - x0 as f32, q[1] - y0 as f32]); if p[1] == q[1] { continue; } let (way, p, q) = if p[1] < q[1] { (1.0, p, q) } else { (-1.0, q, p) }; let slope = (q[0] - p[0]) / (q[1] - p[1]); let mut x = p[0] - p[1].min(0.0) * slope;
            for y in p[1].max(0.0) as usize..(q[1].ceil().max(0.0) as usize).min(h) {
                let row = y * wide; let dy = (y as f32 + 1.0).min(q[1]) - (y as f32).max(p[1]); let next = x + slope * dy; let d = way * dy; let (l, r) = if x < next { (x, next) } else { (next, x) }; let (l, r) = (l.clamp(0.0, w as f32), r.clamp(0.0, w as f32)); x = next;
                let (li, ri) = (l.floor(), r.ceil()); let i = row + li as usize; if ri <= li + 1.0 { let m = (l + r) * 0.5 - li; a[i] += d - d * m; a[i + 1] += d * m; continue; }
                let s = 1.0 / (r - l); let f = 1.0 - (l - li); let first = 0.5 * s * f * f; let e = r - ri + 1.0; let last = 0.5 * s * e * e; a[i] += d * first; let n = (ri - li) as usize;
                if n == 2 { a[i + 1] += d * (1.0 - first - last); } else { let second = s * (1.5 - (l - li)); a[i + 1] += d * (second - first); for a in &mut a[i + 2..i + n - 1] { *a += d * s; } let before = second + (n as f32 - 3.0) * s; a[i + n - 1] += d * (1.0 - before - last); } a[i + n] += d * last;
            }
        } }
        let mut o = Vec::with_capacity(w * h); for r in a.chunks(wide) { let mut s = 0.0; for v in &r[..w] { s += v; o.push(s.abs().min(1.0)); } } o
    }
    /// Fills an outline, from one colour at its top to another at its bottom.
    pub fn fill(&mut self, d: &str, top: Tone, bottom: Tone) -> &mut Self { let l = outline(d); for l in l.chunks(l.len().max(1)) { let all = self.placed(l); for part in all.chunks(l.len()) { self.shape(part, top, bottom); } } self }
    fn shape(&mut self, l: &[(Line, bool)], top: Tone, bottom: Tone) {
        let Some(s @ [x0, y0, x1, y1]) = Self::span(l, 0.0, self.w, self.h) else { return }; let c = self.cover(l, s); let (a, b) = (tone(top), tone(bottom)); let w = x1 - x0; let tall = (y1 - y0) as f32;
        for y in y0..y1 { let t = (y - y0) as f32 / tall; let c1 = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t); for x in x0..x1 { let much = c[(y - y0) * w + x - x0]; if much > 0.0 { self.put(y * self.w + x, c1, much); } } }
    }
    /// Follows an outline with a pen whose tip is round.
    pub fn line(&mut self, d: &str, thick: f32, color: Tone) -> &mut Self { let l = self.placed(&outline(d)); self.pen(&l, thick, color); self }
    fn pen(&mut self, l: &[(Line, bool)], thick: f32, color: Tone) {
        let half = thick * self.k / 2.0; let Some([x0, y0, x1, y1]) = Self::span(l, half + 1.0, self.w, self.h) else { return }; let w = x1 - x0; let mut far = vec![f32::MAX; w * (y1 - y0)]; let c = tone(color);
        for (l, closed) in l { let n = l.len(); let last = if *closed { n } else { n.max(2) - 1 }; for i in 0..last {
            let (p, q) = (l[i], l[(i + 1) % n]); let d = [q[0] - p[0], q[1] - p[1]]; let long = d[0] * d[0] + d[1] * d[1]; let f = |v: f32, a: usize, b: usize| (v.max(a as f32) as usize).min(b); let (u0, u1) = (f(p[0].min(q[0]) - half - 1.0, x0, x1), f(p[0].max(q[0]) + half + 2.0, x0, x1)); let (v0, v1) = (f(p[1].min(q[1]) - half - 1.0, y0, y1), f(p[1].max(q[1]) + half + 2.0, y0, y1));
            for y in v0..v1 { for x in u0..u1 { let e = [x as f32 + 0.5 - p[0], y as f32 + 0.5 - p[1]]; let t = if long > 0.0 { ((e[0] * d[0] + e[1] * d[1]) / long).clamp(0.0, 1.0) } else { 0.0 }; let r = &mut far[(y - y0) * w + x - x0]; *r = r.min((e[0] - d[0] * t).hypot(e[1] - d[1] * t)); } }
        } }
        for y in y0..y1 { for x in x0..x1 { let much = (half - far[(y - y0) * w + x - x0] + 0.5).clamp(0.0, 1.0) * (half * 2.0).min(1.0); if much > 0.0 { self.put(y * self.w + x, c, much); } } }
    }
    /// An ellipse.
    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, top: Tone, bottom: Tone) -> &mut Self { let d = oval(x, y, rx, ry); self.fill(&d, top, bottom) }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, top: Tone, bottom: Tone) -> &mut Self { self.oval(x, y, r, r, top, bottom) }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, thick: f32, color: Tone) -> &mut Self { let d = oval(x, y, r, r); self.line(&d, thick, color) }
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Tone, bottom: Tone) -> &mut Self { let d = bar(x, y, w, h, r); self.fill(&d, top, bottom) }
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, color: Tone) -> &mut Self { let d = bar(x, y, w, h, r); self.line(&d, thick, color) }
    /// A word centred on x, whose capitals are `tall` and centred on y; no wider than `most`.
    pub fn word(&mut self, x: f32, y: f32, tall: f32, most: f32, color: Tone, t: &str) -> &mut Self {
        let wide = |tall: f32| t.chars().map(|c| letter(c).advance).sum::<f32>() * tall / CAPITAL; let tall = if wide(tall) > most { tall * most / wide(tall) } else { tall }; let c = tone(color); let k = tall / CAPITAL * self.k; let mut px = (self.at[0] + x) * self.k - wide(tall) * self.k / 2.0; let base = (self.at[1] + y) * self.k + tall * self.k / 2.0;
        for ch in t.chars() {
            let l = letter(ch); let (x0, y0, w, h) = (px + l.left * k, base - l.top * k, l.w * k, l.h * k); px += l.advance * k; if l.w <= 0.0 { continue; }
            for y in y0.max(0.0) as usize..((y0 + h).ceil().max(0.0) as usize).min(self.h) { for x in x0.max(0.0) as usize..((x0 + w).ceil().max(0.0) as usize).min(self.w) {
                let mut much = 0.0; for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] { let (u, v) = ((x as f32 + dx - x0) / k, (y as f32 + dy - y0) / k); if u < 0.0 || v < 0.0 || u > l.w || v > l.h { continue; } much += (l.far(u, v) * k * 2.0 + 0.5).clamp(0.0, 1.0) / 4.0; } if much > 0.0 { self.put(y * self.w + x, c, much); }
            } }
        } self
    }
    /// Red, green, blue and how opaque, the colours already multiplied by it.
    pub fn done(self) -> Vec<[u8; 4]> { self.dots.into_iter().map(|d| d.map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8)).collect() }
}
/// How tall a capital is in the letters' own picture.
const CAPITAL: f32 = 35.0;
pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> String { let (a, b) = (rx * 0.5523, ry * 0.5523); let (l, r, t, d) = (x - rx, x + rx, y - ry, y + ry); format!("M{l} {y}C{l} {} {} {t} {x} {t}C{} {t} {r} {} {r} {y}C{r} {} {} {d} {x} {d}C{} {d} {l} {} {l} {y}Z", y - b, x - a, x + a, y - b, y + b, x + a, x - a, y + b) }
pub fn bar(x: f32, y: f32, w: f32, h: f32, r: f32) -> String { let r = r.min(w / 2.0).min(h / 2.0); let k = r * 0.4477; let (x1, y1) = (x + w, y + h); format!("M{} {y}L{} {y}C{} {y} {x1} {} {x1} {}L{x1} {}C{x1} {} {} {y1} {} {y1}L{} {y1}C{} {y1} {x} {} {x} {}L{x} {}C{x} {} {} {y} {} {y}Z", x + r, x1 - r, x1 - k, y + k, y + r, y1 - r, y1 - k, x1 - k, x1 - r, x + r, x + k, y1 - k, y1 - r, y + r, y + k, x + k, x + r) }
