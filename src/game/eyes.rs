//! Where the game's cameras are, for the pictures drawn in between (see video/between.rs). Only read, never written.
use crate::core::memory::Memory;
use crate::gs::gs::Eye;
/// The cameras of the first and second views (split screen), in the game's own memory.
const FIRST: u32 = 0x48b2a4;
const STEP: u32 = 1760;
/// Inside one: from places to the screen, the middle of the screen, the scale of the distances.
const MATRIX: u32 = 572;
const MIDDLE: u32 = 348;
const SCALE: u32 = 792;
pub fn read(m: &Memory) -> [Eye; 2] {
    std::array::from_fn(|i| {
        let from = (FIRST + STEP * i as u32) as usize; let f = |o: u32| f32::from_le_bytes(m.ram()[from + o as usize..][..4].try_into().unwrap());
        Eye { m: std::array::from_fn(|k| f(MATRIX + k as u32 * 4)), centre: [f(MIDDLE), f(MIDDLE + 4)], far: f(SCALE), rest: 0.0 }
    })
}
