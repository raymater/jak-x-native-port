//! What the port knows about this very game: the European disc SCES_532.86.
pub mod card_link;
pub mod eyes;
pub mod far_view;
pub mod icon;
pub mod language;
pub mod menus;
pub mod net_link;
pub mod sound_mode;
pub mod speed_blur;
pub mod title_mode;
pub mod wide_view;
use crate::core::memory::Memory;
/// Symbols are named by their distance from the symbol base.
pub const BASE: u32 = 0x2e1701;
pub const TRUE: u32 = BASE + 4;
pub const SETTING_CONTROL: u32 = BASE + 10799;
pub const RATIO_4X3: u32 = BASE + 5348;
/// True while the game is paused.
pub const PAUSED: u32 = BASE - 21493;
/// The game's own state of the controllers.
const PADS: u32 = BASE + 3995;
/// The player's choices, inside the settings: vibration is 36 bytes further.
pub const CHOICES: u32 = 1568;
/// The cars in race; the first is the player's.
pub const CARS: u32 = 0xb41ee0;
/// Could this value be the address of one of the game's objects?
pub fn object(a: u32) -> bool { (0x100000..Memory::RAM_SIZE - 4096).contains(&a) }
/// Ends what was shaking when the race stopped, for good or for a pause: the game times it with a clock that stops too, so it would
/// start again afterwards, even on the way out of the race.
pub fn forget_shaking(m: &mut Memory) {
    let list: u32 = m.read(PADS); if !object(list) { return; }
    for i in 0..2 { let pad: u32 = m.read(list + 4 + i * 4); if object(pad) { for at in (90..92).chain(96..100) { m.write::<u8>(pad + at, 0); } } } // the motors now, then their strength
}
