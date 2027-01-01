//! Read-only view of the user's own disc image. Nothing is ever extracted to disk.
use super::{ahead::Ahead, storage::Storage};
use crate::stop;
use crate::sys;
/// `ahead`: who reads it before the game does; without it, it is read as it is looked at.
/// `file`: where the system cannot show five gigabytes at once (32 bits), parts are read when they are asked for.
pub struct Iso { base: *const u8, size: u64, file: Option<std::fs::File>, ahead: Option<Ahead> }
/// A part of the disc: shown in place, or a copy.
pub type Part<'a> = std::borrow::Cow<'a, [u8]>;
/// Folders whose files the game loads whole. They lie together at the head of the disc.
const LOADED: [&str; 6] = ["DRIVERS/", "RES/", "CGO/", "TEXT/", "DGO/", "SBK/"];
unsafe impl Send for Iso {}
unsafe impl Sync for Iso {}
fn rd32(p: &[u8], o: usize) -> u32 { u32::from_le_bytes(p[o..o + 4].try_into().unwrap()) }
impl Iso {
    pub fn open(path: &str) -> Iso {
        let f = std::fs::File::open(path).unwrap_or_else(|e| stop!("cannot open ISO: {path} ({e})"));
        let size = f.metadata().map(|m| m.len()).unwrap_or(0);
        if size < 17 * 2048 { stop!("not an ISO image"); }
        let wide = size_of::<usize>() == 8; let m = if wide { sys::view(&f, size as usize) } else { std::ptr::null() };
        if m.is_null() && wide { stop!("cannot map ISO"); }
        let iso = Iso { base: m, size, file: (!wide).then_some(f), ahead: None };
        if &iso.at(16 * 2048, 2048)[1..6] != b"CD001" { stop!("ISO9660 descriptor missing"); }
        iso
    }
    /// The same for the game itself: read ahead, in the way that suits the drive it is on.
    pub fn open_for_play(path: &str) -> Iso {
        let mut iso = Iso::open(path); let from = Storage::of(std::path::Path::new(path)); let all: Vec<(String, std::ops::Range<u64>)> = iso.places().into_iter().map(|(n, at, len)| (n, at as u64 * 2048..at as u64 * 2048 + len as u64)).collect();
        let first = all.iter().filter(|f| LOADED.iter().any(|d| f.0.starts_with(d))).map(|f| f.1.end).max().unwrap_or(0).min(600 << 20); let streams: Vec<_> = all.iter().filter(|f| f.1.start >= first && !f.0.ends_with(".M2V") && !f.0.ends_with(".PAL")).map(|f| f.1.clone()).collect();
        let free = sys::free_memory(); let link = Storage::link(std::path::Path::new(path)).map_or(String::new(), |l| format!(" at {} megabits per second{}", l.megabits, if l.held_back { ", which could do better in a USB 3 socket" } else { "" })); eprintln!("[disc] on a drive of this kind: {}{link}, {} MB of memory free", from.name(), free >> 20);
        if free > 1 << 30 && !crate::core::stop::env_on("PS2RT_NOT_AHEAD") && let Ok(f) = std::fs::File::open(path) { iso.ahead = Some(Ahead::new(path.into(), f, iso.size, from, first, &streams, if from.portable() { free / 2 } else { free / 3 })); } iso
    }
    fn at(&self, at: u64, n: usize) -> Part<'_> {
        if at > self.size || n as u64 > self.size - at { stop!("ISO read out of range"); } if let Some(a) = &self.ahead { a.need(at, n); if let Some(k) = a.kept(at, n) { return Part::Borrowed(k); } }
        if let Some(f) = &self.file { let mut b = vec![0; n]; if let Err(e) = sys::read_at(f, &mut b, at) { stop!("cannot read the disc image: {e}"); } return Part::Owned(b); } Part::Borrowed(unsafe { std::slice::from_raw_parts(self.base.add(at as usize), n) })
    }
    pub fn sectors(&self, lba: u32, count: u32) -> Part<'_> { self.at(lba as u64 * 2048, count as usize * 2048) }
    fn dir(&self, mut lba: u32, mut len: u32, mut visit: impl FnMut(&[u8], u32, u32, bool) -> bool) -> Option<(u32, u32, bool)> {
        let data = &*self.sectors(lba, len.div_ceil(2048)); let mut o = 0usize;
        while o + 33 < len as usize {
            let n = data[o] as usize;
            if n == 0 { o = (o / 2048 + 1) * 2048; continue; }
            let nl = data[o + 32] as usize;
            if n < 34 || nl + 33 > n || o + n > data.len() { stop!("corrupt ISO directory"); }
            let name = &data[o + 33..o + 33 + nl]; let name = &name[..name.iter().position(|&c| c == b';').unwrap_or(nl)];
            let (l, s, d) = (rd32(data, o + 2), rd32(data, o + 10), data[o + 25] & 2 != 0);
            if visit(name, l, s, d) { lba = l; len = s; return Some((lba, len, d)); }
            o += n;
        }
        None
    }
    fn root(&self) -> (u32, u32) { let r = &self.at(16 * 2048 + 156, 16)[..]; (rd32(r, 2), rd32(r, 10)) }
    /// Where a file lies: first sector and size.
    fn place(&self, path: &str) -> Option<(u32, u32)> {
        let path = path.replace('\\', "/").to_ascii_uppercase(); let path = path.split(';').next().unwrap_or("");
        let (mut lba, mut len) = self.root(); let mut dir = true;
        for want in path.split('/').filter(|s| !s.is_empty()) {
            if !dir { return None; }
            (lba, len, dir) = self.dir(lba, len, |name, _, _, _| name == want.as_bytes())?;
        }
        (!dir).then_some((lba, len))
    }
    pub fn find(&self, path: &str) -> Option<Part<'_>> { let (lba, len) = self.place(path)?; Some(self.at(lba as u64 * 2048, len as usize)) }
    pub fn len_of(&self, path: &str) -> Option<usize> { self.place(path).map(|p| p.1 as usize) }
    /// A part of a file, less if it ends before; the rest is not read.
    pub fn part(&self, path: &str, from: usize, most: usize) -> Option<Part<'_>> {
        let (lba, len) = self.place(path)?; let len = len as usize; let from = from.min(len); let n = most.min(len - from); Some(self.at(lba as u64 * 2048 + from as u64, n))
    }
    /// Every file of the disc.
    pub fn files(&self) -> Vec<String> { self.places().into_iter().map(|p| p.0).collect() }
    fn places(&self) -> Vec<(String, u32, u32)> {
        let mut out = vec![]; let r = self.root(); let mut todo = vec![(String::new(), r.0, r.1)];
        while let Some((at, lba, len)) = todo.pop() {
            self.dir(lba, len, |name, l, s, d| {
                if name.len() > 1 || name.first().is_some_and(|&c| c > 1) { let p = format!("{at}{}", String::from_utf8_lossy(name)); if d { todo.push((p + "/", l, s)); } else { out.push((p, l, s)); } }
                false
            });
        }
        out
    }
}
impl Drop for Iso { fn drop(&mut self) { if !self.base.is_null() { sys::close_view(self.base, self.size as usize); } } }
