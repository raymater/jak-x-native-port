//! The installer's window, drawn by the processor with the letters of the game's own menu: mouse, keyboard or gamepad. Behind the pages, the
//! artworks of the game; while it installs, they follow one another.
use crate::core::locks::Hold;
use crate::core::storage::Storage;
use super::{*, browse::{Browse, SHOWN}, disks::{self, Disk}, drive::{self, Pose}, language::LANGUAGES, pads::{self, Pads, Press, Way}, pictures::Sign};
use crate::input::{CIRCLE, CROSS, gamepad::Model};
use crate::menu::{DIM, GOLD, PALE, VIOLET, YELLOW};
use crate::video::{overlay::{Art, Color, Sheet}, window::Window};
use early::Early;
use ride::Ride;
use machine::{Level, Machine};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed}};
use std::time::{Duration, Instant};
const LEFT: f32 = -365.0; // the pages, right of the list of steps
const WIDE: f32 = 1130.0;
const EDGE: f32 = -411.0; // between the two
const RED: Color = [1.0, 0.45, 0.38, 1.0];
const GREEN: Color = [0.42, 0.85, 0.50, 1.0];
const LINE: Color = [0.10, 0.13, 0.22, 0.82];
const OVER: Color = [0.17, 0.21, 0.36, 0.95];
const USED: Color = [0.43, 0.33, 0.78, 1.0];
const ROOM: Color = [0.20, 0.42, 0.32, 1.0];
const DARK: Color = [0.02, 0.03, 0.06, 1.0];
const LIT: Color = [0.48, 0.33, 0.86, 1.0];
const BAND: f32 = 800.0; // where the progress of the installation begins, under the animation
const VEIL: f32 = 0.65; // how much black is over the artwork there, for the animation to stand out
const FADE: f32 = 1.6;
const TURN: f32 = 0.45; // from one page to another
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Language, Disc, Image, Browse, Computer, Place, Dlss, Work, End, Failed, Remove, Removed }
/// One drawing of a page, and what the player does meanwhile. signs: the icons, over the rest: which, where, how large. low: how far down the words go. flags: those of the languages: which, where, how wide. drive: the moving disc drive, and where. rings: the shares of the drives, over the rest as the icons are. tip: what is written over all the rest, while something is pointed at. spots: where everything that can be pressed is; leave: the player goes back; go: which way they move; pad: the gamepad they hold; wheel: how far the lists roll.
#[derive(Default)]
pub struct Ui { pub o: Sheet, signs: Vec<(Sign, [f32; 3], Color)>, flags: Vec<(usize, [f32; 3])>, at: [f32; 2], click: bool, accept: bool, focus: Option<usize>, count: usize, main: usize, spots: Vec<[f32; 4]>, leave: bool, go: Option<Way>, pad: Option<Model>, wheel: i32, low: f32, drive: Option<(Pose, [f32; 4])>, tip: Sheet, rings: Vec<Ring> }
/// Where, how large, how thick, and the shares it shows.
type Ring = ([f32; 4], Vec<(f32, Color)>);
impl Ui {
    fn over(&self, x: f32, y: f32, w: f32, h: f32) -> bool { (x..x + w).contains(&self.at[0]) && (y..y + h).contains(&self.at[1]) }
    /// The focus moves that way; the first time, it shows on the button that goes on.
    fn turn(&mut self, w: Way) { self.focus = Some(match self.focus { Some(f) => pads::next(&self.spots, f, w).unwrap_or(f), None => if self.main < self.count { self.main } else { 0 } }); }
    /// The number of what can be pressed there.
    fn place(&mut self, x: f32, y: f32, w: f32, h: f32) -> usize { self.spots.push([x, y, w, h]); self.count += 1; self.count - 1 }
    /// The button that goes back; the gamepad has one of its own for that.
    fn back(&mut self, x: f32, y: f32, w: f32) -> bool { let r = self.button(x, y, w, words::BACK.now(), false); r || std::mem::take(&mut self.leave) }
    /// Something to press; returns: chosen now, pointed at.
    fn spot(&mut self, x: f32, y: f32, w: f32, h: f32, main: bool) -> (bool, bool) {
        let i = self.place(x, y, w, h); if main { self.main = i; } let on = self.over(x, y, w, h); let focus = self.focus == Some(i); if focus { self.o.box_(x - 4.0, y - 4.0, w + 8.0, h + 8.0, 14.0, YELLOW); }
        (on && self.click || self.accept && (focus || main && self.focus.is_none()), on || focus)
    }
    fn button(&mut self, x: f32, y: f32, w: f32, t: &str, main: bool) -> bool { let (r, on) = self.spot(x, y, w, 62.0, main); self.o.box_(x, y, w, 62.0, 12.0, if on { LIT } else if main { VIOLET } else { [0.18, 0.22, 0.36, 1.0] }); self.o.text(x + w / 2.0, y + 41.0, 27.0, 0.5, w - 30.0, if main || on { YELLOW } else { PALE }, t); r }
    fn sign(&mut self, s: Sign, x: f32, y: f32, size: f32, c: Color) { self.signs.push((s, [x, y, size], c)); }
    /// How to turn Resizable BAR on, by maker of motherboard: shown while the "i" is pointed at. mine: whose this one is. The menus of the UEFI are named as they are there, in English.
    /// That one is shown alone at first, on top; the others come under it, once asked for (`all`). Without a known maker, all of them.
    fn bar_help(&mut self, y: f32, mine: Option<usize>, all: bool) {
        const PC: &str = "Above 4G Decoding = Enabled    Re-Size BAR Support = Auto"; const ROWS: [(&str, &str, [&str; 2]); 4] = [("F2", "F7", ["Advanced > PCI Subsystem Settings", PC]), ("", "F2", ["Settings > IO Ports", PC]),
            ("", "F7", ["Settings > Advanced > PCI Subsystem Settings", "Above 4G memory = Enabled    Re-Size BAR Support = Enabled"]), ("F2", "F6", ["Advanced > Chipset Configuration", "Above 4G Decoding = Enabled    Clever Access Memory = Enabled"])];
        const W: f32 = WIDE; let all = all || mine.is_none(); let mut rows: Vec<usize> = (0..ROWS.len()).filter(|i| all || mine == Some(*i)).collect(); rows.sort_by_key(|i| mine != Some(*i)); let o = &mut self.tip; let care = Self::cut(18.0, W - 56.0, words::BAR_CARE.now()); let keys = Self::cut(19.0, W - 56.0, words::BAR_KEYS.now()); let h = 62.0 + keys.len() as f32 * 26.0 + rows.len() as f32 * 95.0 + if mine.is_some() { 34.0 } else { 0.0 } + care.len() as f32 * 24.0 + 20.0; let x = LEFT;
        let edge = |v: f32, up: bool| { let row = 185.0 + ((v - 185.0) / 78.0).floor() * 78.0; if v < 185.0 || v > row + 68.0 { v } else if up { row - 3.0 } else { row + 71.0 } }; let low = y - 18.0; // the lines behind it are hidden whole, or not at all
        let (top, low) = if low - h >= 6.0 { (edge(low - h, true), low) } else { (6.0, edge(6.0 + h, false)) }; let (y, more) = (top, (low - top - h) / 2.0); let h = low - top;
        o.box_(x - 3.0, y - 3.0, W + 6.0, h + 6.0, 18.0, GOLD); o.box_(x, y, W, h, 16.0, [0.035, 0.05, 0.10, 1.0]); let y = y + more; o.text(x + 28.0, y + 40.0, 26.0, 0.0, W - 60.0, YELLOW, words::BAR_HOW.now()); let mut at = y + 72.0; for l in &keys { o.text(x + 28.0, at, 19.0, 0.0, W - 56.0, PALE, l); at += 26.0; } at -= 12.0;
        for i in rows {
            let (first, second, lines) = &ROWS[i]; let own = mine == Some(i); o.box_(x + 16.0, at, W - 32.0, 90.0, 11.0, if own { VIOLET } else { [0.09, 0.12, 0.21, 1.0] }); o.text(x + 34.0, at + 29.0, 25.0, 0.0, 200.0, if own { YELLOW } else { GOLD }, crate::body::BOARDS[i]); let open = if first.is_empty() { words::DELETE.now().to_string() } else { format!("{} {} {first}", words::DELETE.now(), words::OR.now()) }; o.text(x + 34.0, at + 57.0, 18.0, 0.0, 236.0, PALE, &words::THEN.with(&[&open, second]));
            if own { o.text(x + 34.0, at + 80.0, 17.0, 0.0, 236.0, YELLOW, words::BAR_MINE.now()); } for (k, l) in lines.iter().enumerate() { o.text(x + 290.0, at + 37.0 + k as f32 * 30.0, 21.0, 0.0, W - 320.0, PALE, l); } at += 95.0;
            if own { o.text(x + 34.0, at + 20.0, 20.0, 0.0, W - 70.0, YELLOW, &format!("{}   {}", if all { "▲" } else { "▼" }, if all { &words::BAR_FEWER } else { &words::BAR_OTHERS }.now())); at += 34.0; }
        } at += 19.0; for l in &care { o.text(x + 28.0, at, 18.0, 0.0, W - 56.0, DIM, l); at += 24.0; }
    }
    /// A list that opens: what is chosen, and under it, while it is open, all there is. Returns what was just picked.
    fn list(&mut self, y: f32, all: &[(usize, &str, &str)], now: usize, open: &mut bool) -> Option<usize> {
        const TALL: f32 = 72.0; const ROW: f32 = 62.0; let (r, on) = self.spot(LEFT, y, WIDE, TALL, false); let line = |u: &mut Ui, y: f32, tall: f32, (flag, t, more): (usize, &str, &str), c: Color| { u.flags.push((flag, [LEFT + 26.0, y + (tall - 34.0) / 2.0, 51.0])); u.o.text(LEFT + 102.0, y + tall / 2.0 + 10.0, 29.0, 0.0, 320.0, c, t); u.o.text(LEFT + WIDE - 80.0, y + tall / 2.0 + 9.0, 22.0, 1.0, 600.0, DIM, more); };
        self.o.box_(LEFT, y, WIDE, TALL, 12.0, if on || *open { YELLOW } else { GOLD }); self.o.box_(LEFT + 2.0, y + 2.0, WIDE - 4.0, TALL - 4.0, 10.0, [0.15, 0.13, 0.27, 1.0]); line(self, y, TALL, all[now], YELLOW); self.sign(if *open { Sign::Up } else { Sign::Down }, LEFT + WIDE - 60.0, y + 18.0, 36.0, YELLOW); if r { *open = !*open; self.accept = false; self.click = false; return None; } if !*open { return None; }
        let top = y + TALL + 8.0; let tall = ROW * all.len() as f32 + 16.0; self.o.box_(LEFT, top, WIDE, tall, 14.0, GOLD); self.o.box_(LEFT + 2.0, top + 2.0, WIDE - 4.0, tall - 4.0, 12.0, [0.055, 0.07, 0.13, 1.0]); let mut picked = None;
        for (i, l) in all.iter().enumerate() {
            let y = top + 8.0 + i as f32 * ROW; let n = self.place(LEFT + 8.0, y, WIDE - 16.0, ROW); let on = self.over(LEFT + 8.0, y, WIDE - 16.0, ROW); let focus = self.focus == Some(n); if on || focus { self.o.box_(LEFT + 8.0, y + 1.0, WIDE - 16.0, ROW - 2.0, 9.0, if on { OVER } else { VIOLET }); }
            line(self, y, ROW, *l, if i == now || focus { YELLOW } else { PALE }); if i == now { self.sign(Sign::Check, LEFT + WIDE - 58.0, y + 15.0, 32.0, YELLOW); } if on && self.click || focus && self.accept { picked = Some(i); }
        }
        if picked.is_some() || self.click { *open = false; } self.accept = false; self.click = false; picked // a click elsewhere closes it, and does nothing else
    }
    /// One answer of several, with what it means under it.
    fn option(&mut self, y: f32, t: &str, more: &str, mine: bool) -> bool {
        let (r, on) = self.spot(LEFT, y, WIDE, 84.0, false); if mine { self.o.box_(LEFT, y, WIDE, 84.0, 12.0, GOLD); self.o.box_(LEFT + 2.0, y + 2.0, WIDE - 4.0, 80.0, 10.0, [0.15, 0.13, 0.27, 1.0]); self.sign(Sign::Check, LEFT + 23.0, y + 25.0, 34.0, YELLOW); } else { self.o.box_(LEFT, y, WIDE, 84.0, 12.0, if on { OVER } else { LINE }); }
        self.o.text(LEFT + 82.0, y + 37.0, 26.0, 0.0, WIDE - 104.0, if mine { YELLOW } else { PALE }, t); self.o.text(LEFT + 82.0, y + 67.0, 20.0, 0.0, WIDE - 104.0, DIM, more); r
    }
    /// The same that cannot be had for now, and what is missing.
    fn no_check(&mut self, y: f32, t: &str, more: &str) { self.o.box_(LEFT, y, WIDE, 84.0, 12.0, [0.075, 0.09, 0.14, 0.9]); self.o.box_(LEFT + 20.0, y + 22.0, 40.0, 40.0, 9.0, FADED); self.o.box_(LEFT + 23.0, y + 25.0, 34.0, 34.0, 7.0, DARK); self.o.text(LEFT + 82.0, y + 37.0, 26.0, 0.0, WIDE - 104.0, FADED, t); self.o.text(LEFT + 82.0, y + 67.0, 20.0, 0.0, WIDE - 104.0, DIM, more); }
    fn check(&mut self, y: f32, t: &str, more: &str, v: &mut bool) {
        let (r, on) = self.spot(LEFT, y, WIDE, 84.0, false); if r { *v = !*v; } self.o.box_(LEFT, y, WIDE, 84.0, 12.0, if on { OVER } else { LINE }); self.o.box_(LEFT + 20.0, y + 22.0, 40.0, 40.0, 9.0, GOLD); self.o.box_(LEFT + 23.0, y + 25.0, 34.0, 34.0, 7.0, DARK); if *v { self.sign(Sign::Check, LEFT + 23.0, y + 25.0, 34.0, YELLOW); }
        self.o.text(LEFT + 82.0, y + 37.0, 26.0, 0.0, WIDE - 104.0, PALE, t); self.o.text(LEFT + 82.0, y + 67.0, 20.0, 0.0, WIDE - 104.0, DIM, more);
    }
    /// The lines a paragraph takes. A last line of a word or two is made longer, with what the others can give.
    fn cut(size: f32, most: f32, t: &str) -> Vec<String> {
        let v = Self::fill(size, most, t); let last = &v[v.len() - 1]; if v.len() < 2 || Sheet::width(size, last) > most * 0.3 || v.len() > 2 && last.contains(' ') { return v; }
        let (mut low, mut high) = (most * 0.5, most); for _ in 0..10 { let mid = (low + high) / 2.0; if Self::fill(size, mid, t).len() > v.len() { low = mid; } else { high = mid; } } Self::fill(size, high, t)
    }
    /// What is too long for its place loses its middle, which says less than its ends.
    fn short(size: f32, most: f32, t: &str) -> String { let mut c: Vec<char> = t.chars().collect(); if Sheet::width(size, t) <= most { return t.into(); } let mut i = c.len() * 2 / 5; c.insert(i, '…'); while c.len() > 8 && Sheet::width(size, &c.iter().collect::<String>()) > most { if i > 3 && i * 5 > c.len() * 2 { i -= 1; c.remove(i); } else { c.remove(i + 1); } } c.into_iter().collect() }
    /// As many words as each line takes. French signs that stand apart from their word stay with it, and so do the two words of the game's name.
    fn fill(size: f32, most: f32, t: &str) -> Vec<String> {
        let mut all: Vec<String> = vec![]; for w in t.split(' ') { if let Some(l) = all.last_mut() && (matches!(w, "»" | ";" | ":" | "!" | "?" | "%") || w.starts_with('»') || l.ends_with('«') || w.starts_with('X') && l.ends_with("Jak")) { l.push(' '); l.push_str(w); } else { all.push(w.into()); } }
        let mut v = vec![String::new()]; for w in all { let l = v.last_mut().unwrap(); let more = if l.is_empty() { w.clone() } else { format!("{l} {w}") }; if Sheet::width(size, &more) > most && !l.is_empty() { v.push(w); } else { *l = more; } } v
    }
    /// A paragraph; returns where the next line would be.
    fn words(&mut self, x: f32, mut y: f32, size: f32, most: f32, c: Color, t: &str) -> f32 { for l in Self::cut(size, most, t) { self.o.text(x, y, size, 0.0, most, c, &l); self.low = self.low.max(y + size * 0.25); y += size * 1.45; } y }
    fn title(&mut self, t: &str) { self.o.text(LEFT, 118.0, 44.0, 0.0, WIDE, YELLOW, t); self.o.box_(LEFT, 146.0, WIDE, 2.0, 0.0, [0.80, 0.60, 0.14, 0.6]); }
    fn bar(&mut self, x: f32, y: f32, w: f32, f: f32) { self.o.box_(x, y, w, 22.0, 11.0, [0.14, 0.17, 0.28, 1.0]); let w = w * f.clamp(0.0, 1.0); if w > 22.0 { self.o.box_(x, y, w, 22.0, 11.0, GOLD); } }
}
/// What goes on in the background.
const FADED: Color = [0.38, 0.41, 0.49, 1.0];
#[derive(Default)]
struct Back { wanted: AtomicBool, copying: AtomicBool, from_image: AtomicBool, room: AtomicU64, drives: Mutex<Vec<(PathBuf, String, Seen)>>, image: Mutex<Option<(PathBuf, Seen)>>, watch: AtomicBool, early: Mutex<Option<Arc<Early>>>, disks: Mutex<Option<Vec<Disk>>>, machine: Mutex<Option<Machine>>, chosen: Mutex<Option<String>>, choosing: AtomicBool, supplying: AtomicBool, supplied: AtomicBool, now: Mutex<(usize, f32, String)>, halt: AtomicUsize, done: Mutex<Option<Result<Vec<String>, String>>> } // wanted: the player lets the game be copied ahead; copying: it may be, nothing has been installed yet; from_image: from the image, not from a drive; room: what there is for it; supplying, supplied: Microsoft's setup at work, and done; early: the disc being copied while the player answers; halt: the stage to leave, counted from 1; EVERYTHING: all of them
const EVERYTHING: usize = 99;
/// The European disc.
const DISC: u64 = 4_662_657_024;
impl Back {
    /// Follows the drives. A disc that has just been put in is first said to be there, then recognised, which takes a moment. The right one is copied at once.
    fn look(&self) {
        let old = self.drives.hold().clone(); let mut new: Vec<(PathBuf, String, Seen)> = disc::drives().into_iter().map(|p| { let known = old.iter().find(|o| o.0 == p); let same = known.filter(|k| matches!(k.2, Seen::Good(_) | Seen::Other(_) | Seen::Unreadable(_)) && disc::still(&p)).map(|k| k.2.clone()); let name = known.map_or_else(|| disc::drive_name(&p), |k| k.1.clone()); (p, name, same.unwrap_or(Seen::Busy)) }).collect();
        let fresh: Vec<usize> = new.iter().enumerate().filter(|(_, n)| n.2 == Seen::Busy).map(|(i, _)| i).collect(); for i in &fresh { let p = new[*i].0.clone(); if disc::waiting(&p) { *self.drives.hold() = new.clone(); } else if let Some(o) = old.iter().find(|o| o.0 == p) { new[*i].2 = o.2.clone(); } } for i in fresh { new[i].2 = disc::look(&new[i].0); }
        if new != *self.drives.hold() { *self.drives.hold() = new.clone(); }
    }
    /// The copy made while the player answers: begun once the game is recognised, given up when they no longer want it or take the game from elsewhere.
    fn ahead(&self) {
        let good = |s: &Seen| if let Seen::Good(n) = s { Some(*n) } else { None }; let image = self.from_image.load(Relaxed); let from = if image { self.image.hold().as_ref().and_then(|(p, s)| Some((p.clone(), good(s)?))) } else { self.drives.hold().iter().find_map(|(p, _, s)| Some((p.clone(), good(s)?))) };
        self.room.store(early::room(from.as_ref().map_or(DISC, |f| f.1)), Relaxed); let mut e = self.early.hold(); if !self.copying.load(Relaxed) { return; } let wanted = self.wanted.load(Relaxed);
        if let Some(now) = &*e {
            let elsewhere = match &from { Some(f) => f.0 != now.source, None => !image && !self.drives.hold().iter().any(|d| d.0 == now.source) };
            if let Some(Err(why)) = now.result() { // it could not be read to the end: the drive says so, or the image
                now.end(); let bad = |s: &mut Seen| if why != STOPPED && good(s).is_some() { *s = Seen::Unreadable(why.clone().into()); }; if let Some(d) = self.drives.hold().iter_mut().find(|d| d.0 == now.source && disc::still(&d.0)) { bad(&mut d.2); } if let Some(i) = self.image.hold().as_mut().filter(|i| i.0 == now.source) { bad(&mut i.1); } *e = None;
            } else if !wanted || elsewhere { now.end(); *e = None; }
        } else if wanted && let Some((p, size)) = from && !kept(&proposed(), size) { *e = Early::begin(&p, size); }
    }
}
pub struct App { pub page: Page, browse: Option<Browse>, from_image: bool, other: bool, more: bool, back: Arc<Back>, source: Option<(PathBuf, u64)>, folder: String, typing: bool, shortcut: bool, language: Language, licence: bool, plan: Option<Plan>, notes: Vec<String>, note: String, other_films: bool, quit: bool, checked: (String, Option<String>, u64, Films), card: Option<PathBuf>, erase: bool, pose: Pose, shown: (Option<Seen>, Instant, Instant), open: bool, others: bool, drive: (String, (Storage, bool), u64, Option<Instant>), dlss: Option<network::Driver>, on: (String, String), own: bool } // dlss: the player wants it, for this driver; browse: the folders and images shown in this window; from_image: the game comes from an image, not from a drive; on: a folder, and the drive it is on; own: the player has chosen where to install; drive: the folder last looked at, the drive under it, the room left on it, and when; simple: the minimal configuration can be had instead (see `parts`); code: how the program ends; open: the list of languages; others: how the other makers of motherboards do it is shown too; card: the player's saves, to be erased or not; pose, shown: the drive drawn on the page of the disc, what it stands for, since when, and when it was last drawn; checked: the place last examined, and the answers
impl App {
    pub fn new(gone: Option<PathBuf>) -> App {
        let back = Arc::new(Back { wanted: true.into(), room: early::room(DISC).into(), ..Default::default() }); let language = proposed_language(gone.is_some());
        App { page: if gone.is_some() { Page::Remove } else { Page::Language }, browse: None, from_image: false, other: cfg!(windows) && !crate::settings::OLD, more: setup::could_have_more(), back, source: None, folder: gone.unwrap_or_else(proposed).to_string_lossy().into_owned(), typing: false, shortcut: true, language, licence: false, plan: None, notes: vec![], note: String::new(), other_films: false, quit: false, checked: (String::new(), None, 0, Films::No), card: saves(), erase: false, pose: Pose::default(), shown: (None, Instant::now(), Instant::now()), open: false, others: false, drive: Default::default(), dlss: None, on: Default::default(), own: false }
    }
    fn start(&self) {
        if self.page == Page::Remove { return; } let b = self.back.clone(); std::thread::spawn(move || { let m = machine::examine(); *b.machine.hold() = Some(m); }); let b = Arc::downgrade(&self.back); self.back.watch.store(true, Relaxed); self.back.copying.store(true, Relaxed);
        let c = b.clone(); let own = PathBuf::from(&self.folder); std::thread::spawn(move || while let Some(b) = c.upgrade() { if b.watch.load(Relaxed) || b.copying.load(Relaxed) { let old = b.disks.hold().clone().unwrap_or_default(); let new = disks::all(DISC, &own, &old); *b.disks.hold() = Some(new); } drop(b); std::thread::sleep(Duration::from_secs(2)); }); // drives come and go
        std::thread::spawn(move || while let Some(b) = b.upgrade() { if b.watch.load(Relaxed) { b.look(); } b.ahead(); drop(b); std::thread::sleep(Duration::from_millis(400)); });
    }
    /// The kind of drive under the folder chosen; looked at again once that one has changed.
    fn drive(&mut self) -> (Storage, bool) { if self.drive.0 != self.folder && !self.typing { self.drive = (self.folder.clone(), machine::drive_of(Path::new(self.folder.trim())), 0, None); } self.drive.1 }
    /// The room left on it, looked at again every second; what is being copied ahead is not counted against it, since it only has to be moved.
    fn free(&mut self) -> u64 { self.drive(); if self.drive.3.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) { let p = Path::new(self.folder.trim()).to_path_buf(); self.drive.2 = free_room(&p) + early::held(&p); self.drive.3 = Some(Instant::now()); } self.drive.2 }
    /// The drives as cards: which each one is, how full, what the game would take of it. Pressed, one gives its folder; those where the game cannot go are grey. Returns where what follows begins.
    fn cards(&mut self, u: &mut Ui, size: u64) -> f32 {
        const TOP: f32 = 172.0; const TALL: f32 = 164.0; const GAP: f32 = 16.0; const MANY: usize = 6; let all = self.back.disks.hold().clone(); let Some(mut all) = all else { u.words(LEFT, TOP + 40.0, 24.0, WIDE, DIM, words::DISK_LOOK.now()); return TOP + TALL; }; if self.on.0 != self.folder && !self.typing { self.on = (self.folder.clone(), sys::volume_key(&existing(Path::new(self.folder.trim())))); }
        if !self.own && all.iter().any(|d| d.key == self.on.1 && d.why.is_some()) && let Some(d) = all.iter().find(|d| d.why.is_none()) { self.folder = d.folder.to_string_lossy().into_owned(); self.on = (self.folder.clone(), d.key.clone()); } self.own = true; // the usual place has no room: the first drive that has some
        if let Some(i) = all.iter().position(|d| d.key == self.on.1).filter(|i| *i >= MANY) { all.swap(i, MANY - 1); } all.truncate(MANY); if all.is_empty() { return TOP + 10.0; } let across = if matches!(all.len(), 1 | 2 | 4) { 2 } else { 3 }; let wide = (WIDE - GAP * (across - 1) as f32) / across as f32; let game = whole(size, self.checked.3, self.dlss);
        for (i, d) in all.iter().enumerate() {
            let (x, y) = (LEFT + (i % across) as f32 * (wide + GAP), TOP + (i / across) as f32 * (TALL + GAP)); let mine = d.key == self.on.1; let able = d.why.is_none(); let (r, on) = if able { u.spot(x, y, wide, TALL, false) } else { (false, false) };
            if mine { u.o.box_(x, y, wide, TALL, 14.0, if able { GOLD } else { RED }); u.o.box_(x + 3.0, y + 3.0, wide - 6.0, TALL - 6.0, 12.0, [0.15, 0.13, 0.27, 1.0]); } else { u.o.box_(x, y, wide, TALL, 14.0, if on { OVER } else if able { LINE } else { [0.06, 0.07, 0.11, 0.9] }); }
            let used = d.total.saturating_sub(d.free) as f32 / d.total.max(1) as f32; let part = (game as f32 / d.total.max(1) as f32).min(1.0 - used).max(if able { 0.012 } else { 0.0 }); let (cx, cy) = (x + 66.0, y + TALL / 2.0); let grey = [0.25, 0.27, 0.34, 1.0];
            u.rings.push(([cx, cy, 50.0, 13.0], if able { vec![(used, USED), (part, YELLOW), (0.0, ROOM)] } else { vec![(used, grey), (0.0, [0.13, 0.15, 0.20, 1.0])] })); let s = match d.kind { Storage::Nvme => Sign::Nvme, Storage::Sata | Storage::Ssd => Sign::Ssd, Storage::Hard => Sign::Hard, Storage::Usb => Sign::Usb, Storage::Card => Sign::Card, Storage::Unknown => Sign::Storage }; u.sign(s, cx - 22.0, cy - 22.0, 44.0, if !able { FADED } else if mine { YELLOW } else { PALE });
            let (tx, tw) = (x + 130.0, wide - 130.0 - if mine { 50.0 } else { 14.0 }); let all_of = wide - 144.0; let name = if d.name.is_empty() { words::DISK_MAIN.now() } else { &d.name }; let kind = machine::drive_words((d.kind, false)).and_then(|t| t.split('\n').next()).unwrap_or(words::DRIVE_ANY.now()); u.o.text(tx, y + 38.0, 25.0, 0.0, tw, if !able { FADED } else if mine { YELLOW } else { PALE }, &Ui::short(25.0, tw, name)); u.o.text(tx, y + 64.0, 18.0, 0.0, all_of, if able { DIM } else { FADED }, &{ let t = format!("{} · {kind}", words::DISK_MAIN.now()); if d.home && !d.name.is_empty() && Sheet::width(18.0, &t) < all_of { t } else { kind.into() } });
            u.o.text(tx, y + 101.0, if across > 2 { 21.0 } else { 27.0 }, 0.0, all_of, if able { GREEN } else { FADED }, &words::DISK_FREE.with(&[&words::room(d.free)])); let (c, t) = match d.why { Some(w) => (RED, w.now().to_string()), None => (DIM, words::DISK_OF.with(&[&words::room(d.total)])) }; let t = Ui::cut(18.0, all_of, &t); for (k, t) in t.iter().take(2).enumerate() { u.o.text(tx, y + 129.0 + k as f32 * 22.0, 18.0, 0.0, all_of, c, t); }
            if mine { u.sign(if able { Sign::Check } else { Sign::Alert }, x + wide - 46.0, y + 14.0, 32.0, if able { YELLOW } else { RED }); } if r { self.typing = false; self.note.clear(); if !mine { self.folder = d.folder.to_string_lossy().into_owned(); self.on = (self.folder.clone(), d.key.clone()); } }
        }
        let y = TOP + all.len().div_ceil(across) as f32 * (TALL + GAP); let mut x = LEFT + 4.0; for (c, t) in [(USED, words::DISK_USED.now()), (YELLOW, "Jak X"), (ROOM, words::DISK_LEFT.now())] { u.o.box_(x, y + 6.0, 14.0, 14.0, 4.0, c); u.o.text(x + 23.0, y + 20.0, 18.0, 0.0, 200.0, DIM, t); x += Sheet::width(18.0, t) + 56.0; } y + 22.0
    }
    /// Whose the names are, in small letters. Returns nothing: it is there to be read, not to be pressed.
    fn legal(u: &mut Ui, bottom: f32) { let l: Vec<String> = words::legal().lines().flat_map(|t| Ui::cut(15.0, WIDE, t)).collect(); let mut y = bottom - (l.len() - 1) as f32 * 21.0; u.o.box_(LEFT, y - 30.0, WIDE, 1.0, 0.0, [0.80, 0.60, 0.14, 0.35]); for l in &l { u.o.text(LEFT, y, 15.0, 0.0, WIDE, DIM, l); y += 21.0; } }
    /// The desktop's own window to choose a folder.
    fn choose(&mut self) {
        if self.back.choosing.swap(true, Relaxed) { return; } let b = self.back.clone(); let from = existing(Path::new(&self.folder));
        std::thread::spawn(move || { let r = sys::choose_folder(words::PLACE_TITLE.now(), &from); match r { Ok(None) => {} Ok(Some(p)) => *b.chosen.hold() = Some(p.to_string_lossy().into_owned()), Err(()) => *b.chosen.hold() = Some(String::new()) } b.choosing.store(false, Relaxed); });
    }
    /// The same inside this window.
    fn walk(&mut self, image: bool) {
        let from = if image { self.back.image.hold().as_ref().and_then(|i| i.0.parent().map(Path::to_path_buf)) } else { Some(existing(Path::new(self.folder.trim()))) }; self.typing = false; self.browse = Some(Browse::new(image, from.as_deref())); self.page = Page::Browse;
    }
    /// An image is recognised as a disc is, in the background: it may be on a slow drive.
    fn take_image(&self, p: PathBuf) { *self.back.image.hold() = Some((p.clone(), Seen::Busy)); let b = self.back.clone(); std::thread::spawn(move || { let s = match disc::look(&p) { Seen::Unreadable(_) => Seen::Unreadable((&words::IMAGE_BAD).into()), s => s }; let mut i = b.image.hold(); if i.as_ref().is_some_and(|i| i.0 == p) { *i = Some((p, s)); } }); }
    fn chosen(&mut self) {
        let Some(t) = self.back.chosen.hold().take() else { return }; if t.is_empty() { self.walk(false); return; } self.settle(PathBuf::from(&t)); // without such a window on this desktop, ours
    }
    fn settle(&mut self, p: PathBuf) {
        self.note.clear(); let taken = !installed(&p) && fs::read_dir(&p).is_ok_and(|mut d| d.next().is_some()); self.folder = if taken { p.join("Jak X") } else { p }.to_string_lossy().into_owned();
    }
    /// Microsoft's setup, then the computer is looked at again.
    fn supply(&self, l: parts::Lack, p: parts::Part) {
        if self.back.supplying.swap(true, Relaxed) { return; } let b = self.back.clone(); std::thread::spawn(move || { if let Err(e) = parts::supply(&l, &p) { eprintln!("[parts] {e}"); } let m = machine::examine(); *b.machine.hold() = Some(m); b.supplied.store(true, Relaxed); b.supplying.store(false, Relaxed); });
    }
    /// What the minimal configuration asks: the size of the picture; or what must be installed before.
    fn minimal(&self, u: &mut Ui, m: &mut Machine, y: f32) {
        let y = y - 14.0;
        if let Some(l) = m.lacks() {
            let old = matches!(l, parts::Lack::Pack(_)) || m.system.contains("2000"); let part = parts::for_lack(l, old); let more = self.back.supplied.load(Relaxed); let y = u.words(LEFT, y + 10.0, 26.0, WIDE, if more { RED } else { YELLOW }, &match &part { _ if more => words::RESTART.with(&[l.name()]), Some(_) => words::LACK_WORDS.with(&[l.name()]), None => words::LACK_NOT.with(&[l.name(), &l.file(), parts::BESIDE]) });
            if self.back.supplying.load(Relaxed) { u.words(LEFT, y + 45.0, 26.0, WIDE, PALE, words::GETTING.now()); } else if let Some(p) = part && u.button(LEFT, y + 10.0, 620.0, &words::GET.with(&[l.name()]), true) { self.supply(l.clone(), p); } return;
        }
        if m.card.is_none() { u.words(LEFT, y + 10.0, 26.0, WIDE, RED, words::NEED_SHADERS.now()); return; }
        u.o.text(LEFT, y, 25.0, 0.0, WIDE, YELLOW, words::SIZE_ASK.now()); const W: f32 = 217.0; let now = m.settings.iter().find(|s| s.0 == "resolution").map_or(String::new(), |s| s.1.clone());
        for (i, s) in crate::settings::SIZES.into_iter().enumerate() {
            const H: f32 = 50.0; let (x, y) = (LEFT + (i % 5) as f32 * (W + 11.0), y + 18.0 + (i / 5) as f32 * (H + 9.0)); let mine = now == format!("{}x{}", s.0, s.1); let (r, on) = u.spot(x, y, W, H, false); if mine { u.o.box_(x, y, W, H, 12.0, GOLD); u.o.box_(x + 2.0, y + 2.0, W - 4.0, H - 4.0, 10.0, [0.15, 0.13, 0.27, 1.0]); } else { u.o.box_(x, y, W, H, 12.0, if on { OVER } else { LINE }); }
            u.o.text(x + 14.0, y + 32.0, 20.0, 0.0, 140.0, if mine { YELLOW } else { PALE }, &format!("{} x {}", s.0, s.1)); u.o.text(x + W - 12.0, y + 32.0, 16.0, 1.0, 48.0, DIM, &machine::ratio(s.0, s.1)); if r { m.settings = machine::settings_old(s); }
        }
        let (c, t) = if self.more { (YELLOW, &words::OTHER_NEW) } else { (DIM, &words::SIZE_NOTE) }; u.words(LEFT, y + 156.0, 19.0, WIDE, c, t.now());
    }
    fn driver(&self) -> Option<network::Driver> { let m = self.back.machine.hold(); let m = m.as_ref()?; m.driver.filter(|d| m.card.as_ref().is_some_and(|c| c.rtx) && network::suitable(*d).next().is_some()) }
    fn begin(&mut self) {
        let Some((source, _)) = self.source.clone() else { return }; self.back.copying.store(false, Relaxed); let settings = self.back.machine.hold().as_ref().map(|m| m.settings.clone()).unwrap_or_default();
        let p = Plan { source, folder: self.folder.trim().into(), shortcut: self.shortcut, films: self.checked.3, dlss: self.dlss, language: self.language, settings, early: self.back.early.hold().clone().filter(|e| Some(&e.source) == self.source.as_ref().map(|s| &s.0)) }; self.plan = Some(p.clone()); self.page = Page::Work; let b = self.back.clone(); b.watch.store(false, Relaxed); b.halt.store(0, Relaxed); *b.now.hold() = (0, 0.0, String::new()); *b.done.hold() = None;
        std::thread::spawn(move || {
            let list = stages(&p); let at = AtomicUsize::new(0); let stop = || { let h = b.halt.load(Relaxed); h == EVERYTHING || h == at.load(Relaxed) + 1 };
            let r = guard(|| install(&p, &stop, &mut |s, f, t| { let i = list.iter().position(|x| *x == s).unwrap_or(0); at.store(i, Relaxed); *b.now.hold() = (i, f, t); })).and_then(|r| r); *b.done.hold() = Some(r);
        });
    }
    /// Whether the game may be copied while the questions are answered, and what that takes.
    fn ahead_of(&self, u: &mut Ui, y: f32) {
        let (b, t) = (&self.back, words::AHEAD.now()); let size = match b.image.hold().as_ref() { Some((_, Seen::Good(n))) if b.from_image.load(Relaxed) => *n, _ => DISC }; let room = b.room.load(Relaxed); u.low = u.low.max(y + 84.0); if room < early::needs(size) { u.no_check(y, t, &words::AHEAD_NO.with(&[&giga(early::needs(size)), &giga(room)])); return; }
        let mut v = b.wanted.load(Relaxed); let why = if v { words::AHEAD_WHY.with(&[&giga(size), &giga(room)]) } else { words::AHEAD_LATER.now().into() }; u.check(y, t, &why, &mut v); b.wanted.store(v, Relaxed);
    }
    /// Which artwork is behind the page, and how clear it is.
    fn scene(&self) -> (usize, bool) { match self.page { Page::Work => (0, true), Page::Disc | Page::Image | Page::Dlss => (0, false), Page::Computer | Page::End => (1, false), _ => (2, false) } }
    /// The maker of the graphics card, as far as its library for rebuilding pictures goes.
    fn whose(&self) -> Maker { self.back.machine.hold().as_ref().and_then(|m| m.card.as_ref()).map_or(if cfg!(target_os = "macos") { Maker::Apple } else { Maker::Nvidia }, |c| Maker::of(&c.name)) }
    fn steps(&self, u: &mut Ui) {
        u.o.box_(EDGE, 0.0, 3.0, 1080.0, 0.0, [0.80, 0.60, 0.14, 0.7]); u.o.text(-775.0, 1040.0, 19.0, 0.0, 340.0, DIM, &words::VERSION.with(&[VERSION])); if let Some(m) = u.pad { for (y, b, t) in [(912.0, CROSS, &words::PAD_CHOOSE), (960.0, CIRCLE, &words::BACK)] { if b == CIRCLE && !matches!(self.page, Page::Disc | Page::Image | Page::Browse | Page::Computer | Page::Place | Page::Dlss) { continue; } u.o.art(-775.0, y, 40.0, 40.0, Art::Button(m, b.trailing_zeros() as u8), 1.0); u.o.text(-722.0, y + 28.0, 21.0, 0.0, 280.0, PALE, t.now()); } }
        if matches!(self.page, Page::Remove | Page::Removed) { return; }
        let whose = self.whose(); let library = !crate::settings::OLD && matches!(whose, Maker::Nvidia | Maker::Intel) && (whose == Maker::Nvidia || cfg!(windows)); let at = match self.page { Page::Language => 0, Page::Disc | Page::Image => 1, Page::Browse => if self.browse.as_ref().is_some_and(|b| b.image) { 1 } else { 3 + library as usize }, Page::Computer => 2, Page::Dlss => 3, Page::Place => 3 + library as usize, Page::Work | Page::Failed => 4 + library as usize, _ => 6 };
        for (i, t) in [words::STEP_LANGUAGE.now(), words::STEP_DISC.now(), words::SETUP.now(), &whose.name(), words::STEP_PLACE.now(), words::INSTALLATION.now()].into_iter().enumerate().filter(|(i, _)| *i != 3 || library).map(|(_, t)| t).enumerate() {
            let y = 315.0 + i as f32 * 74.0; if i == at { u.o.box_(-790.0, y - 41.0, 362.0, 62.0, 12.0, VIOLET); } if i < at { u.sign(Sign::Check, -776.0, y - 24.0, 30.0, GOLD); } else { u.o.box_(-770.0, y - 19.0, 18.0, 18.0, 9.0, if i == at { YELLOW } else { [0.32, 0.36, 0.48, 1.0] }); } u.o.text(-732.0, y, 26.0, 0.0, 290.0, if i == at { YELLOW } else if i < at { PALE } else { DIM }, t);
        }
    }
    pub fn draw(&mut self, u: &mut Ui) {
        self.chosen(); self.steps(u); self.ahead(u); const Y: f32 = 975.0; let right = |w: f32| LEFT + WIDE - w;
        match self.page {
            Page::Language => {
                u.title(words::LANGUAGE_TITLE.now()); u.o.text(LEFT, 205.0, 26.0, 0.0, WIDE, PALE, words::LANGUAGE_WORDS.now()); let all: Vec<(usize, &str, &str)> = LANGUAGES.iter().enumerate().map(|(i, l)| (i, l.title, spoken(l))).collect(); let now = LANGUAGES.iter().position(|l| *l == self.language).unwrap_or(0); let was = self.open;
                if self.open && std::mem::take(&mut u.leave) { self.open = false; } if let Some(i) = u.list(249.0, &all, now, &mut self.open) { self.language = LANGUAGES[i]; words::speak(&self.language); self.checked.2 = 0; } if was != self.open { u.focus = if self.open { Some(1 + now) } else { None }; }
                if !self.open { u.words(LEFT, 370.0, 22.0, WIDE, DIM, words::LANGUAGE_NOTE.now()); } Self::legal(u, 940.0); if u.button(right(260.0), Y, 260.0, words::NEXT.now(), true) { self.page = Page::Disc; }
            }
            Page::Disc => {
                u.title(words::DISC_TITLE.now()); let y = u.words(LEFT, 205.0, 26.0, WIDE, PALE, words::DISC_WORDS.now());
                let mut list = self.back.drives.hold().clone();
                let rank = |s: &Seen| match s { Seen::Good(_) => 0, Seen::Busy => 1, Seen::Open => 2, Seen::Unreadable(_) | Seen::Other(_) => 3, Seen::Empty => 4, Seen::Denied(_) => 5 }; list.sort_by_key(|l| rank(&l.2)); list.truncate(3); // the drive that is drawn is the first
                let kind = |s: &Option<Seen>| s.as_ref().map(std::mem::discriminant); let first = list.first().map(|l| l.2.clone()); if kind(&first) != kind(&self.shown.0) { self.shown.1 = Instant::now(); } self.shown.0 = first; let past = self.shown.2.elapsed().as_secs_f32().min(0.1); self.shown.2 = Instant::now(); self.pose.follow(drive::wanted(self.shown.0.as_ref(), self.shown.1.elapsed().as_secs_f32()), past);
                let below = if list.is_empty() { 756.0 } else { 846.0 - list.len() as f32 * 88.0 }; u.drive = Some((self.pose, [-250.0, y - 28.0, 900.0, below - y + 20.0])); if list.is_empty() { u.words(LEFT, below + 25.0, 25.0, WIDE, YELLOW, words::NO_DRIVE.now()); }
                if self.pose.mark > 0.02 && let Some(s) = &self.shown.0 { let k = self.pose.mark; let (c, s) = match s { Seen::Good(_) => (GREEN, Sign::Check), Seen::Other(_) => (RED, Sign::Cross), Seen::Unreadable(_) => (RED, Sign::Alert), _ => (YELLOW, Sign::Alert) }; let (x, at, r) = (500.0, y + 40.0, 46.0 * (k * (1.0 + 0.9 * (1.0 - k)))); u.o.box_(x - r, at - r, r * 2.0, r * 2.0, r, c); u.o.box_(x - r + 4.0, at - r + 4.0, r * 2.0 - 8.0, r * 2.0 - 8.0, r - 4.0, DARK); u.sign(s, x - r * 0.62, at - r * 0.62, r * 1.24, c); } let mut y = below;
                for (p, name, s) in &list {
                    let (c, t) = said_of(s);
                    u.o.box_(LEFT, y, WIDE, 78.0, 14.0, LINE); u.sign(match s { Seen::Good(_) => Sign::Check, Seen::Other(_) => Sign::Cross, Seen::Unreadable(_) | Seen::Denied(_) => Sign::Alert, _ => Sign::Disc }, LEFT + 20.0, y + 17.0, 44.0, c); u.o.text(LEFT + 84.0, y + 34.0, 24.0, 0.0, 760.0, PALE, name); u.o.text(LEFT + 84.0, y + 64.0, 21.0, 0.0, 760.0, c, &t);
                    if disc::is_drive(p) && !matches!(s, Seen::Good(_) | Seen::Open) && u.button(right(272.0), y + 8.0, 264.0, words::OPEN_TRAY.now(), false) { let p = p.clone(); std::thread::spawn(move || disc::open_tray(&p)); } y += 88.0;
                } self.ahead_of(u, 856.0);
                if u.back(LEFT, Y, 180.0) { self.page = Page::Language; } self.cancel(u); if u.button(LEFT + 400.0, Y, 450.0, words::USE_IMAGE.now(), false) { self.back.from_image.store(true, Relaxed); self.page = Page::Image; }
                let good = list.iter().find_map(|(p, _, s)| if let Seen::Good(n) = s { Some((p.clone(), *n)) } else { None }); if good.is_some() { if u.button(right(260.0), Y, 260.0, words::NEXT.now(), true) { self.source = good; self.from_image = false; self.note.clear(); self.page = Page::Computer; } } else { u.o.text(right(0.0), Y + 41.0, 24.0, 1.0, 255.0, DIM, words::WAITING.now()); }
            }
            Page::Image => {
                u.title(words::IMAGE_TITLE.now()); let y = u.words(LEFT, 205.0, 26.0, WIDE, PALE, words::IMAGE_WORDS.now()) + 6.0; let lines: Vec<_> = [&words::RIGHTS_1, &words::RIGHTS_2, &words::RIGHTS_3, &words::RIGHTS_4].map(|t| Ui::cut(23.0, WIDE - 130.0, t.now())).into(); let h = 88.0 + lines.iter().map(|l| l.len() as f32 * 33.0 + 13.0).sum::<f32>();
                u.o.box_(LEFT - 2.0, y - 2.0, WIDE + 4.0, h + 4.0, 16.0, YELLOW); u.o.box_(LEFT, y, WIDE, h, 14.0, [0.05, 0.065, 0.12, 1.0]); u.sign(Sign::Alert, LEFT + 26.0, y + 18.0, 42.0, YELLOW); u.o.text(LEFT + 86.0, y + 49.0, 29.0, 0.0, WIDE - 120.0, YELLOW, words::RIGHTS.now()); let mut at = y + 102.0;
                for l in &lines { u.o.box_(LEFT + 41.0, at - 14.0, 12.0, 12.0, 6.0, GOLD); for t in l { u.o.text(LEFT + 86.0, at, 23.0, 0.0, WIDE - 120.0, PALE, t); at += 33.0; } at += 13.0; } let y = y + h + 26.0; let image = self.back.image.hold().clone(); let mut good = None;
                if let Some((p, s)) = &image {
                    let (c, i, t) = match s { Seen::Good(n) => { good = Some((p.clone(), *n)); (GREEN, Sign::Check, words::RECOGNISED.with(&[&giga(*n)])) } Seen::Other(t) => (RED, Sign::Cross, t.now()), Seen::Unreadable(t) | Seen::Denied(t) => (RED, Sign::Alert, t.now()), _ => (YELLOW, Sign::Disc, words::READING.now().into()) };
                    u.o.box_(LEFT, y, WIDE, 78.0, 14.0, LINE); u.sign(i, LEFT + 20.0, y + 17.0, 44.0, c); u.o.text(LEFT + 84.0, y + 34.0, 24.0, 0.0, WIDE - 110.0, PALE, &p.file_name().unwrap_or_default().to_string_lossy()); u.o.text(LEFT + 84.0, y + 64.0, 21.0, 0.0, WIDE - 110.0, c, &t); u.low = y + 78.0;
                } self.ahead_of(u, y + 92.0);
                if u.back(LEFT, Y, 180.0) { self.back.watch.store(true, Relaxed); self.back.from_image.store(false, Relaxed); self.page = Page::Disc; } self.cancel(u); if good.is_some() { if u.button(LEFT + 400.0, Y, 300.0, words::OTHER_IMAGE.now(), false) { self.walk(true); } if u.button(right(260.0), Y, 260.0, words::NEXT.now(), true) { self.back.watch.store(false, Relaxed); self.source = good; self.from_image = true; self.note.clear(); self.page = Page::Computer; } }
                else if u.button(right(640.0), Y, 640.0, words::OWN_IMAGE.now(), true) { self.walk(true); }
            }
            Page::Browse => {
                let Some(mut b) = self.browse.take() else { self.page = Page::Place; return }; const TOP: f32 = 236.0; const ROW: f32 = 64.0; let mut gone = false; let up = b.at.is_some() as usize; let shown = b.lines.len().min(SHOWN); // the first line goes up; then the folders, which roll under the gamepad
                match (u.go, u.focus) { (Some(Way::Down), Some(f)) if f == up + shown - 1 && shown > 0 && b.first + shown < b.lines.len() => { b.first += 1; u.go = None; } (Some(Way::Up), Some(f)) if f == up && b.first > 0 => { b.first -= 1; u.go = None; } _ => {} } b.roll(u.wheel * 3);
                u.title(if b.image { &words::IMAGE_TITLE } else { &words::PLACE_TITLE }.now()); let mut t = b.at.as_ref().map_or(words::PLACES.now().into(), |p| p.to_string_lossy().into_owned()); if Sheet::width(24.0, &t) > WIDE - 330.0 { while Sheet::width(24.0, &t) > WIDE - 360.0 { t.remove(0); } t.insert(0, '…'); } u.o.text(LEFT, 200.0, 24.0, 0.0, WIDE - 320.0, GOLD, &t); let mut turn = None;
                if up > 0 && u.button(right(300.0), 162.0, 300.0, words::PARENT.now(), false) { turn = Some(None); }
                for i in 0..shown {
                    let l = b.lines[b.first + i].clone(); let y = TOP + i as f32 * ROW; let (r, on) = u.spot(LEFT, y, WIDE, ROW - 6.0, false); u.o.box_(LEFT, y, WIDE, ROW - 6.0, 11.0, if on { OVER } else { LINE }); u.sign(l.sign, LEFT + 20.0, y + 11.0, 36.0, if l.folder { GOLD } else { YELLOW }); u.o.text(LEFT + 76.0, y + 38.0, 24.0, 0.0, WIDE - 130.0, if on { YELLOW } else { PALE }, &l.name);
                    if r { if l.folder { turn = Some(Some(l.path)); } else { self.take_image(l.path); gone = true; } }
                }
                if b.first > 0 { u.sign(Sign::Up, LEFT + WIDE - 50.0, TOP + 12.0, 32.0, YELLOW); } if b.first + shown < b.lines.len() { u.sign(Sign::Down, LEFT + WIDE - 50.0, TOP + (shown - 1) as f32 * ROW + 12.0, 32.0, YELLOW); } if shown == 0 { u.words(LEFT, TOP + 40.0, 25.0, WIDE, DIM, if b.closed { &words::CLOSED_FOLDER } else if b.image { &words::NOTHING_IMAGE } else { &words::NOTHING_FOLDER }.now()); }
                if u.button(LEFT, Y, 180.0, words::BACK.now(), false) { gone = true; } if !b.image && b.at.is_some() && !b.closed && u.button(right(460.0), Y, 460.0, words::CHOOSE_THIS.now(), true) { self.settle(b.at.clone().unwrap()); gone = true; }
                if std::mem::take(&mut u.leave) { if b.at.is_some() { turn = Some(None); } else { gone = true; } } // the gamepad's own button climbs, then goes back
                match turn { Some(Some(p)) => { b.open(Some(p)); u.focus = Some(if b.lines.is_empty() { 0 } else { 1 }); } Some(None) => { let i = b.up().unwrap_or(0); u.focus = Some(b.at.is_some() as usize + i); } None => {} } if gone { self.page = if b.image { Page::Image } else { Page::Place }; } else { self.browse = Some(b); }
            }
            Page::Computer => {
                u.title(words::SETUP.now()); let driver = self.driver(); let back = self.back.clone(); let mut m = back.machine.hold();
                if let Some(m) = &mut *m {
                    let mut help = None; let lines = m.lines(self.drive(), self.free()); const W: f32 = 555.0; let (h, gap) = if lines.len() > 6 { (68.0, 10.0) } else { (92.0, 16.0) }; let (mut row, mut hole) = (0, None);
                    for l in &lines { // two to a row; what has much to say has a row of its own, and the next one fills the place left beside the one before
                        let parts: Vec<&str> = l.text.split('\n').collect(); let wide = parts.len() > 2 || parts.len() > 1 && parts[1..].iter().any(|t| Sheet::width(19.0, t) > W - 118.0); let (column, line, w) = if wide { row += 1; (0, row - 1, WIDE) } else if let Some(r) = hole.take() { (1, r, W) } else { hole = Some(row); row += 1; (0, row - 1, W) };
                        let (x, y) = (LEFT + column as f32 * (W + 20.0), 185.0 + line as f32 * (h + gap)); let c = match l.level { Level::Good => GOLD, Level::Note => YELLOW, Level::Bad => RED }; if l.level != Level::Good { u.o.box_(x - 2.0, y - 2.0, w + 4.0, h + 4.0, 16.0, c); u.o.box_(x, y, w, h, 14.0, [0.07, 0.09, 0.16, 1.0]); } else { u.o.box_(x, y, w, h, 14.0, LINE); }
                        u.sign(l.sign, x + 26.0, y + h / 2.0 - 24.0, 48.0, c); let middle = |k: usize, n: usize, size: f32, step: f32| y + h / 2.0 + size * 0.35 + (k as f32 - (n - 1) as f32 / 2.0) * step;
                        if wide { u.o.text(x + 104.0, middle(0, 1, 25.0, 0.0), 25.0, 0.0, 340.0, PALE, parts[0]); for (k, t) in parts[1..].iter().enumerate() { u.o.text(x + 460.0, middle(k, parts.len() - 1, 20.0, 28.0), 20.0, 0.0, WIDE - 480.0, DIM, t); } }
                        else if parts.len() > 1 { for (k, t) in parts.iter().enumerate() { let size = if k > 0 { 19.0 } else if Sheet::width(22.0, t) <= W - 118.0 { 22.0 } else { 19.0 }; u.o.text(x + 104.0, middle(k, parts.len(), 20.5, 28.0), size, 0.0, W - 118.0, if k > 0 { DIM } else { PALE }, &Ui::short(size, W - 118.0, t)); } }
                        else { let one = Ui::fill(25.0, W - 118.0, &l.text); let (size, t) = if one.len() < 2 { (25.0, one) } else { (22.0, Ui::cut(22.0, W - 118.0, &l.text)) }; let n = t.len().min(2); for (k, t) in t.iter().take(n).enumerate() { u.o.text(x + 104.0, middle(k, n, size, 29.0), size, 0.0, W - 118.0, PALE, t); } }
                        if l.sign == Sign::Bar && m.old.is_none() && m.bar_off() { let (ix, iy) = (x + W - 62.0, y + h / 2.0 - 19.0); let (r, on) = u.spot(ix, iy, 38.0, 38.0, false); let wheel = std::mem::take(&mut u.wheel); if !on { self.others = false; } else if m.body.board.is_some() { let way = if u.focus == Some(u.count - 1) { u.go } else { None }; match (self.others, way) { (false, Some(Way::Down)) => { self.others = true; u.go = None; } (true, Some(Way::Up)) => { self.others = false; u.go = None; } _ if r => self.others = !self.others, _ if wheel != 0 => self.others = wheel > 0, _ => {} } } u.o.box_(ix, iy, 38.0, 38.0, 19.0, if on { YELLOW } else { GOLD }); u.o.box_(ix + 2.5, iy + 2.5, 33.0, 33.0, 16.5, if on { VIOLET } else { DARK }); u.sign(Sign::Info, ix + 5.0, iy + 5.0, 28.0, YELLOW); if on { help = Some(iy); } }
                    } if let Some(y) = help { u.bar_help(y, m.body.board, self.others); }
                    let y = 185.0 + row as f32 * (h + gap) + 36.0;
                    let other = self.other && (!m.able() || !m.verdict().0);
                    if m.old.is_some() { self.minimal(u, m, y); } if m.able() {
                        if m.old.is_none() { u.o.text(LEFT, y, 25.0, 0.0, WIDE, YELLOW, words::ADVISED.now()); let mut x = LEFT; let all = m.advice(); let letter = (25.0 * (WIDE - 58.0 * all.len() as f32 + 14.0) / all.iter().map(|t| Sheet::width(25.0, t)).sum::<f32>()).min(25.0); for t in all { let w = Sheet::width(letter, &t) + 44.0; u.o.box_(x, y + 22.0, w, 54.0, 27.0, [0.22, 0.17, 0.42, 0.95]); u.o.text(x + 22.0, y + 58.0, letter, 0.0, w, PALE, &t); x += w + 14.0; }
                        u.words(LEFT, y + 112.0, 20.0, WIDE, DIM, if other { &words::OTHER_OLD } else { &words::ADVICE_NOTE }.now()); }
                        let (fit, t) = m.verdict(); let c = if fit { GREEN } else { YELLOW }; u.o.box_(LEFT, 868.0, WIDE, 76.0, 14.0, c); u.o.box_(LEFT + 2.0, 870.0, WIDE - 4.0, 72.0, 12.0, [0.05, 0.075, 0.12, 1.0]); u.sign(if fit { Sign::Check } else { Sign::Alert }, LEFT + 20.0, 886.0, 40.0, c); let t = Ui::cut(23.0, WIDE - 110.0, &t); debug_assert!(t.len() < 3, "{t:?}"); let n = t.len().min(2); for (k, t) in t.iter().take(2).enumerate() { u.o.text(LEFT + 80.0, 914.0 + (k as f32 - (n - 1) as f32 / 2.0) * 30.0, 23.0, 0.0, WIDE - 100.0, c, t); } if u.button(right(260.0), Y, 260.0, words::NEXT.now(), true) { self.page = if driver.is_some() { Page::Dlss } else { Page::Place }; }
                    } else if m.old.is_none() { let y = u.words(LEFT, y, 26.0, WIDE, RED, words::need_card()); if other { u.words(LEFT, y + 14.0, 24.0, WIDE, PALE, words::OTHER_OLD.now()); } }
                } else { u.words(LEFT, 215.0, 28.0, WIDE, PALE, words::EXAMINING.now()); } drop(m); if u.back(LEFT, Y, 180.0) { self.page = if self.from_image { Page::Image } else { Page::Disc }; } self.cancel(u);
            }
            Page::Place => {
                u.title(words::PLACE_TITLE.now()); let size = self.source.as_ref().map_or(DISC, |s| s.1); let top = self.cards(u, size) + 46.0; u.o.text(LEFT, top - 6.0, 19.0, 0.0, 500.0, GOLD, words::FOLDER.now()); let top = top + 6.0; let (r, on) = u.spot(LEFT, top, WIDE - 270.0, 60.0, false); if r && u.pad.is_some() { self.walk(false); return; } if r { self.typing = true; } else if u.click { self.typing = false; } u.o.box_(LEFT, top, WIDE - 270.0, 60.0, 12.0, if self.typing { YELLOW } else if on { LIT } else { GOLD }); u.o.box_(LEFT + 3.0, top + 3.0, WIDE - 276.0, 54.0, 10.0, DARK); u.sign(Sign::Folder, LEFT + 16.0, top + 12.0, 36.0, GOLD);
                let mut t = self.folder.clone() + if self.typing { "|" } else { "" }; if Sheet::width(25.0, &t) > WIDE - 350.0 { while Sheet::width(25.0, &t) > WIDE - 380.0 { t.remove(0); } t.insert(0, '…'); } u.o.text(LEFT + 66.0, top + 39.0, 25.0, 0.0, WIDE - 350.0, PALE, &t); if u.button(right(250.0), top - 1.0, 250.0, words::BROWSE.now(), false) { self.typing = false; if u.pad.is_some() || crate::body::mine().shape == crate::body::Shape::Hand { self.walk(false); return; } self.choose(); }
                let key = self.folder.trim().to_string(); let p = Path::new(&key); let tool = self.back.machine.hold().as_ref().map_or(Films::NoTool, |m| m.films); if self.checked.0 != key || self.checked.2 == 0 { self.checked = (key.clone(), refused(p, size, self.dlss), free_room(p), tool.into(p, size, self.dlss)); }
                let bad = self.checked.1.clone(); let t = bad.clone().unwrap_or_else(|| { let total = words::TOTAL.with(&[&giga(whole(size, self.checked.3, self.dlss))]); if installed(p) { let update = installed_version(p).map_or_else(|| words::ALREADY.now().into(), |old| words::UPDATE_FROM.with(&[&old, VERSION])); format!("{total}. {update}") } else { total } }); let y = u.words(LEFT, top + 98.0, 23.0, WIDE, if bad.is_some() { RED } else { GREEN }, &t); let mut y = y; if bad.is_none() { y = u.words(LEFT, y - 2.0, 19.0, WIDE, PALE, &shares(size, self.checked.3, self.dlss)) + 6.0; if self.checked.3 == Films::NoRoom { y = u.words(LEFT, y, 21.0, WIDE, YELLOW, words::FILMS_NO_ROOM.now()); } for t in self.checked.3.said() { y = u.words(LEFT, y, 21.0, WIDE, DIM, &t); } if y < 800.0 && let Some(t) = machine::drive_words(self.drive()) { y = u.words(LEFT, y, 21.0, WIDE, DIM, &t.replace('\n', ": ")); } }
                let other = setup::shortcut().is_some_and(|f| f != p); let y = y - 8.0; u.low = u.low.max(y + 84.0); u.check(y, words::SHORTCUT.now(), if other { &words::SHORTCUT_OTHER } else { &words::SHORTCUT_NEW }.now(), &mut self.shortcut);
                if u.back(LEFT, Y, 180.0) { self.page = if self.driver().is_some() { Page::Dlss } else { Page::Computer }; self.typing = false; self.note.clear(); } self.cancel(u);
                if bad.is_none() && u.button(right(260.0), Y, 260.0, words::INSTALL.now(), true) { self.typing = false; self.note.clear(); self.begin(); }
            }
            Page::Dlss => {
                let Some(d) = self.driver() else { self.page = Page::Place; return }; let say = |t: &str| words::by(d.0, t); u.title(&d.0.name()); let l = network::suitable(d).next().unwrap(); let y = u.words(LEFT, 205.0, 27.0, WIDE, PALE, &say(words::DLSS_WORDS.now()));
                u.o.box_(LEFT, y + 5.0, WIDE, 150.0, 14.0, LINE); for (i, (a, b)) in [(words::DRIVER.now(), machine::driver_name(d.1)), (words::FITS.now(), format!("{} {}, {}", d.0.short(), l.version, mega(l.size as f64 / 1e6))), (words::SOURCE.now(), say(words::SOURCE_WHAT.now()))].into_iter().enumerate() { let y = y + 48.0 + i as f32 * 42.0; u.o.text(LEFT + 26.0, y, 24.0, 0.0, 260.0, DIM, a); u.o.text(LEFT + 300.0, y, 24.0, 0.0, WIDE - 320.0, PALE, &b); }
                if u.button(LEFT, y + 185.0, 460.0, &say(words::READ_LICENCE.now()), false) { std::thread::spawn(move || sys::open_page(network::licence(d.0))); } u.o.text(LEFT + 485.0, y + 224.0, 17.0, 0.0, WIDE - 485.0, DIM, network::licence(d.0)); u.check(y + 275.0, &say(words::ACCEPT.now()), &say(words::ACCEPT_WHY.now()), &mut self.licence);
                u.words(LEFT, y + 405.0, 22.0, WIDE, DIM, &say(words::WITHOUT_DLSS.now())); if u.back(LEFT, Y, 180.0) { self.page = Page::Computer; } self.cancel(u);
                let without = u.button(right(if self.licence { 730.0 } else { 400.0 }), Y, if self.licence { 355.0 } else { 400.0 }, &say(words::SKIP_DLSS.now()), !self.licence); let with = self.licence && u.button(right(355.0), Y, 355.0, &say(words::GO_WITH.now()), true);
                if without || with { self.dlss = with.then_some(d); self.checked.2 = 0; self.page = Page::Place; }
            }
            Page::Work => { // low in the window, so that the animation is seen
                let (at, f, t) = self.back.now.hold().clone(); let list = self.plan.as_ref().map(stages).unwrap_or_default(); let f = f.clamp(0.0, 1.0); let stage = list.get(at).copied().unwrap_or(Stage::Program); let halted = self.back.halt.load(Relaxed);
                u.o.box_(EDGE + 3.0, BAND, 3000.0, 1080.0 - BAND, 0.0, [0.025, 0.033, 0.07, 0.97]); u.o.text(LEFT, BAND + 50.0, 31.0, 0.0, WIDE - 280.0, YELLOW, &stage.title(self.whose())); u.o.text(right(0.0), BAND + 48.0, 23.0, 1.0, 260.0, DIM, &words::STAGE.with(&[&(at + 1).to_string(), &list.len().to_string()]));
                let lost = disc::lost().filter(|_| stage == Stage::Disc); let parts: Vec<&str> = t.lines().collect(); u.bar(LEFT, BAND + 72.0, WIDE, f); // while the disc is copied: what is being done, how fast, how long still
                let copying = if let [_, what, rate, left] = parts[..] { u.o.text(LEFT, BAND + 124.0, 24.0, 0.0, 560.0, PALE, what); let (c, t) = if lost.is_some() { (RED, words::PAUSED.now().into()) } else { (GOLD, words::SPEED_IS.with(&[rate])) }; u.o.text(LEFT, BAND + 158.0, 24.0, 0.0, 560.0, c, &t); if lost.is_none() { u.o.text(right(130.0), BAND + 124.0, 22.0, 1.0, 400.0, DIM, left); } true } else { u.o.text(LEFT, BAND + 124.0, 24.0, 0.0, WIDE - 130.0, PALE, &t); false };
                if let Some(s) = &lost { // over the animation, which waits too
                    let image = !self.plan.as_ref().is_some_and(|p| disc::is_drive(&p.source) || disc::feigned(&p.source)); let (title, words) = if image { (&words::LOST_IMAGE, &words::LOST_IMAGE_WORDS) } else { (&words::LOST, &words::LOST_WORDS) }; let (x, w, y, h) = (LEFT + 65.0, WIDE - 130.0, 190.0, 470.0); u.o.box_(x - 3.0, y - 3.0, w + 6.0, h + 6.0, 21.0, YELLOW); u.o.box_(x, y, w, h, 18.0, [0.05, 0.065, 0.12, 1.0]);
                    u.sign(Sign::Disc, x + 44.0, y + 40.0, 84.0, YELLOW); let mut at = y + 72.0; for l in Ui::cut(34.0, w - 210.0, title.now()) { u.o.text(x + 160.0, at, 34.0, 0.0, w - 210.0, YELLOW, &l); at += 44.0; } let at = u.words(x + 44.0, at.max(y + 172.0) + 20.0, 26.0, w - 88.0, PALE, &words.with(&[&format!("{:.0}", (f * 100.0).floor())]));
                    let (c, t) = said_of(s); u.o.box_(x + 44.0, y + h - 112.0, w - 88.0, 76.0, 14.0, LINE); let mut v = Ui::cut(22.0, w - 144.0, &t); if v.len() > 2 { v = vec![Ui::short(22.0, w - 144.0, &t)]; } let n = v.len(); for (k, t) in v.iter().enumerate() { u.o.text(x + 72.0, y + h - 66.0 + (k as f32 - (n - 1) as f32 / 2.0) * 30.0, 22.0, 0.0, w - 144.0, if c == DIM { YELLOW } else { c }, t); } debug_assert!(at < y + h - 100.0, "{at}"); u.low = 0.0;
                }
                u.o.text(right(0.0), BAND + 124.0, 24.0, 1.0, 120.0, YELLOW, &format!("{:.0} %", (f * 100.0).floor()));
                let hint = match stage { Stage::Disc if lost.is_none() && !self.from_image && self.plan.as_ref().is_some_and(|p| p.early.as_ref().is_none_or(|e| e.result().is_none())) => words::KEEP_DISC.now(), Stage::Ffmpeg => words::FFMPEG_WHY.now(), Stage::Films => words::FILMS_LONG.now(), _ => "" }; if !hint.is_empty() { u.words(LEFT, BAND + if copying { 194.0 } else { 160.0 }, 19.0, WIDE - 380.0, DIM, hint); }
                if halted == at + 1 || halted == EVERYTHING { u.o.text(right(0.0), BAND + 206.0, 25.0, 1.0, 340.0, DIM, words::HALTING.now()); } else if !matches!(stage, Stage::Settings | Stage::Shortcut) && u.button(right(340.0), BAND + 166.0, 340.0, &match stage { Stage::Dlss => words::by(self.whose(), words::SKIP_DLSS.now()), Stage::Ffmpeg | Stage::Films => words::STOP_HERE.now().into(), _ => words::CANCEL.now().into() }, false) { self.back.halt.store(if matches!(stage, Stage::Dlss | Stage::Ffmpeg | Stage::Films) { at + 1 } else { EVERYTHING }, Relaxed); }
                let done = self.back.done.hold().take(); if let Some(r) = done { match r { Ok(n) => { self.notes = n; self.page = Page::End; } Err(e) => { self.note = e; self.page = Page::Failed; } } self.forget(); }
            }
            Page::End => {
                u.title(words::END_TITLE.now()); let mut y = u.words(LEFT, 210.0, 27.0, WIDE, PALE, &if self.from_image { &words::END_IMAGE } else { &words::END_WORDS }.with(&[&self.folder])) + 20.0; for n in &self.notes { u.o.box_(LEFT + 4.0, y - 17.0, 14.0, 14.0, 7.0, GOLD); y = u.words(LEFT + 36.0, y, 24.0, WIDE - 40.0, PALE, n) + 14.0; }
                if self.shortcut { u.words(LEFT, y + 10.0, 24.0, WIDE, DIM, words::END_MENU.now()); } Self::legal(u, 940.0); if u.button(LEFT, Y, 220.0, words::CLOSE.now(), false) { self.quit = true; } if u.button(right(260.0), Y, 260.0, words::PLAY.now(), true) { setup::play(Path::new(self.folder.trim())); self.quit = true; }
            }
            Page::Failed => {
                let mine = self.note == STOPPED; u.title(if mine { &words::STOPPED_TITLE } else { &words::FAILED_TITLE }.now()); let y = if mine { 210.0 } else { u.words(LEFT, 210.0, 28.0, WIDE, RED, &self.note.clone()) + 25.0 }; u.words(LEFT, y, 24.0, WIDE, PALE, words::FAILED_WORDS.now()); if u.button(LEFT, Y, 220.0, words::CLOSE.now(), false) { self.quit = true; }
                if u.button(right(340.0), Y, 340.0, words::RETRY.now(), true) { self.note.clear(); self.checked.2 = 0; self.back.drives.hold().clear(); self.back.watch.store(true, Relaxed); self.back.from_image.store(false, Relaxed); self.back.copying.store(true, Relaxed); self.page = Page::Disc; }
            }
            Page::Remove => {
                u.title(words::REMOVE_TITLE.now()); let y = u.words(LEFT, 210.0, 27.0, WIDE, PALE, &words::REMOVE_WORDS.with(&[&self.folder])); let mut y = y + 24.0;
                if self.card.is_some() { u.o.text(LEFT, y + 14.0, 27.0, 0.0, WIDE, YELLOW, words::SAVE_ASK.now()); y += 38.0; if u.option(y, words::SAVE_KEEP.now(), words::SAVE_KEEP_MORE.now(), !self.erase) { self.erase = false; } if u.option(y + 96.0, words::SAVE_ERASE.now(), words::SAVE_ERASE_MORE.now(), self.erase) { self.erase = true; } y += 216.0; }
                if Path::new(&crate::films::folder()).is_dir() { u.check(y, words::REMOVE_FILMS.now(), &short(Path::new(&crate::films::folder())), &mut self.other_films); }
                if !self.note.is_empty() { u.words(LEFT, y + 130.0, 25.0, WIDE, RED, &self.note.clone()); } if u.button(right(320.0), Y, 320.0, words::REMOVE.now(), false) { match remove(Path::new(&self.folder), self.other_films, self.erase && self.card.is_some()) { Ok(()) => self.page = Page::Removed, Err(e) => self.note = e } } if u.button(LEFT, Y, 320.0, words::KEEP.now(), true) { self.quit = true; }
            }
            Page::Removed => { u.title(words::REMOVED.now()); u.words(LEFT, 210.0, 27.0, WIDE, PALE, &match &self.card { Some(_) if self.erase => words::SAVE_GONE.now().to_string(), Some(c) => words::SAVES_KEPT.with(&[&short(c)]), None => String::new() }); if u.button(right(260.0), Y, 260.0, words::CLOSE.now(), true) { self.quit = true; } }
        }
    }
    fn cancel(&mut self, u: &mut Ui) { if u.button(LEFT + 200.0, 975.0, 180.0, words::CANCEL.now(), false) { self.leave(); } }
    /// The player gives up before anything is installed: what was copied ahead goes.
    fn leave(&mut self) { self.back.watch.store(false, Relaxed); self.back.copying.store(false, Relaxed); self.typing = false; self.note = STOPPED.into(); self.page = Page::Failed; self.forget(); }
    fn forget(&mut self) { let e = self.back.early.hold().take(); if let Some(e) = e { std::thread::spawn(move || e.end()); } if let Some(p) = &mut self.plan { p.early = None; } }
    /// At the very bottom, on the pages where the player still answers.
    fn ahead(&self, u: &mut Ui) {
        let e = self.back.early.hold(); let Some(e) = &*e else { return }; if !matches!(self.page, Page::Disc | Page::Computer | Page::Place | Page::Dlss) { return; } let (f, speed) = e.at(); let done = matches!(e.result(), Some(Ok(_))); let lost = !done && disc::lost().is_some();
        u.o.box_(EDGE + 3.0, 1046.0, 3000.0, 34.0, 0.0, if lost { [0.30, 0.09, 0.08, 1.0] } else { [0.025, 0.033, 0.07, 0.97] }); let (c, t) = if done { (GREEN, &words::EARLY_DONE) } else if lost { (YELLOW, &words::LOST_SHORT) } else { (PALE, &words::EARLY) }; u.o.text(LEFT, 1069.0, 18.0, 0.0, 520.0, c, t.now());
        let (x, w) = (LEFT + 540.0, WIDE - 750.0); u.o.box_(x, 1058.0, w, 10.0, 5.0, [0.14, 0.17, 0.28, 1.0]); if w * f > 10.0 { u.o.box_(x, 1058.0, w * f.min(1.0), 10.0, 5.0, if done { GREEN } else { GOLD }); } if !done && !lost && speed > 0.0 { u.o.text(LEFT + WIDE - 70.0, 1069.0, 18.0, 1.0, 125.0, GOLD, &words::rate(speed)); } u.o.text(LEFT + WIDE, 1069.0, 18.0, 1.0, 65.0, YELLOW, &format!("{:.0} %", (f * 100.0).floor()));
    }
    /// Is there work that must be tidied up before leaving?
    fn busy(&self) -> bool { self.page == Page::Work && self.back.done.hold().is_none() }
}
/// What a drive is doing, in words.
fn said_of(s: &Seen) -> (Color, String) { match s { Seen::Good(n) => (GREEN, words::RECOGNISED.with(&[&giga(*n)])), Seen::Empty => (DIM, words::EMPTY.now().into()), Seen::Open => (DIM, words::TRAY_OPEN.now().into()), Seen::Busy => (YELLOW, words::READING.now().into()), Seen::Other(t) | Seen::Denied(t) | Seen::Unreadable(t) => (RED, t.now()) } }
/// The artwork behind a page, in the shape of the window: darker under the list of steps, and under the words when there are many.
fn behind(scene: (usize, bool), w: usize, h: usize) -> Vec<u32> {
    let clear = scene.1; let much = [0.70, 0.72, 0.45][scene.0]; pictures::backdrop(pictures::art(scene.0), w, h, if clear { 130.0 } else { 0.0 }, &move |x, y| if x < EDGE { (0x0b1022, if clear { 0.86 + 0.14 * ((y - 800.0) / 140.0).clamp(0.0, 1.0) } else { 0.86 }) } else { (if clear { 0 } else { 0x060812 }, if clear { VEIL } else { much }) })
}
/// What is behind, passing gently from one artwork to the next. from, to: ready pictures; now: what is shown of them.
struct Behind { scene: (usize, bool), size: (usize, usize), from: Vec<u32>, to: Vec<u32>, now: Vec<u32>, since: Option<(Instant, f32)> }
impl Behind {
    /// Has it changed?
    fn follow(&mut self, scene: (usize, bool), size: (usize, usize)) -> bool {
        if size != self.size { (self.scene, self.size, self.since) = (scene, size, None); self.to = behind(scene, size.0, size.1); self.now.clone_from(&self.to); return true; }
        if scene != self.scene { let long = if scene.1 && self.scene.1 { FADE } else { TURN }; if scene.0 != self.scene.0 || scene.1 != self.scene.1 { self.to = behind(scene, size.0, size.1); std::mem::swap(&mut self.from, &mut self.now); self.since = Some((Instant::now(), long)); } self.scene = scene; }
        let Some((since, long)) = self.since else { return false }; let t = since.elapsed().as_secs_f32() / long; if t >= 1.0 { self.since = None; self.now.clone_from(&self.to); } else { pictures::blend(&mut self.now, &self.from, &self.to, t * t * (3.0 - 2.0 * t)); } true
    }
}
/// The page over what is behind it.
fn compose(u: &Ui, back: &[u32], to: &mut Vec<u32>, w: usize, h: usize) { to.clear(); to.extend_from_slice(back); if let Some((p, place)) = &u.drive { drive::paint(p, *place, to, w, h); } u.o.paint(to, w, h); for ([x, y, r, thick], v) in &u.rings { pictures::ring(*x, *y, *r, *thick, v, to, w, h); } for (s, [x, y, size], c) in &u.signs { pictures::sign(*s, *x, *y, *size, *c, to, w, h); } for (i, [x, y, wide]) in &u.flags { pictures::flag(*i, *x, *y, *wide, to, w, h); } pictures::place(pictures::logo(), -787.0, 42.0, 354.0, to, w, h); if !u.tip.is_empty() { u.tip.paint(to, w, h); } }
/// Where the animation goes in a window of that size: its upper left corner, and how wide it is. In the middle of what is above the progress, both ways.
fn stage(w: usize, h: usize) -> (usize, usize, usize) { const ACROSS: f32 = 540.0; let k = h as f32 / 1080.0; let left = (w as f32 / 2.0 + (EDGE + 3.0) * k).max(0.0); let room = w as f32 - left; let wide = (ACROSS * k).min(room * 0.9); ((left + (room - wide) / 2.0).round() as usize, ((BAND * k - wide * 0.55) / 2.0).round().max(0.0) as usize, wide as usize) }
fn installer_desktop_icon() {
    #[cfg(target_os = "linux")]
    {
        let icon = pictures::installer_icon();
        let share = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| crate::sys::home().join(".local/share"));
        let directory = share.join("icons/hicolor/128x128/apps");
        let _ = std::fs::create_dir_all(&directory);
        for s in [16usize, 32, 48, 128] {
            let mut rgba = Vec::with_capacity(s * s * 4);
            for py in 0..s { for px in 0..s { let ix = px * icon.w / s; let iy = py * icon.h / s; rgba.extend_from_slice(&icon.dots[iy * icon.w + ix]); } }
            let png = crate::game::icon::png(&rgba, s);
            let _ = std::fs::write(directory.join(format!("jakx-installer-{s}.png")), png);
        }
        let _ = std::fs::write(directory.join("jakx-installer.png"), crate::game::icon::png(&{
            let s = 128usize; let mut rgba = Vec::with_capacity(s * s * 4);
            for py in 0..s { for px in 0..s { let ix = px * icon.w / s; let iy = py * icon.h / s; rgba.extend_from_slice(&icon.dots[iy * icon.w + ix]); } }
            rgba
        }, 128));
    }
}
/// `gone`: the folder to uninstall.
pub fn run(gone: Option<PathBuf>) -> i32 {
    let mut a = App::new(gone); words::speak(&a.language); #[cfg(target_os = "linux")] installer_desktop_icon(); let mut win = Window::plain(words::WINDOW.now(), 1296, 864); let icon = pictures::installer_icon(); let mut window_icon = vec![]; for s in [16usize, 32, 48, 128] { let (x, y) = (icon.w as f32 / s as f32, icon.h as f32 / s as f32); window_icon.extend([s as u32, s as u32]); for py in 0..s { for px in 0..s { let ix = ((px as f32 + 0.5) * x - 0.5).clamp(0.0, icon.w as f32 - 1.0) as usize; let iy = ((py as f32 + 0.5) * y - 0.5).clamp(0.0, icon.h as f32 - 1.0) as usize; let p = icon.dots[iy * icon.w + ix]; window_icon.push(u32::from_be_bytes([p[3], p[0], p[1], p[2]])); } } } win.icon(&window_icon); let mut u = Ui::default(); let mut last = (Sheet::default(), vec![], vec![], None, Sheet::default(), vec![]); let mut picture = vec![]; let mut page = a.page; a.start();
    let mut back = Behind { scene: (0, false), size: (0, 0), from: vec![], to: vec![], now: vec![], since: None }; let mut language = a.language; let mut ride: Option<Ride> = None; let mut pads = Pads::default(); let mut own = true; let mut pointer = [0.0; 2]; // own: the player has not moved yet on this page: what goes on is ready to be pressed
    while !a.quit {
        win.poll(); if win.closed || sys::ending() { if a.busy() { a.back.halt.store(EVERYTHING, Relaxed); while a.busy() { std::thread::sleep(Duration::from_millis(20)); } } break; }
        let mut keys: Vec<u32> = std::mem::take(&mut win.keys).into_iter().filter(|k| k.1).map(|k| k.0).collect(); let d = win.desk.as_mut().unwrap(); keys.append(&mut d.again); let [w, h] = d.size; let k = 1080.0 / h.max(1) as f32; u.at = [(d.at[0] - w as f32 / 2.0) * k, d.at[1] * k]; u.click = std::mem::take(&mut d.clicks) > 0; let text = std::mem::take(&mut d.text); let stale = std::mem::take(&mut d.stale); u.accept = false; u.leave = false; u.go = None; u.wheel = std::mem::take(&mut d.wheel); let away = d.away; let n = u.count.max(1); if u.click || !keys.is_empty() || d.at != pointer { u.pad = None; pads.last = None; } pointer = d.at; if u.pad.is_some() { u.at = [-5000.0; 2]; }
        for key in keys { match key {
            28 | 96 if a.typing => a.typing = false, 28 | 96 => u.accept = true, 57 if !a.typing => u.accept = true, 14 if a.typing => { a.folder.pop(); } 1 => { a.typing = false; a.open = false; u.focus = None; }
            103 | 105 | 106 | 108 if !a.typing || matches!(key, 103 | 108) => { a.typing = false; u.go = Some(match key { 103 => Way::Up, 105 => Way::Left, 106 => Way::Right, _ => Way::Down }); }
            15 => { a.typing = false; u.focus = Some(u.focus.map_or(0, |f| (f + 1) % n)); } _ => {}
        } }
        for p in pads.poll(!away) { a.typing = false; match p { Press::Go(w) => u.go = Some(w), Press::Accept => u.accept = true, Press::Back => u.leave = true, Press::Next => if u.main < u.count { u.focus = Some(u.main); u.accept = true; } } } if pads.last.is_some() { u.pad = pads.last; }
        if a.typing { a.folder.extend(text.chars().filter(|c| !c.is_control())); } u.o = Sheet::default(); u.tip = Sheet::default(); u.signs.clear(); u.rings.clear(); u.flags.clear(); u.drive = None; u.count = 0; u.main = usize::MAX; u.spots.clear(); a.draw(&mut u); if a.language != language { language = a.language; win.title(words::WINDOW.now()); continue; } if a.page != page { page = a.page; u.focus = if page == Page::Browse { Some(1) } else { None }; own = page != Page::Browse; continue; }
        if u.focus.is_some_and(|f| f >= u.count) { u.focus = None; } if let Some(w) = u.go.take() { own = false; u.turn(w); continue; }
        if own && u.count > 0 && u.pad.is_some() && page != Page::Work && !a.open { let f = if u.main < u.count { u.main } else if page == Page::Disc { u.count - 1 } else { 0 }; if u.focus != Some(f) { u.focus = Some(f); continue; } } // where the next press goes is always seen
       
        let (wide, high) = (w as usize, h as usize); let full = w > 0 && h > 0; let moved = full && back.follow(a.scene(), (wide, high)); if a.page != Page::Work { ride = None; } else if ride.is_none() && back.since.is_none() { ride = Ride::new(); }
        let (x, y, across) = stage(wide, high); let rolled = full && disc::lost().is_none() && ride.as_mut().is_some_and(|r| r.step()); if let Some(r) = &ride && full && (rolled || moved) { r.paint(&back.to, &mut back.now, wide, x, y, across); }
        if full && (moved || u.o != last.0 || u.signs != last.1 || u.flags != last.2 || u.drive != last.3 || u.tip != last.4 || u.rings != last.5 || stale) { compose(&u, &back.now, &mut picture, w as usize, h as usize); win.show(&picture, w, h); last = (std::mem::take(&mut u.o), std::mem::take(&mut u.signs), std::mem::take(&mut u.flags), u.drive, std::mem::take(&mut u.tip), std::mem::take(&mut u.rings)); }
        else if rolled && picture.len() == wide * high { // nothing else has changed: only that part is brought to the screen, where the system can
            let rows = (y + across * 11 / 20).min((BAND * high as f32 / 1080.0) as usize); let (a, b) = (x.min(wide), (x + across).min(wide)); for (to, from) in picture.chunks_mut(wide).zip(back.now.chunks(wide)).take(rows).skip(y) { to[a..b].copy_from_slice(&from[a..b]); } let rows = if cfg!(target_os = "macos") { high } else { rows }; win.show(&picture[..wide * rows], w, rows as u32);
        } match &ride { Some(r) => sys::sleep_until(sys::now() + r.rest().as_nanos() as i64), None => std::thread::sleep(Duration::from_millis(16)) }
    } 0
}
