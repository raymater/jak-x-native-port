//! The screens, as Windows describes them, and their variable refresh rate: whether they have one, by what they say of themselves (EDID); whether it is
//! at work, by NVIDIA's driver (NVAPI). The other makers' drivers have no such question that is known for certain: it is then said not to be at work, which only
//! means that pictures take the way that never tears. HDR is told by Windows itself, from Windows 10 on.
use super::{Handle, library_symbol, open_library, setup};
use crate::video::rate::{Hdr, LEAST, Seen, Vrr, bright, described};
use std::ffi::{CString, c_void};
use std::ptr::{null, null_mut};
#[repr(C)] struct Info { size: u32, all: [i32; 4], work: [i32; 4], flags: u32, name: [u16; 32] }
#[repr(C)] struct Device { size: u32, name: [u16; 32], what: [u16; 128], state: u32, id: [u16; 128], key: [u16; 128] }
/// DEVMODEW, of which only a few numbers matter here: the width, the height and the frequency.
#[repr(C, align(4))] struct Mode { bytes: [u8; 220] }
impl Mode { fn number(&self, at: usize) -> u32 { u32::from_le_bytes(self.bytes[at..at + 4].try_into().unwrap()) } }
#[link(name = "user32")]
unsafe extern "system" {
    fn MonitorFromWindow(w: Handle, or: u32) -> Handle;
    fn GetMonitorInfoW(m: Handle, i: *mut Info) -> i32;
    fn EnumDisplayDevicesW(name: *const u16, which: u32, d: *mut Device, flags: u32) -> i32;
    fn EnumDisplaySettingsW(name: *const u16, which: u32, m: *mut Mode) -> i32;
    fn EnumDisplayMonitors(d: Handle, part: *const i32, f: extern "system" fn(Handle, Handle, *const i32, isize) -> i32, arg: isize) -> i32;
}
fn info(m: Handle) -> Option<Info> { let mut i = Info { size: 104, all: [0; 4], work: [0; 4], flags: 0, name: [0; 32] }; (unsafe { GetMonitorInfoW(m, &mut i) } != 0).then_some(i) }
/// The screen this window is on: left, top, right, bottom.
pub fn around(window: Handle) -> [i32; 4] { info(unsafe { MonitorFromWindow(window, 2) }).map_or([0, 0, 1920, 1080], |i| i.all) }
/// Windows cuts the frequency to a whole number: 59 stands for 59.94 and 119 for 119.88.
fn mode(m: Handle) -> Option<(u32, u32, f32)> { let i = info(m)?; let mut d = Mode { bytes: [0; 220] }; d.bytes[68] = 220; if unsafe { EnumDisplaySettingsW(i.name.as_ptr(), !0, &mut d) } == 0 { return None; } let hz = d.number(184); let hz = if matches!(hz, 23 | 29 | 59 | 119 | 239) { (hz + 1) as f32 / 1.001 } else if hz < 2 { 0.0 } else { hz as f32 }; Some((d.number(172), d.number(176), hz)) }
fn text(w: &[u16]) -> String { String::from_utf16_lossy(w.split(|c| *c == 0).next().unwrap_or(&[])) }
/// Where the registry keeps what a screen said of itself, from the name Windows gives its socket: \\?\DISPLAY#maker#place#{…}.
fn kept(path: &str) -> Option<String> { let mut p = path.strip_prefix("\\\\?\\")?.split('#'); let (kind, maker, place) = (p.next()?, p.next()?, p.next()?); Some(format!("SYSTEM\\CurrentControlSet\\Enum\\{kind}\\{maker}\\{place}\\Device Parameters")) }
/// The lowest pace of the screen on that monitor, if it has a variable refresh rate; the brightest it can be, if it can show HDR.
fn able(name: &[u16; 32]) -> (Option<f32>, Option<f32>) {
    let mut d = Device { size: size_of::<Device>() as u32, name: [0; 32], what: [0; 128], state: 0, id: [0; 128], key: [0; 128] }; (0..4).find_map(|i| { if unsafe { EnumDisplayDevicesW(name.as_ptr(), i, &mut d, 1) } == 0 || d.state & 1 == 0 { return None; } let e = setup::bytes(&kept(&text(&d.id))?, "EDID")?; Some((described(&e), bright(&e))) }).unwrap_or_default()
}
/// NVIDIA's own answers (NVAPI, public): is it at work on this screen? None: another maker's card, or an older driver.
struct Nvidia { number: unsafe extern "C" fn(*const i8, *mut u32) -> i32, look: unsafe extern "C" fn(u32, *mut [u32; 6]) -> i32 }
impl Nvidia {
    fn open() -> Option<Nvidia> {
        let l = open_library(&[if cfg!(target_pointer_width = "64") { c"nvapi64.dll" } else { c"nvapi.dll" }])?; let find = library_symbol(l, "nvapi_QueryInterface")?; let find = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32) -> *mut c_void>(find) }; let [begin, number, look] = [0x0150e828, 0xae457190, 0xdf8fda57].map(|i| unsafe { find(i) }); if begin.is_null() || number.is_null() || look.is_null() { return None; }
        unsafe { (std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> i32>(begin)() == 0).then(|| Nvidia { number: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*const i8, *mut u32) -> i32>(number), look: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32, *mut [u32; 6]) -> i32>(look) }) }
    }
    /// Can it be, and is it now?
    fn ask(&self, screen: &str) -> Option<(bool, bool)> { let n = CString::new(screen).ok()?; let mut id = 0; let mut v = [0x0001_0018u32, 0, 0, 0, 0, 0]; (unsafe { (self.number)(n.as_ptr().cast(), &mut id) == 0 && (self.look)(id, &mut v) == 0 }).then(|| (v[1] & 3 != 0, v[1] >> 4 & 1 != 0)) }
}
fn vrr(m: Handle, nvidia: Option<&Nvidia>, least: Option<f32>) -> Vrr { let said = info(m).and_then(|i| nvidia?.ask(&text(&i.name))); let (able, on) = said.unwrap_or_default(); Vrr { able: able || on || least.is_some(), on, least: least.filter(|l| *l > 0.0).unwrap_or(LEAST) } }
/// Every answer of `DisplayConfigGetDeviceInfo` begins so; what it says follows.
#[repr(C)] struct Question { kind: u32, size: u32, card: [u32; 2], id: u32, said: [u32; 16] }
fn hdr(screen: &[u16; 32], peak: Option<f32>) -> Hdr {
    if crate::settings::OLD { return Hdr::default(); } let none = Hdr::default(); let Some(l) = open_library(&[c"user32.dll"]) else { return none }; let [Some(size), Some(all), Some(ask)] = ["GetDisplayConfigBufferSizes", "QueryDisplayConfig", "DisplayConfigGetDeviceInfo"].map(|n| library_symbol(l, n)) else { return none };
    let (size, all, ask) = unsafe { (std::mem::transmute::<*mut c_void, unsafe extern "system" fn(u32, *mut u32, *mut u32) -> i32>(size), std::mem::transmute::<*mut c_void, unsafe extern "system" fn(u32, *mut u32, *mut [u32; 18], *mut u32, *mut [u64; 8], *mut u32) -> i32>(all), std::mem::transmute::<*mut c_void, unsafe extern "system" fn(*mut Question) -> i32>(ask)) };
    let (mut n, mut k) = (0, 0); if unsafe { size(2, &mut n, &mut k) } != 0 { return none; } let (mut ways, mut modes) = (vec![[0u32; 18]; n as usize], vec![[0u64; 8]; k as usize]); if unsafe { all(2, &mut n, ways.as_mut_ptr(), &mut k, modes.as_mut_ptr(), null_mut()) } != 0 { return none; } ways.truncate(n as usize); // from which card to which screen
    let put = |kind, size, card, id| { let mut q = Question { kind, size, card, id, said: [0; 16] }; (unsafe { ask(&mut q) } == 0).then_some(q.said) }; let same = |s: &[u32; 16]| (0..32).all(|i| (s[i / 2] >> (16 * (i & 1))) as u16 == screen[i] || s[..i / 2].iter().any(|v| v >> 16 == 0 || v & 0xffff == 0));
    let Some(w) = ways.iter().find(|w| put(1, 84, [w[0], w[1]], w[2]).is_some_and(|s| same(&s))) else { return none }; let to = |kind, size| put(kind, size, [w[5], w[6]], w[7]);
    let (able, on) = if let Some(s) = to(15, 36) { (s[0] & 16 != 0, s[3] == 2) } else if let Some(s) = to(9, 32) { (s[0] & 1 != 0 && peak.is_some() || s[0] & 7 == 3, s[0] & 7 == 3) } else { (false, false) }; // Windows 11 tells HDR and wide colours apart; before, the latter alone count as "enforced"
    Hdr { able: able || on, on, peak: peak.unwrap_or(0.0), white: to(11, 24).map_or(0.0, |s| s[0] as f32 * 0.08) }
}
/// Every screen in use.
pub fn screens() -> Vec<Seen> {
    extern "system" fn one(m: Handle, _: Handle, _: *const i32, to: isize) -> i32 { unsafe { (*(to as *mut Vec<Handle>)).push(m); } 1 } let mut v: Vec<Handle> = vec![]; super::window::real_sizes(); unsafe { EnumDisplayMonitors(null_mut(), null(), one, &raw mut v as isize); } let n = Nvidia::open();
    v.into_iter().filter_map(|h| { let m = mode(h)?; let name = info(h)?.name; let (least, peak) = able(&name); Some(Seen { w: m.0, h: m.1, hz: m.2, vrr: vrr(h, n.as_ref(), least), hdr: hdr(&name, peak) }) }).collect()
}
/// Asks again and again how many pictures per second the screen shows where the window is. seen: the last screen, its name, and what it said.
pub struct Rate { window: Handle, nvidia: Option<Nvidia>, seen: Option<(Handle, [u16; 32], (Option<f32>, Option<f32>))> }
impl Rate {
    pub fn new((_, window): crate::video::window::Place) -> Option<Rate> { Some(Rate { window: window as Handle, nvidia: Nvidia::open(), seen: None }) }
    /// None: no longer.
    pub fn ask(&mut self) -> Option<Option<(f32, Vrr, Hdr)>> {
        let m = unsafe { MonitorFromWindow(self.window, 2) }; if self.seen.is_none_or(|s| s.0 != m) { self.seen = info(m).map(|i| (m, i.name, able(&i.name))); } let Some((_, name, (least, peak))) = self.seen else { return Some(None) }; Some(mode(m).map(|m| m.2).filter(|v| *v > 0.0).map(|hz| (hz, vrr(m, self.nvidia.as_ref(), least), hdr(&name, peak))))
    }
}
