//! ffmpeg, which makes the high definition films: the installers for Linux, for Windows (64 bits) and for macOS carry it, so that nothing has to be fetched.
//! It is one build of ffmpeg.org's last stable version, chosen and packed by tools/ffmpeg/prepare.py, in parts that are unpacked side by side.
use super::{STOPPED, disc::Sum, parts::{self, Part}, pictures::inflate, words};
use crate::films::convert;
use std::{fs, io::Write, path::Path, sync::OnceLock};
pub const VERSION: &str = "9.1";
/// The state of its source code this one was made from: that of the version itself for the Mac's, a few corrections later for the others.
pub const SOURCE: &str = if cfg!(target_os = "macos") { "n9.1" } else { "8012bd6348" };
/// The names of what is carried: the program, and its licence, which goes with it wherever it is put.
const NAME: &str = "ffmpeg";
const LICENCE: (&str, &str) = ("ffmpeg-licence", "ffmpeg/LICENSE.txt");
/// The one this installer carries, and how large it is once unpacked.
fn carried() -> Option<&'static (Part, u64)> { static ONE: OnceLock<Option<(Part, u64)>> = OnceLock::new(); ONE.get_or_init(|| { let p = parts::named(NAME)?; let n = u64::from_le_bytes(p.read(0, 8).ok()?.try_into().ok()?); Some((p, n)) }).as_ref() }
pub fn there() -> bool { carried().is_some() }
/// What it takes while the films are made; all of it is given back afterwards.
pub fn room() -> u64 { carried().map_or(0, |c| c.1 + (1 << 20)) }
/// The files it is made of, beside the game.
pub const FILES: [&str; 2] = [convert::TOOL, LICENCE.1];
/// Takes away what is only there for a while, from this installer or from a former one.
pub fn clean(folder: &Path) { let d = folder.join("ffmpeg"); for f in ["new", "ffmpeg.tar.xz", "ffmpeg.tar.xz.part", "ffmpeg.zip", "ffmpeg.zip.part"] { let _ = fs::remove_file(d.join(f)); } let _ = fs::remove_dir(d); }
/// Puts it beside the game's program, which looks there first.
pub fn install(folder: &Path, stop: &dyn Fn() -> bool, said: &mut dyn FnMut(f32, String)) -> Result<(), String> { let Some((p, _)) = carried() else { return Err(words::FFMPEG_DEAD.now().into()) }; let r = put(p, folder, stop, said); clean(folder); if let Some(l) = parts::named(LICENCE.0) && r.is_ok() { let _ = l.put(&folder.join(LICENCE.1)); } r }
fn put(p: &Part, folder: &Path, stop: &dyn Fn() -> bool, said: &mut dyn FnMut(f32, String)) -> Result<(), String> {
    const TOGETHER: usize = 4; let to = folder.join(convert::TOOL); let new = folder.join("ffmpeg/new"); let wrong = |e: std::io::Error| super::trouble(&new, e); let bad = || words::NOT_UNPACKED.now().to_string(); let number = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    fs::create_dir_all(new.parent().unwrap()).map_err(wrong)?; let mut o = fs::File::create(&new).map_err(wrong)?; let head = p.read(0, 12).map_err(|_| bad())?; let (size, wanted) = (u64::from_le_bytes(head[..8].try_into().unwrap()), number(&head, 8)); let (mut at, mut done, mut sum) = (12, 0, Sum::default());
    while done < size {
        if stop() { return Err(STOPPED.into()); } let mut some = vec![]; while some.len() < TOGETHER && at < p.size() { let h = p.read(at, 8).map_err(|_| bad())?; let n = number(&h, 0) as usize; if n > 64 << 20 { return Err(bad()); } some.push((p.read(at + 8, n).map_err(|_| bad())?, number(&h, 4) as usize)); at += 8 + n as u64; } if some.is_empty() { return Err(bad()); }
        let plain: Vec<Option<Vec<u8>>> = std::thread::scope(|s| { let v: Vec<_> = some.iter().map(|(b, n)| s.spawn(move || inflate(b).filter(|d| d.len() == *n))).collect(); v.into_iter().map(|t| t.join().ok().flatten()).collect() });
        for d in plain { let d = d.ok_or_else(bad)?; sum.add(&d); o.write_all(&d).map_err(wrong)?; done += d.len() as u64; } said(done as f32 / size.max(1) as f32, words::UNPACKING.now().into());
    }
    if sum.end() != wanted { return Err(bad()); } o.sync_all().map_err(wrong)?; drop(o); crate::sys::may_run(&new, true).map_err(wrong)?; let _ = fs::remove_file(&to); fs::rename(&new, &to).map_err(wrong)?; if convert::works(&to, &["-version"]) { Ok(()) } else { let _ = fs::remove_file(&to); Err(words::FFMPEG_DEAD.now().into()) }
}
