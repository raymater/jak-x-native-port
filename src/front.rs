//! Everything around the console, called by its kernel at fixed moments.
use crate::audio::Audio;
use crate::core::memory::Memory;
use crate::core::{spent, stop::{env_number, env_on}};
use crate::ee::kernel::{Host, Kernel};
use crate::game::{CHOICES, forget_shaking, PAUSED, SETTING_CONTROL, TRUE, BASE, card_link::CardLink, eyes, net_link::NetLink, language::{self, Speech}, menus::{Menus, Way}, object, sound_mode::SoundMode, speed_blur::SpeedBlur, far_view::FarView, title_mode::TitleMode, wide_view::WideView};
use crate::graphics::{Graphics, Vsync};
use crate::input::{CROSS, PadState};
use crate::menu::{Act, Menu};
use crate::net::{link::Reach, router::Door};
use crate::online::{Now, Online, Wish};
use crate::video::{rebuild::Ready, overlay::Sheet};
use crate::settings::{Controls, Settings};
use crate::video::window::Window;
use crate::{stop, sys};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
pub const NAME: &str = "Jak X: Combat Racing";
const PUSH: u32 = 12;                             // pictures
pub const CLOSED: &str = "window closed";
/// Puts the boot program in memory and returns its entry point.
pub fn load_elf(m: &mut Memory, e: &[u8]) -> u32 {
    let w = |o: usize| match e.get(o..o + 4) { Some(b) => u32::from_le_bytes(b.try_into().unwrap()), None => stop!("truncated ELF") }; if w(0) != 0x464c457f { stop!("boot file is not an ELF"); }
    for i in 0..w(44) as usize & 0xffff {
        let h = w(28) as usize + i * 32; if w(h) != 1 { continue; } let (off, at, size, room) = (w(h + 4) as usize, w(h + 8), w(h + 16) as usize, w(h + 20) as usize); let (Some(from), true) = (e.get(off..off + size), size <= room) else { stop!("bad ELF segment") };
        let Some(to) = m.bytes(at, room) else { stop!("bad ELF segment") }; to.fill(0); to[..size].copy_from_slice(from);
    }
    w(24)
}
const LATE: i64 = 100_000_000;                    // nanoseconds
/// Real time: the console's clock is held back to the computer's, once per picture.
#[derive(Default)]
pub struct Pace { rush: u64, trace: bool, origin: i64, last: i64, busy: i64, pictures: u64, late: u64, worst: i64, black: bool } // rush: diagnosis, no waiting before that cycle; black: the game starts, there is nothing to see nor to hear yet
impl Pace {
    pub fn new() -> Pace { Pace { rush: env_number("PS2RT_RUSH").unwrap_or(0) * 1000000, trace: env_on("PS2RT_TRACE_PACE"), ..Default::default() } }
    pub fn wait(&mut self, cycles: u64) {
        if cycles < self.rush || self.black { return; } let due = (cycles as f64 * (1e9 / 294912000.0)) as i64; let mut late = sys::now() - self.origin - due; let when = || sys::now() as f64 / 1e9 % 10000.0;
        if self.origin == 0 || late > LATE { if self.trace { eprintln!("[pace] {} at {:.2}", if self.origin != 0 { "RESTART: too late" } else { "start" }, when()); } self.origin = sys::now() - due; late = 0; } // too far behind: carry on from here rather than rush
        if self.last != 0 { self.busy += sys::now() - self.last; self.pictures += 1; if late > 1_000_000 { self.late += 1; self.worst = self.worst.max(late); } }
        if late > 0 && self.trace { eprintln!("[pace] late {:.1} ms at {:.2}, {} million cycles", late as f64 / 1e6, when(), cycles / 1000000); } if late < 0 { sys::sleep_until(self.origin + due); } self.last = sys::now();
    }
}
impl Pace {
    /// When that is by the computer's clock; 0: there is no telling.
    pub fn due(&self, cycles: u64) -> i64 { if self.origin == 0 || cycles < self.rush || self.black { 0 } else { self.origin + (cycles as f64 * (1e9 / 294912000.0)) as i64 } }
}
impl Drop for Pace { fn drop(&mut self) { if self.pictures > 0 { eprintln!("[pace] pictures={}, console work per picture={:.2} ms of 16.68, late={} (worst {:.1} ms)", self.pictures, self.busy as f64 / self.pictures as f64 / 1e6, self.late, self.worst as f64 / 1e6); } } }
pub struct Front {
    graphics: Rc<RefCell<Graphics>>, audio: Audio, known: bool, title: TitleMode, cards: CardLink, net: NetLink, wide: WideView, far: FarView, blur: SpeedBlur, // known: the disc the port was made for
    window: Option<Rc<RefCell<Window>>>, settings: Settings, controls: Arc<Controls>, pace: Pace, said: u32,
    speech: Speech, menus: Menus, sound: SoundMode, menu: Menu, online: Online, push: u32, before: u16, swallow: bool, trace: bool, filled: (u64, u32), cost: Option<(i64, Vec<(u32, u32, [u32; 9])>, std::collections::BTreeMap<String, u64>)>, count: Count, keep_time: bool, // before: the first controller's buttons at the last picture; swallow: the game gets nothing until all is released
}
impl Front {
    pub fn new(graphics: Rc<RefCell<Graphics>>, audio: Audio, known: bool, settings: Settings, controls: Arc<Controls>, window: Option<Rc<RefCell<Window>>>) -> Front {
        let ratio = settings.video.w as f32 / settings.video.h as f32; let mut pace = Pace::new(); pace.black = known && !env_on("PS2RT_KEEP_TIME");
        Front { graphics, audio, known, title: TitleMode::new(settings.video.narrow()), cards: CardLink::default(), net: NetLink::default(), wide: WideView::new(ratio), far: FarView::new(settings.video.light), blur: SpeedBlur::default(), window, speech: Speech::new(settings.language), settings, controls, pace, said: 0, menus: Menus::default(), sound: SoundMode::default(), menu: Menu::default(), online: Online::default(), push: 0, before: 0, swallow: false, trace: env_on("PS2RT_TRACE_GAME"), filled: (0, 0), cost: env_on("PS2RT_TRACE_COST").then(|| { spent::watch(); Default::default() }), keep_time: env_on("PS2RT_KEEP_TIME"), count: Count::default() }
    }
}
/// The counter of pictures per second, renewed twice per second.
#[derive(Default)]
struct Count { new: u64, all: u64, last: u64, at: i64, shown: u64, busy: i64, pictures: u64, text: String }
impl Front {
    fn settings_page(&mut self, k: &mut Kernel) {
        let mut held = if k.input.scripted() { k.input.read(0, k.ee.time()) } else { let (a, b) = (k.input.physical(0), k.input.physical(1)); PadState { buttons: a.buttons | b.buttons, ..a } }; held.l2 = 0; self.menu.pads = [k.input.model(0), k.input.model(1)]; self.menu.voices = [k.input.voice(0), k.input.voice(1)]; let act = self.menu.step(&held, k.input.board.menu(), &mut self.settings);
        match act {
            Act::Nothing => {} Act::Quit => stop!("{CLOSED}"),
            Act::Video | Act::Window => { let v = self.settings.video; self.controls.tune(v); self.far.light(v.light); crate::core::crew::gentle(v.light); self.title.narrow = v.narrow(); self.wide.ratio = v.w as f32 / v.h as f32; if act == Act::Window && let Some(w) = &self.window { let mut w = w.borrow_mut(); if w.full != self.settings.fullscreen { w.fullscreen(self.settings.fullscreen); } if !w.full { w.resize(v.w, v.h); } } }
            Act::Input => { k.input.vibration = self.settings.vibration; k.input.speaker = self.settings.speaker; k.input.share = self.settings.share; k.input.bindings = self.settings.bindings.clone(); self.vibration(k); }
        }
        if !self.menu.is_open() { self.swallow = true; }
    }
    fn online_page(&mut self, k: &mut Kernel) {
        let held = if k.input.scripted() { k.input.read(0, k.ee.time()) } else { let (a, b) = (k.input.physical(0), k.input.physical(1)); PadState { buttons: a.buttons | b.buttons, ..a } };
        self.online.language = language::LANGUAGES.iter().position(|l| l.game as u32 == self.menus.language).unwrap_or(0); self.online.now = self.net.sockets.link.as_ref().map(|l| Now { door: l.door(), way: l.way(), port: l.port(), players: l.players(), calling: l.calling() }).unwrap_or(Now { door: Door::Nothing, ..Default::default() });
        let mut typed = std::mem::take(&mut k.input.typed); if let Some(w) = &self.window { typed += &std::mem::take(&mut w.borrow_mut().text); } let mut wishes = vec![self.online.write(&typed)]; if self.online.is_open() { wishes.push(self.online.step(&held, k.input.board.menu())); }
        for w in wishes { match w {
            Wish::Nothing | Wish::Close => {} Wish::Call(at, code) => { if let Some(l) = &self.net.sockets.link { l.call(at); } self.settings.keep("dernier_ami", &code); self.settings.friend = code; }
            Wish::Copy(t) => if let Some(w) = &self.window { w.borrow_mut().copy(&t); }, Wish::Paste => if let Some(w) = &self.window { w.borrow_mut().paste(); }, Wish::Go => self.push = PUSH,
        } }
        if !self.online.is_open() { self.swallow = true; }
    }
    /// The player chose a line of the game's list of ways to play. Over the Internet, our page comes first.
    fn way(&mut self, w: Way) {
        self.net.choose(if w == Way::Local { Reach::Local } else { Reach::Internet }, self.settings.open_port); if w == Way::Local { return; } if let Some(w) = &self.window { w.borrow_mut().text.clear(); }
        self.online.last = self.settings.friend.clone(); self.online.open(); if w == Way::Quick && self.online.last.len() == crate::net::code::LENGTH { let t = self.online.last.clone(); if let Wish::Call(at, _) = self.online.write(&t) && let Some(l) = &self.net.sockets.link { l.call(at); } }
    }
    /// The game has its own switch, which follows ours.
    fn vibration(&self, k: &mut Kernel) { let m = &mut k.ee.mem; let s: u32 = m.read(SETTING_CONTROL); if object(s) { let at = s + CHOICES + 36; let v: u32 = m.read(at); if v == BASE || v == TRUE { m.write(at, if self.settings.vibration { TRUE } else { BASE }); } } }
    fn write(&mut self) {
        let mut o = Sheet::default(); let v = self.settings.video;
        if v.counter {
            let now = sys::now(); let c = &mut self.count; let shown = self.controls.shown.load(std::sync::atomic::Ordering::Relaxed); let past = now - c.at;
            if past > 500_000_000 { let n = (self.pace.pictures - c.pictures).max(1); c.text = format!("{:.0} {}   {:.1} ms", (shown - c.shown) as f64 * 1e9 / past as f64, if self.menu.french { "i/s" } else { "fps" }, (self.pace.busy - c.busy) as f64 / n as f64 / 1e6); *c = Count { at: now, shown, busy: self.pace.busy, pictures: self.pace.pictures, text: std::mem::take(&mut c.text) , ..*c }; }
            let shape = self.controls.shape(); let ratio = if shape > 0.0 { shape } else { v.w as f32 / v.h as f32 }; o.text(-540.0 * ratio.max(v.w as f32 / v.h as f32) + 16.0, 30.0, 22.0, 0.0, 400.0, [1.0, 0.92, 0.45, 1.0], &c.text);
        }
        self.menu.draw(&mut o, &self.settings); self.online.draw(&mut o); self.controls.write(o);
    }
}
impl Host for Front {
    fn frame(&mut self, k: &mut Kernel) {
        if self.pace.black && (k.archive_loaded("FMVLEV.DGO") || k.ee.time() > 4 * 294_912_000) { self.pace.black = false; if self.trace { eprintln!("[pace] first pictures at {:.2} s of the game", k.ee.time() as f64 / 294.912e6); } }
        let Some(w) = &self.window else { if self.keep_time { self.pace.wait(k.ee.time()); } return }; self.pace.wait(k.ee.time()); self.controls.paced.store(self.pace.last != 0, std::sync::atomic::Ordering::Relaxed); let mut w = w.borrow_mut(); w.poll(); if w.full != self.settings.fullscreen { self.settings.fullscreen = w.full; self.settings.keep("plein_ecran", &crate::settings::word(w.full)); } if w.closed { drop(w); stop!("{CLOSED}"); }
        let size = self.controls.window.load(std::sync::atomic::Ordering::Relaxed); if size != self.filled.0 { self.filled = (size, 0); } else { self.filled.1 += 1; if self.filled.1 % 30 == 29 { self.controls.screen((w.full && size != 0).then_some(((size >> 32) as u32, size as u32))); } } // once it has settled
        if self.said > 0 { self.said -= 1; if self.said == 0 { w.title(NAME); } }
        for (code, down) in std::mem::take(&mut w.keys) { if down && self.online.is_open() { self.online.key(code); } if down && self.menu.key(code, &mut self.settings) { k.input.bindings = self.settings.bindings.clone(); } else if let Some(t) = down.then(|| self.settings.key(code, self.controls.can().dlss == Ready::Yes)).flatten() { self.controls.tune(self.settings.video); w.title(&format!("{NAME} — {t}")); self.said = 180; } else { let m = k.input.menu; k.input.board.key(code, down, m); } }
    }
    fn vblank(&mut self, k: &mut Kernel) {
        self.audio.time(k.ee.time()); // the sound up to here need not wait for the clock either
        if self.known { self.speech.vblank(k); if self.title.vblank(k) { self.vibration(k); } self.cards.vblank(k); self.net.vblank(k); self.far.vblank(k); self.blur.vblank(k); if let Some(s) = self.wide.vblank(k) { self.controls.set_shape(s); }
            if let Some(on) = self.sound.vblank(k, self.settings.surround, self.audio.able()) { self.settings.surround = on; self.settings.keep("son", if on { "surround" } else { "stereo" }); } self.audio.surround(self.settings.surround);
            self.menus.vblank(k); self.menu.french = self.menus.language == 1; self.menu.refresh = self.controls.refresh(); self.menu.can = self.controls.can(); self.menu.glass = self.controls.glass(); self.menu.deep = self.controls.deep.load(std::sync::atomic::Ordering::Relaxed); self.controls.race.store(self.wide.race, std::sync::atomic::Ordering::Relaxed); let paused = k.ee.mem.read::<u32>(PAUSED) == TRUE; k.input.menu = !self.wide.race || paused;
            if k.input.race && (!self.wide.race || paused) { forget_shaking(&mut k.ee.mem); } k.input.race = self.wide.race; k.input.quiet = k.input.menu || self.menu.is_open() || self.online.is_open();
        }
        self.write();
        let mut v = Vsync::of(&k.ee); v.tick = self.pace.due(k.ee.time()); if self.known { v.eyes = eyes::read(&k.ee.mem); let split = !k.input.menu && k.input.present(1) && v.eyes[1].m != [0.0; 16]; self.controls.name_buttons(k.input.signs(self.menu.french, split)); if self.window.is_some() { crate::photos::ready(k.input.model(0).unwrap_or_default()); if let Some(m) = k.input.model(1) { crate::photos::ready(m); } } }
        if self.trace { // does the game keep up with the screen?
            let c = &mut self.count; if self.wide.race { c.all += 1; c.new += (k.ee.mem.dma_quads[1] as u64 != c.last) as u64; if c.all % 300 == 0 { eprintln!("[game] {} new pictures out of 300 at {}", std::mem::take(&mut c.new), k.ee.time() / 1_000_000); } } c.last = k.ee.mem.dma_quads[1] as u64;
        }
        self.graphics.borrow_mut().vsync(&v);
        if let Some((last, all, cpu)) = &mut self.cost { let now = sys::now(); if self.wide.race { if all.len() == 60 { *cpu = spent::threads(); } all.push((((now - *last) / 1000) as u32, (k.ee.time() / 1_000_000) as u32, spent::take())); } else { spent::take(); } *last = now; }
    }
    fn pad(&mut self, k: &mut Kernel, player: u32, p: &mut PadState) {
        if player == 0 {
            if self.menu.is_open() { self.settings_page(k); } else if self.online.is_open() { self.online_page(k); }
            else if p.buttons & !self.before & CROSS != 0 && k.input.menu && !self.swallow && self.push == 0 { if let Some(l) = self.menus.chosen(k) { self.menu.open(l, !0, &self.settings); } else if let Some(w) = self.menus.way(k) { self.way(w); } }
            self.before = p.buttons; if self.swallow && p.buttons == 0 { self.swallow = false; }
        }
        if player == 0 && self.push > 0 && !self.swallow { self.push -= 1; *p = PadState { buttons: if self.push < PUSH - 6 { CROSS } else { 0 }, ..PadState::default() }; return; } // our page is over: the game gets the choice it did not see
        if self.menu.is_open() || self.online.is_open() || self.swallow { *p = PadState::default(); return; }
    }
    fn audio(&mut self, k: &mut Kernel, phase: u32) {
        self.audio.time(k.ee.time()); if phase == 0 { self.audio.vblank(); } // the driver's answers arrive a fixed time after each vertical blank
        if phase == 1 { for (to, d) in self.audio.deliver() { k.ee.mem.copy_in(to & 0x1fffffff, &d); } }
    }
    fn module(&mut self, name: &str, args: &[u8]) { for n in ["UNDERLRD", "LIBSD", "989NSNM", "OVERLRD2"] { if name.contains(&format!("\\{n}.IRX")) { self.audio.module(n, args); } } }
    fn sound(&mut self, k: &mut Kernel, sid: u32, fun: u32, data: &[u8]) { self.audio.time(k.ee.time()); self.audio.command(sid, fun, data); }
    fn card(&mut self, k: &mut Kernel) { self.cards.request(k); }
    fn net(&mut self, k: &mut Kernel, call: u32) { self.net.call(k, call); }
}
impl Drop for Front { fn drop(&mut self) { self.audio.report(); if let Some((_, v, cpu)) = &mut self.cost && !v.is_empty() { v.sort_unstable(); let at = |p: f64| v[((v.len() - 1) as f64 * p) as usize].0 as f64 / 1000.0; eprintln!("[cost] {} pictures of races, without waiting: half under {:.2} ms, 99 % under {:.2}, 99.9 % under {:.2}, worst {:.2}; mean {:.2}", v.len(), at(0.5), at(0.99), at(0.999), at(1.0), v.iter().map(|v| v.0 as f64).sum::<f64>() / v.len() as f64 / 1000.0);
    if v.len() > 60 { let n = (v.len() - 60) as f64 * 1e6; let mut l: Vec<_> = spent::threads().into_iter().map(|(k, t)| (t.saturating_sub(*cpu.get(&k).unwrap_or(&0)) as f64 / n, k)).filter(|t| t.0 > 0.05).collect(); l.sort_by(|a, b| b.0.total_cmp(&a.0)); eprintln!("[cost] processor time per picture: {:.2} ms; {}", l.iter().map(|t| t.0).sum::<f64>(), l.iter().map(|(t, k)| format!("{k} {t:.2}")).collect::<Vec<_>>().join(", ")); }
    eprintln!("[cost] on average: {}", spent::NAMES.iter().enumerate().map(|(i, n)| format!("{n} {:.2}", v.iter().map(|v| v.2[i] as f64).sum::<f64>() / v.len() as f64 / 1000.0)).collect::<Vec<_>>().join(", "));
    for (t, at, on) in v.iter().rev().take(12) { let mut l: Vec<_> = on.iter().zip(spent::NAMES).filter(|o| *o.0 > 200).collect(); l.sort_by_key(|o| !*o.0); eprintln!("[cost] {:.1} ms at {at} M: {}", *t as f64 / 1000.0, l.iter().map(|(t, n)| format!("{n} {:.1}", **t as f64 / 1000.0)).collect::<Vec<_>>().join(", ")); } } } }
