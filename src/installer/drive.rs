//! A disc drive in relief, whose tray moves: it shows what to do with the disc, then what the real drive is doing. The scene
//! is worked out dot by dot by the processor: two boxes, a tray and a disc seen from above.
use crate::core::locks::Hold;
use super::{disc::Seen, pictures};
/// What moves: how far the tray is out, 0 to 1; how high the disc is over it, how visible and how far turned; how clear the lid is; the lamp.
/// name: the disc bears the game's name, once it is recognised (0 to 1); worn: its scratches show; scan: the light that reads it; press: the drive's
/// button calls for a finger; mark: the answer over the drive, 0 to 1; there: 0 when there is no drive at all.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose { pub slide: f32, pub height: f32, pub disc: f32, pub turn: f32, pub clear: f32, pub lamp: [f32; 3], pub name: f32, pub worn: f32, pub scan: f32, pub press: f32, pub mark: f32, pub there: f32 }
impl Default for Pose { fn default() -> Pose { Pose { slide: 0.0, height: 0.0, disc: 0.0, turn: 0.0, clear: 0.0, lamp: OFF, name: 0.0, worn: 0.0, scan: 0.0, press: 0.0, mark: 0.0, there: 1.0 } } }
const OFF: [f32; 3] = [0.05, 0.06, 0.07];
const AMBER: [f32; 3] = [1.0, 0.62, 0.12];
const GREEN: [f32; 3] = [0.25, 1.0, 0.42];
const RED: [f32; 3] = [1.0, 0.22, 0.16];
/// How solid the disc is that only shows what to do: the real one is not there.
const GHOST: f32 = 0.42;
/// From 0 to 1 between two moments, gently.
fn ease(t: f32, from: f32, to: f32) -> f32 { let x = ((t - from) / (to - from)).clamp(0.0, 1.0); x * x * x * (x * (x * 6.0 - 15.0) + 10.0) }
/// What to show `t` seconds after the drive came to this. The tray is only ever where the real one is: out when it is open, in otherwise.
pub fn wanted(seen: Option<&Seen>, t: f32) -> Pose {
    let blink = |c: [f32; 3], fast: f32| { let k = 0.30 + 0.70 * (0.5 + 0.5 * (t * fast).sin()); c.map(|c| c * k) }; let inside = Pose { disc: 1.0, clear: 0.80, ..Default::default() };
    match seen {
        // recognised: the disc takes its name, turns quietly under a green lamp
        Some(Seen::Good(_)) => Pose { turn: t * 1.1, lamp: GREEN, name: ease(t, 0.0, 0.9), mark: ease(t, 0.35, 0.85), ..inside },
        // being read: it turns fast, the light goes from its centre to its edge and back
        Some(Seen::Busy) => Pose { turn: t * 6.5, lamp: blink(AMBER, 11.0), scan: 0.5 - 0.5 * (t * 2.2).cos() + 0.001, ..inside },
        // unreadable: it starts, stumbles, starts again
        Some(Seen::Unreadable(_)) => { let k = t % 2.4; Pose { turn: (t / 2.4).floor() * 1.9 + 1.9 * ease(k, 0.0, 1.0) - 0.22 * ease(k, 1.0, 1.2) + 0.22 * ease(k, 1.2, 1.5), lamp: blink(RED, 8.0), worn: ease(t, 0.0, 0.5), mark: ease(t, 0.2, 0.7), ..inside } }
        // another disc: it stops
        Some(Seen::Other(_)) => Pose { turn: 1.4 * ease(t, 0.0, 1.4), lamp: RED, mark: ease(t, 0.2, 0.7), ..inside },
        // open: a shadow of the disc shows where to put it
        Some(Seen::Open) => { let t = t % 3.4; Pose { slide: 1.0, height: 6.0 * (1.0 - ease(t, 0.1, 1.7)), disc: GHOST * ease(t, 0.1, 0.7) * (1.0 - ease(t, 2.7, 3.3)), name: 1.0, ..Default::default() } }
        // closed and empty: the empty tray through the lid, and the button to press
        Some(Seen::Empty) => Pose { clear: 0.80, press: 0.5 - 0.5 * (t * 2.6).cos(), ..Default::default() },
        Some(Seen::Denied(_)) => Pose { lamp: AMBER, mark: ease(t, 0.2, 0.7), ..Default::default() }, None => Pose { there: 0.35, ..Default::default() },
    }
}
impl Pose {
    /// Goes towards another pose, no faster than a drive can, and in an order that can happen: the disc is on the tray, or away, before the tray moves.
    pub fn follow(&mut self, to: Pose, seconds: f32) {
        let step = |a: f32, b: f32, fast: f32| a + (b - a).clamp(-fast * seconds, fast * seconds); let moving = self.slide != to.slide; let gone = self.disc < 0.02;
        let (height, disc) = if !moving { (if gone { to.height } else { step(self.height, to.height, 16.0) }, to.disc) } else if to.slide > 0.5 || to.disc > 0.0 { (step(self.height, 0.0, 16.0), if to.slide > 0.5 { if self.slide > 0.0 && gone { 0.0 } else { self.disc } } else { to.disc }) } else { (self.height, 0.0) }; // the tray goes out with what is on it, comes back with a disc laid down, or with none
        let ready = to.slide > self.slide || (self.disc < 0.02 && to.disc < 0.02) || (self.disc > 0.6 && self.height < 0.05);
        *self = Pose { slide: if ready { step(self.slide, to.slide, 1.5) } else { self.slide }, height, disc: step(self.disc, disc, 3.0), turn: to.turn, clear: step(self.clear, to.clear, 2.0), lamp: to.lamp, name: if gone { to.name } else { step(self.name, to.name, 2.5) }, worn: step(self.worn, to.worn, 3.0), scan: if to.scan > 0.0 && self.slide < 0.02 { to.scan } else { 0.0 }, press: step(self.press, to.press, 4.0), mark: if self.slide > 0.02 { 0.0 } else { step(self.mark, to.mark, 6.0) }, there: step(self.there, to.there, 2.0) };
    }
}
type V = [f32; 3];
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn unit(a: V) -> V { let n = dot(a, a).sqrt(); a.map(|x| x / n) }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn soft(x: f32, from: f32, to: f32) -> f32 { let x = ((x - from) / (to - from)).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }
fn blend(a: V, b: V, t: f32) -> V { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
/// Sizes in centimetres: x to the right, y up, z towards us; the front of the drive is at z = 0.
const HALF: f32 = 7.4;
const TALL: f32 = 4.2;
const DEEP: f32 = 15.5;
const DOOR: [f32; 3] = [6.5, 2.0, 3.15];          // half its width, its bottom, its top
const OUT: f32 = 13.2;                           // how far the tray comes out
const PLATE: f32 = 2.45;
const DISC: f32 = 6.0;
const EYE: V = [-13.0, 21.0, 35.0];
/// The view follows the tray: closed, then open.
const LOOKS_AT: [V; 2] = [[0.0, 1.9, -5.6], [0.9, 2.6, 0.9]];
const NEAR: f32 = 2.2;                          // the height of the view, at a distance of 1, is 1 / NEAR
/// Where a ray enters a box: how far, and the face (0, 1, 2 for x, y, z).
fn enter(o: V, d: V, lo: V, hi: V) -> Option<(f32, usize)> { let (mut near, mut far, mut face) = (0.0f32, f32::MAX, 3); for i in 0..3 { let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]); let (a, b) = if a < b { (a, b) } else { (b, a) }; if a > near { near = a; face = i; } far = far.min(b); } (near < far && face < 3).then_some((near, face)) }
/// Light on the edge of a face: how near it is.
fn rim(d: f32) -> f32 { (1.0 - d / 0.13).clamp(0.0, 1.0) }
struct Scene { p: Pose, right: V, up: V, ahead: V }
impl Scene {
    fn new(p: Pose) -> Scene { let ahead = { let at = blend(LOOKS_AT[0], LOOKS_AT[1], p.slide); unit(std::array::from_fn(|i| at[i] - EYE[i])) }; let right = unit(cross(ahead, [0.0, 1.0, 0.0])); Scene { p, right, up: cross(right, ahead), ahead } }
    /// The top of the disc at a place counted from its centre: its colour, and how solid it is.
    fn disc(&self, x: f32, z: f32) -> Option<(V, f32)> {
        let r = x.hypot(z); if !(0.76..DISC).contains(&r) { return None; } let shine = { let a = (x * 0.42 + z * 0.91) / r; let b = (x * 0.97 - z * 0.25) / r; a.abs().powi(26) * 0.34 + b.abs().powi(60) * 0.22 }; // the light stays where it is while the disc turns
        if r < 1.95 { let ring = rim((r - 1.12).abs() * 1.6) * 0.25 + rim((r - 1.72).abs() * 1.6) * 0.3; return Some(([0.62, 0.67, 0.76].map(|c| c * (0.75 + ring) + shine), 0.62)); }
        if r > 5.86 { return Some(([0.78, 0.81, 0.88].map(|c| c * 0.8 + shine), 0.95)); } let (s, c) = self.p.turn.sin_cos(); let (u, v) = (x * c + z * s, z * c - x * s);
        let k = (r - 1.95) / 3.9; let mut o = blend([0.10, 0.07, 0.27], [0.03, 0.09, 0.24], k); let ray = ((v.atan2(u) * 14.0).sin() * 0.5 + 0.5) * (0.25 + 0.75 * k); o = blend(o, [0.30, 0.17, 0.55], ray * 0.42); for (at, wide) in [(2.08, 0.05), (5.62, 0.075)] { o = blend(o, [0.92, 0.69, 0.22], 1.0 - soft((r - at).abs(), wide * 0.6, wide * 1.4)); }
        let named = self.p.name; if named > 0.0 { let l = pictures::logo(); let one = l.w as f32 / 7.0; let (px, py) = (u * one + l.w as f32 / 2.0, (v + 3.62) * one + l.h as f32 / 2.0); if px >= 1.0 && py >= 1.0 && px < l.w as f32 - 2.0 && py < l.h as f32 - 2.0 { // the game's name, read by its four nearest dots
            let (i, j) = (px as usize, py as usize); let (fx, fy) = (px.fract(), py.fract()); let mut q = [0.0f32; 4]; for (di, dj, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] { let d = l.dots[(j + dj) * l.w + i + di]; for (a, b) in q.iter_mut().zip(d) { *a += b as f32 / 255.0 * w; } } o = std::array::from_fn(|i| o[i] * (1.0 - q[3]) + q[i]); } }
        if v > 2.7 && v < 4.6 { for (y, half, tall) in [(3.05, 1.9, 0.10), (3.45, 1.45, 0.07), (3.75, 1.65, 0.07)] { if (v - y).abs() < tall && u.abs() < half { o = blend(o, [0.80, 0.84, 0.95], 0.55); } } }
        if named < 1.0 { // any disc: bare metal, its colours, a line that shows that it turns
            let hue = (x * 0.8 + z * 0.6) / r; let bow: V = std::array::from_fn(|i| 0.5 + 0.5 * (hue * 9.0 + k * 5.0 + i as f32 * 2.1).cos()); let mut m = blend([0.50, 0.53, 0.60], bow, 0.20).map(|c| c * (0.80 + 0.12 * (r * 9.0).sin().abs())); let line = (v.atan2(u) - 0.6).abs(); if line < 0.05 { m = blend(m, [0.86, 0.88, 0.94], 0.55); }
            if self.p.worn > 0.0 { for (a, b, c, wide) in [(0.62f32, 0.78f32, 2.9f32, 0.05f32), (-0.35, 0.94, 3.6, 0.04), (0.98, -0.19, -3.3, 0.06), (0.17, -0.98, 2.4, 0.04), (0.80, 0.60, -4.2, 0.035)] { let off = (u * a + v * b - c + 0.12 * (u * 3.1 + v * 2.3).sin()).abs(); let along = (u * b - v * a) * 0.5 + c * 0.3; m = blend(m, [0.10, 0.09, 0.10], (1.0 - soft(off, wide, wide * 2.4)) * soft(2.0 - along.abs(), 0.0, 0.8) * 0.85 * self.p.worn); } let stain = (u - 2.3).hypot(v + 2.6); m = blend(m, [0.22, 0.17, 0.12], (1.0 - soft(stain, 0.7, 1.15)) * 0.7 * self.p.worn); }
            o = blend(m, o, named);
        }
        if self.p.scan > 0.0 { let at = 1.95 + self.p.scan * 3.7; let near = (-(r - at).powi(2) * 9.0).exp(); let ray = (-(r - at).powi(2) * 0.9).exp() * (1.0 - soft((v.atan2(u) - 0.6).abs(), 0.0, 0.5)); o = std::array::from_fn(|i| o[i] * (1.0 - 0.35 * near) + [1.0, 0.36, 0.16][i] * (near * 0.85 + ray * 0.35)); }
        Some((o.map(|c| c * 0.95 + shine * 0.8), 1.0))
    }
    fn front(&self, x: f32, y: f32) -> V {
        let h = y / TALL; let mut c = blend([0.075, 0.085, 0.115], [0.21, 0.23, 0.29], h * h).map(|c| c + 0.05 * (1.0 - (x + 2.5).abs() / 9.0).max(0.0)); let edge = (HALF - x.abs()).min(y).min(TALL - y); c = blend(c, [0.52, 0.56, 0.66], rim(edge) * if y > TALL - 0.2 { 0.75 } else { 0.25 });
        let slot = (DOOR[0] + 0.09 - x.abs()).min(y - DOOR[1] + 0.09).min(DOOR[2] + 0.09 - y); if slot > 0.0 { return blend(c, [0.008, 0.009, 0.014], soft(slot, 0.0, 0.05)); }
        let (bx, by) = ((x - 5.55).abs() - 0.62, (y - 1.05).abs() - 0.20); let button = bx.max(0.0).hypot(by.max(0.0)) + bx.max(by).min(0.0) - 0.12; if button < 0.05 { c = blend([0.30, 0.33, 0.41], [0.03, 0.03, 0.05], soft(button, -0.04, 0.03)); if button < -0.05 { c = c.map(|v| v * (0.75 + 0.55 * (y - 0.8) / 0.5)); } } if self.p.press > 0.0 { let k = if button < 0.0 { 0.75 } else { (-button * 5.0).exp() * 0.55 } * self.p.press; for i in 0..3 { c[i] += [0.95, 0.66, 0.16][i] * k; } }
        let led = (x - 4.05).hypot(y - 1.05); let bright = self.p.lamp[0].max(self.p.lamp[1]); c = blend(c, self.p.lamp.map(|v| (v * 1.05 + 0.1 * bright).min(1.0)), 1.0 - soft(led, 0.13, 0.20)); let glow = bright * (-led * led * 3.2).exp() * 0.55; for i in 0..3 { c[i] += self.p.lamp[i] * glow; }
        if (y - 1.05).abs() < 0.035 && (-6.4..-3.4).contains(&x) { c = blend(c, [0.80, 0.60, 0.14], 0.65); } c
    }
    /// What is seen through one point of the picture: x to the right and y up, counted from its middle, its height being 1. Colour already weighed by its solidity, and that.
    fn see(&self, x: f32, y: f32) -> [f32; 4] {
        let d: V = std::array::from_fn(|i| self.ahead[i] * NEAR + self.right[i] * x + self.up[i] * y); let s = self.p.slide * OUT; let at = |t: f32| -> V { std::array::from_fn(|i| EYE[i] + d[i] * t) }; let mut hits: [(f32, V, f32); 6] = [(f32::MAX, [0.0; 3], 0.0); 6]; let mut n = 0; let mut hit = |t: f32, c: V, a: f32| { hits[n] = (t, c, a); n += 1; };
        if let Some((t, face)) = enter(EYE, d, [-HALF, 0.0, -DEEP], [HALF, TALL, 0.0]) {
            let q = at(t); match face {
                2 => hit(t, self.front(q[0], q[1]), 1.0), 0 => { let e = (TALL - q[1]).min(q[1]).min(-q[2]); hit(t, blend([0.05, 0.055, 0.08], [0.26, 0.29, 0.36], rim(e) * 0.7).map(|c| c * (0.7 + 0.5 * q[1] / TALL)), 1.0); }
                _ => { let e = (HALF - q[0].abs()).min(-q[2]).min(q[2] + DEEP); let streak = 1.0 - soft(((q[0] * 0.8 + q[2] * 0.45) + 4.6).abs(), 0.2, 3.2); let c = blend([0.155, 0.17, 0.215], [0.31, 0.34, 0.42], streak * 0.7 + 0.25 * (q[2] + DEEP) / DEEP); let c = blend(c, [0.62, 0.66, 0.76], rim(e) * 0.8); let inner = soft(e, 0.7, 1.0); hit(t, c, 1.0 - self.p.clear * inner); }
            }
        }
        let door = |x: f32, y: f32| { let e = (DOOR[0] - x.abs()).min(y - DOOR[1]).min(DOOR[2] - y); let h = (y - DOOR[1]) / (DOOR[2] - DOOR[1]); blend(blend([0.10, 0.11, 0.15], [0.20, 0.22, 0.28], h * h).map(|c| c + 0.05 * (1.0 - (x + 2.5).abs() / 9.0).max(0.0)), [0.55, 0.59, 0.69], rim(e) * if h > 0.8 { 0.7 } else { 0.2 }) };
        if let Some((t, face)) = enter(EYE, d, [-DOOR[0], DOOR[1], s - 0.3], [DOOR[0], DOOR[2], s + 0.04]) { let q = at(t); hit(t, match face { 2 => door(q[0], q[1]), 1 => [0.30, 0.33, 0.41], _ => [0.09, 0.10, 0.13] }, 1.0); }
        let from = s - 0.3 - 12.9; let middle = s - 0.3 - 6.45; if let Some((t, face)) = enter(EYE, d, [-6.3, PLATE - 0.32, from], [6.3, PLATE, s - 0.3]) {
            let q = at(t); let mut c = [0.115, 0.125, 0.16]; if face == 1 {
                let (x, z) = (q[0], q[2] - middle); let r = x.hypot(z); c = c.map(|c| c * (1.15 + 0.03 * (z + 6.0))); c = blend(c, [0.055, 0.06, 0.08], soft(6.22 - r, 0.0, 0.12)); c = blend(c, [0.42, 0.46, 0.55], rim((r - 6.2).abs()) * if z < 0.0 { 0.15 } else { 0.6 }); c = blend(c, [0.30, 0.33, 0.41], rim((r - 4.1).abs()) * 0.35);
                if x.abs() < 1.5 && (-6.0..1.6).contains(&z) && (z < 0.0 || r < 1.55) { c = blend(c, [0.006, 0.007, 0.012], soft((1.5 - x.abs()).min(1.6 - r.min(if z < 0.0 { 0.0 } else { r })), 0.0, 0.1)); } if r < 0.72 { c = [0.36, 0.38, 0.45].map(|c| c * (1.1 - r * 0.6)); } else if r < 1.25 { c = [0.10, 0.11, 0.14]; } // the motor under the disc
                let h = self.p.height; let shade = self.p.disc * (0.62 - h * 0.045) * (1.0 - soft(r, 5.9 - h * 0.28, 6.1 + h * 0.34)); c = c.map(|c| c * (1.0 - shade)); c = blend(c, [0.0, 0.0, 0.0], 0.6 * (1.0 - soft(q[2], 0.0, 1.6))); // the shadow of the disc, then of the drive
            } else { c = c.map(|c| c * 0.6); } hit(t, c, 1.0);
        }
        if self.p.disc > 0.0 { let y = PLATE + 0.12 + self.p.height; let t = (y - EYE[1]) / d[1]; let q = at(t); if let Some((c, a)) = self.disc(q[0], q[2] - middle) { hit(t, c, a * self.p.disc); } }
        { let t = -EYE[1] / d[1]; if t > 0.0 { let q = at(t); let away = |hx: f32, a: f32, b: f32| (q[0].abs() - hx).max(0.0).hypot((a - q[2]).max(q[2] - b).max(0.0)); let mut a = 0.60 * (-away(HALF, -DEEP, 0.0) / 1.5).exp(); if s > 0.1 { a = a.max(0.42 * (-away(6.2, 0.0, s) / 1.8).exp()); } let glow = self.p.lamp[0].max(self.p.lamp[1]) * (-((q[0] - 4.05).powi(2) + (q[2] - 0.6).powi(2)) * 0.5).exp() * 0.16; hit(t, self.p.lamp.map(|c| c * glow), a.min(0.9)); } }
        let h = &mut hits[..n]; h.sort_unstable_by(|a, b| a.0.total_cmp(&b.0)); let mut o = [0.0f32; 4]; for (_, c, a) in h.iter() { let k = (1.0 - o[3]) * a; for i in 0..3 { o[i] += c[i].clamp(0.0, 1.0) * k; } o[3] += k; if o[3] > 0.995 { break; } } o
    }
}
/// Draws it inside a rectangle of the page (see overlay.rs), over what is there.
pub fn paint(p: &Pose, [x, y, wide, tall]: [f32; 4], to: &mut [u32], w: usize, h: usize) {
    let k = h as f32 / 1080.0; let (left, top) = (x * k + w as f32 / 2.0, y * k); let (x0, x1) = (left.max(0.0) as usize, ((left + wide * k) as usize).min(w)); let (y0, y1) = (top.max(0.0) as usize, ((top + tall * k) as usize).min(h)); if x0 >= x1 || y0 >= y1 { return; }
    let s = Scene::new(*p); let one = 1.0 / (tall * k); let (cx, cy) = (left + wide * k / 2.0, top + tall * k / 2.0); let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8); let rows = (y1 - y0).div_ceil(n * 3); let next = std::sync::Mutex::new(to[y0 * w..y1 * w].chunks_mut(rows * w).enumerate());
    std::thread::scope(|t| for _ in 0..n { t.spawn(|| while let Some((i, part)) = { let mut l = next.hold(); l.next() } { for (j, row) in part.chunks_mut(w).enumerate() { let py = (y0 + i * rows + j) as f32; for (px, d) in row[x0..x1].iter_mut().enumerate() {
        let mut o = [0.0f32; 4]; for (a, b) in [(0.125, 0.375), (0.375, 0.875), (0.625, 0.125), (0.875, 0.625)] { let q = s.see(((x0 + px) as f32 + a - cx) * one, (cy - py - b) * one); for i in 0..4 { o[i] += q[i] * 0.25; } }
        let there = s.p.there; o = o.map(|v| v * there); if o[3] > 0.003 { let mut v = 0; for i in 0..3 { let old = (*d >> (16 - 8 * i) & 255) as f32; v = v << 8 | (o[i] * 255.0 + old * (1.0 - o[3]) + 0.5).clamp(0.0, 255.0) as u32; } *d = v; }
    } } }); });
}
