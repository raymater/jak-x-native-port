//! A few threads that stay ready to share a piece of work, for calculations of a few milliseconds that must not wait.
use crate::core::locks::Hold;
use crate::sys::{Mark, now, wait_while, wake};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*, fence};
use std::sync::{Mutex, OnceLock};
use std::cell::UnsafeCell;
/// How many help, besides the one that asks, and how long they stay awake for more (nanoseconds). Measured in races: a few more than
/// there is room for do better than too few, for each has its turn; but nobody may wait awake where there is no room for it.
fn size(processors: usize) -> (usize, i64) { match processors { 0..=2 => (1, 0), 3..=8 => (4, 0), 9..=12 => (5, 60_000), _ => (7, 60_000) } }
/// The portable mode: nobody waits awake, so that processors rest, and stay cool, between two pieces of work; and there is so little to share that waking up helpers would cost more.
pub fn gentle(on: bool) { GENTLE.store(on, Relaxed); }
static GENTLE: AtomicBool = AtomicBool::new(false);
/// Is there room for pictures in between? With two processors they would hold back the game itself.
pub fn room() -> bool { static ROOM: OnceLock<bool> = OnceLock::new(); *ROOM.get_or_init(|| std::thread::available_parallelism().map_or(4, |n| n.get()) > 2) }
type Task = *const (dyn Fn() + Sync);
/// gate: how many are inside, whether one may still come in, and the turn, which tells one task from the next.
const INSIDE: u32 = 0xff;
const OPEN: u32 = 0x100;
const TURN: u32 = 9;
struct Crew { gate: AtomicU32, asleep: AtomicU32, task: UnsafeCell<Option<Task>>, left: Mark, broken: AtomicBool, asking: Mutex<()>, patience: i64 }
unsafe impl Send for Crew {}
unsafe impl Sync for Crew {} // the task only changes while the gate is closed and nobody is inside
/// Someone is at work; even if it fails, it leaves.
struct Inside<'a>(&'a Crew);
impl Drop for Inside<'_> { fn drop(&mut self) { let c = self.0; if std::thread::panicking() { c.broken.store(true, Relaxed); } if (c.gate.fetch_sub(1, AcqRel) - 1) & (INSIDE | OPEN) == 0 { c.left.set(c.left.get() + 1); } } } // the last one out, once the gate is closed
impl Crew {
    fn get() -> &'static Crew {
        static CREW: OnceLock<&'static Crew> = OnceLock::new();
        CREW.get_or_init(|| {
            let (n, patience) = size(std::thread::available_parallelism().map_or(4, |n| n.get())); let n = crate::core::stop::env_number("PS2RT_HELPERS").map_or(n, |n| (n as usize).min(63));
            Crew::new(n, patience)
        })
    }
    fn new(n: usize, patience: i64) -> &'static Crew {
        let c: &'static Crew = Box::leak(Box::new(Crew { gate: AtomicU32::new(0), asleep: AtomicU32::new(0), task: UnsafeCell::new(None), left: Mark::default(), broken: AtomicBool::new(false), asking: Mutex::new(()), patience })); for _ in 0..n { let _ = std::thread::Builder::new().name("helper".into()).spawn(move || { crate::sys::enter_thread("helper"); c.serve() }); } c
    }
    fn serve(&self) {
        let mut seen = 0;
        loop {
            let mut until = 0; let patience = if GENTLE.load(Relaxed) { 0 } else { self.patience };
            loop {
                let g = self.gate.load(Acquire); if g & OPEN != 0 && g >> TURN != seen { if self.gate.compare_exchange_weak(g, g + 1, AcqRel, Relaxed).is_ok() { seen = g >> TURN; break; } continue; }
                if until == 0 { until = now() + patience; } if patience > 0 && now() < until { for _ in 0..16 { std::hint::spin_loop(); } continue; }
                self.asleep.fetch_add(1, SeqCst); fence(SeqCst); let g = self.gate.load(SeqCst); if g & OPEN == 0 || g >> TURN == seen { wait_while(self.gate.as_ptr(), g); } self.asleep.fetch_sub(1, SeqCst);
            }
            let _here = Inside(self); if let Some(t) = unsafe { *self.task.get() } { unsafe { (*t)() }; }
        }
    }
    /// Has the helpers run this too. Those who wake up too late are not waited for.
    fn help(&self, work: &(dyn Fn() + Sync)) {
        let _alone = self.asking.hold(); unsafe { *self.task.get() = Some(std::mem::transmute::<*const (dyn Fn() + Sync + '_), Task>(work)); }
        let g = self.gate.load(Relaxed); let turn = (g >> TURN).wrapping_add(1) & (u32::MAX >> TURN); let left = self.left.get(); self.gate.store(turn << TURN | OPEN, SeqCst); fence(SeqCst); if self.asleep.load(SeqCst) > 0 { wake(self.gate.as_ptr()); }
        struct Done<'a>(&'a Crew, u64); impl Drop for Done<'_> { fn drop(&mut self) { let c = self.0; if c.gate.fetch_and(!OPEN, AcqRel) & INSIDE != 0 { c.left.wait(self.1); } } }
        { let _done = Done(self, left); work(); } if self.broken.swap(false, Relaxed) { panic!("a helper failed"); }
    }
}
/// Does the work of all these pieces with several threads, each taking the next piece when it is done with one.
pub fn share<T: Send>(pieces: impl Iterator<Item = T> + Send, work: impl Fn(T) + Sync) {
    if pieces.size_hint().1.is_some_and(|n| n < 2) || GENTLE.load(Relaxed) { return pieces.for_each(work); }
    let pieces = Mutex::new(pieces); Crew::get().help(&|| loop { let Some(p) = pieces.hold().next() else { return }; work(p); });
}
/// Copies to memory that may be the graphics processor's. A long copy is shared: one thread alone waits for the memory most of the time.
/// # Safety
/// `to` has room for `from`, and nobody else uses it.
pub unsafe fn copy<T: Copy + Sync>(from: &[T], to: *mut u8) {
    const PART: usize = 256 << 10; struct To(*mut u8); unsafe impl Sync for To {} let to = &To(to); let n = (PART / size_of::<T>().max(1)).max(1);
    share(from.chunks(n).enumerate(), |(i, p)| unsafe { std::ptr::copy_nonoverlapping(p.as_ptr().cast::<u8>(), to.0.add(i * n * size_of::<T>()), size_of_val(p)) });
}
/// Two works that have nothing to do with one another, at the same time. Each may share its own with the crew: the second is for a
/// thread of its own, and if that one is late, whoever asks does both.
pub fn both(a: impl FnOnce() + Send, b: impl FnOnce() + Send) {
    if GENTLE.load(Relaxed) { b(); return a(); }
    static SECOND: OnceLock<&'static Crew> = OnceLock::new(); let works: [Box<dyn FnOnce() + Send + '_>; 2] = [Box::new(a), Box::new(b)]; let works = Mutex::new(works.into_iter());
    SECOND.get_or_init(|| Crew::new(1, 0)).help(&|| loop { let Some(w) = works.hold().next() else { return }; w(); });
}
