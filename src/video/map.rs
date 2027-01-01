//! The little map of the track, drawn afresh from its outlines like the letters (see `fonts`). On the disc it is a picture of 128 points
//! across: a grey road, a black line around it and the coloured start. Each point tells how much of it each of the three covers, which
//! is what their outlines are found again from. Colours, places and shapes are those of the picture; only the steps are gone. The arrows on
//! it, white with a black line, are drawn the same way.
use super::fonts;
/// Points drawn for one of the original.
pub const FINE: usize = 8;
pub const LEVELS: usize = 5;
pub struct Map { w: usize, h: usize, points: Vec<u32>, road: Vec<f32>, start: Vec<f32>, whole: Vec<f32>, line: f32, tone: Vec<f32>, colours: [[f32; 4]; 3] } // line: how much of the picture it covers; tone: how light the road is; colours of the road, the line and the start: 0 to 255, opacity 0 to 128
impl Map {
    /// `points`: red, green, blue and opacity from the lowest byte up. None if this is anything but a map.
    pub fn read(w: usize, h: usize, points: &[u32]) -> Option<Map> {
        let split = |c: u32| [0, 8, 16, 24].map(|k| (c >> k & 255) as f32); let vivid = |c: &[f32; 4]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let small = points.len() <= 1024; if points.iter().filter(|c| *c >> 24 == 0).count() * if small { 4 } else { 2 } < points.len() { return None; } let mut count = std::collections::HashMap::<u32, usize>::new(); for c in points.iter().filter(|c| *c >> 24 != 0) { *count.entry(*c).or_default() += 1; }
        let most = |ok: &dyn Fn(&[f32; 4]) -> bool| count.iter().map(|(c, n)| (*n, split(*c))).filter(|(_, c)| ok(c)).max_by_key(|(n, c)| (*n, c[3] as u32)); let (n, road) = most(&|c| vivid(c) < 8.0 && c[0] > 100.0)?; if n * 20 < points.len() || (road[3] > 110.0 && points.len() > 4096) { return None; }
        let mut dark: Vec<f32> = points.iter().map(|c| split(*c)).filter(|c| c[0].max(c[1]).max(c[2]) < 4.0 && (c[3] > road[3] || (small && c[3] == road[3]))).map(|c| c[3]).collect(); if dark.len() < if small { 20 } else { 60 } { return None; } dark.sort_by(f32::total_cmp); let line = [0.0, 0.0, 0.0, dark[dark.len() * 19 / 20].max(112.0)]; let start = most(&|c| vivid(c) > 60.0).filter(|s| s.0 >= 4).map(|s| s.1);
        // How much each of them covers of a point: what their colours, weighed by their opacity, add up to.
        let (mut a, mut b, mut c, mut line_of, mut off) = (vec![0f32; points.len()], vec![0f32; points.len()], vec![0f32; points.len()], 0.0, 0.0); let mut tone = vec![0f32; points.len()]; let full = |v: f32| if v < 0.04 { 0.0 } else if v > 0.96 { 1.0 } else { v };
        for (i, p) in points.iter().enumerate() {
            let p = split(*p); if p[3] == 0.0 { continue; } let got = [0, 1, 2].map(|k| p[k] * p[3]); let r = [0, 1, 2].map(|k| road[k] * road[3]); let dot = |x: &[f32; 3], y: &[f32; 3]| (0..3).map(|k| x[k] * y[k]).sum::<f32>(); let (mut on, mut go) = (dot(&got, &r) / dot(&r, &r), 0.0);
            if let Some(s) = start && vivid(&p) > 8.0 { let s = [0, 1, 2].map(|k| s[k] * s[3]); let (rr, rs, ss, gr, gs) = (dot(&r, &r), dot(&r, &s), dot(&s, &s), dot(&got, &r), dot(&got, &s)); let d = rr * ss - rs * rs; on = ((gr * ss - gs * rs) / d).max(0.0); go = ((gs * rr - gr * rs) / d).max(0.0); }
            if line[3] - road[3] > 10.0 && on > 0.3 && go < 0.05 && p[3] < road[3] + (1.0 - on) * (dark[dark.len() * 19 / 20] - road[3]) * 0.5 + 0.6 { tone[i] = if on > 0.95 { 1.0 } else { on }; on = 1.0; } else if go > 0.05 { tone[i] = 1.0; } // as light a cover as the road's: road, maybe in the shadow of a bridge
            let around = (p[3] - on * road[3] - go * start.map_or(0.0, |s| s[3])) / line[3]; off += (around.min(0.0).abs() + (on + go + around - 1.0).max(0.0)).max(0.02) - 0.02; a[i] = full((on + go).clamp(0.0, 1.0)); b[i] = full((on + go + around.max(0.0)).clamp(0.0, 1.0)); line_of += around.clamp(0.0, 1.0); c[i] = full(go.clamp(0.0, 1.0));
        }
        if off * 200.0 > points.len() as f32 { return None; } Some(Map { w, h, points: points.to_vec(), road: a, whole: b, start: c, line: line_of, tone, colours: [road, line, start.unwrap_or(line)] })
    }
    /// The picture and its smaller sizes, four bytes a point, or nothing if it does not look closely enough like the original.
    pub fn draw(&self) -> Option<Vec<Vec<u8>>> {
        let (w, h) = (self.w * FINE, self.h * FINE); let k = FINE as f32; let sign = self.points.len() <= 1024; let shape = |s: &[f32]| { let mut l = fonts::soft(s, self.w, self.h).0; if sign { straighten(&mut l, s, self.w, self.h); } else { settle(&mut l, s, self.w, self.h); } l.iter().map(|l| l.iter().map(|p| p.map(|v| v * k)).collect()).collect::<Vec<Vec<[f32; 2]>>>() };
        let outline = shape(&self.road); let road = fonts::cover(&outline, w, h); let start = fonts::cover(&shape(&self.start), w, h); let long: f32 = outline.iter().map(|l| (0..l.len()).map(|i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); (a[0] - b[0]).hypot(a[1] - b[1]) }).sum::<f32>()).sum::<f32>() / k;
        let whole = if sign { fonts::cover(&shape(&self.whole), w, h) } else { widen(&road, &outline, w, h, (self.line / long.max(1.0)).clamp(0.6, 1.3) * k) }; let tone = self.tones();
        // Weighed by its opacity, so that sizes can be halved and edges mixed without a fringe.
        let mut now: Vec<[f32; 4]> = (0..w * h).map(|i| { let r = road[i]; let go = start[i].min(r); let line = (whole[i] - r).max(0.0); let parts = [r - go, line, go]; let mut o = [0f32; 4]; for (n, (p, c)) in parts.iter().zip(&self.colours).enumerate() { let a = p * c[3]; let t = if n == 0 { tone[i] } else { 1.0 }; for k in 0..3 { o[k] += c[k] * t * a; } o[3] += a; } o }).collect();
        let (mut lw, mut lh) = (w, h); let mut all = vec![]; let mut off = f32::MAX;
        for l in 0..LEVELS {
            if l > 0 { let (nw, nh) = (lw / 2, lh / 2); now = (0..nw * nh).map(|i| { let (x, y) = (i % nw * 2, i / nw * 2); let at = |x: usize, y: usize| now[y * lw + x]; let v = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)]; [0, 1, 2, 3].map(|k| v.iter().map(|p| p[k]).sum::<f32>() / 4.0) }).collect(); lw = nw; lh = nh; }
            if lw == self.w { let (mut sum, mut n) = (0.0, 1.0); for (a, b) in now.iter().zip(&self.points) { let b = [0, 8, 16, 24].map(|k| (b >> k & 255) as f32); if b[3] > 0.0 || a[3] > 1.0 { sum += (a[3] - b[3]).abs() + (a[1] - b[1] * b[3]).abs() / 128.0; n += 1.0; } } off = sum / n; } // the same size as the original: how far from it
            all.push(now.iter().flat_map(|p| { let a = p[3].max(1e-3); [p[0] / a, p[1] / a, p[2] / a, p[3]].map(|v| (v + 0.5) as u8) }).collect());
        }
        (off < 16.0).then_some(all)
    }
    /// How light the road is at each point drawn, from the points that hold nothing else.
    fn tones(&self) -> Vec<f32> {
        let mut t = self.tone.clone(); let (w, h) = (self.w as i32, self.h as i32); for _ in 0..4 { let was = t.clone(); for (i, v) in t.iter_mut().enumerate().filter(|v| *v.1 == 0.0) { let (x, y) = (i as i32 % w, i as i32 / w); let (mut sum, mut n) = (0.0, 0.0); for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { let (x, y) = (x + dx, y + dy); if x >= 0 && y >= 0 && x < w && y < h && was[(y * w + x) as usize] > 0.0 { sum += was[(y * w + x) as usize]; n += 1.0; } } if n > 0.0 { *v = sum / n; } } } for v in &mut t { if *v == 0.0 { *v = 1.0; } }
        let at = |x: i32, y: i32| t[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize]; let wide = self.w * FINE; (0..wide * self.h * FINE).map(|i| { let (x, y) = (((i % wide) as f32 + 0.5) / FINE as f32 - 0.5, ((i / wide) as f32 + 0.5) / FINE as f32 - 0.5); let (ix, iy) = (x.floor(), y.floor()); let (u, v) = (x - ix, y - iy); let (ix, iy) = (ix as i32, iy as i32); (at(ix, iy) * (1.0 - u) + at(ix + 1, iy) * u) * (1.0 - v) + (at(ix, iy + 1) * (1.0 - u) + at(ix + 1, iy + 1) * u) * v }).collect()
    }
}
/// The same shape grown by `by` points on every side.
fn widen(a: &[f32], outline: &[Vec<[f32; 2]>], w: usize, h: usize, by: f32) -> Vec<f32> {
    let reach = by + 1.0; let mut far = vec![reach * reach; w * h];
    for l in outline { for i in 0..l.len() { let (p, q) = (l[i], l[(i + 1) % l.len()]); let d = [q[0] - p[0], q[1] - p[1]]; let len = (d[0] * d[0] + d[1] * d[1]).max(1e-9); let span = |k: usize, most: usize| ((p[k].min(q[k]) - reach).max(0.0) as usize, ((p[k].max(q[k]) + reach).max(0.0) as usize + 1).min(most)); let ((x0, x1), (y0, y1)) = (span(0, w), span(1, h));
        for y in y0..y1 { for x in x0..x1 { let v = [x as f32 + 0.5 - p[0], y as f32 + 0.5 - p[1]]; let u = ((v[0] * d[0] + v[1] * d[1]) / len).clamp(0.0, 1.0); let e = [v[0] - d[0] * u, v[1] - d[1] * u]; let f = &mut far[y * w + x]; *f = f.min(e[0] * e[0] + e[1] * e[1]); } } } }
    a.iter().zip(&far).map(|(a, f)| if *a >= 0.5 { 1.0 } else { (by - f.sqrt() + 0.5).clamp(0.0, 1.0) }).collect()
}
/// Moves the points of the outlines until each point of the original is covered as much as it says, by the least bent outlines that do: the
/// steps of the original leave a wobble that nothing asks for. Corners may stay: past a point, bending more costs no more.
fn settle(all: &mut Vec<Vec<[f32; 2]>>, want: &[f32], w: usize, h: usize) {
    const STEP: f32 = 0.5; const STIFF: f32 = 5.0; const CORNER: f32 = 0.035; const PACE: f32 = 0.0075;
    let even = |l: &Vec<[f32; 2]>| -> Vec<[f32; 2]> {
        let n = l.len(); let long = |i: usize| (l[(i + 1) % n][0] - l[i][0]).hypot(l[(i + 1) % n][1] - l[i][1]); let total: f32 = (0..n).map(long).sum(); let m = (total / STEP).round().max(6.0) as usize; let each = total / m as f32; let (mut i, mut done) = (0, 0.0);
        (0..m).map(|k| { let to = k as f32 * each; while i + 1 < n && done + long(i) < to { done += long(i); i += 1; } let u = ((to - done) / long(i).max(1e-6)).clamp(0.0, 1.0); let (a, b) = (l[i], l[(i + 1) % n]); [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u] }).collect()
    };
    for turn in 0..700 {
        if turn % 50 == 0 { for l in all.iter_mut() { *l = even(l); } } let rest: Vec<f32> = fonts::cover(all, w, h).iter().zip(want).map(|(c, a)| c - a).collect(); let at = |x: f32, y: f32| if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 { 0.0 } else { rest[y as usize * w + x as usize] };
        for l in all.iter_mut() {
            let n = l.len(); let mut push = vec![[0f32; 2]; n];
            for i in 0..n { let (p, q) = (l[i], l[(i + 1) % n]); let d = [q[0] - p[0], q[1] - p[1]]; for k in 0..4 { let u = (k as f32 + 0.5) / 4.0; let r = at(p[0] + d[0] * u, p[1] + d[1] * u) * 0.5; for c in 0..2 { let v = r * [d[1], -d[0]][c]; push[i][c] += v * (1.0 - u); push[(i + 1) % n][c] += v * u; } } }
            for i in 0..n { let (a, b, c) = (l[(i + n - 1) % n], l[i], l[(i + 1) % n]); let e = [a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]]; let k = 2.0 * STIFF * (CORNER / e[0].hypot(e[1]).max(1e-9)).min(1.0); for c in 0..2 { push[(i + n - 1) % n][c] += e[c] * k; push[i][c] -= 2.0 * e[c] * k; push[(i + 1) % n][c] += e[c] * k; } }
            for (p, v) in l.iter_mut().zip(&push) { for c in 0..2 { p[c] -= (v[c] * PACE).clamp(-0.2, 0.2); } }
        }
    }
}
/// The same for a small sign made of straight lines: its corners alone, placed so that they cover each point as much as it says.
fn straighten(all: &mut Vec<Vec<[f32; 2]>>, want: &[f32], w: usize, h: usize) {
    fn keep(l: &[[f32; 2]], out: &mut Vec<[f32; 2]>) { // the points a line from the first to the last would miss by too much
        let (a, b) = (l[0], l[l.len() - 1]); let d = [b[0] - a[0], b[1] - a[1]]; let long = d[0].hypot(d[1]).max(1e-6); let far = |p: &[f32; 2]| ((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]).abs() / long; let Some(i) = (1..l.len() - 1).max_by(|i, j| far(&l[*i]).total_cmp(&far(&l[*j]))) else { return }; if far(&l[i]) > 0.8 { keep(&l[..=i], out); out.push(l[i]); keep(&l[i..], out); }
    }
    for l in all.iter_mut() { let of = |p: [f32; 2]| (0..l.len()).max_by(|i, j| { let d = |i: usize| (l[i][0] - p[0]).hypot(l[i][1] - p[1]); d(*i).total_cmp(&d(*j)) }).unwrap_or(0); let first = of(l[0]); l.rotate_left(first); let of = |p: [f32; 2]| (0..l.len()).max_by(|i, j| { let d = |i: usize| (l[i][0] - p[0]).hypot(l[i][1] - p[1]); d(*i).total_cmp(&d(*j)) }).unwrap_or(0); let half = of(l[0]); let mut o = vec![l[0]]; keep(&l[..=half], &mut o); o.push(l[half]); let mut rest = l[half..].to_vec(); rest.push(l[0]); keep(&rest, &mut o); if o.len() > 2 { *l = o; } }
    let miss = |all: &Vec<Vec<[f32; 2]>>| fonts::cover(all, w, h).iter().zip(want).map(|(c, a)| (c - a) * (c - a)).sum::<f32>(); let mut best = miss(all); let mut step = 0.8;
    while step > 0.02 { let was = best; for i in 0..all.len() { for k in 0..all[i].len() { for d in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [0.8, 0.5], [-0.8, -0.5], [0.8, -0.5], [-0.8, 0.5]] { let old = all[i][k]; all[i][k] = [old[0] + d[0] * step, old[1] + d[1] * step]; let m = miss(all); if m < best { best = m; } else { all[i][k] = old; } } } } if best >= was * 0.999 { step *= 0.6; } }
}
