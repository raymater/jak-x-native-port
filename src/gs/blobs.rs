//! Data the game sends again and again (textures above all): kept once, then handed from core to core by address.
//! Used by the sending side only; what has been given out never changes until `clear`, when nobody reads it any more.
use crate::core::hash::{Map64, hash_wide};
use std::collections::hash_map::Entry;
pub const LEAST: usize = 2048;
const MOST: usize = 64 << 20;
/// Pictures: what has not been sent again for that long may go.
const LONG: u32 = 120;
#[derive(Default)]
pub struct Blobs { known: Map64<(Option<Box<[u8]>>, u32)>, bytes: usize, now: u32 }
impl Blobs {
    pub fn next(&mut self) { self.now = self.now.wrapping_add(1); }
    /// `None`: seen for the first time, copy it as usual. `idle` waits until nobody uses the data.
    pub fn find(&mut self, p: &[u8], idle: &mut dyn FnMut()) -> Option<&[u8]> {
        let h = hash_wide(p, p.len() as u64); if self.bytes + p.len() > MOST || self.known.len() >= 100000 { self.tidy(idle); } let now = self.now;
        match self.known.entry(h) {
            Entry::Vacant(e) => { e.insert((None, now)); return None; }
            Entry::Occupied(e) => { let e = e.into_mut(); e.1 = now; if e.0.is_none() { e.0 = Some(p.into()); self.bytes += p.len(); } }
        }
        self.known.get(&h).and_then(|b| b.0.as_deref())
    }
    /// Makes room: what was not sent again lately goes, or everything if that is not enough.
    fn tidy(&mut self, idle: &mut dyn FnMut()) { idle(); let now = self.now; self.known.retain(|_, e| now.wrapping_sub(e.1) < LONG); self.bytes = self.known.values().filter_map(|e| Some(e.0.as_ref()?.len())).sum(); if self.bytes > MOST / 4 * 3 || self.known.len() >= 75000 { self.clear(&mut || ()); } }
    pub fn clear(&mut self, idle: &mut dyn FnMut()) { idle(); self.known.clear(); self.bytes = 0; }
}
