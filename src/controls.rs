//! The page of controls: the gamepad that is plugged in, drawn as it is, with what each button does around it; and the keyboard, whose keys that have
//! a use are coloured. One walks to an action with the arrows, presses the button that accepts, then the button or the key wanted. Nothing else to know.
use crate::input::gamepad::{Kind, Model, Speaker};
use crate::input::keys::{ACTIONS, Bindings, ESCAPE, key_name, label};
use crate::input::{CIRCLE, CROSS, DOWN, L1, L2, LEFT, PadState, R1, R2, RIGHT, SHARES, TRIANGLE, UP};
use crate::looks::{CROSS_PAD, LEFT_STICK, printed};
use crate::photos::{ABOVE, ROOM, TALL, places};
use crate::menu::{Act, DIM, GOLD, PALE, YELLOW};
use crate::settings::{Settings, word};
use crate::video::overlay::{Art, Color, Sheet};
const PATIENCE: u32 = 600; // pictures: how long a key is waited for
/// What the player does with each, checked by driving.
const DOES: [(usize, [&str; 2]); 11] = [(16, ["Tourner à gauche", "Steer left"]), (17, ["Tourner à droite", "Steer right"]), (14, ["Accélérer", "Accelerate"]), (15, ["Freiner, reculer", "Brake, reverse"]), (13, ["Déraper", "Powerslide"]), (8, ["Sauter", "Jump"]), (9, ["Turbo", "Turbo"]), (11, ["Tirer (arme jaune)", "Fire (yellow weapon)"]), (10, ["Lâcher (arme rouge)", "Drop (red weapon)"]), (12, ["Regarder derrière", "Look behind"]), (3, ["Pause", "Pause"])];
/// The others, which have no use while driving.
const REST: [(usize, [&str; 2]); 13] = [(4, ["Menus : haut", "Menus: up"]), (6, ["Menus : bas", "Menus: down"]), (7, ["Menus : gauche", "Menus: left"]), (5, ["Menus : droite", "Menus: right"]), (18, ["Stick gauche ↑", "Left stick ↑"]), (19, ["Stick gauche ↓", "Left stick ↓"]), (20, ["Stick droit ←", "Right stick ←"]), (21, ["Stick droit →", "Right stick →"]), (22, ["Stick droit ↑", "Right stick ↑"]), (23, ["Stick droit ↓", "Right stick ↓"]), (0, ["Select", "Select"]), (1, ["L3", "L3"]), (2, ["R3", "R3"])];
pub fn does(a: usize, french: bool) -> &'static str { DOES.iter().chain(&REST).find(|d| d.0 == a).map_or("", |d| d.1[!french as usize]) }
/// The colour of what an action is about: steering, speed, weapons, the rest.
fn hue(a: usize) -> Color { match a { 16 | 17 => [0.25, 0.52, 0.95, 1.0], 14 | 9 | 8 => [0.16, 0.62, 0.30, 1.0], 15 | 13 => [0.80, 0.42, 0.10, 1.0], 11 => [0.72, 0.56, 0.05, 1.0], 10 => [0.78, 0.18, 0.18, 1.0], 12 | 3 => [0.50, 0.34, 0.82, 1.0], _ => [0.30, 0.36, 0.48, 1.0] } }
/// The buttons around the drawing, by place on the gamepad: those of the left, then those of the right.
const SIDES: [&[usize]; 2] = [&[8, 10, LEFT_STICK, 0, CROSS_PAD, 1], &[9, 11, 3, 12, 13, 14, 15, 2]];
/// Triggers to drive with, as in the racing games of today: what each action then takes.
fn triggers() -> [u8; 16] { let mut p = Bindings::first(0).pad; p.swap(14, 9); p.swap(15, 8); p }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Tab(bool), Player(usize), Place(usize), Action(usize), Preset, Vibration, Loudspeaker, Share, Defaults }
#[derive(Clone, Copy)]
struct Item { what: What, at: [f32; 4] }
#[derive(Default)]
pub struct Page { pub player: usize, pub board: bool, on: Option<What>, waiting: u32, held: u16, repeat: u32, now: u16, beat: u32, pub voices: [Speaker; 2] } // board: the keyboard is shown; now: what is held, by place; beat: pictures since it opened
const COLUMN: f32 = 400.0;
const TOP: f32 = 236.0; // of the gamepad's drawing
/// The rows of a keyboard: how wide each key is, in tenths of a common key, and its code; 0: a gap.
const BOARD: [&[(u8, u8)]; 6] = [
    &[(10, 1), (10, 0), (10, 59), (10, 60), (10, 61), (10, 62), (5, 0), (10, 63), (10, 64), (10, 65), (10, 66), (5, 0), (10, 67), (10, 68), (10, 87), (10, 88), (3, 0), (10, 99), (10, 70), (10, 119)],
    &[(10, 41), (10, 2), (10, 3), (10, 4), (10, 5), (10, 6), (10, 7), (10, 8), (10, 9), (10, 10), (10, 11), (10, 12), (10, 13), (20, 14), (3, 0), (10, 110), (10, 102), (10, 104), (3, 0), (10, 69), (10, 98), (10, 55), (10, 74)],
    &[(15, 15), (10, 16), (10, 17), (10, 18), (10, 19), (10, 20), (10, 21), (10, 22), (10, 23), (10, 24), (10, 25), (10, 26), (10, 27), (15, 28), (3, 0), (10, 111), (10, 107), (10, 109), (3, 0), (10, 71), (10, 72), (10, 73), (10, 78)],
    &[(18, 58), (10, 30), (10, 31), (10, 32), (10, 33), (10, 34), (10, 35), (10, 36), (10, 37), (10, 38), (10, 39), (10, 40), (10, 43), (12, 28), (36, 0), (10, 75), (10, 76), (10, 77), (10, 78)],
    &[(13, 42), (10, 86), (10, 44), (10, 45), (10, 46), (10, 47), (10, 48), (10, 49), (10, 50), (10, 51), (10, 52), (10, 53), (27, 54), (3, 0), (10, 0), (10, 103), (10, 0), (3, 0), (10, 79), (10, 80), (10, 81), (10, 96)],
    &[(13, 29), (12, 125), (13, 56), (62, 57), (13, 100), (12, 126), (12, 127), (13, 97), (3, 0), (10, 105), (10, 108), (10, 106), (3, 0), (20, 82), (10, 83), (10, 96)],
];
const UNIT: f32 = 82.4;
const BOARD_TOP: f32 = 206.0;
const ROW: f32 = 74.0;
impl Page {
    pub fn open(player: usize, held: u16, s: &Settings) -> Page { let mut p = Page { held, ..Default::default() }; p.turn(player, s); p }
    fn turn(&mut self, player: usize, s: &Settings) { self.player = player; self.board = SHARES[s.share].pad[player].is_none(); }
    /// The gamepad of the player shown, if they have one that is plugged in.
    fn model(&self, pads: &[Option<Model>; 2], s: &Settings) -> Option<Model> { SHARES[s.share].pad[self.player].and_then(|i| pads[i]) }
    /// What can be done with the loudspeaker of that gamepad.
    fn voice(&self, s: &Settings) -> Speaker { SHARES[s.share].pad[self.player].map_or(Speaker::None, |i| self.voices[i]) }
    /// Two people play, or could.
    fn two(pads: &[Option<Model>; 2], s: &Settings) -> bool { s.share > 0 || pads.iter().all(|p| p.is_some()) }
    fn items(&self, pads: &[Option<Model>; 2], s: &Settings) -> Vec<Item> {
        let mut v = vec![Item { what: What::Tab(false), at: [-930.0, 104.0, 640.0, 74.0] }, Item { what: What::Tab(true), at: [-276.0, 104.0, 400.0, 74.0] }]; if Self::two(pads, s) { for p in 0..2 { v.push(Item { what: What::Player(p), at: [380.0 + p as f32 * 278.0, 104.0, 272.0, 74.0] }); } }
        if self.board { for (i, a) in DOES.iter().chain(&REST).enumerate() { v.push(Item { what: What::Action(a.0), at: [-930.0 + (i / 4) as f32 * 311.0, 672.0 + (i % 4) as f32 * 58.0, 303.0, 52.0] }); } }
        else { for (side, l) in SIDES.iter().enumerate() { let step = 616.0 / l.len() as f32; for (i, b) in l.iter().enumerate() { v.push(Item { what: What::Place(*b), at: [if side == 0 { -930.0 } else { 930.0 - COLUMN }, 212.0 + i as f32 * step + (step - 68.0) / 2.0, COLUMN, 68.0] }); } } }
        let last = if self.board { vec![What::Share, What::Vibration, What::Defaults] } else { let mut l = vec![What::Preset, What::Share, What::Vibration, What::Defaults]; if !crate::settings::OLD && self.model(pads, s).is_some_and(|m| matches!(m.kind(), Kind::DualShock | Kind::DualSense)) { l.insert(3, What::Loudspeaker); } l }; let wide = (1860.0 - 14.0 * (last.len() - 1) as f32) / last.len() as f32; for (i, w) in last.into_iter().enumerate() { v.push(Item { what: w, at: [-930.0 + i as f32 * (wide + 14.0), 918.0, wide, 70.0] }); } v
    }
    fn on(&self, all: &[Item]) -> usize { self.on.and_then(|w| all.iter().position(|i| i.what == w)).unwrap_or_else(|| all.iter().position(|i| matches!(i.what, What::Action(14)) || i.what == What::Place(14)).unwrap_or(0)) }
    /// The nearest in that direction; going round if there is none.
    fn beside(all: &[Item], from: usize, way: u16) -> usize {
        let mid = |i: &Item| [i.at[0] + i.at[2] / 2.0, i.at[1] + i.at[3] / 2.0]; let a = &all[from]; let m = mid(a); let across = way & (LEFT | RIGHT) != 0; let sign = if way & (RIGHT | DOWN) != 0 { 1.0 } else { -1.0 };
        let gap = |i: &Item, k: usize| { let (p, q) = ((a.at[k], a.at[k] + a.at[k + 2]), (i.at[k], i.at[k] + i.at[k + 2])); (q.0 - p.1).max(p.0 - q.1).max(0.0) }; let (k, o) = if across { (0, 1) } else { (1, 0) };
        let cost = |i: &Item, round: f32| { let n = mid(i); let along = (n[k] - m[k]) * sign + round; (along > 4.0).then_some(along + gap(i, o) * 6.0 + (n[o] - m[o]).abs() * 0.4) }; let best = |round: f32| all.iter().enumerate().filter(|(j, i)| *j != from && !(across && gap(i, 1) > 5.0)).filter_map(|(j, i)| cost(i, round).map(|c| (j, c))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0); best(0.0).or_else(|| best(3000.0)).unwrap_or(from)
    }
    pub fn place(&self, _: &[Option<Model>; 2]) -> String { format!("{:?}", self.on) }
    /// The action that a place of the gamepad performs.
    fn action(s: &Settings, player: usize, place: usize) -> usize { s.bindings[player].pad.iter().position(|b| *b as usize == place).unwrap_or(place) }
    pub fn key(&mut self, code: u32, s: &mut Settings) -> bool {
        if self.waiting == 0 { return false; } if code == ESCAPE as u32 { self.held = !0; self.waiting = 0; } else if let (true, Some(What::Action(a))) = (self.board, self.on) && code < 256 && key_name(code as u8) != "?" { s.give_key(self.player, a, code as u8); self.waiting = 0; self.held = !0; } true
    }
    /// One picture. None: the page is left.
    pub fn step(&mut self, p: &PadState, keys: u16, pads: &[Option<Model>; 2], s: &mut Settings) -> Option<Act> {
        self.beat += 1; self.now = p.buttons; let mut b = p.buttons | keys; if p.lx < 48 { b |= LEFT; } if p.lx > 208 { b |= RIGHT; } if p.ly < 48 { b |= UP; } if p.ly > 208 { b |= DOWN; } let mut new = b & !self.held; self.held = if self.held == !0 && b != 0 { !0 } else { b };
        if self.waiting > 0 {
            self.waiting -= 1; let n = p.buttons & new; if n == 0 { return Some(Act::Input); }
            if self.board { self.waiting = 0; self.held = !0; } else if let Some(What::Place(old)) = self.on { let to = n.trailing_zeros() as usize; if (4..8).contains(&to) { return Some(Act::Input); } let a = Self::action(s, self.player, old); s.give_button(self.player, a, to as u8); self.on = Some(What::Place(to)); self.waiting = 0; self.held = !0; } return Some(Act::Input);
        }
        let ways = UP | DOWN | LEFT | RIGHT; let way = b & ways; if way != 0 && new & way == 0 { self.repeat += 1; if self.repeat > 24 && self.repeat % 6 == 0 { new |= way; } } else { self.repeat = 0; }
        if new & (TRIANGLE | CIRCLE) != 0 { return None; } if new & (L1 | R1) != 0 { self.board = !self.board; self.on = None; return Some(Act::Nothing); } if new & (L2 | R2) != 0 && Self::two(pads, s) { self.turn(1 - self.player, s); self.on = None; return Some(Act::Nothing); }
        let all = self.items(pads, s); let at = self.on(&all); if new & ways != 0 { let w = [UP, DOWN, LEFT, RIGHT].into_iter().find(|w| new & w != 0).unwrap(); self.on = Some(all[Self::beside(&all, at, w)].what); return Some(Act::Nothing); }
        if new & CROSS == 0 { return Some(Act::Nothing); } let what = all[at].what; self.on = Some(what);
        Some(match what {
            What::Tab(b) => { self.board = b; Act::Nothing } What::Player(p) => { self.turn(p, s); self.on = Some(What::Player(p)); Act::Nothing }
            What::Place(LEFT_STICK | CROSS_PAD) => Act::Nothing, What::Place(_) => { if self.model(pads, s).is_some() || p.buttons & CROSS != 0 { self.waiting = PATIENCE; self.held = !0; } Act::Nothing } What::Action(_) => { self.waiting = PATIENCE; self.held = !0; Act::Nothing }
            What::Preset => { let to = if s.bindings[self.player].pad == triggers() { Bindings::first(0).pad } else { triggers() }; s.bindings[self.player].pad = to; s.keep_bindings(); Act::Input }
            What::Vibration => { s.vibration = !s.vibration; s.keep("vibration", &word(s.vibration)); Act::Input }
            What::Loudspeaker => { if self.voice(s) != Speaker::Ready { return Some(Act::Nothing); } s.speaker = if s.speaker >= 100 { 0 } else { s.speaker / 20 * 20 + 20 }; s.keep("haut_parleur_manette", &if s.speaker == 0 { "non".into() } else { s.speaker.to_string() }); Act::Input }
            What::Share => { s.share = (s.share + 1) % SHARES.len(); s.keep("joueurs", SHARES[s.share].name); if s.share == 0 && !Self::two(pads, s) { self.player = 0; } Act::Input }
            What::Defaults => { s.first_bindings(self.player); Act::Input }
        })
    }
    pub fn draw(&self, o: &mut Sheet, french: bool, pads: &[Option<Model>; 2], s: &Settings) {
        let say = |f: &'static str, e: &'static str| if french { f } else { e }; let model = self.model(pads, s); let look = model.unwrap_or_default(); let all = self.items(pads, s); let at = self.on(&all); let b = &s.bindings[self.player]; let pulse = 0.5 + 0.5 * (self.beat as f32 * 0.12).sin();
        o.box_(-2000.0, 0.0, 4000.0, 1080.0, 0.0, [0.015, 0.022, 0.045, 0.93]); o.box_(-930.0, 188.0, 1860.0, 3.0, 1.5, GOLD); o.text(-930.0, 70.0, 44.0, 0.0, 900.0, YELLOW, say("COMMANDES", "CONTROLS"));
        for (n, i) in all.iter().enumerate() {
            let [x, y, w, h] = i.at; let on = n == at; let wait = on && self.waiting > 0; let glow = |o: &mut Sheet, r: f32| if on { o.box_(x - 4.0, y - 4.0, w + 8.0, h + 8.0, r + 4.0, if wait { [1.0, 0.55 + 0.3 * pulse, 0.1, 1.0] } else { YELLOW }); }; let back: Color = if on { [0.25, 0.17, 0.48, 1.0] } else { [0.075, 0.105, 0.19, 1.0] }; let ink = if on { YELLOW } else { PALE };
            match i.what {
                What::Tab(k) => {
                    let here = k == self.board; glow(o, 14.0); o.box_(x, y, w, h, 14.0, if here { [0.36, 0.25, 0.68, 1.0] } else { back }); let c = if here || on { YELLOW } else { DIM };
                    if k { o.art(x + 22.0, y + 13.0, 72.0, 48.0, Art::Keyboard, 1.0); o.text(x + 116.0, y + 47.0, 28.0, 0.0, w - 130.0, c, say("Clavier", "Keyboard")); }
                    else { o.art(x + 6.0, y - 3.0, 106.0, 80.0, Art::Pad(look), if model.is_some() { 1.0 } else { 0.35 }); let (big, small) = match model { Some(Model::Other) => (say("Manette", "Gamepad"), say("reconnue par ses boutons", "known by its buttons")), Some(m) => (m.name(), say("détectée, touches prêtes", "detected, buttons ready")), None => (say("Manette", "Gamepad"), say("aucune n'est branchée", "none is plugged in")) }; o.text(x + 122.0, y + 35.0, 25.0, 0.0, w - 138.0, c, big); if model.is_some() { o.box_(x + 123.0, y + 50.0, 11.0, 11.0, 5.5, [0.35, 0.88, 0.42, 1.0]); } o.text(x + if model.is_some() { 142.0 } else { 122.0 }, y + 62.0, 18.0, 0.0, w - 160.0, DIM, small); }
                }
                What::Player(p) => { let here = p == self.player; glow(o, 14.0); o.box_(x, y, w, h, 14.0, if here { [0.36, 0.25, 0.68, 1.0] } else { back }); let c = if here || on { YELLOW } else { DIM }; o.text(x + w / 2.0, y + 35.0, 25.0, 0.5, w - 20.0, c, &format!("{} {}", say("Joueur", "Player"), p + 1)); let sh = &SHARES[s.share]; let v = match sh.pad[p] { Some(i) if pads[i].is_some() => pads[i].unwrap().name(), Some(_) if !sh.board[p] => say("manette à brancher", "gamepad to plug in"), _ => say("clavier", "keyboard") }; o.text(x + w / 2.0, y + 62.0, 18.0, 0.5, w - 24.0, DIM, v); }
                What::Place(place) => {
                    let a = Self::action(s, self.player, place); let (mark, name, deed) = match place { LEFT_STICK => (place, say("Tourner", "Steer"), 24), CROSS_PAD => (place, say("Choisir (menus)", "Choose (menus)"), 25), _ if DOES.iter().any(|d| d.0 == a) => (place, does(a, french), a), _ => (place, say("Libre", "Free"), 26) };
                    glow(o, 16.0); o.box_(x, y, w, h, 16.0, back); let left = x < 0.0; let (bx, dx) = if left { (x + w - 64.0, x + 10.0) } else { (x + 8.0, x + w - 58.0) }; let dim = if model.is_none() { 0.45 } else { 1.0 }; o.art(bx, y + 6.0, 56.0, 56.0, Art::Button(look, mark as u8), dim);
                    let c = if deed < 24 { hue(deed) } else if deed == 24 { hue(16) } else { hue(0) }; o.box_(dx, y + 10.0, 48.0, 48.0, 12.0, [c[0], c[1], c[2], dim]); o.art(dx + 6.0, y + 16.0, 36.0, 36.0, Art::Deed(deed as u8), dim); let tx = if left { x + 72.0 } else { x + w - 72.0 }; o.text(tx, y + 43.0, 25.0, if left { 0.0 } else { 1.0 }, w - 150.0, if deed == 26 && !on { DIM } else { ink }, if wait { say("Appuie…", "Press…") } else { name });
                }
                What::Action(a) => {
                    glow(o, 11.0); o.box_(x, y, w, h, 11.0, back); let c = hue(a); o.box_(x + 5.0, y + 5.0, 42.0, 42.0, 9.0, c); o.art(x + 11.0, y + 11.0, 30.0, 30.0, Art::Deed(a as u8), 1.0); let k: Vec<String> = b.keys[a].iter().filter(|k| **k != 0).map(|k| label(*k, french)).collect(); let t = if wait { "…".into() } else if k.is_empty() { "–".into() } else { k.join(" / ") }; let wide = (Sheet::width(19.0, &t) + 22.0).clamp(38.0, 112.0);
                    o.box_(x + w - wide - 6.0, y + 8.0, wide, 36.0, 7.0, [0.30, 0.33, 0.40, 1.0]); o.text(x + w - 6.0 - wide / 2.0, y + 33.0, 19.0, 0.5, wide - 14.0, [1.0; 4], &t); o.text(x + 56.0, y + 33.0, 20.0, 0.0, w - wide - 72.0, ink, does(a, french));
                }
                _ => {
                    let loud = format!("{} %", s.speaker); let (mut back, mut ink) = (back, ink); if i.what == What::Loudspeaker && self.voice(s) != Speaker::Ready { ink = DIM; back[3] = 0.6; }
                    let (sign, name, v) = match i.what {
                        What::Loudspeaker => (31, say("Bruitages dans la manette", "Sound effects in the gamepad"), match self.voice(s) { Speaker::Ready if s.speaker == 0 => say("Non", "No"), Speaker::Ready => &loud, Speaker::Cable => say("Par câble USB seulement", "Only by USB cable"), Speaker::Never => say("Pas sur Mac", "Not on a Mac"), _ => say("Haut-parleur introuvable", "Loudspeaker not found") }),
                        What::Preset => (27, say("Disposition", "Layout"), if b.pad == Bindings::first(0).pad { say("D'origine (PS2)", "Original (PS2)") } else if b.pad == triggers() { say("Gâchettes : gaz et frein", "Triggers: gas and brake") } else { say("La mienne", "My own") }), What::Vibration => (28, say("Vibration", "Vibration"), if s.vibration { say("Oui", "Yes") } else { say("Non", "No") }),
                        What::Share => (29, say("Qui joue avec quoi", "Who plays with what"), [say("Automatique", "Automatic"), say("1 clavier, 2 manette", "1 keyboard, 2 gamepad"), say("1 manette, 2 clavier", "1 gamepad, 2 keyboard"), say("Un clavier pour deux", "One keyboard for two")][s.share]), _ => (30, say("Tout remettre", "Reset all"), say("comme au départ", "as at first")),
                    }; glow(o, 14.0); o.box_(x, y, w, h, 14.0, back); o.art(x + 14.0, y + 15.0, 40.0, 40.0, Art::Deed(sign), 1.0); o.text(x + 68.0, y + 30.0, 19.0, 0.0, w - 80.0, DIM, name); o.text(x + 68.0, y + 57.0, 24.0, 0.0, w - 80.0, ink, v);
                }
            }
        }
        if self.board { self.keyboard(o, b, &all[at], pulse, french); } else { self.gamepad(o, look, model.is_some(), &all[at], pulse); if model.is_none() { o.box_(-330.0, 470.0, 660.0, 96.0, 20.0, [0.03, 0.045, 0.09, 0.94]); o.text(0.0, 512.0, 28.0, 0.5, 620.0, YELLOW, say("Branche une manette : elle est reconnue toute seule", "Plug in a gamepad: it is recognised by itself")); o.text(0.0, 546.0, 20.0, 0.5, 620.0, DIM, "Xbox · PlayStation 3, 4, 5 · Nintendo Switch, Switch 2"); } }
        // what to do now, with the signs of what is in the player's hands
        if self.waiting > 0 {
            let name = match self.on { Some(What::Place(p)) => { let a = Self::action(s, self.player, p); if DOES.iter().any(|d| d.0 == a) { does(a, french) } else { say("Bouton libre", "Free button") } } Some(What::Action(a)) => does(a, french), _ => "" }; let t = format!("{name} : {}", if self.board { say("appuie sur la touche voulue", "press the key you want") } else { say("appuie sur le bouton voulu", "press the button you want") });
            o.box_(-460.0, 1004.0, 920.0, 58.0, 29.0, [0.45, 0.27 + 0.10 * pulse, 0.03, 1.0]); o.text(0.0, 1043.0, 27.0, 0.5, 880.0, [1.0; 4], &t); o.text(490.0, 1041.0, 20.0, 0.0, 420.0, DIM, say("Échap : garder comme avant", "Escape: leave it as it was"));
        } else {
            let mut x = -930.0; let mut one = |o: &mut Sheet, signs: &[usize], key: &str, t: &str| { if let Some(m) = model { for b in signs { o.art(x, 1010.0, 46.0, 46.0, Art::Button(m, *b as u8), 1.0); x += 52.0; } } else { let w = Sheet::width(20.0, key) + 26.0; o.box_(x, 1014.0, w, 38.0, 8.0, [0.30, 0.33, 0.40, 1.0]); o.text(x + w / 2.0, 1040.0, 20.0, 0.5, w, [1.0; 4], key); x += w + 6.0; } o.text(x + 6.0, 1041.0, 23.0, 0.0, 420.0, PALE, t); x += Sheet::width(23.0, t) + 46.0; };
            one(o, &[14], say("Entrée", "Enter"), say("Changer", "Change")); one(o, &[CROSS_PAD], "← ↑ ↓ →", say("Se déplacer", "Move")); if model.is_some() { one(o, &[10, 11], "", say("Manette ou clavier", "Gamepad or keyboard")); if Self::two(pads, s) { one(o, &[8, 9], "", say("Joueur 1 ou 2", "Player 1 or 2")); } } one(o, &[12], say("Échap", "Esc"), say("Retour", "Back"));
        }
    }
    fn gamepad(&self, o: &mut Sheet, m: Model, there: bool, on: &Item, pulse: f32) {
        let k = 2.0; let (p, rings) = places(m); let at = |b: usize| -> [f32; 2] { let [x, y] = if b == CROSS_PAD { [(p[4][0] + p[6][0]) / 2.0, (p[5][1] + p[7][1]) / 2.0] } else { p[b] }; [x * k, TOP + (y + ABOVE) * k] }; let size = |b: usize| match b { CROSS_PAD => rings[1], 16 | 17 | 1 | 2 => rings[0], 0 | 3 => rings[3], 4..8 => rings[1] * 0.42, 8..12 => 36.0, _ => rings[2] };
        o.art(-(200.0 + ROOM) * k, TOP - ROOM * k, (400.0 + 2.0 * ROOM) * k, (TALL + 2.0 * ROOM) * k, Art::Pad(m), if there { 1.0 } else { 0.5 });
        if there && let What::Place(b) = on.what { let q = at(b); let side = if on.at[0] < 0.0 { on.at[0] + on.at[2] } else { on.at[0] }; let y = on.at[1] + on.at[3] / 2.0; let c = [1.0, 0.83, 0.30, 0.6 + 0.4 * pulse]; let out = side + if side < 0.0 { 46.0 } else { -46.0 };
            match b { 1 | 2 | 15 => o.wire(&[[side, y], [q[0], y], q], size(b), c), 0 | 3 => { let over = (0..8).chain(12..16).map(|b| at(b)[1] - size(b)).fold(f32::MAX, f32::min) - 12.0; o.wire(&[[side, y], [out, y], [out, over], [q[0], over], q], size(b), c); } _ => o.wire(&[[side, y], [out, y], [out, q[1]], q], size(b), c) } } // each comes from where no other button is in its way
        for b in 0..16 { if self.now >> b & 1 != 0 { let q = at(b); let r = size(b) * if b >= 8 { 1.0 } else { 0.8 }; o.box_(q[0] - r, q[1] - r, r * 2.0, r * 2.0, r, [0.35, 0.95, 0.50, 0.45]); } }
    }
    fn keyboard(&self, o: &mut Sheet, b: &Bindings, on: &Item, pulse: f32, french: bool) {
        for (r, row) in BOARD.iter().enumerate() {
            let mut x = -930.0 + 2.0; let y = BOARD_TOP + r as f32 * ROW + if r > 0 { 8.0 } else { 0.0 };
            for &(w, code) in *row { // some are two rows high; Enter has a narrower foot
                let w = w as f32 * UNIT / 10.0; let (kx, kw, mut kh) = (x + 2.0, w - 4.0, ROW - 5.0); x += w; if code == 0 || (r == 3 && (code == 28 || code == 78)) || (r == 5 && code == 96) { continue; } let tall = matches!(code, 78 | 96); if tall { kh += ROW; } let foot = 12.0 * UNIT / 10.0 - 4.0; let used = (0..ACTIONS).find(|a| b.keys[*a].contains(&code)); let here = used.is_some() && on.what == What::Action(used.unwrap());
                if here { o.box_(kx - 4.0, y - 4.0, kw + 8.0, kh + 8.0, 13.0, [1.0, 0.83, 0.30, 0.55 + 0.45 * pulse]); } if code == 28 { if here { o.box_(kx + kw - foot - 4.0, y - 4.0, foot + 8.0, kh + ROW + 8.0, 13.0, [1.0, 0.83, 0.30, 0.55 + 0.45 * pulse]); } o.box_(kx + kw - foot, y, foot, kh + ROW, 10.0, [0.05, 0.06, 0.09, 1.0]); } o.box_(kx, y, kw, kh, 10.0, [0.05, 0.06, 0.09, 1.0]); let c = used.map_or([0.135, 0.155, 0.20, 1.0], hue); o.box_(kx + 2.0, y + 1.0, kw - 4.0, kh - 7.0, 8.0, c); if code == 28 { o.box_(kx + kw - foot + 2.0, y + 10.0, foot - 4.0, kh + ROW - 16.0, 8.0, [c[0] * 0.98, c[1] * 0.98, c[2] * 0.98, 1.0]); kh += ROW; } let t = label(code, french);
                if let Some(a) = used { o.art(kx + kw - 41.0, y + kh - 42.0, 34.0, 34.0, Art::Deed(a as u8), 1.0); o.text(kx + 9.0, y + 25.0, 20.0, 0.0, kw - 16.0, [1.0; 4], &t); } else { o.text(kx + 9.0, y + 25.0, 17.0, 0.0, kw - 16.0, [0.55, 0.60, 0.70, 1.0], &t); }
            }
        }
    }
}
/// What is written on a button, for a sentence.
pub fn button_name(m: Model, b: usize, french: bool) -> &'static str { match printed(m, b) { "" => match b { 4 => if french { "Haut" } else { "Up" }, 5 => if french { "Droite" } else { "Right" }, 6 => if french { "Bas" } else { "Down" }, 7 => if french { "Gauche" } else { "Left" }, 12 => "△", 13 => "○", 14 => "✕", _ => "□" }, t => t } }
