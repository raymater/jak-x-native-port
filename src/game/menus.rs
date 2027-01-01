//! Adds the port's own lines to the game's menus: "Display" and "Controls" under Options, "Quit" in the main menu. The
//! game describes its lists as plain data (a text number, a height, a destination), so a new line is a copy of a
//! neighbour with another text. The copies live in low memory, which belongs to the console's system and which the game
//! never touches. Choosing one of them never reaches the game: the port opens its own page instead.
use super::*;
use crate::ee::kernel::Kernel;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line { Display, Controls, Quit }
/// The three ways to play with others in the game's list. All lead to its own way of playing on a local network.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way { Online, Quick, Local }
pub const TEXTS: u32 = BASE + 5599;               // holds the game's table of texts
const MANAGER: u32 = BASE - 15941;                // the type of the lists that can be chosen from
const ARRAY: u32 = 0x2fb1e4;                      // the type of arrays, and of what these hold
const OF_ITEMS: u32 = 0x2faa94;
const OWN: u32 = 0x20000;                         // table of texts, strings, then the lines
const STRINGS: u32 = OWN + 0x8000;
const LINES: u32 = OWN + 0x9000;
const FIRST: u32 = 0x2000;                        // our text numbers, above all the game's
const ITEM: u32 = 0x150;                          // size of a line's description
const FIXED: [u32; 3] = [0x19, 0x1a, 0x1b];        // "screen type", "progressive scan", "video mode"
const CENTRE: u32 = 0xe;                          // "centre the screen", a line that opens a page of its own
/// The two values of the game's "sound mode" say what they send: stereo, surround.
const SOUNDS: [(u32, &[u8; 4]); 2] = [(6, b" 2.0"), (7, b" 5.1")];
const PROCESSES: std::ops::Range<u32> = 0x300000..0x480000;
/// The list, the texts by which it is known, our lines, and the heights for all of them: first and step.
struct List { known: &'static [u32], new: &'static [Line], first: f32, step: f32 }
const LISTS: [List; 2] = [
    List { known: &[0x62a, 0x760, 0x5f7, 0xbc5, 0x31, 0x1336], new: &[Line::Quit], first: 2900.0, step: -3550.0 },
    List { known: &[0x1c, 0x1d, 0x1e], new: &[Line::Display, Line::Controls], first: 0.0, step: -4096.0 },
];
/// "Offline, online, quick online connection, local network", and where each line keeps what it leads to.
const NETWORK: [u32; 4] = [0x551, 0x629, 0xf34, 0x552];
const WAYS: [Way; 3] = [Way::Online, Way::Quick, Way::Local];
const LEADS_TO: u32 = 0x4c;
const TO: [u32; 4] = [BASE - 16444, BASE + 30840, BASE - 2852, BASE - 16448];
/// English, French, German, Spanish, Italian, Russian, Portuguese.
const NAMES: [[&str; 7]; 3] = [["Display", "Affichage", "Anzeige", "Pantalla", "Schermo", "ЭКРАН", "Ecrã"], ["Controls", "Commandes", "Steuerung", "Controles", "Comandi", "УПРАВЛЕНИЕ", "Comandos"], ["Quit", "Quitter", "Beenden", "Salir", "Esci", "ВЫХОД", "Sair"]];
/// The game's own letters: those of Windows, and the Russian capitals.
fn letter(c: char) -> u8 { let c = c as u32; if c >= 0x410 { (c - 0x410 + 0xc2) as u8 } else { c as u8 } }
#[derive(Default)]
pub struct Menus { scan: u32, held: [u32; 2], network: u32, items: [u32; 3], went: Option<usize>, pub language: u32 } // held: the descriptions of the two lists, once completed; items: the lines of the network's list that lead to others; went: the one last chosen
impl Menus {
    /// The game's texts plus ours; again whenever it loads another language.
    fn texts(&mut self, m: &mut Memory) {
        let t: u32 = m.read(TEXTS); if !object(t) || t & 3 != 0 { return; } let [n, language, table, blob] = [0, 4, 20, 24].map(|o| m.read::<u32>(t + o)); if table == OWN || !object(table) || !object(blob) || !(1000..3500).contains(&n) { return; }
        let last: u32 = m.read(table + n * 8 - 8); if last >= FIRST || m.read::<u32>(table) >= last { return; } // not in place yet
        for i in 0..n * 2 { let v: u32 = m.read(table + i * 4); m.write(OWN + i * 4, v); } self.language = language; let mut at = STRINGS;
        for (i, name) in NAMES.iter().enumerate() {
            let s = name[language::LANGUAGES.iter().position(|l| l.game as u32 == language).unwrap_or(0)].chars().map(letter).collect::<Vec<u8>>(); let e = OWN + (n + i as u32) * 8; m.write(e, FIRST + i as u32); m.write(e + 4, at.wrapping_sub(blob)); // its place counted from the game's strings
            m.write(at, s.len() as u8); for (j, c) in s.iter().enumerate() { m.write(at + 1 + j as u32, c - 0x20); } at += 32;
        }
        for (id, more) in SOUNDS {
            let Some(e) = (0..n).map(|i| OWN + i * 8).find(|&e| m.read::<u32>(e) == id) else { continue }; let from = blob.wrapping_add(m.read(e + 4)); let len: u8 = if object(from) { m.read(from) } else { 0 }; if !(1..28).contains(&len) { continue; }
            m.write(e + 4, at.wrapping_sub(blob)); m.write(at, len + 4); for j in 0..len as u32 { let c: u8 = m.read(from + 1 + j); m.write(at + 1 + j, c); } for (j, c) in more.iter().enumerate() { m.write(at + 1 + len as u32 + j as u32, c - 0x20); } at += 32;
        }
        m.write(t + 20, OWN); m.write(t, n + NAMES.len() as u32); eprintln!("[menus] texts added, language {language}");
    }
    fn text_of(m: &mut Memory, item: u32) -> u32 { m.read(item + 0xb4) }
    /// Is this array one of the lists to complete?
    fn complete(&mut self, m: &mut Memory, array: u32) {
        let n: u32 = m.read(array); let Some(which) = LISTS.iter().position(|l| l.known.len() as u32 == n) else { return }; let list = &LISTS[which];
        let items: Vec<u32> = (0..n).map(|i| m.read(array + 12 + i * 4)).collect(); if items.iter().any(|&i| !object(i) || i & 15 != 0) || items.iter().zip(list.known).any(|(&i, &t)| Self::text_of(m, i) != t || m.read::<u32>(i + 0x10) != i + 0xe0 || m.read::<u32>(i + 0x3c) != i + 0x84 || m.read::<u32>(i + 0x90) != i + 0xa0) { return; }
        let from = array.saturating_sub(0x400); let Some(holder) = (from..array).step_by(4).find(|&a| m.read::<u32>(a) == array) else { return }; let mut to = LINES + which as u32 * 0x1000; let own = to; to += 0x40; let mut all = items.clone();
        // back from a page, the game lights every line that leads to it: ours lead to a place of their own, which holds what their model's does
        for (i, &l) in list.new.iter().enumerate() {
            let model = items[n as usize - 1]; for o in (0..ITEM).step_by(4) { let v: u32 = m.read(model + o); m.write(to + o, if (model..model + ITEM).contains(&v) { v - model + to } else { v }); } m.write(to + 0xb4, FIRST + l as u32); let place = own + 0xc00 + i as u32 * 8; let page: u32 = m.read(model + LEADS_TO); let page: u32 = if object(page) { m.read(page & !3) } else { 0 }; m.write(place, page); m.write(to + LEADS_TO, place + 1); all.push(to); to += ITEM;
        }
        for (i, &a) in all.iter().enumerate() { m.write(a + 0x104, (list.first + list.step * i as f32).to_bits()); }
        m.write(own, ARRAY); for (o, v) in [(4, all.len() as u32), (8, all.len() as u32), (12, OF_ITEMS)] { m.write(own + o, v); } for (i, &a) in all.iter().enumerate() { m.write(own + 16 + i as u32 * 4, a); }
        m.write(holder, own + 4); self.held[which] = holder - 4; eprintln!("[menus] {} lines added to the list at {array:x}", list.new.len());
    }
    /// The servers of the game's online play are gone: whichever of its lines is chosen goes where the last one goes, once the port has joined the players.
    /// Only that one, and the two others get what is left: back from there, the game lights every line that leads to where it comes from.
    fn lead(&self, m: &mut Memory) { let mut rest = [TO[1], TO[2]].into_iter(); for (i, &a) in self.items.iter().enumerate() { let to = if i == self.went.unwrap_or(2) { TO[3] } else { rest.next().unwrap_or(TO[1]) }; m.write(a + LEADS_TO, to); } }
    fn join(&mut self, m: &mut Memory, array: u32) {
        if m.read::<u32>(array) != 4 { return; } let items: Vec<u32> = (0..4).map(|i| m.read(array + 12 + i * 4)).collect(); if items.iter().any(|&i| !object(i) || i & 15 != 0) || items.iter().zip(NETWORK).any(|(&i, t)| Self::text_of(m, i) != t) { return; }
        let to: Vec<u32> = items.iter().map(|i| m.read(i + LEADS_TO)).collect(); let mut sorted = to[1..].to_vec(); sorted.sort(); let mut known = TO[1..].to_vec(); known.sort(); if to[0] != TO[0] || sorted != known { return; } let Some(holder) = (array.saturating_sub(0x400)..array).step_by(4).find(|&a| m.read::<u32>(a) == array) else { return };
        if self.network != holder - 4 || self.items != items[1..] { self.network = holder - 4; self.items = [items[1], items[2], items[3]]; eprintln!("[menus] online play goes from player to player"); } self.lead(m);
    }
    /// What a line of a page of settings is called: the text of the first thing drawn in it.
    fn label_of(m: &mut Memory, line: u32) -> Option<u32> {
        let mut at = line; for field in [4, 0x3c] { let a: u32 = m.read(at + field); if !object(a) || a & 3 != 0 || !(1..9).contains(&m.read::<u32>(a)) { return None; } at = m.read(a + 12); if !object(at) || at & 15 != 0 { return None; } } Some(m.read(at + 0x14))
    }
    /// The game's own page of graphics settings keeps contrast and brightness: shape, scanning and video mode are always 16:9, 480p and NTSC, and a computer's screen needs no centring.
    fn shorten(m: &mut Memory, array: u32) {
        let n: u32 = m.read(array); if !(2..12).contains(&n) { return; } let lines: Vec<u32> = (0..n).map(|i| m.read(array + 12 + i * 4)).collect(); if lines.iter().any(|&i| !object(i) || i & 15 != 0) { return; }
        let kept: Vec<u32> = lines.iter().copied().filter(|&i| match Self::label_of(m, i) { Some(t) => !FIXED.contains(&t), None => Self::text_of(m, i) != CENTRE }).collect(); if kept.is_empty() || kept.len() == lines.len() { return; }
        for (i, &l) in kept.iter().enumerate() { m.write(array + 12 + i as u32 * 4, l); } m.write(array, kept.len() as u32); eprintln!("[menus] {} lines taken out of the page at {array:x}", lines.len() - kept.len());
    }
    pub fn vblank(&mut self, k: &mut Kernel) {
        let m = &mut k.ee.mem; self.texts(m); if m.read::<u32>(TEXTS) == BASE { return; }
        // the lists come and go with the level that holds them: memory is searched little by little, all of it twice per second
        const PART: u32 = Memory::RAM_SIZE / 32; let from = self.scan * PART; self.scan = (self.scan + 1) % 32; let mut found = vec![];
        let words = m.ram()[from as usize..(from + PART) as usize].as_chunks::<4096>().0; let word = |w: &[u8; 16], i: usize| u32::from_ne_bytes([w[i], w[i + 1], w[i + 2], w[i + 3]]); let is = |w: &[u8; 16]| (word(w, 0) == ARRAY) & (word(w, 12) == OF_ITEMS);
        for (n, page) in words.iter().enumerate() { let page = page.as_chunks::<16>().0; if page.iter().fold(false, |f, w| f | is(w)) { for (i, w) in page.iter().enumerate() { if is(w) { found.push(from + (n * 4096 + i * 16) as u32 + 4); } } } } // a page at a time without stopping: the processor then looks at several places at once
        for a in found { if a > 0x100000 { self.complete(m, a); self.join(m, a); Self::shorten(m, a); } }
    }
    /// Our line under the player's cursor, if the game shows such a list and waits for a choice.
    pub fn chosen(&self, k: &mut Kernel) -> Option<Line> { let (held, i) = self.cursor(k)?; let which = self.held.iter().position(|&h| h != 0 && h == held)?; LISTS[which].new.get(i.checked_sub(LISTS[which].known.len())?).copied() }
    /// The way to play with others under the cursor, now that it is chosen.
    pub fn way(&mut self, k: &mut Kernel) -> Option<Way> { let (held, i) = self.cursor(k)?; if self.network == 0 || held != self.network { return None; } let w = *WAYS.get(i.checked_sub(1)?)?; self.went = Some(i - 1); self.lead(&mut k.ee.mem); Some(w) }
    /// The list that waits for a choice, among those we know, and the line in it.
    fn cursor(&self, k: &mut Kernel) -> Option<(u32, usize)> {
        let m = &mut k.ee.mem; let kind: u32 = m.read(MANAGER); if !object(kind) { return None; } let waits: u32 = m.read(kind + 0xe0);
        PROCESSES.step_by(16).find_map(|a| { // an object follows the word that says what it is
            if m.read::<u32>(a) != kind || m.read::<u32>(a + 4 + 0x44) != waits { return None; } let held: u32 = m.read(a + 4 + 0xf8); (held != 0 && (self.held.contains(&held) || self.network == held)).then(|| (held, m.read::<u32>(a + 4 + 0x214) as usize))
        })
    }
}
