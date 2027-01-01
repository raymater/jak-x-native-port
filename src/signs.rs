//! The buttons that the game names in its menus and messages, drawn as those of what the player really holds: their gamepad, or the keys of
//! the keyboard they chose. The game writes them with its letters, piece by piece; the renderer recognises the pieces (see `Pieces`) and puts
//! one of these drawings in their place. Nothing changes in the game's memory.
use crate::ink::Ink;
use crate::input::gamepad::Model;
use crate::input::keys::{self, Bindings};
use crate::looks::{self, CROSS_PAD, LEFT_STICK, SIDEWAYS, SIGNS, UP_DOWN};
/// What stands for one of the console's buttons.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sign { Button(Model, u8), Key(u8, bool), Keys([u8; 4], u8, bool) } // Keys: up, left, down, right, and which of them count; true: in French
/// For each player, what stands for each button (`looks`' numbers). split: the lower half of the screen is the second player's.
#[derive(Clone, PartialEq, Debug)]
pub struct Signs { pub of: [[Sign; SIGNS]; 2], pub split: bool }
/// What a player holds: a gamepad, or the keyboard.
pub type Held = Option<Model>;
/// `menu`: a menu is up: there the buttons of a gamepad are where everyone expects them, and Enter and Escape do what they do everywhere.
pub fn signs(held: Held, b: &Bindings, menu: bool, usual: bool, french: bool) -> [Sign; SIGNS] {
    std::array::from_fn(|i| {
        if let Some(m) = held { return Sign::Button(m, if i < 16 && !menu { b.pad[i] } else { i as u8 }); }
        let key = |a: usize| b.keys[a][0]; let four = |a: [usize; 4], lit| Sign::Keys(a.map(key), lit, french);
        match i { CROSS_PAD => four([4, 7, 6, 5], 15), SIDEWAYS => four([4, 7, 6, 5], 0b1010), UP_DOWN => four([4, 7, 6, 5], 0b0101), LEFT_STICK => four([18, 16, 19, 17], 15), looks::RIGHT_STICK => four([22, 20, 23, 21], 15), _ => Sign::Key([keys::ENTER, keys::ESCAPE].into_iter().find(|k| menu && usual && crate::menu::Menu::keys(|x| x == *k) >> i & 1 != 0).unwrap_or(key(i)), french) }
    })
}
/// How many points high a drawing is.
pub const TALL: usize = 128;
impl Sign {
    /// Its width for a height of 1.
    pub fn wide(self) -> f32 { match self { Sign::Key(k, f) if keys::label(k, f).chars().count() > 2 => 1.5, Sign::Keys(..) => 1.5, _ => 1.0 } }
    /// Where it goes: around `x`, `y`, `tall` high, `ratio` being how much wider than high the game's points are, and `room` what is free on its left. A wide
    /// key grows to the left, as words follow on the right, and becomes smaller rather than touch the word before it.
    pub fn lay(self, x: f32, y: f32, tall: f32, room: f32, ratio: f32) -> [f32; 4] {
        let half = tall / 2.0 * ratio; let full = 2.0 * half * self.wide(); let small = ((room + half) / full).clamp(1.0 / self.wide(), 1.0); let x1 = x + half; let h = tall / 2.0 * small; [x1 - full * small, y - h, x1, y + h]
    }
    /// The drawing, with its smaller and smaller copies, for the console's way of mixing: colours apart from what they cover, 128 when they cover all.
    /// `flat`: only its shape, in white, to be given the colour of an outline or a shadow.
    pub fn draw(self, flat: bool) -> (u32, Vec<Vec<u8>>) {
        let w = (TALL as f32 * self.wide()) as usize; let mut i = Ink::new(w, TALL, 104.0); i.from(52.0 * self.wide(), 52.0);
        match self {
            Sign::Button(m, b) => looks::button(&mut i, m, b as usize), Sign::Key(k, f) => looks::key(&mut i, &keys::label(k, f), 100.0 * self.wide(), None),
            Sign::Keys(k, lit, f) => for (n, (x, y)) in [(0.0, -25.0), (-50.0, 25.0), (0.0, 25.0), (50.0, 25.0)].into_iter().enumerate() { i.zoomed(x, y, 0.49, |i| looks::key(i, &keys::label(k[n], f), 100.0, (lit >> n & 1 != 0).then_some(0xb5790a))); },
        }
        let mut all: Vec<(usize, usize, Vec<[f32; 4]>)> = vec![(w, TALL, i.done().into_iter().map(|p| { let a = p[3] as f32; if flat { [255.0, 255.0, 255.0, a] } else { [p[0] as f32, p[1] as f32, p[2] as f32, a] } }).collect())]; // each copy: the mean of four points, by how much each covers
        while all.len() < levels() {
            let (w, h, p) = all.last().unwrap(); let (nw, nh) = ((w / 2).max(1), h / 2); let mut o = vec![[0.0; 4]; nw * nh];
            for y in 0..nh { for x in 0..nw { let q = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| p[(y * 2 + b) * w + (x * 2 + a).min(w - 1)]); let a: f32 = q.iter().map(|q| q[3]).sum(); o[y * nw + x] = std::array::from_fn(|i| if i == 3 { a / 4.0 } else if a > 0.0 { q.iter().map(|q| q[i] * q[3]).sum::<f32>() / a } else { 0.0 }); } } all.push((nw, nh, o));
        }
        for n in (0..all.len() - 1).rev() { let (nw, nh, small) = { let s = &all[n + 1]; (s.0, s.1, s.2.clone()) }; let (w, _, p) = &mut all[n]; for (k, q) in p.iter_mut().enumerate() { if q[3] == 0.0 { let s = small[(k / *w / 2).min(nh - 1) * nw + (k % *w / 2).min(nw - 1)]; q[..3].copy_from_slice(&s[..3]); } } } // what covers nothing takes the colour next to it: no dark edge
        (w as u32, all.into_iter().map(|(_, _, p)| p.into_iter().flat_map(|q| [q[0] as u8, q[1] as u8, q[2] as u8, (q[3] * 128.0 / 255.0 + 0.5) as u8]).collect()).collect())
    }
}
pub fn levels() -> usize { TALL.ilog2() as usize - 1 }
/// One piece of a sign as the game draws it: where on its sheet of letters (column and row), where on the screen, and its colour.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece { pub cell: (i32, i32), pub at: [f32; 4], pub color: [u8; 4] }
/// What becomes of a piece: drawn as it is, not at all, or a sign (its number) in place of all the pieces: around this point, so high, with so much
/// free on its left, and in this colour. `flat`: an outline or a shadow. The game draws those of a word before the word, letter by letter, in dark
/// copies a little aside; a sign must have its own, or those of the console's button would show behind it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fate { Keep, Drop, Sign { sign: usize, x: f32, y: f32, tall: f32, room: f32, color: [u8; 3], flat: bool } }
type Rect = [f32; 4];
fn alike(a: Rect, b: Rect, by: f32) -> bool { (0..4).all(|i| (a[i] - b[i]).abs() <= by) }
fn middle(a: Rect) -> (f32, f32) { ((a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0) }
/// The last few things seen, the oldest forgotten first.
struct Few<const N: usize>([Rect; N], usize);
impl<const N: usize> Default for Few<N> { fn default() -> Self { Few([[f32::MAX; 4]; N], 0) } }
impl<const N: usize> Few<N> { fn add(&mut self, r: Rect) { self.0[self.1 % N] = r; self.1 += 1; } fn any(&self, f: impl Fn(Rect) -> bool) -> bool { self.0.iter().any(|r| r[0] != f32::MAX && f(*r)) } }
/// The pieces seen so far of the signs being drawn. A piece may come twice, as two triangles.
#[derive(Default)]
pub struct Pieces { last: Option<Piece>, discs: Few<12>, plates: Few<32>, lamps: Few<16>, words: Few<16>, sticks: Few<12>, cross: (Rect, u8), dark: [Vec<Rect>; 4], put: (usize, f32, f32, f32) }
const PLATE: [u8; 3] = [29; 3];
const FACES: [((i32, i32), u8, usize); 4] = [((3, 5), 101, 12), ((8, 5), 122, 13), ((6, 3), 120, 14), ((9, 2), 122, 15)]; // and the strongest of its three colours
const NAMED: [((i32, i32), usize); 4] = [((2, 14), 11), ((3, 14), 10), ((4, 14), 9), ((5, 14), 8)];
const ARROWS: [(i32, i32); 4] = [(5, 15), (6, 15), (4, 15), (7, 15)]; // left, top, bottom, right: the order they come in
const RED: [u8; 3] = [128, 21, 0];
const STICK: (i32, i32) = (9, 13);
const AROUND: [(i32, i32); 8] = [(6, 14), (7, 14), (0, 15), (1, 15), (2, 15), (3, 15), (8, 15), (9, 15)]; // the small green arrows around the stick
impl Pieces {
    /// A new picture begins.
    pub fn turn(&mut self) { self.last = None; self.discs = Few::default(); self.plates = Few::default(); self.words = Few::default(); self.sticks = Few::default(); for d in &mut self.dark { d.clear(); } self.put = Default::default(); }
    fn put(&mut self, sign: usize, at: Rect, tall: f32, c: [u8; 4], usual: u8) -> Fate {
        let (x, y) = middle(at); let most = c[..3].iter().copied().max().unwrap(); let flat = most < 48; let all = (most as u32 * 128 / usual as u32).min(128) as u8;
        let near = self.put.0 == sign && (self.put.1 - x).abs() < 4.0 && (self.put.2 - y).abs() < 4.0; // another copy of the same: as large
        let room = if near { self.put.3 } else { self.words.0.iter().filter(|r| r[0] != f32::MAX && r[1] < y && r[3] > y && r[2] <= x).map(|r| x - r[2]).fold(f32::MAX, f32::min) }; self.put = (sign, x, y, room);
        Fate::Sign { sign, x, y, tall, room, color: if flat { [c[0], c[1], c[2]] } else { [all; 3] }, flat }
    }
    pub fn see(&mut self, p: Piece) -> Fate {
        let is = |c: [u8; 3]| (0..3).all(|i| p.color[i].abs_diff(c[i]) <= 1); let dark = p.color[..3].iter().all(|c| *c < 48); let (x, y) = middle(p.at); let high = p.at[3] - p.at[1];
        let again = self.last == Some(p); self.last = if again { None } else { Some(p) }; let on_disc = self.discs.any(|d| alike(d, p.at, 0.3));
        match p.cell {
            (4, 5) if !dark => { if !again { self.lamps.add(p.at); } Fate::Keep } // a lamp, red or of another colour
            (4, 5) if !is(PLATE) && self.lamps.any(|l| alike(l, p.at, 8.0)) => Fate::Keep, // and its shadow
            (4, 5) => { if !again { self.discs.add(p.at); } Fate::Drop }
            (0..=3, 16..=17) if dark => { if !again { self.plates.add(p.at); } Fate::Drop }
            (6, 5) | (5, 8) if on_disc => Fate::Drop, // the shine on a round button
            c if on_disc && let Some(f) = FACES.iter().find(|f| f.0 == c) => if again { Fate::Drop } else { self.put(f.2, p.at, high * 1.25, p.color, f.1) },
            c if let Some(f) = NAMED.iter().find(|f| f.0 == c) && self.plates.any(|r| r[0] <= x && r[2] >= x && r[1] <= y && r[3] >= y) => if again { Fate::Drop } else { self.put(f.1, p.at, high * 1.45, p.color, 128) },
            STICK if dark || is([128; 3]) => if again { Fate::Drop } else { self.sticks.add(p.at); self.put(LEFT_STICK, p.at, high * 1.3, p.color, 128) },
            c if AROUND.contains(&c) && self.sticks.any(|s| { let (a, b) = middle(s); (x - a).abs() < (s[2] - s[0]) * 2.0 && (y - b).abs() < high * 1.3 }) => Fate::Drop,
            c if let Some(n) = ARROWS.iter().position(|a| *a == c) && (is(RED) || is(PLATE)) => {
                if again { return Fate::Drop; } let (at, lit) = &mut self.cross; if n == 0 { (*at, *lit) = (p.at, 0); } *at = join(*at, p.at); if is(RED) { *lit |= 1 << [3, 0, 2, 1][n]; } // up, right, down, left as the buttons' own numbers
                if n < 3 { return Fate::Drop; } let at = *at; let sign = match *lit { 1 => 4, 2 => 5, 4 => 6, 8 => 7, 0b1010 => SIDEWAYS, 0b0101 => UP_DOWN, _ => CROSS_PAD }; self.put(sign, at, at[3] - at[1], [128; 4], 128)
            }
            c if dark && let Some(n) = ARROWS.iter().position(|a| *a == c) => { // the copies of an arrow all come before those of the next one
                if again { return Fate::Drop; } if n == 0 && !self.dark[3].is_empty() { for d in &mut self.dark { d.clear(); } } self.dark[n].push(p.at); if n < 3 { return Fate::Drop; }
                let i = self.dark[3].len() - 1; let Some(at) = (0..3).map(|k| self.dark[k].get(i).copied()).try_fold(p.at, |a, b| b.map(|b| join(a, b))) else { return Fate::Drop }; self.put(CROSS_PAD, at, at[3] - at[1], p.color, 128)
            }
            _ => { if !again { self.words.add(p.at); } Fate::Keep }
        }
    }
}
fn join(a: Rect, b: Rect) -> Rect { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }
