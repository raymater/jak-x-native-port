//! The player's choices: ~/.config/ps2rt/jakx.conf, written with its explanations the first time, "name = value" lines.
use crate::core::locks::Hold;
use crate::core::stop::{env, env_number};
use crate::game::language::{self, Language};
use crate::input::{NAMES, SHARES, keys::{Bindings, STICKS, key_code, key_name}};
use crate::signs::Signs;
use crate::video::{rebuild::{self, MODES, Ready}, maker::MAKERS, overlay::Sheet, rate::{Hdr, Vrr}};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
/// FidelityFX Super Resolution: its name in the settings file, and how many times smaller than the chosen resolution the game
/// is drawn, as AMD defines the modes. "oui" draws at full size and enlarges only for a larger window or screen.
pub const FSR: [(&str, f32); 6] = [("non", 1.0), ("oui", 1.0), ("ultra", 1.3), ("qualite", 1.5), ("equilibre", 1.7), ("performance", 2.0)];
/// How much livelier dull colours become (`final.frag`): halfway.
pub const VIVID: f32 = 0.5;
/// The version for the Windows of the years 2000 (`video::nine`): Direct3D 9, these sizes, and nothing that came later.
pub const OLD: bool = cfg!(all(windows, target_arch = "x86"));
pub const SIZES: [(u32, u32); 10] = [(640, 480), (800, 600), (1024, 768), (1280, 960), (1280, 720), (1600, 900), (1920, 1080), (1280, 800), (1440, 900), (1680, 1050)];
/// The shapes of the picture: how they are named, width and height.
pub const SHAPES: [(&str, u32, u32); 3] = [("16:9", 16, 9), ("16:10", 16, 10), ("21:9", 64, 27)];
/// How many lines the picture may have; those of 16:10 screens (Steam Deck, Legion Go S and Go 2, Legion Go) stand beside the others.
pub const LINES: [u32; 8] = [720, 800, 900, 1080, 1200, 1440, 1600, 2160];
/// The same size of picture on a 16:9 screen and on a 16:10 one.
const TWINS: [(u32, u32); 3] = [(720, 800), (1080, 1200), (1440, 1600)];
/// between: a picture is drawn halfway between two of the game's; colours: 0 as stored, 1 NTSC, 2 PAL; shadows: softness of their edges, in console pixels. The smoothing (FXAA), the
/// sharpening (CAS), the NTSC colours and their vibrance (vivid) are always on: only tests change them, by the environment. light: the portable mode (see `Controls::video`).
/// hdr: None as long as the player has not chosen: it then follows the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct VideoSettings { pub w: u32, pub h: u32, pub samples: u32, pub anisotropy: f32, pub vsync: bool, pub fxaa: bool, pub fsr: u32, pub sharpen: f32, pub crt: f32, pub colours: u32, pub shadows: f32, pub counter: bool, pub between: bool, pub dlss: u32, pub vivid: f32, pub maker: u32, pub light: bool, pub vrr: bool, pub hdr: Option<bool> }
impl Default for VideoSettings { fn default() -> Self { if OLD { return VideoSettings { w: 1024, h: 768, ..VideoSettings::PLAIN }; } VideoSettings { w: 1920, h: 1080, samples: 4, anisotropy: 16.0, vsync: true, fxaa: true, fsr: 1, sharpen: 0.5, crt: 0.0, colours: 1, shadows: 1.25, counter: false, between: true, dlss: 2, vivid: VIVID, maker: 0, light: false, vrr: true, hdr: None } } }
impl VideoSettings {
    const PLAIN: VideoSettings = VideoSettings { w: 1280, h: 720, samples: 1, anisotropy: 1.0, vsync: true, fxaa: false, fsr: 0, sharpen: 0.0, crt: 0.0, colours: 0, shadows: 0.0, counter: false, between: false, dlss: 0, vivid: 0.0, maker: 0, light: false, vrr: false, hdr: Some(false) };
    /// Test runs and measures: the environment has the last word.
    pub fn from_environment(&mut self) {
        let number = |n: &str| env(n).and_then(|v| v.parse::<f32>().ok()); if let Some((w, h)) = env("PS2RT_SIZE").as_deref().and_then(|v| v.split_once('x')) { if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) { (self.w, self.h) = (w, h); } }
        if let Some(v) = env_number("PS2RT_MSAA") { self.samples = (v as u32).max(1); } if let Some(v) = number("PS2RT_FXAA") { self.fxaa = v != 0.0; } if let Some(v) = number("PS2RT_FSR") { self.fsr = (v as u32).min(5); } if let Some(v) = number("PS2RT_VSYNC") { self.vsync = v != 0.0; } if let Some(v) = number("PS2RT_COUNTER") { self.counter = v != 0.0; }
        if let Some(v) = number("PS2RT_WANT_HDR") { self.hdr = Some(v != 0.0); } if let Some(v) = number("PS2RT_WANT_VRR") { self.vrr = v != 0.0; }
        if let Some(v) = number("PS2RT_LIGHT") { self.light = v != 0.0; }
        if let Some(v) = number("PS2RT_DLSS") { self.dlss = (v as u32).min(MODES.len() as u32 - 1); } if let Some(v) = number("PS2RT_VIVID") { self.vivid = v; } if let Some(v) = number("PS2RT_BETWEEN") { self.between = v != 0.0; } if let Some(v) = number("PS2RT_SHARPEN") { self.sharpen = v; } if let Some(v) = number("PS2RT_CRT") { self.crt = v; } if let Some(v) = number("PS2RT_COLOURS") { self.colours = v as u32; }
    }
    /// `lines` high, in the shape chosen by the player.
    pub fn resize(&mut self, lines: u32) { let s = SHAPES[self.shape()]; self.h = lines; self.w = ((lines as f32 * s.1 as f32 / s.2 as f32).round() as u32 + 1) & !1; }
    /// Which of `SHAPES` the picture has, or is nearest to.
    pub fn shape(&self) -> usize { let r = self.w as f32 / self.h as f32; if r > 2.0 { 2 } else if r < 1.69 { 1 } else { 0 } }
    /// Another shape, as many lines.
    pub fn reshape(&mut self, to: usize) { self.w = self.h * SHAPES[to].1 / SHAPES[to].2; self.resize(self.h); }
    /// The player goes from one shape to another: what filled a screen of the first fills one of the second.
    pub fn turn_to(&mut self, to: usize) { let was = self.shape(); self.reshape(to); let twin = |from: fn(&(u32, u32)) -> u32, into: fn(&(u32, u32)) -> u32| TWINS.iter().find(|t| from(t) == self.h).map(into); if let Some(h) = if to == 1 { twin(|t| t.0, |t| t.1) } else if was == 1 { twin(|t| t.1, |t| t.0) } else { None } { self.resize(h); } }
    /// The same, with the size at which the game is drawn.
    pub fn drawn(mut self) -> VideoSettings { let k = if self.dlss > 0 { 1.0 } else { FSR[self.fsr as usize].1 }; // one or the other
        if k > 1.0 { for v in [&mut self.w, &mut self.h] { *v = ((*v as f32 / k).round() as u32 + 1) & !1; } } self }
    /// 4:3, which only the old version offers.
    pub fn narrow(&self) -> bool { self.w * 3 == self.h * 4 }
}
/// What this computer is capable of, known once the drawing side has started. maker: the outside maker of pictures it has (`maker::MAKERS`); making: it is at
/// work; own: without the graphics maker's way of rebuilding pictures, the port's own (`video::gather`) can be used.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Can { pub dlss: Ready, pub own: bool, pub maker: Option<usize>, pub making: bool }
/// What the main processor's side tells the drawing and showing sides while they run.
pub struct Controls { video: Mutex<VideoSettings>, version: AtomicU64, shape: AtomicU32, sheet: Mutex<Arc<Sheet>>, signs: Mutex<Option<Arc<Signs>>>, pub shown: AtomicU64, pub refresh: AtomicU32, glass: Mutex<(Vrr, Hdr)>, pub deep: AtomicU32, pub race: AtomicBool, pub paced: AtomicBool, can: Mutex<Can>, fit: AtomicU32, pub window: AtomicU64 } // window: its size in points, width << 32 | height; fit: how many lines of a picture the full screen shows, 0 if unknown; shown: pictures that reached the window; paced: the game runs in real time; refresh: how many the screen shows per second, 0 if unknown; glass: what else the screen can do; deep: whether the window can be given HDR pictures, 0 if unknown, 1 yes, 2 no; race: the picture is that of a race
impl Controls {
    pub fn new(v: VideoSettings) -> Controls { Controls { video: Mutex::new(v), version: AtomicU64::new(1), shape: AtomicU32::new(0), sheet: Mutex::default(), signs: Mutex::default(), shown: AtomicU64::new(0), refresh: AtomicU32::new(0), glass: Mutex::default(), deep: AtomicU32::new(0), race: AtomicBool::new(false), paced: AtomicBool::new(false), can: Mutex::default(), fit: AtomicU32::new(0), window: AtomicU64::new(0) } }
    /// What is in force. The portable mode: the game's own 60 pictures, all the same length, rather than more of them; a scene drawn small, at a size that follows the
    /// strength left, and rebuilt from several pictures; no more points than the screen has.
    pub fn video(&self) -> VideoSettings {
        let mut v = *self.video.hold(); let c = self.can(); if v.light {
            v.between = false; v.maker = 0; v.samples = v.samples.min(2); v.anisotropy = v.anisotropy.min(8.0); v.dlss = if c.dlss == Ready::Yes || c.own { v.dlss.max(2) } else { 0 }; v.fsr = if v.dlss > 0 { 1 } else { 3 }; let fit = self.fit.load(Relaxed); if fit > 0 && fit < v.h { v.resize(fit); } return v;
        }
        if c.dlss != Ready::Yes { v.dlss = 0; } if c.making { v.between = false; } else if v.maker > 0 { v.between = true; } v
    }
    /// The screen's size, once the window fills it; None: a window, which has the size of the picture.
    pub fn screen(&self, size: Option<(u32, u32)>) { let (_, a, b) = SHAPES[self.video.hold().shape()]; let n = size.map_or(0, |(w, h)| { (h.min(w * b / a) & !1).max(480) }); if self.fit.swap(n, Relaxed) != n { self.version.fetch_add(1, Release); } }
    pub fn can(&self) -> Can { *self.can.hold() }
    pub fn learn(&self, c: Can) { *self.can.hold() = c; self.version.fetch_add(1, Release); }
    /// Changes whenever the settings do.
    pub fn version(&self) -> u64 { self.version.load(Acquire) }
    pub fn tune(&self, v: VideoSettings) { *self.video.hold() = v; self.version.fetch_add(1, Release); }
    /// What to write over the picture.
    pub fn sheet(&self) -> Arc<Sheet> { self.sheet.hold().clone() }
    pub fn write(&self, s: Sheet) { let mut o = self.sheet.hold(); if **o != s { *o = Arc::new(s); } }
    /// What stands for the buttons that the game names; None: the console's own, as the game draws them.
    pub fn signs(&self) -> Option<Arc<Signs>> { self.signs.hold().clone() }
    pub fn name_buttons(&self, s: Option<Signs>) { let mut o = self.signs.hold(); if o.as_deref() != s.as_ref() { *o = s.map(Arc::new); } }
    /// Width over height when the picture must not fill the screen, otherwise 0.
    pub fn shape(&self) -> f32 { f32::from_bits(self.shape.load(Relaxed)) }
    /// The lowest pace the screen follows, while it waits for each picture (variable refresh rate at work); None: it keeps a pace of its own, or the player does not want it otherwise.
    pub fn vrr(&self) -> Option<f32> { let v = self.glass.hold().0; (v.on && self.video.hold().vrr).then(|| v.least.max(1.0)) }
    /// The screen, while it shows HDR and the player wants it.
    pub fn hdr(&self) -> Option<Hdr> { let h = self.glass.hold().1; (h.on && self.video.hold().hdr != Some(false)).then_some(h) }
    pub fn glass(&self) -> (Vrr, Hdr) { *self.glass.hold() }
    pub fn see(&self, g: (Vrr, Hdr)) { *self.glass.hold() = g; }
    pub fn refresh(&self) -> f32 { f32::from_bits(self.refresh.load(Relaxed)) }
    /// Is there room on the screen for a picture between two of the game's?
    pub fn fast(&self) -> bool { self.refresh() >= FAST && self.paced.load(Relaxed) }
    pub fn set_shape(&self, v: f32) { self.shape.store(v.to_bits(), Relaxed); }
}
/// Pictures per second.
pub const FAST: f32 = 100.0;
const TEXT: &str = if OLD { include_str!("settings_old.txt") } else { include_str!("settings.txt") };
/// Which mode the game works in: chosen by the kind of computer, or by the player.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Work { #[default] Auto, Light, Full }
impl Work {
    pub const NAMES: [&str; 3] = ["auto", "portable", "maximal"];
    pub fn light(self) -> bool { !OLD && match self { Work::Auto => crate::body::mine().portable(), w => w == Work::Light } }
}
pub struct Settings { pub video: VideoSettings, pub work: Work, pub volume: f32, pub surround: bool, pub fullscreen: bool, pub vibration: bool, pub speaker: u32, pub logo: bool, pub discord: bool, pub language: Option<Language>, pub share: usize, pub friend: String, pub open_port: bool, pub bindings: [Bindings; 2], file: String } // speaker: how loud the race is heard from the gamepad's own, 0 for not at all; logo: the console's, before the game's own; language: None if the disc does not have the system's
fn action_name(a: usize) -> &'static str { if a < 16 { NAMES[a] } else { STICKS[a - 16] } }
/// What names a player's own lines in the file.
const OWN: [&str; 2] = ["", "j2_"];
fn action(n: &str) -> Option<usize> { NAMES.iter().chain(&STICKS).position(|x| *x == n) }
fn yes(v: &str) -> bool { matches!(v, "oui" | "1" | "yes" | "on") }
pub fn word(b: bool) -> String { if b { "oui" } else { "non" }.into() }
fn number(v: &str, lo: f32, hi: f32) -> f32 { v.parse::<f32>().unwrap_or(lo).clamp(lo, hi) } // not a number: the least
impl Settings {
    /// `None`: the defaults, and nothing is ever written.
    pub fn new(file: Option<String>) -> Settings {
        let mut s = Settings { video: VideoSettings { light: Work::Auto.light(), ..VideoSettings::default() }, work: Work::Auto, volume: 100.0, surround: false, fullscreen: false, vibration: true, speaker: 80, logo: true, discord: true, language: language::system(), share: 0, friend: String::new(), open_port: true, bindings: [0, 1].map(Bindings::first), file: file.unwrap_or_default() }; if s.file.is_empty() { return s; }
        let path = std::path::Path::new(&s.file); if !path.exists() { if let Some(d) = path.parent() { let _ = std::fs::create_dir_all(d); } if let Err(e) = std::fs::write(path, TEXT) { eprintln!("[settings] {}: {e}", s.file); } }
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned(); let mut lines = 1080; let mut old = (s.video.w, s.video.h);
        for l in text.lines() { if let Some((n, v)) = l.split('#').next().unwrap_or("").split_once('=') { let (n, v) = (n.trim(), v.trim()); if n == "resolution" && OLD { match SIZES.iter().find(|s| v == format!("{}x{}", s.0, s.1) || s.0 * 9 == s.1 * 16 && v == format!("{}p", s.1)) { Some(s) => old = *s, None => eprintln!("[settings] resolution = {v}: not understood") } } else if n == "resolution" { match v.trim_end_matches('p').parse() { Ok(y @ 448..=4320) => lines = y, _ => eprintln!("[settings] resolution = {v}: not understood") } } else { s.set(n, v); } } }
        if OLD { let g = s.video; s.video = VideoSettings { w: old.0, h: old.1, vsync: g.vsync, counter: g.counter, ..VideoSettings::PLAIN }; s.surround = false; s.discord = false; } else { s.video.resize(lines); s.video.light = s.work.light(); } s
    }
    pub fn place() -> String { crate::sys::config().join("jakx.conf").to_string_lossy().into_owned() }
    fn set(&mut self, n: &str, v: &str) {
        let g = &mut self.video; let (n, own) = match n.strip_prefix(OWN[1]) { Some(n) => (n, &mut self.bindings[1]), None => (n, &mut self.bindings[0]) };
        match n {
            "format" => match SHAPES.iter().position(|s| s.0 == v) { Some(i) => g.reshape(i), None => eprintln!("[settings] format = {v}: not understood") },
            "vrr" => g.vrr = yes(v), "hdr" => g.hdr = if v == "auto" { None } else { Some(yes(v)) },
            "performances" => self.work = match v { "portable" => Work::Light, "maximal" => Work::Full, _ => Work::Auto },
            "plein_ecran" => self.fullscreen = yes(v), "msaa" => g.samples = match number(v, 1.0, 8.0) as u32 { 8 => 8, 4..=7 => 4, 2 | 3 => 2, _ => 1 }, "anisotrope" => g.anisotropy = number(v, 1.0, 16.0),
            "synchro_verticale" => g.vsync = yes(v), "fluidite" => { g.maker = MAKERS.iter().position(|m| m.0 == v).map_or(0, |i| i as u32 + 1); g.between = g.maker == 0 && number(v, 0.0, 1000.0) > 60.0; } "images_par_seconde" => g.counter = yes(v), "fsr" => g.fsr = FSR.iter().position(|m| m.0 == v).unwrap_or(yes(v) as usize) as u32, "cathodique" => g.crt = number(v, 0.0, 1.0), "dlss" => g.dlss = MODES.iter().position(|m| m.0 == v).unwrap_or(2 * yes(v) as usize) as u32,
            "dernier_ami" => self.friend = crate::net::code::clean(v), "ouvrir_port" => self.open_port = yes(v), "volume" => self.volume = number(v, 0.0, 100.0), "son" => self.surround = v == "surround", "vibration" => self.vibration = yes(v), "haut_parleur_manette" => self.speaker = if v == "non" { 0 } else { number(v, 0.0, 100.0) as u32 }, "logo_console" => self.logo = yes(v), "discord" => self.discord = yes(v), "langue" => match language::named(v) { Some(l) => self.language = Some(l), None if v == "auto" => {} None => eprintln!("[settings] langue = {v}: not understood") }, "joueurs" => match SHARES.iter().position(|s| s.name == v) { Some(i) => self.share = i, None => eprintln!("[settings] joueurs = {v}: not understood") },
            "ombres" | "fxaa" | "nettete" | "couleurs" | "vibrance" | "clavier" => {} // of earlier versions
            _ if n.strip_prefix("touche_").and_then(action).is_some() => { let mut k = v.split(" / ").map(|x| if x == "aucune" { 0 } else { key_code(x.trim()).unwrap_or_else(|| { eprintln!("[settings] {n}: unknown key {x}"); 0 }) }); own.keys[action(&n[7..]).unwrap()] = [k.next().unwrap_or(0), k.next().unwrap_or(0)]; }
            _ if n.strip_prefix("manette_").and_then(action).is_some_and(|a| a < 16) => match action(v) { Some(from @ 0..16) => own.pad[action(&n[8..]).unwrap()] = from as u8, _ => eprintln!("[settings] {n}: unknown button {v}") },
            _ => eprintln!("[settings] {n}: unknown name, ignored"),
        }
    }
    /// Writes one choice down: only that line changes, the player's own notes stay.
    pub fn keep(&self, n: &str, v: &str) {
        if self.file.is_empty() { return; } let text = String::from_utf8_lossy(&std::fs::read(&self.file).unwrap_or_default()).into_owned(); let mut found = false; let mut all = String::new();
        for l in text.lines() { if !found && !l.trim_start().starts_with('#') && l.split_once('=').is_some_and(|p| p.0.trim() == n) { all += &format!("{n} = {v}\n"); found = true; } else { all += l; all.push('\n'); } } if !found { all += &format!("{n} = {v}\n"); }
        let t = self.file.clone() + ".new"; if let Err(e) = std::fs::write(&t, all).and_then(|_| std::fs::rename(&t, &self.file)) { eprintln!("[settings] {}: {e}", self.file); }
    }
    /// Writes down the keys and buttons that are not where they were at first, or were not when last written.
    pub fn keep_bindings(&self) {
        let text = std::fs::read_to_string(&self.file).unwrap_or_default(); let known = |n: &str| text.lines().any(|l| l.split_once('=').is_some_and(|p| p.0.trim() == n));
        for (player, b) in self.bindings.iter().enumerate() { let first = Bindings::first(player); let own = OWN[player];
        for a in 0..b.keys.len() { let n = format!("{own}touche_{}", action_name(a)); let k = b.keys[a]; if k != first.keys[a] || known(&n) { let v: Vec<&str> = k.iter().filter(|k| **k != 0).map(|k| key_name(*k)).collect(); self.keep(&n, &if v.is_empty() { "aucune".into() } else { v.join(" / ") }); } }
        for a in 0..16 { let n = format!("{own}manette_{}", action_name(a)); let from = b.pad[a]; if from != first.pad[a] || known(&n) { self.keep(&n, action_name(from as usize)); } } }
    }
    /// Gives a key to an action. A key does one thing for one player: whoever had it loses it, and if that was their only one, receives the key given up here.
    pub fn give_key(&mut self, player: usize, action: usize, key: u8) {
        let old = std::mem::replace(&mut self.bindings[player].keys[action], [key, 0])[0];
        for (p, b) in self.bindings.iter_mut().enumerate() { for (a, k) in b.keys.iter_mut().enumerate() { if (p, a) != (player, action) && k.contains(&key) { *k = [if k[0] == key { k[1] } else { k[0] }, 0]; if k[0] == 0 { k[0] = old; } } } }
        self.keep_bindings();
    }
    pub fn give_button(&mut self, player: usize, action: usize, from: u8) { self.bindings[player].give_button(action, from); self.keep_bindings(); }
    pub fn first_bindings(&mut self, player: usize) { // the keys of the other player that are among them are given back too
        self.bindings[player] = Bindings::first(player); let mine: Vec<u8> = self.bindings[player].keys.iter().flatten().copied().filter(|k| *k != 0).collect(); let first = Bindings::first(1 - player); let other = &mut self.bindings[1 - player].keys;
        for a in 0..other.len() { if other[a].iter().any(|k| mine.contains(k)) { other[a] = [0, 0]; let free = first.keys[a].map(|k| if other.iter().flatten().any(|o| *o == k) { 0 } else { k }); other[a] = free; } } self.keep_bindings();
    }
    /// F6 (`dlss`: this computer has it) and F8: changes a display setting at once and keeps it. Returns what to tell the player.
    pub fn key(&mut self, code: u32, dlss: bool) -> Option<String> {
        if OLD { return None; }
        let step = |v: f32| if v >= 0.99 { 0.0 } else { ((v * 4.0 + 0.04).floor() + 1.0) / 4.0 }; let g = &mut self.video;
        let (n, v, label) = match code {
            64 if dlss => { g.dlss = (g.dlss + 1) % MODES.len() as u32; ("dlss", MODES[g.dlss as usize].0.into(), rebuild::maker().short()) }
            64 => { g.fsr = (g.fsr + 1) % 6; ("fsr", FSR[g.fsr as usize].0.into(), "FSR") }
            66 => { g.crt = step(g.crt); ("cathodique", g.crt.to_string(), "Écran cathodique") }
            _ => return None,
        };
        self.keep(n, &v); Some(format!("{label} : {v}"))
    }
}
