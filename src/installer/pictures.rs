//! The installer's pictures, read and drawn by the processor alone: JPEG for the artworks, PNG for the logo, SVG for the icons.
use crate::core::locks::Hold;
use std::sync::OnceLock;
/// Colours already multiplied by how opaque they are.
pub struct Picture { pub w: usize, pub h: usize, pub dots: Vec<[u8; 4]> }
pub const ARTS: usize = 3;
pub fn art(i: usize) -> &'static Picture {
    static A: [OnceLock<Picture>; ARTS] = [const { OnceLock::new() }; ARTS]; const FILES: [&[u8]; ARTS] = [include_bytes!("art/1.jpg"), include_bytes!("art/2.jpg"), include_bytes!("art/3.jpg")]; A[i].get_or_init(|| jpeg(FILES[i]).expect("artwork"))
}
pub fn logo() -> &'static Picture { static L: OnceLock<Picture> = OnceLock::new(); L.get_or_init(|| png(include_bytes!("art/logo.png")).expect("logo")) }
/// The icon supplied for the installer, kept in the executable and independent of the player's disc.
pub fn installer_icon() -> &'static Picture { static I: OnceLock<Picture> = OnceLock::new(); I.get_or_init(|| png(include_bytes!("art/icon-install.png")).expect("installer icon")) }
fn two(b: &[u8], o: usize) -> Option<usize> { Some((*b.get(o)? as usize) << 8 | *b.get(o + 1)? as usize) }
const ZIGZAG: [u8; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];
/// The bits of a scan, the first in the highest place.
struct Scan<'a> { b: &'a [u8], at: usize, bits: u32, n: u32 }
impl Scan<'_> {
    fn fill(&mut self) { while self.n <= 24 { let v = match self.b.get(self.at) { Some(0xff) if self.b.get(self.at + 1) != Some(&0) => 0, Some(0xff) => { self.at += 2; 0xff } Some(v) => { self.at += 1; *v } None => 0 }; self.bits |= (v as u32) << (24 - self.n); self.n += 8; } }
    fn symbol(&mut self, t: &[(u8, u8)]) -> Option<u8> { self.fill(); let (n, v) = *t.get((self.bits >> 16) as usize)?; if n == 0 { return None; } self.bits <<= n; self.n -= n as u32; Some(v) }
    fn number(&mut self, n: u32) -> i32 { if n == 0 { return 0; } self.fill(); let v = (self.bits >> (32 - n)) as i32; self.bits <<= n; self.n -= n; if v < 1 << (n - 1) { v - (1 << n) + 1 } else { v } }
}
/// The ordinary kind of JPEG (baseline), in colour.
pub fn jpeg(b: &[u8]) -> Option<Picture> {
    let mut quant = [[0f32; 64]; 4]; let mut codes: [Vec<(u8, u8)>; 32] = std::array::from_fn(|_| vec![]); let mut parts: Vec<[usize; 4]> = vec![]; let (mut w, mut h) = (0, 0); let mut o = 2; // parts: number, across, down, quantities
    let wave: [[f32; 8]; 8] = std::array::from_fn(|x| std::array::from_fn(|u| (if u == 0 { 0.5f32.sqrt() } else { 1.0 }) * 0.5 * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos()));
    loop {
        let (kind, n) = (*b.get(o + 1)?, two(b, o + 2)?); let s = b.get(o + 4..o + 2 + n)?; o += 2 + n;
        match kind {
            0xdb => { let mut s = s; while s.len() >= 65 { for i in 0..64 { quant[s[0] as usize & 3][ZIGZAG[i] as usize] = s[1 + i] as f32; } s = &s[65..]; } }
            0xc4 => { let mut s = s; while s.len() > 17 { let t = &mut codes[s[0] as usize & 31]; t.clear(); let mut v = 17; for len in 1..=16u8 { for _ in 0..s[len as usize] { t.resize(t.len() + (1 << (16 - len)), (len, *s.get(v)?)); v += 1; } } t.resize(65536, (0, 0)); s = &s[v..]; } }
            0xc0 | 0xc1 => { (h, w) = (two(s, 1)?, two(s, 3)?); for c in s.get(6..)?.chunks(3) { parts.push([c[0] as usize, c[1] as usize >> 4, c[1] as usize & 15, c[2] as usize & 3]); } if parts.len() != 3 { return None; } }
            0xc2 | 0xdd => return None,
            0xda => {
                let most = [1, 2].map(|k| parts.iter().map(|p| p[k]).max().unwrap_or(1).max(1)); let (across, down) = (w.div_ceil(8 * most[0]), h.div_ceil(8 * most[1])); let mut planes: Vec<Vec<f32>> = parts.iter().map(|p| vec![0.0; across * p[1] * 8 * down * p[2] * 8]).collect(); let mut last = [0i32; 3]; let mut scan = Scan { b, at: o, bits: 0, n: 0 };
                for my in 0..down { for mx in 0..across { for (k, p) in parts.iter().enumerate() {
                    let which = *s.get(2 + k * 2)? as usize; let (dc, ac, q) = (which >> 4, 16 + (which & 15), &quant[p[3]]);
                    for v in 0..p[2] { for u in 0..p[1] {
                        let mut c = [0f32; 64]; let n = scan.symbol(&codes[dc])? as u32; last[k] += scan.number(n); c[0] = last[k] as f32 * q[0]; let mut i = 1; while i < 64 { let rs = scan.symbol(&codes[ac])?; if rs == 0 { break; } i += rs as usize >> 4; if rs != 0xf0 { let z = *ZIGZAG.get(i)? as usize; c[z] = scan.number(rs as u32 & 15) as f32 * q[z]; } i += 1; }
                        let mut t = [0f32; 64]; for y in 0..8 { for x in 0..8 { t[y * 8 + x] = (0..8).map(|f| wave[x][f] * c[y * 8 + f]).sum(); } } let wide = across * p[1] * 8; let to = (my * p[2] + v) * 8 * wide + (mx * p[1] + u) * 8;
                        for y in 0..8 { for x in 0..8 { planes[k][to + y * wide + x] = (0..8).map(|f| wave[y][f] * t[f * 8 + x]).sum::<f32>() + 128.0; } }
                    } }
                } } }
                let mut dots = Vec::with_capacity(w * h); let of = |k: usize, x: usize, y: usize| { let p = &parts[k]; planes[k][y * p[2] / most[1] * across * p[1] * 8 + x * p[1] / most[0]] };
                for y in 0..h { for x in 0..w { let (l, cb, cr) = (of(0, x, y), of(1, x, y) - 128.0, of(2, x, y) - 128.0); let c = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u8; dots.push([c(l + 1.402 * cr), c(l - 0.344136 * cb - 0.714136 * cr), c(l + 1.772 * cb), 255]); } } return Some(Picture { w, h, dots });
            }
            _ => {}
        }
    }
}
/// What PNG packs its rows with (deflate), without its header.
pub fn inflate(b: &[u8]) -> Option<Vec<u8>> {
    struct Bits<'a> { b: &'a [u8], at: usize }
    impl Bits<'_> {
        fn bit(&mut self) -> Option<usize> { let v = *self.b.get(self.at >> 3)? as usize >> (self.at & 7) & 1; self.at += 1; Some(v) }
        fn take(&mut self, n: usize) -> Option<usize> { let mut v = 0; for i in 0..n { v |= self.bit()? << i; } Some(v) }
        fn symbol(&mut self, t: &([usize; 16], Vec<u16>)) -> Option<usize> { let (mut code, mut first, mut at) = (0, 0, 0); for n in 1..16 { code |= self.bit()?; let c = t.0[n]; if code < first + c { return Some(t.1[at + code - first] as usize); } at += c; first = (first + c) << 1; code <<= 1; } None }
    }
    fn table(l: &[u8]) -> ([usize; 16], Vec<u16>) { let mut n = [0; 16]; let mut v = vec![]; for k in 1..16u8 { for (i, x) in l.iter().enumerate() { if *x == k { n[k as usize] += 1; v.push(i as u16); } } } (n, v) }
    let mut r = Bits { b, at: 0 }; let mut o: Vec<u8> = vec![];
    loop {
        let end = r.bit()? == 1; let kind = r.take(2)?;
        if kind == 0 { let at = r.at.div_ceil(8); let n = *b.get(at)? as usize | (*b.get(at + 1)? as usize) << 8; o.extend(b.get(at + 4..at + 4 + n)?); r.at = (at + 4 + n) * 8; } else {
            let (long, far) = if kind == 1 { (table(&(0..288).map(|i| match i { 0..144 => 8, 144..256 => 9, 256..280 => 7, _ => 8 }).collect::<Vec<u8>>()), table(&[5; 30])) } else {
                let (nl, nf, nc) = (r.take(5)? + 257, r.take(5)? + 1, r.take(4)? + 4); let mut c = [0u8; 19]; for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(nc) { c[i] = r.take(3)? as u8; } let c = table(&c); let mut l: Vec<u8> = vec![];
                while l.len() < nl + nf { let (v, n) = match r.symbol(&c)? { 16 => (*l.last()?, 3 + r.take(2)?), 17 => (0, 3 + r.take(3)?), 18 => (0, 11 + r.take(7)?), v => (v as u8, 1) }; l.resize(l.len() + n, v); } (table(&l[..nl]), table(&l[nl..nl + nf]))
            };
            loop {
                let s = r.symbol(&long)?; if s < 256 { o.push(s as u8); continue; } if s == 256 { break; } let s = s - 257; let n = match s { 0..8 => s + 3, 28 => 258, _ => { let e = s / 4 - 1; (4 + s % 4 << e) + 3 + r.take(e)? } };
                let f = r.symbol(&far)?; let d = if f < 4 { f + 1 } else { let e = f / 2 - 1; (2 + f % 2 << e) + 1 + r.take(e)? }; let from = o.len().checked_sub(d)?; for i in 0..n { o.push(o[from + i]); }
            }
        } if end { return Some(o); }
    }
}
/// Eight bits per colour and transparency.
pub fn png(b: &[u8]) -> Option<Picture> {
    let (mut o, mut packed, mut w, mut h) = (8, vec![], 0, 0);
    loop { let n = two(b, o + 2)? | two(b, o)? << 16; let d = b.get(o + 8..o + 8 + n)?; match &b[o + 4..o + 8] { b"IHDR" => { (w, h) = (two(d, 2)?, two(d, 6)?); if d[8..13] != [8, 6, 0, 0, 0] { return None; } } b"IDAT" => packed.extend(d), b"IEND" => break, _ => {} } o += 12 + n; }
    let raw = inflate(packed.get(2..)?)?; let line = w * 4; let mut old = vec![0u8; line]; let mut dots = Vec::with_capacity(w * h);
    for r in raw.chunks(line + 1).take(h) {
        let mut row = r[1..].to_vec(); for i in 0..line { let (a, u, c) = (if i > 3 { row[i - 4] } else { 0 }, old[i], if i > 3 { old[i - 4] } else { 0 }); let p = match r[0] { 0 => 0, 1 => a, 2 => u, 3 => ((a as u16 + u as u16) / 2) as u8, _ => { let (x, y, z) = (a as i32, u as i32, c as i32); let (pa, pb, pc) = ((y - z).abs(), (x - z).abs(), (x + y - 2 * z).abs()); if pa <= pb && pa <= pc { a } else if pb <= pc { u } else { c } } }; row[i] = row[i].wrapping_add(p); }
        for d in row.chunks(4) { let m = |v: u8| (v as u32 * d[3] as u32 / 255) as u8; dots.push([m(d[0]), m(d[1]), m(d[2]), d[3]]); } old = row;
    } Some(Picture { w, h, dots })
}
fn mix(a: u32, b: u32, t: u32) -> u32 { let (r, g) = (a & 0xff00ff, a >> 8 & 0xff00ff); let (x, y) = (b & 0xff00ff, b >> 8 & 0xff00ff); ((r * (256 - t) + x * t) >> 8 & 0xff00ff) | ((g * (256 - t) + y * t) & 0xff00ff00) }
/// From one picture to another; t: 0 to 1.
pub fn blend(to: &mut Vec<u32>, a: &[u32], b: &[u32], t: f32) { let t = (t.clamp(0.0, 1.0) * 256.0) as u32; to.clear(); to.extend(a.iter().zip(b).map(|(a, b)| mix(*a, *b, t))); }
/// An artwork over the whole window, whatever its shape, darkened by `shade`: for a place in the drawing (see overlay.rs), a colour and how much of it. up: how far it is moved up in the drawing, its last row going on below.
pub fn backdrop(p: &Picture, w: usize, h: usize, up: f32, shade: &(dyn Fn(f32, f32) -> (u32, f32) + Sync)) -> Vec<u32> {
    let mut o = vec![0u32; w * h]; if o.is_empty() { return o; } let k = (p.w as f32 / w as f32).min(p.h as f32 / h as f32); let (x0, y0) = ((p.w as f32 - w as f32 * k) / 2.0, (p.h as f32 - h as f32 * k) / 2.0); let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8); let rows = h.div_ceil(n);
    let place = |v: f32, most: usize| { let v = v.clamp(0.0, most as f32 - 1.001); (v as usize, ((v - v.floor()) * 256.0) as u32) }; let of = |x: usize, y: usize| { let [r, g, b, _] = p.dots[y * p.w + x]; (r as u32) << 16 | (g as u32) << 8 | b as u32 }; let one = 1080.0 / h as f32;
    std::thread::scope(|s| for (i, part) in o.chunks_mut(rows * w).enumerate() { s.spawn(move || for (j, row) in part.chunks_mut(w).enumerate() {
        let y = (i * rows + j) as f32 + 0.5; let (v, fv) = place(y0 + (y + up / one) * k - 0.5, p.h);
        for (x, d) in row.iter_mut().enumerate() { let x = x as f32 + 0.5; let (u, fu) = place(x0 + x * k - 0.5, p.w); let c = mix(mix(of(u, v), of(u + 1, v), fu), mix(of(u, v + 1), of(u + 1, v + 1), fu), fv); let (color, much) = shade((x - w as f32 / 2.0) * one, y * one); *d = mix(c, color, (much.clamp(0.0, 1.0) * 256.0) as u32); }
    }); }); o
}
/// A picture `wide` across in the drawing, its left top corner at x, y; made smaller by averages.
pub fn place(p: &Picture, x: f32, y: f32, wide: f32, to: &mut [u32], w: usize, h: usize) {
    let k = h as f32 / 1080.0; let (x, y, step) = ((x * k + w as f32 / 2.0).round(), (y * k).round(), p.w as f32 / (wide * k).max(1.0)); let (nw, nh) = ((p.w as f32 / step) as usize, (p.h as f32 / step) as usize);
    for j in 0..nh { for i in 0..nw {
        let (px, py) = (x as i32 + i as i32, y as i32 + j as i32); if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 { continue; } let (mut s, mut n) = ([0f32; 4], 0.0); let (a, b, c, d) = (i as f32 * step, (i + 1) as f32 * step, j as f32 * step, (j + 1) as f32 * step);
        for v in c as usize..(d.ceil() as usize).min(p.h) { let fv = d.min(v as f32 + 1.0) - c.max(v as f32); for u in a as usize..(b.ceil() as usize).min(p.w) { let f = fv * (b.min(u as f32 + 1.0) - a.max(u as f32)); n += f; for (s, q) in s.iter_mut().zip(p.dots[v * p.w + u]) { *s += q as f32 * f; } } }
        if n > 0.0 { over(&mut to[py as usize * w + px as usize], [s[0] / n, s[1] / n, s[2] / n], 1.0 - s[3] / n / 255.0); }
    } }
}
fn over(d: &mut u32, c: [f32; 3], keep: f32) { let mut o = 0; for (i, c) in c.iter().enumerate() { o = o << 8 | (c + (*d >> (16 - 8 * i) & 255) as f32 * keep + 0.5).clamp(0.0, 255.0) as u32; } *d = o; }
/// An icon: lines of one thickness with round ends, in a square of 24.
pub struct Icon { lines: Vec<[f32; 4]>, thick: f32 }
macro_rules! icons { ($($n:ident $f:literal),*) => { #[derive(Clone, Copy, PartialEq, Debug)] pub enum Sign { $($n),* } impl Sign { fn text(self) -> &'static str { match self { $(Sign::$n => include_str!(concat!("icons/", $f, ".svg"))),* } } } } }
icons!(System "system", Processor "processor", Memory "memory", Storage "storage", Graphics "graphics", Screen "screen", Sound "sound", Bar "bar", Dlss "dlss", Check "check", Disc "disc", Cross "cross", Alert "alert", Up "up", Down "down", Desk "desk", Laptop "laptop", Hand "hand", Info "info", Folder "folder", Nvme "nvme", Ssd "ssd", Hard "hard", Usb "usb", Card "card");
/// Reads what the icons use of SVG: paths of M, L, H, V, C and Z, circles and rectangles.
fn svg(t: &str) -> Option<Icon> {
    let mut lines: Vec<[f32; 4]> = vec![]; let mut thick = 1.0;
    for tag in t.split('<').skip(1) {
        let of = |n: &str| -> Option<&str> { tag.split_once(&format!(" {n}=\""))?.1.split('"').next() }; let v = |n: &str| of(n).and_then(|v| v.parse::<f32>().ok()); if let Some(v) = v("stroke-width") { thick = v; }
        let mut round = |x: f32, y: f32, r: f32, from: usize, to: usize| for i in from..to { let a = |i: usize| (i as f32 * std::f32::consts::PI / 16.0).sin_cos(); let ((s, c), (t, d)) = (a(i), a(i + 1)); lines.push([x + r * c, y + r * s, x + r * d, y + r * t]); };
        if tag.starts_with("circle") { round(v("cx")?, v("cy")?, v("r")?, 0, 32); }
        else if tag.starts_with("rect") { let (x, y, r) = (v("x")?, v("y")?, v("rx").unwrap_or(0.0)); let (x1, y1) = (x + v("width")?, y + v("height")?); round(x1 - r, y1 - r, r, 0, 8); round(x + r, y1 - r, r, 8, 16); round(x + r, y + r, r, 16, 24); round(x1 - r, y + r, r, 24, 32); lines.extend([[x + r, y, x1 - r, y], [x + r, y1, x1 - r, y1], [x, y + r, x, y1 - r], [x1, y + r, x1, y1 - r]]); }
        else if tag.starts_with("path") {
            let mut words: Vec<String> = vec![]; for c in of("d")?.chars() { match c { 'a'..='z' | 'A'..='Z' => words.push(c.into()), ' ' | ',' => words.push(String::new()), '-' => words.push("-".into()), _ => { if words.last().is_none_or(|w| w.starts_with(char::is_alphabetic)) { words.push(String::new()); } words.last_mut()?.push(c); } } } words.retain(|w| !w.is_empty());
            let (mut x, mut y, mut first, mut order, mut i) = (0.0f32, 0.0f32, (0.0, 0.0), 'M', 0);
            while i < words.len() {
                if words[i].starts_with(char::is_alphabetic) { order = words[i].chars().next()?; i += 1; if order == 'z' { lines.push([x, y, first.0, first.1]); (x, y) = first; continue; } } let mut n = || { let v = words.get(i)?.parse::<f32>().ok(); i += 1; v }; let (bx, by) = if order.is_lowercase() { (x, y) } else { (0.0, 0.0) }; let (ox, oy) = (x, y);
                match order.to_ascii_lowercase() {
                    'm' => { (x, y) = (bx + n()?, by + n()?); first = (x, y); order = if order == 'm' { 'l' } else { 'L' }; continue; } 'l' => (x, y) = (bx + n()?, by + n()?), 'h' => x = bx + n()?, 'v' => y = by + n()?,
                    'c' => { let p = [(ox, oy), (bx + n()?, by + n()?), (bx + n()?, by + n()?), (bx + n()?, by + n()?)]; let at = |t: f32| { let s = 1.0 - t; let k = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]; (0..4).fold((0.0, 0.0), |a, i| (a.0 + k[i] * p[i].0, a.1 + k[i] * p[i].1)) }; for i in 0..12 { let (a, b) = (at(i as f32 / 12.0), at((i + 1) as f32 / 12.0)); lines.push([a.0, a.1, b.0, b.1]); } (x, y) = p[3]; continue; } _ => return None,
                } lines.push([ox, oy, x, y]);
            }
        }
    } Some(Icon { lines, thick })
}
/// A ring that shows shares of a whole, from the top and clockwise; what they leave is of the last colour. x, y: its middle.
pub fn ring(x: f32, y: f32, radius: f32, thick: f32, shares: &[(f32, [f32; 4])], to: &mut [u32], w: usize, h: usize) {
    let Some(last) = shares.last() else { return }; let k = h as f32 / 1080.0; let (x, y, r, thick) = (x * k + w as f32 / 2.0, y * k, radius * k, thick * k); let tau = std::f32::consts::TAU;
    for py in (y - r - 1.0).max(0.0) as usize..((y + r + 1.0).max(0.0) as usize + 1).min(h) { for px in (x - r - 1.0).max(0.0) as usize..((x + r + 1.0).max(0.0) as usize + 1).min(w) {
        let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y); let d = dx.hypot(dy); let a = (r - d + 0.5).clamp(0.0, 1.0) * (d - r + thick + 0.5).clamp(0.0, 1.0); if a <= 0.0 { continue; }
        let at = dx.atan2(-dy).rem_euclid(tau) / tau; let one = 1.0 / (tau * d.max(1.0)); let mut c = last.1; let mut end = 0.0; let mut mixed = [0.0f32; 4]; let mut left = 1.0f32; for s in shares { end += s.0; let part = ((end - at) / one + 0.5).clamp(0.0, 1.0).min(left); for i in 0..4 { mixed[i] += s.1[i] * part; } left -= part; } for i in 0..4 { c[i] = mixed[i] + c[i] * left; }
        let a = a * c[3]; over(&mut to[py * w + px], [c[0] * 255.0 * a, c[1] * 255.0 * a, c[2] * 255.0 * a], 1.0 - a);
    } }
}
/// Draws an icon `size` across, its left top corner at x, y.
pub fn sign(s: Sign, x: f32, y: f32, size: f32, color: [f32; 4], to: &mut [u32], w: usize, h: usize) {
    static I: OnceLock<std::sync::Mutex<std::collections::HashMap<u8, Icon>>> = OnceLock::new(); let mut all = I.get_or_init(Default::default).hold(); let icon = all.entry(s as u8).or_insert_with(|| svg(s.text()).expect("icon"));
    let k = h as f32 / 1080.0; let (x, y, one) = (x * k + w as f32 / 2.0, y * k, size * k / 24.0); if one <= 0.0 { return; } let half = icon.thick * one / 2.0;
    for py in y.max(0.0) as usize..((y + size * k).ceil().max(0.0) as usize).min(h) { for px in x.max(0.0) as usize..((x + size * k).ceil().max(0.0) as usize).min(w) {
        let (u, v) = ((px as f32 + 0.5 - x) / one, (py as f32 + 0.5 - y) / one); let d = icon.lines.iter().fold(1e9f32, |d, l| { let (dx, dy) = (l[2] - l[0], l[3] - l[1]); let t = (((u - l[0]) * dx + (v - l[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0); d.min((u - l[0] - t * dx).hypot(v - l[1] - t * dy)) });
        let a = (half - d * one + 0.5).clamp(0.0, 1.0) * color[3]; if a > 0.0 { over(&mut to[py * w + px], [color[0] * 255.0 * a, color[1] * 255.0 * a, color[2] * 255.0 * a], 1.0 - a); }
    } }
}
/// The colour of a flag at a place, both from 0 to 1; in the order of `language::LANGUAGES`: the United Kingdom, France, Germany, Spain, Italy, Russia, Portugal.
fn cloth(i: usize, x: f32, y: f32) -> u32 {
    let third = |v: f32, c: [u32; 3]| c[((v * 3.0) as usize).min(2)]; const WHITE: u32 = 0xffffff;
    match i {
        0 => { const BLUE: u32 = 0x012169; const CRIMSON: u32 = 0xc8102e; let (u, v) = ((x - 0.5) * 60.0, (y - 0.5) * 40.0); if u.abs() < 3.4 || v.abs() < 3.4 { return CRIMSON; } if u.abs() < 5.8 || v.abs() < 5.8 { return WHITE; } // the crosses, then the diagonals, the red ones off their middle
            let (a, b) = (u * 40.0 - v * 60.0, u * 40.0 + v * 60.0); let n = 40.0f32.hypot(60.0); let (a, b) = (a / n, b / n); let turn = |d: f32, side: f32| { let d = d * side; if (0.0..2.4).contains(&d) { Some(CRIMSON) } else if d.abs() < 3.6 { Some(WHITE) } else { None } }; if u * v > 0.0 { turn(a, if u < 0.0 { -1.0 } else { 1.0 }) } else { turn(b, if u < 0.0 { -1.0 } else { 1.0 }) }.unwrap_or(BLUE) }
        1 => third(x, [0x002395, WHITE, 0xed2939]), 2 => third(y, [0x101010, 0xdd0000, 0xffce00]), 4 => third(x, [0x008c45, 0xf4f9ff, 0xcd212a]), 5 => third(y, [WHITE, 0x0039a6, 0xd52b1e]),
        3 => { if !(0.25..0.75).contains(&y) { return 0xaa151b; } let (u, v) = ((x - 0.33) * 1.5, y - 0.51); if u.abs() < 0.062 && (-0.10..0.11).contains(&v) { return if (v > 0.0) ^ (u > 0.0) { 0xaa151b } else { 0xd9a400 }; } if (0.075..0.10).contains(&u.abs()) && (-0.09..0.13).contains(&v) { return 0xc8c8c8; } if u.abs() < 0.05 && (-0.155..-0.10).contains(&v) { return 0xaa151b; } 0xf1bf00 }
        _ => { let (u, v) = ((x - 0.4) * 1.5, y - 0.5); let r = u.hypot(v); if u.abs() < 0.105 && v > -0.125 && v < 0.06 + (0.105f32.powi(2) - u * u).max(0.0).sqrt() * 0.75 { return if u.abs() < 0.068 && v > -0.085 && v < 0.035 + (0.068f32.powi(2) - u * u).max(0.0).sqrt() * 0.75 { if (u.abs() < 0.016 && v.abs() < 0.085) || (v.abs() < 0.017 && u.abs() < 0.055) { 0x003399 } else { WHITE } } else { 0xda291c }; } if (0.165..0.205).contains(&r) || r < 0.19 && ((u - v).abs() < 0.018 || (u + v).abs() < 0.018 || v.abs() < 0.016) { return 0xffe000; } if x < 0.4 { 0x046a38 } else { 0xda291c } }
    }
}
/// Draws a flag, three wide for two high, with a thin edge and round corners.
pub fn flag(i: usize, x: f32, y: f32, wide: f32, to: &mut [u32], w: usize, h: usize) {
    let k = h as f32 / 1080.0; let (x, y, fw, fh) = (x * k + w as f32 / 2.0, y * k, wide * k, wide * k / 1.5); let r = fh * 0.12; if fw < 1.0 { return; }
    for py in y.max(0.0) as usize..((y + fh).ceil().max(0.0) as usize).min(h) { for px in x.max(0.0) as usize..((x + fw).ceil().max(0.0) as usize).min(w) {
        let mut c = [0.0f32; 3]; for j in 0..16 { let v = cloth(i, ((px as f32 + (j % 4) as f32 * 0.25 + 0.125 - x) / fw).clamp(0.0, 1.0), ((py as f32 + (j / 4) as f32 * 0.25 + 0.125 - y) / fh).clamp(0.0, 1.0)); for (n, c) in c.iter_mut().enumerate() { *c += (v >> (16 - 8 * n) & 255) as f32 / 16.0; } }
        let (a, b) = ((px as f32 + 0.5 - x - fw / 2.0).abs() - fw / 2.0 + r, (py as f32 + 0.5 - y - fh / 2.0).abs() - fh / 2.0 + r); let d = r - a.max(0.0).hypot(b.max(0.0)) - a.max(b).min(0.0); let solid = (d + 0.5).clamp(0.0, 1.0); if solid <= 0.0 { continue; } let light = (1.0 - 0.35 * (1.0 - (d / (1.4 * k)).clamp(0.0, 1.0))) * solid; over(&mut to[py * w + px], c.map(|c| c * light), 1.0 - solid);
    } }
}
