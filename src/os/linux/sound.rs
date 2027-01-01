//! The desktop's sound server on Linux, spoken to through libpulse (PipeWire answers to it too): does the output in use take Dolby Digital as it is, and if so, sends it.
//! The server knows it from the screen or amplifier at the end of the HDMI cable, or from what the player ticked for an optical one.
use std::{cell::Cell, time::{Duration, Instant}};
use crate::library;
use std::ffi::{CStr, c_char, c_int, c_long, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
type P = *mut c_void;
library!(Pulse [c"libpulse.so.0", c"libpulse.so"] {
    fn pa_threaded_mainloop_new() -> P;
    fn pa_threaded_mainloop_get_api(P) -> P;
    fn pa_threaded_mainloop_start(P) -> c_int;
    fn pa_threaded_mainloop_stop(P);
    fn pa_threaded_mainloop_free(P);
    fn pa_threaded_mainloop_lock(P);
    fn pa_threaded_mainloop_unlock(P);
    fn pa_context_new(P, *const c_char) -> P;
    fn pa_context_connect(P, *const c_char, c_int, *const c_void) -> c_int;
    fn pa_context_disconnect(P);
    fn pa_context_unref(P);
    fn pa_context_get_state(P) -> c_int;
    fn pa_context_set_state_callback(P, Option<extern "C" fn(P, P)>, P);
    fn pa_context_set_subscribe_callback(P, Option<extern "C" fn(P, c_int, u32, P)>, P);
    fn pa_context_subscribe(P, c_int, *const c_void, P) -> P;
    fn pa_context_get_server_info(P, extern "C" fn(P, *const ServerInfo, P), P) -> P;
    fn pa_context_get_sink_info_by_name(P, *const c_char, extern "C" fn(P, *const SinkInfo, c_int, P), P) -> P;
    fn pa_operation_unref(P);
    fn pa_format_info_new() -> *mut Format;
    fn pa_format_info_free(*mut Format);
    fn pa_format_info_set_rate(*mut Format, c_int);
    fn pa_format_info_set_channels(*mut Format, c_int);
    fn pa_stream_new_extended(P, *const c_char, *const *const Format, u32, P) -> P;
    fn pa_stream_connect_playback(P, *const c_char, *const Attr, c_int, *const c_void, P) -> c_int;
    fn pa_stream_get_state(P) -> c_int;
    fn pa_stream_writable_size(P) -> usize;
    fn pa_stream_write(P, *const c_void, usize, P, i64, c_int) -> c_int;
    fn pa_stream_disconnect(P) -> c_int;
    fn pa_stream_unref(P);
});
#[repr(C)] struct Format { encoding: c_int, properties: P }
const DOLBY_DIGITAL: c_int = 2;                   // AC-3, dressed for a digital link
#[repr(C)] struct Sample { format: c_int, rate: u32, channels: u8 }
#[repr(C)] struct ServerInfo { user: P, host: P, version: P, name: P, sample: Sample, sink: *const c_char }
#[repr(C)] struct Channels { count: u8, each: [u32; 32] }
#[repr(C)] struct SinkInfo {
    name: *const c_char, index: u32, description: P, sample: Sample, places: Channels, module: u32, volume: Channels, mute: c_int, monitor: u32, monitor_name: P, latency: u64, driver: P, flags: c_int, properties: P,
    wished: u64, base: u32, state: c_int, steps: u32, card: u32, ports: u32, port: P, active: P, formats: u8, format: *const *const Format,
}
/// changes: how many times something has happened to the outputs.
struct Seen { pa: Pulse, able: AtomicBool, told: AtomicBool, changes: AtomicU32 }
/// The server does not tell of every change, a box ticked in its settings among them.
const AGAIN: Duration = Duration::from_secs(2);
/// A connection of its own, which watches the output in use for as long as the game runs.
pub struct Link { seen: Box<Seen>, asked: Cell<Instant>, main: P, context: P }
extern "C" fn context_state(c: P, s: P) { unsafe { let s = &*(s as *const Seen); match (s.pa.pa_context_get_state)(c) {
    4 => { (s.pa.pa_context_set_subscribe_callback)(c, Some(changed), s as *const Seen as P); s.drop((s.pa.pa_context_subscribe)(c, 0x281, null(), null_mut())); s.ask(c); } // outputs, server, cards
    5 | 6 => { s.able.store(false, Release); } _ => {}
} } }
extern "C" fn changed(c: P, _: c_int, _: u32, s: P) { let s = unsafe { &*(s as *const Seen) }; s.changes.fetch_add(1, Relaxed); s.ask(c); }
extern "C" fn server(c: P, i: *const ServerInfo, s: P) { unsafe { let s = &*(s as *const Seen); match i.as_ref() { Some(i) if !i.sink.is_null() => s.drop((s.pa.pa_context_get_sink_info_by_name)(c, i.sink, sink, s as *const Seen as P)), _ => s.able.store(false, Release) } } }
extern "C" fn sink(_: P, i: *const SinkInfo, end: c_int, s: P) { unsafe {
    let s = &*(s as *const Seen); if end != 0 { if end < 0 { s.able.store(false, Release); } return; } let Some(i) = i.as_ref() else { return };
    let able = !i.format.is_null() && (0..i.formats as usize).any(|n| (*i.format.add(n)).as_ref().is_some_and(|f| f.encoding == DOLBY_DIGITAL)); let new = s.able.swap(able, AcqRel) != able; if new { s.changes.fetch_add(1, Relaxed); }
    if !s.told.swap(true, Relaxed) || new { eprintln!("[sound] {}: {}", if i.name.is_null() { "output".into() } else { CStr::from_ptr(i.name).to_string_lossy() }, if able { "takes Dolby Digital" } else { "stereo only" }); }
} }
impl Seen {
    fn drop(&self, o: P) { if !o.is_null() { unsafe { (self.pa.pa_operation_unref)(o) } } }
    fn ask(&self, c: P) { unsafe { self.drop((self.pa.pa_context_get_server_info)(c, server, self as *const Seen as P)); } }
}
impl Link {
    pub fn open() -> Option<Link> {
        let seen = Box::new(Seen { pa: Pulse::open()?, able: AtomicBool::new(false), told: AtomicBool::new(false), changes: AtomicU32::new(0) }); let pa = &seen.pa;
        unsafe {
            let main = (pa.pa_threaded_mainloop_new)(); if main.is_null() { return None; } let context = (pa.pa_context_new)((pa.pa_threaded_mainloop_get_api)(main), c"Jak X".as_ptr()); if context.is_null() { (pa.pa_threaded_mainloop_free)(main); return None; }
            (pa.pa_context_set_state_callback)(context, Some(context_state), &raw const *seen as P); let l = Link { seen, asked: Cell::new(Instant::now()), main, context }; let pa = &l.seen.pa;
            if (pa.pa_context_connect)(context, null(), 0, null()) < 0 || (pa.pa_threaded_mainloop_start)(main) < 0 { return None; } Some(l)
        }
    }
    pub fn able(&self) -> bool {
        if self.asked.get().elapsed() >= AGAIN { self.asked.set(Instant::now()); self.locked(|pa| if unsafe { (pa.pa_context_get_state)(self.context) } == 4 { self.seen.ask(self.context); }); }
        self.seen.able.load(Acquire)
    }
    pub fn changes(&self) -> u32 { self.seen.changes.load(Relaxed) }
    fn locked<T>(&self, f: impl FnOnce(&Pulse) -> T) -> T { let pa = &self.seen.pa; unsafe { (pa.pa_threaded_mainloop_lock)(self.main); let r = f(pa); (pa.pa_threaded_mainloop_unlock)(self.main); r } }
    /// Dolby Digital straight to the output, which nothing else can use meanwhile.
    pub fn play(&self) -> Option<Stream<'_>> {
        const PART: u32 = crate::audio::ac3::SAMPLES as u32 * 4;
        let stream = self.locked(|pa| unsafe {
            let f = (pa.pa_format_info_new)(); (*f).encoding = DOLBY_DIGITAL; (pa.pa_format_info_set_rate)(f, 48000); (pa.pa_format_info_set_channels)(f, 2); let list = [f as *const Format];
            let s = (pa.pa_stream_new_extended)(self.context, c"game, 5.1".as_ptr(), list.as_ptr(), 1, null_mut()); (pa.pa_format_info_free)(f); if s.is_null() { return s; }
            let attr = Attr { most: !0, target: PART * 2, pre: PART, min: !0, fragment: !0 }; if (pa.pa_stream_connect_playback)(s, null(), &attr, 0x2000, null(), null_mut()) < 0 { (pa.pa_stream_unref)(s); return null_mut(); } s // the delay asked for is that of the whole way
        }); if stream.is_null() { return None; }
        let s = Stream { link: self, stream }; for _ in 0..400 { match self.locked(|pa| unsafe { (pa.pa_stream_get_state)(stream) }) { 2 => return Some(s), 3 | 4 => return None, _ => std::thread::sleep(Duration::from_millis(5)) } } None
    }
}
impl Drop for Link { fn drop(&mut self) { let pa = &self.seen.pa; self.locked(|pa| unsafe { (pa.pa_context_set_state_callback)(self.context, None, null_mut()); (pa.pa_context_set_subscribe_callback)(self.context, None, null_mut()); (pa.pa_context_disconnect)(self.context); }); unsafe { (pa.pa_threaded_mainloop_stop)(self.main); (pa.pa_context_unref)(self.context); (pa.pa_threaded_mainloop_free)(self.main); } } }
pub struct Stream<'a> { link: &'a Link, stream: P }
impl Stream<'_> {
    /// Waits for room, then hands over. False once the server no longer wants any.
    pub fn write(&self, d: &[i16]) -> bool {
        let n = std::mem::size_of_val(d); for _ in 0..1000 {
            let done = self.link.locked(|pa| unsafe { if (pa.pa_stream_get_state)(self.stream) != 2 { return Some(false); } let room = (pa.pa_stream_writable_size)(self.stream); if room == usize::MAX { return Some(false); } (room >= n).then(|| (pa.pa_stream_write)(self.stream, d.as_ptr().cast(), n, null_mut(), 0, 0) == 0) });
            if let Some(d) = done { return d; } std::thread::sleep(Duration::from_millis(2));
        } false
    }
}
impl Drop for Stream<'_> { fn drop(&mut self) { self.link.locked(|pa| unsafe { (pa.pa_stream_disconnect)(self.stream); (pa.pa_stream_unref)(self.stream); }); } }
#[repr(C)] struct Attr { most: u32, target: u32, pre: u32, min: u32, fragment: u32 }
library!(Simple [c"libpulse-simple.so.0", c"libpulse-simple.so"] {
    fn pa_simple_new(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const Sample, *const c_void, *const Attr, *mut c_int) -> *mut c_void;
    fn pa_simple_write(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
    fn pa_simple_free(*mut c_void);
});
/// The common way out: 48 kHz, 16 bits, left and right.
pub struct Stereo { pa: Simple, p: P }
impl Stereo {
    /// `block`: how many samples are brought at once.
    pub fn open(block: usize) -> Result<Stereo, String> {
        let pa = Simple::open().ok_or("libpulse-simple is not installed")?; let (spec, attr) = (Sample { format: 3, rate: 48000, channels: 2 }, Attr { most: !0, target: 768 * 4, pre: !0, min: block as u32 * 4, fragment: !0 }); let mut e = 0;
        let p = unsafe { (pa.pa_simple_new)(null(), c"Jak X".as_ptr(), 1, null(), c"game".as_ptr(), &spec, null(), &attr, &mut e) }; if p.is_null() { return Err(format!("no sound server (error {e})")); } Ok(Stereo { pa, p })
    }
    /// Waits for room.
    pub fn write(&self, o: &[[i16; 2]]) -> Result<(), String> { let mut e = 0; if unsafe { (self.pa.pa_simple_write)(self.p, o.as_ptr().cast(), std::mem::size_of_val(o), &mut e) } < 0 { Err(format!("error {e}")) } else { Ok(()) } }
}
impl Drop for Stereo { fn drop(&mut self) { unsafe { (self.pa.pa_simple_free)(self.p); } } }
library!(Alsa [c"libasound.so.2"] {
    fn snd_pcm_open(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    fn snd_pcm_set_params(*mut c_void, c_int, c_int, u32, u32, c_int, u32) -> c_int;
    fn snd_pcm_writei(*mut c_void, *const c_void, std::ffi::c_ulong) -> c_long;
    fn snd_pcm_recover(*mut c_void, c_int, c_int) -> c_int;
    fn snd_pcm_close(*mut c_void) -> c_int;
});
/// The sound card of a gamepad.
pub struct OnPad { a: Alsa, p: P, channels: usize }
impl OnPad {
    /// `channels`: 4, a DualSense; 2, a DualShock 4, which is given 48 kHz and plays 32.
    pub fn open(card: &str, channels: usize) -> Option<OnPad> {
        let a = Alsa::open()?; let name = std::ffi::CString::new(card).ok()?; let mut p = null_mut(); if unsafe { (a.snd_pcm_open)(&mut p, name.as_ptr(), 0, 0) } < 0 { return None; }
        let f = OnPad { a, p, channels }; (unsafe { (f.a.snd_pcm_set_params)(p, 2, 3, channels as u32, 48000, (channels == 2) as c_int, 20000) } >= 0).then_some(f) // 16 bits, interleaved
    }
    /// Waits for room. False: unplugged.
    pub fn write(&self, o: &[i16]) -> bool { let n = unsafe { (self.a.snd_pcm_writei)(self.p, o.as_ptr().cast(), (o.len() / self.channels) as _) }; n >= 0 || unsafe { (self.a.snd_pcm_recover)(self.p, n as c_int, 1) } >= 0 }
}
impl Drop for OnPad { fn drop(&mut self) { unsafe { (self.a.snd_pcm_close)(self.p); } } }
