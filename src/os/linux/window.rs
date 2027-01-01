//! The game's window on Linux, spoken to directly through XCB (works under X11 and, through XWayland, under Wayland); for HDR under Wayland, `wayland` does the same without X11.
use crate::stop;
pub use super::wayland::size;
use crate::video::window::{Desk, ENTER, F11, ID, LEFT_ALT, Place, fit};
use std::ffi::{c_char, c_int, c_void};
use std::ptr::null_mut;
type Conn = *mut c_void;
#[repr(C)]
struct Roots { data: *const Root, rem: c_int, index: c_int }
#[repr(C)]
struct Root { root: u32, colormap: u32, white: u32, black: u32, masks: u32, size: [u16; 2], mm: [u16; 2], maps: [u16; 2], visual: u32, stores: u8, under: u8, depth: u8 }
#[repr(C)]
struct AtomReply { kind: u8, pad: u8, sequence: u16, length: u32, atom: u32 }
/// Any event: 32 bytes and the full sequence number.
#[repr(C)]
#[derive(Clone, Copy)]
struct Event { kind: u8, detail: u8, sequence: u16, words: [u32; 7], full: u32 }
crate::library!(Xcb [c"libxcb.so.1", c"libxcb.so"] {
    fn xcb_connect(*const c_char, *mut c_int) -> Conn;
    fn xcb_connection_has_error(Conn) -> c_int;
    fn xcb_disconnect(Conn);
    fn xcb_get_setup(Conn) -> *const c_void;
    fn xcb_setup_roots_iterator(*const c_void) -> Roots;
    fn xcb_screen_next(*mut Roots);
    fn xcb_generate_id(Conn) -> u32;
    fn xcb_create_pixmap(Conn, u8, u32, u32, u16, u16) -> u32;
    fn xcb_create_gc(Conn, u32, u32, u32, *const u32) -> u32;
    fn xcb_poly_fill_rectangle(Conn, u32, u32, u32, *const [u16; 4]) -> u32;
    fn xcb_create_cursor(Conn, u32, u32, u32, u16, u16, u16, u16, u16, u16, u16, u16) -> u32;
    fn xcb_free_cursor(Conn, u32) -> u32;
    fn xcb_free_gc(Conn, u32) -> u32;
    fn xcb_free_pixmap(Conn, u32) -> u32;
    fn xcb_create_window(Conn, u8, u32, u32, i16, i16, u16, u16, u16, u16, u32, u32, *const u32) -> u32;
    fn xcb_configure_window(Conn, u32, u16, *const u32) -> u32;
    fn xcb_destroy_window(Conn, u32) -> u32;
    fn xcb_map_window(Conn, u32) -> u32;
    fn xcb_change_property(Conn, u8, u32, u32, u32, u8, u32, *const c_void) -> u32;
    fn xcb_intern_atom(Conn, u8, u16, *const c_char) -> u32;
    fn xcb_intern_atom_reply(Conn, u32, *mut *mut c_void) -> *mut AtomReply;
    fn xcb_send_event(Conn, u8, u32, u32, *const Event) -> u32;
    fn xcb_poll_for_event(Conn) -> *mut Event;
    fn xcb_put_image(Conn, u8, u32, u32, u16, u16, i16, i16, u8, u8, u32, *const c_void) -> u32;
    fn xcb_get_keyboard_mapping(Conn, u8, u8) -> u32;
    fn xcb_get_keyboard_mapping_reply(Conn, u32, *mut *mut c_void) -> *mut Keymap;
    fn xcb_set_selection_owner(Conn, u32, u32, u32) -> u32;
    fn xcb_convert_selection(Conn, u32, u32, u32, u32, u32) -> u32;
    fn xcb_get_property(Conn, u8, u32, u32, u32, u32, u32) -> u32;
    fn xcb_get_property_reply(Conn, u32, *mut *mut c_void) -> *mut Property;
    fn xcb_flush(Conn) -> c_int;
});
crate::library!(Pointers [c"libxcb-cursor.so.0"] {
    fn xcb_cursor_context_new(Conn, *const Root, *mut *mut c_void) -> c_int;
    fn xcb_cursor_load_cursor(*mut c_void, *const c_char) -> u32;
    fn xcb_cursor_context_free(*mut c_void);
});
unsafe extern "C" { fn free(p: *mut c_void); }
#[repr(C)]
struct Keymap { kind: u8, each: u8, sequence: u16, length: u32, pad: [u32; 6] }
#[repr(C)]
struct Property { kind: u8, bits: u8, sequence: u16, length: u32, of: u32, left: u32, n: u32, pad: [u32; 3] }
/// What is written on a key: also the accents it only prepares.
pub fn engraved(s: u32) -> Option<char> { match s { 0x21..0x100 => char::from_u32(s), 0xfe50 => Some('`'), 0xfe51 => Some('´'), 0xfe52 => Some('^'), 0xfe53 => Some('~'), 0xfe57 => Some('¨'), 0x100_0100.. => char::from_u32(s - 0x100_0000), _ => None } }
/// What the keys write, by the player's own keyboard layout.
#[derive(Default)]
struct Layout { symbols: Vec<u32>, each: usize }
impl Layout {
    /// The character a key gives with the player's own keyboard layout.
    fn letter(&self, key: u8, state: u32) -> Option<char> {
        let (group, shift, third) = ((state >> 13 & 1) as usize, state & 1, state & 0x80 != 0); if state & 0x0c != 0 { return None; } // with Control or Alt it is an order
        let of = |i: usize| (i < self.each).then(|| self.symbols.get((key as usize).checked_sub(8)? * self.each + i).copied()).flatten().filter(|s| *s != 0); let base = if third && self.each > 4 { 4 } else { group * 2 };
        let mut c = symbol(of(base + shift as usize).or_else(|| of(base))?)?; if state & 2 != 0 && c.is_alphabetic() { c = if shift != 0 { c.to_lowercase().next()? } else { c.to_uppercase().next()? }; } Some(c)
    }
    /// The same for a code, which only has letters and digits: the row of digits gives them with or without Shift, as on a French keyboard.
    fn code_letter(&self, key: u8, state: u32, c: char) -> char { if c.is_alphanumeric() && c.is_ascii() { c } else { self.digit(key, state).unwrap_or(c) } }
    fn digit(&self, key: u8, state: u32) -> Option<char> { self.letter(key, state & !0x81 | !state & 1).filter(|c| c.is_ascii_digit()) }
}
/// The state of Shift, Control and both Alt keys as X tells it, from the keys held: some servers leave it out.
fn held(down: &[bool; 256]) -> u32 { let d = |a: usize, b: usize, v: u32| if down[a] || down[b] { v } else { 0 }; d(42, 54, 1) | d(29, 97, 4) | d(56, 56, 8) | d(100, 100, 0x80) }
fn symbol(s: u32) -> Option<char> { match s { 0x20..=0x7e | 0xa0..=0xff => char::from_u32(s), 0xffaa..=0xffb9 => char::from_u32(s - 0xff80), 0x13bc => Some('Œ'), 0x13bd => Some('œ'), 0x20ac => Some('€'), 0x0100_0100..=0x0110_ffff => char::from_u32(s - 0x0100_0000), _ => None } }
const ATOM: u32 = 4;
const CARDINAL: u32 = 6;
const STRING: u32 = 31;
pub struct Window { way: Option<super::wayland::Way>, x: Xcb, connection: Conn, id: u32, depth: u8, gc: u32, root: u32, state: u32, full_atom: u32, delete: u32, name_atom: u32, utf8: u32, alt: bool, down: [bool; 256], next: Option<Event>, pub closed: bool, pub full: bool, pub screen: [u32; 2], pub keys: Vec<(u32, bool)>, pub desk: Option<Desk>, layout: Layout, pub text: String, clipboard: u32, given: String } // text: what was typed or pasted; clipboard, given: the desktop's, and what we put there; keys: what happened since they were last emptied, by Linux key code: the place of the key, whatever the layout
impl Window {
    /// What Vulkan needs to know to draw there.
    pub fn place(&self) -> Place { if let Some(w) = &self.way { return w.place(); } (self.connection, self.id as usize) }
    pub fn new(name: &str, w: u32, h: u32, full: bool) -> Window {
        let way = if super::wayland::wanted() { super::wayland::Way::new(name, w, h, full) } else { None }; let (Some(way), Some(x)) = (way, Xcb::open()) else { return Self::make(name, w, h, full, None) }; let mut me = Self::empty(x, null_mut()); (me.screen, me.full, me.way) = (way.around(), full, Some(way)); me
    }
    fn empty(x: Xcb, connection: Conn) -> Window { Window { way: None, x, connection, id: 0, depth: 0, gc: 0, root: 0, state: 0, full_atom: 0, delete: 0, name_atom: 0, utf8: 0, alt: false, down: [false; 256], next: None, closed: false, full: false, screen: [0; 2], keys: vec![], desk: None, layout: Layout::default(), text: String::new(), clipboard: 0, given: String::new() } }
    /// An ordinary window, with a pointer, in which pictures are put with `show`.
    pub fn plain(name: &str, w: u32, h: u32) -> Window {
        Self::make_for(name, w, h, false, Some(Desk::default()), ID)
    }
    pub fn plain_installer(name: &str, w: u32, h: u32) -> Window {
        Self::make_for(name, w, h, false, Some(Desk::default()), "jakx-installer")
    }
    fn learn_keys(&mut self) {
        let me = self; let r = unsafe { (me.x.xcb_get_keyboard_mapping_reply)(me.connection, (me.x.xcb_get_keyboard_mapping)(me.connection, 8, 248), null_mut()) };
        if let Some(m) = unsafe { r.as_ref() } { me.layout.each = m.each as usize; me.layout.symbols = unsafe { std::slice::from_raw_parts(r.add(1).cast::<u32>(), m.length as usize) }.to_vec(); } unsafe { free(r.cast()); }
        if me.layout.each > 0 { for code in (12..54u8).chain([86]) { let s = me.layout.symbols.get(code as usize * me.layout.each).copied().unwrap_or(0); if let Some(c) = engraved(s) { crate::input::keys::learn(code, c); } } }
    }
    /// Puts a picture as large as the window there: 0x00RRGGBB.
    pub fn show(&self, picture: &[u32], w: u32, h: u32) {
        if w == 0 || self.desk.is_none() { return; } let deep: Vec<u32>; let picture = if self.depth == 30 { deep = picture.iter().map(|p| (p >> 16 & 255) << 22 | (p >> 8 & 255) << 12 | (p & 255) << 2).collect(); &deep } else { picture };
        let rows = (60000 / w).max(1); for (i, p) in picture[..(w * h) as usize].chunks((w * rows) as usize).enumerate() { unsafe { (self.x.xcb_put_image)(self.connection, 2, self.id, self.gc, w as u16, (p.len() as u32 / w) as u16, 0, (i as u32 * rows) as i16, 0, self.depth, p.len() as u32 * 4, p.as_ptr().cast()); } } unsafe { (self.x.xcb_flush)(self.connection); }
    }
    fn make(name: &str, w: u32, h: u32, full: bool, desk: Option<Desk>) -> Window {
        Self::make_for(name, w, h, full, desk, ID)
    }
    fn make_for(name: &str, w: u32, h: u32, full: bool, desk: Option<Desk>, id: &str) -> Window {
        let Some(x) = Xcb::open() else { stop!("cannot open a window: libxcb is not installed") }; let mut n = 0; let c = unsafe { (x.xcb_connect)(std::ptr::null(), &mut n) }; if unsafe { (x.xcb_connection_has_error)(c) } != 0 { unsafe { (x.xcb_disconnect)(c) }; stop!("cannot open a window: no X11 or XWayland display"); }
        let mut me = Self::empty(x, c); (me.full, me.desk) = (full, desk); let x = &me.x;
        unsafe {
            let mut it = (x.xcb_setup_roots_iterator)((x.xcb_get_setup)(c)); for _ in 0..n { (x.xcb_screen_next)(&mut it); } let s = &*it.data; me.root = s.root; me.screen = s.size.map(u32::from); let (w, h) = fit(me.screen, w, h); me.id = (x.xcb_generate_id)(c);
            let none = (x.xcb_generate_id)(c); (x.xcb_create_pixmap)(c, 1, none, s.root, 1, 1); let gc = (x.xcb_generate_id)(c); (x.xcb_create_gc)(c, gc, none, 4, &0); (x.xcb_poly_fill_rectangle)(c, none, gc, 1, &[0, 0, 1, 1]);
            let cursor = (x.xcb_generate_id)(c); (x.xcb_create_cursor)(c, cursor, none, none, 0, 0, 0, 0, 0, 0, 0, 0); // no pointer over the game
            if let Some(d) = &mut me.desk {
                d.size = [w, h]; me.depth = s.depth; let mut arrow = 0; if let Some(p) = Pointers::open() { let mut k = null_mut(); if (p.xcb_cursor_context_new)(c, it.data, &mut k) >= 0 { arrow = (p.xcb_cursor_load_cursor)(k, c"left_ptr".as_ptr()); (p.xcb_cursor_context_free)(k); } }
                let v = [0, 1 | 2 | 4 | 64 | 1 << 15 | 1 << 21 | 1 << 17, arrow]; (x.xcb_create_window)(c, 0, me.id, s.root, 0, 0, w as u16, h as u16, 0, 1, s.visual, 1 | 1 << 11 | if arrow != 0 { 1 << 14 } else { 0 }, v.as_ptr()); me.gc = (x.xcb_generate_id)(c); (x.xcb_create_gc)(c, me.gc, me.id, 0, &0);
            } else {
            let v = [s.black, 1 | 2 | 1 << 21 | 1 << 17, cursor]; // key press and release, focus, structure
            (x.xcb_create_window)(c, 0, me.id, s.root, 0, 0, w as u16, h as u16, 0, 1, s.visual, 2 | 1 << 11 | 1 << 14, v.as_ptr()); } (x.xcb_free_cursor)(c, cursor); (x.xcb_free_gc)(c, gc); (x.xcb_free_pixmap)(c, none);
        }
        let protocols = me.atom("WM_PROTOCOLS"); me.delete = me.atom("WM_DELETE_WINDOW"); me.state = me.atom("_NET_WM_STATE"); me.full_atom = me.atom("_NET_WM_STATE_FULLSCREEN"); me.name_atom = me.atom("_NET_WM_NAME"); me.utf8 = me.atom("UTF8_STRING"); me.clipboard = me.atom("CLIPBOARD"); me.learn_keys();
        me.property(protocols, ATOM, 32, &me.delete.to_ne_bytes()); me.property(67, STRING, 8, format!("{id}\0{id}\0").as_bytes()); me.property(me.atom("_KDE_NET_WM_DESKTOP_FILE"), me.utf8, 8, id.as_bytes()); me.property(me.atom("_NET_WM_PID"), CARDINAL, 32, &std::process::id().to_ne_bytes()); // by which the desktop finds the shortcut and its picture
         me.title(name); if full { me.property(me.state, ATOM, 32, &me.full_atom.to_ne_bytes()); }
        unsafe { (me.x.xcb_map_window)(c, me.id); (me.x.xcb_flush)(c); } me
    }
    fn atom(&self, name: &str) -> u32 { unsafe { let r = (self.x.xcb_intern_atom_reply)(self.connection, (self.x.xcb_intern_atom)(self.connection, 0, name.len() as u16, name.as_ptr().cast()), null_mut()); let a = r.as_ref().map_or(0, |r| r.atom); free(r.cast()); a } }
    fn property(&self, p: u32, kind: u32, bits: u8, v: &[u8]) { unsafe { (self.x.xcb_change_property)(self.connection, 0, self.id, p, kind, bits, (v.len() / (bits as usize / 8)) as u32, v.as_ptr().cast()); } }
    pub fn title(&self, t: &str) { if let Some(w) = &self.way { return w.title(t); } self.property(39, STRING, 8, t.as_bytes()); self.property(self.name_atom, self.utf8, 8, t.as_bytes()); unsafe { (self.x.xcb_flush)(self.connection); } }
    /// The picture shown for it in the task bar: width, height and points, for each size.
    pub fn icon(&self, v: &[u32]) { if self.way.is_some() { return; } let b: Vec<u8> = v.iter().flat_map(|w| w.to_ne_bytes()).collect(); self.property(self.atom("_NET_WM_ICON"), CARDINAL, 32, &b); unsafe { (self.x.xcb_flush)(self.connection); } }
    pub fn fullscreen(&mut self, on: bool) {
        if let Some(w) = &mut self.way { w.fullscreen(on); self.full = on; return; }
        let e = Event { kind: 33, detail: 32, sequence: 0, words: [self.id, self.state, on as u32, self.full_atom, 0, 1, 0], full: 0 }; unsafe { (self.x.xcb_send_event)(self.connection, 0, self.root, 1 << 20 | 1 << 19, &e); (self.x.xcb_flush)(self.connection); } self.full = on;
    }
    /// The size it has when it does not fill the screen.
    pub fn resize(&mut self, w: u32, h: u32) { if let Some(o) = &mut self.way { return o.resize(w, h); } let (w, h) = fit(self.screen, w, h); unsafe { (self.x.xcb_configure_window)(self.connection, self.id, 4 | 8, [w, h].as_ptr()); (self.x.xcb_flush)(self.connection); } }
    /// Puts a text where every program can paste it from, as long as the game runs.
    pub fn copy(&mut self, t: &str) { if let Some(w) = &mut self.way { return w.copy(t); } self.given = t.into(); unsafe { (self.x.xcb_set_selection_owner)(self.connection, self.id, self.clipboard, 0); (self.x.xcb_flush)(self.connection); } }
    /// Asks for what was copied elsewhere: it comes into `text` a moment later.
    pub fn paste(&mut self) { if let Some(w) = &mut self.way { return w.paste(); } unsafe { (self.x.xcb_convert_selection)(self.connection, self.id, self.clipboard, self.utf8, self.atom("JAKX_PASTE"), 0); (self.x.xcb_flush)(self.connection); } }
    /// Another program pastes what we gave.
    fn hand_over(&self, w: [u32; 7]) {
        let [time, _, to, selection, kind, place, _] = w; let place = if place == 0 { kind } else { place }; let kinds = self.atom("TARGETS"); let mut done = place;
        let put = |of: u32, bits: u8, v: &[u8]| unsafe { (self.x.xcb_change_property)(self.connection, 0, to, place, of, bits, (v.len() / (bits as usize / 8)) as u32, v.as_ptr().cast()); };
        if kind == kinds { let mut v = kinds.to_ne_bytes().to_vec(); v.extend(self.utf8.to_ne_bytes()); v.extend(STRING.to_ne_bytes()); put(ATOM, 32, &v); } else if kind == self.utf8 || kind == STRING { put(kind, 8, self.given.as_bytes()); } else { done = 0; }
        let e = Event { kind: 31, detail: 0, sequence: 0, words: [time, to, selection, kind, done, 0, 0], full: 0 }; unsafe { (self.x.xcb_send_event)(self.connection, 0, to, 0, &e); (self.x.xcb_flush)(self.connection); }
    }
    fn pasted(&mut self, place: u32) {
        if place == 0 { return; } unsafe { let r = (self.x.xcb_get_property_reply)(self.connection, (self.x.xcb_get_property)(self.connection, 1, self.id, place, 0, 0, 256), null_mut()); if let Some(p) = r.as_ref() && p.bits == 8 { let n = (p.n as usize).min(1024); self.text += &String::from_utf8_lossy(std::slice::from_raw_parts(r.add(1).cast::<u8>(), n)); } free(r.cast()); }
    }
    fn event(&mut self) -> Option<Event> { self.next.take().or_else(|| unsafe { let e = (self.x.xcb_poll_for_event)(self.connection); let r = e.as_ref().copied(); free(e.cast()); r }) }
    fn key(&mut self, code: u8, down: bool) {
        if self.down[code as usize] == down { return; } self.down[code as usize] = down; if code == LEFT_ALT { self.alt = down; }
        if down && (code == F11 || (code == ENTER && self.alt)) { self.fullscreen(!self.full); return; } self.keys.push((code as u32, down));
    }
    /// Handles what happened since the last call.
    pub fn poll(&mut self) {
        if let Some(w) = &mut self.way { let (closed, full, keys, text) = w.poll(); self.closed |= closed; self.full = full; self.screen = w.around(); self.keys.extend(keys); if self.text.len() < 256 { self.text += &text; } return; }
        if unsafe { (self.x.xcb_connection_has_error)(self.connection) } != 0 { self.closed = true; return; }
        while let Some(e) = self.event() {
            match e.kind & 0x7f {
                2 => { let k = e.detail.wrapping_sub(8); let state = e.words[6] & 0xffff | held(&self.down); let c = self.layout.letter(e.detail, state); if let Some(d) = &mut self.desk { if self.down[k as usize] { d.again.push(k as u32); } if let Some(c) = c { d.text.push(c); } } else if self.text.len() < 256 && let Some(c) = c { self.text.push(self.layout.code_letter(e.detail, state, c)); } else if state & 4 != 0 && self.layout.letter(e.detail, 0) == Some('v') { self.paste(); } self.key(k, true) }
                4 | 6 => if let Some(d) = &mut self.desk { d.at = [(e.words[5] as i16) as f32, ((e.words[5] >> 16) as i16) as f32]; if e.kind & 0x7f == 4 { match e.detail { 1 => d.clicks += 1, 4 => d.wheel -= 1, 5 => d.wheel += 1, _ => {} } } }
                12 => if let Some(d) = &mut self.desk { d.stale = true; }
                22 => if let Some(d) = &mut self.desk { let s = [e.words[4] & 0xffff, e.words[4] >> 16]; if s != d.size { d.size = s; d.stale = true; } }
                3 => { self.next = self.event(); if self.next.is_some_and(|n| n.kind & 0x7f == 2 && n.detail == e.detail && n.words[0].wrapping_sub(e.words[0]) < 3) { if self.desk.is_none() { self.next = None; } continue; } self.key(e.detail.wrapping_sub(8), false); } // automatic repeat: the key never moved
                9 => if e.detail != 5 && let Some(d) = &mut self.desk { d.away = false; }
                10 => { if let Some(d) = &mut self.desk && e.words[1] as u8 != 1 { d.away = true; } for k in 0..=255 { self.key(k, false); } } // the window lost the keyboard
                30 => self.hand_over(e.words), 31 => self.pasted(e.words[4]),
                33 if e.words[2] == self.delete => self.closed = true,
                17 => self.closed = true,
                _ => {}
            }
        }
    }
}
impl Drop for Window { fn drop(&mut self) { if self.connection.is_null() { return; } unsafe { (self.x.xcb_destroy_window)(self.connection, self.id); (self.x.xcb_disconnect)(self.connection); } } }
