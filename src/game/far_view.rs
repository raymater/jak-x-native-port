//! The game draws simplified models from a few dozen metres on, then nothing at all: a car is reduced to its simplest form beyond
//! 40 m and disappears at 200 m. A console had to; here all of it is kept much further. Only the choice of the model to draw is
//! touched: the distance compared with an object's limits is divided, and nothing else reads that quotient. The factors are the largest that
//! leave the game its 60 pictures a second.
use crate::core::stop::{env_number, env_on};
use crate::core::memory::Memory;
use crate::ee::kernel::Kernel;
/// In the function that prepares the drawing of an object: a check meant for the developers, never used on a disc...
const SPARE: u32 = 0xa82d30;
const SPARE_WAS: [u32; 9] = [0x8ee3012b, 0x52e30003, 0x00601825, 0x8ee314bb, 0x9c63000c, 0x12e30003, 0x02e01825, 0x4480f000, 0x4403f000];
/// ...and the three comparisons of the distance (f30) with the limits (f0).
const COMPARE: [u32; 3] = [0xa82d88, 0xa82ddc, 0xa82e04];
const COMPARE_WAS: u32 = 0x461e0034;
/// Buildings, plants and other scenery: two loops read, for each model, its limits and the inverse of the intervals between them. A few
/// instructions more are needed there; they lie in memory that belongs to the console's kernel, which this program replaces.
struct Loop { at: u32, was: &'static [u32], now: &'static [u32], load: [u32; 2], back: u32, code: u32 }
/// The limits go to vf14 and their inverses to vf15 in both loops. `at` receives a jump, `now` is what replaces the words found there.
const LOOPS: [Loop; 2] = [
    Loop { at: 0x8db614, was: &[0xd96f002c, 0, 0x8dad0000, 0x318c0021, 0xd96e001c], now: &[0x0803c000, 0, 0x8dad0000, 0x318c0021, 0], load: [0xd96e001c, 0xd96f002c], back: 0x8db61c, code: 0xf0000 },
    Loop { at: 0x8ff35c, was: &[0x48b27000, 0x7380e588, 0x48b17800], now: &[0x0803c010, 0x7380e588, 0], load: [0x48b27000, 0x48b17800], back: 0x8ff364, code: 0xf0040 },
];
/// Other places where the distance itself is read. The two words at `at` are replaced by a jump: the first, `reg` divided, then the second.
struct Reading { at: u32, was: [u32; 2], divide_last: bool, reg: u32, spare: u32, code: u32 }
/// The last model of an object fades out before its limit; reflections on bodywork and glass die out from 24 m on; moving textures stop at 50 m.
const OBJECTS: [Reading; 3] = [
    Reading { at: 0x89c93c, was: [0xc4810000, 0x46010001], divide_last: false, reg: 1, spare: 2, code: 0xf0080 },
    Reading { at: 0x89c37c, was: [0xc4820000, 0x46020842], divide_last: false, reg: 2, spare: 3, code: 0xf00a0 },
    Reading { at: 0x89c200, was: [0xc4800000, 0xc4610000], divide_last: false, reg: 0, spare: 1, code: 0xf00c0 },
];
/// Shadows are given up 100 m away.
const SHADOWS: Reading = Reading { at: 0x89e0f4, was: [0xc4e00040, 0x44880800], divide_last: true, reg: 1, spare: 2, code: 0xf00e0 };
/// Smoke, fire, spray: thinned out with the distance, and some never started beyond 100 m.
const EFFECTS: Reading = Reading { at: 0x905ccc, was: [0x4482f000, 0x24030001], divide_last: false, reg: 30, spare: 0, code: 0xf0100 };
/// light: the portable mode, where less is kept, and less far; asked: what it is to be.
pub struct FarView { times: f32, scenery: f32, shadows: f32, effects: f32, from: u64, light: bool, asked: bool }
impl Default for FarView { fn default() -> Self { Self::new(false) } }
impl FarView {
    pub fn new(light: bool) -> Self {
        let set = |name, usual| if crate::settings::OLD || env_on("PS2RT_NEAR_MODELS") { 1.0 } else { crate::core::stop::env(name).and_then(|v| v.parse::<f32>().ok()).unwrap_or(usual) };
        FarView { times: set("PS2RT_FAR", if light { 2.0 } else { 8.0 }), scenery: set("PS2RT_FAR_SCENERY", if light { 2.0 } else { 8.0 }), shadows: set("PS2RT_FAR_SHADOWS", if light { 1.5 } else { 4.0 }), effects: set("PS2RT_FAR_EFFECTS", if light { 1.5 } else { 4.0 }), from: env_number("PS2RT_FAR_FROM").unwrap_or(0) * 1_000_000, light, asked: light }
    }
    pub fn light(&mut self, on: bool) { self.asked = on; }
    pub fn vblank(&mut self, k: &mut Kernel) {
        if self.asked != self.light { self.undo(k); *self = FarView::new(self.asked); }
        if k.ee.time() < self.from { return; }
        let mut done = false; if self.times != 1.0 { self.objects(k); for r in &OBJECTS { done |= nearer(&mut k.ee.mem, r, self.times); } }
        if self.scenery != 1.0 { for l in &LOOPS { self.scenery(k, l); } }
        if self.shadows != 1.0 { done |= nearer(&mut k.ee.mem, &SHADOWS, self.shadows); }
        if self.effects != 1.0 { done |= nearer(&mut k.ee.mem, &EFFECTS, self.effects); }
        if done { k.flush(); }
    }
    /// Puts back what the game had wherever it was replaced: the next `vblank` replaces it again, with the other distances.
    fn undo(&self, k: &mut Kernel) {
        let m = &mut k.ee.mem; let jump = |code: u32| 0x08000000 | code >> 2;
        for r in OBJECTS.iter().chain([&SHADOWS, &EFFECTS]) { if m.read::<u32>(r.at) == jump(r.code) { for i in 0..2 { m.write::<u32>(r.at + i * 4, r.was[i as usize]); } } }
        for l in &LOOPS { if m.read::<u32>(l.at) == jump(l.code) { for (i, v) in (0..).zip(l.was) { m.write::<u32>(l.at + i * 4, *v); } } }
        if m.read::<u32>(COMPARE[0]) == 0x46010034 { for (i, v) in (0..).zip(SPARE_WAS) { m.write::<u32>(SPARE + i * 4, v); } for a in COMPARE { m.write::<u32>(a, COMPARE_WAS); } } k.flush();
    }
    fn scenery(&self, k: &mut Kernel, l: &Loop) {
        let m = &mut k.ee.mem; if (0..).zip(l.was).any(|(i, v)| m.read::<u32>(l.at + i * 4) != *v) { return; } // not loaded yet, or done
        let times = |r: u32, by: f32| [0x3c1a0000 | by.to_bits() >> 16, 0x48daa800, 0x4be0001e | r << 11 | r << 6]; // k0 = by; I = k0; vector r *= I
        let ([a, b, c], [d, e, f]) = (times(14, self.scenery), times(15, 1.0 / self.scenery));
        let code = [0x485ba800, l.load[0], l.load[1], a, b, c, d, e, f, 0x48dba800, 0x08000000 | l.back >> 2, 0]; // I is kept in k1 meanwhile
        for (i, v) in (0..).zip(code) { m.write::<u32>(l.code + i * 4, v); } for (i, v) in (0..).zip(l.now) { m.write::<u32>(l.at + i * 4, *v); } k.flush();
    }
    fn objects(&mut self, k: &mut Kernel) {
        let m = &mut k.ee.mem; if m.read::<u32>(SPARE) != SPARE_WAS[0] { return; } // not loaded yet, or done
        if (0..9).any(|i| m.read::<u32>(SPARE + i * 4) != SPARE_WAS[i as usize]) || COMPARE.iter().any(|a| m.read::<u32>(*a) != COMPARE_WAS) { return; }
        let now = [0x3c030000 | (1.0 / self.times).to_bits() >> 16, 0x44830800, 0x4601f042]; // f1 = f30 / times
        for i in 0..9 { m.write::<u32>(SPARE + i as u32 * 4, now.get(i).copied().unwrap_or(0)); } for a in COMPARE { m.write::<u32>(a, 0x46010034); } k.flush();
    }
}
/// Makes one place read a distance `times` smaller.
fn nearer(m: &mut Memory, r: &Reading, times: f32) -> bool {
    if [r.at, r.at + 4].map(|a| m.read::<u32>(a)) != r.was { return false; } // not loaded yet, or done
    let [d, s] = [r.reg, r.spare]; let by = [0x3c1a0000 | (1.0 / times).to_bits() >> 16, 0x449a0000 | s << 11, 0x46000002 | s << 16 | d << 11 | d << 6]; // k0 = 1 / times; spare = k0; reg *= spare
    let mut code = vec![r.was[0]]; if r.divide_last { code.push(r.was[1]); code.extend(by); } else { code.extend(by); code.push(r.was[1]); } code.extend([0x08000000 | (r.at + 8) >> 2, 0]);
    for (i, v) in (0..).zip(code) { m.write::<u32>(r.code + i * 4, v); } m.write::<u32>(r.at, 0x08000000 | r.code >> 2); m.write::<u32>(r.at + 4, 0); true
}
