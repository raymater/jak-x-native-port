//! The game's own line "sound mode", in its page of sound settings, chooses between stereo and surround. Its third value, mono, is
//! passed over, and so is surround where the sound does not leave the computer in Dolby Digital. The choice is kept with the port's settings: a
//! loaded profile, which carries one too, does not change it.
use super::*;
use crate::ee::kernel::Kernel;
const MODE: u32 = CHOICES + 252;                  // 0 mono, 1 stereo, 2 surround
const LIST: u32 = BASE - 10517;                   // the values offered by the page, then the one it shows
/// Where the page brings a value that went past either end back to the other: read it, least, most, call.
const WRAP: [u32; 4] = [0x8c64071c, 0x24050000, 0x24060000, 0x0320f809];
/// Pictures.
const SOON: u32 = 15;
#[derive(Default)]
pub struct SoundMode { shown: Option<u32>, moved: (u32, u32), asked: (u32, u32), waited: u32, scan: u32 } // moved, asked: the last change of the page and of the setting, and for how long it still counts; waited: the value being watched
impl SoundMode {
    /// Gives the player's new choice, when they have just made one: surround or not.
    pub fn vblank(&mut self, k: &mut Kernel, surround: bool, able: bool) -> Option<bool> {
        if self.bound(&mut k.ee.mem, 1 + able as u32) { k.flush(); }
        self.follow(&mut k.ee.mem, surround && able, able)
    }
    fn follow(&mut self, m: &mut Memory, surround: bool, able: bool) -> Option<bool> {
        let s: u32 = m.read(SETTING_CONTROL); if !object(s) || s & 3 != 0 { return None; } let was = 1 + surround as u32; let now: u32 = m.read(s + MODE); if now > 2 { return None; } // not set up yet
        let page: u32 = m.read(LIST); let shown = (object(page) && page & 15 == 0).then(|| m.read::<u32>(page + 4)); if let (Some(a), Some(b)) = (self.shown, shown) && a != b { self.moved = (b, SOON); } self.shown = shown;
        for v in [&mut self.moved, &mut self.asked] { if v.1 > 0 { v.1 -= 1; } else { v.0 = !0; } }
        if now != was { if self.asked.0 != now && self.waited != now { self.asked = (now, SOON); self.waited = now; } else if self.asked.1 == 0 || !able { m.write(s + MODE, was); self.waited = !0; } } else { self.waited = !0; } // left alone until the page follows, or not
        if self.moved.0 != self.asked.0 || self.asked.0 > 2 { return None; } let new = self.asked.0; (self.moved, self.asked) = ((!0, 0), (!0, 0)); // the page changes the one, then the other
        if able && new > 0 { m.write(s + MODE, new); return (new != was).then_some(new == 2); } m.write(page + 4, was); self.shown = Some(was); None
    }
    /// The page's code comes and goes with the main menu: memory is searched little by little, all of it twice per second.
    fn bound(&mut self, m: &mut Memory, most: u32) -> bool {
        const PART: u32 = Memory::RAM_SIZE / 32; let from = self.scan * PART; self.scan = (self.scan + 1) % 32; let [read, least, last, call] = WRAP;
        let words = m.ram()[from as usize..(from + PART) as usize].as_chunks::<16>().0; let found: Vec<u32> = (0..).zip(words).filter(|(_, w)| w[..4] == read.to_le_bytes() && w[12..] == call.to_le_bytes()).map(|(i, _)| from + i * 16).collect(); let mut done = false;
        for a in found { let [lo, hi] = [4, 8].map(|o| m.read::<u32>(a + o)); if lo & !1 == least && hi & !3 == last && (lo, hi) != (least | 1, last | most) { m.write(a + 4, least | 1); m.write(a + 8, last | most); done = true; } } done
    }
}
