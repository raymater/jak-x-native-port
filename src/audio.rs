//! Runs the disc's sound driver beside the game, on its own core, and plays what it produces.
//! Both follow the same clock and exchange data at fixed times, so a run gives the same result whatever the computer's speed.
use crate::core::iso::Iso;
use crate::core::stop::{env, env_on, guard, raise};
use crate::iop::iop::Iop;
use crate::sys::{enter_thread, hurry, now, sound::{Link, Stereo}};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
pub mod ac3;
pub mod fourier;
pub mod matrix;
enum Item { Module(String, Vec<u8>), Command(u32, u32, Vec<u8>), Time(u64), Vblank, Sync }
type Answer = Result<Vec<(u32, Vec<u8>)>, String>;
const RING: u64 = 1 << 16;
/// Between the worker, which makes the sound, and the thread that feeds the sound card.
struct Ring { data: Box<[AtomicU32]>, made: AtomicU64, taken: AtomicU64, quit: AtomicBool, dry: AtomicU64, volume: AtomicU32, able: AtomicBool, surround: AtomicBool } // able: the output takes Dolby Digital; surround: the player wants it
impl Ring { fn new(able: bool) -> Ring { Ring { data: (0..RING).map(|_| AtomicU32::new(0)).collect(), made: AtomicU64::new(0), taken: AtomicU64::new(0), quit: AtomicBool::new(false), dry: AtomicU64::new(0), volume: AtomicU32::new(1f32.to_bits()), able: AtomicBool::new(able), surround: AtomicBool::new(false) } }
    fn add(&self, s: impl Iterator<Item = [i16; 2]>) { let p = self.made.load(Relaxed); let room = RING - (p - self.taken.load(Acquire)); let mut k = 0; for s in s.take(room as usize) { self.data[((p + k) % RING) as usize].store(s[0] as u16 as u32 | (s[1] as u16 as u32) << 16, Relaxed); k += 1; } self.made.store(p + k, Release); }
}
fn start(name: &'static str, f: impl FnOnce() + Send + 'static) -> Option<JoinHandle<()>> { std::thread::Builder::new().name(name.into()).spawn(move || { enter_thread(name); f(); }).ok() }
/// A sound that is ready made, brought picture by picture like the game's.
pub struct Tape { ring: Arc<Ring>, player: Option<JoinHandle<()>> }
impl Tape {
    pub fn new(volume: f32) -> Tape { let ring = Arc::new(Ring::new(false)); ring.volume.store(volume.to_bits(), Relaxed); let r = ring.clone(); Tape { ring, player: start("speaker", move || { hurry(); speak(&r) }) } }
    /// Sixteen bits, left then right.
    pub fn add(&self, d: &[u8]) { self.ring.add(d.chunks_exact(4).map(|s| [i16::from_le_bytes([s[0], s[1]]), i16::from_le_bytes([s[2], s[3]])])); }
}
impl Drop for Tape { fn drop(&mut self) { self.ring.quit.store(true, Relaxed); if let Some(p) = self.player.take() { let _ = p.join(); } } }
pub struct Audio { post: Option<Sender<Item>>, answers: Receiver<Answer>, worker: Option<JoinHandle<()>>, player: Option<JoinHandle<()>>, ring: Arc<Ring>, waits: i64, asked: u64, device: bool }
impl Audio {
    /// `play`: through the desktop's sound server; `wav`: also into a file, for tests.
    pub fn new(iso: Arc<Iso>, play: bool, wav: Option<String>) -> Audio {
        let ring = Arc::new(Ring::new(!play && env_on("PS2RT_SURROUND")));
        let (post, items) = channel(); let (tell, answers) = channel(); let r = play.then(|| ring.clone());
        let worker = start("sound", move || work(iso, items, tell, r, wav)); let r = ring.clone(); let player = if play { start("speaker", move || { hurry(); speak(&r) }) } else { None };
        Audio { post: Some(post), answers, worker, player, ring, waits: 0, asked: 0, device: play }
    }
    fn send(&self, i: Item) { if let Some(p) = &self.post { let _ = p.send(i); } }
    pub fn module(&self, name: &str, args: &[u8]) { self.send(Item::Module(name.into(), args.into())); }
    pub fn command(&self, sid: u32, fun: u32, data: &[u8]) { self.send(Item::Command(sid, fun, data.into())); }
    /// Main processor clock: the sound follows it exactly.
    pub fn time(&self, cycles: u64) { self.send(Item::Time(cycles / 6144)); } // 294.912 MHz / 48 kHz
    /// At the start of each vertical blank, after time().
    pub fn vblank(&self) { self.send(Item::Vblank); }
    pub fn volume(&self, v: f32) { self.ring.volume.store(v.to_bits(), Relaxed); }
    /// The game's two channels then hold five, folded by its own sound driver.
    pub fn surround(&self, on: bool) { self.ring.surround.store(on, Relaxed); }
    /// Does the sound leave the computer in Dolby Digital, or could it?
    pub fn able(&self) -> bool { self.ring.able.load(Relaxed) }
    /// Waits for the driver and gives what it sent to the game's memory.
    pub fn deliver(&mut self) -> Vec<(u32, Vec<u8>)> {
        let _t = crate::core::spent::on(crate::core::spent::On::Sound); self.send(Item::Sync); self.asked += 1; let from = now(); let a = self.answers.recv(); self.waits += now() - from;
        match a { Ok(Ok(v)) => v, Ok(Err(e)) => raise(format!("sound driver: {e}")), Err(_) => raise("sound driver: stopped".into()) }
    }
    pub fn report(&self) { eprintln!("[sound] the game waited {:.3} ms per picture for the driver", self.waits as f64 / 1e6 / self.asked.max(1) as f64); if self.device { eprintln!("[sound] played {:.1} s, ran dry {} times", self.ring.made.load(Relaxed) as f64 / 48000.0, self.ring.dry.load(Relaxed)); } }
}
impl Drop for Audio { fn drop(&mut self) { self.post = None; if let Some(w) = self.worker.take() { let _ = w.join(); } self.ring.quit.store(true, Relaxed); if let Some(p) = self.player.take() { let _ = p.join(); } } }
fn work(iso: Arc<Iso>, items: Receiver<Item>, tell: Sender<Answer>, ring: Option<Arc<Ring>>, wav: Option<String>) {
    let mut iop = Iop::new(iso); let (mut made, mut out, mut failed) = (0u64, Vec::<i16>::new(), None::<String>); let mut stream = env("PS2RT_AC3").and_then(|f| File::create(f).ok()).map(|f| (f, Dolby::default(), Vec::<[f32; 2]>::new())); let mut file = wav.and_then(|w| File::create(w).ok()); if let Some(f) = &mut file { let _ = f.write_all(&[0; 44]); }
    for i in items { // `out` keeps the sample or two by which the sound processor may finish past the hour
        if failed.is_none() { failed = guard(|| match &i { Item::Module(n, a) => iop.load(n, a), Item::Command(s, f, d) => iop.rpc(*s, *f, d.clone()), Item::Vblank => iop.vblank(), Item::Time(t) if *t > made => iop.run(*t - made, &mut out), _ => {} }).err(); }
        match i {
            Item::Sync => { let r = match &failed { Some(e) => Err(e.clone()), None => Ok(std::mem::take(&mut iop.to_main)) }; if tell.send(r).is_err() { break; } }
            Item::Time(t) if t > made => {
                let n = (t - made) as usize * 2; if out.len() < n { out.resize(n, 0); } made = t; if let Some(f) = &mut file { let _ = f.write_all(&out[..n].iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<u8>>()); }
                if let Some((f, d, rest)) = &mut stream { rest.extend(out[..n].chunks_exact(2).map(|s| [s[0] as f32, s[1] as f32])); while let Some(b) = rest.first_chunk::<BLOCK>() { if let Some(b) = d.push(b) { let _ = f.write_all(&b); } rest.drain(..BLOCK); } }
                if let Some(r) = &ring { r.add(out[..n].chunks_exact(2).map(|s| [s[0], s[1]])); }
                out.drain(..n);
            }
            _ => {}
        }
    }
    if let Some(f) = &mut file { let b = made as u32 * 4; let h = [0x46464952, b + 36, 0x45564157, 0x20746d66, 16, 0x00020001, 48000, 192000, 0x00100004, 0x61746164, b]; let _ = f.seek(SeekFrom::Start(0)).and_then(|_| f.write_all(&h.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())); } iop.report();
}
/// The game's sound at the pace of the sound card. What waits here is heard later: as little as possible, but enough for when the game brings some late.
/// want: samples kept on average; start: how many before the first is taken, or the first after a lack; most: `want` never goes further;
/// least, some: the fewest there were lately, and over how many samples; lows: that of the last seconds; calm: how many to go without a lack before keeping fewer;
/// missed: how many could not be given in this lack;
/// last: the last sample given, volume: that in use.
struct Feed { at: f64, level: f64, want: f64, start: f64, most: f64, gain: f64, full: bool, over: bool, least: u64, some: usize, lows: VecDeque<u64>, calm: u32, missed: f64, last: [f32; 2], volume: f32, trace: bool }
const BLOCK: usize = 256;
const SECOND: usize = 48000;
/// What must remain at the worst moment: 6 ms.
const SAFE: f64 = 288.0;
/// Over so many seconds the worst moment is looked for; and so many without a lack before trying with less again.
const SPAN: usize = 8;
const CALM: u32 = 20;
/// So much more than wanted has gathered, all at once or for a while: the game stood still, or the output was away. Going faster would take too long to catch up.
const FAR: f64 = 7000.0;
const BEHIND: f64 = 1600.0;
/// The game stood still for longer than anyone would keep sound for: nothing to learn from it.
const STILL: f64 = 2400.0;
impl Feed {
    fn new(want: f64, start: f64, most: f64) -> Feed { Feed { at: 0.0, level: want, want, start, most, gain: 0.0, full: false, over: false, least: u64::MAX, some: 0, lows: VecDeque::new(), calm: 0, missed: 0.0, last: [0.0; 2], volume: -1.0, trace: env_on("PS2RT_TRACE_SOUND") } }
    fn stereo() -> Feed { Feed::new(1300.0, 1300.0, 3200.0) }
    fn dolby() -> Feed { Feed::new(2300.0, 2940.0, 4800.0) } // a frame takes 1536 at once, the game brings 800 per picture
    /// Keeps more at once after a lack, or a near one; less, little by little, when there has long been too much.
    fn learn(&mut self, n: usize) {
        self.some += n; if self.some < SECOND { return; } self.some = 0; self.lows.push_back(std::mem::replace(&mut self.least, u64::MAX)); if self.lows.len() > SPAN { self.lows.pop_front(); }
        let low = self.lows.iter().min().copied().unwrap_or(0) as f64; self.calm = self.calm.saturating_sub(1); if low < SAFE / 2.0 { self.want = (self.want + SAFE - low).min(self.most); self.lows.clear(); self.calm = CALM; } else if self.calm == 0 && self.lows.len() == SPAN && low > SAFE { self.want -= ((low - SAFE) / 2.0).min(100.0); }
        if self.trace { eprintln!("[sound] kept {:.0} on average, wanted {:.0}, at least {low:.0} lately", self.level, self.want); }
    }
    fn fill(&mut self, r: &Ring, o: &mut [[f32; 2]]) {
        let have = (r.made.load(Acquire) - r.taken.load(Relaxed)) as f64; if have >= self.start.max(self.want) { self.full = true; if self.missed > 0.0 && self.missed < STILL { self.want = (self.want + self.missed).min(self.most); } self.missed = 0.0; }
        self.level += (have - self.level) * 0.02 * o.len() as f64 / BLOCK as f64; let rate = 1.0 + ((self.level - self.want) * 0.00001).clamp(-0.004, 0.004); // follows the sound card's own clock, too little to be heard
        if self.full && (have > self.want + FAR || self.level > self.want + BEHIND) { self.over = true; } let to = f32::from_bits(r.volume.load(Relaxed)); if self.volume < 0.0 { self.volume = to; } let step = (to - self.volume) / o.len() as f32; let n = o.len();
        for s in o {
            if self.over && self.gain <= 0.0 { self.over = false; let have = r.made.load(Acquire) - r.taken.load(Relaxed); r.taken.fetch_add(have.saturating_sub(self.want as u64), Release); self.level = self.want; }
            let t = r.taken.load(Relaxed); let can = self.full && r.made.load(Acquire) - t > 4; if self.full && !can { self.full = false; r.dry.fetch_add(1, Relaxed); self.least = 0; self.some = SECOND; if self.trace { eprintln!("[sound] ran dry at {:.2}", (now() % 10_000_000_000_000) as f64 / 1e9); } }
            if !can && have < 5.0 && r.dry.load(Relaxed) > 0 { self.missed += 1.0; } self.gain = (self.gain + if can && !self.over { 0.004 } else { -0.004 }).clamp(0.0, 1.0); self.volume += step; let f = self.at as f32; let w: [u32; 4] = std::array::from_fn(|j| r.data[((t + j as u64) % RING) as usize].load(Relaxed));
            for (k, v) in s.iter_mut().enumerate() { let [a, c, d, g] = w.map(|w| (w >> (k * 16)) as i16 as f32); if can { self.last[k] = c + 0.5 * f * (d - a + f * (2.0 * a - 5.0 * c + 4.0 * d - g + f * (3.0 * (c - d) + g - a))); } *v = self.last[k] * self.gain as f32 * self.volume; } // when there is none left, the last one dies away: cut short, it would be heard as a click
            if can { self.at += rate; let n = self.at as u64; self.at -= n as f64; r.taken.store(t + n, Release); }
        }
        if self.full { self.least = self.least.min(r.made.load(Acquire) - r.taken.load(Relaxed)); self.learn(n); }
    }
}
/// From the game's two channels to Dolby Digital frames.
#[derive(Default)]
struct Dolby { matrix: matrix::Decoder, encoder: ac3::Encoder, six: Vec<matrix::Six> }
impl Dolby {
    fn push(&mut self, s: &[[f32; 2]; BLOCK]) -> Option<Vec<u8>> { self.matrix.run(&s.map(|s| s.map(|v| v / 32768.0)), &mut self.six); (self.six.len() >= ac3::SAMPLES).then(|| { let f = self.encoder.frame(&self.six[..ac3::SAMPLES]); self.six.drain(..ac3::SAMPLES); f }) }
}
/// Feeds the output until the game ends: in stereo, or decoded to five channels and sent in Dolby Digital when that is chosen and possible.
fn speak(r: &Ring) {
    let link = Link::open(); let mut refused = None; let over = || r.quit.load(Relaxed);
    let surround = |refused: Option<u32>| { let l = link.as_ref()?; let able = l.able() && refused != Some(l.changes()); r.able.store(able, Relaxed); (able && r.surround.load(Relaxed)).then_some(l) };
    while !over() { match surround(refused) { None => if !stereo(r, || over() || surround(refused).is_some()) { return; }, Some(l) => if !dolby(r, l, || over() || surround(refused).is_none()) { refused = Some(l.changes()); eprintln!("[sound] the output refused Dolby Digital"); } } }
}
/// What the output is given at once in stereo: 2.7 ms.
const PIECE: usize = 128;
/// False: no more sound at all.
fn stereo(r: &Ring, stop: impl Fn() -> bool) -> bool {
    let out = match Stereo::open(PIECE) { Ok(o) => o, Err(e) => { eprintln!("[sound] no sound: {e}"); return false; } }; let (mut feed, mut s) = (Feed::stereo(), [[0f32; 2]; PIECE]);
    while !stop() { feed.fill(r, &mut s); if let Err(e) = out.write(&s.map(|s| s.map(|v| v.clamp(-32768.0, 32767.0) as i16))) { eprintln!("[sound] playback stopped ({e})"); return false; } } true
}
/// False: the output does not take it after all.
fn dolby(r: &Ring, link: &Link, stop: impl Fn() -> bool) -> bool {
    let Some(out) = link.play() else { return false }; eprintln!("[sound] Dolby Digital 5.1"); let (mut feed, mut dolby, mut s) = (Feed::dolby(), Dolby::default(), [[0f32; 2]; BLOCK]);
    while !stop() { feed.fill(r, &mut s); if let Some(f) = dolby.push(&s) && !out.write(&ac3::dressed(&f)) { return stop(); } }
    true
}
