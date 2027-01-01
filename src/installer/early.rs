//! The copy that begins as soon as the disc is recognised, while the player is still answering: into a temporary folder, from which
//! the game is then only moved. The folder is locked for as long as this installer lives, so that another one can tell what was left behind.
use crate::core::locks::{Hold, Rest};
use super::{disc, *};
use std::fs::File;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
const NAME: &str = "jakx-installation-";
/// Left free beside it, for the rest of the computer.
const MARGIN: u64 = 1 << 30;
/// Where the temporary folders are: with the player's other passing files, on a real drive (the system's own is often in memory).
fn place() -> PathBuf { env("PS2RT_EARLY").map_or_else(sys::cache, PathBuf::from) }
/// The room a copy ahead asks for, and what there is: with what it has already taken, and nothing on a drive that cannot hold such a file.
pub fn needs(size: u64) -> u64 { size + MARGIN }
pub fn room(size: u64) -> u64 { let at = place(); if size >> 32 != 0 && !sys::large_files(&existing(&at)) { 0 } else { free_room(&at) + held(&at) } }
pub struct Early { pub dir: PathBuf, pub source: PathBuf, size: u64, lock: Mutex<Option<File>>, halt: AtomicBool, written: AtomicU64, speed: Mutex<f64>, done: Mutex<Option<Result<u32, String>>>, ready: Condvar }
/// What is being copied now, for the room it already takes.
static NOW: Mutex<Option<Arc<Early>>> = Mutex::new(None);
/// How much of the disc is already on the drive this folder is on: moving it there takes no more room.
pub fn held(folder: &Path) -> u64 { NOW.hold().as_ref().filter(|e| sys::same_drive(&e.dir, &existing(folder))).map_or(0, |e| e.written.load(Relaxed)) }
/// Takes away what former installations left when they were cut short; those still going on are locked, and left alone.
pub fn clean_old() {
    for d in fs::read_dir(place()).into_iter().flatten().flatten().filter(|d| d.file_name().to_string_lossy().starts_with(NAME) && d.file_type().is_ok_and(|t| t.is_dir())).map(|d| d.path()) {
        let stale = File::options().write(true).open(d.join("lock")).map_or(true, |f| f.try_lock().is_ok()); if stale { wipe(&d); }
    }
}
/// Only what this module puts there.
fn wipe(d: &Path) { for f in [IMAGE, PROGRAM, "lock"] { let _ = fs::remove_file(d.join(f)); } let _ = fs::remove_dir(d); }
impl Early {
    /// None: no room for it; the disc is then copied at its turn.
    pub fn begin(source: &Path, size: u64) -> Option<Arc<Early>> {
        let at = place(); fs::create_dir_all(&at).ok()?; if room(size) < needs(size) { return None; } static N: AtomicU64 = AtomicU64::new(0); let dir = at.join(format!("{NAME}{}-{}", std::process::id(), N.fetch_add(1, Relaxed))); fs::create_dir(&dir).ok()?;
        let lock = File::create(dir.join("lock")).ok().filter(|f| f.try_lock().is_ok()); let Some(lock) = lock else { wipe(&dir); return None };
        let e = Arc::new(Early { dir, source: source.into(), size, lock: Mutex::new(Some(lock)), halt: AtomicBool::new(false), written: AtomicU64::new(0), speed: Mutex::new(0.0), done: Mutex::new(None), ready: Condvar::new() }); *NOW.hold() = Some(e.clone());
        let w = e.clone(); std::thread::spawn(move || { let r = w.work(); if r.is_err() { let _ = fs::remove_file(w.dir.join(IMAGE)); w.written.store(0, Relaxed); } *w.done.hold() = Some(r); w.ready.notify_all(); }); Some(e)
    }
    fn work(&self) -> Result<u32, String> {
        let me = parts::own_program().map_err(|e| e.to_string())?; fs::write(self.dir.join(PROGRAM), me).map_err(|e| trouble(&self.dir, e))?; // the game's program is this one
        let from = disc::Original::open(&self.source, Some(self.size), &|| self.halt.load(Relaxed))?; let to = self.dir.join(IMAGE); let file = File::create(&to).map_err(|e| trouble(&to, e))?;
        let sum = disc::copy(&from, Some(&file), false, &|| self.halt.load(Relaxed), &mut |f, v| { self.written.store((self.size as f64 * f as f64) as u64, Relaxed); *self.speed.hold() = v; })?; file.sync_all().map_err(|e| trouble(&to, e))?; Ok(sum)
    }
    /// How far, and how fast.
    pub fn at(&self) -> (f32, f64) { (self.written.load(Relaxed) as f32 / self.size.max(1) as f32, *self.speed.hold()) }
    pub fn result(&self) -> Option<Result<u32, String>> { self.done.hold().clone() }
    /// Waits for the end of the copy; what was read, and where it is.
    pub fn wait(&self, stop: &dyn Fn() -> bool, said: &mut dyn FnMut(f32, f64)) -> Result<(u32, PathBuf), String> {
        let mut d = self.done.hold(); loop { if let Some(r) = &*d { return r.clone().map(|s| (s, self.dir.join(IMAGE))); } if stop() { return Err(STOPPED.into()); } let (f, v) = self.at(); said(f, v); d = self.ready.wait_timeout(d, std::time::Duration::from_millis(100)).unwrap().0; }
    }
    /// Stops it if it is going on, and leaves nothing.
    pub fn end(&self) {
        self.halt.store(true, Relaxed); let mut d = self.done.hold(); while d.is_none() { d = self.ready.rest(d); } drop(d); *self.lock.hold() = None; wipe(&self.dir); let mut n = NOW.hold(); if n.as_ref().is_some_and(|n| n.dir == self.dir) { *n = None; }
    }
}
/// The same for whatever is going on: at the end of the installer, however it ends.
pub fn end() { let e = NOW.hold().clone(); if let Some(e) = e { e.end(); } clean_old(); }
