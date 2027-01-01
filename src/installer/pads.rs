//! The installer in the hands of a gamepad: any the game knows, the controls of a handheld console included. Only while its window is the one in use: while it
//! works, another game may well be played with the same gamepad.
use crate::core::stop::env;
use crate::input::{CIRCLE, CROSS, DOWN, LEFT, NAMES, PadState, RIGHT, START, TRIANGLE, UP, gamepad::{Gamepad, Model}};
use std::time::{Duration, Instant};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way { Up, Down, Left, Right }
/// Next: whatever is chosen, the button that goes on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press { Go(Way), Accept, Back, Next }
const WAYS: [(u16, Way); 4] = [(UP, Way::Up), (DOWN, Way::Down), (LEFT, Way::Left), (RIGHT, Way::Right)];
/// How long a direction is held before it repeats, then between two.
const HELD: Duration = Duration::from_millis(420);
const AGAIN: Duration = Duration::from_millis(95);
/// last: the one that was used last; was: what was held at the last look; again: when a direction repeats; script: PS2RT_REMOTE, a file whose new lines are buttons to press, for the tests.
pub struct Pads { all: [Gamepad; 4], search: Instant, was: u16, again: Instant, pub last: Option<Model>, script: Option<(String, usize)>, queue: Vec<u16> }
impl Default for Pads { fn default() -> Self { let now = Instant::now(); Pads { all: Default::default(), search: now, was: !0, again: now, last: None, script: env("PS2RT_REMOTE").map(|p| (p, 0)), queue: vec![] } } }
/// The buttons held, the left stick being one of the directions.
fn held(s: &PadState) -> u16 {
    let (x, y) = (s.lx as i32 - 128, s.ly as i32 - 128); let far = |v: i32| v.abs() > 72; s.buttons | if !far(x) && !far(y) { 0 } else if x.abs() > y.abs() { if x < 0 { LEFT } else { RIGHT } } else if y < 0 { UP } else { DOWN }
}
impl Pads {
    /// What was pressed since the last look. here: the window is the one in use.
    pub fn poll(&mut self, here: bool) -> Vec<Press> {
        let now = Instant::now(); if now >= self.search { self.search = now + Duration::from_secs(1); for p in crate::sys::pads::list() { if self.all.iter().any(|o| o.there() && o.path == p) { continue; } let Some(k) = self.all.iter().position(|p| !p.there()) else { break }; self.all[k].open(&p); if self.all[k].there() { self.was = !0; if crate::body::mine().shape == crate::body::Shape::Hand && self.last.is_none() { self.last = self.all[k].model(); } } } }
        let mut now_held = 0; let mut model = None; for p in &mut self.all { p.update(); let h = held(&p.state); if h != 0 { now_held |= h; model = p.model(); } }
        if let Some((path, seen)) = &mut self.script && let Ok(t) = std::fs::read_to_string(&*path) { for l in t.get(*seen..).unwrap_or("").lines() { if let Some(b) = NAMES.iter().position(|n| *n == l.trim()) { self.queue.extend([1 << b, 0]); } } *seen = t.len(); }
        if !self.queue.is_empty() { now_held = self.queue.remove(0); model = Some(Model::Xbox); } let v = self.pressed(now_held, now); if !here { return vec![]; } if !v.is_empty() { self.last = model; } v
    }
    fn pressed(&mut self, held: u16, now: Instant) -> Vec<Press> {
        let new = held & !self.was; let mut v = vec![]; for (b, w) in WAYS { if new & b != 0 { v.push(Press::Go(w)); self.again = now + HELD; } else if held & self.was & b != 0 && self.was != !0 && now >= self.again { v.push(Press::Go(w)); self.again = now + AGAIN; } }
        for (b, p) in [(CROSS, Press::Accept), (CIRCLE | TRIANGLE, Press::Back), (START, Press::Next)] { if new & b != 0 { v.push(p); } } self.was = held; v
    }
}
/// From this one of these places (left, top, width, height), the nearest in that direction; None: nothing there.
pub fn next(all: &[[f32; 4]], from: usize, way: Way) -> Option<usize> {
    let turn = |r: &[f32; 4]| { let [x, y, w, h] = *r; match way { Way::Down => [x, y, w, h], Way::Up => [x, -y - h, w, h], Way::Right => [y, x, h, w], Way::Left => [y, -x - w, h, w] } }; let f = turn(all.get(from)?); // as if it were always downwards
    all.iter().enumerate().filter(|(i, _)| *i != from).filter_map(|(i, r)| { let r = turn(r); let ahead = r[1] - (f[1] + f[3]); if ahead < -2.0 { return None; } let aside = (r[0] - (f[0] + f[2])).max(f[0] - (r[0] + r[2])).max(0.0); Some((i, ahead + aside * 3.0 + (r[0] + r[2] / 2.0 - f[0] - f[2] / 2.0).abs() * 0.05)) }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0)
}
