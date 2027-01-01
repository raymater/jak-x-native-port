//! The languages of the disc, those its own screen offers: texts and subtitles in seven of them, voices in five. The console says which one the game
//! starts in, but it does not know Russian, and one set to English makes the game ask at every start until there is a save. A choice of the
//! player's is therefore given to the game as its own screen would. A loaded profile then brings the language it was saved with.
use super::*;
use crate::ee::kernel::Kernel;
/// name: in the settings file; title: as its speakers write it; console, game: their numbers for it; code: what the system's locale starts with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Language { pub name: &'static str, pub title: &'static str, pub code: &'static str, pub console: u32, pub game: u8, pub voices: Option<&'static str> } // voices: their file on the disc; None: the game speaks English
const fn of(name: &'static str, title: &'static str, code: &'static str, console: u32, game: u8, voices: Option<&'static str>) -> Language { Language { name, title, code, console, game, voices } }
/// In the order of the game's own screen.
pub const LANGUAGES: [Language; 7] = [
    of("anglais", "English", "en", ENGLISH, 0, Some("ENG")), of("francais", "Français", "fr", 2, 1, Some("FRE")), of("allemand", "Deutsch", "de", 4, 2, Some("GER")), of("espagnol", "Español", "es", 3, 3, Some("SPA")),
    of("italien", "Italiano", "it", 5, 4, Some("ITA")), of("russe", "Русский", "ru", ENGLISH, 8, None), of("portugais", "Português", "pt", 7, 9, None),
];
/// What the console says for want of better: the game then shows its own screen.
pub const ENGLISH: u32 = 1;
/// Where the boot program keeps what the console said, in the game's numbers. The game reads it when it starts, then to know whether to ask: it asks if this is 0.
const SAID: u32 = 0x282da0;
/// Another number for English, that of the texts it takes in Europe.
const BRITISH: u8 = 11;
const TEXTS: u32 = 1592; // inside the settings
const SUBTITLES: u32 = 1952;
const VOICES: u32 = 2232;
/// By its name in the settings file, or in the language itself, or its code.
pub fn named(n: &str) -> Option<Language> { let n = n.to_lowercase(); let plain = n.replace('ç', "c"); LANGUAGES.into_iter().find(|l| l.name == plain || l.code == n || l.title.to_lowercase() == n) }
/// The computer's own, if the disc has it.
pub fn system() -> Option<Language> { let l = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|n| crate::core::stop::env(n).filter(|l| !l.is_empty()))?; LANGUAGES.into_iter().find(|x| l.starts_with(x.code)) }
/// Gives the game the languages that the console cannot name.
pub struct Speech { want: Option<u8> }
impl Speech {
    pub fn new(l: Option<Language>) -> Speech { Speech { want: l.filter(|l| l.console == ENGLISH).map(|l| l.game) } }
    pub fn vblank(&mut self, k: &mut Kernel) {
        let Some(l) = self.want else { return }; let m = &mut k.ee.mem; let t: u32 = m.read(menus::TEXTS); if object(t) && t & 3 == 0 { self.want = None; return; } // it has taken its first texts: from now on the language is the player's
        let s: u32 = m.read(SETTING_CONTROL); if !object(s) || s & 3 != 0 { return; } for at in [TEXTS, SUBTITLES] { m.write(s + at, l); } if l < 5 { m.write(s + VOICES, l); } m.write(SAID, if l == 0 { BRITISH } else { l } as u16);
    }
}
