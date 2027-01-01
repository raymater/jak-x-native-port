//! The console's pictures drawn with Direct3D 9.0c, for the computers of its time (Windows 2000 to 7). It follows `renderer`, without anything that came
//! later: no smoothing of outlines, no textures or letters drawn afresh, no picture in between. The corners arrive in points of the screen already, so
//! that the card only needs pixel shaders 2.0; those are written here, word by word, for want of a compiler on the player's computer.
use super::between::Point as Vtx;
use super::decode::Level;
use super::letters::SIZE as LETTERS;
use super::overlay::Sheet;
use super::renderer::{Area, Part, Z_SCALE, extent, levels, neutral, vtx};
use super::window::Place;
use crate::core::hash::{Map64, bytes_of, hash_bytes, hash_wide};
use crate::core::stop::{env, env_on};
use crate::gs::gs::{Gs, Sink, Vertex, f};
use crate::gs::vram;
use crate::settings::{Controls, VideoSettings};
use crate::signs::{self, Fate, Piece, Pieces, Signs};
use crate::sys::{Handle, com::Object, library_symbol, open_library};
use crate::{call, stop};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{Arc, atomic::Ordering::Relaxed};
// What the shader is told: the same as in gs.frag, for what is kept of it.
const TEXTURE: u32 = 1;
const USE_ALPHA: u32 = 2;
const FOG: u32 = 4;
const REGION: [u32; 2] = [8, 16];
const FORCE_ALPHA: u32 = 32;
const KEEP_FAILED: u32 = 64;
const REPEAT: [u32; 2] = [256, 512];
const FOUR: u32 = 1024;                          // reduces a sharper picture: four places are read
const NO_ALPHA: u32 = 2048;
const FUNCTION: u32 = 12;                        // two bits
const ENTER: u32 = 1 << 14;
const LEAVE: u32 = 1 << 15;
const TEST: u32 = 16;                            // three bits
const OUTPUT: u32 = 20;                          // three bits
const SHADE: u32 = 1 << 24;
const TURNED: u32 = 1 << 25;
const POINT: u32 = 1 << 26;
const WHOLE: u32 = 1 << 28;                      // the mean of a large piece: sixteen places are read
const FACTOR: u32 = 1 << 27;                     // the alpha that comes out is the factor of the blending, not what the console would write
// Direct3D's numbers.
const ZERO: u32 = 1; const ONE: u32 = 2; const K: u32 = 5; const IK: u32 = 6; const DA: u32 = 7; const IDA: u32 = 8; const DC: u32 = 9; // K: the alpha that comes out
const ADD: u32 = 1; const SUB: u32 = 2; const REV: u32 = 3;
const NEVER: u32 = 1; const LESS: u32 = 2; const LESS_EQUAL: u32 = 4; const GREATER: u32 = 5; const GREATER_EQUAL: u32 = 7; const ALWAYS: u32 = 8;
const COLOR: u32 = 21; const PLAIN: u32 = 22;
const LOST: i32 = 0x88760868u32 as i32; const NOT_RESET: i32 = 0x88760869u32 as i32;
const CORNERS: u32 = 0x201c4;                    // place on the screen, two colours, four numbers for the texture
const ROOM: u32 = 50_000;                        // corners in the buffer
#[repr(C)] #[derive(Clone, Copy, Default)] struct Corner { x: f32, y: f32, z: f32, w: f32, color: u32, fog: u32, s: f32, t: f32, r: f32, q: f32 }
#[repr(C)] #[derive(Clone, Copy, Default, PartialEq, Debug)] struct Rect { x0: i32, y0: i32, x1: i32, y1: i32 }
impl Rect { fn empty(&self) -> bool { self.x0 >= self.x1 || self.y0 >= self.y1 } }
#[link(name = "user32")]
unsafe extern "system" { fn GetClientRect(w: Handle, r: *mut [i32; 4]) -> i32; fn GetDesktopWindow() -> Handle; }
/// A picture on the card, and its surface to draw on.
struct Pic { texture: Option<Object>, surface: Option<Object>, w: u32, h: u32 }
impl Pic { fn whole(&self) -> Rect { Rect { x0: 0, y0: 0, x1: self.w as i32, y1: self.h as i32 } } }
/// As `renderer::Target`. copy: what it held, when it reads itself; small: the same in sizes that halve, made when what is read is much larger than what is drawn.
struct Target { page: u32, bw: u32, h: u32, depth: bool, sx: f32, sy: f32, pic: Pic, copy: Option<Pic>, small: Option<(Pic, u64)>, drawn: u64, turned: bool }
impl Target { fn w(&self) -> u32 { self.bw * 64 } }
struct Texture { it: Object, w: u32, h: u32, mips: u32, used: u64, brief: bool, solid: u32 } // solid: its greatest alpha
/// One of the successive halvings by which the game measures how much of a light is hidden: see `renderer`.
struct Held { s: State, batch: [Vtx; 6], from: Area, to: Area }
#[derive(Clone, Copy, Default)] struct Memo { q: [u64; 5], uploads: u64, key: u64, mips: u32 }
#[derive(Clone, Copy, Default, PartialEq, Debug)] struct Filter { linear: [bool; 3], clamp: [bool; 2] }
#[derive(Clone, Copy, Default, PartialEq)] struct Pass { blend: Option<[u32; 3]>, mask: u32, zwrite: bool, flags: u32, strength: f32 }
#[derive(Clone, Copy, PartialEq)]
struct State { color: Option<usize>, depth: Option<usize>, source: Option<usize>, texture: u64, filter: Filter, tex: [f32; 4], region: [f32; 4], fog: [f32; 3], aref: f32, fix: f32, pass: [Pass; 4], passes: usize, compare: u32, sc: [i32; 4], tw: f32, th: f32, ox: i32, oy: i32, looped: bool, turns: bool, dx: i32, dy: i32, letters: bool, reduced: bool }
impl Default for State { fn default() -> Self { State { color: None, depth: None, source: None, texture: 0, filter: Filter::default(), tex: [1.0, 1.0, 0.0, 0.0], region: [0.0; 4], fog: [0.0; 3], aref: 0.0, fix: -1.0, pass: Default::default(), passes: 0, compare: NEVER, sc: [0; 4], tw: 1.0, th: 1.0, ox: 0, oy: 0, looped: false, turns: false, dx: 0, dy: 0, letters: false, reduced: false } } }
/// D3DERR_WASSTILLDRAWING.
const BUSY: i32 = 0x8876_021cu32 as i32;
/// The device, what it is capable of, and what it was last told: the same thing is not said twice.
struct Card { it: Object, window: Handle, caps: [u32; 76], back: [u32; 2], depth_format: u32, vsync: bool, states: HashMap<u32, u32>, samplers: [u32; 12], shaders: HashMap<u32, Object>, shader: u32, numbers: [[f32; 4]; 12], corners: Option<Object>, at: u32, texture: usize, on: (usize, usize), draws: u64, turn: super::rate::Turn }
fn library() -> Option<Object> { let l = open_library(&[c"d3d9.dll"])?; let f = library_symbol(l, "Direct3DCreate9")?; let p = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "system" fn(u32) -> *mut c_void>(f)(32) }; (!p.is_null()).then_some(Object(p)) }
/// What the installer needs to know: is DirectX 9.0c there, the card's name, and whether it can draw the game.
pub fn look() -> Option<(String, bool)> {
    let d = library()?; let mut name = [0u8; 1100]; let mut caps = [0u32; 76]; unsafe { call!(d, 5, (u32, u32, *mut u8), 0, 0, name.as_mut_ptr()); if call!(d, 14, (u32, u32, *mut u32), 0, 1, caps.as_mut_ptr()) < 0 { caps[51] = 0; } } let n = &name[512..1024]; Some((String::from_utf8_lossy(&n[..n.iter().position(|c| *c == 0).unwrap_or(n.len())]).into_owned(), caps[51] & 0xffff >= 0x200))
}
impl Card {
    fn wishes(&self) -> [u32; 14] { [self.back[0], self.back[1], if self.window == unsafe { GetDesktopWindow() } { PLAIN } else { 0 }, 1, 0, 0, 3, self.window as usize as u32, 1, 0, 0, 0, 0, 1] }
    /// To the screen, always at one of its refreshes, so that no picture is ever cut. Without vertical synchronisation the game does not wait for it: a picture that would have to is left out.
    fn hand(&mut self, r: &Rect) -> i32 {
        unsafe {
            if !self.vsync {
                let from = crate::sys::now(); if !self.turn.shows(from) { return BUSY; } let mut p = null_mut();
                if call!(self.it, 14, (u32, *mut *mut c_void), 0, &mut p) >= 0 && !p.is_null() { let p = Object(p); let r = call!(p, 3, (*const Rect, *const Rect, Handle, *const c_void, u32), r, null(), null_mut(), null(), 1); self.turn.held = crate::sys::now() - from; return r; }
            }
            call!(self.it, 17, (*const Rect, *const Rect, Handle, *const c_void), r, null(), null_mut(), null())
        }
    }
    fn open(window: Handle, back: [u32; 2], vsync: bool) -> Card {
        let Some(d) = library() else { stop!("DirectX 9.0c is missing: install it, then start the game again") }; let mut caps = [0u32; 76]; let mut p = null_mut();
        unsafe {
            if call!(d, 14, (u32, u32, *mut u32), 0, 1, caps.as_mut_ptr()) < 0 || caps[51] & 0xffff < 0x200 { stop!("this graphics card cannot draw the game: it needs DirectX 9.0c with pixel shaders 2.0"); }
            let mut mode = [0u32; 4]; call!(d, 8, (u32, *mut u32), 0, mode.as_mut_ptr()); let deep = [75, 77, 80].into_iter().find(|z| call!(d, 10, (u32, u32, u32, u32, u32, u32), 0, 1, mode[3], 2, 1, *z) >= 0).unwrap_or(80);
            let mut c = Card { it: Object(null_mut()), window, caps, back, depth_format: deep, vsync, states: HashMap::new(), samplers: [!0; 12], shaders: HashMap::new(), shader: !0, numbers: [[f32::NAN; 4]; 12], corners: None, at: 0, texture: 1, on: (1, 1), draws: 0, turn: Default::default() }; let fast = caps[7] & 0x10000 != 0; let mut done = -1;
            for how in if fast { [0x42, 0x22] } else { [0x22, 0x22] } { let mut w = c.wishes(); done = call!(d, 16, (u32, u32, Handle, u32, *mut u32, *mut *mut c_void), 0, 1, window, how, w.as_mut_ptr(), &mut p); if done >= 0 { break; } } // the processor's own way of counting must not be changed (2)
            if done < 0 { stop!("Direct3D does not start ({:x})", done as u32); } c.it = Object(p); c.begin(); c
        }
    }
    /// What stays the same all along.
    fn begin(&mut self) {
        self.states.clear(); self.samplers = [!0; 12]; self.shader = !0; self.numbers = [[f32::NAN; 4]; 12]; self.texture = 1; self.on = (1, 1); self.at = ROOM;
        for (s, v) in [(22, 1), (137, 0), (28, 0), (29, 0), (26, 0), (52, 0), (174, 1), (15, 0), (136, 1), (207, ONE), (208, ZERO), (209, ADD)] { self.state(s, v); }
        unsafe { let mut p = null_mut(); let r = call!(self.it, 26, (u32, u32, u32, u32, *mut *mut c_void, *const c_void), ROOM * 40, 0x208, CORNERS, 0, &mut p, null()); if r >= 0 { let b = Object(p); call!(self.it, 100, (u32, *mut c_void, u32, u32), 0, b.0, 0, 40); self.corners = Some(b); } else if r != LOST { stop!("Direct3D has no room for the triangles ({:x})", r as u32); } call!(self.it, 89, (u32), CORNERS); call!(self.it, 41, ()); }
    }
    fn state(&mut self, s: u32, v: u32) { if self.states.insert(s, v) != Some(v) { unsafe { call!(self.it, 57, (u32, u32), s, v); } } }
    fn filter(&mut self, f: Filter) { let way = |b: bool| if b { 2 } else { 1 }; let side = |b: bool| if b { 3 } else { 1 }; for (s, v) in [(1, side(f.clamp[0])), (2, side(f.clamp[1])), (5, way(f.linear[0])), (6, way(f.linear[1])), (7, if f.linear[2] { 2 } else { 0 })] { if self.samplers[s] != v { self.samplers[s] = v; unsafe { call!(self.it, 69, (u32, u32, u32), 0, s as u32, v); } } } }
    fn give(&mut self, t: *mut c_void) { if self.texture != t as usize { self.texture = t as usize; unsafe { call!(self.it, 65, (u32, *mut c_void), 0, t); } } }
    fn number(&mut self, i: usize, v: [f32; 4]) { if self.numbers[i] != v { self.numbers[i] = v; unsafe { call!(self.it, 109, (u32, *const f32, u32), i as u32, v.as_ptr(), 1); } } }
    fn program(&mut self, key: u32) {
        if self.shader == key { return; } self.shader = key; let it = &self.it; let s = self.shaders.entry(key).or_insert_with(|| { let code = shader(key); let mut p = null_mut(); let r = unsafe { call!(it, 106, (*const u32, *mut *mut c_void), code.as_ptr(), &mut p) }; if r < 0 { stop!("the graphics card refuses a program ({key:x}, {:x})", r as u32); } Object(p) }); unsafe { call!(self.it, 107, (*mut c_void), s.0); }
    }
    /// Draws on that surface from now on, with that depth.
    fn target(&mut self, to: &Object, texture: Option<&Object>, depth: Option<&Object>) {
        let z = depth.map_or(null_mut(), |d| d.0); if self.on == (to.0 as usize, z as usize) { return; } if texture.is_some_and(|t| t.0 as usize == self.texture) { self.give(null_mut()); } // never read and drawn at once
        unsafe { if self.on.1 != z as usize { call!(self.it, 39, (*mut c_void), null_mut()); } if self.on.0 != to.0 as usize { call!(self.it, 37, (u32, *mut c_void), 0, to.0); } if self.on.1 != z as usize { call!(self.it, 39, (*mut c_void), z); } } self.on = (to.0 as usize, z as usize);
    }
    fn cut(&self, r: Rect) { unsafe { call!(self.it, 75, (*const Rect), &r); } }
    fn clear(&self, z: bool) { unsafe { call!(self.it, 43, (u32, *const Rect, u32, u32, f32, u32), 0, null(), if z { 2 } else { 1 }, 0, 0.0, 0); } }
    fn copy(&self, from: &Pic, a: Rect, to: &Pic, b: Rect, soft: bool) { if let (Some(x), Some(y)) = (&from.surface, &to.surface) && !a.empty() && !b.empty() { unsafe { call!(self.it, 34, (*mut c_void, *const Rect, *mut c_void, *const Rect, u32), x.0, &a, y.0, &b, if soft { 2 } else { 0 }); } } }
    /// A picture to draw on. `small`: with its smaller copies, which the card makes.
    fn make(&self, w: u32, h: u32, small: bool) -> Pic {
        let mut p = null_mut(); let r = unsafe { call!(self.it, 23, (u32, u32, u32, u32, u32, u32, *mut *mut c_void, *const c_void), w, h, if small { 0 } else { 1 }, if small { 0x401 } else { 1 }, COLOR, 0, &mut p, null()) }; if r < 0 { if r == LOST { return Pic { texture: None, surface: None, w, h }; } stop!("the graphics card has no room for a picture of {w}x{h} ({:x})", r as u32); }
        let t = Object(p); let mut s = null_mut(); unsafe { call!(t, 18, (u32, *mut *mut c_void), 0, &mut s); } Pic { texture: Some(t), surface: Some(Object(s)), w, h }
    }
    fn make_depth(&self, w: u32, h: u32) -> Pic { let mut p = null_mut(); let r = unsafe { call!(self.it, 29, (u32, u32, u32, u32, u32, u32, *mut *mut c_void, *const c_void), w, h, self.depth_format, 0, 0, 0, &mut p, null()) }; if r < 0 && r != LOST { stop!("the graphics card has no room for a depth of {w}x{h} ({:x})", r as u32); } Pic { texture: None, surface: (r >= 0).then(|| Object(p)), w, h } }
    /// A texture and what it holds, level after level: 0xAARRGGBB.
    fn load(&self, w: u32, h: u32, levels: &[Vec<u32>]) -> Option<Object> {
        let mut p = null_mut(); let r = unsafe { call!(self.it, 23, (u32, u32, u32, u32, u32, u32, *mut *mut c_void, *const c_void), w, h, levels.len() as u32, 0, COLOR, 1, &mut p, null()) }; if r < 0 { return None; } let t = Object(p); for (i, l) in levels.iter().enumerate() { self.fill(&t, i as u32, (w >> i).max(1) as usize, l); } Some(t)
    }
    fn fill(&self, t: &Object, level: u32, w: usize, dots: &[u32]) {
        #[repr(C)] struct Lines { pitch: i32, at: *mut u8 } let mut l = Lines { pitch: 0, at: null_mut() }; unsafe { if call!(t, 19, (u32, *mut Lines, *const Rect, u32), level, &mut l, null(), 0) < 0 { return; } for (y, row) in dots.chunks_exact(w).enumerate() { l.at.offset(y as isize * l.pitch as isize).cast::<u32>().copy_from_nonoverlapping(row.as_ptr(), w); } call!(t, 20, (u32), level); }
    }
    /// The next triangles, in the buffer: where they begin.
    fn corners(&mut self, v: &[Corner]) -> u32 {
        let n = v.len() as u32; let Some(b) = &self.corners else { return 0 }; let fresh = self.at + n > ROOM; if fresh { self.at = 0; } let mut p = null_mut::<Corner>(); unsafe { if call!(b, 11, (u32, u32, *mut *mut Corner, u32), self.at * 40, n * 40, &mut p, if fresh { 0x2000 } else { 0x1000 }) >= 0 && !p.is_null() { p.copy_from_nonoverlapping(v.as_ptr(), v.len()); call!(b, 12, ()); } } let at = self.at; self.at += n; at
    }
    fn draw(&mut self, at: u32, n: u32) { self.draws += 1; unsafe { call!(self.it, 81, (u32, u32, u32), 4, at, n / 3); } }
    /// A rectangle of what is drawn on, from a piece of a texture, over everything.
    fn lay(&mut self, r: Rect, uv: [f32; 4]) {
        let [x0, y0, x1, y1] = [r.x0, r.y0, r.x1, r.y1].map(|v| v as f32 - 0.5); let c = |x, y, s, t| Corner { x, y, z: 0.0, w: 1.0, color: !0, fog: 0, s, t, r: 0.0, q: 1.0 }; let (a, b, d, e) = (c(x0, y0, uv[0], uv[1]), c(x1, y0, uv[2], uv[1]), c(x0, y1, uv[0], uv[3]), c(x1, y1, uv[2], uv[3])); let at = self.corners(&[a, b, d, d, b, e]); self.draw(at, 6);
    }
}
/// A colour of the console, blue and red the other way round.
#[inline] fn turned(c: u32) -> u32 { c & 0xff00ff00 | (c & 255) << 16 | c >> 16 & 255 }
/// Writes a program for the card's pixels, for these flags. Registers: v0 the colour, v1 the fog, t0 the place in the texture, s0 the texture; constants: see `Nine::numbers`.
fn shader(key: u32) -> Vec<u32> {
    const X: u32 = 0; const Y: u32 = 0x55; const Z: u32 = 0xaa; const W: u32 = 0xff; const ALL: u32 = 0xe4; const RGB: u32 = 7; const SAT: u32 = 1 << 4;
    let reg = |kind: u32, n: u32| 0x8000_0000 | (kind & 7) << 28 | (kind & 24) << 8 | n; let r = |n| reg(0, n); let v = |n| reg(1, n); let c = |n| reg(2, n); let t0 = reg(3, 0); let s0 = reg(10, 0); let to = |d: u32, mask: u32| d | mask << 16; let of = |s: u32, swizzle: u32| s | swizzle << 16; let minus = |s: u32| s | 1 << 24;
    let mut o = vec![0xffff0200u32]; let mut say = |op: u32, a: &[u32]| { o.push(op | (a.len() as u32) << 24); o.extend_from_slice(a); }; const MOV: u32 = 1; const PLUS: u32 = 2; const MAD: u32 = 4; const MUL: u32 = 5; const RCP: u32 = 6; const MIN: u32 = 10; const MAX: u32 = 11; const LRP: u32 = 18; const FRC: u32 = 19; const DCL: u32 = 31; const ABS: u32 = 35; const KILL: u32 = 65; const TEX: u32 = 66;
    say(DCL, &[0x8000_0000, to(v(0), 15)]); if key & FOG != 0 { say(DCL, &[0x8000_0000, to(v(1), 15)]); } if key & (TEXTURE | SHADE) != 0 { say(DCL, &[0x8000_0000, to(t0, 15)]); say(DCL, &[0x9000_0000, to(s0, 15)]); }
    if key & (ENTER | LEAVE) != 0 { say(MAD, &[to(r(0), 15), of(v(0), W), of(c(4), X), of(c(10), X)]); say(KILL, &[to(r(0), 15)]); say(MOV, &[to(r(1), 15), of(c(11), ALL)]); say(MOV, &[to(reg(8, 0), 15), of(r(1), ALL)]); o.push(0xffff); return o; } // counts one, on one side only
    if key & SHADE != 0 { // where the count is not what it was, the colour is darkened
        say(TEX, &[to(r(0), 15), of(t0, ALL), of(s0, ALL)]); say(MAD, &[to(r(2), 15), of(r(0), W), of(c(4), X), of(c(10), X)]); say(ABS, &[to(r(2), 15), of(r(2), ALL)]); say(PLUS, &[to(r(2), 15), of(r(2), ALL), minus(of(c(11), X))]); say(KILL, &[to(r(2), 15)]);
        say(MUL, &[to(r(1), 15 | SAT), of(v(0), ALL), of(c(3), X)]); say(MUL, &[to(r(1), RGB), of(r(1), ALL), of(r(0), ALL)]); say(MOV, &[to(r(1), 8), of(r(0), W)]); say(MOV, &[to(reg(8, 0), 15), of(r(1), ALL)]); o.push(0xffff); return o;
    }
    if key & TEXTURE != 0 {
        if key & (REGION[0] | REGION[1] | REPEAT[0] | REPEAT[1] | FOUR | WHOLE) == 0 { say(TEX | 1 << 16, &[to(r(0), 15), of(t0, ALL), of(s0, ALL)]); } // divides by itself
        else {
            say(RCP, &[to(r(1), 8), of(t0, W)]); say(MUL, &[to(r(1), 7), of(t0, ALL), of(r(1), W)]);
            for (i, m) in [(0, 1), (1, 2)] {
                if key & REPEAT[i] != 0 { say(PLUS, &[to(r(2), 15), of(r(1), ALL), minus(of(c(1), ALL))]); say(MUL, &[to(r(2), 15), of(r(2), ALL), of(c(7), ALL)]); say(FRC, &[to(r(2), 15), of(r(2), ALL)]); say(MAD, &[to(r(2), 15), of(r(2), ALL), of(c(2), ALL), of(c(1), ALL)]); say(MOV, &[to(r(1), m), of(r(2), ALL)]); }
                else if key & REGION[i] != 0 { say(MAX, &[to(r(2), 15), of(r(1), ALL), of(c(1), ALL)]); say(MIN, &[to(r(2), 15), of(r(2), ALL), of(c(8), ALL)]); say(MOV, &[to(r(1), m), of(r(2), ALL)]); }
            }
            if key & WHOLE != 0 { // four rows of four; c6 and c9: from one place to the next, across and down
                say(MAD, &[to(r(3), 15), of(c(6), ALL), minus(of(c(7), W)), of(r(1), ALL)]); say(MAD, &[to(r(3), 15), of(c(9), ALL), minus(of(c(7), W)), of(r(3), ALL)]);
                for i in 0..16 { say(TEX, &[to(r(2), 15), of(r(3), ALL), of(s0, ALL)]); if i == 0 { say(MOV, &[to(r(5), 15), of(r(2), ALL)]); } else { say(PLUS, &[to(r(5), 15), of(r(5), ALL), of(r(2), ALL)]); } if i == 15 { break; } if i % 4 == 3 { say(PLUS, &[to(r(3), 15), of(r(3), ALL), of(c(9), ALL)]); say(MAD, &[to(r(3), 15), of(c(6), ALL), minus(of(c(8), W)), of(r(3), ALL)]); } else { say(PLUS, &[to(r(3), 15), of(r(3), ALL), of(c(6), ALL)]); } }
                say(MUL, &[to(r(0), 15), of(r(5), ALL), of(c(8), Z)]);
            } else if key & FOUR != 0 { for (n, k, less) in [(2, 6, false), (3, 6, true), (4, 9, false), (5, 9, true)] { let k = of(c(k), ALL); say(PLUS, &[to(r(n), 15), of(r(1), ALL), if less { minus(k) } else { k }]); } for n in 2..6 { say(TEX, &[to(r(n), 15), of(r(n), ALL), of(s0, ALL)]); } for (a, b) in [(2, 3), (4, 5), (2, 4)] { say(PLUS, &[to(r(a), 15), of(r(a), ALL), of(r(b), ALL)]); } say(MUL, &[to(r(0), 15), of(r(2), ALL), of(c(5), Y)]); }
            else { say(TEX, &[to(r(0), 15), of(r(1), ALL), of(s0, ALL)]); }
        }
        if key & NO_ALPHA != 0 { say(MOV, &[to(r(0), 8), of(c(5), X)]); } say(MOV, &[to(r(4), 15), of(v(0), ALL)]); let kind = key >> FUNCTION & 3;
        if kind == 1 { say(MOV, &[to(r(1), 15), of(r(0), ALL)]); }
        else { say(MUL, &[to(r(3), 15), of(r(0), ALL), of(c(3), X)]); if kind == 0 { say(MUL, &[to(r(1), 15 | SAT), of(r(3), ALL), of(r(4), ALL)]); } else { say(MAD, &[to(r(1), RGB | SAT), of(r(3), ALL), of(r(4), ALL), of(r(4), W)]); if kind == 2 { say(PLUS, &[to(r(1), 8 | SAT), of(r(0), W), of(r(4), W)]); } else { say(MOV, &[to(r(1), 8), of(r(0), W)]); } } }
        if key & USE_ALPHA == 0 { say(MOV, &[to(r(1), 8), of(r(4), W)]); }
    } else { say(MOV, &[to(r(1), 15), of(v(0), ALL)]); }
    if key & FOG != 0 { say(MUL, &[to(r(3), 15), of(v(1), W), of(c(5), W)]); say(LRP, &[to(r(2), RGB), of(r(3), W), of(r(1), ALL), of(c(0), ALL)]); say(MOV, &[to(r(1), RGB), of(r(2), ALL)]); }
    let test = key >> TEST & 7; if test == 7 { say(MAD, &[to(r(2), 15), of(r(1), W), of(c(4), X), of(c(10), X)]); say(ABS, &[to(r(2), 15), of(r(2), ALL)]); say(PLUS, &[to(r(2), 15), of(r(2), ALL), minus(of(c(5), Z))]); say(KILL, &[to(r(2), 15)]); } else if test != 1 { say(MAD, &[to(r(2), 15), of(r(1), W), of(c(4), ALL), of(c(10), ALL)]); say(KILL, &[to(r(2), 15)]); }
    if key & FORCE_ALPHA != 0 { say(MAX, &[to(r(1), 8), of(r(1), W), of(c(5), X)]); }
    let out = key >> OUTPUT & 7; if out != 0 || key & FACTOR != 0 { say(MAD, &[to(r(2), 15), of(r(1), W), of(c(3), Y), of(c(3), Z)]); }
    match out { 1 => say(MUL, &[to(r(3), RGB), of(r(1), ALL), of(r(2), W)]), 2 => say(MAD, &[to(r(3), RGB), of(r(1), ALL), of(r(2), W), of(r(1), ALL)]), 3 => say(MAD, &[to(r(3), RGB), minus(of(r(1), ALL)), of(r(2), W), of(r(1), ALL)]), 4 => say(MOV, &[to(r(3), RGB), of(r(2), W)]), _ => say(MUL, &[to(r(3), RGB), of(r(1), ALL), of(c(3), W)]) }
    say(MOV, &[to(r(3), 8), of(r(if key & FACTOR != 0 { 2 } else { 1 }), W)]); say(MOV, &[to(reg(8, 0), 15), of(r(3), ALL)]); o.push(0xffff); o
}
pub struct Nine {
    controls: Arc<Controls>, place: Option<usize>, card: Option<Card>, version: u64, set: VideoSettings, warned: HashSet<(&'static str, u64)>, targets: Vec<Target>, textures: Map64<Texture>, spare: Vec<Texture>, bytes: u64, memo: Vec<Memo>, frame: u64, s: State, batch: Vec<Vtx>, held: Vec<Held>, ready: Vec<Corner>, from: Area, to: Area,
    shown: Option<usize>, straight: u64, area: [f32; 4], hide: u32, lost: bool, pieces: Pieces, signs: Option<Arc<Signs>>, sheet: Arc<Sheet>, laid: Option<(Object, Rect, [f32; 2])>, laid_at: [u32; 2], decodes: u64, copies: u64,
    logo: Option<Object>, logo_number: i64,
}
unsafe impl Send for Nine {}
impl Nine {
    /// `place`: the window; None: pictures are only taken by the tests. The card itself is opened by the thread that draws.
    pub fn new(controls: Arc<Controls>, place: Option<Place>) -> Nine {
        Nine { version: controls.version(), set: controls.video(), controls, place: place.map(|p| p.1), card: None, warned: HashSet::new(), targets: vec![], textures: Default::default(), spare: vec![], bytes: 0, memo: vec![Memo::default(); 4096], frame: 0, s: State::default(), batch: Vec::with_capacity(1 << 15), held: vec![], ready: vec![], from: Area::default(), to: Area::default(), shown: None, straight: 0, area: [0.0, 0.0, 1.0, 1.0], hide: 0, lost: false, pieces: Pieces::default(), signs: None, sheet: Arc::default(), laid: None, laid_at: [0; 2], decodes: 0, copies: 0, logo: None, logo_number: -1 }
    }
    fn warn(&mut self, what: &'static str, detail: u64) { if self.warned.insert((what, detail)) { eprintln!("[video] {what} ({detail:x})"); } }
    fn inside_window(&self) -> [u32; 2] { let mut r = [0; 4]; if let Some(w) = self.place { unsafe { GetClientRect(w as Handle, &mut r); } } [r[2] as u32, r[3] as u32] }
    /// Displays one pre-decoded MPEG-2 logo frame in the Direct3D 9 window.
    pub fn logo_frame(&mut self, n: usize) -> bool {
        let [w, h] = self.inside_window(); if w == 0 || h == 0 { return false; }
        if self.logo_number as usize != n {
            let Some((dots, iw, ih)) = crate::logo::dx9_frame_rgba(n) else { return false };
            let c = self.card(); let texture = c.load(iw, ih, &[dots]); let Some(texture) = texture else { return false };
            self.logo = Some(texture); self.logo_number = n as i64;
        }
        let texture_handle = match &self.logo { Some(texture) => texture.0, None => return false };
        let [w, h] = self.inside_window(); let (steady, c) = (self.steady(), self.card()); if steady != c.vsync { c.vsync = steady; }
        let back = unsafe { let mut p = null_mut(); if call!(c.it, 18, (u32, u32, u32, *mut *mut c_void), 0, 0, 0, &mut p) < 0 { return false; } Object(p) };
        c.target(&back, None, None); c.cut(Rect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }); c.clear(false); c.give(texture_handle); c.filter(Filter { linear: [true, true, false], clamp: [true; 2] }); for (s, v) in [(168, 7), (7, 0), (27, 0)] { c.state(s, v); } c.number(3, [1.0, 0.0, 0.0, 1.0]); c.program(TEXTURE | 1 << FUNCTION | 1 << TEST); let (nw, nh) = ((h as f32 * 4.0 / 3.0).min(w as f32), (w as f32 * 3.0 / 4.0).min(h as f32)); let r = Rect { x0: ((w as f32 - nw) / 2.0) as i32, y0: ((h as f32 - nh) / 2.0) as i32, x1: ((w as f32 + nw) / 2.0) as i32, y1: ((h as f32 + nh) / 2.0) as i32 }; c.lay(r, [0.0, 0.0, 1.0, 1.0]); let r = Rect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }; let c = self.card.as_mut().unwrap(); let r = unsafe { call!(c.it, 42, ()); let r = c.hand(&r); call!(c.it, 41, ()); r }; r >= 0
    }
    fn card(&mut self) -> &mut Card {
        if self.card.is_none() { let w = self.inside_window(); let window = self.place.map_or_else(|| unsafe { GetDesktopWindow() }, |p| p as Handle); let c = Card::open(window, w.map(|v| v.max(64)), self.steady()); eprintln!("[video] Direct3D 9: {}", look().map_or(String::new(), |l| l.0)); self.card = Some(c); } self.card.as_mut().unwrap()
    }
    /// Waits for the screen? Not if it shows fewer pictures than the game has.
    fn steady(&self) -> bool { let r = self.controls.refresh(); self.set.vsync && (r == 0.0 || r > 59.0) }
    fn odd_sizes(&mut self) -> bool { self.card().caps[15] & 0x102 == 0 }
    // ---- pictures rendered by the console: see `renderer`, which explains them
    fn scale(&self, bw: u32) -> (f32, f32) { if bw >= 8 { (self.set.w as f32 / (bw * 64) as f32, self.set.h as f32 / if bw == 8 { 416.0 } else { 448.0 }) } else { (1.0, 1.0) } }
    fn new_pic(&mut self, w: u32, h: u32, depth: bool) -> Pic {
        let c = self.card(); let most = [c.caps[22], c.caps[23]]; let (w, h) = (w.min(most[0]), h.min(most[1])); let p = if depth { c.make_depth(w, h) } else { c.make(w, h, false) };
        if let Some(s) = &p.surface { if depth { let to = c.make(w, h, false); if let Some(t) = &to.surface { c.target(t, None, Some(s)); c.cut(to.whole()); c.clear(true); } c.on = (1, 1); } else { c.target(s, None, None); c.cut(p.whole()); c.clear(false); } } p
    }
    fn target(&mut self, page: u32, bw: u32, bottom: i32, depth: bool, like: Option<usize>) -> usize {
        let mut need = ((bottom + 31) & !31).clamp(32, 1024) as u32; let like = like.map(|l| { let l = &self.targets[l]; (l.h, l.sx, l.sy) }); let found = self.targets.iter().position(|x| x.depth == depth && x.page == page && x.bw == bw);
        if let Some(i) = found { let t = &self.targets[i]; if t.h >= need && like.is_none_or(|l| t.h >= l.0 && t.sx == l.1) { return i; } } if let Some(l) = like { need = need.max(l.0); } self.flush();
        let (sx, sy) = like.map_or_else(|| self.scale(bw), |l| (l.1, l.2)); if like.is_none() && bw >= 8 { need = need.max(if bw == 8 { 416 } else { 448 }); } let (w, h) = (((bw * 64) as f32 * sx).round() as u32, (need as f32 * sy).round() as u32); let pic = self.new_pic(w, h, depth);
        let i = found.unwrap_or_else(|| { self.targets.push(Target { page, bw, h: 0, depth, sx, sy, pic: Pic { texture: None, surface: None, w: 0, h: 0 }, copy: None, small: None, drawn: 0, turned: false }); self.targets.len() - 1 }); let old = &self.targets[i];
        if !depth && old.pic.surface.is_some() { let r = Rect { x0: 0, y0: 0, x1: old.pic.w.min(w) as i32, y1: old.pic.h.min(h) as i32 }; self.card.as_ref().unwrap().copy(&old.pic, r, &pic, r, false); } let t = &mut self.targets[i]; (t.pic, t.copy, t.small, t.h, t.sx, t.sy) = (pic, None, None, need, sx, sy); i
    }
    fn resize(&mut self, gs: &mut Gs, set: VideoSettings) {
        self.flush(); self.set = set; self.targets.retain(|t| !t.depth); for i in 0..self.targets.len() { let t = &self.targets[i]; if t.bw < 8 { continue; } let (sx, sy) = self.scale(t.bw); let (w, h) = ((t.w() as f32 * sx).round() as u32, (t.h as f32 * sy).round() as u32); let pic = self.new_pic(w, h, false); let t = &mut self.targets[i]; self.card.as_ref().unwrap().copy(&t.pic, t.pic.whole(), &pic, pic.whole(), true); (t.pic, t.copy, t.small, t.sx, t.sy) = (pic, None, None, sx, sy); }
        self.s = State::default(); gs.dirty = true;
    }
    /// In split screen the second view is drawn into the same picture, some pages further right, or further down on a 4:3 screen: how many pages, or 0.
    fn inside(&self, gs: &Gs, page: u32, bw: u32, right: i32, bottom: i32) -> u32 {
        let mut best: Option<&Target> = None;
        for t in self.targets.iter().filter(|t| !t.depth && t.bw == bw) {
            if t.page == page { return 0; } if t.page > page || (page >= t.page + bw && bw < 8) { continue; } let d = page - t.page; let (x, y) = ((d % bw * 64) as i32, (d / bw * 32) as i32);
            if x + right <= t.w() as i32 && (y == 0 || y + bottom <= t.h as i32) && t.drawn >= gs.page_up[page as usize] && best.is_none_or(|b| t.drawn > b.drawn) { best = Some(t); }
        }
        best.map_or(0, |b| page - b.page)
    }
    fn covering(&self, gs: &Gs, bp: u32, bw: u32, w: u32, h: u32) -> Option<(usize, i32, i32)> {
        let mut best: Option<(usize, i32, i32)> = None; let (page, b) = (bp >> 5, bp & 31); let bx = (b & 1) | (b >> 1 & 2) | (b >> 2 & 4); let by = (b >> 1 & 1) | (b >> 2 & 2);
        for (i, t) in self.targets.iter().enumerate() {
            if t.depth || page < t.page || page >= t.page + t.bw * (t.h / 32) || t.drawn < gs.page_up[page as usize] || best.is_some_and(|b| t.drawn <= self.targets[b.0].drawn) { continue; }
            let d = page - t.page; let (px, py) = (d % t.bw * 64 + bx * 8, d / t.bw * 32 + by * 8); if bw.max(1) != t.bw && (px % 64 + w > 64 || py % 32 + h > 32) { continue; } best = Some((i, px as i32, py as i32));
        }
        best
    }
    // ---- textures uploaded by the game
    fn texture(&mut self, gs: &mut Gs, t: u64, t1: u64, c: usize, part: Option<Part>) -> (u64, u32) {
        let psm = f(t, 20, 6); let (mut w, mut h) = extent(t); let four = matches!(psm, vram::T4 | vram::T4HL | vram::T4HH); let eight = matches!(psm, vram::T8 | vram::T8H); let half = vram::bits(psm) == 16;
        let (mut bp, mut bw) = ([0; 7], [0; 7]); bp[0] = f(t, 0, 14); bw[0] = f(t, 14, 6); let mut mips = levels(t, t1); let (mut x0, mut y0) = (0, 0); if let Some(p) = part { (x0, y0, w, h) = (p.x, p.y, p.w, p.h); mips = mips.min(32 - w.max(h).leading_zeros()); if !(w.is_power_of_two() && h.is_power_of_two()) && !self.odd_sizes() { mips = 1; } }
        let m = [gs.r[0x34 + c], gs.r[0x36 + c]]; for i in 1..mips as usize { let k = (i as u32 - 1) % 3 * 20; bp[i] = f(m[(i - 1) / 3], k, 14); bw[i] = f(m[(i - 1) / 3], k + 14, 6); }
        let csa = f(t, 56, 5) * 16; let paint = if four { gs.slot[(csa >> 4 & 15) as usize] } else if eight { hash_wide(bytes_of(&gs.slot), 1) } else { gs.r[0x3b] };
        let q = [t & 0x7ffffffff | (mips as u64) << 40, paint, if mips > 1 { m[0] } else { 0 }, if mips > 4 { m[1] } else { 0 }, part.map_or(0, |_| x0 as u64 | (y0 as u64) << 16 | (w as u64) << 32 | (h as u64) << 48)]; let place = (hash_bytes(bytes_of(&q), 0) >> 20 & 4095) as usize;
        let memo = self.memo[place]; if memo.uploads == gs.uploads && memo.q == q && let Some(x) = self.textures.get_mut(&memo.key) { x.used = self.frame; return (memo.key, memo.mips); }
        let (block_w, block_h, shift) = match psm { vram::T4 => (32, 16, 9), vram::T8 => (16, 16, 8), _ if half => (16, 8, 7), _ => (8, 8, 6) }; let mut key = hash_bytes(bytes_of(&[f(t, 20, 14) as u64 | (mips as u64) << 20, paint]), if part.is_some() { q[4] } else { 5 });
        for i in 0..mips as usize {
            let (lw, lh) = ((w >> i).max(1), (h >> i).max(1)); let small = w >> i < block_w || h >> i < block_h;
            for y in ((y0 >> i) & !(block_h - 1)..(y0 >> i) + lh).step_by(block_h as usize) { for x in ((x0 >> i) & !(block_w - 1)..(x0 >> i) + lw).step_by(block_w as usize) { let a = vram::address(psm, bp[i], bw[i], x, y); let mut s = gs.stamp[(a >> shift & 0x3fff) as usize]; if small { s = s.wrapping_add((a & ((1 << shift) - 1)) as u64); } key = (key ^ s).wrapping_mul(0x9e3779b97f4a7c15); key ^= key >> 32; } }
        }
        key |= 1; self.memo[place] = Memo { q, uploads: gs.uploads, key, mips }; if let Some(x) = self.textures.get_mut(&key) { x.used = self.frame; return (key, mips); } // 0: no texture
        self.decodes += 1; let level = |i: usize| Level { psm, bp: bp[i], bw: bw[i], x: x0 >> i, y: y0 >> i, w: (w >> i).max(1), h: (h >> i).max(1) }; gs.settle_texture((0..mips as usize).map(|i| { let l = level(i); (psm, l.bp, l.bw, [l.x, l.y, l.w, l.h]) }));
        let mut palette = [0u32; 256]; if eight { for (o, c) in palette.iter_mut().zip(gs.clut.iter()) { *o = turned(*c); } } else if four { for (i, o) in palette.iter_mut().enumerate() { *o = turned(gs.clut[(csa as usize + (i & 15)) & 255]); } } let texa = gs.r[0x3b];
        let dots: Vec<Vec<u32>> = (0..mips as usize).map(|i| { let l = level(i); let mut o = vec![0u32; (l.w * l.h) as usize]; for (y, row) in o.chunks_exact_mut(l.w as usize).enumerate() { gs.vram.read_row(psm, l.bp, l.bw, l.x, l.y + y as u32, row); if four || eight { for v in row { *v = palette[*v as usize & 255]; } } else if half { for v in row { *v = turned(gs.expand16(*v)); } } else if vram::bits(psm) == 24 { for v in row { *v = turned(*v & 0xffffff | if f(texa, 15, 1) != 0 && *v & 0xffffff == 0 { 0 } else { f(texa, 0, 8) } << 24); } } else { for v in row { *v = turned(*v); } } } o }).collect();
        self.keep(key, w, h, &dots, part.is_some_and(|p| p.w == 640)); (key, mips)
    }
    /// Gives the card a texture. One of the same size that is no longer of use serves again.
    fn keep(&mut self, key: u64, w: u32, h: u32, dots: &[Vec<u32>], brief: bool) {
        let mips = dots.len() as u32; let frame = self.frame; let solid = dots.iter().flatten().fold(0, |m, d| m.max(d >> 24)); let it = if let Some(i) = self.spare.iter().position(|s| (s.w, s.h, s.mips) == (w, h, mips)) { let s = self.spare.swap_remove(i).it; let c = self.card(); for (i, l) in dots.iter().enumerate() { c.fill(&s, i as u32, (w >> i).max(1) as usize, l); } Some(s) } else { self.card().load(w, h, dots) };
        let Some(it) = it else { return self.warn("no room for a texture", w as u64) }; self.bytes += dots.iter().map(|d| d.len() as u64 * 4).sum::<u64>(); self.textures.insert(key, Texture { it, w, h, mips, used: frame, brief, solid });
    }
    // ---- drawing state
    fn blending(&mut self, gs: &Gs, mask: u32, alpha: u64, test: u64, blend: bool, zwrite: bool, flags: u32) {
        let kind = alpha & 0xff; let mut o = [(None, 0u32, 1.0f32, true); 2]; let mut n = 1; // each step: how to blend, what the shader puts out, how strongly, and whether colours are written
        if blend {
            let [a, b, c, d] = [0, 2, 4, 6].map(|k| f(alpha, k, 2)); let (a, b, d) = (a.min(2), b.min(2), d.min(2)); self.s.fix = if c == 2 { f(alpha, 32, 8) as f32 / 128.0 } else { -1.0 }; let key = |s, d, op| Some([s, d, op]);
            if a == b { if d == 1 { o[0].3 = false; } else if d == 2 { o[0].2 = 0.0; } }
            else if c == 1 { if (a, b, d) == (0, 2, 1) || (a, b, d) == (2, 0, 1) { let k = key(DA, ONE, if a == 0 { ADD } else { REV }); o = [(k, 0, 1.0, true), (k, 0, 127.0 / 128.0, true)]; n = 2; } else { self.warn("blending by the picture's own alpha is approximate", kind); o[0] = (key(DA, if d == 1 { IDA } else { ZERO }, ADD), 0, 1.0, true); } }
            else {
                match a * 9 + b * 3 + d {
                    3 => o[0] = (key(ONE, K, SUB), 2, 1.0, true), 4 => o[0] = (key(ONE, IK, ADD), 1, 1.0, true), 5 => o[0] = (key(ONE, K, SUB), 1, 1.0, true), 6 => o[0] = (None, 2, 1.0, true), 7 => o[0] = (key(ONE, ONE, ADD), 1, 1.0, true), 8 => o[0] = (None, 1, 1.0, true),
                    9 => o[0] = (key(ONE, K, ADD), 3, 1.0, true), 10 | 11 => o[0] = (key(ONE, K, REV), 1, 1.0, true), 15 => o[0] = (key(ONE, K, ADD), 0, 1.0, true), 16 => o[0] = (key(DC, ONE, ADD), 4, 1.0, true), 17 => o[0] = (key(ONE, K, ADD), 0, 0.0, true), 18 => o[0] = (None, 3, 1.0, true), 19 => o[0] = (key(ONE, ONE, REV), 1, 1.0, true), 20 | 23 => o[0].2 = 0.0,
                    21 => o[0] = (key(ONE, K, SUB), 0, 1.0, true), 22 => o[0] = (key(ONE, IK, ADD), 0, 0.0, true), _ => {}
                }
            }
        }
        let mut at = if f(test, 0, 1) != 0 { f(test, 1, 3) } else { 1 }; let fail = f(test, 12, 2); if at != 1 && fail == 1 && !zwrite { at = 1; } self.s.passes = 0; let s = &mut self.s;
        let mut add = |m: u32, zw: bool, extra: u32| for (i, k) in o[..n].iter().enumerate() { let last = i + 1 == n; let mut mask = if k.3 { m } else { m & 8 }; if !last { mask &= 7; } s.pass[s.passes] = Pass { blend: k.0, mask, zwrite: zw && last, flags: flags | extra | at << TEST | k.1 << OUTPUT, strength: k.2 }; s.passes += 1; };
        if at != 0 { add(mask, zwrite, 0); } if at != 1 { match fail { 1 => add(mask, false, KEEP_FAILED), 2 => add(0, zwrite, KEEP_FAILED), 3 => add(mask & 7, false, KEEP_FAILED), _ => {} } } let _ = gs;
    }
    fn prepare(&mut self, gs: &mut Gs, kind: u32, area: &Area) {
        let r = &gs.r; let p = r[0] as u32; let c = gs.context(); let (b, z, x, e, t, t1, al, cl) = (r[0x4c + c], r[0x4e + c], r[0x40 + c], r[0x47 + c], r[6 + c], r[0x14 + c], r[0x42 + c], r[8 + c]); let (fogc, fba) = (r[0x3d], r[0x4a + c]); let fpsm = f(b, 24, 6);
        let page = f(b, 0, 9); let mut s = State { sc: [f(x, 0, 11) as i32, f(x, 32, 11) as i32, f(x, 16, 11) as i32 + 1, f(x, 48, 11) as i32 + 1], ..Default::default() };
        if kind == 6 && b >> 32 == 0xff000000 && p >> 6 & 1 != 0 && f(al, 0, 8) == 0xa4 && f(al, 32, 8) == 0x80 { if let Some(d) = self.targets.iter().position(|d| d.depth && d.page <= page && page < d.page + d.bw && d.bw == f(b, 16, 6)) { s.depth = Some(d); s.turns = true; self.s = s; return; } } // the game turns the depth over: see `renderer`
        let bw = f(b, 16, 6).max(1); let zt = if f(e, 16, 1) != 0 { f(e, 17, 2) } else { 1 }; let zwrite = f(z, 32, 1) == 0 && f(e, 16, 1) != 0; let bottom = s.sc[3].min(area.y1); let mut inside = self.inside(gs, page, bw, s.sc[2], s.sc[3]); if inside > f(z, 0, 9) { inside = 0; } s.dx = (inside % bw * 64) as i32; s.dy = (inside / bw * 32) as i32; let bottom = bottom + s.dy;
        let col = self.target(page - inside, bw, bottom, false, None); let dep = (zt >= 2 || (zwrite && bw >= 8)).then(|| self.target(f(z, 0, 9) - inside, bw, bottom, true, Some(col)));
        s.color = Some(col); s.depth = dep; s.compare = [NEVER, ALWAYS, GREATER_EQUAL, GREATER][zt as usize]; if zt == 0 { self.s = s; return; }
        let over = dep.is_some_and(|d| self.targets[d].turned); if over && zt >= 2 { s.compare = if zt == 2 { LESS_EQUAL } else { LESS }; }
        let t0 = &self.targets[col]; let csx = t0.sx; s.aref = f(e, 4, 8) as f32; let mut flags = if over { TURNED } else { 0 };
        if p & 16 != 0 {
            flags |= TEXTURE | if f(t, 34, 1) != 0 { USE_ALPHA } else { 0 } | f(t, 35, 2) << FUNCTION; let psm = f(t, 20, 6); let (w, h) = extent(t); let mm = f(t1, 6, 3); let mut wrap = [f(cl, 0, 2), f(cl, 2, 2)]; s.tw = w as f32; s.th = h as f32; let lin = f(t1, 5, 1) != 0; let min = mm == 1 || mm >= 4; if !lin { flags |= POINT; } let uv = p >> 8 & 1 != 0;
            let mut from = self.covering(gs, f(t, 0, 14), f(t, 14, 6), if uv { 8 } else { w }, if uv { 8 } else { h }); if from.is_some() && psm > 1 { self.warn("a rendered picture is read in another format", psm as u64); from = None; }
            if let Some((i, ox, oy)) = from {
                let g = &self.targets[i]; (s.ox, s.oy) = (ox, oy); s.source = Some(i); s.looped = i == col; let big = [g.w() as f32, g.pic.h as f32 / g.sy]; s.tex = [w as f32 / big[0], h as f32 / big[1], ox as f32 / big[0], oy as f32 / big[1]]; if psm == 1 { flags |= NO_ALPHA; }
                for (i, (o, n, scale)) in [(ox as f32, w as f32, g.sx), (oy as f32, h as f32, g.sy)].into_iter().enumerate() {
                    let half = 0.5 / scale; let all = o == 0.0 && n >= big[i]; if (uv || all) && wrap[i] != 0 || uv { continue; }
                    if wrap[i] == 0 { flags |= REPEAT[i]; s.region[i] = o / big[i]; s.region[i + 2] = (o + n) / big[i]; } else { flags |= REGION[i]; s.region[i] = (o + half) / big[i]; s.region[i + 2] = (o + n - half) / big[i]; }
                }
                let finer = g.sx > csx; s.reduced = finer; s.filter = Filter { linear: [lin || finer, min || finer || lin, false], clamp: [true; 2] };
            } else {
                let film = csx > 1.0 && kind == 6 && uv && lin && psm <= 1 && f(t, 14, 6) == 10 && w == 1024 && h == 1024;
                let align = (1 << (levels(t, t1) - 1)) - 1; let full = [w, h]; let (mut at, mut size, mut all) = ([0; 2], full, true); let limits = [(f(cl, 4, 10), f(cl, 14, 10)), (f(cl, 24, 10), f(cl, 34, 10))];
                for i in 0..2 {
                    let ((lo, hi), n) = (limits[i], full[i]);
                    if wrap[i] == 2 && hi < n && lo <= hi && (lo != 0 || hi + 1 < n) && (lo | (hi - lo + 1)) & align == 0 { at[i] = lo; size[i] = hi - lo + 1; s.tex[i + 2] = -(lo as f32) / size[i] as f32; wrap[i] = 1; }
                    else if wrap[i] == 3 && lo & (lo + 1) == 0 && hi & lo == 0 && hi + lo < n && (hi | (lo + 1)) & align == 0 { at[i] = hi; size[i] = lo + 1; wrap[i] = 0; } else { continue; }
                    if size[i] != n { s.tex[i] = n as f32 / size[i] as f32; all = false; }
                }
                if film { size = [640, if f(gs.r[0x52], 32, 12) == 512 { 512 } else { 448 }]; s.tex = [1.6, 1024.0 / size[1] as f32, 0.0, 0.0]; at = [0; 2]; all = false; wrap = [1; 2]; } let sheet = matches!(psm, vram::T4 | vram::T4HL | vram::T4HH) && [w, h] == LETTERS;
                if !size[0].is_power_of_two() || !size[1].is_power_of_two() { for i in 0..2 { if wrap[i] == 0 && !self.odd_sizes() { flags |= REPEAT[i]; s.region[i] = 0.0; s.region[i + 2] = 1.0; wrap[i] = 1; } } }
                let (key, mips) = self.texture(gs, t, t1, c, (!all).then_some(Part { x: at[0], y: at[1], w: size[0], h: size[1] })); s.texture = key;
                for i in 0..2 { let ((lo, hi), n) = (limits[i], full[i] as f32); if wrap[i] == 2 { flags |= REGION[i]; s.region[i] = (lo as f32 + 0.5) / n; s.region[i + 2] = (hi as f32 + 0.5) / n; } else if wrap[i] == 3 { flags |= REPEAT[i]; s.region[i] = hi as f32 / n; s.region[i + 2] = (hi + lo + 1) as f32 / n; } }
                s.filter = Filter { linear: [lin, min, mips > 1], clamp: wrap.map(|m| m == 1 || m == 2) }; s.letters = sheet && all && self.signs.is_some();
            }
        }
        if p & 32 != 0 { flags |= FOG; for i in 0..3 { s.fog[i as usize] = f(fogc, i * 8, 8) as f32 / 255.0; } } if fba & 1 != 0 { flags |= FORCE_ALPHA; }
        let m = (b >> 32) as u32; let mut mask = 0; for i in 0..4 { if m >> (i * 8) & 255 != 255 { mask |= 1 << i; } } if fpsm == 1 { mask &= 7; }
        let blend = p >> 6 & 1 != 0; let same = s.looped && s.ox == s.dx && s.oy == s.dy && f(t, 34, 1) != 0 && f(t, 35, 2) == 0 && (!blend || neutral(al)); // shadow volumes: see `renderer`
        if same && (3..=5).contains(&kind) && mask == 8 && !zwrite && (f(e, 0, 1) == 0 || f(e, 1, 3) == 1) {
            s.source = None; s.looped = false; s.passes = 2; s.pass[0] = Pass { blend: Some([ONE, ONE, ADD]), mask: 8, zwrite: false, flags: ENTER | (flags & TURNED), strength: 1.0 }; s.pass[1] = Pass { blend: Some([ONE, ONE, REV]), flags: LEAVE | (flags & TURNED), ..s.pass[0] }; self.s = s; return;
        }
        if same && kind == 6 && mask == 15 && !zwrite && zt == 1 && f(e, 0, 1) != 0 && f(e, 1, 3) == 7 && f(e, 12, 2) == 0 { s.filter.linear = [false; 3]; s.passes = 1; s.pass[0] = Pass { blend: None, mask: 15, zwrite: false, flags: SHADE, strength: 1.0 }; self.s = s; return; }
        self.s = s; self.blending(gs, mask, al, e, blend, zwrite && dep.is_some(), flags);
    }
    #[inline] fn update(&mut self, gs: &mut Gs, kind: u32, area: &Area) {
        if !gs.dirty && self.s.color.is_none_or(|c| self.targets[c].h as i32 >= self.s.sc[3].min(area.y1) + self.s.dy) { return; }
        let old = self.s; self.prepare(gs, kind, area); gs.dirty = false; if !self.batch.is_empty() && old != self.s { let now = std::mem::replace(&mut self.s, old); self.flush(); self.s = now; }
    }
    /// The smaller copies of a picture, once for each state of it. A power of two each way: that is what the cards of the time know how to halve.
    fn smaller(&mut self, i: usize) -> Option<*mut c_void> {
        let t = &mut self.targets[i]; let c = self.card.as_mut()?; if c.caps[3] & 0x4000_0000 == 0 { return None; } let two = |v: u32| if v.is_power_of_two() { v } else { v.next_power_of_two() / 2 };
        if t.small.is_none() { t.small = Some((c.make(two(t.pic.w), two(t.pic.h), true), !0)); } let (p, at) = t.small.as_mut()?; if *at != t.drawn { c.copy(&t.pic, t.pic.whole(), p, p.whole(), true); *at = t.drawn; self.copies += 1; unsafe { call!(p.texture.as_ref()?, 16, ()); } } p.texture.as_ref().map(|t| t.0)
    }
    /// A piece of a triangle on the near side of a line, for corners so far that old cards lose count.
    fn within(v: &[Vtx], limit: f32) -> Vec<Vtx> {
        let mix = |a: &Vtx, b: &Vtx, k: f32| { let m = |x: f32, y: f32| x + (y - x) * k; Vtx { x: m(a.x, b.x), y: m(a.y, b.y), z: m(a.z, b.z), s: m(a.s, b.s), t: m(a.t, b.t), q: m(a.q, b.q), c: std::array::from_fn(|i| m(a.c[i] as f32, b.c[i] as f32) as u8), fog: m(a.fog, b.fog) } }; let mut p = v.to_vec();
        for (axis, sign) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] { let far = |v: &Vtx| limit - sign * if axis == 0 { v.x } else { v.y }; let mut o = vec![]; for i in 0..p.len() { let (a, b) = (&p[i], &p[(i + 1) % p.len()]); let (da, db) = (far(a), far(b)); if da >= 0.0 { o.push(*a); } if (da >= 0.0) != (db >= 0.0) { o.push(mix(a, b, da / (da - db))); } } p = o; }
        (1..p.len().max(1) - if p.is_empty() { 0 } else { 1 }).flat_map(|i| [p[0], p[i], p[i + 1]]).collect()
    }
    fn flush(&mut self) {
        if self.batch.is_empty() { self.from = Area::default(); self.to = Area::default(); if !self.held.is_empty() { self.release(); } return; } if !self.halving() { if !self.held.is_empty() { self.release(); } self.run_now(false); }
    }
    /// Is this the next of the halvings? It is put aside, and the last one draws the 2x2 points directly, each the mean of its quarter.
    fn halving(&mut self) -> bool {
        let s = &self.s; let q = &s.pass[0]; if self.batch.len() != 6 || q.flags & (REPEAT[0] | REPEAT[1] | REGION[0] | REGION[1]) != 0 || s.passes != 1 || (q.mask, q.blend, q.zwrite) != (8, None, false) || (s.dx, s.dy) != (0, 0) { return false; } let (Some(color), Some(source)) = (s.color, s.source) else { return false }; let t = &self.targets[color]; if (t.sx, t.sy) != (1.0, 1.0) || t.bw >= 8 { return false; }
        let is = |n: i32| (self.to.x0, self.to.y0, self.to.x1, self.to.y1) == (0, 0, n, n) && [0, 5].map(|i| (self.batch[i].x, self.batch[i].y)) == [(0.0, 0.0), (n as f32, n as f32)];
        let next = if !s.looped { self.targets[source].bw >= 8 && is(32) } else if let Some(h) = self.held.first() { let n = 32 >> self.held.len(); let own = |v: &Vtx, k: f32| (v.s * s.tex[0] * t.pic.w as f32 - k).abs() < 1e-3 && (v.t * s.tex[1] * t.pic.h as f32 - k).abs() < 1e-3; h.s.color == s.color && q.flags == h.s.pass[0].flags && is(n) && own(&self.batch[0], 1.0) && own(&self.batch[5], 1.0 + n as f32 * 2.0) } else { false }; if !next { return false; }
        if !self.s.looped && !self.held.is_empty() { let (s, batch, from, to) = (self.s, std::mem::take(&mut self.batch), self.from, self.to); self.release(); (self.s, self.batch, self.from, self.to) = (s, batch, from, to); }
        let mut h = Held { s: self.s, batch: [Vtx::default(); 6], from: std::mem::take(&mut self.from), to: std::mem::take(&mut self.to) }; h.batch.copy_from_slice(&self.batch); self.batch.clear(); self.held.push(h);
        if self.held.len() == 5 { let kept = self.s; let mut h = self.held.swap_remove(0); self.held.clear(); for v in &mut h.batch { v.x /= 16.0; v.y /= 16.0; } h.to = Area { x0: 0, y0: 0, x1: 2, y1: 2 }; self.take_up(h, true); self.s = kept; } true
    }
    fn take_up(&mut self, h: Held, whole: bool) { self.s = h.s; self.batch.clear(); self.batch.extend_from_slice(&h.batch); self.from = h.from; self.to = h.to; self.run_now(whole); }
    /// Something else came: what was put aside is drawn as the game asked.
    fn release(&mut self) { let (s, batch, from, to) = (self.s, std::mem::take(&mut self.batch), self.from, self.to); for h in std::mem::take(&mut self.held) { self.take_up(h, false); } self.batch.clear(); (self.s, self.batch, self.from, self.to) = (s, batch, from, to); }
    fn run_now(&mut self, whole: bool) {
        self.card(); let (from, to) = (std::mem::take(&mut self.from), std::mem::take(&mut self.to)); let _ = to; let s = self.s; let Some(color) = s.color else { self.batch.clear(); return };
        let used = if s.texture != 0 { self.textures.get(&s.texture) } else { None }; let mut texture = used.map_or(null_mut(), |t| t.it.0);
        // solid: the greatest alpha that can come out, if it is known
        let flags = s.pass[0].flags; let solid = if s.source.is_some() { !0 } else { let v = self.batch.iter().fold(0, |m, v| m.max(v.c[3])) as u32; let t = used.map_or(0, |t| t.solid); if flags & TEXTURE == 0 || flags & USE_ALPHA == 0 { v } else { match flags >> FUNCTION & 3 { 0 => if v <= 128 { t } else { !0 }, 2 => v + t, _ => t } } } | if flags & FORCE_ALPHA != 0 { !0 } else { 0 };
        let (mut filter, mut extra, mut steps) = (s.filter, 0, [[0f32; 4]; 2]);
        if let Some(i) = s.source {
            if s.looped { // it reads itself: from a copy of the part it reads
                let t = &mut self.targets[i]; let c = self.card.as_ref().unwrap(); if t.copy.is_none() { t.copy = Some(c.make(t.pic.w, t.pic.h, false)); } let p = t.copy.as_ref().unwrap(); let edge = |v: f32, most: u32| (v as i32).clamp(0, most as i32); let r = if from.empty() { t.pic.whole() } else { Rect { x0: edge(from.x0 as f32 * t.sx - 2.0, p.w), y0: edge(from.y0 as f32 * t.sy - 2.0, p.h), x1: edge(from.x1 as f32 * t.sx + 3.0, p.w), y1: edge(from.y1 as f32 * t.sy + 3.0, p.h) } }; c.copy(&t.pic, r, p, r, false); self.copies += 1; texture = p.texture.as_ref().map_or(null_mut(), |t| t.0);
            } else {
                texture = self.targets[i].pic.texture.as_ref().map_or(null_mut(), |t| t.0);
                if whole { let (a, b) = (&self.batch[0], &self.batch[5]); let t = &self.targets[i]; let _ = t; let (dx, dy) = ((b.s - a.s) * s.tex[0] / 8.0, (b.t - a.t) * s.tex[1] / 8.0); extra = WHOLE; steps = [[dx, 0.0, 0.0, 0.0], [0.0, dy, 0.0, 0.0]]; filter.linear = [true, true, false]; }
                else if s.reduced { // how many of its points for one of those drawn
                    let (a, b) = (&self.batch[0], &self.batch[self.batch.len().min(6) - 1]); let (t, to) = (&self.targets[i], &self.targets[color]); let flat = a.q == 1.0 && b.q == 1.0 && self.batch.len() % 6 == 0 && self.batch[1].y == a.y && self.batch[1].x == b.x && self.batch[2].x == a.x; let (dx, dy) = ((b.s - a.s) * s.tex[0] / ((b.x - a.x) * to.sx), (b.t - a.t) * s.tex[1] / ((b.y - a.y) * to.sy)); let most = (dx * t.pic.w as f32).abs().max((dy * t.pic.h as f32).abs());
                    if flat && most <= 4.5 { extra = FOUR; steps = [[dx / 4.0, dy / 4.0, 0.0, 0.0], [dx / 4.0, -dy / 4.0, 0.0, 0.0]]; } else if let Some(p) = self.smaller(i) { texture = p; filter.linear = [true; 3]; }
                }
            }
        }
        // the corners, in points of the surface
        let limit = f32::from_bits(self.card().caps[31]).clamp(2048.0, 8192.0); let t = &self.targets[color]; let (sx, sy, dx, dy) = (t.sx, t.sy, s.dx as f32, s.dy as f32); let over = s.pass[0].flags & TURNED != 0; let [tx, ty, tz, tw] = s.tex; let far = limit / sx.max(sy) - dx.max(dy);
        let mut o = std::mem::take(&mut self.ready); o.clear(); let mut put = |v: &Vtx| { let q = if v.q == 0.0 { 1.0 } else { v.q }; o.push(Corner { x: (v.x + dx) * sx - 0.5, y: (v.y + dy) * sy - 0.5, z: if over { 16777215.0 / 16777216.0 - v.z } else { v.z }, w: 1.0, color: turned(u32::from_le_bytes(v.c)), fog: (v.fog as u32) << 24, s: v.s * tx + q * tz, t: v.t * ty + q * tw, r: 0.0, q }); };
        for v in self.batch.chunks_exact(3) { if v.iter().all(|v| v.x.abs() < far && v.y.abs() < far) { v.iter().for_each(&mut put); } else { Self::within(v, far).iter().for_each(&mut put); } } self.batch.clear();
        let t = &self.targets[color]; let c = self.card.as_mut().unwrap(); let Some(surface) = &t.pic.surface else { self.ready = o; return }; let depth = s.depth.and_then(|d| self.targets[d].pic.surface.as_ref()); let edge = |v: i32, k: f32, most: u32| ((v as f32 * k + 0.5).floor() as i32).clamp(0, most as i32); let cut = Rect { x0: edge(s.sc[0] + s.dx, sx, t.pic.w), y0: edge(s.sc[1] + s.dy, sy, t.pic.h), x1: edge(s.sc[2] + s.dx, sx, t.pic.w), y1: edge(s.sc[3] + s.dy, sy, t.pic.h) }; if cut.empty() { self.ready = o; return; }
        c.target(surface, t.pic.texture.as_ref(), depth); c.cut(cut); c.give(texture); c.filter(filter); c.number(0, [s.fog[0], s.fog[1], s.fog[2], 1.0]); let [a, b, d, e] = s.region; c.number(1, [a, b, 0.0, 0.0]); c.number(8, [d, e, 1.0 / 16.0, 3.0]); let n = |v: f32| if v == 0.0 { 1.0 } else { v }; c.number(2, [d - a, e - b, 0.0, 0.0]); c.number(7, [1.0 / n(d - a), 1.0 / n(e - b), 0.0, 1.5]); c.number(5, [128.0 / 255.0, 0.25, 0.5, 255.0 / 256.0]); c.number(6, steps[0]); c.number(9, steps[1]);
        for part in o.chunks(ROOM as usize / 3 * 3) {
            let at = c.corners(part);
            for q in s.pass[..s.passes].iter().filter(|q| q.mask != 0 || q.zwrite) {
                let factor = q.blend.is_some_and(|b| b[1] == K || b[1] == IK); let count = q.flags & (ENTER | LEAVE) != 0; let deep = depth.is_some() && (s.compare != ALWAYS || q.zwrite); let fine = c.caps[8] & 0x20000 != 0; let by_number = fine && c.caps[11] & 0x2000 != 0; let paint = (s.fix * 255.0 + 0.5) as u32;
                let one = |c: &mut Card, mask: u32, blend: Option<[u32; 3]>, factor: bool, zwrite: bool| {
                    let mut key = (q.flags | extra) & !(KEEP_FAILED | TURNED | POINT | 7 << TEST); let test = q.flags >> TEST & 7; let kept = if q.flags & KEEP_FAILED != 0 { [1, 0, 5, 6, 7, 2, 3, 4][test as usize] } else { test }; if factor { key |= FACTOR; } let r = s.aref;
                    let (a, b, kind) = if count { let k = if q.flags & ENTER != 0 { 1.0 } else { -1.0 }; ([255.0 * k; 4], [if k > 0.0 { -128.5 } else { 127.5 }; 4], 0) } else if q.flags & SHADE != 0 { ([255.0; 4], [-r; 4], 0) } else { match kept { 2 => ([-255.0; 4], [r - 0.0021; 4], 2), 3 => ([-255.0; 4], [r + 0.9979; 4], 2), 4 => ([255.0, -255.0, 0.0, 0.0], [0.002 - r, r + 0.9979, 0.0, 0.0], 2), 5 => ([255.0; 4], [0.002 - r; 4], 2), 6 => ([255.0; 4], [-0.998 - r; 4], 2), 7 => ([255.0; 4], [-0.498 - r; 4], 7), _ => ([0.0; 4], [0.0; 4], 1) } };
                    if kept == 0 && !count && q.flags & SHADE == 0 { return; } key |= kind << TEST; c.number(4, a); c.number(10, b); c.number(11, if count { [0.0, 0.0, 0.0, 1.0 / 255.0] } else { [0.4; 4] }); c.number(3, if s.fix < 0.0 { [255.0 / 128.0, 255.0 / 128.0, 0.0, q.strength] } else { [255.0 / 128.0, 0.0, s.fix, q.strength] });
                    c.program(key); c.state(168, mask); c.state(7, deep as u32); if deep { c.state(23, s.compare); c.state(14, zwrite as u32); } c.state(27, blend.is_some() as u32); if let Some(b) = blend { c.state(19, b[0]); c.state(20, b[1]); c.state(171, b[2]); if fine { c.state(206, (!count) as u32); if !count { c.state(207, if factor { 14 } else { ONE }); if factor { c.state(193, 0x8000_0000); } else if s.fix >= 0.0 && s.fix <= 1.0 && by_number { c.state(193, 0xff00_0000 | paint * 0x10101); } } } } c.draw(at, part.len() as u32);
                };
                if q.blend.is_none() || count || q.mask & 8 == 0 || (!factor && fine) || (by_number && s.fix < 0.0 && solid <= 128) { one(c, q.mask, q.blend, factor && q.mask & 7 != 0, q.zwrite); } else if by_number && s.fix >= 0.0 && s.fix <= 1.0 { let turn = |b: u32| match b { K => 14, IK => 15, b => b }; one(c, q.mask, q.blend.map(|b| [b[0], turn(b[1]), b[2]]), false, q.zwrite); } else { let colours = q.mask & 7 != 0; one(c, 8, None, false, q.zwrite && !colours); if colours { one(c, q.mask & 7, q.blend, factor, q.zwrite); } } // the alpha the console writes, then the colours: one number cannot be both
            }
        }
        self.ready = o;
    }
    /// See `Renderer::sign`.
    fn sign(&mut self, gs: &mut Gs, v: &[Vtx]) -> bool {
        let bounds = |f: fn(&Vtx) -> [f32; 2]| v.iter().map(f).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[0]), a[3].max(p[1])]); let on = bounds(|v| [v.s / v.q * LETTERS[0] as f32, v.t / v.q * LETTERS[1] as f32]); if on[2] - on[0] > 27.0 || on[3] - on[1] > 35.0 { return false; }
        let (x, y, tall, n) = match self.pieces.see(Piece { cell: ((on[0] + 1.0) as i32 / 24, (on[1] + 1.0) as i32 / 32), at: bounds(|v| [v.x, v.y]), color: v[0].c }) { Fate::Keep => return false, Fate::Drop => return true, Fate::Sign { sign, x, y, tall, room, color, flat } => (x, y, (tall, room, color, flat), sign) }; let (tall, room, ink, flat) = tall;
        let Some(all) = self.signs.clone() else { return true }; self.flush(); let old = self.s; let color = old.color.unwrap(); let t = &self.targets[color]; let (sx, sy) = (t.sx, t.sy); let second = all.split && (old.dx > 0 || old.dy > 0 || if self.set.w * 2 < self.set.h * 3 { y > 192.0 } else { x * 2.0 > t.w() as f32 }); let sign = all.of[second as usize][n]; let mut h = std::hash::DefaultHasher::new(); std::hash::Hash::hash(&(sign, flat), &mut h); let key = std::hash::Hasher::finish(&h) | 1;
        if let Some(x) = self.textures.get_mut(&key) { x.used = self.frame; } else { let (mut w, all) = sign.draw(flat); let mut dots: Vec<Vec<u32>> = all.iter().map(|l| l.as_chunks::<4>().0.iter().map(|c| turned(u32::from_le_bytes(*c))).collect()).collect(); let mut tall_ = signs::TALL as u32; if !w.is_power_of_two() && !self.odd_sizes() { let want = (tall * sy) as u32; let mut i = 0; while i + 1 < dots.len() && tall_ >> 1 >= want { i += 1; w /= 2; tall_ /= 2; } dots = vec![dots.swap_remove(i)]; } self.keep(key, w, tall_, &dots, false); }
        let mut s = State { texture: key, filter: Filter { linear: [true, true, self.textures.get(&key).is_some_and(|t| t.mips > 1)], clamp: [true; 2] }, tex: [1.0, 1.0, 0.0, 0.0], letters: false, ..old }; for p in &mut s.pass[..s.passes] { p.flags &= !(REGION[0] | REGION[1] | REPEAT[0] | REPEAT[1]); } self.s = s;
        let l = sign.lay(x, y, tall, room, sy / sx); let a = Vtx { x: l[0], y: l[1], s: 0.0, t: 0.0, q: 1.0, c: [ink[0], ink[1], ink[2], v[0].c[3]], ..v[0] }; let b = Vtx { x: l[2], y: l[3], s: 1.0, t: 1.0, ..a }; let q = [a, Vtx { x: b.x, s: 1.0, ..a }, Vtx { y: b.y, t: 1.0, ..a }, b];
        let mut area = Area { x0: a.x.floor() as i32, y0: a.y.floor() as i32, x1: b.x.ceil() as i32, y1: b.y.ceil() as i32 }; area.cut(&s.sc); if !area.empty() { gs.serial += 1; self.targets[color].drawn = gs.serial; self.batch.extend([0, 1, 2, 2, 1, 3].map(|i| q[i as usize])); self.flush(); } self.s = old; true
    }
    // ---- the picture on the screen
    /// Where the picture goes in one of that size.
    fn fitted(&self, w: u32, h: u32) -> Rect { let own = self.set.w as f32 / self.set.h as f32; let shape = self.controls.shape(); let mut r = Rect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }; for s in [own, shape] { if s > 0.0 { let (rw, rh) = ((r.x1 - r.x0) as f32, (r.y1 - r.y0) as f32); let (nw, nh) = (rw.min((rh * s).round()), rh.min((rw / s).round())); let (x, y) = (r.x0 + ((rw - nw) / 2.0) as i32, r.y0 + ((rh - nh) / 2.0) as i32); r = Rect { x0: x, y0: y, x1: x + nw as i32, y1: y + nh as i32 }; } } r }
    /// Over what is drawn on now, whose size this is.
    fn show(&mut self, w: u32, h: u32) {
        let r = self.fitted(w, h); let texture = if let Some(i) = self.shown { self.targets[i].pic.texture.as_ref().map(|t| t.0) } else { self.textures.get(&self.straight).map(|t| t.it.0) }; let a = self.area; let own = Rect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }; let c = self.card.as_mut().unwrap(); c.cut(own); c.clear(false); let Some(texture) = texture else { return };
        c.give(texture); c.filter(Filter { linear: [true, true, false], clamp: [true; 2] }); for (s, v) in [(168, 7), (7, 0), (27, 0)] { c.state(s, v); } c.number(3, [1.0, 0.0, 0.0, 1.0]); c.program(TEXTURE | 1 << FUNCTION | 1 << TEST); c.lay(r, [a[0], a[1], a[0] + a[2], a[1] + a[3]]);
    }
    /// The port's own page and counter, drawn by the processor and kept as one texture until they change.
    fn overlay(&mut self, w: u32, h: u32) {
        let sheet = self.controls.sheet(); if sheet.is_empty() { self.laid = None; self.sheet = sheet; return; } let (own, shape) = (Rect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }, self.set.w as f32 / self.set.h as f32); let big = { let (rw, rh) = (w as f32, h as f32); let (nw, nh) = (rw.min(rh * shape), rh.min(rw / shape)); Rect { x0: ((rw - nw) / 2.0) as i32, y0: ((rh - nh) / 2.0) as i32, x1: ((rw + nw) / 2.0) as i32, y1: ((rh + nh) / 2.0) as i32 } };
        let small = 720.0f32.min((big.y1 - big.y0) as f32); let size = [((small * shape) as u32).max(1), (small as u32).max(1)];
        if self.laid.is_none() || self.laid_at != size || !Arc::ptr_eq(&sheet, &self.sheet) {
            self.laid = None; self.laid_at = size; self.sheet = sheet.clone(); let sheet = if shape < 1.5 { Arc::new(sheet.narrowed()) } else { sheet }; if let Some((r, dots)) = sheet.layer(size[0] as usize, size[1] as usize) { let (rw, rh) = ((r[2] - r[0]) as u32, (r[3] - r[1]) as u32); let (tw, th) = (rw.next_power_of_two(), rh.next_power_of_two()); let mut o = vec![0u32; (tw * th) as usize]; for (a, b) in o.chunks_exact_mut(tw as usize).zip(dots.chunks_exact(rw as usize)) { a[..rw as usize].copy_from_slice(b); } if let Some(t) = self.card().load(tw, th, &[o]) { self.laid = Some((t, Rect { x0: r[0], y0: r[1], x1: r[2], y1: r[3] }, [rw as f32 / tw as f32, rh as f32 / th as f32])); } }
        }
        let Some((t, r, uv)) = &self.laid else { return }; let k = (big.y1 - big.y0) as f32 / size[1] as f32; let at = |v: i32, o: i32| o + (v as f32 * k).round() as i32; let to = Rect { x0: at(r.x0, big.x0), y0: at(r.y0, big.y0), x1: at(r.x1, big.x0), y1: at(r.y1, big.y0) }; let c = self.card.as_mut().unwrap(); c.cut(own);
        c.give(t.0); c.filter(Filter { linear: [k != 1.0, k != 1.0, false], clamp: [true; 2] }); for (s, v) in [(168, 7), (7, 0), (27, 1), (19, ONE), (20, IK), (171, ADD)] { c.state(s, v); } c.number(3, [1.0, 0.0, 0.0, 1.0]); c.program(TEXTURE | USE_ALPHA | 1 << FUNCTION | 1 << TEST); c.lay(to, [0.0, 0.0, uv[0], uv[1]]);
    }
    /// The window has grown, the card was taken by another program, or the screen must be waited for from now on: everything the card held is made again.
    fn again(&mut self, gs: &mut Gs) {
        self.targets.clear(); self.shown = None; self.s = State::default(); self.batch.clear(); gs.dirty = true; let steady = self.steady(); let size = self.inside_window(); let c = self.card.as_mut().unwrap(); c.corners = None; c.vsync = steady; c.back = [c.back[0].max(size[0]), c.back[1].max(size[1])]; unsafe { call!(c.it, 65, (u32, *mut c_void), 0, null_mut()); }
        loop { let r = unsafe { call!(c.it, 3, ()) }; if r != LOST { let mut w = c.wishes(); let r = unsafe { call!(c.it, 16, (*mut u32), w.as_mut_ptr()) }; if r >= 0 { break; } if r != LOST && r != NOT_RESET { stop!("Direct3D does not come back ({:x})", r as u32); } } std::thread::sleep(std::time::Duration::from_millis(100)); } c.begin(); self.lost = false; self.hide = 2;
    }
    fn present(&mut self, gs: &mut Gs) {
        let [w, h] = self.inside_window(); if w == 0 || h == 0 { return; } let (steady, c) = (self.steady(), self.card()); if w > c.back[0] || h > c.back[1] || steady != c.vsync { self.again(gs); return; } let back = unsafe { let mut p = null_mut(); if call!(c.it, 18, (u32, u32, u32, *mut *mut c_void), 0, 0, 0, &mut p) < 0 { self.lost = true; return; } Object(p) };
        c.target(&back, None, None); self.show(w, h); self.overlay(w, h); let r = Rect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }; let c = self.card.as_mut().unwrap(); c.on = (1, 1); let r = unsafe { call!(c.it, 42, ()); let r = c.hand(&r); call!(c.it, 41, ()); r }; if r == BUSY { return; } if r < 0 { self.lost = true; } else { self.controls.shown.fetch_add(1, Relaxed); }
    }
}
impl Sink for Nine {
    fn draw(&mut self, gs: &mut Gs, kind: u32, v: &[Vertex; 3]) {
        let p = gs.r[0] as u32; let n = match kind { 6 | 1 | 2 => 2, 0 => 1, _ => 3 }; let mut area = Area::default(); let more = if kind < 3 { 16 } else { 0 }; for a in &v[..n] { area.add(a.x >> 4, a.y >> 4, (a.x + 15 + more) >> 4, (a.y + 15 + more) >> 4); }
        self.update(gs, kind, &area); let s = self.s; if s.turns { if area.x0 == 0 && area.y0 == 0 { let d = &mut self.targets[s.depth.unwrap()]; d.turned = !d.turned; } return; }
        let Some(color) = s.color else { return }; if s.compare == NEVER { return; } area.cut(&s.sc); if area.empty() { return; }
        let (uv, smooth) = (p >> 8 & 1 != 0, p & 8 != 0); let last = &v[n - 1]; let mut src = Area::default(); let mut o = [Vtx::default(); 6]; let mut count = 6;
        let put = |a: &Vertex| { let (x, y) = vtx(a.x, a.y, if kind != 6 { a.rest } else { 0 }); let (s, t, q) = if uv { (a.u as f32 / 16.0 / s.tw, a.v as f32 / 16.0 / s.th, 1.0) } else { (a.s, a.t, a.q) }; Vtx { x, y, z: a.z.min(0xffffff) as f32 * Z_SCALE, s, t, q, c: if smooth { a.c } else { last.c }, fog: a.fog as f32 } };
        if kind == 6 {
            if v[0].x == v[1].x || v[0].y == v[1].y { return; } let (mut a, mut b) = (put(&v[0]), put(&v[1])); a.c = b.c; for e in [&mut a.x, &mut a.y, &mut b.x, &mut b.y] { *e = e.ceil(); } if a.x == b.x || a.y == b.y { return; }
            a.z = b.z; a.fog = b.fog; if !uv { let q = if b.q == 0.0 { 1.0 } else { b.q }; for e in [&mut a.s, &mut a.t, &mut b.s, &mut b.t] { *e /= q; } a.q = 1.0; b.q = 1.0; } let c = Vtx { x: b.x, s: b.s, ..a }; let d = Vtx { x: a.x, s: a.s, ..b }; o = [a, c, d, d, c, b];
            if s.source.is_some() { let e = (s.pass[0].flags & POINT == 0) as i32; src.add((a.s.min(b.s) * s.tw).floor() as i32 + s.ox - e, (a.t.min(b.t) * s.th).floor() as i32 + s.oy - e, (a.s.max(b.s) * s.tw).ceil() as i32 + s.ox + e, (a.t.max(b.t) * s.th).ceil() as i32 + s.oy + e); }
            if s.looped && !self.batch.is_empty() && s.pass[0].flags & SHADE == 0 {
                let own = |p: f32, q: f32, o: i32, d: i32| (p + o as f32 - q - d as f32 - 0.5).abs() < 1e-3; let mut near = src; if own(a.s * s.tw, a.x, s.ox, s.dx) && own(b.s * s.tw, b.x, s.ox, s.dx) { (near.x0, near.x1) = (area.x0 + s.dx, area.x1 + s.dx); } if own(a.t * s.th, a.y, s.oy, s.dy) && own(b.t * s.th, b.y, s.oy, s.dy) { (near.y0, near.y1) = (area.y0 + s.dy, area.y1 + s.dy); } if near.meets(&self.to) { self.flush(); }
            }
            if s.reduced && !self.batch.is_empty() { self.flush(); } // each has its own way to reduce
        } else if n == 3 { for (o, v) in o.iter_mut().zip(v) { *o = put(v); } count = 3; if let Some(i) = s.source { let t = &self.targets[i]; src.add(0, 0, t.w() as i32, t.h as i32); } }
        else {
            let (mut a, mut b) = (put(&v[0]), put(last)); if n == 1 { b.x += 1.0; a.y += 0.5; b.y += 0.5; } let (ex, ey) = if (b.x - a.x).abs() >= (b.y - a.y).abs() { (0.0, 0.5) } else { (0.5, 0.0) }; let at = |v: Vtx, k: f32| Vtx { x: v.x + ex * k, y: v.y + ey * k, ..v };
            o = [at(a, -1.0), at(a, 1.0), at(b, 1.0), at(a, -1.0), at(b, -1.0), at(b, 1.0)]; if let Some(i) = s.source { let t = &self.targets[i]; src.add(0, 0, t.w() as i32, t.h as i32); }
        }
        if s.letters && self.sign(gs, &o[..count]) { return; }
        if self.to.empty() { gs.serial += 1; self.targets[color].drawn = gs.serial; } if s.source.is_some() { self.from.add(src.x0, src.y0, src.x1, src.y1); } self.to.add(area.x0 + s.dx, area.y0 + s.dy, area.x1 + s.dx, area.y1 + s.dy); self.batch.extend_from_slice(&o[..count]);
    }
    fn run(&mut self, gs: &mut Gs, p: &[u8]) {
        #[derive(Clone, Copy, Default)] struct V { d: Vtx, x: i32, y: i32, x1: i32, y1: i32, rest: u32 }
        let kind = gs.r[0] as u32 & 7; let mut n = gs.n; let off = gs.r[0x18 + gs.context()]; let (ox, oy) = (f(off, 0, 16) as i32, f(off, 32, 16) as i32); let exact = gs.exact; let mut q = [V::default(); 3];
        for (o, a) in q.iter_mut().zip(&gs.q[..n]) { let (x, y) = vtx(a.x, a.y, a.rest); *o = V { d: Vtx { x, y, z: a.z.min(0xffffff) as f32 * Z_SCALE, s: a.s, t: a.t, q: a.q, c: a.c, fog: a.fog as f32 }, x: a.x, y: a.y, x1: (a.x + 15) >> 4, y1: (a.y + 15) >> 4, rest: a.rest }; }
        let words = |p: &[u8]| -> [u32; 12] { unsafe { p.as_ptr().cast::<[u32; 12]>().read_unaligned() } }; let mut last = [0; 12];
        for g in p.chunks_exact(48) {
            let w = words(g); last = w; let x = (w[8] & 0xffff) as i32 - ox; let y = (w[9] & 0xffff) as i32 - oy; let rest = if exact { w[8] >> 16 | (w[9] & 0xffff0000) } else { 0 }; let (fx, fy) = vtx(x, y, rest);
            q[n] = V { d: Vtx { x: fx, y: fy, z: (w[10] >> 4 & 0xffffff) as f32 * Z_SCALE, s: f32::from_bits(w[0]), t: f32::from_bits(w[1]), q: f32::from_bits(w[2]), c: [w[4] as u8, w[5] as u8, w[6] as u8, w[7] as u8], fog: (w[11] >> 4 & 0xff) as f32 }, x, y, x1: (x + 15) >> 4, y1: (y + 15) >> 4, rest }; n += 1; if n < 3 { continue; }
            if w[11] >> 15 & 1 == 0 {
                let mut area = Area { x0: q[0].x.min(q[1].x).min(q[2].x) >> 4, y0: q[0].y.min(q[1].y).min(q[2].y) >> 4, x1: q[0].x1.max(q[1].x1).max(q[2].x1), y1: q[0].y1.max(q[1].y1).max(q[2].y1) }; self.update(gs, kind, &area); let s = &self.s;
                if let (Some(color), true) = (s.color, s.compare != NEVER) { area.cut(&s.sc); if !area.empty() { if self.to.empty() { gs.serial += 1; self.targets[color].drawn = gs.serial; } if let Some(i) = s.source { let t = &self.targets[i]; self.from.add(0, 0, t.w() as i32, t.h as i32); } self.to.add(area.x0 + s.dx, area.y0 + s.dy, area.x1 + s.dx, area.y1 + s.dy); self.batch.extend_from_slice(&[q[0].d, q[1].d, q[2].d]); } }
            }
            match kind { 4 => { q[0] = q[1]; q[1] = q[2]; n = 2; } 5 => { q[1] = q[2]; n = 2; } _ => n = 0 }
        }
        if p.len() < 48 { return; } let uv = gs.r[3]; for (a, v) in gs.q[..n].iter_mut().zip(&q) { *a = Vertex { x: v.x, y: v.y, z: (v.d.z * 16777216.0) as u32, c: v.d.c, s: v.d.s, t: v.d.t, q: v.d.q, fog: v.d.fog as u8, rest: v.rest, u: f(uv, 0, 14) as i32, v: f(uv, 16, 14) as i32 }; }
        let w = last; let (z, fog) = (w[10] >> 4 & 0xffffff, w[11] >> 4 & 0xff); gs.n = n; gs.r[2] = w[0] as u64 | (w[1] as u64) << 32; gs.r[1] = ((w[4] & 0xff) | (w[5] & 0xff) << 8 | (w[6] & 0xff) << 16 | (w[7] & 0xff) << 24) as u64 | (w[2] as u64) << 32;
        gs.pos = ((w[8] & 0xffff) | (w[9] & 0xffff) << 16) as u64 | (z as u64) << 32 | (fog as u64) << 56; gs.z = z; gs.fog = fog as u8; gs.r[if w[11] >> 15 & 1 != 0 { 0x0c } else { 4 }] = gs.pos;
    }
    fn holds(&mut self, gs: &Gs, t: u64) -> bool { let (w, h) = extent(t); self.covering(gs, f(t, 0, 14), f(t, 14, 6), w, h).is_some() }
    fn vsync(&mut self, gs: &mut Gs, pmode: u64, fb: [u64; 2], disp: [u64; 2]) {
        self.flush(); let now = self.controls.signs(); if self.signs != now { self.signs = now; gs.dirty = true; } self.pieces.turn(); self.frame += 1; for t in &mut self.targets { t.turned = false; }
        let v = self.controls.version(); if v != self.version { self.version = v; let set = self.controls.video(); if (set.w, set.h) != (self.set.w, self.set.h) { self.card(); self.resize(gs, set); } else { self.set = set; } }
        (self.shown, self.straight, self.area) = (None, 0, [0.0, 0.0, 1.0, 1.0]);
        if pmode & 3 != 0 {
            let c = (pmode & 1 == 0) as usize; let (b, d) = (fb[c], disp[c]); let (page, bw) = (f(b, 0, 9), f(b, 9, 6)); let (w, h) = ((f(d, 32, 12) + 1) / (f(d, 23, 4) + 1), (f(d, 44, 11) + 1) / (f(d, 27, 2) + 1)); let (left, top) = (f(b, 32, 11), f(b, 43, 11));
            if let Some((i, x, y)) = self.covering(gs, page * 32, bw, w, h) { self.shown = Some(i); let t = &self.targets[i]; let (tw, th) = (t.w() as f32, t.pic.h as f32 / t.sy); self.area = [(left as i32 + x) as f32 / tw, (top as i32 + y) as f32 / th, (w as f32 / tw).min(1.0), (h as f32 / th).min(1.0)]; }
            else if gs.page_up[page as usize] != 0 { let t = (page * 32) as u64 | (bw as u64) << 14 | (f(b, 15, 5) as u64) << 20 | 10 << 26 | 9 << 30 | 1 << 34; self.straight = self.texture(gs, t, 0, 0, None).0; self.area = [left as f32 / 1024.0, top as f32 / 512.0, w as f32 / 1024.0, h as f32 / 512.0]; }
        }
        if self.place.is_some() { if self.hide > 0 { self.hide -= 1; } else { self.present(gs); } if self.lost { self.again(gs); } } gs.dirty = true;
        if self.frame % 16 == 0 { let (now, most) = (self.frame, if self.bytes > 96 << 20 { 60 } else { 1800 }); let mut gone = vec![]; self.textures.retain(|k, x| if now - x.used > if x.brief { 8 } else { most } { gone.push(*k); false } else { true }); if !gone.is_empty() { gs.uploads += 1; self.bytes = self.textures.values().map(|t| (0..t.mips).map(|i| ((t.w >> i).max(1) * (t.h >> i).max(1) * 4) as u64).sum::<u64>()).sum(); } }
    }
    fn capture(&mut self, gs: &mut Gs, between: bool) -> (Vec<u32>, u32, u32) {
        if between { return (vec![], 0, 0); } self.flush(); let (mut w, mut h) = (self.set.w, self.set.h); if let Some((a, b)) = env("PS2RT_SHOT_SIZE").as_deref().and_then(|v| v.split_once('x')) && let (Ok(a), Ok(b)) = (a.parse(), b.parse()) { (w, h) = (a, b); } let c = self.card(); let to = c.make(w, h, false); let Some(s) = &to.surface else { return (vec![], 0, 0) }; c.target(s, to.texture.as_ref(), None); self.show(w, h); if env_on("PS2RT_SHOT_SHEET") { self.overlay(w, h); } gs.dirty = true;
        #[repr(C)] struct Lines { pitch: i32, at: *const u8 } let c = self.card.as_mut().unwrap(); c.on = (1, 1); let mut o = vec![0u32; (w * h) as usize];
        unsafe { let mut p = null_mut(); if call!(c.it, 36, (u32, u32, u32, u32, *mut *mut c_void, *const c_void), w, h, COLOR, 2, &mut p, null()) < 0 { return (vec![], 0, 0); } let m = Object(p); let r = call!(c.it, 32, (*mut c_void, *mut c_void), s.0, m.0); let mut l = Lines { pitch: 0, at: null() }; if r >= 0 && call!(m, 13, (*mut Lines, *const Rect, u32), &mut l, null(), 0x10) >= 0 { for (y, row) in o.chunks_exact_mut(w as usize).enumerate() { row.as_mut_ptr().copy_from_nonoverlapping(l.at.offset(y as isize * l.pitch as isize).cast(), w as usize); for v in row { *v = turned(*v); } } call!(m, 14, ()); } else { eprintln!("[video] the picture cannot be read ({:x})", r as u32); } } (o, w, h)
    }
    fn report(&self) { eprintln!("[video] frames={} draws={} textures decoded={} kept={} ({:.0} MB) copies={} targets={} programs={}", self.frame, self.card.as_ref().map_or(0, |c| c.draws), self.decodes, self.textures.len(), self.bytes as f64 / 1e6, self.copies, self.targets.len(), self.card.as_ref().map_or(0, |c| c.shaders.len())); }
}
impl Drop for Nine { fn drop(&mut self) { self.targets.clear(); self.textures.clear(); self.laid = None; if let Some(c) = &mut self.card { c.shaders.clear(); c.corners = None; } } }
