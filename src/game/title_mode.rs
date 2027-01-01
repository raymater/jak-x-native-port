//! Picks 480p, 16:9 (or 4:3, on an old computer) and 60 Hz just before the first video, by filling in the game's own display settings exactly
//! as its options menu does. From then on the game also picks its own 30-pictures-per-second videos, which a 60 Hz
//! screen shows evenly, instead of the 25-per-second ones. The game then performs the change itself: rates, camera and layout stay its own.
use super::*;
use crate::ee::kernel::Kernel;
use crate::stop;
const NTSC: u32 = BASE + 5340;
const PAL: u32 = BASE + 5516;
const RATIO_16X9: u32 = BASE + 15336;
#[derive(Default)]
pub struct TitleMode { done: bool, pub narrow: bool } // narrow: the player chose a 4:3 size, which only the version for old computers offers
impl TitleMode {
    pub fn new(narrow: bool) -> TitleMode { TitleMode { done: false, narrow } }
    /// True once: the settings have just been filled in.
    pub fn vblank(&mut self, k: &mut Kernel) -> bool {
        let shape = if self.narrow { RATIO_4X3 } else { RATIO_16X9 }; if self.done { Self::hold(&mut k.ee.mem, shape); return false; } if !["FMVLEV.DGO", "MENU2.DGO"].iter().any(|a| k.archive_loaded(a)) { return false; } self.done = true; let m = &mut k.ee.mem; let set: u32 = m.read(SETTING_CONTROL); if !object(set) { stop!("display settings not found"); }
        let at = set + 1568; let [mode, ratio, prog] = [64, 68, 72].map(|o| m.read::<u32>(at + o)); // the player's choices
        if (mode != NTSC && mode != PAL) || (ratio != RATIO_4X3 && ratio != RATIO_16X9) || (prog != BASE && prog != TRUE) { stop!("display settings not recognised"); }
        for (o, v) in [(64, NTSC), (68, shape), (72, TRUE)] { m.write(at + o, v); }
        eprintln!("[title] display settings: {} {} {} -> 60 Hz {} 480p", if mode == PAL { "50 Hz" } else { "60 Hz" }, if ratio == RATIO_4X3 { "4:3" } else { "16:9" }, if prog == TRUE { "progressive" } else { "interlaced" }, if self.narrow { "4:3" } else { "16:9" });
        true
    }
    /// The game's own page can offer the other shape, 50 Hz or interlacing, and a saved profile can hold them: the port shows none of these.
    fn hold(m: &mut Memory, shape: u32) {
        let set: u32 = m.read(SETTING_CONTROL); if !object(set) { return; } let at = set + 1568;
        for (o, wanted, other) in [(64, NTSC, PAL), (68, shape, if shape == RATIO_4X3 { RATIO_16X9 } else { RATIO_4X3 }), (72, TRUE, BASE)] { if m.read::<u32>(at + o) == other { m.write(at + o, wanted); eprintln!("[title] display setting {o} put back"); } }
    }
}
