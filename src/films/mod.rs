//! The game's films made again as high definition video that the graphics card decodes. The player's own disc is the only source;
//! the results stay on the player's computer, and the disc image is only read.
pub mod convert;
pub mod treat;
use crate::core::locks::Hold;
use crate::core::stop::env;
use std::sync::Mutex;
pub const W: usize = 640;
pub const H: usize = 448;
const CELLS: (usize, usize) = (16, 14);
/// A film picture reduced to a few numbers, enough to tell which one the game is showing.
pub type Print = [u16; CELLS.0 * CELLS.1];
/// `light`: brightness of a point, 0 to 255.
pub fn print(mut light: impl FnMut(u32, u32) -> u32) -> Print {
    let (w, h) = (W / CELLS.0, H / CELLS.1);
    std::array::from_fn(|i| { let (x0, y0) = (i % CELLS.0 * w, i / CELLS.0 * h); let mut sum = 0; for y in (0..h).step_by(2) { for x in (0..w).step_by(2) { sum += light((x0 + x) as u32, (y0 + y) as u32); } } (sum / 2) as u16 })
}
/// How much two pictures differ: mean difference of brightness, 160 for one step out of 255.
pub fn distance(a: &Print, b: &Print) -> u32 { a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() / a.len() as u32 }
/// Where the converted films are kept.
pub fn folder() -> String {
    env("PS2RT_FILMS").unwrap_or_else(|| crate::sys::data().join("films").to_string_lossy().into_owned())
}
/// How a film is written: H.265 in ten bits, or H.264 where that is missing, either to make it or to decode it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { H265, H264 }
impl Kind {
    pub const ALL: [Kind; 2] = [Kind::H265, Kind::H264];
    pub fn ending(self) -> &'static str { match self { Kind::H265 => "hevc", Kind::H264 => "h264" } }
    pub fn name(self) -> &'static str { match self { Kind::H265 => "H.265", Kind::H264 => "H.264" } }
    pub fn film(self, name: &str) -> String { format!("{}/{name}.{}", folder(), self.ending()) }
    /// What is known of that film; each kind has its own, so that both may be there.
    pub fn index(self, name: &str) -> String { format!("{}/{name}.{}", folder(), match self { Kind::H265 => "idx", Kind::H264 => "h264.idx" }) }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot { pub at: u64, pub size: u32, pub key: bool }
/// What is known of a converted film, beside the video itself.
#[derive(Debug, Default, PartialEq)]
pub struct Index { pub shots: Vec<Shot>, pub prints: Vec<Print> }
const MARK: &[u8; 8] = b"JAKXFM02";
impl Index {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = MARK.to_vec(); o.extend((self.shots.len() as u32).to_le_bytes()); for s in &self.shots { o.extend(s.at.to_le_bytes()); o.extend((s.size | (s.key as u32) << 31).to_le_bytes()); }
        for p in &self.prints { for v in p { o.extend(v.to_le_bytes()); } } o
    }
    pub fn from_bytes(d: &[u8]) -> Option<Index> {
        let n = u32::from_le_bytes(d.get(8..12)?.try_into().ok()?) as usize; if &d[..8] != MARK || d.len() != 12 + n * (12 + size_of::<Print>()) { return None; } let (a, b) = d[12..].split_at(n * 12);
        let shots = a.chunks_exact(12).map(|c| { let s = u32::from_le_bytes(c[8..].try_into().unwrap()); Shot { at: u64::from_le_bytes(c[..8].try_into().unwrap()), size: s & !(1 << 31), key: s >> 31 != 0 } }).collect();
        Some(Index { shots, prints: b.chunks_exact(size_of::<Print>()).map(|c| std::array::from_fn(|i| u16::from_le_bytes([c[i * 2], c[i * 2 + 1]]))).collect() })
    }
    pub fn load(name: &str, kind: Kind) -> Option<Index> { Index::from_bytes(&std::fs::read(kind.index(name)).ok()?).filter(|i| !i.shots.is_empty() && i.shots[0].key) }
}
static ASKED: Mutex<(u32, String)> = Mutex::new((0, String::new()));
/// The game starts to read this film.
pub fn started(name: &str) { let mut a = ASKED.hold(); a.0 += 1; a.1 = short(name); }
/// How many films were started, and the name of the last.
pub fn asked() -> (u32, String) { ASKED.hold().clone() }
pub fn short(name: &str) -> String { name.rsplit(['/', '\\']).next().unwrap().split(['.', ';']).next().unwrap().to_ascii_lowercase() }
