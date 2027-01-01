//! The game's letters as curves. They come from the disc as two small sheets of points; here their outlines are found again when the
//! game sends them, and drawn afresh at any size. Nothing is taken from elsewhere nor kept: the shapes are those of the sheets.
//!
//! The shade of a point on an edge says how much of it the letter covers: the outline is moved until it covers every point just as
//! much, then cut at its corners and turned into straight lines and Bézier curves. The graphics processor receives how far each place is
//! from the outline, which stays sharp however large the letter is drawn.
use crate::core::locks::Hold;
type P = [f32; 2];
/// Points of the drawn sheet for one of the original.
pub const FINE: usize = 4;
/// How far from the outline the distance is told, in points of the original.
pub const REACH: f32 = 2.0;
fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1]] }
fn add(a: P, b: P, k: f32) -> P { [a[0] + b[0] * k, a[1] + b[1] * k] }
fn dot(a: P, b: P) -> f32 { a[0] * b[0] + a[1] * b[1] }
fn cross(a: P, b: P) -> f32 { a[0] * b[1] - a[1] * b[0] }
fn long(a: P) -> f32 { a[0].hypot(a[1]) }
fn unit(a: P) -> P { let l = long(a).max(1e-9); [a[0] / l, a[1] / l] }
/// A sheet, both from 0 to 1: how much of each point is covered, and how opaque the game makes it.
pub struct Sheet { pub w: usize, pub h: usize, pub a: Vec<f32>, pub shade: Vec<f32>, pub wider: f32 } // wider: how far out the game's shades push the outlines, compared with what is covered
impl Sheet {
    /// `opaque`: 0 to 128 for each point. The steps between nothing and full are even ones of surface, which the game's palette then
    /// makes more opaque than that.
    pub fn new(w: usize, h: usize, opaque: &[u8]) -> Sheet {
        let mut there = [false; 256]; for v in opaque { there[*v as usize] = true; } let steps: Vec<usize> = (0..256).filter(|v| there[*v]).collect(); let last = (steps.len() - 1).max(1) as f32; let mut part = [0f32; 256]; for (i, v) in steps.iter().enumerate() { part[*v] = i as f32 / last; }
        let shade = |v: usize| (v as f32 / 128.0).min(1.0); let wider = steps.iter().map(|v| shade(*v) - part[*v]).sum::<f32>() / last; Sheet { w, h, a: opaque.iter().map(|v| part[*v as usize]).collect(), shade: opaque.iter().map(|v| shade(*v as usize)).collect(), wider }
    }
}
/// Shares pieces of work between threads of its own: this lasts a second, and the game's helpers must not be kept from it.
fn spread<T: Send>(threads: usize, pieces: impl Iterator<Item = T> + Send, work: impl Fn(T) + Sync) {
    let pieces = std::sync::Mutex::new(pieces); std::thread::scope(|s| for _ in 0..threads.max(1) { s.spawn(|| loop { let Some(p) = pieces.hold().next() else { return }; work(p); }); });
}
/// Closed outlines, as short straight lines, and the signs that have none: faint or shaded ones, kept as they are.
pub struct Traced { pub loops: Vec<Vec<P>>, pub shaded: Vec<bool>, pub curves: usize, pub kept: usize } // kept: signs no curve matches, that stay as they are
/// How much of each point the loops cover: exact, whatever their shape.
pub fn cover(loops: &[Vec<P>], w: usize, h: usize) -> Vec<f32> { let mut a = wound(loops, w, h); for v in &mut a { *v = v.abs().min(1.0); } a }
/// The same, positive or negative with the way the loops turn: what several loops cover adds up.
fn wound(loops: &[Vec<P>], w: usize, h: usize) -> Vec<f32> {
    let wide = w + 2; let mut a = vec![0f32; wide * h];
    for l in loops { for i in 0..l.len() {
        let (p, q) = (l[i], l[(i + 1) % l.len()]); if p[1] == q[1] { continue; } let (dir, p, q) = if p[1] < q[1] { (1.0, p, q) } else { (-1.0, q, p) }; let slope = (q[0] - p[0]) / (q[1] - p[1]);
        let mut x = p[0] - p[1].min(0.0) * slope; for y in p[1].max(0.0) as usize..h.min(q[1].ceil().max(0.0) as usize) {
            let row = y * wide; let dy = (y as f32 + 1.0).min(q[1]) - (y as f32).max(p[1]); let next = x + slope * dy; let d = dy * dir; let (x0, x1) = if x < next { (x, next) } else { (next, x) }; let (x0, x1) = (x0.clamp(0.0, w as f32 - 0.001), x1.clamp(0.0, w as f32 - 0.001)); let (i0, i1) = (x0 as usize, x1.ceil() as usize);
            if i1 <= i0 + 1 { let m = 0.5 * (x0 + x1) - i0 as f32; a[row + i0] += d - d * m; a[row + i0 + 1] += d * m; }
            else {
                let s = 1.0 / (x1 - x0); let f0 = x0 - i0 as f32; let a0 = 0.5 * s * (1.0 - f0) * (1.0 - f0); let f1 = x1 - i1 as f32 + 1.0; let am = 0.5 * s * f1 * f1; a[row + i0] += d * a0;
                if i1 == i0 + 2 { a[row + i0 + 1] += d * (1.0 - a0 - am); } else { let a1 = s * (1.5 - f0); a[row + i0 + 1] += d * (a1 - a0); for i in i0 + 2..i1 - 1 { a[row + i] += d * s; } let a2 = a1 + (i1 - i0 - 3) as f32 * s; a[row + i1 - 1] += d * (1.0 - a2 - am); }
                a[row + i1] += d * am;
            }
            x = next;
        }
    } }
    let mut o = Vec::with_capacity(w * h); for row in a.chunks_exact(wide) { let mut s = 0.0; for v in &row[..w] { s += *v; o.push(s); } } o
}
/// Signs: points that touch each other, by number (0: nothing).
fn signs(s: &Sheet) -> (Vec<u32>, usize) {
    let mut of = vec![0u32; s.a.len()]; let mut n = 0; let mut left = vec![];
    for i in 0..s.a.len() { if s.a[i] <= 0.0 || of[i] != 0 { continue; } n += 1; of[i] = n; left.push(i);
        while let Some(i) = left.pop() { let (x, y) = ((i % s.w) as i32, (i / s.w) as i32); for dy in -1..=1 { for dx in -1..=1 { let (x, y) = (x + dx, y + dy); if x < 0 || y < 0 || x >= s.w as i32 || y >= s.h as i32 { continue; } let j = y as usize * s.w + x as usize; if s.a[j] > 0.0 && of[j] == 0 { of[j] = n; left.push(j); } } } } }
    (of, n as usize + 1)
}
/// Where the edge crosses a row of points, between the point `i` and the next: the shades from full to empty add up to its place, exactly for a
/// straight edge. A stroke, or a gap, too thin to have a full point is as wide as its shades add up to, around their middle.
fn edge(a: &dyn Fn(i32) -> f32, i: i32) -> Option<f32> {
    let left = a(i) >= 0.5; let v = |k: i32| if left { a(i - k) } else { a(i + 1 + k) }; // from the edge towards the inside
    let mut top = 0; while v(top) < 1.0 && top < 4 && v(top + 1) > v(top) { top += 1; } let mut low = -1; while v(low) > 0.0 && low > -5 && v(low - 1) < v(low) { low -= 1; }
    let thin = |full: &dyn Fn(i32) -> f32, from: i32, step: i32| -> f32 { let (mut sum, mut mid) = (0.0, 0.0); let mut k = from; for _ in 0..10 { let f = full(k); if f <= 0.0 { break; } sum += f; mid += f * (k as f32 + 0.5); k += step; } mid / sum - step as f32 * sum * 0.5 }; // from its first point to the far end
    if (v(top) < 1.0 && v(top + 1) == v(top)) || (v(low) > 0.0 && v(low - 1) == v(low)) { return None; } // along an edge, not across it
    let place = if v(top) < 1.0 { let mut k = -1; while v(k) > 0.0 && k > -5 && v(k - 1) < v(k) { k -= 1; } if v(k) <= 0.0 { k += 1; } thin(&|k| v(k), k, 1) } else if v(low) > 0.0 { let mut k = 0; while v(k) < 1.0 && k < 4 { k += 1; } if v(k) >= 1.0 { k -= 1; } thin(&|k| 1.0 - v(k), k, -1) } else { (top + 1) as f32 - (low..=top).map(v).sum::<f32>() };
    Some(if left { (i + 1) as f32 - place } else { (i + 1) as f32 + place })
}
/// Where the opacity goes through one half, between the middles of the points: roughly, then exactly along the row or the column.
fn outlines(at: &dyn Fn(i32, i32) -> f32, w: i32, h: i32) -> Vec<Vec<(P, Option<P>)>> {
    let row = w as usize + 2; let id = |x: i32, y: i32, down: usize| ((y + 1) as usize * row + (x + 1) as usize) * 2 + down; let mut next = vec![u32::MAX; row * (h as usize + 2) * 2];
    for y in -1..h { for x in -1..w {
        let v = [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)]; let i = v.map(|v| v >= 0.5); if i == [i[0]; 4] { continue; } let e = [id(x, y, 0), id(x + 1, y, 1), id(x, y + 1, 0), id(x, y, 1)];
        let (mut leave, mut enter) = (vec![], vec![]); for k in 0..4 { match (i[k], i[(k + 1) % 4]) { (true, false) => leave.push(k), (false, true) => enter.push(k), _ => {} } }
        if leave.len() == 1 { next[e[leave[0]]] = e[enter[0]] as u32; continue; } let joined = v.iter().sum::<f32>() >= 2.0; // two opposite corners: one shape or two
        for l in leave { let step = if joined { 1 } else { 3 }; next[e[l]] = e[(l + step) % 4] as u32; }
    } }
    let place = |k: usize| { let (x, y) = ((k / 2 % row) as i32 - 1, (k / 2 / row) as i32 - 1); let (a, b) = (at(x, y), if k & 1 == 0 { at(x + 1, y) } else { at(x, y + 1) }); let t = (0.5 - a) / (b - a); if k & 1 == 0 { ([x as f32 + 0.5 + t, y as f32 + 0.5], edge(&|i| at(i, y), x).map(|e| [e, y as f32 + 0.5])) } else { ([x as f32 + 0.5, y as f32 + 0.5 + t], edge(&|i| at(x, i), y).map(|e| [x as f32 + 0.5, e])) } };
    let mut all = vec![]; for i in 0..next.len() { let mut k = i; let mut l = vec![]; while next[k] != u32::MAX { l.push(place(k)); k = std::mem::replace(&mut next[k], u32::MAX) as usize; } if l.len() > 2 { all.push(l); } } all
}
/// The exact places of a loop, one for each row where it goes up or down, one for each column where it goes sideways.
fn exact(l: &[(P, Option<P>)]) -> Vec<P> {
    let n = l.len(); let k = 3.min(n / 3); let rough: Vec<P> = l.iter().map(|p| p.0).collect(); let mut o: Vec<P> = vec![];
    for i in 0..n { let Some(p) = l[i].1 else { continue }; let d = sub(rough[(i + k) % n], rough[(i + n - k) % n]); let off = sub(p, l[i].0); let level = off[1] == 0.0 && (off[0] != 0.0 || l[i].0[1].fract() == 0.5); if level != (d[1].abs() >= d[0].abs()) || long(off) > 0.8 { continue; } if o.last().is_none_or(|q| long(sub(*q, p)) > 0.3) { o.push(p); } }
    while o.len() > 2 && long(sub(o[0], o[o.len() - 1])) <= 0.3 { o.pop(); } if o.len() < 6 { rough } else { o }
}
// ---- from points to curves
type Curve = [P; 4];
fn on(c: &Curve, t: f32) -> P { let u = 1.0 - t; let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]; [0, 1].map(|i| (0..4).map(|j| c[j][i] * k[j]).sum()) }
/// The curve that leaves along `a`, arrives along `b` and passes nearest to the points (Schneider's method); cut in two where it cannot.
fn fit(p: &[P], a: P, b: P, off: f32, out: &mut Vec<Curve>) {
    let n = p.len(); let (first, last) = (p[0], p[n - 1]); let chord = long(sub(last, first)); let straight = [first, add(first, a, chord / 3.0), add(last, b, chord / 3.0), last]; if n <= 2 || (chord < 1e-4 && n < 7) { out.push(straight); return; } if chord < 1e-4 { let d = line(&p[n / 2 - 2..=n / 2 + 2]).1; fit(&p[..=n / 2], a, [-d[0], -d[1]], off, out); fit(&p[n / 2..], d, b, off, out); return; } // all the way round
    let mut t = vec![0f32; n]; for i in 1..n { t[i] = t[i - 1] + long(sub(p[i], p[i - 1])); } let whole = t[n - 1]; for v in &mut t { *v /= whole; } let (mut c, mut at) = (straight, n / 2);
    for _ in 0..6 {
        let mut m = [[0f32; 2]; 2]; let mut x = [0f32; 2];
        for (q, &t) in p.iter().zip(&t) { let u = 1.0 - t; let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t]; let (d, e) = ([a[0] * k[1], a[1] * k[1]], [b[0] * k[2], b[1] * k[2]]); m[0][0] += dot(d, d); m[0][1] += dot(d, e); m[1][1] += dot(e, e); let r = [0, 1].map(|i| q[i] - first[i] * (k[0] + k[1]) - last[i] * (k[2] + k[3])); x[0] += dot(d, r); x[1] += dot(e, r); }
        m[1][0] = m[0][1]; let det = m[0][0] * m[1][1] - m[0][1] * m[1][0]; let (l, r) = if det.abs() > 1e-9 { ((x[0] * m[1][1] - x[1] * m[0][1]) / det, (m[0][0] * x[1] - m[1][0] * x[0]) / det) } else { (0.0, 0.0) }; let ok = |v: f32| v > chord * 0.02 && v < chord * 3.0;
        c = if ok(l) && ok(r) { [first, add(first, a, l), add(last, b, r), last] } else { straight };
        let mut worst = 0.0; for (i, (q, t)) in p.iter().zip(&mut t).enumerate() {
            let d = sub(on(&c, *t), *q); let e = dot(d, d); if e > worst { worst = e; at = i; }
            let u = 1.0 - *t; let v: P = [0, 1].map(|k| 3.0 * ((c[1][k] - c[0][k]) * u * u + 2.0 * (c[2][k] - c[1][k]) * u * *t + (c[3][k] - c[2][k]) * *t * *t)); let s: P = [0, 1].map(|k| 6.0 * ((c[2][k] - 2.0 * c[1][k] + c[0][k]) * u + (c[3][k] - 2.0 * c[2][k] + c[1][k]) * *t)); let den = dot(v, v) + dot(d, s); if den.abs() > 1e-6 { *t = (*t - dot(d, v) / den).clamp(0.0, 1.0); }
        }
        if worst < off * off { out.push(c); return; }
    }
    if n < 5 { out.push(c); return; } let at = at.clamp(n / 4, n - 1 - n / 4).clamp(2, n - 3); let k = 2; let d = line(&p[at - k..=at + k]).1; let way = [-d[0], -d[1]]; fit(&p[..=at], a, way, off, out); fit(&p[at..], [-way[0], -way[1]], b, off, out);
}
/// The straight line nearest to the points: its middle, its direction, and how far the points stray from it.
fn line(p: &[P]) -> (P, P, f32) {
    let n = p.len() as f32; let m = p.iter().fold([0.0; 2], |s, q| add(s, *q, 1.0 / n)); let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0); for q in p { let d = sub(*q, m); xx += d[0] * d[0]; xy += d[0] * d[1]; yy += d[1] * d[1]; }
    let turn = 0.5 * (2.0 * xy).atan2(xx - yy); let mut d = [turn.cos(), turn.sin()]; if dot(d, sub(p[p.len() - 1], p[0])) < 0.0 { d = [-d[0], -d[1]]; } (m, d, p.iter().map(|q| cross(d, sub(*q, m)).abs()).fold(0.0, f32::max))
}
/// How far at most the points are from the circle nearest to them.
fn round(p: &[P]) -> f32 {
    let n = p.len() as f64; let m = p.iter().fold([0f64; 2], |s, q| [s[0] + q[0] as f64 / n, s[1] + q[1] as f64 / n]); let (mut a, mut b, mut c, mut d, mut e) = (0.0, 0.0, 0.0, 0.0, 0.0); for q in p { let (x, y) = (q[0] as f64 - m[0], q[1] as f64 - m[1]); let z = x * x + y * y; a += x * x; b += x * y; c += y * y; d += x * z; e += y * z; }
    let det = a * c - b * b; if det.abs() < 1e-6 { return line(p).2; } let (x, y) = ((d * c - e * b) / det * 0.5, (a * e - b * d) / det * 0.5); let r = (x * x + y * y + (a + c) / n).sqrt(); p.iter().map(|q| ((q[0] as f64 - m[0] - x).hypot(q[1] as f64 - m[1] - y) - r).abs()).fold(0.0, f64::max) as f32
}
struct Corner { at: usize, place: P, clear: f32 }
/// The places where the outline may turn at once: two straight lines there pass nearer to the points than a circle.
fn corners(l: &[P]) -> Vec<Corner> {
    let n = l.len(); let mut all: Vec<Corner> = vec![]; if n < 7 { return all; }
    for at in 0..n { for some in [5, 4, 3, 2] { for skip in 0..4 { let (sa, sb) = (skip & 1, skip >> 1); if 2 * some + sa + sb > n { continue; }
        let a: Vec<P> = (0..some).rev().map(|k| l[(at + 2 * n - k - sa) % n]).collect(); let b: Vec<P> = (0..some).map(|k| l[(at + 1 + k + sb) % n]).collect(); let ((p, d, e), (q, f, g)) = (line(&a), line(&b)); let turn = cross(d, f).atan2(dot(d, f)).abs(); if turn < 0.4 || turn > 3.0 || e.max(g) > 0.15 { continue; }
        let c = add(p, d, cross(sub(q, p), f) / cross(d, f)); if dot(sub(c, a[some - 1]), d) < -0.3 || dot(sub(b[0], c), f) < -0.3 { continue; } let reach = |skip: usize| 2.2 + 1.0 * skip as f32 + if turn > 1.9 { 1.0 } else { 0.0 }; if long(sub(c, a[some - 1])) > reach(sa) || long(sub(c, b[0])) > reach(sb) { continue; } let mut p = a; p.extend(b); let clear = round(&p) - e.max(g) + if some == 2 { -0.05 } else { 0.0 }; if clear > 0.08 { all.push(Corner { at, place: c, clear: clear.min(0.4) + 0.05 * some as f32 - 0.06 * (sa + sb) as f32 }); }
    } } }
    all.sort_by(|a, b| b.clear.total_cmp(&a.clear)); let mut o: Vec<Corner> = vec![]; for c in all { if o.iter().all(|k| long(sub(k.place, c.place)) > 0.7 && k.at != c.at) { o.push(c); } } o.sort_by_key(|c| c.at); o
}
/// One loop as curves, with these corners.
fn curves(l: &[P], cut: &[&Corner]) -> Vec<Curve> {
    const OFF: f32 = 0.25; let n = l.len(); let mut out = vec![];
    let soft = |p: &[P]| -> Vec<P> { let m = p.len(); (0..m).map(|i| if i < 2 || i + 2 >= m { p[i] } else { [0, 1].map(|k| (-3.0 * (p[i - 2][k] + p[i + 2][k]) + 12.0 * (p[i - 1][k] + p[i + 1][k]) + 17.0 * p[i][k]) / 35.0) }).collect() };
    if cut.is_empty() { let k = 2.min(n / 6).max(1); let l: Vec<P> = { let mut p: Vec<P> = (0..n + 4).map(|i| l[(i + n - 2) % n]).collect(); p = soft(&p); p[2..n + 2].to_vec() }; let way = |i: usize| unit(sub(l[(i + k) % n], l[(i + n - k) % n])); let mut p = l.clone(); p.push(l[0]); let marks: Vec<usize> = (0..=4).map(|q| q * n / 4).collect(); for m in marks.windows(2) { let (a, b) = (way(m[0] % n), way(m[1] % n)); fit(&p[m[0]..=m[1]], a, [-b[0], -b[1]], OFF, &mut out); } return out; }
    // Each piece without the points next to its corners, which hold a bit of both sides; then the pieces are prolonged until they meet.
    struct Piece { p: Vec<P>, straight: bool, head: (P, P), tail: (P, P) }
    let k = cut.len(); let at = |i: usize| cut[i % k].place;
    let pieces: Vec<Piece> = (0..k).map(|i| {
        let (a, b) = (cut[i].at + 1, if i + 1 < k { cut[i + 1].at } else { cut[0].at + n }); let (ca, cb) = (at(i), at(i + 1)); let p: Vec<P> = (a..=b).map(|j| l[j % n]).filter(|q| long(sub(*q, ca)) > 0.8 && long(sub(*q, cb)) > 0.8).collect(); if p.len() < 2 { let (c, d) = (ca, unit(sub(cb, ca))); return Piece { p, straight: true, head: (c, d), tail: (c, d) }; }
        let (c, mut d, off) = line(&p); if off < 0.16 { let span = long(sub(cb, ca)); for x in 0..2 { if d[x].abs() * span < 0.14 { d[x] = 0.0; d = unit(d); } } return Piece { p, straight: true, head: (c, d), tail: (c, d) }; }
        let p = soft(&p); let some = 3.min(p.len()); let (h, t) = (line(&p[..some]), line(&p[p.len() - some..])); Piece { straight: false, head: (h.0, h.1), tail: (t.0, t.1), p }
    }).collect();
    let meet: Vec<P> = (0..k).map(|i| { let ((a, d), (b, e)) = (pieces[(i + k - 1) % k].tail, pieces[i].head); let c = at(i); let den = cross(d, e); if den.abs() < 0.2 { return c; } let x = add(a, d, cross(sub(b, a), e) / den); if long(sub(x, c)) < 1.0 { x } else { c } }).collect();
    for (i, s) in pieces.iter().enumerate() {
        let (a, b) = (meet[i], meet[(i + 1) % k]); if s.straight { let d = sub(b, a); out.push([a, add(a, d, 1.0 / 3.0), add(a, d, 2.0 / 3.0), b]); continue; }
        let mut p = vec![a]; p.extend(&s.p); p.push(b); fit(&p, s.head.1, [-s.tail.1[0], -s.tail.1[1]], OFF, &mut out);
    }
    out
}
fn flat(c: &[Curve]) -> Vec<P> { let mut o = vec![]; for c in c { let bend = cross(sub(c[1], c[0]), sub(c[3], c[0])).abs().max(cross(sub(c[2], c[0]), sub(c[3], c[0])).abs()) / long(sub(c[3], c[0])).max(0.01); let n = if bend < 0.004 { 1 } else { ((bend * 60.0).sqrt() * 2.0).clamp(3.0, 24.0) as usize }; for i in 0..n { o.push(on(c, i as f32 / n as f32)); } } o }
/// The outlines of a sign as a smooth curve between its points shows them, at the opacity that covers them best: for signs too small to hold
/// straight lines and corners.
pub fn soft(want: &[f32], w: usize, h: usize) -> (Vec<Vec<P>>, f32) {
    const K: usize = 4; let near = |d: f32| { let d = d.abs(); if d < 1.0 { (7.0 * d * d * d - 12.0 * d * d + 16.0 / 3.0) / 6.0 } else if d < 2.0 { (-7.0 / 3.0 * d * d * d + 12.0 * d * d - 20.0 * d + 32.0 / 3.0) / 6.0 } else { 0.0 } }; // Mitchell and Netravali's curve
    let part: Vec<[f32; 5]> = (0..K).map(|k| [0, 1, 2, 3, 4].map(|j| near((k as f32 + 0.5) / K as f32 - 0.5 - (j as f32 - 2.0)))).collect(); let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { 0.0 } else { want[y as usize * w + x as usize] };
    let mut wide = vec![0f32; w * K * h]; for y in 0..h { for x in 0..w * K { wide[y * w * K + x] = (0..5).map(|j| at((x / K) as i32 + j as i32 - 2, y as i32) * part[x % K][j]).sum(); } } let mut all = vec![0f32; w * K * h * K]; for y in 0..h * K { for x in 0..w * K { all[y * w * K + x] = (0..5).map(|j| { let r = (y / K) as i32 + j as i32 - 2; if r < 0 || r >= h as i32 { 0.0 } else { wide[r as usize * w * K + x] * part[y % K][j] } }).sum(); } }
    let mut best = (vec![], f32::MAX); for level in [0.5, 0.46, 0.42, 0.38, 0.34] {
        let l: Vec<Vec<P>> = outlines(&|x, y| if x < 0 || y < 0 || x >= (w * K) as i32 || y >= (h * K) as i32 { 0.0 } else { all[y as usize * w * K + x as usize] - level + 0.5 }, (w * K) as i32, (h * K) as i32).iter().map(|l| l.iter().map(|p| p.0.map(|v| v / K as f32)).collect()).collect();
        let miss = cover(&l, w, h).iter().zip(want).map(|(c, a)| (c - a) * (c - a)).sum::<f32>(); if miss < best.1 { best = (l, miss); }
    } best
}
/// A loop as few numbers: where its curves join, and how they leave each other there.
struct Shape { x: Vec<f32>, joins: Vec<Join>, bent: Vec<bool> }
/// A join: smooth (a direction and two lengths) or a corner (a free arm for each side that bends). `at`: its first number.
struct Join { at: usize, smooth: bool }
impl Shape {
    fn new(c: &[Curve], turns: &[P]) -> Shape {
        let n = c.len(); let bent: Vec<bool> = c.iter().map(|c| { let d = unit(sub(c[3], c[0])); cross(sub(c[1], c[0]), d).abs().max(cross(sub(c[2], c[0]), d).abs()) > 1e-3 }).collect(); let (mut x, mut joins) = (vec![], vec![]);
        for i in 0..n { let (a, b) = ((i + n - 1) % n, i); let p = c[b][0]; let smooth = bent[a] && bent[b] && turns.iter().all(|t| long(sub(*t, p)) > 1e-3); joins.push(Join { at: x.len(), smooth }); x.extend(p); let (i, o) = (sub(p, c[a][2]), sub(c[b][1], p)); if smooth { let d = add(unit(i), unit(o), 1.0); x.extend([d[1].atan2(d[0]), long(i), long(o)]); } else { if bent[a] { x.extend(i); } if bent[b] { x.extend(o); } } }
        Shape { x, joins, bent }
    }
    fn curves(&self, x: &[f32]) -> Vec<Curve> {
        let n = self.joins.len(); let place = |i: usize| -> P { let k = self.joins[i % n].at; [x[k], x[k + 1]] };
        let arm = |i: usize, out: bool| -> P { let i = i % n; let j = &self.joins[i]; let k = j.at + 2; if j.smooth { let l = x[k + 1 + out as usize]; [x[k].cos() * l, x[k].sin() * l] } else if out && self.bent[(i + n - 1) % n] { [x[k + 2], x[k + 3]] } else { [x[k], x[k + 1]] } };
        (0..n).map(|i| { let (a, b) = (place(i), place(i + 1)); if self.bent[i] { [a, add(a, arm(i, true), 1.0), add(b, arm(i + 1, false), -1.0), b] } else { let d = sub(b, a); [a, add(a, d, 1.0 / 3.0), add(a, d, 2.0 / 3.0), b] } }).collect()
    }
}
/// How the points covered change with one of the numbers: a small window of the sign.
struct Slope { x: usize, y: usize, w: usize, v: Vec<f32> }
impl Slope {
    fn of(old: &[Curve], new: &[Curve], step: f32, w: usize, h: usize) -> Slope {
        let mut l = flat(new); let mut back: Vec<Curve> = old.to_vec(); back.reverse(); for c in &mut back { c.reverse(); } l.extend(flat(&back)); let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]); for p in &l { for i in 0..2 { lo[i] = lo[i].min(p[i]); hi[i] = hi[i].max(p[i]); } }
        let (x, y) = ((lo[0].max(0.0) as usize).min(w - 1), (lo[1].max(0.0) as usize).min(h - 1)); let (ww, hh) = ((hi[0].max(0.0).ceil() as usize + 1).clamp(x + 1, w) - x, (hi[1].max(0.0).ceil() as usize + 1).clamp(y + 1, h) - y); for p in &mut l { p[0] -= x as f32; p[1] -= y as f32; } let mut v = wound(&[l], ww, hh); for v in &mut v { *v /= step; } Slope { x, y, w: ww, v }
    }
    fn with(&self, o: &Slope) -> f32 {
        let (x0, x1) = (self.x.max(o.x), (self.x + self.w).min(o.x + o.w)); let (y0, y1) = (self.y.max(o.y), (self.y + self.v.len() / self.w).min(o.y + o.v.len() / o.w)); if x0 >= x1 { return 0.0; }
        (y0..y1).map(|y| { let (a, b) = ((y - self.y) * self.w, (y - o.y) * o.w); self.v[a + x0 - self.x..a + x1 - self.x].iter().zip(&o.v[b + x0 - o.x..b + x1 - o.x]).map(|(a, b)| a * b).sum::<f32>() }).sum()
    }
    fn on(&self, all: &[f32], w: usize) -> f32 { self.v.chunks_exact(self.w).enumerate().map(|(i, r)| { let k = (self.y + i) * w + self.x; r.iter().zip(&all[k..k + self.w]).map(|(a, b)| a * b).sum::<f32>() }).sum() }
}
/// How much a loop turns in all, one way or the other: a wart turns for nothing.
fn turning(l: &[P]) -> f32 { let n = l.len(); (0..n).map(|i| { let (a, b) = (sub(l[(i + 1) % n], l[i]), sub(l[(i + 2) % n], l[(i + 1) % n])); if dot(a, a) < 1e-8 || dot(b, b) < 1e-8 { 0.0 } else { cross(a, b).atan2(dot(a, b)).abs() } }).sum() }
/// What one loop has to cover: the points of the sign without its other loops.
struct Aim<'a> { want: &'a [f32], rest: Vec<f32>, sign: f32, w: usize, h: usize }
impl Aim<'_> {
    fn miss(&self, c: &[Curve]) -> Vec<f32> { wound(&[flat(c)], self.w, self.h).iter().zip(&self.rest).zip(self.want).map(|((a, b), w)| (a + b) * self.sign - w).collect() }
    /// Moves the curves until they cover each point as much as the sheet says (Gauss and Newton's way, held back by Levenberg's), and says
    /// how far they still are.
    fn settle(&self, c: Vec<Curve>, turns: &[P], times: usize) -> (f32, usize, Vec<Curve>) {
        let s = Shape::new(&c, turns); let n = s.x.len(); let many = s.joins.len(); let mut x = s.x.clone(); let sum = |m: &[f32]| m.iter().map(|v| v * v).sum::<f32>(); let mut now = self.miss(&s.curves(&x)); let mut hold = 0.02f32; const LOOSE: f32 = 0.004; // what keeps the numbers near where the points put them
        let far = |x: &[f32]| x.iter().zip(&s.x).map(|(a, b)| (a - b) * (a - b)).sum::<f32>() * LOOSE; let mut best = sum(&now); let mut owner = vec![0; n]; for (j, k) in s.joins.iter().enumerate() { for o in &mut owner[k.at..] { *o = j; } }
        for _ in 0..times {
            let was = s.curves(&x); let slopes: Vec<Slope> = (0..n).map(|i| { let mut y = x.clone(); y[i] += 0.03; let is = s.curves(&y); let (a, b) = ((owner[i] + many - 1) % many, owner[i]); let pick = |c: &[Curve]| if many == 1 { vec![c[0]] } else { vec![c[a], c[b]] }; Slope::of(&pick(&was), &pick(&is), 0.03 * self.sign, self.w, self.h) }).collect(); let before = best;
            let mut whole = vec![0f64; n * (n + 1)]; for i in 0..n { for j in 0..=i { let v = slopes[i].with(&slopes[j]) as f64; whole[i * (n + 1) + j] = v; whole[j * (n + 1) + i] = v; } whole[i * (n + 1) + i] += LOOSE as f64; whole[i * (n + 1) + n] = -(slopes[i].on(&now, self.w) + (x[i] - s.x[i]) * LOOSE) as f64; }
            for _ in 0..4 {
                let mut m = whole.clone(); for i in 0..n { let v = &mut m[i * (n + 1) + i]; *v = *v * (1.0 + hold as f64) + hold as f64; }
                for i in 0..n { let p = m[i * (n + 1) + i].max(1e-9); for j in i + 1..n { let f = m[j * (n + 1) + i] / p; if f != 0.0 { for k in i..=n { m[j * (n + 1) + k] -= f * m[i * (n + 1) + k]; } } } } let mut d = vec![0f64; n]; for i in (0..n).rev() { let v = m[i * (n + 1) + n] - (i + 1..n).map(|k| m[i * (n + 1) + k] * d[k]).sum::<f64>(); d[i] = v / m[i * (n + 1) + i].max(1e-9); }
                let y: Vec<f32> = x.iter().zip(&d).map(|(x, d)| x + (*d as f32).clamp(-0.5, 0.5)).collect(); let sound = s.joins.iter().all(|j| !j.smooth || (y[j.at + 3] > 0.05 && y[j.at + 4] > 0.05)); let next = self.miss(&s.curves(&y)); let t = sum(&next) + far(&y); if sound && t < best { x = y; now = next; best = t; hold = (hold * 0.3).max(1e-3); break; } hold *= 6.0;
            }
            if best > before * 0.98 { break; }
        }
        (best, n, s.curves(&x))
    }
}
/// The outline of one sign: `own` its loops, `a` what they should cover. Every corner is tried, and kept if the sign is then covered better.
fn sign(own: &[Vec<P>], a: &dyn Fn(i32, i32) -> f32) -> (Vec<Vec<P>>, usize, f32) {
    let all = own.iter().flatten(); let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]); for p in all { for i in 0..2 { lo[i] = lo[i].min(p[i]); hi[i] = hi[i].max(p[i]); } } let from = lo.map(|v| v.floor() as i32 - 2); let (w, h) = ((hi[0].ceil() as i32 - from[0] + 2) as usize, (hi[1].ceil() as i32 - from[1] + 2) as usize); let want: Vec<f32> = (0..w * h).map(|i| a(from[0] + (i % w) as i32, from[1] + (i / w) as i32)).collect();
    let points: Vec<Vec<P>> = own.iter().map(|l| l.iter().map(|p| sub(*p, from.map(|v| v as f32))).collect()).collect(); let mut now = points.clone(); let miss = |l: &[Vec<P>]| cover(l, w, h).iter().zip(&want).map(|(c, a)| (c - a) * (c - a)).sum::<f32>(); let side = if wound(&now, w, h).iter().sum::<f32>() < 0.0 { -1.0 } else { 1.0 }; let mut count = 0;
    const EACH: f32 = 0.01; const TURN: f32 = 0.03; // what a number has to be worth: what the steps of the shades leave uncertain
    for (i, l) in points.iter().enumerate() {
        let others: Vec<Vec<P>> = now.iter().enumerate().filter(|o| o.0 != i).map(|o| o.1.clone()).collect(); let aim = Aim { want: &want, rest: wound(&others, w, h), sign: side, w, h }; let may = corners(l); let m = may.len();
        let make = |on: &[bool]| curves(l, &may.iter().zip(on).filter(|c| *c.1).map(|c| c.0).collect::<Vec<_>>());
        let price = |on: &[bool], times: usize| { let c = make(on); let turns: Vec<P> = if on.contains(&true) { c.iter().map(|c| c[0]).filter(|p| may.iter().zip(on).any(|m| *m.1 && long(sub(m.0.place, *p)) < 1.01)).collect() } else { vec![] }; if times == 0 { let n = Shape::new(&c, &turns).x.len(); return (aim.miss(&c).iter().map(|v| v * v).sum::<f32>() + n as f32 * EACH + turning(&flat(&c)) * TURN, c); } let (t, n, c) = aim.settle(c, &turns, times); (t + n as f32 * EACH + turning(&flat(&c)) * TURN, c) };
        let mut best: (f32, Vec<Curve>, Vec<bool>) = (f32::MAX, vec![], vec![]);
        for clear in [0.3, 0.45, 9.0] { // from several first guesses, each time the change that helps most: a corner, or two neighbours
            let mut on: Vec<bool> = may.iter().map(|c| c.clear > clear).collect(); let mut at = price(&on, 0).0; for _ in 0..40 { let mut to = None; for k in 0..m { for pair in [k, (k + 1) % m] { let mut t = on.clone(); t[k] = !t[k]; if pair != k { t[pair] = !t[pair]; } let p = price(&t, 0).0; if p < at { at = p; to = Some(t); } } } match to { Some(t) => on = t, None => break } } let p = price(&on, 8); if p.0 < best.0 { best = (p.0, p.1, on); }
        }
        for _ in 0..6 { let mut to: Option<(f32, Vec<Curve>, Vec<bool>)> = None; for k in 0..m { let mut t = best.2.clone(); t[k] = !t[k]; let p = price(&t, 4); if p.0 < to.as_ref().map_or(best.0, |t| t.0) { to = Some((p.0, p.1, t)); } } match to { Some(t) => best = t, None => break } } // then with each one settled
        let last = price(&best.2, 20); if last.0 < best.0 { best.1 = last.1; } count += best.1.len(); now[i] = flat(&best.1);
    }
    let mut whole = miss(&now); let other = soft(&want, w, h); let bends = |l: &[Vec<P>]| l.iter().map(|l| turning(l)).sum::<f32>(); let small = h < 24; // of a small sign too little is known for curves, unless they are plainly right
    if other.1 * 3.0 < whole || (small && (whole > other.1 * 0.35 || bends(&now) > bends(&other.0) + 1.0)) { now = other.0; whole = other.1; count = 0; } let edges = want.iter().filter(|v| **v > 0.0 && **v < 1.0).count().max(1) as f32; let off = (whole / edges).sqrt(); (now.into_iter().map(|l| l.into_iter().map(|p| add(p, from.map(|v| v as f32), 1.0)).collect()).collect(), count, off)
}
pub fn trace(s: &Sheet, threads: usize) -> Traced {
    let (of, n) = signs(s); let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= s.w as i32 || y >= s.h as i32 { 0 } else { of[y as usize * s.w + x as usize] };
    // A sign with an outline goes from full to empty in a point or two. The others are drawings of their own.
    let shade = |x: i32, y: i32| if x < 0 || y < 0 || x >= s.w as i32 || y >= s.h as i32 { 0.0 } else { s.a[y as usize * s.w + x as usize] }; let mut seen = vec![(0f32, 0u32, 0u32); n]; for y in 0..s.h as i32 { for x in 0..s.w as i32 { let c = at(x, y) as usize; if c == 0 { continue; } let v = shade(x, y); let t = &mut seen[c]; t.0 = t.0.max(v); t.1 += 1; let (mut lo, mut hi) = (v, v); for dy in -1..=1 { for dx in -1..=1 { let v = shade(x + dx, y + dy); lo = lo.min(v); hi = hi.max(v); } } if v >= 0.85 || (lo < 0.3 && hi > 0.7) { t.2 += 1; } } }
    let mut frank: Vec<bool> = seen.iter().map(|t| t.0 >= 0.7 && t.2 * 100 >= t.1 * 65).collect(); frank[0] = false;
    let pick = |frank: &[bool]| -> Vec<f32> { s.a.iter().zip(&of).map(|(a, o)| if frank[*o as usize] { *a } else { 0.0 }).collect() }; let a = pick(&frank);
    let loops: Vec<Vec<P>> = outlines(&|x, y| if x < 0 || y < 0 || x >= s.w as i32 || y >= s.h as i32 { 0.0 } else { a[y as usize * s.w + x as usize] }, s.w as i32, s.h as i32).iter().map(|l| exact(l)).collect();
    let owner = |l: &Vec<P>| l.iter().find_map(|p| { let (x, y) = (p[0] as i32, p[1] as i32); [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|d| at(x + d.0, y + d.1)).find(|o| *o != 0) }).unwrap_or(0) as usize; let owners: Vec<usize> = loops.iter().map(owner).collect();
    let mut own: Vec<Vec<Vec<P>>> = vec![vec![]; n]; for (l, o) in loops.into_iter().zip(owners) { own[o].push(l); } own[0].clear();
    let done: Vec<std::sync::Mutex<Option<(Vec<Vec<P>>, usize, f32)>>> = (0..n).map(|_| Default::default()).collect(); spread(threads, (0..n).filter(|o| !own[*o].is_empty()), |o| { *done[o].hold() = Some(sign(&own[o], &|x, y| if at(x, y) as usize == o { s.a[y as usize * s.w + x as usize] } else { 0.0 })); });
    let (mut loops, mut count, mut kept) = (vec![], 0, 0); for (o, d) in done.into_iter().enumerate() { let Some((l, c, off)) = d.into_inner().unwrap() else { frank[o] = false; continue }; if off > 0.35 { frank[o] = false; kept += 1; continue; } count += c; loops.extend(l); }
    Traced { loops, shaded: of.iter().map(|o| *o != 0 && !frank[*o as usize]).collect(), curves: count, kept }
}
/// What the graphics processor reads, two bytes a point, each size half of the former. The largest holds the distance to the outline (128
/// on it, more inside) and the shade; the smaller ones simply how opaque it is, for letters drawn smaller than the original.
pub fn draw(s: &Sheet, t: &Traced, levels: usize, threads: usize) -> Vec<Vec<u8>> {
    let (w, h) = (s.w * FINE, s.h * FINE); let k = FINE as f32; let big: Vec<Vec<P>> = t.loops.iter().map(|l| l.iter().map(|p| [p[0] * k, p[1] * k]).collect()).collect(); let full = cover(&big, w, h); let reach = REACH * k; const BAND: usize = 64;
    let mut out = vec![0u8; w * h * 2]; let bands: Vec<std::sync::Mutex<&mut [u8]>> = out.chunks_mut(BAND * w * 2).map(std::sync::Mutex::new).collect(); let mut lines: Vec<Vec<(P, P)>> = vec![vec![]; bands.len()];
    for l in &big { for i in 0..l.len() { let (p, q) = (l[i], l[(i + 1) % l.len()]); let (lo, hi) = ((p[1].min(q[1]) - reach).max(0.0) as usize / BAND, (p[1].max(q[1]) + reach).max(0.0) as usize / BAND); for b in lo..=hi.min(bands.len() - 1) { lines[b].push((p, q)); } } }
    let work = |b: usize| {
        let mut o = bands[b].hold(); let rows = o.len() / w / 2; let mut far = vec![reach * reach; rows * w];
        for &(p, q) in &lines[b] {
            let d = sub(q, p); let len = dot(d, d).max(1e-9); let (x0, x1) = ((p[0].min(q[0]) - reach).max(0.0) as usize, ((p[0].max(q[0]) + reach) as usize + 1).min(w)); let (y0, y1) = ((p[1].min(q[1]) - reach).max((b * BAND) as f32) as usize, ((p[1].max(q[1]) + reach) as usize + 1).min(b * BAND + rows));
            for y in y0..y1 { let row = &mut far[(y - b * BAND) * w..][..w]; for (x, f) in row.iter_mut().enumerate().take(x1).skip(x0) { let v = [x as f32 + 0.5 - p[0], y as f32 + 0.5 - p[1]]; let u = (dot(v, d) / len).clamp(0.0, 1.0); let e = [v[0] - d[0] * u, v[1] - d[1] * u]; *f = f.min(dot(e, e)); } }
        }
        for y in 0..rows { let yy = b * BAND + y; for x in 0..w {
            let i = y * w + x; let c = full[yy * w + x]; let near = far[i] < reach * reach; let sign = if c >= 0.5 { 1.0 } else { -1.0 }; let p = &mut o[i * 2..][..2]; p[0] = (128.0 + ((sign * far[i].sqrt() + s.wider * k) / reach).clamp(-1.0, 1.0) * 127.0).round() as u8; p[1] = if near || c > 0.0 { 255 } else { 0 }; // the shade fades far from the outline, where nothing shows
            let (fx, fy) = ((x as f32 + 0.5) / k - 0.5, (yy as f32 + 0.5) / k - 0.5); if around(t, s, fx, fy) { p[0] = 255; p[1] = (smooth(s, &t.shaded, fx, fy) * 255.0).round() as u8; }
        } }
    };
    spread(threads, 0..bands.len(), work); drop(bands);
    let mut all = vec![out]; let (mut lw, mut lh) = (w, h); let mut last: Vec<f32> = (0..w * h).map(|i| if all[0][i * 2] == 255 && all[0][i * 2 + 1] < 255 { all[0][i * 2 + 1] as f32 / 255.0 } else { full[i] }).collect();
    for _ in 1..levels { let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1)); let next: Vec<f32> = (0..nw * nh).map(|i| { let (x, y) = (i % nw * 2, i / nw * 2); (last[y * lw + x] + last[y * lw + x + 1] + last[(y + 1) * lw + x] + last[(y + 1) * lw + x + 1]) * 0.25 }).collect(); all.push(next.iter().flat_map(|v| [(v * 255.0).round() as u8, 255]).collect()); last = next; lw = nw; lh = nh; } all
}
fn around(t: &Traced, s: &Sheet, x: f32, y: f32) -> bool { let (x, y) = (x.floor() as i32, y.floor() as i32); (0..2).any(|dy| (0..2).any(|dx| { let (x, y) = (x + dx, y + dy); x >= 0 && y >= 0 && x < s.w as i32 && y < s.h as i32 && t.shaded[y as usize * s.w + x as usize] })) }
/// A shaded sign between its points: a cubic curve that never leaves the range of the four around.
fn smooth(s: &Sheet, of: &[bool], x: f32, y: f32) -> f32 {
    let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= s.w as i32 || y >= s.h as i32 { 0.0 } else { let i = y as usize * s.w + x as usize; if of[i] { s.shade[i] } else { 0.0 } }; let (ix, iy) = (x.floor(), y.floor()); let k = |w: f32| { let (a, b) = (w * w, w * w * w); [-0.5 * b + a - 0.5 * w, 1.5 * b - 2.5 * a + 1.0, -1.5 * b + 2.0 * a + 0.5 * w, 0.5 * b - 0.5 * a] }; let (kx, ky) = (k(x - ix), k(y - iy));
    let (mut v, mut lo, mut hi) = (0.0, f32::MAX, 0f32); for j in 0..4 { for i in 0..4 { let a = at(ix as i32 + i - 1, iy as i32 + j - 1); v += a * kx[i as usize] * ky[j as usize]; if (1..3).contains(&i) && (1..3).contains(&j) { lo = lo.min(a); hi = hi.max(a); } } } v.clamp(lo, hi)
}
// ---- kept from one launch to the next, in the player's own cache
impl Traced {
    fn save(&self, file: &str) -> std::io::Result<()> {
        let mut o = MARK.to_vec(); let mut put = |n: u32| o.extend(n.to_le_bytes()); put(self.loops.len() as u32); for l in &self.loops { put(l.len() as u32); for p in l { put(p[0].to_bits()); put(p[1].to_bits()); } } o.extend(self.shaded.iter().map(|s| *s as u8)); let part = format!("{file}.part"); std::fs::write(&part, o)?; std::fs::rename(part, file)
    }
    fn load(file: &str, points: usize) -> Option<Traced> {
        let d = std::fs::read(file).ok()?; let mut d = d.strip_prefix(MARK)?; let mut get = || { let (n, rest) = d.split_first_chunk::<4>()?; d = rest; Some(u32::from_le_bytes(*n)) };
        let mut loops = vec![]; for _ in 0..get()?.min(100000) { let n = get()?.min(1000000); let mut l = vec![]; for _ in 0..n { let p = [f32::from_bits(get()?), f32::from_bits(get()?)]; if !p.iter().all(|v| (-100.0..5000.0).contains(v)) { return None; } l.push(p); } if l.len() < 3 { return None; } loops.push(l); }
        (d.len() == points).then(|| Traced { loops, shaded: d.iter().map(|s| *s != 0).collect(), curves: 0, kept: 0 })
    }
}
const MARK: &[u8] = b"letters 1\n"; // to be changed with the way the outlines are found
/// Finds the outlines, or takes them from `file`, and draws them.
pub fn make(s: &Sheet, file: &str, threads: usize) -> Vec<Vec<u8>> { let t = Traced::load(file, s.a.len()).unwrap_or_else(|| { let t = trace(s, threads); let _ = t.save(file); t }); draw(s, &t, LEVELS, threads) }
pub const LEVELS: usize = 6;
