//! The game's disc: found in a drive or in an image the player made of it, recognised, then copied and checked.
use super::words::{self, Phrase, Text};
use crate::sys::{self, Tray};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
const SECTOR: u64 = 2048;
/// The disc the port was made for, and what is known of it: its boot program's own checksum (all its words combined, as emulators
/// list them), and the checksum of the whole disc.
pub const BOOT: &str = "SCES_532.86";
const BOOT_SUM: u32 = 0xdf659e77;
pub const WHOLE: u32 = 0xf3ea9121;
pub use crate::sys::{is_drive, open_tray, share};
#[derive(Clone, PartialEq, Debug)]
pub enum Seen { Empty, Open, Busy, Denied(Phrase), Unreadable(Phrase), Other(Phrase), Good(u64) } // Unreadable: there is a disc, but it cannot be read; Other: not the one; Good: its size
/// The computer's disc drives. PS2RT_TEST_DRIVE: a file that the tests take for one.
pub fn drives() -> Vec<PathBuf> { match crate::core::stop::env("PS2RT_TEST_DRIVE") { Some(p) => vec![p.into()], None => sys::drives() } }
pub fn drive_name(p: &Path) -> String { if is_drive(p) { sys::drive_name(p) } else { p.display().to_string() } }
/// Is a disc in the drive that nobody has looked at yet? Then recognising it takes a moment.
pub fn waiting(p: &Path) -> bool { is_drive(p) && still(p) }
/// What a drive holds, or a copy made before.
pub fn look(p: &Path) -> Seen {
    let denied = |e: std::io::Error| if e.kind() == std::io::ErrorKind::PermissionDenied { Seen::Denied((&words::DENIED).into()) } else { Seen::Denied(e.to_string().into()) };
    if is_drive(p) { return match sys::tray(p) { Err(e) => denied(e), Ok(Tray::Empty) => Seen::Empty, Ok(Tray::Open) => Seen::Open, Ok(Tray::Busy) => Seen::Busy, Ok(Tray::Disc) => match sys::open_disc(p) { Ok(f) => recognise(&f, None), Err(_) => Seen::Busy } }; }
    let f = match File::open(p) { Ok(f) => f, Err(e) => return denied(e) }; match f.metadata() { Ok(m) if m.is_file() => recognise(&f, Some(m.len())), _ => Seen::Unreadable((&words::UNREADABLE).into()) }
}
/// Is there still a disc, since the last look a moment ago?
pub fn still(p: &Path) -> bool { if is_drive(p) { matches!(sys::tray(p), Ok(Tray::Disc)) } else { p.exists() } }
/// To be read from its beginning to its end: a drive, or a file.
pub fn open(p: &Path) -> std::io::Result<File> { if is_drive(p) { sys::open_disc(p) } else { File::open(p) } }
fn word(b: &[u8], o: usize) -> u32 { b.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap())) }
fn sectors(f: &File, at: u32, bytes: u32) -> Option<Vec<u8>> { if bytes > 16 << 20 { return None; } let mut b = vec![0; bytes as usize]; sys::read_at(f, &mut b, at as u64 * SECTOR).ok()?; Some(b) }
/// A file of the disc's first folder.
fn file(f: &File, name: &str) -> Option<Vec<u8>> {
    let head = sectors(f, 16, 2048)?; let list = sectors(f, word(&head, 158), word(&head, 166))?; let mut o = 0;
    while o + 34 < list.len() { let n = list[o] as usize; if n == 0 { o = (o / 2048 + 1) * 2048; continue; } let e = list.get(o + 33..o + 33 + list[o + 32] as usize)?; if e.split(|c| *c == b';').next() == Some(name.as_bytes()) { return sectors(f, word(&list, o + 2), word(&list, o + 10)); } o += n; } None
}
fn recognise(f: &File, room: Option<u64>) -> Seen {
    let other = |t: &'static Text| Seen::Other(t.into()); let bad = |t: &'static Text| Seen::Unreadable(t.into()); let Some(head) = sectors(f, 16, 2048) else { return bad(&words::UNREADABLE) }; if &head[1..6] != b"CD001" { return other(&words::NOT_PS2) }
    let size = word(&head, 80) as u64 * SECTOR; let Some(start) = file(f, "SYSTEM.CNF") else { return other(&words::NOT_PS2) }; let start = String::from_utf8_lossy(&start).into_owned();
    let Some(boot) = start.split_once("cdrom0:").and_then(|t| t.1.split_once(';')).map(|t| t.0.trim_start_matches('\\').to_string()) else { return other(&words::NOT_PS2) };
    if boot != BOOT { return Seen::Other(match boot.as_str() { "SCUS_974.29" => (&words::AMERICAN).into(), _ => Phrase(&words::OTHER_GAME, vec![boot.replace('.', "").replace('_', "-")]) }); }
    if room.is_some_and(|r| r < size) { return bad(&words::UNREADABLE); }
    let Some(program) = file(f, BOOT) else { return bad(&words::DIRTY) };
    if program.as_chunks::<4>().0.iter().fold(0, |s, w| s ^ u32::from_le_bytes(*w)) != BOOT_SUM { return other(&words::ALTERED); } Seen::Good(size)
}
/// The usual checksum of files (CRC-32), eight bytes at a time.
pub struct Sum { table: Box<[[u32; 256]; 8]>, now: u32 }
impl Default for Sum {
    fn default() -> Sum { let mut t = Box::new([[0u32; 256]; 8]); for i in 0..256 { t[0][i] = (0..8).fold(i as u32, |c, _| c >> 1 ^ if c & 1 != 0 { 0xedb88320 } else { 0 }); } for k in 1..8 { for i in 0..256 { let c = t[k - 1][i]; t[k][i] = c >> 8 ^ t[0][c as usize & 255]; } } Sum { table: t, now: !0 } }
}
impl Sum {
    pub fn add(&mut self, b: &[u8]) {
        let t = &*self.table; let mut c = self.now; let (many, rest) = b.as_chunks::<8>();
        for w in many { let v = u64::from_le_bytes(*w) ^ c as u64; c = (0..8).fold(0, |s, i| s ^ t[7 - i][(v >> (i * 8)) as usize & 255]); } for b in rest { c = c >> 8 ^ t[0][(c as u8 ^ b) as usize]; } self.now = c;
    }
    pub fn end(&self) -> u32 { !self.now }
}
/// While a copy waits for the disc to be put back: what the drive is doing meanwhile. None when nothing is missing.
mod missing { use super::Seen; use crate::core::locks::Hold; use std::sync::Mutex; static NOW: Mutex<Option<Seen>> = Mutex::new(None); pub fn get() -> Option<Seen> { NOW.hold().clone() } pub fn set(s: Option<Seen>) { *NOW.hold() = s; } }
pub use missing::get as lost;
/// The player's disc, or the image of it. Taken out while it is read, it is waited for, and read on from where it was.
pub struct Original { path: PathBuf, size: u64, file: RefCell<File>, feigned: bool }
impl Original {
    /// Waits for it if it is not there. `size`: what it must be, once it has been seen.
    pub fn open(path: &Path, size: Option<u64>, stop: &dyn Fn() -> bool) -> Result<Original, String> { let (f, n) = match size.and_then(|n| Some((open(path).ok()?, n))) { Some(f) => f, None => { let (f, n, _) = wait_for(path, size, stop)?; (f, n) } }; Ok(Original { path: path.into(), size: n, file: RefCell::new(f), feigned: feigned(path) }) }
}
/// A file that stands for a drive, to try the installer.
pub fn feigned(path: &Path) -> bool { crate::core::stop::env("PS2RT_TEST_DRIVE").is_some_and(|p| Path::new(&p) == path) }
/// The disc once it can be read, its size, and whether it had to be waited for.
fn wait_for(path: &Path, size: Option<u64>, stop: &dyn Fn() -> bool) -> Result<(File, u64, bool), String> {
    let mut waited = false; let leave = |e: String| { missing::set(None); Err(e) };
    loop {
        let s = match look(path) { Seen::Good(n) if size.is_some_and(|s| s != n) => Seen::Other((&words::ALTERED).into()), Seen::Good(n) => { if let Ok(f) = open(path) { missing::set(None); return Ok((f, n, waited)); } Seen::Busy } s => s };
        match &s { Seen::Denied(t) if *t == Phrase::from(&words::DENIED) => return leave(t.now()), Seen::Other(t) | Seen::Unreadable(t) if !waited && !is_drive(path) => return leave(t.now()), _ => {} } // an image that is no good will not get better
        missing::set(Some(if let Seen::Denied(_) = s { Seen::Denied(Phrase(&words::AWAITED, vec![path.to_string_lossy().trim_start_matches(r"\\.\").into()])) } else { s })); waited = true; for _ in 0..5 { if stop() { return leave(super::STOPPED.into()); } std::thread::sleep(Duration::from_millis(100)); }
    }
}
/// Reads a part, insisting where the disc is worn: smaller pieces, several times. Says whether the disc had to be waited for.
fn read(f: &dyn Source, b: &mut [u8], at: u64, stop: &dyn Fn() -> bool) -> Result<bool, String> {
    if f.get(b, at).is_ok() { return Ok(false); } let mut waited = false;
    for (i, s) in b.chunks_mut(SECTOR as usize).enumerate() {
        let at = at + i as u64 * SECTOR; let mut tries = 0;
        while let Err(e) = f.get(s, at) { if stop() { return Err(super::STOPPED.into()); } if f.back(&e, tries, stop)? { waited = true; tries = 0; continue; } tries += 1; if tries == 6 { return Err(words::WORN.with(&[&format!("{:.0}", at as f64 * 100.0 / f.size().max(1) as f64)])); } std::thread::sleep(Duration::from_millis(300)); }
    } Ok(waited)
}
pub trait Source { fn get(&self, b: &mut [u8], at: u64) -> std::io::Result<()>; fn size(&self) -> u64;
    /// After an error, the `tries`-th at that place: true if it had been taken out and is there again.
    fn back(&self, _: &std::io::Error, _tries: u32, _stop: &dyn Fn() -> bool) -> Result<bool, String> { Ok(false) } }
impl Source for Original {
    fn get(&self, b: &mut [u8], at: u64) -> std::io::Result<()> { if self.feigned && !self.path.exists() { return Err(std::io::Error::from_raw_os_error(5)); } if self.feigned && let Some(v) = crate::core::stop::env("PS2RT_TEST_SPEED").and_then(|v| v.parse::<f64>().ok()) { std::thread::sleep(Duration::from_secs_f64(b.len() as f64 / 1e6 / v.max(0.1))); } sys::read_at(&self.file.borrow(), b, at) }
    fn size(&self) -> u64 { self.size }
    fn back(&self, e: &std::io::Error, tries: u32, stop: &dyn Fn() -> bool) -> Result<bool, String> {
        if !sys::disc_gone(e) && still(&self.path) && tries != 3 { return Ok(false); } if tries == 3 && still(&self.path) { if let Ok(f) = open(&self.path) { *self.file.borrow_mut() = f; } return Ok(false); } // out and in again too fast to be seen: only the drive opened anew reads it
        let (f, _, waited) = wait_for(&self.path, Some(self.size), stop)?; *self.file.borrow_mut() = f; Ok(waited)
    }
}
/// A copy of it.
pub struct Disc(pub File, pub u64);
impl Source for Disc { fn get(&self, b: &mut [u8], at: u64) -> std::io::Result<()> { sys::read_at(&self.0, b, at) } fn size(&self) -> u64 { self.1 } }
/// Bytes per second over the last few seconds: what the drive does now, not what it did on the average.
#[derive(Default)]
pub struct Pace(VecDeque<(Instant, u64)>);
impl Pace {
    pub fn at(&mut self, now: Instant, at: u64) -> f64 { self.0.push_back((now, at)); while self.0.len() > 2 && now - self.0[1].0 >= Duration::from_secs(3) { self.0.pop_front(); } let (t, a) = self.0[0]; (at - a) as f64 / (now - t).as_secs_f64().max(0.001) }
}
/// Copies the disc, or only checks it when `to` is None. `said`: how far, and bytes per second. Returns the checksum of what was read.
/// `gently`: to a USB stick or a card. Its fast memory is soon full and its chip warms up: when it falls to a third of what it did, it is left to breathe, which costs less than insisting.
/// What is written goes to the drive little by little: left to the system, gigabytes would wait for the end, and hold whoever wants to stop.
pub fn copy(from: &dyn Source, to: Option<&File>, gently: bool, stop: &dyn Fn() -> bool, said: &mut dyn FnMut(f32, f64)) -> Result<u32, String> {
    const PART: usize = 1 << 20; let step: u64 = if gently { 16 << 20 } else { 64 << 20 }; let (mut best, mut since, mut rests) = (0.0f64, Instant::now(), 0); let size = from.size(); if let Some(t) = to { sys::whole_room(t, size); } let mut b = vec![0u8; PART]; let mut sum = Sum::default(); let mut at = 0; let mut pace = Pace::default(); pace.at(Instant::now(), 0); let mut last = Instant::now();
    while at < size {
        if stop() { return Err(super::STOPPED.into()); } let n = (PART as u64).min(size - at) as usize; if read(from, &mut b[..n], at, stop)? { pace = Pace::default(); pace.at(Instant::now(), at); since = Instant::now(); } sum.add(&b[..n]);
        if let Some(t) = to { sys::write_at(t, &b[..n], at).map_err(|e| if sys::drive_full(&e) { words::FULL.now().into() } else if e.kind() == std::io::ErrorKind::FileTooLarge { words::FAT.now().into() } else { words::CANNOT_WRITE.with(&[&e.to_string()]) })?; if at % step + n as u64 >= step { let _ = t.sync_data(); if gently { let now = step as f64 / since.elapsed().as_secs_f64().max(1e-3); best = best.max(now); if now < best / 3.0 && rests < 40 { rests += 1; best *= 0.9; std::thread::sleep(Duration::from_millis(1500)); } since = Instant::now(); } } } at += n as u64;
        if last.elapsed() > Duration::from_millis(100) || at == size { last = Instant::now(); said(at as f32 / size as f32, pace.at(last, at)); }
    } Ok(sum.end())
}
