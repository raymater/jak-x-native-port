//! The game's window on macOS.
use super::{Id, NIL, objc::*, rate};
use crate::video::window::{Desk, ENTER, F11, LEFT_ALT, Place, fit};
use crate::{class, msg, msg_rect, stop};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
crate::library!(Pictures [c"/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics"] {
    fn CGColorSpaceCreateWithName(Id) -> Id;
    fn CGDataProviderCreateWithCFData(Id) -> Id;
    fn CGImageCreate(usize, usize, usize, usize, usize, Id, u32, Id, Id, u8, i32) -> Id;
});
struct Tools { draw: Pictures, srgb: usize, light: usize, core: usize }
/// Those of ordinary screens, or these in proportion to light, white being 1.
pub fn colours(light: bool) -> Id { let t = tools(); (if light { t.light } else { t.srgb }) as Id }
/// Opens the parts of the system a window needs; from the first thread of the program only.
fn tools() -> &'static Tools {
    static T: std::sync::OnceLock<Tools> = std::sync::OnceLock::new(); T.get_or_init(|| {
        let core = framework("Foundation"); framework("AppKit"); framework("QuartzCore"); let g = framework("CoreGraphics"); let Some(draw) = Pictures::open() else { stop!("cannot open a window") }; let name = constant(g, "kCGColorSpaceSRGB"); let srgb = unsafe { (draw.CGColorSpaceCreateWithName)(name) } as usize; let light = constant(g, "kCGColorSpaceExtendedLinearSRGB"); let light = if light.is_null() { 0 } else { unsafe { (draw.CGColorSpaceCreateWithName)(light) as usize } }; Tools { draw, srgb, light, core: core as usize }
    })
}
/// The player asked to close the window, or to quit.
static CLOSED: AtomicBool = AtomicBool::new(false);
extern "C" fn no_close(_: Id, _: Id, _: Id) -> i8 { CLOSED.store(true, Relaxed); 0 }
extern "C" fn no_end(_: Id, _: Id, _: Id) -> usize { CLOSED.store(true, Relaxed); 0 } // the program ends by itself, once everything is put away
/// The application, its menu and the object that hears the two requests above.
fn application() -> Id {
    static A: std::sync::OnceLock<(usize, usize)> = std::sync::OnceLock::new(); A.get_or_init(|| {
        tools(); let a = msg!(class!("NSApplication"), "sharedApplication" => Id); msg!(a, "setActivationPolicy:", isize = 0 => i8);
        let c = make_class(class!("NSObject"), c"JakXEar", &[(c"windowShouldClose:", no_close as *const c_void, c"c@:@"), (c"applicationShouldTerminate:", no_end as *const c_void, c"Q@:@")]); let ear = msg!(msg!(c, "alloc" => Id), "init" => Id); msg!(a, "setDelegate:", Id = ear);
        let new = |c: Id, t: &str| msg!(msg!(c, "alloc" => Id), "initWithTitle:", Id = text(t) => Id); let bar = new(class!("NSMenu"), "");
        let item = |t: &str, what: Id, key: &str| msg!(msg!(class!("NSMenuItem"), "alloc" => Id), "initWithTitle:action:keyEquivalent:", Id = text(t), Id = what, Id = text(key) => Id); // the menu speaks English, as the system's own words are not ours to translate
        let full = item("Full Screen", crate::name!("toggleFullScreen:"), "f"); msg!(full, "setKeyEquivalentModifierMask:", usize = 1 << 20 | 1 << 18);
        for (t, list) in [("Jak X", vec![item("Quit", crate::name!("terminate:"), "q")]), ("Window", vec![full, item("Close", crate::name!("performClose:"), "w")])] { let m = new(class!("NSMenu"), t); for i in list { msg!(m, "addItem:", Id = i); } let i = item(t, NIL, ""); msg!(i, "setSubmenu:", Id = m); msg!(bar, "addItem:", Id = i); }
        msg!(a, "setMainMenu:", Id = bar); msg!(a, "finishLaunching"); (a as usize, ear as usize)
    }).0 as Id
}
fn ear() -> Id { msg!(application(), "delegate" => Id) }
/// Linux's number of a key, from Apple's: both name the place on the keyboard.
fn code(k: u16) -> u8 {
    const K: [u8; 127] = [30, 31, 32, 33, 35, 34, 44, 45, 46, 47, 86, 48, 16, 17, 18, 19, 21, 20, 2, 3, 4, 5, 7, 6, 13, 10, 8, 12, 9, 11, 27, 24, 22, 26, 23, 25, 28, 38, 36, 40, 37, 39, 43, 51, 53, 49, 50, 52, 15, 57, 41, 14, 0, 1, 126, 125, 42, 58, 56, 29, 54, 100, 97, 0, 187, 83, 0, 55, 0, 78, 0, 69, 0, 0, 0, 98, 96, 0, 74, 188, 189, 117, 82, 79, 80, 81, 75, 76, 77, 71, 190, 72, 73, 124, 89, 121, 63, 64, 65, 61, 66, 67, 0, 87, 0, 183, 186, 184, 0, 68, 0, 88, 0, 185, 110, 102, 104, 111, 62, 107, 60, 109, 59, 105, 106, 108, 103];
    K.get(k as usize).copied().unwrap_or(0)
}
/// Which of the flags says that this key of the kind of Shift is down.
fn flag(c: u8) -> usize { match c { 42 => 2, 54 => 4, 29 => 1, 97 => 0x2000, 125 => 8, 126 => 0x10, 56 => 0x20, 100 => 0x40, 58 => 0x1_0000, _ => 0 } }
/// What was typed: neither orders nor the numbers Apple gives to the arrows and the like.
fn letters(t: &str) -> impl Iterator<Item = char> + '_ { t.chars().filter(|c| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(c)) }
const FRAMED: usize = 1 | 2 | 4 | 8;
pub struct Window { window: Id, view: Id, layer: Id, down: [bool; 256], alt: bool, wheel: f64, settle: Instant, wants: std::cell::Cell<bool>, pub closed: bool, pub full: bool, pub screen: [u32; 2], pub keys: Vec<(u32, bool)>, pub desk: Option<Desk>, pub text: String } // text: what was typed or pasted; keys: what happened since they were last emptied, by Linux key code; settle: until when the system is moving the window; wants: something is to be pasted
impl Window {
    pub fn new(name: &str, w: u32, h: u32, full: bool) -> Window { super::stay_awake(); Self::make(name, w, h, full, None) }
    /// An ordinary window, with a pointer, in which pictures are put with `show`.
    pub fn plain(name: &str, w: u32, h: u32) -> Window { Self::make(name, w, h, false, Some(Desk::default())) }
    fn make(name: &str, w: u32, h: u32, full: bool, desk: Option<Desk>) -> Window {
        let app = application(); CLOSED.store(false, Relaxed); let _p = Pool::new(); let r = Rect { at: Pair::default(), size: Pair { x: 640.0, y: 480.0 } };
        let window = msg!(msg!(class!("NSWindow"), "alloc" => Id), "initWithContentRect:styleMask:backing:defer:", Rect = r, usize = FRAMED, usize = 2, i8 = 0 => Id); if window.is_null() { stop!("cannot open a window"); }
        msg!(window, "setReleasedWhenClosed:", i8 = 0); msg!(window, "setDelegate:", Id = ear()); msg!(window, "setCollectionBehavior:", usize = 1 << 7); msg!(window, "setAcceptsMouseMovedEvents:", i8 = 1); msg!(window, "setTabbingMode:", isize = 2); // may fill the screen in the system's own way, which starts its Game Mode; no tabs
        let view = msg!(window, "contentView" => Id); let layer = keep(if desk.is_some() { msg!(class!("CALayer"), "layer" => Id) } else { msg!(class!("CAMetalLayer"), "layer" => Id) }); msg!(layer, "setOpaque:", i8 = 1);
        if desk.is_none() { let black = msg!(class!("NSColor"), "blackColor" => Id); msg!(layer, "setBackgroundColor:", Id = msg!(black, "CGColor" => Id)); msg!(layer, "setColorspace:", Id = tools().srgb as Id); } msg!(view, "setLayer:", Id = layer); msg!(view, "setWantsLayer:", i8 = 1);
        let mut me = Window { window, view, layer, down: [false; 256], alt: false, wheel: 0.0, settle: Instant::now(), wants: false.into(), closed: false, full: false, screen: [0; 2], keys: vec![], desk, text: String::new() }; me.title(name); me.look_around();
        if me.desk.is_some() { let k = me.scale() as f32; me.resize((w as f32 * k) as u32, (h as f32 * k) as u32); } else { me.resize(w, h); } msg!(window, "makeKeyAndOrderFront:", Id = NIL); msg!(app, "activateIgnoringOtherApps:", i8 = 1); me.measure(); if let Some(d) = &mut me.desk { d.stale = true; } if full { me.fullscreen(true); } me
    }
    /// Points of the screen for each of the system's units: 2 on a Retina screen.
    fn scale(&self) -> f64 { msg!(self.window, "backingScaleFactor" => f64).max(1.0) }
    /// The screen the window is on: its size and its rate.
    fn look_around(&mut self) {
        let mut s = msg!(self.window, "screen" => Id); if s.is_null() { s = msg!(class!("NSScreen"), "mainScreen" => Id); } if s.is_null() { return; } let r = msg_rect!(s, "frame"); let k = self.scale(); self.screen = [(r.size.x * k) as u32, (r.size.y * k) as u32]; rate::HERE.store(msg!(s, "maximumFramesPerSecond" => isize).max(0) as u32, Relaxed); rate::FILLS.store(self.fills(), Relaxed); rate::look(s);
    }
    /// Gives the picture the size of the window, in points of the screen.
    fn measure(&mut self) {
        let k = self.scale(); let r = msg_rect!(self.view, "bounds"); let s = [(r.size.x * k).round() as u32, (r.size.y * k).round() as u32]; if s[0] == 0 || s[1] == 0 { return; }
        match &mut self.desk { Some(d) => if d.size != s { d.size = s; d.stale = true; msg!(self.layer, "setContentsScale:", f64 = k); }, None => { let now = msg!(self.layer, "drawableSize" => Pair); if [now.x as u32, now.y as u32] != s { msg!(self.layer, "setContentsScale:", f64 = k); msg!(self.layer, "setDrawableSize:", Pair = Pair { x: s[0] as f64, y: s[1] as f64 }); } } }
    }
    /// What Metal needs to know to draw there.
    pub fn place(&self) -> Place { (self.window, self.layer as usize) }
    fn image(p: &[u32], w: usize, h: usize, seen: bool) -> Id {
        let t = tools(); let d = msg!(class!("NSData"), "dataWithBytes:length:", *const c_void = p.as_ptr().cast(), usize = w * h * 4 => Id); let from = unsafe { (t.draw.CGDataProviderCreateWithCFData)(d) }; let i = unsafe { (t.draw.CGImageCreate)(w, h, 8, 32, w * 4, t.srgb as Id, 2 << 12 | if seen { 6 } else { 4 }, from, NIL, 0, 0) }; drop_it(from); i // blue first; the fourth is nothing, or how much the point covers
    }
    /// Puts a picture as large as the window there: 0x00RRGGBB.
    pub fn show(&self, picture: &[u32], w: u32, h: u32) {
        if w == 0 || h == 0 || picture.len() < (w * h) as usize { return; } let _p = Pool::new(); let i = Self::image(picture, w as usize, h as usize, true); let c = class!("CATransaction"); msg!(c, "begin"); msg!(c, "setDisableActions:", i8 = 1); msg!(self.layer, "setContents:", Id = i); msg!(c, "commit"); drop_it(i);
    }
    pub fn title(&self, t: &str) { let _p = Pool::new(); msg!(self.window, "setTitle:", Id = text(t)); }
    /// The picture shown for it in the Dock: width, height and points, for each size.
    pub fn icon(&self, v: &[u32]) {
        let _p = Pool::new(); let mut i = 0; let mut best: Option<(usize, usize, &[u32])> = None; while i + 2 <= v.len() { let (w, h) = (v[i] as usize, v[i + 1] as usize); if best.is_none_or(|b| w > b.0) { best = Some((w, h, &v[i + 2..i + 2 + w * h])); } i += 2 + w * h; } let Some((w, h, p)) = best else { return };
        let i = Self::image(p, w, h, false); let n = msg!(msg!(class!("NSImage"), "alloc" => Id), "initWithCGImage:size:", Id = i, Pair = Pair { x: w as f64, y: h as f64 } => Id); msg!(application(), "setApplicationIconImage:", Id = n); drop_it(n); drop_it(i);
    }
    fn fills(&self) -> bool { msg!(self.window, "styleMask" => usize) & 1 << 14 != 0 }
    pub fn fullscreen(&mut self, on: bool) { if on == self.full { return; } self.full = on; self.settle = Instant::now() + Duration::from_secs(2); let _p = Pool::new(); if self.fills() != on { msg!(self.window, "toggleFullScreen:", Id = NIL); } }
    /// The size it has when it does not fill the screen, in points of the screen.
    pub fn resize(&self, w: u32, h: u32) { let (w, h) = fit(self.screen, w, h); let k = self.scale(); if self.fills() { return; } let _p = Pool::new(); msg!(self.window, "setContentSize:", Pair = Pair { x: w as f64 / k, y: h as f64 / k }); msg!(self.window, "center"); }
    /// Puts a text where every program can paste it from.
    pub fn copy(&mut self, t: &str) { let _p = Pool::new(); let b = msg!(class!("NSPasteboard"), "generalPasteboard" => Id); msg!(b, "clearContents" => isize); msg!(b, "setString:forType:", Id = text(t), Id = text("public.utf8-plain-text") => i8); }
    /// Asks for what was copied elsewhere: it comes into `text` at the next look.
    pub fn paste(&self) { self.wants.set(true); }
    fn pasted(&mut self) { let b = msg!(class!("NSPasteboard"), "generalPasteboard" => Id); let t = read(msg!(b, "stringForType:", Id = text("public.utf8-plain-text") => Id)); self.text.extend(t.chars().take(1024)); }
    fn key(&mut self, code: u8, down: bool) {
        if self.down[code as usize] == down { return; } self.down[code as usize] = down; if code == LEFT_ALT { self.alt = down; }
        if down && (code == F11 || (code == ENTER && self.alt)) { self.fullscreen(!self.full); return; } self.keys.push((code as u32, down));
    }
    /// Handles what happened since the last call.
    pub fn poll(&mut self) {
        let _p = Pool::new(); let app = application(); let mode = constant(tools().core as Id, "NSDefaultRunLoopMode"); if std::mem::take(self.wants.get_mut()) { self.pasted(); }
        loop {
            let e = msg!(app, "nextEventMatchingMask:untilDate:inMode:dequeue:", usize = !0, Id = NIL, Id = mode, i8 = 1 => Id); if e.is_null() { break; } let kind = msg!(e, "type" => usize); let ours = msg!(e, "window" => Id) == self.window;
            match kind {
                10 | 11 if ours => {
                    let c = code(msg!(e, "keyCode" => u16)); let command = msg!(e, "modifierFlags" => usize) & 1 << 20 != 0; if command { if kind == 10 && c == 47 { if self.desk.is_none() { self.pasted(); } } else { msg!(app, "sendEvent:", Id = e); } if kind == 10 { continue; } } // the orders of the menu
                    if kind == 11 { self.key(c, false); continue; } let again = msg!(e, "isARepeat" => i8) != 0; if again && let Some(d) = &mut self.desk { d.again.push(c as u32); } self.key(c, true); let t = read(msg!(e, "characters" => Id));
                    if let Some(d) = &mut self.desk { d.text.extend(letters(&t)); } else { for l in letters(&t) { let l = if l.is_ascii_alphanumeric() || !(2..=11).contains(&c) { l } else { (b'0' + (c - 1) % 10) as char }; if self.text.len() < 256 { self.text.push(l); } } } // a code only has letters and digits: the row of digits gives them with or without Shift
                }
                12 => { let c = code(msg!(e, "keyCode" => u16)); let on = msg!(e, "modifierFlags" => usize) & flag(c) != 0; if flag(c) != 0 { self.key(c, on); } msg!(app, "sendEvent:", Id = e); }
                1 | 5 | 6 | 22 if ours => {
                    let k = self.scale(); let r = msg_rect!(self.view, "bounds"); let p = msg!(e, "locationInWindow" => Pair); let at = [(p.x * k) as f32, ((r.size.y - p.y) * k) as f32]; let inside = p.x >= 0.0 && p.y >= 0.0 && p.x < r.size.x && p.y < r.size.y;
                    if let Some(d) = &mut self.desk { d.at = at; if kind == 1 && inside { d.clicks += 1; } if kind == 22 { let fine = msg!(e, "hasPreciseScrollingDeltas" => i8) != 0; let v = msg!(e, "scrollingDeltaY" => f64); self.wheel += if fine { v / 30.0 } else { v.signum() * v.abs().min(1.0).ceil() }; let n = self.wheel.trunc(); self.wheel -= n; d.wheel -= n as i32; } } else if inside { msg!(class!("NSCursor"), "setHiddenUntilMouseMoves:", i8 = 1); } // no pointer over the game
                    if kind != 22 { msg!(app, "sendEvent:", Id = e); }
                }
                _ => msg!(app, "sendEvent:", Id = e),
            }
        }
        self.look_around(); self.measure(); let away = msg!(self.window, "isKeyWindow" => i8) == 0; if let Some(d) = &mut self.desk { d.away = away; } if away { for k in 0..=255 { self.key(k, false); } } // the window lost the keyboard
        if Instant::now() > self.settle { self.full = self.fills(); } if CLOSED.swap(false, Relaxed) { self.closed = true; }
    }
}
impl Drop for Window { fn drop(&mut self) { let _p = Pool::new(); msg!(self.window, "setDelegate:", Id = NIL); msg!(self.window, "orderOut:", Id = NIL); msg!(self.window, "close"); drop_it(self.layer); drop_it(self.window); } }
/// The size of the window in points, where Vulkan cannot tell it: here it can.
pub fn size() -> Option<(u32, u32)> { None }
