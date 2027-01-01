//! The game's window on Windows.
use super::{Handle, wide};
use crate::stop;
use crate::video::window::{Desk, ENTER, F11, ID, LEFT_ALT, Place, fit};
use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
#[repr(C)] struct Class { size: u32, style: u32, f: extern "system" fn(Handle, u32, usize, isize) -> isize, extra: [i32; 2], program: Handle, icon: Handle, cursor: Handle, brush: Handle, menu: *const u16, name: *const u16, small: Handle }
#[repr(C)] struct Message { window: Handle, kind: u32, w: usize, l: isize, time: u32, at: [i32; 2], more: u32 }
#[repr(C)] struct Picture { size: u32, w: i32, h: i32, planes: u16, bits: u16, rest: [u32; 6] }
#[repr(C)] struct Icon { icon: i32, spot: [u32; 2], mask: Handle, colour: Handle }
#[link(name = "user32")]
unsafe extern "system" {
    fn MapVirtualKeyW(k: u32, how: u32) -> u32;
    fn RegisterClassExW(c: *const Class) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, program: Handle, arg: *const c_void) -> Handle;
    fn DestroyWindow(w: Handle) -> i32;
    fn DefWindowProcW(w: Handle, m: u32, a: usize, b: isize) -> isize;
    fn PeekMessageW(m: *mut Message, w: Handle, from: u32, to: u32, take: u32) -> i32;
    fn TranslateMessage(m: *const Message) -> i32;
    fn DispatchMessageW(m: *const Message) -> isize;
    fn ShowWindow(w: Handle, how: i32) -> i32;
    fn SetForegroundWindow(w: Handle) -> i32;
    fn SetWindowTextW(w: Handle, t: *const u16) -> i32;
    fn SetWindowLongPtrW(w: Handle, i: i32, v: isize) -> isize;
    fn SetWindowPos(w: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetWindowRect(w: Handle, r: *mut [i32; 4]) -> i32;
    fn GetClientRect(w: Handle, r: *mut [i32; 4]) -> i32;
    fn AdjustWindowRectExForDpi(r: *mut [i32; 4], style: u32, menu: i32, ex: u32, dpi: u32) -> i32;
    fn GetDpiForWindow(w: Handle) -> u32;
    fn GetDC(w: Handle) -> Handle;
    fn ReleaseDC(w: Handle, d: Handle) -> i32;
    fn LoadCursorW(p: Handle, n: usize) -> Handle;
    fn SetCursor(c: Handle) -> Handle;
    fn ValidateRect(w: Handle, r: *const i32) -> i32;
    fn CreateIconIndirect(i: *const Icon) -> Handle;
    fn SendMessageW(w: Handle, m: u32, a: usize, b: isize) -> isize;
    fn OpenClipboard(w: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(kind: u32, h: Handle) -> Handle;
    fn GetClipboardData(kind: u32) -> Handle;
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" { fn SetDIBitsToDevice(d: Handle, x: i32, y: i32, w: u32, h: u32, sx: i32, sy: i32, first: u32, lines: u32, p: *const u32, i: *const Picture, u: u32) -> i32; fn CreateBitmap(w: i32, h: i32, planes: u32, bits: u32, p: *const c_void) -> Handle; fn DeleteObject(o: Handle) -> i32; }
#[link(name = "kernel32")]
unsafe extern "system" { fn GetModuleHandleW(n: *const u16) -> Handle; fn GlobalAlloc(f: u32, n: usize) -> Handle; fn GlobalLock(h: Handle) -> *mut u16; fn GlobalUnlock(h: Handle) -> i32; fn GlobalSize(h: Handle) -> usize; }
#[link(name = "shell32")]
unsafe extern "system" { fn SetCurrentProcessExplicitAppUserModelID(n: *const u16) -> i32; }
thread_local! { static HEARD: RefCell<Vec<(u32, usize, isize)>> = const { RefCell::new(vec![]) }; static POINTER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Messages are only noted; `poll` deals with them.
extern "system" fn hear(w: Handle, m: u32, a: usize, b: isize) -> isize {
    let note = || HEARD.with(|h| h.borrow_mut().push((m, a, b))); let desk = POINTER.get();
    match m {
        0x10 => { note(); 0 } 0x14 => 1, 0xf if desk => { note(); unsafe { ValidateRect(w, null()); } 0 } // to close; the background is ours; to be drawn again
        0x104 if a == 0x73 => unsafe { DefWindowProcW(w, m, a, b) }, 0x100 | 0x101 | 0x104 | 0x105 | 0x102 | 0x200 | 0x201 | 0x20a => { note(); 0 } // Alt+F4 is Windows's; keys, letters, pointer
        5 | 7 | 8 => { note(); 0 } 0x20 if !desk && b as u16 == 1 => { unsafe { SetCursor(null_mut()); } 1 } // size, keyboard lost; no pointer over the game
        0x112 if !desk && matches!(a & 0xfff0, 0xf140 | 0xf170 | 0xf100) => 0, _ => unsafe { DefWindowProcW(w, m, a, b) } // no screen saver while playing, nor the menu of the Alt key
    }
}
/// Everything is measured in real points of the screen, whatever its scale.
pub fn real_sizes() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| unsafe { SetProcessDpiAwarenessContext(-4); SetCurrentProcessExplicitAppUserModelID(wide(ID).as_ptr()); }); }
const FRAMED: u32 = 0x00cf_0000;
const BARE: u32 = 0x8000_0000;
/// Linux's number of a key, from its place on the keyboard: the same for the common ones.
fn code(l: isize) -> u8 {
    let s = (l >> 16) as u8; if l >> 24 & 1 == 0 { return if s == 0x45 { 119 } else { s }; }
    match s { 0x1c => 96, 0x1d => 97, 0x35 => 98, 0x37 => 99, 0x38 => 100, 0x47 => 102, 0x48 => 103, 0x49 => 104, 0x4b => 105, 0x4d => 106, 0x4f => 107, 0x50 => 108, 0x51 => 109, 0x52 => 110, 0x53 => 111, 0x45 => 69, 0x5b => 125, 0x5c => 126, 0x5d => 127, _ => 0 }
}
pub struct Window { window: Handle, program: Handle, alt: bool, down: [bool; 256], half: u16, was: [i32; 4], pub closed: bool, pub full: bool, pub screen: [u32; 2], pub keys: Vec<(u32, bool)>, pub desk: Option<Desk>, pub text: String } // text: what was typed or pasted; keys: what happened since they were last emptied, by Linux key code; half: the first part of a rare character; was: where the window stood before it filled the screen
impl Window {
    pub fn new(name: &str, w: u32, h: u32, full: bool) -> Window { Self::make(name, w, h, full, None) }
    /// An ordinary window, with a pointer, in which pictures are put with `show`.
    pub fn plain(name: &str, w: u32, h: u32) -> Window { Self::make(name, w, h, false, Some(Desk::default())) }
    fn make(name: &str, w: u32, h: u32, full: bool, desk: Option<Desk>) -> Window {
        for code in (12..54u8).chain([86]) { let c = unsafe { MapVirtualKeyW(MapVirtualKeyW(code as u32, 3), 2) } & 0xffff; if let Some(c) = char::from_u32(c).filter(|c| *c != '\0') { crate::input::keys::learn(code, c); } }
        real_sizes(); POINTER.set(desk.is_some()); HEARD.with(|h| h.borrow_mut().clear());
        unsafe {
            let program = GetModuleHandleW(null()); let class = wide(ID); let c = Class { size: std::mem::size_of::<Class>() as u32, style: 0, f: hear, extra: [0; 2], program, icon: null_mut(), cursor: LoadCursorW(null_mut(), 32512), brush: null_mut(), menu: null(), name: class.as_ptr(), small: null_mut() }; RegisterClassExW(&c);
            let window = CreateWindowExW(0, class.as_ptr(), wide(name).as_ptr(), FRAMED, 100, 100, 640, 480, null_mut(), null_mut(), program, null()); if window.is_null() { stop!("cannot open a window: {}", std::io::Error::last_os_error()); }
            let mut me = Window { window, program, alt: false, down: [false; 256], half: 0, was: [0; 4], closed: false, full: false, screen: [0; 2], keys: vec![], desk, text: String::new() }; let s = super::rate::around(window); me.screen = [(s[2] - s[0]) as u32, (s[3] - s[1]) as u32]; me.resize(w, h); if full { me.fullscreen(true); }
            ShowWindow(window, 5); SetForegroundWindow(window); let s = me.inside(); if let Some(d) = &mut me.desk { d.size = s; d.stale = true; } me
        }
    }
    /// What Vulkan needs to know to draw there.
    pub fn place(&self) -> Place { (self.program, self.window as usize) }
    fn inside(&self) -> [u32; 2] { let mut r = [0; 4]; unsafe { GetClientRect(self.window, &mut r); } [r[2] as u32, r[3] as u32] }
    /// Puts a picture as large as the window there: 0x00RRGGBB.
    pub fn show(&self, picture: &[u32], w: u32, h: u32) { let i = Picture { size: 40, w: w as i32, h: -(h as i32), planes: 1, bits: 32, rest: [0; 6] }; if w == 0 || h == 0 || picture.len() < (w * h) as usize { return; } unsafe { let d = GetDC(self.window); SetDIBitsToDevice(d, 0, 0, w, h, 0, 0, 0, h, picture.as_ptr(), &i, 0); ReleaseDC(self.window, d); } }
    pub fn title(&self, t: &str) { unsafe { SetWindowTextW(self.window, wide(t).as_ptr()); } }
    /// The picture shown for it in the task bar: width, height and points, for each size.
    pub fn icon(&self, v: &[u32]) {
        let mut i = 0; let mut all = vec![]; while i + 2 <= v.len() { let (w, h) = (v[i] as usize, v[i + 1] as usize); all.push((w, &v[i + 2..i + 2 + w * h])); i += 2 + w * h; }
        for (which, least) in [(0usize, 24), (1, 48)] { let Some((w, p)) = all.iter().find(|a| a.0 >= least).or(all.last()) else { return }; let w = *w as i32; let empty = vec![0u8; (w * w) as usize]; unsafe { let i = Icon { icon: 1, spot: [0; 2], mask: CreateBitmap(w, w, 1, 1, empty.as_ptr().cast()), colour: CreateBitmap(w, w, 1, 32, p.as_ptr().cast()) }; let made = CreateIconIndirect(&i); DeleteObject(i.mask); DeleteObject(i.colour); SendMessageW(self.window, 0x80, which, made as isize); } }
    }
    pub fn fullscreen(&mut self, on: bool) {
        if on == self.full { return; } self.full = on;
        unsafe { if on { GetWindowRect(self.window, &mut self.was); let s = super::rate::around(self.window); SetWindowLongPtrW(self.window, -16, (BARE | 0x1000_0000) as isize); SetWindowPos(self.window, null_mut(), s[0], s[1], s[2] - s[0], s[3] - s[1], 0x24); } else { let r = self.was; SetWindowLongPtrW(self.window, -16, (FRAMED | 0x1000_0000) as isize); SetWindowPos(self.window, null_mut(), r[0], r[1], r[2] - r[0], r[3] - r[1], 0x24); } }
    }
    /// The size it has when it does not fill the screen.
    pub fn resize(&self, w: u32, h: u32) {
        let (w, h) = fit(self.screen, w, h); let mut r = [0, 0, w as i32, h as i32]; unsafe { AdjustWindowRectExForDpi(&mut r, FRAMED, 0, 0, GetDpiForWindow(self.window)); let s = super::rate::around(self.window); let (w, h) = (r[2] - r[0], r[3] - r[1]); SetWindowPos(self.window, null_mut(), s[0] + (s[2] - s[0] - w) / 2, s[1] + ((s[3] - s[1] - h) / 2).max(0), w, h, 0x14); }
    }
    /// Puts a text where every program can paste it from.
    pub fn copy(&mut self, t: &str) { let t = wide(t); unsafe { if OpenClipboard(self.window) == 0 { return; } EmptyClipboard(); let m = GlobalAlloc(2, t.len() * 2); let p = GlobalLock(m); if !p.is_null() { p.copy_from_nonoverlapping(t.as_ptr(), t.len()); GlobalUnlock(m); SetClipboardData(13, m); } CloseClipboard(); } }
    /// Asks for what was copied elsewhere: it comes into `text` at the next look.
    pub fn paste(&self) { HEARD.with(|h| h.borrow_mut().push((0x302, 0, 0))); }
    fn pasted(&mut self) { unsafe { if OpenClipboard(self.window) == 0 { return; } let m = GetClipboardData(13); if !m.is_null() { let p = GlobalLock(m); if !p.is_null() { let t = std::slice::from_raw_parts(p, (GlobalSize(m) / 2).min(1024)); self.text += &String::from_utf16_lossy(t.split(|c| *c == 0).next().unwrap_or(&[])); GlobalUnlock(m); } } CloseClipboard(); } }
    fn key(&mut self, code: u8, down: bool) {
        if self.down[code as usize] == down { return; } self.down[code as usize] = down; if code == LEFT_ALT { self.alt = down; }
        if down && (code == F11 || (code == ENTER && self.alt)) { self.fullscreen(!self.full); return; } self.keys.push((code as u32, down));
    }
    /// What a key writes, by the player's own keyboard. A code only has letters and digits: the row of digits gives them with or without Shift, as on a French keyboard.
    fn letter(&mut self, unit: u16, place: isize) {
        if unit == 0x16 { if self.desk.is_none() { self.paste(); } return; } if (0xd800..0xdc00).contains(&unit) { self.half = unit; return; } let Some(Ok(c)) = char::decode_utf16([self.half, unit].into_iter().filter(|u| *u != 0)).next() else { return }; self.half = 0; if c.is_control() { return; }
        if let Some(d) = &mut self.desk { d.text.push(c); return; } let s = (place >> 16) as u8; let c = if c.is_ascii_alphanumeric() || !(2..=11).contains(&s) { c } else { (b'0' + (s - 1) % 10) as char }; if self.text.len() < 256 { self.text.push(c); }
    }
    /// Handles what happened since the last call.
    pub fn poll(&mut self) {
        let mut m = Message { window: null_mut(), kind: 0, w: 0, l: 0, time: 0, at: [0; 2], more: 0 }; unsafe { while PeekMessageW(&mut m, null_mut(), 0, 0, 1) != 0 { TranslateMessage(&m); DispatchMessageW(&m); } }
        for (m, a, b) in HEARD.with(|h| std::mem::take(&mut *h.borrow_mut())) {
            match m {
                0x100 | 0x104 => { let k = code(b); if self.down[k as usize] && let Some(d) = &mut self.desk { d.again.push(k as u32); } self.key(k, true); }
                0x101 | 0x105 => self.key(code(b), false), 0x102 => self.letter(a as u16, b), 0x302 => self.pasted(),
                0x200 | 0x201 => if let Some(d) = &mut self.desk { d.at = [b as i16 as f32, (b >> 16) as i16 as f32]; if m == 0x201 { d.clicks += 1; } }
                0x20a => if let Some(d) = &mut self.desk { let n = (a >> 16) as i16; d.wheel -= (n / 120) as i32 + if n % 120 != 0 { n.signum() as i32 } else { 0 }; }
                5 => { let s = [b as u16 as u32, (b >> 16) as u16 as u32]; if let Some(d) = &mut self.desk && s != d.size && s[0] > 0 { d.size = s; d.stale = true; } }
                0xf => if let Some(d) = &mut self.desk { d.stale = true; }
                7 => if let Some(d) = &mut self.desk { d.away = false; }
                8 => { if let Some(d) = &mut self.desk { d.away = true; } for k in 0..=255 { self.key(k, false); } } // the window lost the keyboard
                0x10 => self.closed = true, _ => {}
            }
        }
    }
}
impl Drop for Window { fn drop(&mut self) { unsafe { DestroyWindow(self.window); } } }
/// The size of the window in points, where Vulkan cannot tell it: here it can.
pub fn size() -> Option<(u32, u32)> { None }
