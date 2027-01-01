//! One gamepad, whatever the system. It keeps its place when it is unplugged and plugged in again.
use super::*;
use crate::sys::pads::Device;
/// How it is talked to.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kind { #[default] Other, Xbox, Switch, Sixaxis, DualShock, DualSense }
/// Its own loudspeaker: there is none; can be used; only by cable; not found, or something else plays there; not on this system.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Speaker { #[default] None, Ready, Cable, Away, Never }
/// What it is exactly: its name, and how its buttons look.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Model { #[default] Other, Xbox360, Xbox, Elite, Elite2, SwitchPro, Switch2Pro, Sixaxis, DualShock3, DualShock4, DualSense, DualSenseEdge, /// The controls of the consoles that are computers held in the hands.
    SteamDeck, RogAlly, GpdWin4, LegionGo }
impl Model {
    pub const ALL: [Model; 16] = [Model::Other, Model::Xbox360, Model::Xbox, Model::Elite, Model::Elite2, Model::SwitchPro, Model::Switch2Pro, Model::Sixaxis, Model::DualShock3, Model::DualShock4, Model::DualSense, Model::DualSenseEdge, Model::SteamDeck, Model::RogAlly, Model::GpdWin4, Model::LegionGo];
    /// By the numbers every USB and Bluetooth device carries. A Sixaxis and a DualShock 3 have the same ones: see `sony::which`.
    pub fn of(vendor: u16, product: u16) -> Model {
        match (vendor, product) {
            (0x45e, 0x28e | 0x28f | 0x291 | 0x2a0 | 0x2a1 | 0x719) => Model::Xbox360, (0x45e, 0x2e3) => Model::Elite, (0x45e, 0xb00 | 0xb05 | 0xb22) => Model::Elite2, (0x45e, _) => Model::Xbox,
            (0x57e, 0x2069) => Model::Switch2Pro, (0x57e, _) => Model::SwitchPro, (0x54c, 0x268) => Model::DualShock3, (0x54c, 0x5c4 | 0x9cc | 0xba0) => Model::DualShock4, (0x54c, 0xce6) => Model::DualSense, (0x54c, 0xdf2) => Model::DualSenseEdge,
            (0x28de, 0x1205) => Model::SteamDeck, (0xb05, 0x1abe | 0x1b4c) => Model::RogAlly, (0x17ef, 0x6182..=0x6185 | 0x61eb..=0x61ee) | (0x1a86, 0xe310) => Model::LegionGo, _ => Model::Other,
        }
    }
    /// Such a console says that its own controls are an ordinary Xbox 360 gamepad: they are known by the computer they are part of.
    fn built_in(self, hand: Option<Model>) -> Model { if matches!(self, Model::Xbox360 | Model::Other) { hand.unwrap_or(self) } else { self } }
    /// The maker's own name for it.
    pub fn name(self) -> &'static str { ["Gamepad", "Xbox 360 Controller", "Xbox Wireless Controller", "Xbox One Elite Wireless Controller", "Xbox One Elite Wireless Controller Series 2", "Nintendo Switch Pro Controller", "Nintendo Switch 2 Pro Controller", "Sixaxis", "DualShock 3", "DualShock 4", "DualSense", "DualSense Edge", "Steam Deck", "ROG Ally X", "GPD Win 4", "Legion Go"][self as usize] }
    pub fn kind(self) -> Kind { match self { Model::Other => Kind::Other, Model::Xbox360 | Model::Xbox | Model::Elite | Model::Elite2 | Model::SteamDeck | Model::RogAlly | Model::GpdWin4 | Model::LegionGo => Kind::Xbox, Model::SwitchPro | Model::Switch2Pro => Kind::Switch, Model::Sixaxis | Model::DualShock3 => Kind::Sixaxis, Model::DualShock4 => Kind::DualShock, Model::DualSense | Model::DualSenseEdge => Kind::DualSense } }
}
/// When it is renewed (in pictures), and when the order to stop is said again: some gamepads miss one that follows another closely.
const RENEW: u32 = 12;
const AGAIN: [u32; 5] = [3, 8, 20, 60, 180];
#[derive(Default)]
pub struct Gamepad { device: Option<Device>, pub path: String, pub state: PadState, sent: [u16; 2], small: f32, wait: u32, age: u32 }
impl Gamepad {
    pub fn there(&self) -> bool { self.device.is_some() }
    pub fn model(&self) -> Option<Model> { self.device.as_ref().map(|d| d.model().built_in(crate::body::mine().hand)) }
    pub fn open(&mut self, path: &str) { if let Some(d) = Device::open(path) { *self = Gamepad { device: Some(d), path: path.into(), ..Default::default() }; } }
    pub fn update(&mut self) { if let Some(d) = &mut self.device && !d.read(&mut self.state) { eprintln!("[pad] gamepad disconnected ({})", self.path); self.device = None; self.state = PadState::default(); } }
    pub fn speaker(&self) -> Speaker { self.device.as_ref().map_or(Speaker::None, |d| d.speaker()) }
    /// Whose it is, and whether a race is going on: the light bar and the triggers follow. `effects`: they are felt; `loud`: how loud they are heard from it.
    pub fn belongs(&mut self, player: usize, race: bool, effects: bool, loud: u32) { if let Some(d) = &mut self.device { d.belongs(player, race, effects, loud); } }
    /// Once per picture: the small motor on or off, the strength of the large one. The console's small motor has a single speed
    /// and the game makes it weaker by switching it on and off; motors of today have speeds, so the average is given to them.
    pub fn rumble(&mut self, small: bool, large: u8) {
        if self.device.is_none() { return; } self.small += (small as u32 as f32 - self.small) * 0.3; if self.small < 0.02 { self.small = 0.0; } if !small && large == 0 && self.small < 0.15 { self.small = 0.0; }
        let want = [large as u16 * 257, ((self.small * 15.0).round() / 15.0 * 65535.0) as u16]; self.wait = self.wait.saturating_sub(1); self.age += 1; let due = if want == [0; 2] { AGAIN.contains(&self.age) } else { self.age >= RENEW }; if (want == self.sent && !due) || (self.wait > 0 && want != [0; 2]) { return; } self.motors(want);
    }
    pub fn still(&mut self) { self.small = 0.0; self.rumble(false, 0); }
    fn motors(&mut self, want: [u16; 2]) { self.wait = 2; if let Some(d) = &mut self.device && d.motors(want) { if want != self.sent || want != [0; 2] { self.age = 0; } self.sent = want; } } // refused: tried again
}
impl Drop for Gamepad {
    fn drop(&mut self) { if self.device.is_some() { for _ in 0..2 { self.motors([0; 2]); std::thread::sleep(std::time::Duration::from_millis(20)); } } }
}
