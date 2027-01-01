//! The memory card in slot 1, kept as a plain folder on the computer. Answers have the form the console's library expects.
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::UNIX_EPOCH;
pub const CAPACITY: u32 = 8000; // KB free on a new card
pub const OK: i32 = 0;
pub const CHANGED: i32 = -1;
pub const FULL: i32 = -3;
pub const NO_ENTRY: i32 = -4;
pub const DENIED: i32 = -5;
pub const NOT_EMPTY: i32 = -6;
pub const TOO_MANY: i32 = -7;
struct File { path: String, data: Vec<u8>, at: usize, writes: bool, dirty: bool }
/// A directory entry as the console's library lays it out.
pub type Entry = [u8; 64];
pub struct MemoryCard { root: String, here: String, files: BTreeMap<i32, File>, found: Vec<Entry>, given: usize, known: bool }
fn kb(bytes: u64) -> u32 { bytes.div_ceil(1024) as u32 }
fn matches(p: &[u8], s: &[u8]) -> bool {
    match p.split_first() { None => s.is_empty(), Some((b'*', r)) => (0..=s.len()).any(|i| matches(r, &s[i..])), Some((c, r)) => s.first().is_some_and(|x| *c == b'?' || c == x) && matches(r, &s[1..]) }
}
/// Year, month, day of a day counted from 1970.
pub fn date(days: i64) -> (i64, u8, u8) { let z = days + 719468; let era = z.div_euclid(146097); let d = z.rem_euclid(146097); let y = (d - d / 1460 + d / 36524 - d / 146096) / 365; let n = d - (365 * y + y / 4 - y / 100); let m = (5 * n + 2) / 153; (y + era * 400 + (m >= 10) as i64, if m < 10 { m + 3 } else { m - 9 } as u8, (n - (153 * m + 2) / 5 + 1) as u8) }
fn describe(path: &str, name: &str) -> Option<Entry> {
    let st = fs::metadata(path).ok()?; if name.len() > 31 { return None; }
    let t = st.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64) + 9 * 3600; // the console counts in Japanese time
    let (y, mo, d) = date(t.div_euclid(86400)); let s = t.rem_euclid(86400); let when = [0, (s % 60) as u8, (s / 60 % 60) as u8, (s / 3600) as u8, d, mo, y as u8, (y >> 8) as u8];
    let mut e = [0; 64]; e[..8].copy_from_slice(&when); e[8..16].copy_from_slice(&when); if !st.is_dir() { e[16..20].copy_from_slice(&(st.len() as u32).to_le_bytes()); } e[20..22].copy_from_slice(&(if st.is_dir() { 0x8427u16 } else { 0x8497 }).to_le_bytes()); e[32..32 + name.len()].copy_from_slice(name.as_bytes()); Some(e)
}
impl MemoryCard {
    pub fn new(folder: String) -> MemoryCard { MemoryCard { root: folder, here: "/".into(), files: BTreeMap::new(), found: vec![], given: 0, known: false } }
    pub fn present(&self) -> bool { !self.root.is_empty() }
    fn full(&self, name: &str) -> String { if name.starts_with('/') { name.into() } else { format!("{}{}{name}", self.here, if self.here.ends_with('/') { "" } else { "/" }) } }
    /// Path on the computer; `None` if the name is not acceptable.
    fn host(&self, name: &str) -> Option<String> {
        let mut out = Path::new(&self.root).canonicalize().unwrap_or_else(|_| Path::new(&self.root).to_path_buf());
        for s in self.full(name).split('/').filter(|s| !s.is_empty() && *s != ".") {
            if s == ".." || s.len() > 31 || s.bytes().any(|c| c < 32) { return None; }
            out.push(s);
            if fs::symlink_metadata(&out).is_ok_and(|m| m.file_type().is_symlink()) { return None; }
        }
        Some(out.to_string_lossy().into_owned())
    }
    /// `CHANGED` the first time, then `OK`; and the free space in KB.
    pub fn info(&mut self) -> (i32, u32) {
        fn size(p: &Path) -> u32 { fs::read_dir(p).map_or(0, |d| d.flatten().map(|e| { let p = e.path(); let dir = e.file_type().is_ok_and(|t| t.is_dir()); 1 + if dir { 1 + size(&p) } else { fs::metadata(&p).map_or(1, |m| kb(m.len())) } }).sum()) }
        let _ = fs::create_dir_all(&self.root); let free = CAPACITY.saturating_sub(size(Path::new(&self.root))); let first = !std::mem::replace(&mut self.known, true); (if first { CHANGED } else { OK }, free)
    }
    /// Flags: 1 read, 2 write, 0x40 new folder, 0x200 create.
    pub fn open(&mut self, name: &str, flags: u32) -> i32 {
        let Some(p) = self.host(name) else { return NO_ENTRY }; let path = Path::new(&p); let there = path.exists(); let parent = path.parent().is_some_and(|d| d.is_dir());
        if flags & 0x40 != 0 { return if there || !parent { NO_ENTRY } else if fs::create_dir(path).is_ok() { OK } else { DENIED }; }
        if if there { !path.is_file() } else { flags & 0x200 == 0 || !parent } { return NO_ENTRY; }
        let fd = (0..).find(|fd| !self.files.contains_key(fd)).unwrap_or(0); if fd > 2 { return TOO_MANY; }
        let data = if there { match fs::read(path) { Ok(d) => d, Err(_) => return DENIED } } else { vec![] };
        let mut f = File { path: p, data, at: 0, writes: flags & 2 != 0, dirty: !there }; let r = f.store(); if r != OK { return r; } self.files.insert(fd, f); fd
    }
    pub fn flush(&mut self, fd: i32) -> i32 { self.files.get_mut(&fd).map_or(NO_ENTRY, File::store) }
    pub fn close(&mut self, fd: i32) -> i32 { self.files.remove(&fd).map_or(NO_ENTRY, |mut f| f.store()) }
    pub fn seek(&mut self, fd: i32, offset: i32, origin: u32) -> i32 { self.files.get_mut(&fd).map_or(NO_ENTRY, |f| { let from = match origin { 1 => f.at, 2 => f.data.len(), _ => 0 } as i64; f.at = (offset as i64 + from).clamp(0, f.data.len() as i64) as usize; f.at as i32 }) }
    pub fn read(&mut self, fd: i32, n: u32) -> Result<Vec<u8>, i32> { let f = self.files.get_mut(&fd).ok_or(NO_ENTRY)?; let end = f.data.len().min(f.at + n as usize); let d = f.data[f.at..end].to_vec(); f.at = end; Ok(d) }
    pub fn write(&mut self, fd: i32, p: &[u8]) -> i32 {
        let Some(f) = self.files.get_mut(&fd) else { return NO_ENTRY }; if !f.writes { return DENIED; } let end = f.at + p.len(); if end > CAPACITY as usize * 1024 { return FULL; }
        if end > f.data.len() { f.data.resize(end, 0); } f.data[f.at..end].copy_from_slice(p); f.at = end; f.dirty = true; p.len() as i32
    }
    pub fn read_at(&mut self, name: &str, offset: u32, n: u32) -> Result<Vec<u8>, i32> { let f = self.open(name, 1); if f < 0 { return Err(f); } self.seek(f, offset as i32, 0); let r = self.read(f, n); self.close(f); r }
    pub fn write_at(&mut self, name: &str, p: &[u8], offset: u32) -> i32 {
        let f = self.open(name, 2); if f < 0 { return f; } if let Some(x) = self.files.get_mut(&f) { if x.data.len() < offset as usize && offset <= CAPACITY * 1024 { x.data.resize(offset as usize, 0); } }
        self.seek(f, offset as i32, 0); let r = self.write(f, p); let c = self.close(f); if c < 0 { c } else { r }
    }
    pub fn remove(&mut self, name: &str) -> i32 {
        let Some(p) = self.host(name).filter(|p| *p != self.root && Path::new(p).exists()) else { return NO_ENTRY }; let dir = Path::new(&p).is_dir(); if dir && fs::read_dir(&p).is_ok_and(|mut d| d.next().is_some()) { return NOT_EMPTY; }
        if if dir { fs::remove_dir(&p) } else { fs::remove_file(&p) }.is_ok() { OK } else { DENIED }
    }
    pub fn rename(&mut self, name: &str, to: &str) -> i32 {
        let Some(p) = self.host(name).filter(|p| *p != self.root && !to.contains('/') && Path::new(p).exists()) else { return NO_ENTRY }; let f = self.full(name); let dir = &f[..f.rfind('/').map_or(0, |i| i + 1)];
        match self.host(&format!("{dir}{to}")) { Some(q) if !Path::new(&q).exists() => if fs::rename(p, q).is_ok() { OK } else { DENIED }, _ => NO_ENTRY }
    }
    /// Current folder.
    pub fn change(&mut self, name: &str) -> i32 { if !self.host(name).is_some_and(|p| Path::new(&p).is_dir()) { return NO_ENTRY; } self.here = self.full(name); OK }
    pub fn find(&self, name: &str) -> Option<Entry> { let p = self.host(name)?; describe(&p, &p[p.rfind('/')? + 1..]) }
    pub fn list(&mut self, pattern: &str, more: bool, most: u32) -> Result<Vec<Entry>, i32> {
        if !more {
            self.found.clear(); self.given = 0; let f = self.full(pattern); let (dir, mask) = f.split_at(f.rfind('/').map_or(0, |i| i + 1)); let dir = self.host(dir).filter(|d| Path::new(d).is_dir()).ok_or(NO_ENTRY)?;
            let mut names: Vec<String> = fs::read_dir(&dir).map(|d| d.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| !n.contains('~')).collect()).unwrap_or_default(); names.sort();
            for (path, n) in [(dir.clone(), ".".to_string()), (dir.clone(), "..".into())].into_iter().chain(names.into_iter().map(|n| (format!("{dir}/{n}"), n))) { if matches(mask.as_bytes(), n.as_bytes()) { self.found.extend(describe(&path, &n)); } }
        }
        let end = self.found.len().min(self.given + most as usize); let out = self.found[self.given..end].to_vec(); self.given = end; Ok(out)
    }
}
impl File {
    /// Written beside, then put in place in one step: a crash never leaves half a file.
    fn store(&mut self) -> i32 {
        if !self.dirty { return OK; } let t = format!("{}.part~", self.path);
        let done = fs::File::create(&t).and_then(|mut h| { h.write_all(&self.data)?; h.sync_all() }).and_then(|_| fs::rename(&t, &self.path)); if done.is_err() { let _ = fs::remove_file(&t); return DENIED; } self.dirty = false; OK
    }
}
#[cfg(unix)]
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_paths_do_not_follow_symlinks() {
        use std::os::unix::fs::symlink;
        let d = std::env::temp_dir().join(format!("card-links-{}", std::process::id())); let root = d.join("card"); let outside = d.join("outside");
        fs::create_dir_all(&root).unwrap(); fs::create_dir_all(&outside).unwrap(); fs::write(outside.join("save"), "keep").unwrap();
        symlink(&outside, root.join("link")).unwrap(); symlink(outside.join("save"), root.join("save-link")).unwrap();
        let mut card = MemoryCard::new(root.to_string_lossy().into_owned());
        assert_eq!(card.open("/link/save", 0x202), NO_ENTRY); assert_eq!(card.open("/save-link", 1), NO_ENTRY);
        assert_eq!(fs::read_to_string(outside.join("save")).unwrap(), "keep"); fs::remove_dir_all(&d).unwrap();
    }
}
