//! Gamepads on Windows: those of the Xbox kind through XInput; Sony's directly, with their light, triggers and motors; the others by the description they give of themselves (HID).
use crate::core::locks::Hold;
use super::{CloseHandle, Handle, INVALID};
use crate::input::*;
use crate::input::{gamepad::{Kind, Model, Speaker}, haptics::{Haptics, Way as To}, nintendo, sony};
use crate::library;
use std::collections::BTreeSet;
use std::ffi::c_void;
use std::fs::File;
use std::io::Write;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock, mpsc::{Sender, channel}};
library!(XInput [c"xinput1_4.dll", c"xinput9_1_0.dll", c"xinput1_3.dll"] { fn XInputGetState(u32, *mut Report) -> u32; fn XInputSetState(u32, *const [u16; 2]) -> u32; });
#[repr(C)] #[derive(Default)] struct Report { turn: u32, buttons: u16, triggers: [u8; 2], sticks: [i16; 4] }
/// The numbers of an XInput gamepad: a call that Windows has had since its version 8, known by its place alone.
fn numbers(i: u32) -> Option<(u16, u16)> {
    #[repr(C)] #[derive(Default)] struct More { caps: [u32; 5], vendor: u16, product: u16, version: u16, rest: [u16; 5] } let l = super::open_library(&[c"xinput1_4.dll"])?;
    unsafe { let f = super::by_place(l, 108); if f.is_null() { return None; } let mut m = More::default(); let ok = std::mem::transmute::<*mut c_void, unsafe extern "system" fn(u32, u32, u32, *mut More) -> u32>(f)(1, i, 0, &mut m) == 0; (ok && m.vendor != 0).then_some((m.vendor, m.product)) }
}
/// Which one it is. Its driver sometimes gives all of them the same number (02ff); the names of those plugged in then tell, if they agree.
fn model(i: u32) -> Model {
    match numbers(i) { Some((0x45e, 0x2ff)) | None => {} Some(n) => return match Model::of(n.0, n.1) { Model::Other => Model::Xbox360, m => m } }
    let mut l: Vec<Model> = devices().iter().filter_map(|d| { let d = d.to_lowercase(); if !d.contains("ig_") { return None; } let hex = |k: &str| u16::from_str_radix(d.split(k).nth(1)?.trim_start_matches("02").get(..4)?, 16).ok(); Some(Model::of(hex("vid_").or(hex("vid&02")).unwrap_or(0x45e), hex("pid_").or(hex("pid&"))?)) }).collect(); l.dedup(); if let [m] = l[..] { m } else { Model::Xbox }
}
fn xinput() -> Option<&'static XInput> { static X: OnceLock<Option<XInput>> = OnceLock::new(); X.get_or_init(XInput::open).as_ref() }
use super::com::Guid;
#[repr(C)] #[derive(Clone, Copy)] struct Face { size: u32, kind: Guid, flags: u32, more: usize }
#[repr(C)] #[derive(Default)] struct Numbers { size: u32, vendor: u16, product: u16, version: u16 }
#[repr(C)] #[derive(Default)] struct Caps { usage: u16, page: u16, input: u16, output: u16, feature: u16, rest: [u16; 27] }
#[link(name = "setupapi")]
unsafe extern "system" {
    fn SetupDiGetClassDevsW(kind: *const Guid, e: *const u16, w: Handle, flags: u32) -> Handle; fn SetupDiEnumDeviceInterfaces(l: Handle, d: *const c_void, kind: *const Guid, i: u32, to: *mut Face) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(l: Handle, f: *const Face, to: *mut u32, n: u32, need: *mut u32, d: *mut c_void) -> i32; fn SetupDiDestroyDeviceInfoList(l: Handle) -> i32;
}
#[link(name = "hid")]
unsafe extern "system" {
    fn HidD_GetHidGuid(g: *mut Guid); fn HidD_GetAttributes(h: Handle, a: *mut Numbers) -> u8; fn HidD_GetPreparsedData(h: Handle, p: *mut *mut c_void) -> u8; fn HidD_FreePreparsedData(p: *mut c_void) -> u8; fn HidD_GetFeature(h: Handle, b: *mut u8, n: u32) -> u8; fn HidP_GetCaps(p: *mut c_void, c: *mut Caps) -> i32;
    fn HidP_GetUsages(kind: i32, page: u16, link: u16, list: *mut u16, n: *mut u32, p: *mut c_void, r: *const u8, size: u32) -> i32; fn HidP_GetUsageValue(kind: i32, page: u16, link: u16, usage: u16, v: *mut u32, p: *mut c_void, r: *const u8, size: u32) -> i32;
    fn HidP_GetValueCaps(kind: i32, list: *mut [u32; 18], n: *mut u16, p: *mut c_void) -> i32;
}
#[repr(C)] #[derive(Default)] struct Waiting { inner: [usize; 2], at: u64, bell: usize }
#[link(name = "kernel32")]
unsafe extern "system" { fn ReadFile(h: Handle, b: *mut u8, n: u32, got: *mut u32, o: *mut Waiting) -> i32; fn GetOverlappedResult(h: Handle, o: *mut Waiting, got: *mut u32, wait: i32) -> i32; fn CancelIo(h: Handle) -> i32; fn CreateEventW(a: *const c_void, manual: i32, on: i32, name: *const u16) -> Handle; }
/// Every device of the HID kind that is plugged in, by the name that opens it.
fn devices() -> Vec<String> { let mut g = Guid(0, 0, 0, [0; 8]); unsafe { HidD_GetHidGuid(&mut g); } faces(&g) }
fn faces(g: &Guid) -> Vec<String> {
    let mut v = vec![]; unsafe {
        let g = *g; let l = SetupDiGetClassDevsW(&g, null(), null_mut(), 0x12); if l == INVALID { return v; }
        for i in 0.. { let mut f = Face { size: std::mem::size_of::<Face>() as u32, kind: g, flags: 0, more: 0 }; if SetupDiEnumDeviceInterfaces(l, null(), &g, i, &mut f) == 0 { break; } let mut b = [0u32; 300]; b[0] = if cfg!(target_pointer_width = "64") { 8 } else { 6 }; if SetupDiGetDeviceInterfaceDetailW(l, &f, b.as_mut_ptr(), 1200, null_mut(), null_mut()) != 0 { let t = std::slice::from_raw_parts(b.as_ptr().add(1).cast::<u16>(), 590); v.push(String::from_utf16_lossy(t.split(|c| *c == 0).next().unwrap_or(&[]))); } }
        SetupDiDestroyDeviceInfoList(l);
    } v
}
/// Those known not to be gamepads: they are asked only once.
static OTHERS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// Those plugged in, looked for once per second on a thread of their own: Windows may take several milliseconds to answer.
static FOUND: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn list() -> impl Iterator<Item = String> {
    static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { std::thread::spawn(|| { super::name_thread("gamepads"); loop { let v = look(); *FOUND.hold() = v; std::thread::sleep(std::time::Duration::from_secs(1)); } }); }); FOUND.hold().clone().into_iter()
}
/// An XInput one also shows as a HID device, whose name says so.
fn look() -> Vec<String> {
    let mut v: Vec<String> = xinput().map_or(vec![], |x| (0..4).filter(|i| unsafe { (x.XInputGetState)(*i, &mut Report::default()) } == 0).map(|i| format!("xinput{i}")).collect()); let mut others = OTHERS.hold();
    for d in devices() { let n = d.to_lowercase(); if n.contains("ig_") || others.contains(&d) { continue; } if Hid::open(&d).is_some() { v.push(d); } else { others.insert(d); } } v
}
const PLAYS: [u16; 2] = [4, 5]; // what a joystick and a gamepad say they are
struct Hid { file: File, model: Model, kind: Kind, asks: Option<Arc<Mutex<Vec<u8>>>>, radio: bool, about: *mut c_void, size: usize, long: usize, room: Box<(Waiting, [u8; 1024])>, asked: bool, axes: Vec<(u16, i32, i32)> }
unsafe impl Send for Hid {}
impl Hid {
    fn open(path: &str) -> Option<Hid> {
        let f = File::options().access_mode(0xc000_0000).share_mode(3).custom_flags(0x4000_0000).open(path).ok()?; let h: Handle = f.as_raw_handle().cast(); let mut n = Numbers { size: 12, ..Default::default() }; let mut about = null_mut(); let mut c = Caps::default();
        unsafe {
            if HidD_GetAttributes(h, &mut n) == 0 || HidD_GetPreparsedData(h, &mut about) == 0 { return None; } HidP_GetCaps(about, &mut c); let mut model = Model::of(n.vendor, n.product); let kind = model.kind(); let size = c.input as usize;
            let mut axes = vec![]; let mut many = 32u16; let mut list = [[0u32; 18]; 32]; if HidP_GetValueCaps(0, list.as_mut_ptr(), &mut many, about) >= 0 { for l in &list[..many as usize] { let bits = l[4] >> 16; let (low, high) = (l[10] as i32, l[11] as i32); let high = if high <= low && bits > 0 && bits < 32 { (1i64 << bits) as i32 - 1 } else { high }; axes.push((l[14] as u16, low, high)); } }
            let bell = CreateEventW(null(), 1, 0, null()); let mut h = Hid { file: f, model, kind, asks: None, radio: matches!(kind, Kind::DualSense | Kind::DualShock) && size > 64, about, size, long: c.output as usize, room: Box::new((Waiting { bell: bell as usize, ..Default::default() }, [0; 1024])), asked: false, axes }; if c.page != 1 || !PLAYS.contains(&c.usage) || !(4..=1024).contains(&size) || path.to_lowercase().contains("&mi_03&col02") { return None; }
            if kind == Kind::Sixaxis { // Sony's driver, and DsHidMini in its manner: nothing comes by itself, the state is asked for, on a thread of its own because an answer takes a few milliseconds
                let raw: Handle = h.file.as_raw_handle().cast(); let ask = |k: u8| { let mut b = [0u8; 64]; b[0] = k; (HidD_GetFeature(raw, b.as_mut_ptr(), 64) != 0).then_some(b) }; if let Some(m) = ask(1).and_then(|b| sony::which(&b)) { model = m; h.model = model; } if ask(0xf2).is_none() { ask(0); }
                if ask(0).is_some_and(|b| b[1..].iter().any(|v| *v != 0)) { let now = Arc::new(Mutex::new(vec![])); let (seen, path) = (Arc::downgrade(&now), path.to_string()); h.asks = Some(now); std::thread::spawn(move || { super::name_thread("gamepad"); let Ok(f) = File::options().access_mode(0xc000_0000).share_mode(3).open(&path) else { return }; let raw: Handle = f.as_raw_handle().cast(); while let Some(n) = seen.upgrade() { let mut b = [0u8; 64]; if HidD_GetFeature(raw, b.as_mut_ptr(), 64) == 0 { *n.hold() = vec![0]; return; } b[1] = 1; *n.hold() = b[1..50].to_vec(); drop(n); std::thread::sleep(std::time::Duration::from_millis(3)); } }); }
            }
            if model == Model::Switch2Pro && !path.to_lowercase().contains("&ig_") && let Err(e) = wake() { eprintln!("[pad] could not start it: {e}"); }
            if h.radio { let mut b = [0u8; 64]; b[0] = if kind == Kind::DualSense { 5 } else { 2 }; HidD_GetFeature(h.file.as_raw_handle().cast(), b.as_mut_ptr(), if kind == Kind::DualSense { 41 } else { 37 }); } Some(h) // over Bluetooth it says everything only once this has been asked
        }
    }
    fn button(&self, r: &[u8], p: &mut PadState) {
        // the places most makers give them; a Switch controller names them from the bottom: B, A, Y, X
        const COMMON: [u16; 12] = [SQUARE, CROSS, CIRCLE, TRIANGLE, L1, R1, L2, R2, SELECT, START, L3, R3]; const SWITCH: [u16; 12] = [CROSS, CIRCLE, SQUARE, TRIANGLE, L1, R1, L2, R2, SELECT, START, L3, R3]; let map = if self.kind == Kind::Switch { SWITCH } else { COMMON };
        let mut l = [0u16; 64]; let mut n = 64; unsafe { if HidP_GetUsages(0, 9, 0, l.as_mut_ptr(), &mut n, self.about, r.as_ptr(), self.size as u32) < 0 { return; } } p.buttons = l[..n as usize].iter().filter_map(|u| map.get((*u as usize).wrapping_sub(1))).fold(0, |a, b| a | b);
        let value = |u: u16| -> Option<u8> { let (_, low, high) = self.axes.iter().copied().find(|a| a.0 == u)?; let mut v = 0u32; if unsafe { HidP_GetUsageValue(0, 1, 0, u, &mut v, self.about, r.as_ptr(), self.size as u32) } < 0 || high <= low { return None; } Some(((v as i64 - low as i64) * 255 / (high as i64 - low as i64)).clamp(0, 255) as u8) };
        for (u, to) in [(0x30, &mut p.lx), (0x31, &mut p.ly)] { if let Some(v) = value(u) { *to = v; } } let right = if self.kind == Kind::Switch || value(0x35).is_none() { [0x33, 0x34] } else { [0x32, 0x35] }; for (u, to) in right.into_iter().zip([&mut p.rx, &mut p.ry]) { if let Some(v) = value(u) { *to = v; } }
        let mut h = 0u32; if unsafe { HidP_GetUsageValue(0, 1, 0, 0x39, &mut h, self.about, r.as_ptr(), self.size as u32) } >= 0 { let low = self.axes.iter().find(|a| a.0 == 0x39).map_or(0, |a| a.1); let round = [UP, UP | RIGHT, RIGHT, RIGHT | DOWN, DOWN, DOWN | LEFT, LEFT, LEFT | UP]; p.buttons |= round.get((h as i32 - low) as usize).copied().unwrap_or(0); }
    }
    /// False: it is gone.
    fn read(&mut self, p: &mut PadState) -> bool {
        if let Some(a) = &self.asks { let r = a.hold(); if r.len() == 1 { return false; } if r.len() > 1 { sony::read_old(&r, p); } return true; }
        let h: Handle = self.file.as_raw_handle().cast(); for _ in 0..32 {
            let mut got = 0; let (w, b) = &mut *self.room; unsafe {
                if !self.asked { self.asked = true; if ReadFile(h, b.as_mut_ptr(), self.size as u32, null_mut(), w) == 0 && std::io::Error::last_os_error().raw_os_error() != Some(997) { self.asked = false; return false; } }
                if GetOverlappedResult(h, w, &mut got, 0) == 0 { return std::io::Error::last_os_error().raw_os_error() == Some(996) || { self.asked = false; false }; } // nothing new; or unplugged
            } self.asked = false; let r = b[..got as usize].to_vec(); match self.model { _ if matches!(self.kind, Kind::DualSense | Kind::DualShock) => { sony::read(self.kind, self.radio, &r, p); } Model::Switch2Pro if r.first() == Some(&9) => { nintendo::read(&r, p); } _ if self.kind == Kind::Sixaxis && self.size == 49 => { sony::read_old(&r, p); } _ => self.button(&r, p) }
        } true
    }
}
impl Drop for Hid { fn drop(&mut self) { unsafe { let h: Handle = self.file.as_raw_handle().cast(); if self.asked { CancelIo(h); GetOverlappedResult(h, &mut self.room.0, &mut 0, 1); } HidD_FreePreparsedData(self.about); CloseHandle(self.room.0.bell as Handle); } } }
library!(WinUsb [c"winusb.dll"] { fn WinUsb_Initialize(Handle, *mut Handle) -> i32; fn WinUsb_Free(Handle) -> i32; fn WinUsb_QueryPipe(Handle, u8, u8, *mut [u32; 3]) -> i32; fn WinUsb_SetPipePolicy(Handle, u8, u32, u32, *const u32) -> i32; fn WinUsb_WritePipe(Handle, u8, *const u8, u32, *mut u32, *mut c_void) -> i32; fn WinUsb_ReadPipe(Handle, u8, *mut u8, u32, *mut u32, *mut c_void) -> i32; });
#[link(name = "setupapi")]
unsafe extern "system" { fn SetupDiEnumDeviceInfo(l: Handle, i: u32, d: *mut Known) -> i32; fn SetupDiOpenDevRegKey(l: Handle, d: *const Known, scope: u32, profile: u32, kind: u32, access: u32) -> Handle; }
#[link(name = "advapi32")]
unsafe extern "system" { fn RegQueryValueExW(k: Handle, name: *const u16, r: *const u32, kind: *mut u32, to: *mut u16, n: *mut u32) -> i32; fn RegCloseKey(k: Handle) -> i32; }
#[link(name = "ole32")]
unsafe extern "system" { fn CLSIDFromString(t: *const u16, g: *mut Guid) -> i32; }
#[repr(C)] struct Known { size: u32, class: Guid, at: u32, more: usize }
/// Gives a Switch 2 Pro plugged in by cable the orders that make it speak, on its second channel, which Windows leaves to programs.
fn wake() -> Result<(), &'static str> {
    let u = WinUsb::open().ok_or("winusb.dll is not there")?; let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        let l = SetupDiGetClassDevsW(null(), wide("USB").as_ptr(), null_mut(), 6); if l == INVALID { return Err("no USB devices"); } let mut path = None;
        for i in 0.. {
            let mut d = Known { size: std::mem::size_of::<Known>() as u32, class: Guid(0, 0, 0, [0; 8]), at: 0, more: 0 }; if SetupDiEnumDeviceInfo(l, i, &mut d) == 0 { break; } let k = SetupDiOpenDevRegKey(l, &d, 1, 0, 1, 0x20019); if k == INVALID { continue; }
            let mut b = [0u16; 200]; let mut n = 398; let ok = ["DeviceInterfaceGUIDs", "DeviceInterfaceGUID"].iter().any(|v| { n = 398; RegQueryValueExW(k, wide(v).as_ptr(), null(), null_mut(), b.as_mut_ptr(), &mut n) == 0 }); RegCloseKey(k); let mut g = Guid(0, 0, 0, [0; 8]); if !ok || CLSIDFromString(b.as_ptr(), &mut g) != 0 { continue; }
            path = faces(&g).into_iter().find(|p| { let p = p.to_lowercase(); p.contains("vid_057e&pid_2069") && p.contains("mi_01") }); if path.is_some() { break; }
        }
        SetupDiDestroyDeviceInfoList(l); let f = File::options().access_mode(0xc000_0000).share_mode(3).custom_flags(0x4000_0000).open(path.ok_or("its second channel was not found")?).map_err(|_| "its second channel is taken")?;
        let mut h = null_mut(); if (u.WinUsb_Initialize)(f.as_raw_handle().cast(), &mut h) == 0 { return Err("its second channel does not open"); } let (mut to, mut from) = (2u8, 0x82u8); for i in 0..4 { let mut p = [0u32; 3]; if (u.WinUsb_QueryPipe)(h, 0, i, &mut p) != 0 { let id = (p[1] & 255) as u8; if id & 0x80 != 0 { from = id; } else { to = id; } } }
        for p in [to, from] { (u.WinUsb_SetPipePolicy)(h, p, 3, 4, &200); } let mut n = 0; let mut done = true; for o in nintendo::WAKE { done &= (u.WinUsb_WritePipe)(h, to, o.as_ptr(), o.len() as u32, &mut n, null_mut()) != 0; let mut a = [0u8; 64]; (u.WinUsb_ReadPipe)(h, from, a.as_mut_ptr(), 64, &mut n, null_mut()); } (u.WinUsb_Free)(h); if done { Ok(()) } else { Err("it refused an order") }
    }
}
enum Way { X(u32, Model), Hid(Hid) }
pub struct Device { way: Way, post: Option<Sender<Vec<u8>>>, haptics: Option<Haptics>, now: (usize, bool), shake: [u16; 2], seq: u8, shown: bool, voice: (bool, bool) } // voice: its loudspeaker is to be heard, and was at the last order
impl Device {
    /// None: not a gamepad.
    pub fn open(path: &str) -> Option<Device> {
        let way = match path.strip_prefix("xinput") { Some(i) => { let i = i.parse().ok()?; if unsafe { (xinput()?.XInputGetState)(i, &mut Report::default()) } != 0 { return None; } Way::X(i, model(i)) } None => Way::Hid(Hid::open(path)?) }; let mut d = Device { way, post: None, haptics: None, now: (0, false), shake: [0; 2], seq: 0, shown: false, voice: (false, false) };
        if let Way::Hid(h) = &d.way && matches!(h.kind, Kind::DualSense | Kind::DualShock | Kind::Sixaxis) { // orders on a thread of their own: a write waits for the cable or the radio
            let long = h.long; let open = || File::options().access_mode(0x4000_0000).share_mode(3).open(path); let whole = move |mut o: Vec<u8>| { if o.len() < long { o.resize(long, 0); } o }; // Windows takes no order shorter than the longest there is
            if let Ok(mut f) = open() { let (post, orders) = channel::<Vec<u8>>(); std::thread::spawn(move || for o in orders { if f.write_all(&whole(o)).is_err() { break; } }); d.post = Some(post); } d.haptics = match (h.kind, h.radio) { (Kind::DualSense, false) => Some(To::Hands("Wireless Controller".into())), (Kind::DualShock, false) => Some(To::Card("Wireless Controller".into())), (Kind::DualShock, true) => open().ok().map(|mut f| To::Radio(Box::new(move |r| f.write_all(&whole(r.to_vec())).is_ok()))), _ => None }.map(Haptics::new);
        }
        eprintln!("[pad] {path}, {}", d.model().name()); Some(d)
    }
    pub fn model(&self) -> Model { match &self.way { Way::X(_, m) => *m, Way::Hid(h) => h.model } }
    /// Brings its state up to date. False: it is gone.
    pub fn read(&mut self, p: &mut PadState) -> bool {
        match &mut self.way { Way::Hid(h) => h.read(p), Way::X(i, _) => {
            let mut r = Report::default(); if xinput().is_none_or(|x| unsafe { (x.XInputGetState)(*i, &mut r) } != 0) { return false; }
            p.buttons = [UP, DOWN, LEFT, RIGHT, START, SELECT, L3, R3, L1, R1, 0, 0, CROSS, CIRCLE, SQUARE, TRIANGLE].iter().enumerate().filter(|(i, _)| r.buttons >> i & 1 != 0).fold(0, |a, b| a | b.1); (p.l2, p.r2) = (r.triggers[0], r.triggers[1]); if p.l2 > 30 { p.buttons |= L2; } if p.r2 > 30 { p.buttons |= R2; }
            let [lx, ly, rx, ry] = r.sticks.map(|v| ((v as i32 + 32768) >> 8) as u8); (p.lx, p.ly, p.rx, p.ry) = (lx, 255 - ly, rx, 255 - ry); true
        } }
    }
    fn send(&mut self) { let Way::Hid(h) = &self.way else { return }; self.seq = (self.seq + 1) & 15; let alone = !self.haptics.as_ref().is_some_and(|h| h.feels()); let voice = match self.voice { (true, _) => Some(true), (false, true) => Some(false), _ => None }; self.voice.1 = self.voice.0; if let Some(p) = &self.post { if h.kind == Kind::Sixaxis { let _ = p.send(if h.asks.is_some() { if self.shake == [0; 2] { let _ = p.send(sony::order_driver(self.now.0, [0, 0]).to_vec()); let mut o = sony::order_driver(self.now.0, [0, 1]); (o[6], o[8]) = (0, 0); o.to_vec() } else { sony::order_driver(self.now.0, self.shake).to_vec() } } else { sony::order_old(self.now.0, self.shake).to_vec() }); return; } let _ = p.send(sony::order(h.kind, h.radio, self.now, self.seq, alone.then_some(self.shake), voice)); } }
    /// Whose it is, and whether a race is going on: the light bar and the triggers follow.
    pub fn belongs(&mut self, player: usize, race: bool, effects: bool, loud: u32) { if let Some(h) = &self.haptics { h.effects(effects); self.voice.0 = h.loud(loud); } if !self.shown || self.voice.0 != self.voice.1 || self.now != (player, race) { self.shown = true; self.now = (player, race); self.send(); } }
    /// Whether its own loudspeaker can be used.
    pub fn speaker(&self) -> Speaker { match (&self.way, &self.haptics) { (_, Some(h)) if h.playing() => Speaker::Ready, (Way::Hid(h), None) if h.kind == Kind::DualSense && h.radio => Speaker::Cable, (Way::Hid(h), _) if matches!(h.kind, Kind::DualSense | Kind::DualShock) => Speaker::Away, _ => Speaker::None } }
    /// The strengths of the large motor and of the small one. False: no motor, or not now.
    pub fn motors(&mut self, want: [u16; 2]) -> bool {
        if let Way::X(i, _) = self.way { return xinput().is_some_and(|x| unsafe { (x.XInputSetState)(i, &want) } == 0); } if self.haptics.as_ref().is_some_and(|h| h.motors(want)) { return true; } self.shake = want; self.send(); true
    }
}
impl Drop for Device { fn drop(&mut self) { self.now.1 = false; self.voice.0 = false; self.shake = [0; 2]; self.send(); } } // leaves the triggers free
