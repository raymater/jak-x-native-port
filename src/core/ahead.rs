//! Reads the disc image ahead of the game, in threads of its own, in the way that suits the drive: the game's own thread then finds
//! everything in the system's memory of files (its page cache, which gives the room back whenever another program needs it).
//! From a USB stick or a memory card nothing is left to chance: one reader, requests no longer than the drive can answer in a moment,
//! what the game loads kept in memory of our own, everything else fetched in quiet moments, and a drive that stutters asked again.
//! What the game loads lies in one piece at the head of the disc; sounds, music and films come after, and are read as they go.
use crate::core::locks::{Hold, Rest};
use super::storage::Storage;
use std::{collections::VecDeque, fs::File, ops::Range, path::PathBuf, sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering::{Acquire, Relaxed, Release}}}, thread::JoinHandle, time::{Duration, Instant}};
/// What is kept count of.
pub const BLOCK: usize = 1 << 20;
fn byte(b: usize) -> u64 { b as u64 * BLOCK as u64 }
fn block(at: u64) -> usize { (at / BLOCK as u64) as usize }
fn blocks(end: u64) -> usize { end.div_ceil(BLOCK as u64) as usize }
const NOT: u8 = 0; const COMING: u8 = 1; const THERE: u8 = 2;
/// How a drive is best read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    /// Requests under way at the same time.
    pub threads: usize,
    /// Blocks per request.
    pub run: usize,
    /// Blocks read beyond the place a sound or a film has reached.
    pub lead: usize,
    /// Whether whole streams are fetched as soon as they are touched: jumping between them is what costs.
    pub whole: bool,
    /// A drive that can be pulled out, tires when pressed, and whose speed is not to be trusted.
    pub frail: bool,
}
impl Way {
    pub fn of(s: Storage) -> Way {
        match s {
            Storage::Nvme => Way { threads: 8, run: 1, lead: 4, whole: false, frail: false }, // its queues want to be full
            Storage::Sata | Storage::Ssd => Way { threads: 2, run: 4, lead: 8, whole: false, frail: false }, // one request on the wire, the next one ready
            Storage::Hard | Storage::Unknown => Way { threads: 1, run: 4, lead: 16, whole: true, frail: false }, // one arm: one thing at a time, in the order of the disc
            Storage::Usb | Storage::Card => Way { threads: 1, run: 4, lead: 16, whole: true, frail: true }, // a single queue, whatever the drive says: several at once only make it jump about
        }
    }
}
#[derive(Default)]
struct Desk { urgent: VecDeque<usize>, soon: VecDeque<usize>, plan: VecDeque<Range<usize>>, room: usize, streams: Vec<Range<usize>>, stop: bool }
/// What the game loads, in memory of our own: the system cannot take it back and ask the drive for it again in the middle of a race.
struct Own(*mut u8, usize);
unsafe impl Send for Own {}
unsafe impl Sync for Own {}
impl Drop for Own { fn drop(&mut self) { drop(unsafe { Vec::from_raw_parts(self.0, 0, self.1) }); } }
/// How long a request may take, how long a drive that no longer answers is asked again, and the speed under which it is spared.
const MOMENT: f32 = 0.12; const INSIST: Duration = Duration::from_secs(20); const BRISK: u32 = 200;
struct Shared { file: Mutex<Arc<File>>, path: Option<PathBuf>, own: Option<Own>, speed: AtomicU32, best: AtomicU32, lost: AtomicBool, size: u64, have: Vec<AtomicU8>, desk: Mutex<Desk>, wake: Condvar, came: Condvar, way: Way, waited: AtomicU64, waits: AtomicU64, bytes: AtomicU64, first: usize, spare: bool, left: AtomicU64, since: Instant, slow: Option<Vec<f64>>, arm: Mutex<u64> }
pub struct Ahead { x: Arc<Shared>, threads: Vec<JoinHandle<()>>, from: Storage }
impl Shared {
    fn is(&self, b: usize, v: u8) -> bool { self.have[b].load(Acquire) == v }
    /// Blocks in one request: from a slow drive few, so that what the game asks for never waits long behind another.
    fn run(&self) -> usize { let s = self.speed.load(Relaxed); if self.way.frail && s > 0 { ((s as f32 * MOMENT) as usize).clamp(1, self.way.run) } else { self.way.run } }
    /// The next request, the most pressing first: a first block and how many. It never goes over the end of what is kept: it is read to one place.
    fn next(&self, d: &mut Desk) -> Option<Range<usize>> {
        let run = self.run(); let grab = |b: usize, end: usize| { let end = if self.own.is_some() && b < self.first { end.min(self.first) } else { end }.min(b + run).min(self.have.len()); let mut n = b; while n < end && self.is(n, NOT) { self.have[n].store(COMING, Relaxed); n += 1; } b..n };
        while let Some(b) = d.urgent.pop_front() { if self.is(b, NOT) { return Some(grab(b, usize::MAX)); } }
        while let Some(b) = d.soon.pop_front() { if self.is(b, NOT) { return Some(grab(b, usize::MAX)); } }
        while let Some(p) = d.plan.front_mut() { while p.start < p.end && !self.is(p.start, NOT) { p.start += 1; } if p.start == p.end { d.plan.pop_front(); continue; } let r = grab(p.start, p.end); p.start = r.end; return Some(r); }
        None
    }
    /// Reads a part, and asks again if the drive stutters: a stick that is reset, or put back, is found again by its name.
    fn get(&self, b: &mut [u8], at: u64) {
        let from = Instant::now(); let mut told = false;
        loop {
            let f = self.file.hold().clone(); let Err(e) = crate::sys::read_at(&f, b, at) else { if told { eprintln!("[disc] the drive answers again after {} ms", from.elapsed().as_millis()); } return };
            if !self.way.frail { return; } if !told { eprintln!("[disc] the drive does not answer: {e}"); told = true; } if from.elapsed() > INSIST || self.desk.hold().stop { self.lost.store(true, Release); return; }
            std::thread::sleep(Duration::from_millis(200)); if let Some(Ok(f)) = self.path.as_ref().map(File::open) { *self.file.hold() = Arc::new(f); }
        }
    }
    /// What the drive really gives, in megabytes per second, from what it has just given.
    fn learn(&self, n: usize, took: Duration) {
        if n < BLOCK { return; } let now = (n as f64 / 1e6 / took.as_secs_f64().max(1e-6)).clamp(1.0, 20000.0); let old = self.speed.load(Relaxed) as f64; let new = if old == 0.0 { now } else { old * 0.7 + now * 0.3 }; self.speed.store(new.round().max(1.0) as u32, Relaxed);
        let best = self.best.load(Relaxed); if new as u32 > best { self.best.store(new as u32, Relaxed); } else if (new as u32) < best / 4 && self.way.frail && new < 40.0 { eprintln!("[disc] the drive has fallen from {best} to {new:.0} MB/s: shorter requests from now on"); self.best.store(new as u32 * 2, Relaxed); }
    }
    fn serve(&self) {
        let mut b = vec![0u8; BLOCK * self.way.run];
        loop {
            let (r, quiet) = { let mut d = self.desk.hold(); loop { if d.stop { return; } let quiet = d.urgent.is_empty() && d.soon.is_empty(); if let Some(r) = self.next(&mut d) { break (r, quiet); } d = self.wake.rest(d); } };
            let at = byte(r.start); let n = (byte(r.end).min(self.size) - at) as usize; let begun = Instant::now(); if let Some([jump, speed, more @ ..]) = self.slow.as_deref() { let mut arm = self.arm.hold(); let speed = if let [after, then, ..] = more && self.bytes.load(Relaxed) as f64 > after * 1e6 { then } else { speed }; let t = if *arm == at { 0.0 } else { *jump } + n as f64 / speed / 1000.0; std::thread::sleep(Duration::from_secs_f64(t / 1000.0)); *arm = at + n as u64; }
            let own = self.own.as_ref().filter(|o| at + n as u64 <= o.1 as u64).map(|o| unsafe { std::slice::from_raw_parts_mut(o.0.add(at as usize), n) }); let mine = own.is_some(); self.get(own.unwrap_or(&mut b[..n]), at); let took = begun.elapsed(); self.learn(n, took); if mine && self.spare { let f = self.file.hold().clone(); crate::sys::forget(&f, at, n); } self.bytes.fetch_add(n as u64, Relaxed); // an unreadable place shows when the game itself reads it
            let loaded = r.start.min(self.first).abs_diff(r.end.min(self.first)) as u64; if loaded > 0 && self.left.fetch_sub(loaded, Relaxed) == loaded { eprintln!("[disc] all that the game loads is in memory after {} ms", self.since.elapsed().as_millis()); }
            for i in r { self.have[i].store(THERE, Release); } drop(self.desk.hold()); self.came.notify_all();
            if quiet && self.way.frail && self.speed.load(Relaxed) < BRISK && self.left.load(Relaxed) == 0 { let d = self.desk.hold(); if !d.stop && d.urgent.is_empty() && d.soon.is_empty() { let _ = self.wake.wait_timeout(d, took.min(Duration::from_millis(500))); } } // the rest can wait: the drive breathes half of the time, and stays cool
        }
    }
}
impl Ahead {
    /// `first`: the end of what the game loads whole; `streams`: the files beyond that it reads bit by bit; `room`: how much memory may be filled with them.
    pub fn new(path: PathBuf, file: File, size: u64, from: Storage, first: u64, streams: &[Range<u64>], room: u64) -> Ahead {
        let way = Way::of(from); let reach = |r: &Range<u64>| block(r.start)..blocks(r.end); let first = blocks(first).min(blocks(size)); let room = block(room).saturating_sub(first); let mut desk = Desk { room, ..Default::default() }; desk.plan.push_back(0..first);
        if way.frail { for s in streams.iter().map(reach) { if s.len() <= desk.room { desk.room -= s.len(); desk.plan.push_back(s); } } desk.plan.make_contiguous().sort_by_key(|s| s.start); } // all there is room for, without waiting to be asked
        else if way.whole { desk.streams = streams.iter().map(reach).collect(); }
        let slow = crate::core::stop::env("PS2RT_SLOW_DRIVE").map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<f64>>()).filter(|v| v.len() >= 2); // to try the ways without the drives: milliseconds to go elsewhere, megabytes per second; then, if wanted, after how many megabytes it falls, and to what
        let own = (way.frail && size_of::<usize>() == 8).then(|| { let mut v = Vec::<u8>::new(); let n = first * BLOCK; v.try_reserve_exact(n).ok()?; let mut v = std::mem::ManuallyDrop::new(v); Some(Own(v.as_mut_ptr(), v.capacity().min(n))) }).flatten(); let spare = crate::sys::free_memory() < 4 << 30;
        let x = Arc::new(Shared { file: Mutex::new(Arc::new(file)), path: Some(path), own, speed: AtomicU32::new(0), best: AtomicU32::new(0), lost: AtomicBool::new(false), spare, size, have: (0..blocks(size)).map(|_| AtomicU8::new(NOT)).collect(), desk: Mutex::new(desk), wake: Condvar::new(), came: Condvar::new(), way, waited: AtomicU64::new(0), waits: AtomicU64::new(0), bytes: AtomicU64::new(0), first, left: AtomicU64::new(first as u64), since: Instant::now(), slow, arm: Mutex::new(0) });
        let threads = (0..way.threads).filter_map(|_| { let x = x.clone(); std::thread::Builder::new().name("disc".into()).spawn(move || x.serve()).ok() }).collect(); Ahead { x, threads, from }
    }
    /// This part of the image, if it is one we keep; `need` must have been called for it.
    pub fn kept(&self, at: u64, n: usize) -> Option<&[u8]> { let o = self.x.own.as_ref()?; (n > 0 && at + n as u64 <= o.1 as u64 && self.x.have[block(at)..blocks(at + n as u64)].iter().all(|b| b.load(Acquire) == THERE)).then(|| unsafe { std::slice::from_raw_parts(o.0.add(at as usize), n) }) }
    /// Comes back when this part of the image is in memory.
    pub fn need(&self, at: u64, n: usize) {
        if n == 0 || self.threads.is_empty() { return; } let x = &*self.x; let r = block(at)..blocks(at + n as u64).min(x.have.len());
        if !r.clone().all(|b| x.is(b, THERE)) {
            let t = Instant::now(); let mut d = x.desk.hold(); for b in r.clone() { if x.is(b, NOT) { d.urgent.push_back(b); } } x.wake.notify_all();
            while !r.clone().all(|b| x.is(b, THERE)) { d = x.came.rest(d); } drop(d); x.waited.fetch_add(t.elapsed().as_micros() as u64, Relaxed); x.waits.fetch_add(1, Relaxed);
        }
        if x.lost.load(Acquire) { crate::stop!("the drive that holds the game no longer answers: was it pulled out?"); }
        if r.end <= x.first { return; } let next = r.end..(r.end + x.way.lead).min(x.have.len()); if next.clone().all(|b| !x.is(b, NOT)) { return; }
        let mut d = x.desk.hold(); for b in next { if x.is(b, NOT) && !d.soon.contains(&b) { d.soon.push_back(b); } }
        if let Some(i) = d.streams.iter().position(|s| s.contains(&r.start) && s.len() <= d.room) { let s = d.streams.swap_remove(i); d.room -= s.len(); d.plan.push_back(s); d.plan.make_contiguous().sort_by_key(|s| s.start); } // the whole of it, in the order of the disc
        drop(d); x.wake.notify_all();
    }
}
impl Drop for Ahead {
    fn drop(&mut self) {
        self.x.desk.hold().stop = true; self.x.wake.notify_all(); for t in self.threads.drain(..) { let _ = t.join(); }
        eprintln!("[disc] {}: {} MB read ahead, the game waited {} times, {:.1} ms in all{}", self.from.name(), self.x.bytes.load(Relaxed) >> 20, self.x.waits.load(Relaxed), self.x.waited.load(Relaxed) as f64 / 1000.0, if self.x.way.frail { format!(", {} MB/s", self.x.speed.load(Relaxed)) } else { String::new() });
    }
}
