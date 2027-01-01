//! The screens, as macOS describes them.
use super::objc::{Id, drop_it, each, framework, text};
use crate::core::locks::Hold;
use crate::video::rate::{Hdr, Seen, Vrr};
use crate::{class, msg, name};
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}};
/// The rate of the screen where the window is. Only the thread of the window may ask for it: it writes it here.
pub static HERE: AtomicU32 = AtomicU32::new(0);
/// Does the window fill its screen? Only then do its pictures go straight there.
pub static FILLS: AtomicBool = AtomicBool::new(false);
/// The number of each screen and its variable refresh rate (ProMotion, Adaptive-Sync) and HDR, written by the same thread; the first is the one where the window is.
static PACES: Mutex<Vec<(u32, Vrr, Hdr)>> = Mutex::new(vec![]);
/// Such a screen has a shortest and a longest time between two pictures (macOS 12).
fn pace(s: Id) -> Vrr { let told = msg!(s, "respondsToSelector:", Id = name!("maximumRefreshInterval") => i8) != 0; if !told { return Vrr::default(); } let (short, long) = (msg!(s, "minimumRefreshInterval" => f64), msg!(s, "maximumRefreshInterval" => f64)); let able = short > 0.0 && long > short * 1.05; Vrr { able, on: false, least: if able { (1.0 / long) as f32 } else { 0.0 } } }
/// How many times brighter than the white of ordinary programs the screen can be (macOS 10.15); 1 when the player has switched HDR off for it. White counts for 100 here: only the share matters.
fn light(s: Id) -> Hdr { let told = msg!(s, "respondsToSelector:", Id = name!("maximumPotentialExtendedDynamicRangeColorComponentValue") => i8) != 0; let v = if told { msg!(s, "maximumPotentialExtendedDynamicRangeColorComponentValue" => f64) } else { 1.0 }; Hdr { able: v > 1.05, on: v > 1.05, peak: v as f32 * 100.0, white: 100.0 } }
pub fn look(here: Id) {
    let number = |s: Id| msg!(msg!(msg!(s, "deviceDescription" => Id), "objectForKey:", Id = text("NSScreenNumber") => Id), "unsignedIntValue" => u32); let mut v: Vec<_> = if here.is_null() { vec![] } else { vec![(number(here), pace(here), light(here))] }; for s in each(msg!(class!("NSScreen"), "screens" => Id)) { v.push((number(s), pace(s), light(s))); } *PACES.hold() = v;
}
crate::library!(Displays [c"/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics"] { fn CGGetActiveDisplayList(u32, *mut u32, *mut u32) -> i32; fn CGDisplayCopyDisplayMode(u32) -> Id; fn CGDisplayModeGetPixelWidth(Id) -> usize; fn CGDisplayModeGetPixelHeight(Id) -> usize; fn CGDisplayModeGetRefreshRate(Id) -> f64; });
/// Every screen in use.
pub fn screens() -> Vec<Seen> {
    framework("CoreGraphics"); let Some(d) = Displays::open() else { return vec![] }; let (mut l, mut n) = ([0u32; 16], 0); if unsafe { (d.CGGetActiveDisplayList)(16, l.as_mut_ptr(), &mut n) } != 0 { return vec![]; }
    l[..n as usize].iter().filter_map(|i| unsafe { let m = (d.CGDisplayCopyDisplayMode)(*i); if m.is_null() { return None; } let r = (d.CGDisplayModeGetRefreshRate)(m) as f32; let (vrr, hdr) = PACES.hold().iter().find(|p| p.0 == *i).map_or_else(Default::default, |p| (p.1, p.2)); let v = Seen { w: (d.CGDisplayModeGetPixelWidth)(m) as u32, h: (d.CGDisplayModeGetPixelHeight)(m) as u32, hz: if r > 0.0 { r } else { 60.0 }, vrr, hdr }; drop_it(m); Some(v) }).collect() // a laptop's own screen says 0
}
pub struct Rate;
impl Rate { pub fn new(_: crate::video::window::Place) -> Option<Rate> { Some(Rate) } pub fn ask(&mut self) -> Option<Option<(f32, Vrr, Hdr)>> { let v = HERE.load(Relaxed); let (p, light) = PACES.hold().first().map_or_else(Default::default, |p| (p.1, p.2)); Some((v > 0).then_some((v as f32, Vrr { on: p.able && FILLS.load(Relaxed), ..p }, light))) } }
