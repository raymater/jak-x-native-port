//! One Linux gamepad: its buttons and its common motors through the kernel's own description of it.
use crate::input::*;
use crate::input::gamepad::{Kind, Model, Speaker};
use super::sony::Extras;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
unsafe extern "C" { fn ioctl(fd: i32, request: u64, ...) -> i32; }
fn get(nr: u64, size: usize) -> u64 { 2 << 30 | (size as u64) << 16 | 0x45 << 8 | nr }
fn bytes<const N: usize>(f: &File, nr: u64) -> Option<[u8; N]> { let mut b = [0u8; N]; (unsafe { ioctl(f.as_raw_fd(), get(nr, N), b.as_mut_ptr()) } >= 0).then_some(b) }
fn int(b: &[u8], at: usize) -> i32 { i32::from_le_bytes(b[at..at + 4].try_into().unwrap()) }
/// Told by the system's description of the device (its keys, in words of 64 bits, the highest first). Opening every device to
/// ask would stop the game for a quarter of a second: the kernel takes about 12 ms to close each one.
fn is_gamepad(event: usize) -> bool {
    let of = |n: &str| std::fs::read_to_string(format!("/sys/class/input/event{event}/device/{n}")).unwrap_or_default(); has_key(&of("capabilities/key"), 0x130) && (!(of("id/vendor").trim() == "28de" && of("id/product").trim() == "11ff") || only_copies()) // Steam's copy of a real gamepad
}
/// On a Steam Deck, Steam keeps the built-in controls for itself as long as it runs: its copy of them is then all there is.
fn only_copies() -> bool { crate::body::mine().hand == Some(Model::SteamDeck) && !std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten().any(|e| { let of = |n: &str| std::fs::read_to_string(e.path().join("device").join(n)).unwrap_or_default(); of("id/vendor").trim() == "28de" && of("id/product").trim() == "1205" && has_key(&of("capabilities/key"), 0x130) }) }
fn has_key(words: &str, key: usize) -> bool { words.split_whitespace().rev().nth(key / 64).and_then(|w| u64::from_str_radix(w, 16).ok()).is_some_and(|w| w >> (key % 64) & 1 != 0) }
/// How this one reports its buttons and axes.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Layout { model: Model, kind: Kind, radio: bool, places: bool, old: bool, right: [u16; 2], travel: Option<[u16; 2]>, deck: bool } // deck: a Steam Deck as the kernel knows it, whose trackpads take the place of a cross; places: north and west are named by place; old: first Xbox firmware for Bluetooth; travel: axes of the two triggers
impl Layout {
    fn new(bus: u16, vendor: u16, product: u16, has: impl Fn(u16) -> bool) -> Layout {
        let model = Model::of(vendor, product); let kind = model.kind(); let radio = bus == 5;
        // Over Bluetooth an Xbox pad moves its right stick to the axes that are its triggers over USB
        let moved = has(9) && has(10); let right = if moved && has(2) && has(5) { [2, 5] } else { [3, 4] }; let deck = model == Model::SteamDeck && has(0x14) && has(0x15); let travel = if deck { Some([0x15, 0x14]) } else if moved { Some([10, 9]) } else if has(2) && has(5) { Some([2, 5]) } else { None };
        Layout { model, kind, radio, places: matches!(kind, Kind::Sixaxis | Kind::DualShock | Kind::DualSense | Kind::Switch), old: kind == Kind::Xbox && radio && product == 0x2e0, right, travel, deck }
    }
    fn event(&self, s: &mut PadState, axis: &[(i32, i32); 0x18], kind: u16, mut code: u16, value: i32) {
        let mut set = |b: u16, on: bool| if on { s.buttons |= b } else { s.buttons &= !b };
        if kind == 1 {
            if self.places { code = match code { 0x133 => 0x134, 0x134 => 0x133, c => c }; } if self.old { code = match code { 0x132 => 0x133, 0x133 => 0x134, 0x134 => 0x136, 0x135 => 0x137, 0x136 => 0x13a, 0x137 => 0x13b, 0x138 => 0x13d, 0x139 => 0x13e, c => c }; } if code == 158 && self.kind == Kind::Xbox { code = 0x13a; } // "back" key of some firmwares
            if self.travel.is_some() && (code == 0x138 || code == 0x139) { return; } // the travel says it better
            if let Some(c) = CODES.iter().find(|c| c.0 == code) { set(c.1, value != 0); }
        } else if kind == 3 && code < 0x18 {
            let (low, high) = axis[code as usize]; if high <= low || self.deck && matches!(code, 0x10 | 0x11) { return; } let v = ((value as i64 - low as i64) * 255 / (high as i64 - low as i64)).clamp(0, 255) as u8;
            if let Some([l, r]) = self.travel { if code == l { set(L2, v > 30); s.l2 = v; return; } if code == r { set(R2, v > 30); s.r2 = v; return; } }
            match code { 0 => s.lx = v, 1 => s.ly = v, c if c == self.right[0] => s.rx = v, c if c == self.right[1] => s.ry = v, 0x10 => { set(LEFT, value < 0); set(RIGHT, value > 0); } 0x11 => { set(UP, value < 0); set(DOWN, value > 0); } _ => {} }
        }
    }
}
/// By position, so an Xbox A or a Nintendo B is the console's cross.
const CODES: [(u16, u16); 16] = [(0x130, CROSS), (0x131, CIRCLE), (0x134, TRIANGLE), (0x133, SQUARE), (0x136, L1), (0x137, R1), (0x138, L2), (0x139, R2), (0x13a, SELECT), (0x13b, START), (0x13d, L3), (0x13e, R3), (0x220, UP), (0x221, DOWN), (0x222, LEFT), (0x223, RIGHT)];
/// An order to shake holds for so long (milliseconds) and is renewed in time: motors never outlive the game, nor a lost order.
const HOLD: u16 = 500;
fn event(kind: u16, code: u16, value: i32) -> [u8; 24] { let mut e = [0; 24]; e[16..18].copy_from_slice(&kind.to_le_bytes()); e[18..20].copy_from_slice(&code.to_le_bytes()); e[20..].copy_from_slice(&value.to_le_bytes()); e }
/// The names of those that are plugged in.
pub fn list() -> impl Iterator<Item = String> { (0..64).filter(|i| is_gamepad(*i)).map(|i| format!("/dev/input/event{i}")) }
/// What is read beside the kernel's description, from the raw reports: how hard the buttons of a DualShock 3 are pressed; everything, for a Switch 2 Pro that no driver looks after.
enum Side { Press(File), Whole(File) }
impl Side {
    fn new(event: &str, layout: &mut Layout) -> Option<Side> {
        let device = format!("/sys/class/input/{}/device/device", event.rsplit('/').next()?); let raw = || { let n = std::fs::read_dir(format!("{device}/hidraw")).ok()?.flatten().next()?.file_name(); let n = format!("/dev/{}", n.to_string_lossy()); let open = |w| OpenOptions::new().read(true).write(w).custom_flags(0o4000).open(&n).ok(); open(true).or_else(|| open(false)) };
        match layout.model {
            Model::DualShock3 => { let f = raw()?; let mut b = [0u8; 64]; b[0] = 1; if unsafe { ioctl(f.as_raw_fd(), 3 << 30 | 64 << 16 | 0x48 << 8 | 7, b.as_mut_ptr()) } > 0 && let Some(m) = crate::input::sony::which(&b) { layout.model = m; } Some(Side::Press(f)) } // HIDIOCGFEATURE
            Model::Switch2Pro if std::fs::read_link(format!("{device}/driver")).is_ok_and(|d| d.ends_with("hid-generic")) => { let f = raw()?; if !layout.radio && let Err(e) = wake(&device) { eprintln!("[pad] could not start it: {e}"); } Some(Side::Whole(f)) }
            _ => None,
        }
    }
    fn read(&mut self, p: &mut PadState) { let mut b = [0u8; 128]; loop { match self { Side::Press(f) => match f.read(&mut b) { Ok(n) if n > 0 => p.press = crate::input::sony::pressures(&b[..n]), _ => return }, Side::Whole(f) => match f.read(&mut b) { Ok(n) if n > 0 => { crate::input::nintendo::read(&b[..n], p); } _ => return } } } }
}
/// Gives a Switch 2 Pro plugged in by cable the orders that make it speak, on its second channel.
fn wake(device: &str) -> std::io::Result<()> {
    let bad = |t| std::io::Error::other(t); let hid = std::fs::canonicalize(device)?; let usb = hid.ancestors().find(|p| p.join("busnum").exists()).ok_or(bad("no USB device"))?; let n = |f: &str| -> std::io::Result<u32> { std::fs::read_to_string(usb.join(f))?.trim().parse().map_err(|_| bad("odd number")) };
    let f = OpenOptions::new().read(true).write(true).open(format!("/dev/bus/usb/{:03}/{:03}", n("busnum")?, n("devnum")?))?; let fd = f.as_raw_fd(); let second = std::fs::read_dir(usb)?.flatten().map(|e| e.path()).find(|p| p.to_string_lossy().ends_with(":1.1")).ok_or(bad("no second channel"))?;
    let (mut to, mut from) = (2u32, 0x82u32); for e in std::fs::read_dir(second)?.flatten() { if let Some(a) = e.file_name().to_string_lossy().strip_prefix("ep_").and_then(|a| u32::from_str_radix(a, 16).ok()) { if a & 0x80 != 0 { from = a; } else { to = a; } } }
    #[repr(C)] struct Bulk { end: u32, len: u32, wait: u32, data: *mut u8 } let one = 1u32; const BULK: u64 = 3 << 30 | 24 << 16 | 0x55 << 8 | 2; if unsafe { ioctl(fd, 2 << 30 | 4 << 16 | 0x55 << 8 | 15, &one) } < 0 { return Err(std::io::Error::last_os_error()); } // USBDEVFS_CLAIMINTERFACE
    for o in crate::input::nintendo::WAKE { let mut o = o.to_vec(); let b = Bulk { end: to, len: o.len() as u32, wait: 200, data: o.as_mut_ptr() }; if unsafe { ioctl(fd, BULK, &b) } < 0 { return Err(std::io::Error::last_os_error()); } let mut a = [0u8; 64]; let b = Bulk { end: from, len: 64, wait: 100, data: a.as_mut_ptr() }; unsafe { ioctl(fd, BULK, &b) }; }
    unsafe { ioctl(fd, 2 << 30 | 4 << 16 | 0x55 << 8 | 16, &one) }; Ok(())
}
pub struct Device { file: File, axis: [(i32, i32); 0x18], layout: Layout, effect: i16, extras: Option<Extras>, side: Option<Side> }
impl Device {
    /// None: not a gamepad.
    pub fn open(path: &str) -> Option<Device> {
        const FLAGS: i32 = 0o4000; // O_NONBLOCK
        let both = OpenOptions::new().read(true).write(true).custom_flags(FLAGS).open(path); let writes = both.is_ok();
        let f = both.or_else(|_| OpenOptions::new().read(true).custom_flags(FLAGS).open(path)).ok()?;
        if bytes::<96>(&f, 0x20 + 1).is_none_or(|k| k[0x130 / 8] & 1 == 0) { return None; }
        let name = bytes::<128>(&f, 6).map_or("gamepad".into(), |n| String::from_utf8_lossy(n.split(|c| *c == 0).next().unwrap()).into_owned());
        let axis = std::array::from_fn(|a| bytes::<24>(&f, 0x40 + a as u64).map_or((0, 0), |b| (int(&b, 4), int(&b, 8)))); let id = bytes::<8>(&f, 2).unwrap_or_default(); let id = |i: usize| u16::from_le_bytes([id[i], id[i + 1]]);
        let mut layout = Layout::new(id(0), id(2), id(4), |a| { let (low, high): (i32, i32) = axis[a as usize]; high > low }); let side = Side::new(path, &mut layout); let extras = Extras::new(path, layout.kind, layout.radio);
        eprintln!("[pad] {name} ({path}), {}{}{}{}", layout.model.name(), if layout.radio { ", Bluetooth" } else { "" }, if writes { "" } else { ", read only: no vibration" }, extras.as_ref().map_or("", |e| e.report()));
        Some(Device { file: f, axis, layout, effect: -1, extras, side })
    }
    pub fn model(&self) -> Model { self.layout.model }
    /// Brings its state up to date. False: it is gone.
    pub fn read(&mut self, state: &mut PadState) -> bool {
        let mut e = [0u8; 24];
        loop {
            match self.file.read(&mut e) { Ok(24) => {} Err(x) if x.kind() == ErrorKind::Interrupted => continue, Err(x) if x.kind() == ErrorKind::WouldBlock => { if let Some(s) = &mut self.side { s.read(state); } return true; } _ => return false }
            if !matches!(self.side, Some(Side::Whole(_))) { self.layout.event(state, &self.axis, u16::from_le_bytes([e[16], e[17]]), u16::from_le_bytes([e[18], e[19]]), int(&e, 20)); }
        }
    }
    /// Whose it is, and whether a race is going on: the light bar and the triggers follow.
    pub fn belongs(&mut self, player: usize, race: bool, effects: bool, loud: u32) { if let Some(x) = &mut self.extras { x.speak(loud); x.show(player, race); x.effects(effects); } }
    /// Whether its own loudspeaker can be used.
    pub fn speaker(&self) -> Speaker { self.extras.as_ref().map_or(Speaker::None, |x| x.speaker()) }
    /// The strengths of the large motor and of the small one. False: no motor, or not now.
    pub fn motors(&mut self, want: [u16; 2]) -> bool {
        if self.extras.as_ref().is_some_and(|x| x.feel(want)) { return true; } let f = &mut self.file;
        #[repr(C, align(8))] struct Effect([u8; 48]);
        let mut e = Effect([0; 48]); e.0[10..12].copy_from_slice(&HOLD.to_le_bytes()); e.0[..2].copy_from_slice(&0x50u16.to_le_bytes()); e.0[2..4].copy_from_slice(&self.effect.to_le_bytes());
        for (i, v) in want.iter().enumerate() { e.0[16 + i * 2..18 + i * 2].copy_from_slice(&v.to_le_bytes()); }
        if unsafe { ioctl(f.as_raw_fd(), 1 << 30 | 48 << 16 | 0x45 << 8 | 0x80, e.0.as_mut_ptr()) } < 0 { return false; }
        self.effect = i16::from_le_bytes([e.0[2], e.0[3]]); let done = f.write(&event(0x15, self.effect as u16, 1)).is_ok(); if !done { self.effect = -1; } done // a strength of nothing is played too: the driver then tells the motors, whatever it believes they do
    }
}
