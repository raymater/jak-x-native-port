//! What is seen while the game is being installed: Jak's car, he at the wheel and Daxter on the wing, turning on itself in a loop over the
//! artwork. The pictures come from the game itself, run by this engine: its own models as they move in a race, drawn alone from all around.
//! They are kept in the installer as a small video, decoded by the processor as it plays, on a thread of its own: nothing is needed from the
//! system. The upper half of each picture is the car on black; the lower half, how much it hides of what is behind it.
use super::h264::{Decoder, Picture, units};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::time::{Duration, Instant};
/// The old computers get smaller pictures; there too, sixty a second.
const VIDEO: &[u8] = if crate::settings::OLD { include_bytes!("ride/small.264") } else { include_bytes!("ride/ride.264") };
const EACH: Duration = Duration::from_nanos(16_683_333);
/// So many are decoded ahead.
const AHEAD: usize = 4;
/// How long it takes to replace the artwork at first, in pictures.
const RISE: u32 = 40;
/// What was really shown, for a trial with `PS2RT_TEST_RATE`: when it began and when the last one came, how many, and how many came late.
struct Rate { first: Instant, last: Instant, shown: u32, late: u32, worst: Duration }
/// due: when the next one is to be shown; seen: how many were.
pub struct Ride { rate: Option<Rate>, ready: Receiver<Picture>, back: Sender<Picture>, now: Option<Picture>, due: Instant, seen: u32 }
fn play(to: SyncSender<Picture>, back: Receiver<Picture>) -> Option<()> {
    let all = units(VIDEO); let mut d = Decoder::new(); loop { for u in &all { match d.take(u) { Ok(Some(p)) => { let mut o = back.try_recv().unwrap_or_default(); for (o, p) in o.iter_mut().zip(p) { o.clone_from(p); } to.send(o).ok()?; } Ok(None) => {} Err(e) => { eprintln!("[installer] the animation stops: {e}"); return None; } } } }
}
/// A place between two points: the first, and how far from it, out of 256.
fn between(n: usize, first: f32, step: f32, most: usize) -> Vec<(usize, i32)> { (0..n).map(|i| { let v = (first + i as f32 * step).clamp(0.0, most as f32 - 1.0); let i = (v as usize).min(most - 2); (i, ((v - i as f32) * 256.0 + 0.5) as i32) }).collect() }
impl Ride {
    pub fn new() -> Option<Ride> { let (to, ready) = sync_channel(AHEAD); let (back, spare) = channel(); std::thread::Builder::new().name("ride".into()).spawn(move || { crate::sys::enter_thread("ride"); play(to, spare); }).ok()?; let now = Instant::now(); Some(Ride { rate: std::env::var_os("PS2RT_TEST_RATE").map(|_| Rate { first: now, last: now, shown: 0, late: 0, worst: Duration::ZERO }), ready, back, now: None, due: Instant::now(), seen: 0 }) }
    pub fn seen(&self) -> u32 { self.seen }
    /// How long until there is something to do.
    pub fn rest(&self) -> Duration { self.due.saturating_duration_since(Instant::now()).min(Duration::from_millis(16)) }
    /// Moves on with the time. Is there a new one? A computer that is too slow, or too busy, shows them more slowly; none is left out unless the window alone is late.
    pub fn step(&mut self) -> bool {
        let (now, mut new) = (Instant::now(), false); while self.due <= now { let Ok(p) = self.ready.try_recv() else { self.due = now + EACH / 8; break }; if let Some(o) = self.now.replace(p) { let _ = self.back.send(o); } self.due += EACH; if self.seen == 0 { self.due = now + EACH; } self.seen = self.seen.saturating_add(1); new = true; }
        if new && let Some(r) = &mut self.rate { if r.shown == 0 { r.first = now; } else { let gap = now - r.last; r.worst = r.worst.max(gap); if gap > EACH * 3 / 2 { r.late += 1; } } r.shown += 1; r.last = now; if r.shown % 300 == 0 { let t = (r.last - r.first).as_secs_f32(); eprintln!("[installer] the animation: {} pictures shown of {}, {:.2} a second, {} late, the worst {:.1} ms", r.shown, self.seen, (r.shown - 1) as f32 / t, r.late, r.worst.as_secs_f32() * 1000.0); } } new
    }
    /// Over the artwork `art`, in a picture `w` points wide: `wide` points across, its upper left corner at `x`, `y`. The artwork is seen all around it.
    pub fn paint(&self, art: &[u32], to: &mut [u32], w: usize, x: usize, y: usize, wide: usize) {
        let Some([l, u, v]) = &self.now else { return }; let tall = l.h / 2; if wide < 8 || w == 0 { return; } let k = l.w as f32 / wide as f32; let high = (tall as f32 / k) as usize; let rows = (to.len().min(art.len()) / w).saturating_sub(y).min(high); let across = wide.min(w.saturating_sub(x));
        let first = 0.5 * k - 0.5; let (lx, ly) = (between(wide, first, k, l.w), between(high, first, k, tall)); let (cx, cy) = (between(wide, first / 2.0, k / 2.0, u.w), between(high, first / 2.0 - 0.25, k / 2.0, u.h / 2)); let t = (self.seen.min(RISE) * 256 / RISE) as i32; let mut line = [vec![0i32; l.w], vec![0i32; l.w], vec![0i32; u.w], vec![0i32; u.w]];
        for j in 0..rows {
            let (yy, yc) = (ly[j], cy[j]); for (line, (p, (r, f), under)) in line.iter_mut().zip([(l, yy, 0), (l, yy, tall), (u, yc, 0), (v, yc, 0)]) { let (a, b) = (p.row(under + r), p.row(under + r + 1)); for ((o, a), b) in line.iter_mut().zip(a).zip(b) { *o = *a as i32 * (256 - f) + *b as i32 * f; } }
            let of = |line: &[i32], (i, f): (usize, i32)| line[i] * (256 - f) + line[i + 1] * f; let [l, a, u, v] = &line; let from = (y + j) * w + x; let art = &art[from..][..across];
            for (i, (o, art)) in to[from..][..across].iter_mut().zip(art).enumerate() {
                let a = (((of(a, lx[i]) >> 8) - 20 * 256) * 304 >> 16).clamp(0, 255); if a == 0 { *o = *art; continue; } let a = (a + (a >> 7)) * t >> 8; // how much of the artwork it hides
                let (y, u, v) = ((of(l, lx[i]) >> 8) - 16 * 256, (of(u, cx[i]) >> 8) - 128 * 256, (of(v, cx[i]) >> 8) - 128 * 256); let y = y * 298 + 32768; let c = [(y + 459 * v) >> 16, (y - 55 * u - 136 * v) >> 16, (y + 541 * u) >> 16].map(|c| c.clamp(0, 255)); // BT.709, as in the video
                let art = *art as i32; let m = |k: usize, s: i32| ((c[k] * t + (art >> s & 255) * (256 - a)) >> 8).min(255) << s; *o = (m(0, 16) | m(1, 8) | m(2, 0)) as u32;
            }
        }
    }
}
