//! The game reaches the memory card through a library of its own, which works on raw flash pages. Its requests (open, read,
//! write, list...) are taken at the point where that library would start working on the pages, and answered from the folder.
use crate::core::memory::Memory;
use crate::core::stop::env_on;
use crate::ee::kernel::{CARD_CALL, Kernel};
use crate::ee::memcard::{self, Entry};
use crate::stop;
const WORKER: u32 = 0x1c9118;                    // the library's own thread,
const REQUEST: u32 = 0x2316c0;                   // and the request it serves
const NO_ENTRY: u32 = 0x81010002;
const DENIED: u32 = 0x8101000d;
const EXISTS: u32 = 0x81010011;
const NO_CARD: u32 = 0x81010013;
const INVALID: u32 = 0x81010016;
const NO_ROOM: u32 = 0x8101001c;
const NOT_EMPTY: u32 = 0x8101005a;
const CHANGED: u32 = 0x81019003;
#[derive(Default)]
pub struct CardLink { seen: bool, done: bool, waiting: Option<usize>, due: u64 } // thread kept waiting for a transfer, and when it ends
fn code(r: i32) -> u32 { match r { memcard::NO_ENTRY => NO_ENTRY, memcard::DENIED => DENIED, memcard::NOT_EMPTY => NOT_EMPTY, memcard::FULL => NO_ROOM, r if r < 0 => INVALID, r => r as u32 } }
fn put(m: &mut Memory, to: u32, p: &[u8]) { m.copy_in(to & 0x1fffffff, p); }
/// The library's own form of a directory entry.
fn send(m: &mut Memory, to: u32, e: &Entry) { let mut b = [0u8; 56]; b[..16].copy_from_slice(&e[..16]); b[16..22].copy_from_slice(&e[16..22]); b[24..].copy_from_slice(&e[32..]); put(m, to, &b); }
impl CardLink {
    /// Takes its place as soon as the program has unpacked itself.
    pub fn vblank(&mut self, k: &mut Kernel) {
        if k.ee.time() >= self.due { if let Some(t) = self.waiting.take() { k.release(t); } } if self.done { return; }
        let (was, now) = ([0x262316c0u32, 0x8c620004, 0x2442fffe, 0x2c430020], [0x24030000 | CARD_CALL, 0x0000000c, 0x1000007b, 0]);
        if (0..4).any(|i| k.ee.mem.read::<u32>(WORKER + i * 4) != was[i as usize]) { return; } for i in 0..4 { k.ee.mem.write(WORKER + i * 4, now[i as usize]); } k.flush(); self.done = true;
    }
    pub fn request(&mut self, k: &mut Kernel) {
        let word = |k: &mut Kernel, o: u32| k.ee.mem.read::<u32>(REQUEST + o); let op = word(k, 4); let name = k.ee.mem.text(REQUEST + 1052, 127); let r = self.perform(k, op, &name); k.ee.mem.write(REQUEST + 8, r);
        // A real card takes seconds here, and the game's screens rely on it: they miss a transfer that ends before they have opened.
        let kb = if matches!(op, 5 | 6 | 32 | 33) { word(k, 20) as u64 >> 10 } else { 0 };
        if r as i32 >= 0 && op >= 5 && op != 14 && op != 10 { let ms = match op { 6 | 33 => 300 + kb * 3, 5 | 32 => 30 + kb * 35, 9 => 500, _ => 60 }; self.due = k.ee.time() + 294912 * ms; self.waiting = Some(k.hold()); }
        if env_on("PS2RT_TRACE_CARD") { eprintln!("[card] {:.2} slot={} op={op} {name} {:x} {:x} {:x} -> {r:x}", k.ee.time() as f64 / 294.912e6, word(k, 0), word(k, 12), word(k, 16), word(k, 20)); }
    }
    fn perform(&mut self, k: &mut Kernel, op: u32, name: &str) -> u32 {
        let [slot, a0, a1, a2, a3] = [0, 12, 16, 20, 24].map(|o| k.ee.mem.read::<u32>(REQUEST + o)); let m = &mut k.ee.mem; let card = &mut k.card; let inside = |a: u32, n: u32| (a & 0x1fffffff) as u64 + n as u64 <= Memory::RAM_SIZE as u64;
        if slot != 0 || !card.present() { if op == 2 && a0 != 0 { put(m, a0, &[0; 12]); } return NO_CARD; } // the second slot is empty
        match op {
            2 => { let (_, room) = card.info(); if a0 != 0 { put(m, a0, crate::core::hash::bytes_of(&[2u32, 1, room])); } if std::mem::replace(&mut self.seen, true) { 0 } else { CHANGED } } // type, formatted, room in KB; the first answer announces a new card
            3 | 4 => DENIED,                         // a folder needs no formatting, and nothing here may wipe it
            5 | 32 => { if !inside(a0, a2) { return INVALID; } let r = match card.read_at(name, a1, a2) { Ok(d) => { put(m, a0, &d); d.len() as u32 } Err(e) => code(e) }; k.flush(); r }
            6 | 33 => { if !inside(a0, a2) { return INVALID; } let d = m.bytes(a0 & 0x1fffffff, a2 as usize).map(|b| b.to_vec()).unwrap_or_default(); code(card.write_at(name, &d, a1)) }
            7 | 11 => { if card.find(name).is_some() { return EXISTS; } let r = card.open(name, if op == 11 { 0x40 } else { 0x202 }); code(if op == 7 && r >= 0 { card.close(r) } else { r }) }
            8 => code(card.remove(name)),
            9 => { let to = m.text(REQUEST + 1180, 127); if card.find(name).is_some() { code(card.rename(name, &to)) } else { NO_ENTRY } }
            10 => match card.list(&if name.ends_with("/*") { name.to_string() } else { format!("{name}/*") }, false, !0) { Err(e) => code(e), Ok(e) => { let mut n = 0u32; for e in e.iter().skip(a0 as usize).take(a1 as usize) { if a2 != 0 { send(m, a2 + n * 56, e); } n += 1; } if a3 != 0 { m.write(a3, n); } 0 } },
            12 => code(card.change(name)), 13 => 0,  // attributes are not kept
            14 => match card.find(name) { Some(e) => { if a0 != 0 { send(m, a0, &e); } 0 } None => NO_ENTRY },
            _ => stop!("unknown memory card request {op}"),
        }
    }
}
