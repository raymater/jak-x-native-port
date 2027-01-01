//! The port's own page of settings, opened from the game's menus: display, controls, leaving the game.
use crate::game::menus::Line;
use crate::controls::Page;
use crate::input::gamepad::{Model, Speaker};
use crate::input::keys::{ENTER, ESCAPE};
use crate::input::{CIRCLE, CROSS, DOWN, LEFT, PadState, RIGHT, TRIANGLE, UP};
use crate::settings::{Can, FAST, FSR, LINES, OLD, SHAPES, SIZES, Settings, Work, word};
use crate::video::{rebuild::{MODES, Ready, maker}, maker::MAKERS, rate::{Hdr, Vrr}};
use crate::video::overlay::{Art, Color, Sheet};
pub const GOLD: Color = [0.80, 0.60, 0.14, 1.0];
const BLUE: Color = [0.055, 0.085, 0.15, 0.94];
pub const PALE: Color = [0.86, 0.91, 1.0, 1.0];
pub const DIM: Color = [0.60, 0.66, 0.78, 1.0];
/// What cannot be chosen.
const GREY: Color = [0.47, 0.51, 0.60, 1.0];
pub const YELLOW: Color = [1.0, 0.83, 0.30, 1.0];
pub const VIOLET: Color = [0.33, 0.20, 0.66, 0.92];
const VISIBLE: usize = 16;                        // lines on screen at once
/// What the rest of the program has to do after a step.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Nothing, Video, Window, Input, Quit }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Row { Work, Mode, Lines, Shape, Smooth, Vsync, Vrr, Hdr, Counter, Samples, Anisotropy, Dlss, Fsr, Crt, Discord, Back, No, Yes }
const DISPLAY: [Row; 16] = [Row::Work, Row::Mode, Row::Lines, Row::Shape, Row::Smooth, Row::Vsync, Row::Vrr, Row::Hdr, Row::Counter, Row::Dlss, Row::Samples, Row::Anisotropy, Row::Fsr, Row::Crt, Row::Discord, Row::Back];
/// What the portable mode decides by itself.
const LIGHT: [Row; 5] = [Row::Smooth, Row::Dlss, Row::Samples, Row::Anisotropy, Row::Fsr];
const DISPLAY_OLD: [Row; 5] = [Row::Mode, Row::Lines, Row::Vsync, Row::Counter, Row::Back];
/// `refresh`: pictures per second of the screen, 0 if unknown; `glass`: what else it can do; `deep`: can the window be given HDR pictures? 0 if unknown, 1 yes, 2 no; `pads`: which gamepads are plugged in, `voices`: what can be done with their loudspeakers.
#[derive(Default)]
pub struct Menu { page: Option<Line>, at: usize, controls: Page, held: u16, repeat: u32, pub french: bool, pub pads: [Option<Model>; 2], pub voices: [Speaker; 2], pub refresh: f32, pub can: Can, pub glass: (Vrr, Hdr), pub deep: u32 }
/// The next of `all` in that direction, going round.
fn next<T: PartialOrd + Copy>(all: &[T], now: T, way: i32) -> T { let i = all.iter().rposition(|v| *v <= now).unwrap_or(0); all[(i as i32 + way).rem_euclid(all.len() as i32) as usize] }
impl Menu {
    pub fn is_open(&self) -> bool { self.page.is_some() }
    pub fn open(&mut self, l: Line, held: u16, s: &Settings) { *self = Menu { page: Some(l), held, french: self.french, pads: self.pads, voices: self.voices, refresh: self.refresh, can: self.can, glass: self.glass, deep: self.deep, controls: Page::open(0, held, s), ..Default::default() }; self.controls.voices = self.voices; }
    /// Where one is on the page of controls (tests).
    pub fn place(&self) -> String { self.controls.place(&self.pads) }
    fn say(&self, fr: &'static str, en: &'static str) -> &'static str { if self.french { fr } else { en } }
    fn rows(&self) -> Vec<Row> {
        match self.page { Some(Line::Display) if OLD => DISPLAY_OLD.to_vec(), Some(Line::Display) => DISPLAY.into_iter().filter(|r| *r != Row::Dlss || self.can.dlss != Ready::No).collect(), Some(Line::Controls) => vec![], Some(Line::Quit) => vec![Row::No, Row::Yes], None => vec![] }
    }
    /// Nothing to choose there: the computer or the screen cannot, or the portable mode decides.
    fn grey(&self, r: Row, s: &Settings) -> bool { match r { Row::Dlss if self.can.dlss != Ready::Yes => true, Row::Vrr => !self.glass.0.able, Row::Hdr => !self.glass.1.able, _ => s.video.light && LIGHT.contains(&r) } }
    fn row(&self) -> Row { self.rows().get(self.at).copied().unwrap_or(Row::Back) }
    /// A key went down. True if it was waited for, and must not mean anything else.
    pub fn key(&mut self, code: u32, s: &mut Settings) -> bool { self.page == Some(Line::Controls) && self.controls.key(code, s) }
    /// One picture. `p`: what the player holds, by place on the controller.
    pub fn step(&mut self, p: &PadState, keys: u16, s: &mut Settings) -> Act {
        if self.page == Some(Line::Controls) { self.controls.voices = self.voices; return self.controls.step(p, keys, &self.pads, s).unwrap_or_else(|| { self.page = None; Act::Nothing }); }
        let mut b = p.buttons | keys; if p.lx < 48 { b |= LEFT; } if p.lx > 208 { b |= RIGHT; } if p.ly < 48 { b |= UP; } if p.ly > 208 { b |= DOWN; }
        let mut new = b & !self.held; self.held = if self.held == !0 && b != 0 { !0 } else { b };
        let way = b & (UP | DOWN | LEFT | RIGHT); if way != 0 && new & way == 0 { self.repeat += 1; if self.repeat > 24 && self.repeat % 5 == 0 { new |= way; } } else { self.repeat = 0; }
        let rows = self.rows(); let n = rows.len(); if new & UP != 0 { self.at = (self.at + n - 1) % n; } if new & DOWN != 0 { self.at = (self.at + 1) % n; } let row = self.row();
        if new & (TRIANGLE | CIRCLE) != 0 { self.page = None; return Act::Nothing; }
        let way = if new & LEFT != 0 { -1 } else if new & (RIGHT | CROSS) != 0 { 1 } else { return Act::Nothing }; let go = new & CROSS != 0; self.change(row, way, go, s)
    }
    fn change(&mut self, row: Row, way: i32, go: bool, s: &mut Settings) -> Act {
        if self.grey(row, s) { return Act::Nothing; } let can = self.can; let g = &mut s.video; let quarter = [0.0, 0.25, 0.5, 0.75, 1.0];
        let (name, value) = match row {
            Row::Back | Row::No if go => { self.page = None; return Act::Nothing; } Row::Yes if go => return Act::Quit, Row::Back | Row::No | Row::Yes => return Act::Nothing,
            Row::Work => { s.work = if g.light { Work::Full } else { Work::Light }; g.light = s.work.light(); ("performances", Work::NAMES[s.work as usize].into()) }
            Row::Mode => { s.fullscreen = !s.fullscreen; s.keep("plein_ecran", &word(s.fullscreen)); return Act::Window; }
            Row::Lines if OLD => { let i = SIZES.iter().position(|s| *s == (g.w, g.h)).unwrap_or(0) as i32; (g.w, g.h) = SIZES[(i + way).rem_euclid(SIZES.len() as i32) as usize]; let size = format!("{}x{}", g.w, g.h); s.keep("resolution", &size); return Act::Window; }
            Row::Lines => { let h = next(&LINES, g.h, way); g.resize(h); s.keep("resolution", &format!("{h}p")); return Act::Window; }
            Row::Shape => { let to = (g.shape() as i32 + way).rem_euclid(SHAPES.len() as i32) as usize; let was = g.h; g.turn_to(to); let h = g.h; s.keep("format", SHAPES[to].0); if h != was { s.keep("resolution", &format!("{h}p")); } return Act::Window; }
            Row::Discord => { s.discord = !s.discord; crate::discord::show(s.discord); s.keep("discord", &word(s.discord)); return Act::Nothing; }
            Row::Smooth => { let all = 2 + can.maker.is_some() as i32; let now = if g.maker > 0 && can.maker.is_some() { 2 } else { !(g.between || g.maker > 0) as i32 }; let to = (now + way).rem_euclid(all); g.between = to == 0; g.maker = if to == 2 { can.maker.unwrap() as u32 + 1 } else { 0 }; ("fluidite", match to { 0 => "120", 1 => "60", _ => MAKERS[g.maker as usize - 1].0 }.into()) }
            Row::Dlss => { g.dlss = next(&[0, 1, 2, 3, 4], g.dlss, way); ("dlss", MODES[g.dlss as usize].0.into()) }
            Row::Vsync => { g.vsync = !g.vsync; ("synchro_verticale", word(g.vsync)) } Row::Vrr => { g.vrr = !g.vrr; ("vrr", word(g.vrr)) } Row::Hdr => { let on = !g.hdr.unwrap_or(self.glass.1.on); g.hdr = Some(on); ("hdr", word(on)) } Row::Counter => { g.counter = !g.counter; ("images_par_seconde", word(g.counter)) }
            Row::Samples => { g.samples = next(&[1, 2, 4, 8], g.samples, way); ("msaa", g.samples.to_string()) } Row::Anisotropy => { g.anisotropy = next(&[1.0, 2.0, 4.0, 8.0, 16.0], g.anisotropy, way); ("anisotrope", g.anisotropy.to_string()) }
            Row::Fsr => { g.fsr = next(&[0, 1, 2, 3, 4, 5], g.fsr, way); ("fsr", FSR[g.fsr as usize].0.into()) }
            Row::Crt => { g.crt = next(&quarter, g.crt, way); ("cathodique", g.crt.to_string()) }
        };
        s.keep(name, &value); Act::Video
    }
    fn label(&self, r: Row) -> String {
        match r {
            Row::Work => self.say("Performances", "Performance"), Row::Mode => self.say("Mode d'affichage", "Display mode"), Row::Lines => self.say("Résolution", "Resolution"), Row::Shape => self.say("Format de l'image", "Picture shape"), Row::Smooth => self.say("Fluidité", "Smoothness"), Row::Vsync => self.say("Synchronisation verticale (V-Sync)", "Vertical synchronisation (V-Sync)"), Row::Vrr => self.say("Fréquence de rafraîchissement variable (VRR)", "Variable refresh rate (VRR)"), Row::Hdr => self.say("HDR (10 bits)", "HDR (10-bit)"), Row::Counter => self.say("Images par seconde", "Frame rate counter"),
            Row::Samples => self.say("Anticrénelage (MSAA)", "Antialiasing (MSAA)"), Row::Anisotropy => self.say("Filtrage anisotrope", "Anisotropic filtering"), Row::Fsr => self.say("Super Resolution (FSR)", "Super Resolution (FSR)"),
            Row::Crt => self.say("Effet écran cathodique", "Cathode-ray look"), Row::Dlss => return maker().name(), Row::Discord => self.say("Intégration Discord", "Discord integration"),
            Row::Back => self.say("Retour", "Back"), Row::No => self.say("Non", "No"), Row::Yes => self.say("Oui", "Yes"),
        }.into()
    }
    fn value(&self, r: Row, s: &Settings) -> String {
        let g = &s.video; let yes = |b: bool| if b { self.say("Oui", "Yes") } else { self.say("Non", "No") }.to_string(); let share = |v: f32| if v > 0.0 { format!("{:.0} %", v * 100.0) } else { self.say("Non", "No").into() };
        match r {
            Row::Work => if g.light { self.say("Portable", "Portable") } else { self.say("Maximal", "Maximum") }.into(), _ if g.light && LIGHT.contains(&r) => self.say("Mode Portable", "Portable mode").into(),
            Row::Mode => if s.fullscreen { self.say("Plein écran", "Fullscreen") } else { self.say("Fenêtré", "Windowed") }.into(), Row::Lines if OLD => format!("{} x {}  ({})", g.w, g.h, if g.narrow() { "4:3" } else { SHAPES[g.shape()].0 }), Row::Lines => format!("{}p", g.h), Row::Shape => SHAPES[g.shape()].0.into(), Row::Smooth => { let i = self.say("images/s", "fps"); if g.maker > 0 && let Some(m) = self.can.maker { if self.can.making { MAKERS[m].1.into() } else { format!("{} ({})", MAKERS[m].1, self.say("au redémarrage", "after a restart")) } } else if !g.between && g.maker == 0 { format!("60 {i}") } else if self.refresh > 0.0 && self.refresh < FAST { format!("60 {i} ({} {:.0} Hz)", self.say("écran à", "screen at"), self.refresh) } else { format!("120 {i}") } } Row::Vsync => yes(g.vsync),
            Row::Vrr | Row::Hdr if self.grey(r, s) => self.say("Non pris en charge par l'écran", "Not supported by the screen").into(), Row::Vrr => yes(g.vrr),
            Row::Hdr => { let h = self.glass.1; let want = g.hdr.unwrap_or(h.on); if !want { yes(false) } else if !h.on { self.say("Oui, dès que le système l'active", "Yes, once the system turns it on").into() } else if self.deep == 2 { self.say("Oui, au redémarrage du jeu", "Yes, after a restart").into() } else { yes(true) } }
            Row::Counter => yes(g.counter),
            Row::Samples | Row::Fsr if self.can.dlss == Ready::Yes && g.dlss > 0 => format!("{} {}", self.say("Remplacé par", "Replaced by"), maker().short()),
            Row::Dlss => if self.can.dlss == Ready::Yes { [self.say("Non", "No"), maker().native(), self.say("Qualité", "Quality"), self.say("Équilibré", "Balanced"), "Performance"][g.dlss.min(4) as usize] } else { self.say("À installer (voir README)", "To install (see README)") }.into(),
            Row::Samples => if g.samples > 1 { format!("{}x", g.samples) } else { self.say("Non", "No").into() }, Row::Anisotropy => if g.anisotropy > 1.0 { format!("{}x", g.anisotropy) } else { self.say("Non", "No").into() },
            Row::Fsr => [self.say("Non", "No"), "Auto", self.say("Ultra qualité", "Ultra Quality"), self.say("Qualité", "Quality"), self.say("Équilibré", "Balanced"), "Performance"][g.fsr.min(5) as usize].into(), Row::Crt => share(g.crt), Row::Discord => yes(s.discord), _ => String::new(),
        }
    }
    pub fn draw(&self, o: &mut Sheet, s: &Settings) {
        let Some(page) = self.page else { return }; if page == Line::Controls { return self.controls.draw(o, self.french, &self.pads, s); }
        let rows = self.rows(); let n = rows.len(); let small = page == Line::Quit; let shown = n.min(VISIBLE); const H: f32 = 50.0; let (w, h) = if small { (760.0, 300.0) } else { (1180.0, shown as f32 * H + 176.0) }; let (x, y) = (-w / 2.0, 540.0 - h / 2.0); let top = self.at.saturating_sub(shown / 2).min(n - shown);
        o.box_(-2000.0, 0.0, 4000.0, 1080.0, 0.0, [0.0, 0.0, 0.0, 0.45]); o.box_(x - 9.0, y - 9.0, w + 18.0, h + 18.0, 26.0, [0.22, 0.15, 0.02, 1.0]); o.box_(x - 6.0, y - 6.0, w + 12.0, h + 12.0, 24.0, GOLD); o.box_(x, y, w, h, 18.0, [0.02, 0.03, 0.06, 1.0]); o.box_(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 17.0, BLUE);
        o.text(0.0, y + 62.0, 40.0, 0.5, w - 60.0, YELLOW, if small { self.say("Quitter le jeu ?", "Quit the game?") } else { self.say("AFFICHAGE", "DISPLAY") });
        if small {
            for (i, r) in rows.iter().enumerate() { let ly = y + 130.0 + i as f32 * 58.0; let on = i == self.at; if on { o.box_(-150.0, ly - 36.0, 300.0, 50.0, 10.0, VIOLET); } o.text(0.0, ly, 32.0, 0.5, 280.0, if on { YELLOW } else { PALE }, &self.label(*r)); }
        } else {
            let first = y + 128.0; o.box_(x + 40.0, y + 84.0, w - 80.0, 2.0, 0.0, [0.80, 0.60, 0.14, 0.6]);
            for (i, &r) in rows.iter().enumerate().skip(top).take(shown) {
                let ly = first + (i - top) as f32 * H; let on = i == self.at; let grey = self.grey(r, s); let color = if grey { GREY } else if on { YELLOW } else { PALE }; if on { o.box_(x + 26.0, ly - 34.0, w - 52.0, H - 4.0, 9.0, VIOLET); } o.text(x + 50.0, ly, 29.0, 0.0, 625.0, color, &self.label(r));
                let v = self.value(r, s); if !v.is_empty() { let cx = 330.0; o.text(cx, ly, 29.0, 0.5, 340.0, color, &v); if on && !grey { o.text(cx - 205.0, ly, 24.0, 0.5, 40.0, YELLOW, "◀"); o.text(cx + 205.0, ly, 24.0, 0.5, 40.0, YELLOW, "▶"); } }
            }
        }
        // the buttons that act here, as they are on what the player holds
        let ly = y + h - 26.0; let words = [self.say("Valider", "Accept"), self.say("Retour", "Back")];
        if let Some(m) = self.pads.iter().flatten().next() { let mut px = -190.0; for (b, t) in [14, 12].into_iter().zip(words) { o.art(px, ly - 27.0, 36.0, 36.0, Art::Button(*m, b), 1.0); o.text(px + 46.0, ly, 22.0, 0.0, 200.0, DIM, t); px += Sheet::width(22.0, t) + 110.0; } }
        else { o.text(0.0, ly, 22.0, 0.5, w - 60.0, DIM, self.say("Entrée : valider      Échap : retour", "Enter: accept      Escape: back")); }
    }
    /// Arrows, Enter and Escape, whatever the player's own keys.
    pub fn keys(down: impl Fn(u8) -> bool) -> u16 { [(103, UP), (108, DOWN), (105, LEFT), (106, RIGHT), (ENTER, CROSS), (96, CROSS), (ESCAPE, TRIANGLE)].into_iter().filter(|k| down(k.0)).fold(0, |b, k| b | k.1) }
}
