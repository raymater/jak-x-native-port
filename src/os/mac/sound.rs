//! Sound on macOS: stereo through the system's audio queues, which follow the output in use by themselves. The system offers no way to hand
//! over Dolby Digital that is already made without taking the output for ourselves: the game stays in stereo here.
use crate::core::locks::Hold;
use std::ffi::c_void;
use std::ptr::null;
use std::sync::{Condvar, Mutex};
use std::time::Duration;
type P = *mut c_void;
#[repr(C)] struct Kind { rate: f64, id: u32, flags: u32, packet: u32, frames: u32, frame: u32, channels: u32, bits: u32, rest: u32 }
#[repr(C)] struct Part { room: u32, data: *mut u8, bytes: u32, user: P, more: [usize; 4] }
crate::library!(Queues [c"/System/Library/Frameworks/AudioToolbox.framework/AudioToolbox"] {
    fn AudioQueueNewOutput(*const Kind, extern "C" fn(P, P, *mut Part), P, P, *const c_void, u32, *mut P) -> i32;
    fn AudioQueueAllocateBuffer(P, u32, *mut *mut Part) -> i32;
    fn AudioQueueEnqueueBuffer(P, *mut Part, u32, *const c_void) -> i32;
    fn AudioQueueStart(P, *const c_void) -> i32;
    fn AudioQueueReset(P) -> i32;
    fn AudioQueueDispose(P, u8) -> i32;
});
struct Free { list: Mutex<Vec<usize>>, back: Condvar }
/// The common way out: 48 kHz, 16 bits, left and right.
pub struct Stereo { q: Queues, p: P, free: Box<Free>, begun: std::cell::Cell<bool> }
extern "C" fn played(f: P, _: P, b: *mut Part) { let f = unsafe { &*f.cast::<Free>() }; f.list.hold().push(b as usize); f.back.notify_one(); }
impl Stereo {
    /// `block`: how many samples are brought at once.
    pub fn open(block: usize) -> Result<Stereo, String> {
        let q = Queues::open().ok_or("AudioToolbox")?; let free = Box::new(Free { list: Mutex::default(), back: Condvar::new() }); let k = Kind { rate: 48000.0, id: u32::from_be_bytes(*b"lpcm"), flags: 4 | 8, packet: 4, frames: 1, frame: 4, channels: 2, bits: 16, rest: 0 };
        let mut p = std::ptr::null_mut(); let e = unsafe { (q.AudioQueueNewOutput)(&k, played, (&raw const *free).cast_mut().cast(), std::ptr::null_mut(), null(), 0, &mut p) }; if e != 0 { return Err(format!("error {e}")); }
        for _ in 0..(1024usize.div_ceil(block) + 1).max(3) { let mut b = std::ptr::null_mut(); let e = unsafe { (q.AudioQueueAllocateBuffer)(p, block as u32 * 4, &mut b) }; if e != 0 { unsafe { (q.AudioQueueDispose)(p, 1); } return Err(format!("error {e}")); } free.list.hold().push(b as usize); }
        Ok(Stereo { q, p, free, begun: false.into() })
    }
    /// Waits for room.
    pub fn write(&self, o: &[[i16; 2]]) -> Result<(), String> {
        let (mut l, late) = self.free.back.wait_timeout_while(self.free.list.hold(), Duration::from_secs(1), |l| l.is_empty()).unwrap(); if late.timed_out() && l.is_empty() { drop(l); unsafe { (self.q.AudioQueueReset)(self.p); (self.q.AudioQueueStart)(self.p, null()); } return Ok(()); } // the output went away: the queue starts again on the new one
        let b = l.pop().unwrap() as *mut Part; let last = l.is_empty(); drop(l); unsafe { let n = size_of_val(o).min((*b).room as usize); (*b).data.copy_from_nonoverlapping(o.as_ptr().cast(), n); (*b).bytes = n as u32; let e = (self.q.AudioQueueEnqueueBuffer)(self.p, b, 0, null()); if e != 0 { self.free.list.hold().push(b as usize); std::thread::sleep(Duration::from_millis(5)); } if last && !self.begun.replace(true) { (self.q.AudioQueueStart)(self.p, null()); } } Ok(())
    }
}
impl Drop for Stereo { fn drop(&mut self) { unsafe { (self.q.AudioQueueDispose)(self.p, 1); } } }
/// Dolby Digital: not here.
pub struct Link;
impl Link { pub fn open() -> Option<Link> { Some(Link) } pub fn able(&self) -> bool { false } pub fn changes(&self) -> u32 { 0 } pub fn play(&self) -> Option<Stream> { None } }
pub struct Stream;
impl Stream { pub fn write(&self, _: &[i16]) -> bool { false } }
/// The sound card of a DualSense: its motors are spoken to in another way here (pads.rs).
pub struct OnPad;
impl OnPad { pub fn open(_: &str, _: usize) -> Option<OnPad> { None } pub fn write(&self, _: &[i16]) -> bool { false } }
