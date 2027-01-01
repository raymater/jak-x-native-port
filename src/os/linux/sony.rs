//! The light bar, the triggers and the fine vibrations of Sony's gamepads. The kernel's driver keeps the buttons and the plain vibration; these orders go
//! beside it, on a thread of their own because a write waits for the cable or the radio.
use crate::input::{gamepad::{Kind, Speaker}, haptics::{Haptics, Way}, sony::{LIGHTS, order}};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::mpsc::{Sender, channel};
/// The sound card of the same USB device.
fn card(hid: &str) -> Option<u32> {
    let usb = std::fs::canonicalize(hid).ok()?.parent()?.parent()?.to_path_buf();
    std::fs::read_dir(usb).ok()?.flatten().find_map(|i| std::fs::read_dir(i.path().join("sound")).ok()?.flatten().find_map(|c| c.file_name().to_str()?.strip_prefix("card")?.parse().ok()))
}
pub struct Extras { kind: Kind, radio: bool, post: Option<Sender<Vec<u8>>>, lamp: Option<String>, shown: Option<(usize, bool, bool, bool)>, voice: bool, seq: u8, haptics: Option<Haptics> }
impl Extras {
    /// None: a gamepad that has none of this.
    pub fn new(event: &str, kind: Kind, radio: bool) -> Option<Extras> {
        if !matches!(kind, Kind::Sixaxis | Kind::DualShock | Kind::DualSense) { return None; } let device = format!("/sys/class/input/{}/device/device", event.rsplit('/').next()?);
        let first = |dir: &str, end: &str| std::fs::read_dir(format!("{device}/{dir}")).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| n.ends_with(end));
        if kind == Kind::Sixaxis { return Some(Extras { kind, radio, post: None, lamp: first("leds", ":sony1").map(|n| format!("{device}/leds/{}", n.trim_end_matches('1'))), shown: None, voice: false, seq: 0, haptics: None }); } // its driver keeps the lamps and the motors in one order
        let open = || first("hidraw", "").and_then(|n| OpenOptions::new().write(true).open(format!("/dev/{n}")).ok()); let post = open().map(|mut f| { let (post, orders) = channel::<Vec<u8>>(); std::thread::spawn(move || for o in orders { if f.write_all(&o).is_err() { break; } }); post });
        let lamp = first("leds", ":rgb:indicator").map(|n| format!("{device}/leds/{n}")); Some(Extras { kind, radio, post, lamp, shown: None, voice: false, seq: 0, haptics: match (kind, radio) { (Kind::DualSense, false) => card(&device).map(|c| Way::Hands(format!("hw:{c},0"))), (Kind::DualShock, false) => card(&device).map(|c| Way::Card(format!("plughw:{c},0"))), (Kind::DualShock, true) => open().map(|mut f| Way::Radio(Box::new(move |r| f.write_all(r).is_ok()))), _ => None }.map(Haptics::new) })
    }
    pub fn report(&self) -> &'static str { if self.kind == Kind::Sixaxis { return ""; } if self.kind == Kind::DualShock { return if self.haptics.is_some() { ", light bar and loudspeaker" } else { ", light bar" }; } match (&self.post, &self.haptics) { (Some(_), Some(_)) => ", light bar, triggers and haptics", (Some(_), None) => ", light bar", (None, Some(_)) => ", haptics; no right to change its light", _ => "; no right to change its light" } }
    /// How loud the effects of the race are heard from it, up to 100; to be said before `show`.
    pub fn speak(&mut self, loud: u32) { self.voice = self.haptics.as_ref().is_some_and(|h| h.loud(loud)); }
    /// Whether its loudspeaker can be used.
    pub fn speaker(&self) -> Speaker { match (&self.haptics, self.kind) { (Some(h), _) if h.playing() => Speaker::Ready, (None, Kind::DualSense) if self.radio => Speaker::Cable, (_, Kind::DualSense | Kind::DualShock) => Speaker::Away, _ => Speaker::None } }
    pub fn show(&mut self, player: usize, race: bool) {
        let want = (player, race && self.kind == Kind::DualSense, self.haptics.as_ref().is_some_and(|h| h.playing()), self.voice); if self.shown == Some(want) { return; } let voice = match (self.voice, self.shown) { (true, _) => Some(true), (false, Some((.., true))) => Some(false), _ => None }; self.shown = Some(want); self.seq = (self.seq + 1) & 15;
        if let Some(p) = &self.post { let _ = p.send(order(self.kind, self.radio, (want.0, want.1), self.seq, None, voice)); return; }
        if self.kind == Kind::Sixaxis { if let Some(l) = &self.lamp { for i in 1..5 { let _ = std::fs::write(format!("{l}{i}/brightness"), if i == want.0 + 1 { "1" } else { "0" }); } } return; }
        if let Some(l) = &self.lamp { let [r, g, b] = LIGHTS[player & 1]; let _ = std::fs::write(format!("{l}/multi_intensity"), format!("{r} {g} {b}")); let _ = std::fs::write(format!("{l}/brightness"), "255"); }
    }
    /// Whether the game's own effects are felt.
    pub fn effects(&self, on: bool) { if let Some(h) = &self.haptics { h.effects(on); } }
    /// Strength of the two motors, if the haptic actuators play them: true.
    pub fn feel(&self, motors: [u16; 2]) -> bool { self.haptics.as_ref().is_some_and(|h| h.motors(motors)) }
}
impl Drop for Extras { fn drop(&mut self) { if let Some((p, race, _, voice)) = self.shown && (race || voice) { self.voice = false; self.show(p, false); } } } // leaves the triggers free, and the loudspeaker as it was
