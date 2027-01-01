//! Gamepads on macOS, through the system's own service for them (GameController): those of the Xbox, PlayStation and Switch kinds. Their motors are moved by CoreHaptics.
use super::objc::*;
use crate::input::{gamepad::{Kind, Model, Speaker}, sony::LIGHTS, *};
use super::old::Old;
use crate::{class, msg};
use std::sync::OnceLock;
struct Names { left: usize, right: usize, strength: usize, control: usize, lasting: usize }
fn names() -> &'static Names { static N: OnceLock<Names> = OnceLock::new(); N.get_or_init(|| { let (g, h) = (framework("GameController"), framework("CoreHaptics")); let of = |l, n| constant(l, n) as usize; Names { left: of(g, "GCHapticsLocalityLeftHandle"), right: of(g, "GCHapticsLocalityRightHandle"), strength: of(h, "CHHapticEventParameterIDHapticIntensity"), control: of(h, "CHHapticDynamicParameterIDHapticIntensityControl"), lasting: of(h, "CHHapticEventTypeHapticContinuous") } }) }
fn controllers() -> Vec<Id> { names(); each(msg!(class!("GCController"), "controllers" => Id)).into_iter().filter(|c| !msg!(*c, "extendedGamepad" => Id).is_null()).collect() }
/// Those plugged in, each under a name that lasts as long as it does.
pub fn list() -> impl Iterator<Item = String> { let _p = Pool::new(); controllers().into_iter().map(|c| format!("controller-{:x}", c as usize)).chain(super::old::list()).collect::<Vec<_>>().into_iter() }
/// One motor, kept turning by an event without end whose strength is changed.
struct Motor { engine: Id, player: Id }
impl Motor {
    fn new(haptics: Id, place: usize) -> Option<Motor> {
        let n = names(); if place == 0 || n.strength == 0 { return None; } let engine = keep(msg!(haptics, "createEngineWithLocality:", Id = place as Id => Id)); if engine.is_null() { return None; } let mut e = NIL; let mut m = Motor { engine, player: NIL }; if msg!(engine, "startAndReturnError:", *mut Id = &mut e => i8) == 0 { return None; }
        let made = |c: Id| msg!(c, "alloc" => Id); let p = msg!(made(class!("CHHapticEventParameter")), "initWithParameterID:value:", Id = n.strength as Id, f32 = 1.0 => Id); let v = msg!(made(class!("CHHapticEvent")), "initWithEventType:parameters:relativeTime:duration:", Id = n.lasting as Id, Id = list_of(p), f64 = 0.0, f64 = f32::MAX as f64 => Id);
        let t = msg!(made(class!("CHHapticPattern")), "initWithEvents:parameters:error:", Id = list_of(v), Id = super::objc::list(&[]), *mut Id = &mut e => Id); if !t.is_null() { m.player = keep(msg!(engine, "createPlayerWithPattern:error:", Id = t, *mut Id = &mut e => Id)); } for o in [p, v, t] { drop_it(o); }
        if m.player.is_null() { return None; } m.turn(0.0); (msg!(m.player, "startAtTime:error:", f64 = 0.0, *mut Id = &mut e => i8) != 0).then(|| { m.turn(0.0); m })
    }
    fn turn(&self, v: f32) -> bool { let mut e = NIL; let p = msg!(msg!(class!("CHHapticDynamicParameter"), "alloc" => Id), "initWithParameterID:value:relativeTime:", Id = names().control as Id, f32 = v, f64 = 0.0 => Id); let r = msg!(self.player, "sendParameters:atTime:error:", Id = list_of(p), f64 = 0.0, *mut Id = &mut e => i8) != 0; drop_it(p); r }
}
impl Drop for Motor { fn drop(&mut self) { drop_it(self.player); msg!(self.engine, "stopWithCompletionHandler:", Id = NIL); drop_it(self.engine); } }
fn list_of(o: Id) -> Id { super::objc::list(&[o]) }
pub struct Device { c: Id, pad: Id, model: Model, old: Option<Old>, motors: Option<[Option<Motor>; 2]>, now: Option<(usize, bool)> }
impl Device {
    /// None: not a gamepad.
    pub fn open(path: &str) -> Option<Device> {
        if path.starts_with("old-") { let o = Old::open(path)?; eprintln!("[pad] {path}, {}", o.model.name()); return Some(Device { c: NIL, pad: NIL, model: o.model, old: Some(o), motors: None, now: None }); }
        let _p = Pool::new(); let c = controllers().into_iter().find(|c| format!("controller-{:x}", *c as usize) == path)?; let n = read(msg!(c, "productCategory" => Id)); let l = format!("{n} {}", read(msg!(c, "vendorName" => Id))).to_lowercase(); let has = |a: &str| l.contains(a);
        let model = if has("dualsense") { if has("edge") { Model::DualSenseEdge } else { Model::DualSense } } else if has("dualshock") { Model::DualShock4 } else if has("elite") { if has("one elite") && !has("series 2") { Model::Elite } else { Model::Elite2 } } else if has("360") { Model::Xbox360 } else if has("xbox") { Model::Xbox } else if has("switch 2") { Model::Switch2Pro } else if has("switch") || has("joy-con") || has("pro controller") { Model::SwitchPro } else { Model::Other };
        eprintln!("[pad] {n}, {}", model.name()); Some(Device { c: keep(c), pad: keep(msg!(c, "extendedGamepad" => Id)), model, old: None, motors: None, now: None })
    }
    pub fn model(&self) -> Model { self.model }
    /// Brings its state up to date. False: it is gone.
    pub fn read(&mut self, p: &mut PadState) -> bool {
        if let Some(o) = &mut self.old { return o.read(p); } let _p = Pool::new(); if !controllers().contains(&self.c) { return false; } let part = |n: Id| -> f32 { if n.is_null() { 0.0 } else { msg!(n, "value" => f32) } }; let g = self.pad;
        let (cross, sticks) = (msg!(g, "dpad" => Id), [msg!(g, "leftThumbstick" => Id), msg!(g, "rightThumbstick" => Id)]);
        let all = [(msg!(g, "buttonA" => Id), CROSS), (msg!(g, "buttonB" => Id), CIRCLE), (msg!(g, "buttonX" => Id), SQUARE), (msg!(g, "buttonY" => Id), TRIANGLE), (msg!(g, "leftShoulder" => Id), L1), (msg!(g, "rightShoulder" => Id), R1), (msg!(g, "buttonMenu" => Id), START), (msg!(g, "buttonOptions" => Id), SELECT), (msg!(g, "leftThumbstickButton" => Id), L3), (msg!(g, "rightThumbstickButton" => Id), R3),
            (msg!(cross, "up" => Id), UP), (msg!(cross, "down" => Id), DOWN), (msg!(cross, "left" => Id), LEFT), (msg!(cross, "right" => Id), RIGHT)]; p.buttons = all.into_iter().filter(|(b, _)| part(*b) > 0.5).fold(0, |a, b| a | b.1);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8; (p.l2, p.r2) = (byte(part(msg!(g, "leftTrigger" => Id))), byte(part(msg!(g, "rightTrigger" => Id)))); if p.l2 > 30 { p.buttons |= L2; } if p.r2 > 30 { p.buttons |= R2; }
        let [x, y, u, v] = [sticks[0], sticks[1]].map(|s| [part(msg!(s, "xAxis" => Id)), -part(msg!(s, "yAxis" => Id))]).as_flattened().try_into().unwrap(); let axis = |v: f32| ((v + 1.0) * 127.5).round().clamp(0.0, 255.0) as u8; (p.lx, p.ly, p.rx, p.ry) = (axis(x), axis(y), axis(u), axis(v)); true
    }
    /// Whose it is, and whether a race is going on: the light bar and the triggers follow.
    pub fn belongs(&mut self, player: usize, race: bool, _: bool, _: u32) {
        if self.now == Some((player, race)) { return; } self.now = Some((player, race)); if let Some(o) = &mut self.old { o.belongs(player); return; } let _p = Pool::new(); let light = msg!(self.c, "light" => Id);
        if !light.is_null() { let [r, g, b] = LIGHTS[player & 1].map(|v| v as f32 / 255.0); let c = msg!(msg!(class!("GCColor"), "alloc" => Id), "initWithRed:green:blue:", f32 = r, f32 = g, f32 = b => Id); msg!(light, "setColor:", Id = c); drop_it(c); }
        if self.model.kind() == Kind::DualSense { // a click like that of a pump on the right, for the turbo; resistance from a third of the travel on, on the left: as everywhere else
            for (t, click) in [(msg!(self.pad, "rightTrigger" => Id), true), (msg!(self.pad, "leftTrigger" => Id), false)] { if !race { msg!(t, "setModeOff"); } else if click { msg!(t, "setModeWeaponWithStartPosition:endPosition:resistiveStrength:", f32 = 0.33, f32 = 0.66, f32 = 0.6); } else { msg!(t, "setModeFeedbackWithStartPosition:resistiveStrength:", f32 = 0.33, f32 = 0.3); } }
        }
    }
    /// The system keeps its loudspeaker for itself.
    pub fn speaker(&self) -> Speaker { if matches!(self.model.kind(), Kind::DualShock | Kind::DualSense) { Speaker::Never } else { Speaker::None } }
    /// The strengths of the large motor and of the small one. False: no motor, or not now.
    pub fn motors(&mut self, want: [u16; 2]) -> bool {
        if let Some(o) = &mut self.old { return o.motors(want); } let _p = Pool::new(); let c = self.c; let m = self.motors.get_or_insert_with(|| { let h = msg!(c, "haptics" => Id); if h.is_null() { return [None, None]; } let n = names(); [n.left, n.right].map(|p| Motor::new(h, p)) });
        let mut any = false; for (m, v) in m.iter_mut().zip(want) { if let Some(o) = m { if o.turn(v as f32 / 65535.0) { any = true; } else { *m = None; } } } any
    }
}
impl Drop for Device { fn drop(&mut self) { let _p = Pool::new(); if let Some((p, true)) = self.now { self.belongs(p, false, false, 0); } self.motors = None; drop_it(self.pad); drop_it(self.c); } } // leaves the triggers free
