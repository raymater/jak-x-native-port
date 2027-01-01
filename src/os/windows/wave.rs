//! Sound on the Windows of the years 2000 (waveOut): in stereo, to the output that Windows uses.
use super::{CloseHandle, Handle, WaitForSingleObject};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
#[repr(C)] struct Header { data: *mut i16, bytes: u32, done: u32, user: usize, flags: u32, loops: u32, next: usize, rest: usize }
#[repr(C, packed)] struct Format { tag: u16, channels: u16, rate: u32, second: u32, frame: u16, bits: u16, more: u16 }
#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(to: *mut Handle, which: u32, f: *const Format, bell: Handle, more: usize, flags: u32) -> u32; fn waveOutPrepareHeader(w: Handle, h: *mut Header, n: u32) -> u32; fn waveOutUnprepareHeader(w: Handle, h: *mut Header, n: u32) -> u32;
    fn waveOutWrite(w: Handle, h: *mut Header, n: u32) -> u32; fn waveOutReset(w: Handle) -> u32; fn waveOutClose(w: Handle) -> u32; fn waveOutGetNumDevs() -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" { fn CreateEventW(a: *const c_void, manual: i32, on: i32, name: *const u16) -> Handle; }
const SIZE: u32 = std::mem::size_of::<Header>() as u32;
const DONE: u32 = 1;
/// How much waits to be heard, in samples: 64 ms. The mixer of these systems takes its sound by pieces of 10 to 30 ms.
const AHEAD: usize = 3072;
const AGAIN: Duration = Duration::from_secs(2);
/// An output that plays, and the pieces of sound it is given in turn.
struct Out { wave: Handle, bell: Handle, pieces: Vec<Box<Header>>, sound: Vec<Vec<i16>>, next: usize }
impl Out {
    fn open(block: usize) -> Option<Out> {
        let f = Format { tag: 1, channels: 2, rate: 48000, second: 192000, frame: 4, bits: 16, more: 0 };
        unsafe {
            let bell = CreateEventW(null(), 0, 0, null()); let mut wave = null_mut(); if waveOutOpen(&mut wave, !0, &f, bell, 0, 0x50000) != 0 { CloseHandle(bell); return None; } let n = AHEAD.div_ceil(block).max(3); let mut o = Out { wave, bell, pieces: vec![], sound: (0..n).map(|_| vec![0; block * 2]).collect(), next: 0 };
            for s in &mut o.sound { let mut h = Box::new(Header { data: s.as_mut_ptr(), bytes: s.len() as u32 * 2, done: 0, user: 0, flags: 0, loops: 0, next: 0, rest: 0 }); if waveOutPrepareHeader(wave, &mut *h, SIZE) != 0 { return None; } h.flags |= DONE; o.pieces.push(h); } Some(o)
        }
    }
    /// Waits until the oldest piece has been heard, then fills it again. False: the output is gone.
    fn write(&mut self, s: &[[i16; 2]]) -> bool {
        let from = Instant::now(); let n = self.next; let h: *mut Header = &mut *self.pieces[n]; unsafe { while (&raw const (*h).flags).read_volatile() & DONE == 0 { if from.elapsed() > AGAIN { return false; } WaitForSingleObject(self.bell, 20); } }
        let s = s.as_flattened(); let to = &mut self.sound[n]; let len = s.len().min(to.len()); to[..len].copy_from_slice(&s[..len]); self.next = (n + 1) % self.pieces.len(); unsafe { (*h).data = to.as_mut_ptr(); (*h).bytes = len as u32 * 2; (*h).flags &= !DONE; waveOutWrite(self.wave, h, SIZE) == 0 }
    }
}
impl Drop for Out { fn drop(&mut self) { unsafe { waveOutReset(self.wave); for h in &mut self.pieces { waveOutUnprepareHeader(self.wave, &mut **h, SIZE); } waveOutClose(self.wave); CloseHandle(self.bell); } } }
/// 48 kHz, 16 bits, left and right.
pub struct Stereo { out: RefCell<Option<Out>>, asked: Cell<Instant>, block: usize }
impl Stereo {
    /// `block`: how many samples are brought at once.
    pub fn open(block: usize) -> Result<Stereo, String> { let out = Out::open(block); if out.is_none() { eprintln!("[sound] no output for now"); } Ok(Stereo { out: RefCell::new(out), asked: Cell::new(Instant::now()), block }) }
    /// Waits for room. Without any output, the game goes on in silence.
    pub fn write(&self, o: &[[i16; 2]]) -> Result<(), String> {
        let mut out = self.out.borrow_mut(); if out.is_none() && self.asked.get().elapsed() >= AGAIN { self.asked.set(Instant::now()); *out = Out::open(self.block); } let done = out.as_mut().is_some_and(|out| o.chunks(self.block).all(|p| out.write(p))); if !done { *out = None; drop(out); std::thread::sleep(Duration::from_micros(o.len() as u64 * 1_000_000 / 48000)); } Ok(())
    }
}
/// These systems are given stereo only: no Dolby Digital straight to the output, no sound card in a DualSense.
pub struct Link;
impl Link { pub fn open() -> Option<Link> { (unsafe { waveOutGetNumDevs() } > 0).then_some(Link) } pub fn able(&self) -> bool { false } pub fn changes(&self) -> u32 { 0 } pub fn play(&self) -> Option<Stream> { None } }
pub struct Stream;
impl Stream { pub fn write(&self, _: &[i16]) -> bool { false } }
pub struct OnPad;
impl OnPad { pub fn open(_: &str, _: usize) -> Option<OnPad> { None } pub fn write(&self, _: &[i16]) -> bool { false } }
