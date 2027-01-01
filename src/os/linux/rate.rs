//! The screens, as the desktop describes them (RandR), and their variable refresh rate, as the kernel does (`vrr`).
use super::{vrr, wayland};
use crate::video::rate::{Hdr, Seen, Vrr};
use std::ffi::{c_char, c_int, c_void};
use std::ptr::{null, null_mut};
type Conn = *mut c_void;
#[repr(C)]
struct Roots { data: *const u32, rem: c_int, index: c_int } // each begins with its root window
#[repr(C)]
#[derive(Clone, Copy)]
struct Place { head: [u8; 8], root_or_child: u32, x: i16, y: i16, w: u16, h: u16 }
#[repr(C)]
struct Resources { head: [u8; 8], time: u32, config: u32, crtcs: u16, outputs: u16, modes: u16, names: u16, pad: [u8; 8] }
#[repr(C)]
#[derive(Clone, Copy)]
struct Crtc { head: [u8; 8], time: u32, x: i16, y: i16, w: u16, h: u16, mode: u32, turned: [u16; 2], outputs: [u16; 2] } // then the numbers of its outputs
#[repr(C)]
struct Output { head: [u8; 8], time: u32, crtc: u32, mm: [u32; 2], state: [u8; 2], crtcs: u16, modes: u16, liked: u16, clones: u16, name: u16 } // then the numbers of the first, second and fourth, and its name
#[repr(C)]
#[derive(Clone, Copy)]
struct Mode { id: u32, size: [u16; 2], clock: u32, across: [u16; 4], down: [u16; 3], name: u16, flags: u32 } // across: start and end of the pulse, total, skew; down: the same without skew
crate::library!(Xcb [c"libxcb.so.1", c"libxcb.so"] {
    fn xcb_connect(*const c_char, *mut c_int) -> Conn;
    fn xcb_connection_has_error(Conn) -> c_int;
    fn xcb_disconnect(Conn);
    fn xcb_get_setup(Conn) -> *const c_void;
    fn xcb_setup_roots_iterator(*const c_void) -> Roots;
    fn xcb_get_geometry(Conn, u32) -> u32;
    fn xcb_get_geometry_reply(Conn, u32, *mut c_void) -> *mut Place;
    fn xcb_translate_coordinates(Conn, u32, u32, i16, i16) -> u32;
    fn xcb_translate_coordinates_reply(Conn, u32, *mut c_void) -> *mut Place;
});
crate::library!(Randr [c"libxcb-randr.so.0", c"libxcb-randr.so"] {
    fn xcb_randr_get_screen_resources_current(Conn, u32) -> u32;
    fn xcb_randr_get_screen_resources_current_reply(Conn, u32, *mut c_void) -> *mut Resources;
    fn xcb_randr_get_crtc_info(Conn, u32, u32) -> u32;
    fn xcb_randr_get_crtc_info_reply(Conn, u32, *mut c_void) -> *mut Crtc;
    fn xcb_randr_get_output_info(Conn, u32, u32) -> u32;
    fn xcb_randr_get_output_info_reply(Conn, u32, *mut c_void) -> *mut Output;
});
unsafe extern "C" { fn free(p: *mut c_void); }
/// The answer, copied; the original is given back.
unsafe fn taken<T: Copy>(p: *mut T) -> Option<T> { unsafe { let r = p.as_ref().copied(); free(p.cast()); r } }
/// Every screen in use: its place, its pictures per second and its name.
fn every(x: &Randr, c: Conn, root: u32) -> Vec<(Crtc, f32, String)> {
    let mut v = vec![]; unsafe {
        let res = (x.xcb_randr_get_screen_resources_current_reply)(c, (x.xcb_randr_get_screen_resources_current)(c, root), null_mut()); let Some(h) = res.as_ref() else { return v }; let list = res.add(1).cast::<u32>(); let modes = list.add(h.crtcs as usize + h.outputs as usize).cast::<Mode>();
        for i in 0..h.crtcs as usize {
            let p = (x.xcb_randr_get_crtc_info_reply)(c, (x.xcb_randr_get_crtc_info)(c, *list.add(i), h.config), null_mut()); let Some(k) = p.as_ref().copied() else { continue }; let output = if k.outputs[0] > 0 { *p.cast::<u8>().add(32).cast::<u32>() } else { 0 }; free(p.cast()); if k.mode == 0 { continue; }
            let Some(m) = (0..h.modes as usize).map(|i| modes.add(i).read_unaligned()).find(|m| m.id == k.mode) else { continue }; let points = m.across[2] as f32 * m.down[2] as f32; let mut name = String::new();
            if output != 0 { let o = (x.xcb_randr_get_output_info_reply)(c, (x.xcb_randr_get_output_info)(c, output, h.config), null_mut()); if let Some(i) = o.as_ref() { let at = 36 + 4 * (i.crtcs as usize + i.modes as usize + i.clones as usize); name = String::from_utf8_lossy(std::slice::from_raw_parts(o.cast::<u8>().add(at), i.name as usize)).into_owned(); } free(o.cast()); }
            v.push((k, if points > 0.0 { m.clock as f32 / points } else { 0.0 }, name));
        } free(res.cast());
    } v
}
fn ask(x: &Xcb, r: &Randr, c: Conn, window: u32) -> Option<(f32, Vrr, Hdr)> {
    let (root, (mx, my)) = unsafe {
        let g = taken((x.xcb_get_geometry_reply)(c, (x.xcb_get_geometry)(c, window), null_mut()))?; let root = g.root_or_child;
        let at = (x.xcb_translate_coordinates_reply)(c, (x.xcb_translate_coordinates)(c, window, root, (g.w / 2) as i16, (g.h / 2) as i16), null_mut()); (root, { let a = at.as_ref()?; let v = (a.x as i32, a.y as i32); free(at.cast()); v }) // its middle, on the desktop
    };
    let (k, hz, name) = every(r, c, root).into_iter().find(|(k, hz, _)| *hz > 0.0 && (k.x as i32..k.x as i32 + k.w as i32).contains(&mx) && (k.y as i32..k.y as i32 + k.h as i32).contains(&my))?; let (vrr, hdr) = vrr::named(&vrr::all(), &name, (k.w as u32, k.h as u32)); Some((hz, vrr, hdr))
}
/// Every screen in use.
pub fn screens() -> Vec<Seen> {
    let (Some(x), Some(r)) = (Xcb::open(), Randr::open()) else { return vec![] }; let mut v = vec![];
    unsafe {
        let c = (x.xcb_connect)(null(), null_mut()); if (x.xcb_connection_has_error)(c) == 0 { let root = *(x.xcb_setup_roots_iterator)((x.xcb_get_setup)(c)).data; let all = vrr::all(); for (k, hz, name) in every(&r, c, root) { let (vrr, hdr) = vrr::named(&all, &name, (k.w as u32, k.h as u32)); v.push(Seen { w: k.w as u32, h: k.h as u32, hz, vrr, hdr }); } } (x.xcb_disconnect)(c);
    } v
}
/// Asks again and again how many pictures per second the screen shows where the window is, on a connection of its own.
pub struct Rate(Option<(Xcb, Randr, Conn, u32)>); // none: the window itself knows its screen, under Wayland
impl Rate {
    pub fn new((_, window): crate::video::window::Place) -> Option<Rate> { if wayland::here() { return Some(Rate(None)); } let (x, r) = (Xcb::open()?, Randr::open()?); let c = unsafe { (x.xcb_connect)(null(), null_mut()) }; Some(Rate(Some((x, r, c, window as u32)))) }
    /// None: no longer.
    pub fn ask(&mut self) -> Option<Option<(f32, Vrr, Hdr)>> {
        let Some((x, r, c, window)) = &self.0 else { return Some(wayland::screen().map(|(name, size, hz)| { let (vrr, hdr) = vrr::named(&vrr::all(), &name, size); (hz, vrr, hdr) })) }; (unsafe { (x.xcb_connection_has_error)(*c) } == 0).then(|| ask(x, r, *c, *window))
    }
}
impl Drop for Rate { fn drop(&mut self) { if let Some((x, _, c, _)) = &self.0 { unsafe { (x.xcb_disconnect)(*c) }; } } }
