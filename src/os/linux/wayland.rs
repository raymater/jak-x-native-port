//! The game's window under Wayland, without X11 in between: the only way to give the desktop pictures in HDR. Taken when a screen shows HDR; otherwise the game goes on through
//! XWayland (`window`). Spoken to through libwayland-client; what is not in that library (the shell, the decorations, the scales) is described here, after its public protocols.
use super::{library_symbol, open_library, vrr};
use crate::core::locks::Hold;
use crate::core::stop::env;
use crate::video::window::{ENTER, F11, ID, LEFT_ALT, fit};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering::Relaxed}};
type Id = *mut c_void;
#[repr(C)] struct Message { name: *const c_char, what: *const c_char, of: *const *const Interface }
#[repr(C)] pub struct Interface { name: *const c_char, version: c_int, n_calls: c_int, calls: *const Message, n_events: c_int, events: *const Message }
unsafe impl Sync for Interface {}
unsafe impl Sync for Message {}
struct Nothing([*const Interface; 8]);
unsafe impl Sync for Nothing {}
static NOTHING: Nothing = Nothing([null(); 8]);
#[repr(C)] #[derive(Clone, Copy)] union Arg { i: i32, u: u32, s: *const c_char, o: Id, h: c_int }
#[repr(C)] struct Array { size: usize, room: usize, data: *const u32 }
const fn m(name: &'static CStr, what: &'static CStr) -> Message { Message { name: name.as_ptr(), what: what.as_ptr(), of: &raw const NOTHING.0 as *const *const Interface } }
macro_rules! interface { ($n:ident $name:literal [$($c:literal $w:literal)*] [$($e:literal $x:literal)*]) => { static $n: Interface = { static CALLS: &[Message] = &[$(m($c, $w)),*]; static EVENTS: &[Message] = &[$(m($e, $x)),*]; Interface { name: $name.as_ptr(), version: 1, n_calls: CALLS.len() as c_int, calls: CALLS.as_ptr(), n_events: EVENTS.len() as c_int, events: EVENTS.as_ptr() } }; } }
interface!(SHELL c"xdg_wm_base" [c"destroy" c"" c"create_positioner" c"n" c"get_xdg_surface" c"no" c"pong" c"u"] [c"ping" c"u"]);
interface!(SURFACE c"xdg_surface" [c"destroy" c"" c"get_toplevel" c"n" c"get_popup" c"n?oo" c"set_window_geometry" c"iiii" c"ack_configure" c"u"] [c"configure" c"u"]);
interface!(TOP c"xdg_toplevel" [c"destroy" c"" c"set_parent" c"?o" c"set_title" c"s" c"set_app_id" c"s" c"show_window_menu" c"ouii" c"move" c"ou" c"resize" c"ouu" c"set_max_size" c"ii" c"set_min_size" c"ii" c"set_maximized" c"" c"unset_maximized" c"" c"set_fullscreen" c"?o" c"unset_fullscreen" c"" c"set_minimized" c""] [c"configure" c"iia" c"close" c""]);
interface!(FRAMES c"zxdg_decoration_manager_v1" [c"destroy" c"" c"get_toplevel_decoration" c"no"] []);
interface!(FRAME c"zxdg_toplevel_decoration_v1" [c"destroy" c"" c"set_mode" c"u" c"unset_mode" c""] [c"configure" c"u"]);
interface!(VIEWS c"wp_viewporter" [c"destroy" c"" c"get_viewport" c"no"] []);
interface!(VIEW c"wp_viewport" [c"destroy" c"" c"set_source" c"ffff" c"set_destination" c"ii"] []);
interface!(SCALES c"wp_fractional_scale_manager_v1" [c"destroy" c"" c"get_fractional_scale" c"no"] []);
interface!(SCALE c"wp_fractional_scale_v1" [c"destroy" c""] [c"preferred_scale" c"u"]);
type Hear = unsafe extern "C" fn(*const c_void, Id, u32, *const Message, *const Arg) -> c_int;
crate::library!(Client [c"libwayland-client.so.0"] {
    fn wl_display_connect(*const c_char) -> Id;
    fn wl_display_disconnect(Id);
    fn wl_display_get_fd(Id) -> c_int;
    fn wl_display_get_error(Id) -> c_int;
    fn wl_display_flush(Id) -> c_int;
    fn wl_display_roundtrip(Id) -> c_int;
    fn wl_display_dispatch_pending(Id) -> c_int;
    fn wl_display_prepare_read(Id) -> c_int;
    fn wl_display_read_events(Id) -> c_int;
    fn wl_display_cancel_read(Id);
    fn wl_proxy_marshal_array_flags(Id, u32, *const Interface, u32, u32, *mut Arg) -> Id;
    fn wl_proxy_add_dispatcher(Id, Hear, *const c_void, Id) -> c_int;
    fn wl_proxy_get_version(Id) -> u32;
    fn wl_proxy_destroy(Id);
});
crate::library!(Keys [c"libxkbcommon.so.0"] {
    fn xkb_context_new(c_int) -> Id;
    fn xkb_context_unref(Id);
    fn xkb_keymap_new_from_string(Id, *const c_char, c_int, c_int) -> Id;
    fn xkb_keymap_unref(Id);
    fn xkb_state_new(Id) -> Id;
    fn xkb_state_unref(Id);
    fn xkb_state_update_mask(Id, u32, u32, u32, u32, u32, u32) -> c_int;
    fn xkb_state_key_get_utf32(Id, u32) -> u32;
    fn xkb_state_mod_name_is_active(Id, *const c_char, c_int) -> c_int;
    fn xkb_state_key_get_layout(Id, u32) -> u32;
    fn xkb_keymap_key_get_syms_by_level(Id, u32, u32, u32, *mut *const u32) -> c_int;
});
#[repr(C)] struct Wait { fd: c_int, what: i16, seen: i16 }
unsafe extern "C" { fn poll(p: *mut Wait, n: u64, ms: c_int) -> c_int; fn mmap(a: *mut c_void, n: usize, how: c_int, flags: c_int, fd: c_int, at: i64) -> *mut c_void; fn munmap(a: *mut c_void, n: usize) -> c_int; fn close(fd: c_int) -> c_int; fn pipe2(fd: *mut [c_int; 2], flags: c_int) -> c_int; }
/// The size of the window in points: nobody else can tell. 0: there is no such window.
static SIZE: AtomicU64 = AtomicU64::new(0);
static HERE: AtomicBool = AtomicBool::new(false);
/// The screen the window is on: its name, its size, its pictures per second.
static SCREEN: Mutex<Option<(String, (u32, u32), f32)>> = Mutex::new(None);
/// Is the game's window one of these?
pub fn here() -> bool { HERE.load(Relaxed) }
pub fn size() -> Option<(u32, u32)> { let s = SIZE.load(Relaxed); (s != 0).then_some(((s >> 32) as u32, s as u32)) }
pub fn screen() -> Option<(String, (u32, u32), f32)> { SCREEN.hold().clone() }
/// Only for HDR: everything else has long been tried through XWayland. PS2RT_WAYLAND=0 or 1 decides otherwise.
pub fn wanted() -> bool { match env("PS2RT_WAYLAND").as_deref() { Some("0") => false, Some(_) => true, None => env("WAYLAND_DISPLAY").is_some() && vrr::all().iter().any(|s| s.hdr.on) } }
#[derive(Clone, Copy, PartialEq)] #[repr(usize)] enum Is { Registry = 1, Shell, Surface, Top, Seat, Keyboard, Pointer, Output, Place, Scale, Source, Device, Offer }
struct Output { id: Id, number: u32, name: String, size: (u32, u32), hz: f32 }
/// What the window's life changes; the events come here, on the thread that calls `poll`.
struct State {
    c: Client, k: Option<Keys>, display: Id, compositor: Id, shell: Id, seat: Id, frames: Id, views: Id, scales: Id, copies: Id, place: Id, surface: Id, top: Id, view: Id, keyboard: Id, pointer: Id, device: Id, source: Id, offers: Vec<(Id, bool)>, offer: Id, outputs: Vec<Output>, on: Vec<Id>, // offers: what may be pasted, and whether it is text
    wish: (u32, u32), asked: (i32, i32), wants_full: bool, ready: bool, times: u32, closed: bool, full: bool, serial: u32, map: Id, held: Id, alt: bool, down: [bool; 256], keys: Vec<(u32, bool)>, text: String, given: Option<String>, came: Arc<Mutex<String>>, // times: the scale, in 120ths; wish: the size in points when it does not fill the screen; map, held: the keyboard's, and the keys that are held
}
pub struct Way { s: Box<State> }
impl State {
    fn call(&self, to: Id, what: u32, gives: Option<&Interface>, args: &[Arg]) -> Id { let v = unsafe { (self.c.wl_proxy_get_version)(to) }; let mut own = [Arg { u: 0 }; 8]; own[..args.len()].copy_from_slice(args); unsafe { (self.c.wl_proxy_marshal_array_flags)(to, what, gives.map_or(null(), |i| i), v, 0, own.as_mut_ptr()) } } // the library writes in them
    /// Asks for something new, whose events come here.
    fn make(&mut self, to: Id, what: u32, gives: &Interface, args: &[Arg], is: Option<Is>) -> Id { let p = self.call(to, what, Some(gives), args); self.hear(p, is); p }
    fn hear(&mut self, p: Id, is: Option<Is>) { if let Some(is) = is && !p.is_null() { unsafe { (self.c.wl_proxy_add_dispatcher)(p, hear, is as usize as *const c_void, null_mut()); } } }
    /// Something the desktop offers, by its number.
    fn bind(&mut self, registry: Id, number: u32, i: &Interface, version: u32, is: Option<Is>) -> Id { let mut own = [Arg { u: number }, Arg { s: i.name }, Arg { u: version }, Arg { o: null_mut() }]; let p = unsafe { (self.c.wl_proxy_marshal_array_flags)(registry, 0, i, version, 0, own.as_mut_ptr()) }; self.hear(p, is); p }
    fn global(&mut self, registry: Id, number: u32, name: &CStr, version: u32) {
        let core = |n: &str| open_library(&[c"libwayland-client.so.0"]).and_then(|l| library_symbol(l, n)).map(|p| unsafe { &*p.cast::<Interface>() }); let Some(i) = (match name.to_bytes() { b"wl_compositor" => core("wl_compositor_interface"), b"wl_seat" => core("wl_seat_interface"), b"wl_output" => core("wl_output_interface"), b"wl_data_device_manager" => core("wl_data_device_manager_interface"), b"xdg_wm_base" => Some(&SHELL), b"zxdg_decoration_manager_v1" => Some(&FRAMES), b"wp_viewporter" => Some(&VIEWS), b"wp_fractional_scale_manager_v1" => Some(&SCALES), _ => None }) else { return }; let upto = |most: u32| version.min(most).min(i.version as u32);
        match name.to_bytes() {
            b"wl_compositor" => self.compositor = self.bind(registry, number, i, upto(4), None), b"wl_seat" if self.seat.is_null() => self.seat = self.bind(registry, number, i, upto(4), Some(Is::Seat)), b"wl_data_device_manager" => self.copies = self.bind(registry, number, i, upto(3), None),
            b"wl_output" => { let id = self.bind(registry, number, i, upto(4), Some(Is::Output)); self.outputs.push(Output { id, number, name: String::new(), size: (0, 0), hz: 0.0 }); }
            b"xdg_wm_base" => self.shell = self.bind(registry, number, i, 1, Some(Is::Shell)), b"zxdg_decoration_manager_v1" => self.frames = self.bind(registry, number, i, 1, None), b"wp_viewporter" => self.views = self.bind(registry, number, i, 1, None), b"wp_fractional_scale_manager_v1" => self.scales = self.bind(registry, number, i, 1, None), _ => {}
        }
    }
    /// The size it now has: what the desktop asks, else what the player chose. The desktop counts in units of its own when it makes everything larger; the picture always has the screen's own points.
    fn settle(&mut self) {
        let k = if self.view.is_null() { 120 } else { self.times }; let own = |v: u32| ((v * 120 + k / 2) / k).max(1) as i32; let (w, h) = if self.asked.0 > 0 && self.asked.1 > 0 { self.asked } else { let (w, h) = fit(self.around(), self.wish.0, self.wish.1); (own(w), own(h)) };
        if !self.view.is_null() { self.call(self.view, 2, None, &[Arg { i: w }, Arg { i: h }]); } let points = |v: i32| ((v as u32 * k + 60) / 120).max(1) as u64; SIZE.store(points(w) << 32 | points(h), Relaxed);
    }
    fn output(&self) -> Option<&Output> { self.outputs.iter().find(|o| self.on.last() == Some(&o.id)).or(self.outputs.first()) }
    fn around(&self) -> [u32; 2] { self.output().filter(|o| o.size.0 > 0).map_or([1920, 1080], |o| [o.size.0, o.size.1]) }
    fn moved(&self) { *SCREEN.hold() = self.output().filter(|o| o.hz > 0.0).map(|o| (o.name.clone(), o.size, o.hz)); }
    fn fill(&mut self, on: bool) { self.wants_full = on; self.full = on; if on { self.call(self.top, 11, None, &[Arg { o: null_mut() }]); } else { self.call(self.top, 12, None, &[]); } }
    fn key(&mut self, code: u32, down: bool) {
        let Some(d) = self.down.get_mut(code as usize) else { return }; if std::mem::replace(d, down) == down { return; } if code == LEFT_ALT as u32 { self.alt = down; }
        if down && (code == F11 as u32 || (code == ENTER as u32 && self.alt)) { self.fill(!self.full); return; } if down { self.write(code); } self.keys.push((code, down));
    }
    /// What the key writes, by the player's own layout; Control and V: what was copied elsewhere.
    fn write(&mut self, code: u32) {
        let Some(k) = &self.k else { return }; if self.held.is_null() { return; } let on = |n: &CStr| unsafe { (k.xkb_state_mod_name_is_active)(self.held, n.as_ptr(), 8) } > 0; let level = |l| self.symbol(code, l).and_then(char::from_u32);
        if on(c"Control") { if level(0) == Some('v') { self.paste(); } return; } if on(c"Mod1") || self.text.len() >= 256 { return; } let c = char::from_u32(unsafe { (k.xkb_state_key_get_utf32)(self.held, code + 8) }).filter(|c| !c.is_control());
        if let Some(c) = c { let digit = [0, 1].into_iter().filter_map(level).find(char::is_ascii_digit); self.text.push(if c.is_ascii_alphanumeric() { c } else { digit.unwrap_or(c) }); } // a code only has letters and digits
    }
    /// What X calls the key's symbol, at that level of the layout in use.
    fn symbol(&self, code: u32, level: u32) -> Option<u32> { let k = self.k.as_ref()?; if self.held.is_null() { return None; } let mut s = null(); unsafe { let l = (k.xkb_state_key_get_layout)(self.held, code + 8); ((k.xkb_keymap_key_get_syms_by_level)(self.map, code + 8, l, level, &mut s) > 0).then(|| *s) } }
    fn layout(&mut self, fd: c_int, n: usize) {
        let Some(k) = &self.k else { unsafe { close(fd); } return }; let p = unsafe { mmap(null_mut(), n, 1, 2, fd, 0) }; unsafe { close(fd); } if p as isize == -1 { return; } let c = unsafe { (k.xkb_context_new)(0) }; let map = unsafe { (k.xkb_keymap_new_from_string)(c, p.cast(), 1, 0) }; unsafe { munmap(p, n); (k.xkb_context_unref)(c); } if map.is_null() { return; }
        unsafe { if !self.held.is_null() { (k.xkb_state_unref)(self.held); (k.xkb_keymap_unref)(self.map); } self.map = map; self.held = (k.xkb_state_new)(map); } for code in (12..54u8).chain([86]) { if let Some(c) = self.symbol(code as u32, 0).and_then(super::window::engraved) { crate::input::keys::learn(code, c); } }
    }
    fn paste(&mut self) {
        if let Some(t) = &self.given { self.text += t; return; } if !self.offers.iter().any(|o| o.0 == self.offer && o.1) { return; } let mut fd = [0; 2]; if unsafe { pipe2(&mut fd, 0o2000000) } != 0 { return; }
        self.call(self.offer, 1, None, &[Arg { s: TEXT.as_ptr() }, Arg { h: fd[1] }]); unsafe { (self.c.wl_display_flush)(self.display); close(fd[1]); } let to = self.came.clone(); std::thread::spawn(move || { use std::{io::Read, os::fd::FromRawFd}; let mut v = vec![]; let _ = unsafe { std::fs::File::from_raw_fd(fd[0]) }.take(1024).read_to_end(&mut v); *to.hold() += &String::from_utf8_lossy(&v); });
    }
    fn event(&mut self, is: usize, from: Id, what: u32, a: *const Arg) {
        let a = |i: usize| unsafe { *a.add(i) }; let u = |i| unsafe { a(i).u }; let is_ = |k: Is| is == k as usize; let text = |i: usize| unsafe { CStr::from_ptr(a(i).s) };
        if is_(Is::Registry) { if what == 0 { self.global(from, u(0), text(1), u(2)); } else { let n = u(0); let gone: Vec<Id> = self.outputs.iter().filter(|o| o.number == n).map(|o| o.id).collect(); self.outputs.retain(|o| o.number != n); self.on.retain(|o| !gone.contains(o)); self.moved(); } }
        else if is_(Is::Shell) { self.call(from, 3, None, &[a(0)]); }
        else if is_(Is::Surface) { self.call(from, 4, None, &[a(0)]); self.ready = true; self.settle(); }
        else if is_(Is::Top) { if what == 0 { unsafe { self.asked = (a(0).i, a(1).i); let s = &*a(2).o.cast::<Array>(); self.full = std::slice::from_raw_parts(if s.data.is_null() { std::ptr::NonNull::dangling().as_ptr() } else { s.data }, s.size / 4).contains(&2); } if self.full != self.wants_full && !self.ready { self.full = self.wants_full; } } else if what == 1 { self.closed = true; } }
        else if is_(Is::Seat) && what == 0 { let core = |n: &str| library_symbol(open_library(&[c"libwayland-client.so.0"]).unwrap(), n).map(|p| unsafe { &*p.cast::<Interface>() }).unwrap(); if u(0) & 1 != 0 && self.pointer.is_null() { self.pointer = self.make(from, 0, core("wl_pointer_interface"), &[Arg { o: null_mut() }], Some(Is::Pointer)); } if u(0) & 2 != 0 && self.keyboard.is_null() { self.keyboard = self.make(from, 1, core("wl_keyboard_interface"), &[Arg { o: null_mut() }], Some(Is::Keyboard)); } }
        else if is_(Is::Pointer) && what == 0 { self.call(from, 0, None, &[a(0), Arg { o: null_mut() }, Arg { i: 0 }, Arg { i: 0 }]); } // no pointer over the game
        else if is_(Is::Keyboard) { match what { 0 => self.layout(unsafe { a(1).h }, u(2) as usize), 1 => self.serial = u(0), 2 => { for k in 0..256 { self.key(k, false); } } 3 => { self.serial = u(0); self.key(u(2), u(3) != 0); } 4 => if let (Some(k), false) = (&self.k, self.held.is_null()) { unsafe { (k.xkb_state_update_mask)(self.held, u(1), u(2), u(3), 0, 0, u(4)); } } _ => {} } }
        else if is_(Is::Output) { if let Some(o) = self.outputs.iter_mut().find(|o| o.id == from) { match what { 1 if u(0) & 1 != 0 => { (o.size, o.hz) = ((u(1), u(2)), u(3) as f32 / 1000.0); } 4 => o.name = text(0).to_string_lossy().into_owned(), _ => {} } } self.moved(); }
        else if is_(Is::Place) { let o = unsafe { a(0).o }; if what == 0 { self.on.push(o); } else if what == 1 { self.on.retain(|x| *x != o); } if what < 2 { self.moved(); } }
        else if is_(Is::Scale) && what == 0 { self.times = u(0).clamp(60, 1200); if self.ready { self.settle(); } }
        else if is_(Is::Source) { if what == 1 { use std::{io::Write, os::fd::FromRawFd}; let mut f = unsafe { std::fs::File::from_raw_fd(a(1).h) }; let _ = f.write_all(self.given.as_deref().unwrap_or("").as_bytes()); } else if what == 2 { self.call(from, 1, None, &[]); unsafe { (self.c.wl_proxy_destroy)(from); } if self.source == from { self.source = null_mut(); self.given = None; } } }
        else if is_(Is::Device) { let o = unsafe { a(0).o }; if what == 0 { self.hear(o, Some(Is::Offer)); self.offers.push((o, false)); } else if what == 5 { self.offer = o; for (p, _) in std::mem::take(&mut self.offers) { if p == o { continue; } self.call(p, 2, None, &[]); unsafe { (self.c.wl_proxy_destroy)(p); } } if !o.is_null() { self.offers.push((o, self.known(o))); } } }
        else if is_(Is::Offer) && what == 0 { if text(0) == TEXT { TEXTS.hold().push(from as usize); if let Some(o) = self.offers.iter_mut().find(|o| o.0 == from) { o.1 = true; } } }
    }
    /// Is it a text? Said before it became what may be pasted.
    fn known(&self, o: Id) -> bool { let mut t = TEXTS.hold(); let yes = t.contains(&(o as usize)); t.clear(); yes }
}
const TEXT: &CStr = c"text/plain;charset=utf-8";
static TEXTS: Mutex<Vec<usize>> = Mutex::new(vec![]);
static MINE: AtomicPtr<State> = AtomicPtr::new(null_mut());
/// Every event comes through here, during `poll` and on its thread.
unsafe extern "C" fn hear(is: *const c_void, from: Id, what: u32, _: *const Message, a: *const Arg) -> c_int { if let Some(me) = unsafe { MINE.load(Relaxed).as_mut() } { me.event(is as usize, from, what, a); } 0 }
impl Way {
    /// None: there is something the game needs that this desktop does not have; X11 it is, then.
    pub fn new(name: &str, w: u32, h: u32, full: bool) -> Option<Way> {
        let c = Client::open()?; let display = unsafe { (c.wl_display_connect)(null()) }; if display.is_null() { return None; } let n = null_mut();
        let mut s = Box::new(State { c, k: Keys::open(), display, compositor: n, shell: n, seat: n, frames: n, views: n, scales: n, copies: n, place: n, surface: n, top: n, view: n, keyboard: n, pointer: n, device: n, source: n, offers: vec![], offer: n, outputs: vec![], on: vec![], wish: (w, h), asked: (0, 0), wants_full: full, ready: false, times: 120, closed: false, full, serial: 0, map: n, held: n, alt: false, down: [false; 256], keys: vec![], text: String::new(), given: None, came: Arc::default() }); MINE.store(&raw mut *s, Relaxed);
        let core = |n: &str| library_symbol(open_library(&[c"libwayland-client.so.0"])?, n).map(|p| unsafe { &*p.cast::<Interface>() }); let new = Arg { o: null_mut() }; let registry = s.make(display, 1, core("wl_registry_interface")?, &[new], Some(Is::Registry)); let around = |s: &mut State| unsafe { (s.c.wl_display_roundtrip)(display) }; around(&mut s); around(&mut s); let _ = registry;
        if s.compositor.is_null() || s.shell.is_null() { MINE.store(null_mut(), Relaxed); unsafe { (s.c.wl_display_disconnect)(display); } return None; } let (compositor, shell) = (s.compositor, s.shell);
        s.place = s.make(compositor, 0, core("wl_surface_interface")?, &[new], Some(Is::Place)); let place = s.place; s.surface = s.make(shell, 2, &SURFACE, &[new, Arg { o: place }], Some(Is::Surface)); let surface = s.surface; s.top = s.make(surface, 1, &TOP, &[new], Some(Is::Top)); let top = s.top;
        if !s.frames.is_null() { let f = s.call(s.frames, 1, Some(&FRAME), &[new, Arg { o: top }]); s.call(f, 1, None, &[Arg { u: 2 }]); } // the desktop draws the title and the border
        if !s.views.is_null() && !s.scales.is_null() { s.view = s.call(s.views, 1, Some(&VIEW), &[new, Arg { o: place }]); let scales = s.scales; s.make(scales, 1, &SCALE, &[new, Arg { o: place }], Some(Is::Scale)); }
        if !s.copies.is_null() && !s.seat.is_null() { let (copies, seat) = (s.copies, s.seat); s.device = s.make(copies, 1, core("wl_data_device_interface")?, &[new, Arg { o: seat }], Some(Is::Device)); }
        let mut me = Way { s }; me.title(name); let id = CString::new(ID).unwrap(); me.s.call(top, 3, None, &[Arg { s: id.as_ptr() }]); if full { me.s.fill(true); } me.s.call(place, 6, None, &[]); for _ in 0..50 { if me.s.ready || me.s.closed { break; } around(&mut me.s); } if !me.s.ready { return None; } HERE.store(true, Relaxed); me.s.moved(); eprintln!("[window] Wayland"); Some(me)
    }
    /// What Vulkan needs to know to draw there.
    pub fn place(&self) -> crate::video::window::Place { (self.s.display, self.s.place as usize) }
    pub fn title(&self, t: &str) { if let Ok(t) = CString::new(t) { self.s.call(self.s.top, 2, None, &[Arg { s: t.as_ptr() }]); unsafe { (self.s.c.wl_display_flush)(self.s.display); } } }
    pub fn fullscreen(&mut self, on: bool) { self.s.fill(on); }
    pub fn resize(&mut self, w: u32, h: u32) { self.s.wish = (w, h); if !self.s.full { self.s.asked = (0, 0); self.s.settle(); } }
    pub fn around(&self) -> [u32; 2] { self.s.around() }
    pub fn copy(&mut self, t: &str) {
        let s = &mut self.s; if s.copies.is_null() || s.device.is_null() { s.given = Some(t.into()); return; } let copies = s.copies; let Some(i) = open_library(&[c"libwayland-client.so.0"]).and_then(|l| library_symbol(l, "wl_data_source_interface")).map(|p| unsafe { &*p.cast::<Interface>() }) else { return }; let p = s.make(copies, 0, i, &[Arg { o: null_mut() }], Some(Is::Source)); s.source = p; s.given = Some(t.into());
        s.call(p, 0, None, &[Arg { s: TEXT.as_ptr() }]); s.call(s.device, 1, None, &[Arg { o: p }, Arg { u: s.serial }]); unsafe { (s.c.wl_display_flush)(s.display); }
    }
    pub fn paste(&mut self) { self.s.paste(); }
    /// Handles what happened since the last call; Vulkan's driver reads from the same connection, on its own thread.
    pub fn poll(&mut self) -> (bool, bool, Vec<(u32, bool)>, String) {
        let s = &raw mut *self.s; let (c, d) = unsafe { (&(*s).c, (*s).display) }; unsafe {
            while (c.wl_display_prepare_read)(d) != 0 { (c.wl_display_dispatch_pending)(d); } (c.wl_display_flush)(d); let mut w = Wait { fd: (c.wl_display_get_fd)(d), what: 1, seen: 0 }; if poll(&mut w, 1, 0) > 0 && w.seen & 1 != 0 { (c.wl_display_read_events)(d); } else { (c.wl_display_cancel_read)(d); } (c.wl_display_dispatch_pending)(d); (c.wl_display_flush)(d);
        }
        let s = &mut self.s; if unsafe { (s.c.wl_display_get_error)(s.display) } != 0 { s.closed = true; } let mut text = std::mem::take(&mut s.text); text += &std::mem::take(&mut *s.came.hold()); (s.closed, s.full, std::mem::take(&mut s.keys), text)
    }
}
impl Drop for Way { fn drop(&mut self) { let s = &self.s; HERE.store(false, Relaxed); SIZE.store(0, Relaxed); if let (Some(k), false) = (&s.k, s.held.is_null()) { unsafe { (k.xkb_state_unref)(s.held); (k.xkb_keymap_unref)(s.map); } } for (p, what) in [(s.top, 0), (s.surface, 0), (s.place, 0)] { if !p.is_null() { s.call(p, what, None, &[]); unsafe { (s.c.wl_proxy_destroy)(p); } } } unsafe { (s.c.wl_display_disconnect)(s.display); } MINE.store(null_mut(), Relaxed); } }
