//! The game's own 16:9 mode keeps the width of the view and cuts its top and bottom. In a race the height of the 4:3 view is
//! kept instead and the sides are extended, for any screen shape: the camera's half-width is multiplied where the game
//! computes it, and everything it derives from it (projection, culling, sky) follows. The flat pieces (text, gauges) keep
//! their shape through the game's own correction factor. Menus, scenes and films were composed for 16:9 and stay so.
use super::*;
use crate::core::stop::env_on;
use crate::ee::kernel::Kernel;
const CAMERA: u32 = 0x48a448;
const SCREEN: u32 = BASE + 3631;
/// Where the game sets the correction factor of the flat pieces and its inverse, for 16:9 (3/4 and 4/3).
const FLAT: u32 = 0xa86094;
const FLAT_WAS: [u32; 10] = [0x3c033f40, 0x44830000, 0x8ee30e2f, 0xe4600010, 0x3c033faa, 0x3463aaab, 0x44830000, 0x8ee30e2f, 0xe4600020, 0x44030000];
const WAS: [u32; 17] = [0x66e314e4, 0x16830009, 0, 0x3c033f40, 0x44830000, 0xc781000c, 0x46010002, 0xe7800010, 0x44030000, 0x10000007, 0, 0x3c033f10, 0x44830000, 0xc781000c, 0x46010002, 0xe7800010, 0x44030000];
pub struct WideView { pub ratio: f32, full: bool, found: bool, shape: f32, height: f32, used: f32, flat: Option<[u32; 10]>, pub race: bool } // ratio: of the screen
impl WideView {
    pub fn new(ratio: f32) -> WideView { WideView { ratio, full: !crate::settings::OLD && !env_on("PS2RT_FEW_TEXTURES"), found: false, shape: -1.0, height: 0.0, used: 0.0, flat: None, race: false } }
    /// Both as multiples of the half-width of the 4:3 view.
    fn camera(k: &mut Kernel, height: f32, width: f32) {
        let w = width.to_bits();
        let now = [0xc781000c, 0x3c030000 | height.to_bits() >> 16, 0x44830000, 0x46000802, 0xe7800010, // half-height = half-width x height
            0x66e314e4, 0x1283000a, 0x3c030000 | w >> 16, 0x34630000 | (w & 0xffff), 0x44830000, 0x46000842, 0xe781000c]; // unless 4:3 was chosen: half-width x width
        for i in 0..17 { k.ee.mem.write::<u32>(CAMERA + i * 4, now.get(i as usize).copied().unwrap_or(0)); } k.flush();
    }
    /// Some scenes of a race (after an explosion for instance) set the factor again for every picture: it must be right at its source.
    fn flat(&mut self, k: &mut Kernel, fix: u32, inverse: u32) {
        let load = |v: u32| [0x3c030000 | v >> 16, 0x34630000 | (v & 0xffff), 0x44830000]; let ([a, b, c], [d, e, f]) = (load(fix), load(inverse));
        let now = [a, b, c, 0x8ee40e2f, 0xe4800010, d, e, f, 0xe4800020, 0x44030000]; if self.flat == Some(now) { return; }
        let there: [u32; 10] = std::array::from_fn(|i| k.ee.mem.read(FLAT + i as u32 * 4)); if there != self.flat.unwrap_or(FLAT_WAS) { return; } // not loaded yet
        for (i, v) in now.iter().enumerate() { k.ee.mem.write::<u32>(FLAT + i as u32 * 4, *v); } self.flat = Some(now); k.flush();
    }
    /// The game only sends the graphics processor the reduced versions of a texture that a 512-line television needs at that
    /// distance. A sharper picture calls for the others too: the distance used for that choice (and nothing else) becomes zero.
    fn textures(k: &mut Kernel) {
        for (at, was, now) in [(0x8d7150, 0xc45e06ac_u32, 0x4480f000_u32), (0xa82e68, 0xc44006ac, 0x44800000)] { // lwc1 f, factor(v0) -> mtc1 zero, f
            if k.ee.mem.read::<u32>(at) == was && k.ee.mem.read::<u32>(at - 8) & 0xfc1fffff == 0x0000f809 { k.ee.mem.write(at, now); k.flush(); }
        }
    }
    /// The picture's width over its height when it has changed; 0 = fills the screen.
    pub fn vblank(&mut self, k: &mut Kernel) -> Option<f32> {
        if self.full { Self::textures(k); } if !self.found { if (0..17).any(|i| k.ee.mem.read::<u32>(CAMERA + i * 4) != WAS[i as usize]) { return None; } self.found = true; } // not loaded yet
        let m = &mut k.ee.mem; let [set, car, p] = [SETTING_CONTROL, CARS, SCREEN].map(|a| m.read::<u32>(a)); let narrow = object(set) && m.read::<u32>(set + 68) == RATIO_4X3; self.race = object(car) && car != BASE;
        let ratio = if narrow { 4.0 / 3.0 } else if self.race { self.ratio } else { 16.0 / 9.0 }; let height = if self.race || narrow { 0.75 } else { 0.5625 }; if height != self.height || ratio != self.used { self.height = height; self.used = ratio; Self::camera(k, height, height * ratio); }
        let (fix, inverse) = ((4.0f32 / 3.0 / ratio).to_bits(), (ratio * 0.75).to_bits()); self.flat(k, fix, inverse); let m = &mut k.ee.mem; if object(p) { let v: u32 = m.read(p + 16); if v != 0x3f800000 && v != fix { m.write(p + 16, fix); m.write(p + 32, inverse); } }
        let shape = if narrow { 4.0 / 3.0 } else if self.race { 0.0 } else { ratio }; if shape == self.shape { return None; } self.shape = shape; Some(shape)
    }
}
