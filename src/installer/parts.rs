//! What an installer carries behind its own program, written there by tools/cross/join.py. The one for the old Windows (32 bits, DirectX 9.0c): the setup files
//! of Microsoft that such computers may lack, which may also lie in a folder named Microsoft, beside it. Those for Linux, for today's Windows (64 bits, Vulkan) and for macOS: ffmpeg (see ffmpeg.rs).
//! On a Mac nothing may follow a program: what is carried is a file of its own in the application, Contents/Resources/parts.
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
const MARK: &[u8; 8] = b"JAKXPART";
/// The folder beside the installer.
pub const BESIDE: &str = "Microsoft";
/// What an old computer may have to be given first.
#[derive(Clone, PartialEq, Debug)]
pub enum Lack { DirectX, /// Windows 2000 before its last service pack; the language of that Windows, as Microsoft's files name it.
    Pack(&'static str) }
impl Lack {
    pub fn name(&self) -> &'static str { match self { Lack::DirectX => "DirectX 9.0c", Lack::Pack(_) => "Windows 2000 Service Pack 4" } }
    /// Microsoft's file, as it is best known. DirectX: the last one that Windows 2000 takes too.
    pub fn file(&self) -> String { match self { Lack::DirectX => "directx_feb2010_redist.exe".into(), Lack::Pack(l) => format!("W2KSP4_{l}.EXE") } }
    fn is(&self, name: &str, old: bool) -> bool { let n = name.to_lowercase(); match self { Lack::DirectX => n.starts_with("directx") && n.ends_with("redist.exe") && !(old && n.contains("jun2010")), Lack::Pack(_) => n == self.file().to_lowercase() } }
}
/// One of them: a file of its own, or a piece of the installer.
#[derive(Clone, PartialEq, Debug)]
pub struct Part { file: PathBuf, pub name: String, at: u64, len: u64 }
fn read(f: &File, at: u64, n: usize) -> io::Result<Vec<u8>> { let mut b = vec![0; n]; crate::sys::read_at(f, &mut b, at)?; Ok(b) }
/// What a program carries: where its own part ends, then the pieces.
fn list(p: &Path) -> io::Result<(u64, Vec<Part>)> {
    let f = File::open(p)?; let size = f.metadata()?.len(); if size < 12 { return Ok((size, vec![])); } let end = read(&f, size - 12, 12)?; if &end[4..] != MARK { return Ok((size, vec![])); }
    let n = u32::from_le_bytes(end[..4].try_into().unwrap()) as u64; if n > 1 << 20 || n + 12 > size { return Err(io::ErrorKind::InvalidData.into()); } let t = String::from_utf8_lossy(&read(&f, size - 12 - n, n as usize)?).into_owned(); // one line for each: where, how long, its name
    let all: Vec<Part> = t.lines().filter_map(|l| { let mut w = l.splitn(3, ' '); let (at, len, name) = (w.next()?.parse().ok()?, w.next()?.parse().ok()?, w.next()?); (at + len <= size).then(|| Part { file: p.into(), name: name.into(), at, len }) }).collect(); Ok((all.iter().map(|p| p.at).min().unwrap_or(size), all))
}
/// This program, without what it carries: what is put beside the game.
pub fn own_program() -> io::Result<Vec<u8>> { let me = std::env::current_exe()?; let (n, _) = list(&me)?; read(&File::open(&me)?, 0, n as usize) }
/// How large that is.
pub fn own_size() -> u64 { std::env::current_exe().and_then(|me| Ok(list(&me)?.0)).unwrap_or(0) }
/// Microsoft's file for this, if the installer has it. `old`: for Windows 2000.
pub fn for_lack(l: &Lack, old: bool) -> Option<Part> { let me = std::env::current_exe().ok()?; list(&me).map(|l| l.1).unwrap_or_default().into_iter().find(|p| l.is(&p.name, old)).or_else(|| beside(&me.parent()?.join(BESIDE), l, old)) }
fn beside(d: &Path, l: &Lack, old: bool) -> Option<Part> { std::fs::read_dir(d).ok()?.flatten().find_map(|e| { let name = e.file_name().to_string_lossy().into_owned(); let len = e.metadata().ok().filter(|m| m.is_file())?.len(); l.is(&name, old).then(|| Part { file: e.path(), name, at: 0, len }) }) }
/// What this installer carries under that name.
pub fn named(name: &str) -> Option<Part> { let me = std::env::current_exe().ok()?; let from = if cfg!(target_os = "macos") { me.parent()?.parent()?.join("Resources/parts") } else { me }; list(&from).ok()?.1.into_iter().find(|p| p.name == name) }
impl Part {
    pub fn size(&self) -> u64 { self.len }
    pub fn read(&self, at: u64, n: usize) -> io::Result<Vec<u8>> { if at + n as u64 > self.len { return Err(io::ErrorKind::UnexpectedEof.into()); } read(&File::open(&self.file)?, self.at + at, n) }
    /// Written as a file of its own.
    pub fn put(&self, to: &Path) -> io::Result<()> { let (from, out) = (File::open(&self.file)?, File::create(to)?); let mut b = vec![0u8; 1 << 20]; let mut at = 0; while at < self.len { let n = (self.len - at).min(1 << 20) as usize; crate::sys::read_at(&from, &mut b[..n], self.at + at)?; crate::sys::write_at(&out, &b[..n], at)?; at += n as u64; } out.sync_all() }
}
const AT_WORK: &str = "jakx-microsoft-";
const WORK_LOCK: &str = "lock";
/// Removes a folder and all it holds, by the oldest means there are: Rust's own way asks Windows for what it only knows since Vista. Links are not followed.
fn erase_contents(d: &Path, keep_lock: bool) -> io::Result<()> {
    for e in std::fs::read_dir(d)?.flatten() {
        let (p, t) = (e.path(), e.file_type()?); if keep_lock && e.file_name().to_string_lossy() == WORK_LOCK { continue; } if t.is_dir() { erase_folder(&p)?; continue; } if std::fs::remove_file(&p).is_ok() { continue; } if t.is_symlink() { std::fs::remove_dir(&p).or_else(|_| std::fs::remove_file(&p))?; continue; }
        let mut m = e.metadata()?.permissions(); #[allow(clippy::permissions_set_readonly_false)] m.set_readonly(false); let _ = std::fs::set_permissions(&p, m); let mut r = std::fs::remove_file(&p); for _ in 0..10 { if r.is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(200)); r = std::fs::remove_file(&p); } r?; // a program just ended may still be held
    }
    Ok(())
}
pub fn erase_folder(d: &Path) -> io::Result<()> { erase_contents(d, false)?; std::fs::remove_dir(d) }
/// Removes a stale work directory only when its lock is not held by another installer.
fn clean_work(d: &Path) {
    let lock_path = d.join(WORK_LOCK);
    if let Ok(lock) = File::options().write(true).open(&lock_path) {
        if lock.try_lock().is_err() { return; }
        if erase_contents(d, true).is_err() { return; }
        drop(lock); let _ = std::fs::remove_file(&lock_path); let _ = std::fs::remove_dir(d);
    } else { let _ = erase_folder(d); }
}
/// What a setup left that restarted the computer before this installer could clean up.
pub fn clean_old() { for e in std::fs::read_dir(crate::sys::cache()).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with(AT_WORK) && e.file_type().is_ok_and(|t| t.is_dir()) { clean_work(&e.path()); } } }
/// Lets Microsoft's own setup do its work, before the player's eyes: they read and accept its terms there.
pub fn supply(l: &Lack, part: &Part) -> io::Result<()> {
    let d = crate::sys::cache().join(format!("{AT_WORK}{}", std::process::id())); std::fs::create_dir_all(&d)?;
    let lock = File::options().write(true).create(true).open(d.join(WORK_LOCK))?; lock.try_lock().map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
    let r = run(l, part, &d); drop(lock); if let Err(e) = erase_folder(&d) { eprintln!("[parts] {}: {e}", d.display()); } r
}
fn run(l: &Lack, part: &Part, d: &Path) -> io::Result<()> {
    let p = d.join(&part.name); part.put(&p)?; let mut c = std::process::Command::new(&p); if *l == Lack::DirectX { // it first only unpacks what it holds
        let to = d.join("files"); std::fs::create_dir_all(&to)?; #[cfg(windows)] std::os::windows::process::CommandExt::raw_arg(&mut c, format!("/Q /T:\"{}\"", to.display())); #[cfg(not(windows))] c.arg(&to); c.status()?; c = std::process::Command::new(to.join("DXSETUP.exe")); } c.status().map(|_| ())
}
