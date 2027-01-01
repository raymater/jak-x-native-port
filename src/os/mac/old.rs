//! The Sixaxis and the DualShock 3 on macOS: its service for gamepads does not know them, so they are read as plain devices (IOKit).
use crate::core::locks::Hold;
use super::objc::*;
use crate::input::{PadState, gamepad::Model, sony};
use std::ffi::{c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
crate::library!(Kit [c"/System/Library/Frameworks/IOKit.framework/IOKit"] {
    fn IOHIDManagerCreate(*const c_void, u32) -> Id; fn IOHIDManagerSetDeviceMatching(Id, *const c_void); fn IOHIDManagerCopyDevices(Id) -> Id; fn IOHIDDeviceGetProperty(Id, Id) -> Id; fn IOHIDDeviceOpen(Id, u32) -> i32; fn IOHIDDeviceClose(Id, u32) -> i32;
    fn IOHIDDeviceGetReport(Id, u32, isize, *mut u8, *mut isize) -> i32; fn IOHIDDeviceSetReport(Id, u32, isize, *const u8, isize) -> i32; fn IOHIDDeviceRegisterInputReportCallback(Id, *mut u8, isize, Option<Heard>, *mut c_void); fn IOHIDDeviceScheduleWithRunLoop(Id, Id, Id); fn IOHIDDeviceUnscheduleFromRunLoop(Id, Id, Id);
});
crate::library!(Core [c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation"] {
    fn CFStringCreateWithCString(*const c_void, *const c_char, u32) -> Id; fn CFNumberGetValue(Id, isize, *mut i32) -> u8; fn CFSetGetCount(Id) -> isize; fn CFSetGetValues(Id, *mut Id); fn CFRetain(Id) -> Id; fn CFRelease(Id); fn CFRunLoopGetCurrent() -> Id; fn CFRunLoopRunInMode(Id, f64, u8) -> i32;
});
type Heard = extern "C" fn(*mut c_void, i32, Id, u32, u32, *const u8, isize);
struct All { kit: Kit, core: Core, manager: Id, mode: Id }
unsafe impl Send for All {}
unsafe impl Sync for All {}
fn all() -> Option<&'static All> { static A: OnceLock<Option<All>> = OnceLock::new(); A.get_or_init(|| { let (kit, core) = (Kit::open()?, Core::open()?); let manager = unsafe { (kit.IOHIDManagerCreate)(null(), 0) }; if manager.is_null() { return None; } unsafe { (kit.IOHIDManagerSetDeviceMatching)(manager, null()); } let mode = text(&core, c"jakx"); Some(All { kit, core, manager, mode }) }).as_ref() }
fn text(c: &Core, t: &std::ffi::CStr) -> Id { unsafe { (c.CFStringCreateWithCString)(null(), t.as_ptr(), 0x0800_0100) } }
fn number(a: &All, d: Id, n: &std::ffi::CStr) -> i32 { let k = text(&a.core, n); let mut v = 0; unsafe { let o = (a.kit.IOHIDDeviceGetProperty)(d, k); if !o.is_null() { (a.core.CFNumberGetValue)(o, 3, &mut v); } (a.core.CFRelease)(k); } v }
/// Those plugged in, each kept once: they are looked for every two seconds, not at each question.
fn found() -> Vec<(String, usize)> {
    static F: Mutex<Option<(std::time::Instant, Vec<(String, usize)>)>> = Mutex::new(None); let Some(a) = all() else { return vec![] }; let mut f = F.hold(); if let Some((t, l)) = &*f && t.elapsed().as_secs() < 2 { return l.clone(); }
    let mut l = vec![]; unsafe { let s = (a.kit.IOHIDManagerCopyDevices)(a.manager); if !s.is_null() { let mut v = vec![NIL; (a.core.CFSetGetCount)(s) as usize]; (a.core.CFSetGetValues)(s, v.as_mut_ptr()); for d in v { if number(a, d, c"VendorID") == 0x54c && number(a, d, c"ProductID") == 0x268 { l.push((format!("old-{:x}", number(a, d, c"LocationID")), (a.core.CFRetain)(d) as usize)); } } (a.core.CFRelease)(s); } }
    if let Some((_, old)) = f.take() { for (_, d) in old { unsafe { (a.core.CFRelease)(d as Id); } } } *f = Some((std::time::Instant::now(), l.clone())); l
}
pub fn list() -> impl Iterator<Item = String> { found().into_iter().map(|f| f.0) }
pub struct Old { pub model: Model, path: String, d: Id, room: Box<([u8; 64], [u8; 49])>, player: usize, shake: [u16; 2] }
unsafe impl Send for Old {}
extern "C" fn heard(to: *mut c_void, _: i32, _: Id, _: u32, _: u32, r: *const u8, n: isize) { if n >= 49 { unsafe { std::ptr::copy_nonoverlapping(r, to.cast(), 49); } } }
impl Old {
    pub fn open(path: &str) -> Option<Old> {
        let a = all()?; let d = found().into_iter().find(|f| f.0 == path)?.1 as Id; unsafe { if (a.kit.IOHIDDeviceOpen)(d, 0) != 0 { return None; } (a.core.CFRetain)(d); }
        let ask = |k: u8| { let mut b = [0u8; 64]; b[0] = k; let mut n = 64isize; (unsafe { (a.kit.IOHIDDeviceGetReport)(d, 2, k as isize, b.as_mut_ptr(), &mut n) } == 0).then_some(b) }; let model = ask(1).and_then(|b| sony::which(&b)).unwrap_or(Model::DualShock3); ask(sony::WAKE[0]);
        let mut o = Old { model, path: path.into(), d, room: Box::new(([0; 64], [0; 49])), player: 0, shake: [0; 2] }; let (room, last) = (o.room.0.as_mut_ptr(), o.room.1.as_mut_ptr()); unsafe { (a.kit.IOHIDDeviceRegisterInputReportCallback)(d, room, 64, Some(heard), last.cast()); (a.kit.IOHIDDeviceScheduleWithRunLoop)(d, (a.core.CFRunLoopGetCurrent)(), a.mode); } Some(o)
    }
    pub fn read(&mut self, p: &mut PadState) -> bool { let Some(a) = all() else { return false }; unsafe { while (a.core.CFRunLoopRunInMode)(a.mode, 0.0, 1) == 4 {} } sony::read_old(&self.room.1, p); found().iter().any(|f| f.0 == self.path) }
    fn send(&mut self) -> bool { let o = sony::order_old(self.player, self.shake); all().is_some_and(|a| unsafe { (a.kit.IOHIDDeviceSetReport)(self.d, 1, 1, o.as_ptr(), o.len() as isize) } == 0) }
    pub fn belongs(&mut self, player: usize) { self.player = player; self.send(); }
    pub fn motors(&mut self, want: [u16; 2]) -> bool { self.shake = want; self.model != Model::Sixaxis && self.send() }
}
impl Drop for Old { fn drop(&mut self) { if let Some(a) = all() { unsafe { (a.kit.IOHIDDeviceRegisterInputReportCallback)(self.d, self.room.0.as_mut_ptr(), 64, None, null_mut()); (a.kit.IOHIDDeviceUnscheduleFromRunLoop)(self.d, (a.core.CFRunLoopGetCurrent)(), a.mode); (a.kit.IOHIDDeviceClose)(self.d, 0); (a.core.CFRelease)(self.d); } } } }
