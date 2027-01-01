//! Sound on Windows (WASAPI): in stereo with the other programs, or Dolby Digital straight to an output that takes it.
use super::{CloseHandle, Handle, WaitForSingleObject, com::{self, Guid, Object, begin, make}};
use crate::call;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
#[link(name = "kernel32")]
unsafe extern "system" { fn CreateEventW(a: *const c_void, manual: i32, on: i32, name: *const u16) -> Handle; }
const CLIENT: Guid = Guid(0x1cb9ad4c, 0xdbfa, 0x4c32, [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2]);
const RENDER: Guid = Guid(0xf294acfc, 0x3146, 0x4483, [0xa7, 0xbf, 0xad, 0xdc, 0xa7, 0xc2, 0x60, 0xe2]);
/// WAVEFORMATEXTENSIBLE, with what Dolby Digital on a digital link adds.
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Format { tag: u16, channels: u16, rate: u32, second: u32, frame: u16, bits: u16, more: u16, valid: u16, places: u32, kind: Guid, coded: [u32; 3] }
fn plain(channels: u16, places: u32) -> Format { Format { tag: 0xfffe, channels, rate: 48000, second: 96000 * channels as u32, frame: channels * 2, bits: 16, more: 22, valid: 16, places, kind: Guid(1, 0, 0x10, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]), coded: [0; 3] } }
fn dolby() -> Format { let mut f = plain(2, 3); f.more = 34; f.kind = Guid(0x92, 0, 0xcea, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]); f.coded = [48000, 6, 0]; f }
fn outputs() -> Option<Object> { begin(false); make(&Guid(0xbcde0395, 0xe52f, 0x467c, [0x8e, 0x3d, 0xc4, 0x57, 0x92, 0x91, 0x69, 0x2e]), &Guid(0xa95664d2, 0x9614, 0x4f35, [0xa7, 0x46, 0xde, 0x8d, 0xb6, 0x36, 0x17, 0xe6])) }
/// The output Windows uses, and its name.
fn usual(all: &Object) -> Option<(Object, String)> { unsafe { let mut p = null_mut(); if call!(all, 4, (i32, i32, *mut *mut c_void), 0, 0, &mut p) < 0 { return None; } let d = Object(p); let mut t = null_mut::<u16>(); call!(d, 5, (*mut *mut u16), &mut t); Some((d, com::text(t))) } }
fn client(d: &Object) -> Option<Object> { let mut p = null_mut(); (unsafe { call!(d, 3, (*const Guid, u32, *const c_void, *mut *mut c_void), &CLIENT, 1, null(), &mut p) } >= 0).then(|| Object(p)) }
/// How many channels Windows mixes for it.
fn has(d: &Object) -> Option<usize> { let c = client(d)?; let mut f = null_mut::<Format>(); unsafe { if call!(c, 8, (*mut *mut Format), &mut f) < 0 || f.is_null() { return None; } let n = (&raw const (*f).channels).read_unaligned(); com::CoTaskMemFree(f.cast()); Some(n as usize) } }
/// An output that plays.
struct Out { client: Object, render: Object, size: u32, bell: Handle, id: String }
impl Out {
    /// `alone`: nothing else plays there meanwhile, and what is written goes out as it is.
    fn open(d: Object, id: String, f: &Format, alone: bool, ms: i64) -> Option<Out> {
        let client = client(&d)?; let flags = if alone { 0 } else { 0x40000 | 0x8000_0000 | 0x0800_0000 }; // tells when it wants more; converts to its own rate
        unsafe {
            let r = call!(client, 3, (i32, u32, i64, i64, *const Format, *const c_void), alone as i32, flags, ms * 10000, 0, f, null()); if r < 0 { eprintln!("[sound] this output does not open ({:x})", r as u32); return None; }
            let mut size = 0u32; call!(client, 4, (*mut u32), &mut size); let mut p = null_mut(); if call!(client, 14, (*const Guid, *mut *mut c_void), &RENDER, &mut p) < 0 { return None; }
            let o = Out { client, render: Object(p), size, bell: if alone { null_mut() } else { CreateEventW(null(), 0, 0, null()) }, id }; if !alone && call!(o.client, 13, (Handle), o.bell) < 0 { return None; }
            let channels = f.channels as usize; o.put(&vec![0; size as usize * channels / if alone { 1 } else { 2 }], channels); (call!(o.client, 10, ()) >= 0).then_some(o) // begins with silence
        }
    }
    /// How many samples would fit now; None: the output is gone.
    fn free(&self) -> Option<u32> { let mut n = 0u32; (unsafe { call!(self.client, 6, (*mut u32), &mut n) } >= 0).then(|| self.size - n.min(self.size)) }
    fn put(&self, s: &[i16], channels: usize) -> bool { let n = (s.len() / channels) as u32; let mut p = null_mut::<i16>(); unsafe { if call!(self.render, 3, (u32, *mut *mut i16), n, &mut p) < 0 { return false; } p.copy_from_nonoverlapping(s.as_ptr(), s.len()); call!(self.render, 4, (u32, u32), n, 0) >= 0 } }
    /// Waits until no more than `most` samples are waiting there, then adds these.
    fn write(&self, s: &[i16], channels: usize, most: u32) -> bool {
        let n = (s.len() / channels) as u32; let from = Instant::now(); let most = most.min(self.size).max(n); loop { let Some(f) = self.free() else { return false }; if self.size - f + n <= most { return self.put(s, channels); } if from.elapsed() > Duration::from_secs(2) { return false; } if self.bell.is_null() { std::thread::sleep(Duration::from_millis(2)); } else { unsafe { WaitForSingleObject(self.bell, 20); } } }
    }
}
impl Drop for Out { fn drop(&mut self) { unsafe { call!(self.client, 11, ()); if !self.bell.is_null() { CloseHandle(self.bell); } } } }
const AGAIN: Duration = Duration::from_secs(2);
/// The common way out: 48 kHz, 16 bits, left and right. Follows the player from one output to another.
/// ahead: how many samples may wait there: Windows takes ten milliseconds at a time, some drivers more. It grows each time none are left.
pub struct Stereo { all: Object, out: RefCell<Option<Out>>, asked: Cell<Instant>, block: usize, ahead: Cell<u32> }
const AHEAD: [u32; 2] = [960, 1680];
impl Stereo {
    /// `block`: how many samples are brought at once.
    pub fn open(block: usize) -> Result<Stereo, String> { let all = outputs().ok_or("Windows has no sound")?; let s = Stereo { all, out: RefCell::new(None), asked: Cell::new(Instant::now()), block, ahead: Cell::new(AHEAD[0]) }; s.find(); if s.out.borrow().is_none() { eprintln!("[sound] no output for now"); } Ok(s) }
    fn find(&self) { *self.out.borrow_mut() = None; *self.out.borrow_mut() = usual(&self.all).and_then(|(d, id)| Out::open(d, id, &plain(2, 3), false, 40)); }
    /// Waits for room.
    pub fn write(&self, o: &[[i16; 2]]) -> Result<(), String> {
        if self.asked.get().elapsed() >= AGAIN { self.asked.set(Instant::now()); let now = usual(&self.all).map(|u| u.1); let had = self.out.borrow().as_ref().map(|o| o.id.clone()); if now != had { self.find(); } }
        let done = self.out.borrow().as_ref().is_some_and(|out| { if out.free() == Some(out.size) { self.ahead.set((self.ahead.get() + self.block as u32).min(AHEAD[1])); } out.write(o.as_flattened(), 2, self.ahead.get()) }); if !done { *self.out.borrow_mut() = None; std::thread::sleep(Duration::from_micros(o.len() as u64 * 1_000_000 / 48000)); } Ok(()) // without any output, the game goes on in silence
    }
}
/// Watches the output in use: does it take Dolby Digital as it is?
pub struct Link { all: Object, able: Cell<bool>, changes: Cell<u32>, id: RefCell<Option<String>>, asked: Cell<Option<Instant>> }
impl Link {
    pub fn open() -> Option<Link> { Some(Link { all: outputs()?, able: Cell::new(false), changes: Cell::new(0), id: RefCell::new(None), asked: Cell::new(None) }).filter(|l| usual(&l.all).is_some()) }
    pub fn able(&self) -> bool {
        if self.asked.get().is_none_or(|a| a.elapsed() >= AGAIN) {
            self.asked.set(Some(Instant::now())); let now = usual(&self.all); let id = now.as_ref().map(|n| n.1.clone()); if id != *self.id.borrow() { self.changes.set(self.changes.get() + 1); *self.id.borrow_mut() = id;
            let able = now.and_then(|n| client(&n.0)).is_some_and(|c| unsafe { call!(c, 7, (i32, *const Format, *mut *mut c_void), 1, &dolby(), null_mut()) } == 0); self.able.set(able); eprintln!("[sound] the output {}", if able { "takes Dolby Digital" } else { "is in stereo" }); }
        } self.able.get()
    }
    pub fn changes(&self) -> u32 { self.changes.get() }
    /// Dolby Digital straight to the output, which nothing else can use meanwhile.
    pub fn play(&self) -> Option<Stream> { let (d, id) = usual(&self.all)?; Some(Stream { out: Out::open(d, id, &dolby(), true, 64)?, rest: RefCell::default() }) }
}
pub struct Stream { out: Out, rest: RefCell<VecDeque<i16>> }
impl Stream {
    /// Waits for room, then hands over. False once the output no longer wants any.
    pub fn write(&self, d: &[i16]) -> bool { let mut r = self.rest.borrow_mut(); r.extend(d); while r.len() >= 1024 { let part: Vec<i16> = r.drain(..1024).collect(); if !self.out.write(&part, 2, self.out.size) { return false; } } true }
}
/// The sound card of a gamepad.
pub struct OnPad(Out, usize);
impl OnPad {
    /// `name`: a part of what Windows calls it; `channels`: 4, a DualSense; 2, a DualShock 4. Both go by the same name: how many the card has tells which it is.
    pub fn open(name: &str, channels: usize) -> Option<OnPad> {
        #[repr(C)] struct Value { kind: u16, pad: [u16; 3], v: [usize; 2] } let all = outputs()?;
        unsafe {
            let mut l = null_mut(); if call!(all, 3, (i32, u32, *mut *mut c_void), 0, 1, &mut l) < 0 { return None; } let l = Object(l); let mut n = 0u32; call!(l, 3, (*mut u32), &mut n);
            for i in 0..n {
                let mut d = null_mut(); if call!(l, 4, (u32, *mut *mut c_void), i, &mut d) < 0 { continue; } let d = Object(d); let mut s = null_mut(); if call!(d, 4, (u32, *mut *mut c_void), 0, &mut s) < 0 { continue; } let s = Object(s); let mut v = Value { kind: 0, pad: [0; 3], v: [0; 2] };
                let key = (Guid(0xa45c254e, 0xdf1c, 0x4efd, [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0]), 14u32); if call!(s, 5, (*const (Guid, u32), *mut Value), &key, &mut v) < 0 || v.kind != 31 { continue; } if com::text(v.v[0] as *const u16).contains(name) && has(&d) == Some(channels) { return Out::open(d, String::new(), &plain(channels as u16, if channels == 4 { 0x33 } else { 3 }), false, 30).map(|o| OnPad(o, channels)); }
            } None
        }
    }
    /// Waits for room. False: unplugged.
    pub fn write(&self, o: &[i16]) -> bool { self.0.write(o, self.1, 960) }
}
