//! The faster a car goes, the more the game smears the picture outwards from its middle: it takes a copy of 256 by 256 points, enlarges it four
//! times over itself and lays it on the picture, all but the centre. The player finds it unpleasant: it is not drawn any more. Only the
//! drawing is touched; the strength it reads (0.9 at full speed, 1 with the turbo) is also what widens the camera's view, which stays as it is.
use crate::core::stop::env_on;
use crate::ee::kernel::Kernel;
/// The one place where the drawing reads the strength, in f1...
const READ: u32 = 0x8c8290;
const READ_WAS: u32 = 0xc4610228;
/// ...which becomes zero: the game then leaves the whole effect out by itself.
const NOTHING: u32 = 0x44800000 | (READ_WAS >> 16 & 31) << 11;
pub struct SpeedBlur { keep: bool }
impl Default for SpeedBlur { fn default() -> Self { SpeedBlur { keep: env_on("PS2RT_SPEED_BLUR") } } }
impl SpeedBlur {
    pub fn vblank(&self, k: &mut Kernel) { if !self.keep && k.ee.mem.read::<u32>(READ) == READ_WAS { k.ee.mem.write(READ, NOTHING); k.flush(); } }
}
