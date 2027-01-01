//! What the computer is made of, as far as the game is concerned, and the settings that suit it.
use super::{Films, parts::Lack, pictures::Sign, words};
use crate::settings::{SHAPES, SIZES};
use crate::core::storage::Storage;
use crate::body::{self, Shape};
use crate::films::{Kind, convert};
use crate::sys::{self, setup, sound::Link};
use crate::video::{rebuild::{self, Maker, Ready}, rate, vk::Vk};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level { Good, Note, Bad }
pub struct Line { pub level: Level, pub sign: Sign, pub text: String }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Card { pub name: String, pub own: bool, pub gigabytes: f32, pub near: bool, pub films: Vec<Kind>, pub rtx: bool, pub dlss: bool, /// How many times what the game needs at least.
    pub power: f32 }
impl Card { fn short(&self) -> &str { let n = self.name.trim_start_matches("NVIDIA ").trim_start_matches("Intel(R) "); n.split(" (").next().unwrap_or(n) } }
/// Facts only: they are found while the player chooses a language, and said in that one. sound: None without any, otherwise: is there Dolby Digital? power: how many times what the game needs at least the processor can do, as tried.
#[derive(Clone, Default)]
pub struct Machine { pub system: String, pub kernel: String, pub power: f32, pub processor: String, pub memory: f32, pub card: Option<Card>, pub driver: Option<super::network::Driver>, pub screen: Option<(u32, u32, f32)>, pub vrr: rate::Vrr, pub hdr: rate::Hdr, pub sound: Option<bool>, pub films: Films, pub settings: Vec<(&'static str, String)>, pub old: Option<Old>, pub body: body::Body }
/// The minimal configuration, for old Windows: what must be installed first, if anything.
#[derive(Clone, Default, Debug)]
pub struct Old { pub lacks: Option<Lack> }
/// The least memory, in gigabytes: the game takes 1.6 of them, beside the system. (A computer said to have 6 or 8 shows a little less.)
const MEMORY: f32 = 5.5;
/// The same for the minimal configuration.
const MEMORY_OLD: f32 = 0.9;
impl Machine {
    /// Without a suitable graphics card there is no game.
    pub fn able(&self) -> bool { self.card.is_some() && self.lacks().is_none() }
    pub fn lacks(&self) -> Option<&Lack> { self.old.as_ref()?.lacks.as_ref() }
    /// Could the graphics card be reached whole, but is not? A laptop's maker decides of it alone.
    pub fn bar_off(&self) -> bool { self.card.as_ref().is_some_and(|c| c.own && !c.near) && !self.body.portable() }
    fn floor(&self) -> f32 { if self.old.is_some() { MEMORY_OLD } else { MEMORY } }
    /// drive: the one the game will be on, and whether it could go faster in another socket; free: the room left there.
    pub fn lines(&self, drive: (Storage, bool), free: u64) -> Vec<Line> {
        let mut v = vec![]; let mut say = |good: bool, sign, text: String| v.push(Line { level: if good { Level::Good } else { Level::Note }, sign, text }); let gigas = |n: f32| words::GIGA.with(&[&format!("{n:.0}")]);
        say(true, Sign::System, if self.kernel.is_empty() { self.system.clone() } else { format!("{}\n{}", self.system, sys::kernel_words(&self.kernel)) }); { let b = &self.body; let kind = match b.shape { Shape::Desk => &words::KIND_DESK, Shape::Laptop => &words::KIND_LAPTOP, Shape::Hand => &words::KIND_HAND }.now(); let kind = if b.name.is_empty() { kind.into() } else { format!("{kind} ({})", b.name) }; say(true, match b.shape { Shape::Desk => Sign::Desk, Shape::Laptop => Sign::Laptop, Shape::Hand => Sign::Hand }, if self.old.is_some() { kind } else { format!("{kind}\n{}", work(b.portable())) }); } let p = if self.processor.is_empty() { words::UNKNOWN.now() } else { &self.processor }; let fast = self.power >= 1.0; say(fast, Sign::Processor, if fast { p.into() } else { words::SLOW.with(&[p]) }); say(self.memory >= self.floor(), Sign::Memory, words::MEMORY.with(&[&if self.memory < 1.9 { words::mega((self.memory * 1024.0).round() as f64) } else { gigas(self.memory) }])); { let t = drive_words(drive).unwrap_or(words::DRIVE_ANY.now()); let (a, b) = t.split_once('\n').map_or((t, String::new()), |(a, b)| (a, format!("\n{b}"))); say(!drive.1, Sign::Storage, words::DRIVE_FREE.with(&[a, &words::giga(free)]) + &b); }
        if let Some(o) = &self.old { // no more than what counts there
            if let Some(c) = &self.card { say(true, Sign::Graphics, c.short().into()); } if let Some((w, h, _)) = self.screen { say(true, Sign::Screen, format!("{w} x {h} ({})\n{}", ratio(w, h), sync(self.vrr))); } say(self.sound.is_some(), Sign::Sound, if self.sound.is_some() { &words::STEREO } else { &words::SILENT }.now().into());
            match &o.lacks { Some(l) => v.push(Line { level: Level::Bad, sign: Sign::Bar, text: words::OF_NOW.with(&[l.name()]) }), None if self.card.is_some() => say(true, Sign::Bar, Lack::DirectX.name().into()), None => v.push(Line { level: Level::Bad, sign: Sign::Graphics, text: words::OF_NOW.with(&["Pixel shaders 2.0"]) }) } return v;
        }
        match &self.card { Some(c) if c.power < 1.0 => say(false, Sign::Graphics, words::SLOW.with(&[c.short()])), Some(c) if c.own => say(true, Sign::Graphics, format!("{}, {}", c.short(), gigas(c.gigabytes))), Some(c) if apple(c) => say(true, Sign::Graphics, c.short().into()), Some(c) => say(false, Sign::Graphics, words::INTEGRATED.with(&[c.short()])), None => {} } if let Some((w, h, r)) = self.screen { say(true, Sign::Screen, format!("{w} x {h} ({}), {r:.0} Hz\n{}", ratio(w, h), glow(self.vrr, self.hdr))); }
        match self.sound { Some(dolby) => say(true, Sign::Sound, if dolby { &words::DOLBY } else { &words::STEREO }.now().into()), None => say(false, Sign::Sound, words::SILENT.now().into()) }
        if let Some(c) = &self.card { if c.own { say(true, Sign::Bar, if c.near { &words::BAR_ON } else { &words::BAR_OFF }.now().into()); } let old = c.rtx && Maker::of(&c.name) != Maker::Apple && self.driver.is_none_or(|d| super::network::suitable(d).next().is_none()); say(!old, Sign::Dlss, words::by(Maker::of(&c.name), if old { &words::DLSS_OLD } else if c.rtx { &words::DLSS_YES } else { &words::DLSS_NO }.now())); }
        else { v.push(Line { level: Level::Bad, sign: Sign::Graphics, text: sys::graphics_words(words::NO_CARD.now()) }); } v
    }
    /// Does the computer have the least the game needs?
    pub fn verdict(&self) -> (bool, String) {
        let weak = [(self.power < 1.0, &words::WEAK_PROCESSOR), (self.card.as_ref().is_none_or(|c| c.power < 1.0), &words::WEAK_CARD), (self.memory < self.floor(), &words::WEAK_MEMORY)]; let weak: Vec<_> = weak.iter().filter(|w| w.0).map(|w| w.1.now()).collect();
        if weak.is_empty() { (true, words::FIT.now().into()) } else { (false, words::UNFIT.with(&[&weak.join(", ")])) }
    }
    /// The recommended settings, one by one.
    pub fn advice(&self) -> Vec<String> {
        let of = |n| self.settings.iter().find(|s| s.0 == n).map_or("", |s| &s.1); let fast = self.screen.is_some_and(|s| s.2 >= crate::settings::FAST);
        let light = self.body.portable(); let mut v = vec![of("resolution").to_string(), of("format").into()]; if light { v.extend([words::PER_SECOND.with(&["60"]), work(true)]); } else { v.extend([format!("MSAA {}x", of("msaa")), words::PER_SECOND.with(&[if fast { "120" } else { "60" }]), words::TEXTURES.with(&[of("resolution")])]); } v
    }
}
/// The way the game will work here (`settings::VideoSettings::light`), said.
fn work(light: bool) -> String { words::WORK.with(&[if light { &words::WORK_LIGHT } else { &words::WORK_FULL }.now()]) }
/// Does the screen wait for the pictures?
fn sync(v: rate::Vrr) -> &'static str { if v.able { &words::VRR_YES } else { &words::VRR_NO }.now() }
/// The same, and does it show HDR, with the system's leave?
fn glow(v: rate::Vrr, h: rate::Hdr) -> String { format!("{}\n{}", sync(v), if h.on { &words::HDR_ON } else if h.able { &words::HDR_OFF } else { &words::HDR_NO }.now()) }
/// The drive under a folder, and whether it is a USB one that could go faster in another socket.
pub fn drive_of(p: &Path) -> (Storage, bool) { (Storage::of(p), Storage::link(p).is_some_and(|l| l.held_back)) }
/// The drive, and how the game will read it.
pub fn drive_words((d, held): (Storage, bool)) -> Option<&'static str> { if held { return Some(words::USB_SLOW.now()); } match d { Storage::Nvme => Some(&words::DRIVE_NVME), Storage::Sata => Some(&words::DRIVE_SATA), Storage::Ssd => Some(&words::DRIVE_SSD), Storage::Hard => Some(&words::DRIVE_HARD), Storage::Usb => Some(&words::DRIVE_USB), Storage::Card => Some(&words::DRIVE_CARD), Storage::Unknown => None }.map(|w| w.now()) }
/// The shape of a screen as people name it; an unusual one is given by its numbers.
pub fn ratio(w: u32, h: u32) -> String {
    let r = w.max(h) as f32 / w.min(h).max(1) as f32; let near = [(16, 9), (16, 10), (21, 9), (32, 9), (4, 3), (3, 2), (5, 4)].into_iter().map(|(a, b)| (a, b, (r / (a as f32 / b as f32) - 1.0).abs())).min_by(|a, b| a.2.total_cmp(&b.2)).unwrap(); let (a, b) = if near.2 < 0.035 { (near.0, near.1) } else { let mut d = (w.max(1), h.max(1)); while d.1 > 0 { d = (d.1, d.0 % d.1); } return format!("{}:{}", w / d.0, h / d.0) }; if w >= h { format!("{a}:{b}") } else { format!("{b}:{a}") }
}
/// A processor's name without what says nothing to the player.
fn plain(n: &str) -> String { let n = n.replace("(R)", "").replace("(TM)", ""); let n = n.split(" @").next().unwrap_or(""); n.split_whitespace().filter(|w| !matches!(*w, "CPU" | "Processor") && !w.ends_with("-Core")).collect::<Vec<_>>().join(" ") }
/// `program carte [folder]`: tried in a program of its own, so that a driver in trouble takes nothing else with it. The folder is that of a DLSS library to try.
pub fn probe(library: Option<&str>) -> i32 {
    if let Some(l) = library { unsafe { std::env::set_var("PS2RT_DLSS_LIBRARY", l); } } let vk = Vk::new(None); let (kind, own, near, films, rtx) = vk.facts(); let mut works = false; let power = if library.is_none() && kind != "none" { super::trial::graphics(&vk) } else { 0.0 };
    if library.is_some() { let (d, ready) = rebuild::open(&vk); works = ready == Ready::Yes; if let Some(mut d) = d { d.close(&vk); } }
    println!("card|{}|{kind}|{own}|{}|{}|{}|{}|{power:.2}", vk.name(), near as u8, films, rtx as u8, works as u8); (kind == "none") as i32
}
fn card_from(said: &str) -> Option<Card> {
    let l = said.lines().find_map(|l| l.strip_prefix("card|").or_else(|| l.strip_prefix("carte|")))?; let mut p: Vec<&str> = l.rsplitn(8, '|').collect(); p.reverse(); let [name, kind, own, near, films, rtx, works, power] = p[..] else { return None };
    (kind != "none").then(|| Card { name: name.into(), own: kind == "card", gigabytes: own.parse::<f64>().unwrap_or(0.0) as f32 / (1u64 << 30) as f32, near: near == "1", films: Kind::ALL.into_iter().filter(|k| films.parse::<u32>().unwrap_or(0) >> *k as u32 & 1 != 0).collect(), rtx: rtx == "1", dlss: works == "1", power: power.parse().unwrap_or(0.0) })
}
/// Asks the driver, for 40 seconds at the most; the error is what it said.
pub fn ask_card(library: Option<&Path>) -> Result<Card, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?; let mut c = Command::new(me); c.arg("probe").env_remove("DISPLAY").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()); if let Some(l) = library { c.arg(l); }
    let mut p = c.spawn().map_err(|e| e.to_string())?; let from = Instant::now(); while p.try_wait().is_ok_and(|s| s.is_none()) { if crate::sys::ending() || from.elapsed() > Duration::from_secs(40) { let _ = p.kill(); break; } std::thread::sleep(Duration::from_millis(20)); }
    let o = p.wait_with_output().map_err(|e| e.to_string())?; card_from(&String::from_utf8_lossy(&o.stdout)).ok_or_else(|| String::from_utf8_lossy(&o.stderr).lines().rev().find(|l| l.starts_with("error")).unwrap_or("the graphics driver does not answer").trim_start_matches("error: ").into())
}
pub fn driver_name(d: [u32; 3]) -> String { if d[2] == 0 { format!("{}.{:02}", d[0], d[1]) } else { format!("{}.{:02}.{:02}", d[0], d[1], d[2]) } }
/// The largest screen decides, and what the card can bear: measured on a GeForce RTX 3070 (8 GB), which holds 1440p with MSAA 8x.
/// COST: what each size takes with MSAA 4x, the least the game needs (720p, plain) being 1; a card tried weaker than that gets less.
#[cfg_attr(target_arch = "x86", allow(dead_code))]
const COST: [(u32, f32); 8] = [(720, 1.15), (800, 1.2), (900, 1.26), (1080, 1.4), (1200, 1.55), (1440, 1.9), (1600, 2.2), (2160, 3.6)];
/// Apple's graphics processors share the memory of the main one, but do not have the weakness of the others that do.
fn apple(c: &Card) -> bool { Maker::of(&c.name) == Maker::Apple }
#[cfg_attr(target_arch = "x86", allow(dead_code))]
fn settings(card: &Card, screen: Option<(u32, u32, f32)>, light: bool) -> Vec<(&'static str, String)> {
    let own = card.own || apple(card); let (w, h) = screen.map_or((1920, 1080), |s| (s.0.max(s.1), s.0.min(s.1))); let r = w as f32 / h as f32; let shape = if r > 2.1 { 2 } else if (1.55..1.69).contains(&r) { 1 } else { 0 }; let tall = shape == 1; let least = if tall { 800 } else { 720 };
    let suits = |l: u32| if tall { !matches!(l, 720 | 1080 | 1440) } else { !matches!(l, 800 | 1200) && (l != 1600 || shape == 2 && h == 1600) }; // the sizes of 16:10 screens for them, those of the others for the others
    // the portable mode follows the card's strength by itself, below the size chosen here: the screen's own
    let most = if light { 1600 } else if own && card.gigabytes > 5.5 { 2160 } else if own { 1440 } else if tall { 1200 } else { 1080 }; let fits = |c: &&(u32, f32)| suits(c.0) && c.0 <= h.min(most); let lines = COST.iter().rev().filter(fits).find(|c| c.1 <= card.power * if light { 3.0 } else { 1.0 }).map_or(least, |c| c.0); let samples = if card.power < COST[0].1 { 1 } else if !own { 2 } else if card.gigabytes > 7.5 && lines <= 1440 && card.power > 4.0 { 8 } else { 4 };
    vec![("resolution", format!("{lines}p")), ("format", SHAPES[shape].0.into()), ("msaa", samples.to_string()), ("plein_ecran", "oui".into())]
}
/// The picture advised in the minimal configuration: in the shape of the screen, and small unless the computer is fast.
pub fn size_for(screen: Option<(u32, u32, f32)>, power: f32) -> (u32, u32) {
    let (w, h) = screen.map_or((1024, 768), |s| (s.0, s.1)); let kind = |w: u32, h: u32| if w * 100 > h * 169 { 2 } else if w * 10 > h * 15 { 1 } else { 0 }; let mine = kind(w, h); let most = if power >= 1.5 { 1080 } else if power >= 1.0 { 768 } else { 600 }; let fits = |s: &(u32, u32)| s.0 <= w && s.1 <= h; let shape = |s: &(u32, u32)| kind(s.0, s.1) == mine;
    let all: Vec<_> = SIZES.into_iter().filter(fits).collect(); all.iter().filter(|s| shape(s) && s.1 <= most).max_by_key(|s| s.1).or_else(|| all.iter().filter(|s| shape(s)).min_by_key(|s| s.1)).or_else(|| all.iter().filter(|s| s.1 <= most).max_by_key(|s| s.1)).copied().unwrap_or(SIZES[0])
}
pub fn settings_old(size: (u32, u32)) -> Vec<(&'static str, String)> { vec![("resolution", format!("{}x{}", size.0, size.1)), ("plein_ecran", "oui".into())] }
/// How this computer can make the high definition films, so that its card plays them: in H.265, else in H.264; with the ffmpeg this installer carries, which has every way of writing, otherwise with the computer's own; or why it cannot.
#[cfg_attr(target_arch = "x86", allow(dead_code))]
fn converter(played: &[Kind]) -> Films {
    if played.is_empty() { return Films::NoCard; }
    if super::ffmpeg::there() { return Films::Own(if played.contains(&Kind::H265) { Kind::H265 } else { Kind::H264 }); } convert::way(played).map_or(Films::NoTool, |w| Films::Yes(w.0.kind))
}
/// The screen the game will be on, its variable refresh rate and its HDR.
fn split(s: Option<rate::Seen>) -> (Option<(u32, u32, f32)>, rate::Vrr, rate::Hdr) { let k = s.unwrap_or_default(); (s.map(|s| (s.w, s.h, s.hz)), k.vrr, k.hdr) }
/// The minimal configuration: Direct3D 9 instead of Vulkan, and the films of the disc as they are.
#[cfg(all(windows, target_arch = "x86"))]
pub fn examine() -> Machine {
    let (system, kernel, memory) = setup::facts(); let lacks = setup::lack(); let card = if lacks.is_some() { None } else { crate::video::nine::look().filter(|c| c.1).map(|c| Card { name: c.0, own: true, power: 1.0, ..Default::default() }) }; let (screen, vrr, hdr) = split(rate::screens().into_iter().max_by_key(|s| s.w * s.h)); let power = super::trial::processor();
    Machine { system, kernel, memory, power, processor: plain(&sys::processor()), driver: None, screen, vrr, hdr, sound: Link::open().map(|_| false), films: Films::No, settings: settings_old(size_for(screen, power)), card, old: Some(Old { lacks }), body: body::mine().clone() }
}
#[cfg(not(all(windows, target_arch = "x86")))]
pub fn examine() -> Machine {
    let ((card, films), sound) = std::thread::scope(|s| {
        let a = s.spawn(|| { let card = ask_card(None); let films = converter(card.as_ref().map_or(&Kind::ALL, |c| &c.films)); (card, films) }); let c = s.spawn(|| { let l = Link::open()?; for _ in 0..12 { if l.able() { return Some(true); } std::thread::sleep(Duration::from_millis(50)); } Some(false) }); (a.join().unwrap(), c.join().unwrap())
    });
    let (system, kernel, memory) = setup::facts(); let (screen, vrr, hdr) = split(rate::screens().into_iter().max_by_key(|s| (s.w * s.h, s.hz as u32))); if let Err(e) = &card { eprintln!("[card] {e}"); } let card = card.ok();
    Machine {
        system, kernel, memory, power: super::trial::processor(), processor: plain(&sys::processor()),
        driver: card.as_ref().and_then(|c| Some((Maker::of(&c.name), setup::driver(&c.name)?))), screen, vrr, hdr, sound, films, settings: card.as_ref().map(|c| settings(c, screen, body::mine().portable())).unwrap_or_default(), card, old: None, body: body::mine().clone(),
    }
}
