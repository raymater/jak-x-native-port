//! The fine vibrations of a DualSense: over USB its two actuators are the third and fourth channels of its sound card. They play
//! the motors the game asks for, as waves, and under them the low part of the game's own effects: engines, shocks, weapons. The
//! music and the voices, which come in streams, stay out of it. The same effects are heard from the gamepad's own loudspeaker during a race: by cable
//! through its sound card, on a DualShock 4 without a cable in reports of their own.
use super::{sbc, sony};
use crate::sys::sound::OnPad;
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
const RING: usize = 1 << 13;
const LATE: u64 = 1700; // two pictures of sound: the driver works picture by picture
static HEARD: [AtomicU32; RING] = [const { AtomicU32::new(0) }; RING];
static MADE: AtomicU64 = AtomicU64::new(0);
static LISTENERS: AtomicU32 = AtomicU32::new(0);
/// The effects alone are wanted.
pub fn wanted() -> bool { LISTENERS.load(Relaxed) != 0 }
/// One sample of the effects, left and right.
pub fn push(s: [i32; 2]) { let n = MADE.load(Relaxed); let [l, r] = s.map(|v| v.clamp(-32768, 32767) as u16 as u32); HEARD[n as usize % RING].store(l | r << 16, Relaxed); MADE.store(n + 1, Release); }
/// Makes the effects fit for a loudspeaker the size of a coin: nothing below what it can play, and louder, without ever breaking.
#[derive(Default)]
pub struct Voice { low: [f32; 2], gain: f32 }
impl Voice {
    /// `e`: the effects, left and right; `loud`: from 0 to 1.
    pub fn sample(&mut self, e: [f32; 2], loud: f32) -> f32 {
        self.gain += (loud * loud - self.gain) * 0.002; let mut x = (e[0] + e[1]) * 0.5; for l in &mut self.low { *l += (x - *l) * 0.033; x -= *l; } // two steps, at 250 Hz
        x *= 5.0; x / (1.0 + x.abs()) * self.gain
    }
}
/// Makes the two channels of the actuators.
#[derive(Default)]
pub struct Waves { phase: [f32; 2], level: [f32; 2], low: [[f32; 2]; 2] }
impl Waves {
    /// `motors`: small, large, from 0 to 1. The large one is felt on the left first, the small one on the right, as in a DualShock.
    pub fn sample(&mut self, motors: [f32; 2], effects: [f32; 2]) -> [i16; 2] {
        for (l, m) in self.level.iter_mut().zip(motors) { *l += (m - *l) * if m > *l { 0.006 } else { 0.0008 }; } // 4 ms to rise, 25 ms to fall
        for (p, hertz) in self.phase.iter_mut().zip([165.0f32, 58.0]) { *p = (*p + hertz / 48000.0).fract(); }
        let [small, large]: [f32; 2] = std::array::from_fn(|i| (self.phase[i] * std::f32::consts::TAU).sin() * self.level[i]);
        let hand: [f32; 2] = std::array::from_fn(|e| { let l = &mut self.low[e]; l[0] += (effects[e] - l[0]) * 0.028; l[1] += (l[0] - l[1]) * 0.028; let x = l[1] * 7.0 + large * [0.85, 0.6][e] + small * [0.3, 0.5][e]; x / (1.0 + x.abs() * 0.35) }); // effects below 210 Hz
        hand.map(|x| (x * 30000.0).clamp(-32767.0, 32767.0) as i16)
    }
}
/// How the gamepad is reached: the four channels of a DualSense's sound card, the loudspeaker first; the two of a DualShock 4's; or orders by radio.
/// The cards by the name the system gives them.
pub enum Way { Hands(String), Card(String), Radio(Box<dyn FnMut(&[u8]) -> bool + Send>) }
#[derive(Default)]
struct Shared { quit: AtomicBool, playing: AtomicBool, motors: AtomicU32, effects: AtomicBool, loud: AtomicU32 }
pub struct Haptics { s: Arc<Shared>, hands: bool }
impl Haptics {
    pub fn new(mut way: Way) -> Haptics {
        let s = Arc::new(Shared::default()); let t = s.clone(); let hands = matches!(way, Way::Hands(_)); LISTENERS.fetch_add(1, Relaxed);
        let _ = std::thread::Builder::new().name("haptics".into()).spawn(move || { while !t.quit.load(Relaxed) { match &mut way { Way::Hands(c) => play(c, true, &t), Way::Card(c) => play(c, false, &t), Way::Radio(f) => send(f, &t) } t.playing.store(false, Relaxed); std::thread::sleep(Duration::from_secs(2)); } LISTENERS.fetch_sub(1, Relaxed); }); // busy (its loudspeaker is in use): tried again
        Haptics { s, hands }
    }
    pub fn playing(&self) -> bool { self.s.playing.load(Relaxed) }
    /// `motors`: large, small. False: the actuators are not ours.
    pub fn motors(&self, motors: [u16; 2]) -> bool { self.s.motors.store(motors[0] as u32 | (motors[1] as u32) << 16, Relaxed); self.hands && self.playing() }
    /// Whether the actuators are ours.
    pub fn feels(&self) -> bool { self.hands && self.playing() }
    /// Whether the game's effects are felt.
    pub fn effects(&self, on: bool) { self.s.effects.store(on, Relaxed); }
    /// How loud the effects are heard from the gamepad, up to 100. True: they are.
    pub fn loud(&self, v: u32) -> bool { self.s.loud.store(v, Relaxed); v > 0 && self.playing() }
}
impl Drop for Haptics { fn drop(&mut self) { self.s.quit.store(true, Relaxed); } }
/// Follows what the game makes, a little behind it.
#[derive(Default)]
struct Ear { at: u64 }
impl Ear {
    /// To be asked before each block.
    fn follow(&mut self) -> u64 { let made = MADE.load(Acquire); if self.at > made || made - self.at > LATE * 2 { self.at = made.saturating_sub(LATE); } made }
    fn next(&mut self, made: u64) -> [f32; 2] { if self.at >= made { return [0.0; 2]; } self.at += 1; let v = HEARD[(self.at - 1) as usize % RING].load(Relaxed); [v as i16, (v >> 16) as i16].map(|v| v as f32 / 32768.0) }
}
fn play(card: &str, hands: bool, s: &Shared) {
    const BLOCK: usize = 240; let n = if hands { 4 } else { 2 }; let Some(p) = OnPad::open(card, n) else { return }; let (mut w, mut voice, mut ear, mut out, mut gain) = (Waves::default(), Voice::default(), Ear::default(), vec![0i16; BLOCK * n], 0f32); s.playing.store(true, Relaxed);
    while !s.quit.load(Relaxed) {
        let made = ear.follow(); let m = s.motors.load(Relaxed); let motors = [(m >> 16) as f32 / 65535.0, (m & 0xffff) as f32 / 65535.0]; let on = if s.effects.load(Relaxed) { 1.0 } else { 0.0 }; let loud = s.loud.load(Relaxed) as f32 / 100.0;
        for o in out.chunks_exact_mut(n) { let e = ear.next(made); gain += (on - gain) * 0.002; o[..2].fill((voice.sample(e, loud) * 32767.0) as i16); if hands { o[2..].copy_from_slice(&w.sample(motors, e.map(|v| v * gain))); } }
        if !p.write(&out) { break; } // unplugged
    }
}
/// By radio: two frames of sound in each report, every 8 ms, and none while there is nothing to hear.
fn send(f: &mut dyn FnMut(&[u8]) -> bool, s: &Shared) {
    const EACH: Duration = Duration::from_millis(8); let (mut coder, mut voice, mut ear, mut out, mut count, mut calm) = (sbc::Coder::new(), Voice::default(), Ear::default(), [0f32; sbc::SAMPLES * 2], 0u16, u32::MAX); let mut next = Instant::now(); s.playing.store(true, Relaxed);
    while !s.quit.load(Relaxed) {
        next += EACH; let now = Instant::now(); if next > now { std::thread::sleep(next - now); } else if now - next > EACH * 6 { next = now; } let made = ear.follow(); let loud = s.loud.load(Relaxed) as f32 / 100.0;
        for o in out.chunks_exact_mut(2) { let [a, b, c]: [f32; 3] = std::array::from_fn(|_| voice.sample(ear.next(made), loud)); *o.first_mut().unwrap() = a * 0.75 + b * 0.25; o[1] = b * 0.25 + c * 0.75; } // three samples of 48 kHz make two of 32
        calm = if out.iter().any(|v| v.abs() > 0.0005) { 0 } else { calm.saturating_add(1) }; if calm > 60 { continue; } // half a second of silence first: cut short, it would click
        let (a, b) = out.split_at(sbc::SAMPLES); let sound = [coder.frame(a), coder.frame(b)]; if !f(&sony::sound(count, sound.as_flattened())) { break; } count = count.wrapping_add(2);
    }
}
