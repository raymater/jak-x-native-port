//! State of one DualShock 2 as the console reads it, fed by a gamepad, the window's keyboard or a test script.
pub mod gamepad;
pub mod haptics;
pub mod keys;
pub mod nintendo;
pub mod sbc;
pub mod sony;
use crate::core::stop::{env, number};
use crate::stop;
use crate::signs::Signs;
use gamepad::Gamepad;
use keys::{Bindings, Keyboard};
pub const SELECT: u16 = 1;
pub const L3: u16 = 2;
pub const R3: u16 = 4;
pub const START: u16 = 8;
pub const UP: u16 = 0x10;
pub const RIGHT: u16 = 0x20;
pub const DOWN: u16 = 0x40;
pub const LEFT: u16 = 0x80;
pub const L2: u16 = 0x100;
pub const R2: u16 = 0x200;
pub const L1: u16 = 0x400;
pub const R1: u16 = 0x800;
pub const TRIANGLE: u16 = 0x1000;
pub const CIRCLE: u16 = 0x2000;
pub const CROSS: u16 = 0x4000;
pub const SQUARE: u16 = 0x8000;
/// Buttons by bit number, as scripts name them.
pub const NAMES: [&str; 16] = ["select", "l3", "r3", "start", "up", "right", "down", "left", "l2", "r2", "l1", "r1", "triangle", "circle", "cross", "square"];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PadState { pub buttons: u16, pub rx: u8, pub ry: u8, pub lx: u8, pub ly: u8, pub l2: u8, pub r2: u8, pub press: [u8; 16] } // l2, r2: analog travel, used as pressure; press: how hard each button is pressed, by bit number, where the gamepad says it (Sixaxis, DualShock 3)
impl Default for PadState { fn default() -> Self { PadState { buttons: 0, rx: 128, ry: 128, lx: 128, ly: 128, l2: 0, r2: 0, press: [0; 16] } } }
impl PadState {
    /// Controller wire format: buttons (0 = pressed), sticks, 12 pressures.
    pub fn raw(&self) -> [u8; 18] {
        let [a, b] = (!self.buttons).to_le_bytes(); let mut o = [0; 18]; o[..6].copy_from_slice(&[a, b, self.rx, self.ry, self.lx, self.ly]);
        for (i, k) in [RIGHT, LEFT, UP, DOWN, TRIANGLE, CIRCLE, CROSS, SQUARE, L1, R1, L2, R2].into_iter().enumerate() { // the disc's driver keeps pressure non-zero exactly while the button is down
            let p = match (k, self.press[k.trailing_zeros() as usize]) { (L2, _) if self.l2 != 0 => self.l2, (R2, _) if self.r2 != 0 => self.r2, (_, 0) => 255, (_, p) => p }; if self.buttons & k != 0 { o[6 + i] = p; }
        }
        o
    }
}
/// Who plays with what: its name in the settings file, then for each player whether the keyboard is theirs, and which gamepad.
pub struct Share { pub name: &'static str, pub board: [bool; 2], pub pad: [Option<usize>; 2] }
pub const SHARES: [Share; 4] = [
    Share { name: "auto", board: [true, false], pad: [Some(0), Some(1)] }, Share { name: "clavier-manette", board: [true, false], pad: [None, Some(0)] },
    Share { name: "manette-clavier", board: [false, true], pad: [Some(0), None] }, Share { name: "clavier-clavier", board: [true, true], pad: [None, None] },
];
struct Step { from: u64, to: u64, buttons: u16, player: u32 }
pub struct Input {
    script: Option<Vec<Step>>, second: bool, remote: Option<(String, usize)>, // remote: PS2RT_REMOTE, a file whose new lines are buttons to press now, for a test that watches what it does
    typing: [bool; 2],                           // the last thing each player used was the keyboard
    pub vibration: bool, pub speaker: u32, idle: [u32; 2], pub share: usize,       // who plays with what: a place in SHARES
    pub bindings: [Bindings; 2], pub board: Keyboard,
    pub menu: bool,                              // a menu is on screen: Enter accepts and Escape goes back
    pub race: bool, pub quiet: bool,             // cars are on a track; nothing may shake: the game is paused, or its menus are up
    want: [(bool, u8); 2],                       // the motors the game asks for: it leaves them as they are when it pauses
    pads: [Gamepad; 2], named: Vec<String>, wait: i32, pub typed: String, // typed: letters from the remote file; named: PS2RT_PADS, the only gamepads to use; they are also made to shake while a script plays
}
/// A gamepad that nobody has touched for so many pictures is on a table: no sound comes out of it.
const IDLE: u32 = 3600;
impl Default for Input { fn default() -> Self { Self::new() } }
impl Input {
    pub fn new() -> Input {
        // PS2RT_INPUT="millions-of-cycles:button+button,...": each step is held for six pictures, or as long as "from-to:" says; "2/button" is for the second controller
        let mut second = false;
        let script = env("PS2RT_INPUT").map(|t| t.split(',').filter(|s| !s.is_empty()).map(|s| {
            let Some((when, what)) = s.split_once(':') else { stop!("PS2RT_INPUT: expected <millions>:<buttons>") }; let from = number(when) * 1000000; let to = when.split_once('-').map_or(from + 6 * 4920120, |w| number(w.1) * 1000000); let mut step = Step { from, to, buttons: 0, player: 0 };
            for w in what.split('+') { let w = match w.strip_prefix("2/") { Some(w) => { step.player = 1; second = true; w } None => w }; match NAMES.iter().position(|n| *n == w) { Some(b) => step.buttons |= 1 << b, None => stop!("PS2RT_INPUT: unknown button {w}") } }
            step
        }).collect());
        Input { script, second, remote: env("PS2RT_REMOTE").map(|p| (p, 0)), typing: [false; 2], vibration: true, speaker: 0, idle: [u32::MAX; 2], share: 0, bindings: [0, 1].map(Bindings::first), board: Keyboard::default(), menu: false, race: false, quiet: true, want: Default::default(), pads: Default::default(), typed: String::new(), named: env("PS2RT_PADS").map_or(vec![], |t| t.split(',').map(String::from).collect()), wait: 0 }
    }
    fn pad(&self, player: u32) -> Option<&Gamepad> { SHARES[self.share].pad[player as usize].map(|i| &self.pads[i]).filter(|p| p.there()) }
    /// The first player keeps the keyboard as long as their gamepad is not there: otherwise nobody could use the menus.
    fn hears(&self, player: u32) -> bool { SHARES[self.share].board[player as usize] || (player == 0 && self.pad(0).is_none()) }
    /// What gamepad `i` is, if it is plugged in.
    pub fn model(&self, i: usize) -> Option<gamepad::Model> { self.pads[i].model() }
    /// Whether the loudspeaker of gamepad `i` can be used.
    pub fn voice(&self, i: usize) -> gamepad::Speaker { self.pads[i].speaker() }
    /// What the game's messages must call the buttons for each player: those of what they used last. None while a script plays: the console's own.
    pub fn signs(&self, french: bool, split: bool) -> Option<Signs> {
        let forced = env("PS2RT_SIGNS"); if self.script.is_some() && forced.is_none() { return None; } let forced = forced.map(|n| (n.clone(), gamepad::Model::ALL.into_iter().find(|m| m.name().replace(' ', "").eq_ignore_ascii_case(&n.replace(' ', "")))));
        let of = [0, 1].map(|i| { let held = match &forced { Some((_, m)) => *m, None => self.pad(i as u32).and_then(|p| p.model()).filter(|_| !self.typing[i]) }; crate::signs::signs(held, &self.bindings[i], self.menu, i == 0 || !self.hears(0), french) }); Some(Signs { of, split })
    }
    /// The first controller is always there: the keyboard acts for it.
    pub fn present(&self, player: u32) -> bool { player == 0 || (player == 1 && if self.script.is_some() { self.second } else { self.hears(1) || self.pad(1).is_some() }) }
    fn search(&mut self) { // looks once a second for gamepads that have been plugged in
        if !self.named.is_empty() { for (p, n) in self.pads.iter_mut().zip(&self.named) { if !p.there() { p.open(n); } } return; }
        for p in crate::sys::pads::list() { let Some(k) = self.pads.iter().position(|p| !p.there()) else { return }; if !self.pads.iter().any(|o| o.there() && o.path == p) { self.pads[k].open(&p); } }
    }
    /// New lines of the remote file: "cross", or "left+cross 30" to hold for that many pictures.
    pub fn listen(&mut self, cycles: u64) {
        let Some((path, seen)) = &mut self.remote else { return }; let Ok(t) = std::fs::read_to_string(&*path) else { return }; let new = t.get(*seen..).unwrap_or(""); let Some(end) = new.rfind('\n') else { return }; let new = new[..end].to_string(); *seen += end + 1; let mut from = cycles;
        for l in new.lines() { if let Some(t) = l.strip_prefix('=') { self.typed += t; continue; } let mut w = l.split_whitespace(); let Some(what) = w.next() else { continue }; let n = w.next().map_or(5, number); let (player, what) = what.strip_prefix("2/").map_or((0, what), |w| (1, w)); let buttons = what.split('+').filter_map(|w| NAMES.iter().position(|n| *n == w)).fold(0, |a, b| a | 1 << b); self.script.get_or_insert_default().push(Step { from, to: from + n * 4920120, buttons, player }); from += (n + 12) * 4920120; }
    }
    /// A test plays.
    pub fn scripted(&self) -> bool { self.script.is_some() }
    /// Brings the gamepads up to date; once per picture.
    pub fn update(&mut self) {
        if self.script.is_some() && self.named.is_empty() { return; } self.wait -= 1; if self.wait <= 0 { self.wait = 60; if self.pads.iter().any(|p| !p.there()) { self.search(); } }
        for p in &mut self.pads { p.update(); } self.feel();
        for i in 0..2 { let s = self.pad(i as u32).map_or(PadState::default(), |g| g.state); let away = |v: u8| v.abs_diff(128) > 50; if s.buttons != 0 || [s.lx, s.ly, s.rx, s.ry].into_iter().any(away) { self.typing[i] = false; } else if self.hears(i as u32) && self.board.used(&self.bindings[i]) { self.typing[i] = true; } }
    }
    /// What is held on gamepad `i`, by place on the pad, before the player's own arrangement.
    pub fn physical(&self, i: usize) -> PadState { self.pads[i].state }
    pub fn read(&mut self, player: u32, cycles: u64) -> PadState {
        if player > 1 { return PadState::default(); }
        if let Some(s) = &self.script { let mut p = PadState::default(); for s in s { if s.player == player && cycles >= s.from && cycles < s.to { p.buttons |= s.buttons; } } return p; }
        let (me, other) = (player as usize, 1 - player); let held = self.pad(player).map_or(PadState::default(), |g| g.state); let mut p = if self.menu { held } else { self.bindings[me].arrange(held) }; // in menus the buttons are where everyone expects them, whatever the arrangement for driving
        if self.hears(player) { let shared = self.hears(other); self.board.apply(&self.bindings[me], self.menu, player == 0 || !shared, shared.then(|| &self.bindings[other as usize]), &mut p); } p
    }
    /// What the game asks of the motors; felt at the next picture.
    pub fn rumble(&mut self, player: u32, small: bool, large: u8) { if let Some(w) = self.want.get_mut(player as usize) { *w = (small, large); } }
    fn owner(&self, i: usize) -> usize { SHARES[self.share].pad.iter().position(|p| *p == Some(i)).unwrap_or(i) }
    /// What gamepad `i` is made to feel now.
    pub fn felt(&self, i: usize) -> (bool, u8) { if self.quiet || !self.vibration || SHARES[self.share].pad[self.owner(i)] != Some(i) { (false, 0) } else { self.want[self.owner(i)] } }
    fn feel(&mut self) {
        for i in 0..2 { let (player, (small, large), on) = (self.owner(i), self.felt(i), self.vibration && !self.quiet); let race = self.race && !self.quiet; let mine = SHARES[self.share].pad[player] == Some(i); let p = &mut self.pads[i]; if !p.there() { continue; } let s = p.state; if s.buttons != 0 || [s.lx, s.ly, s.rx, s.ry].iter().any(|v| v.abs_diff(128) > 50) { self.idle[i] = 0; } else { self.idle[i] = self.idle[i].saturating_add(1); } // nobody holds it: it stays quiet
            p.belongs(player, race, on, if race && mine && self.idle[i] < IDLE { self.speaker } else { 0 }); if on { p.rumble(small, large); } else { p.still(); } }
    }
}
