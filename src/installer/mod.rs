//! The installer: this very program, started under a name that says so. It asks for the player's own disc, copies it, puts itself
//! beside it and sets the game up for the computer. Nothing of the game nor of the console is in it.
pub mod browse;
pub mod disc;
pub mod disks;
pub mod drive;
pub mod early;
pub mod h264;
pub mod ffmpeg;
pub mod machine;
pub mod network;
pub mod pads;
pub mod parts;
pub mod pictures;
pub mod ride;
pub mod screens;
pub mod text;
pub mod trial;
pub mod words;
use crate::films::{Kind, convert};
use crate::video::rebuild::Maker;
use crate::core::{iso::Iso, stop::{env, guard}, storage::Storage};
use crate::game::{icon, language::{self, Language}};
use crate::settings::Settings;
use crate::sys::{self, setup::{self, PLAY, PROGRAM}};
use disc::Seen;
use words::{Text, giga, mega};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
/// An error that is none: the player stopped it.
pub const STOPPED: &str = "stopped";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What the films made again take, about: 46 minutes and a half in all. On a Mac so many bits per second are asked for (see convert.rs), more than the others need.
pub fn films_size(k: Kind) -> u64 { match k { Kind::H265 if cfg!(target_os = "macos") => 6_600_000_000, Kind::H265 => 5_440_000_000, Kind::H264 => 9_300_000_000 } }
/// Lists what was installed, so that only that is ever removed.
const LIST: &str = "installation.txt";
const IMAGE: &str = "JAKX.iso";
pub fn in_container() -> bool { Path::new("/run/.containerenv").exists() && Command::new("sh").args(["-c", "command -v distrobox-host-exec"]).stdout(Stdio::null()).status().is_ok_and(|s| s.success()) }
/// A program of the desktop, reached from inside a container too.
pub fn host(program: &str) -> Command { let mut c = if in_container() { let mut c = Command::new("distrobox-host-exec"); c.arg(program); c } else { Command::new(program) }; c.stdin(Stdio::null()).stderr(Stdio::null()); c }
/// Where to propose to install: where it already is, otherwise the player's folder of games.
pub fn proposed() -> PathBuf { setup::shortcut().filter(|f| installed(f)).unwrap_or_else(setup::proposed) }
/// The language to begin with: English until the player chooses; to uninstall, or without questions, the one chosen before.
pub fn proposed_language(before: bool) -> Language {
    if !before { return language::LANGUAGES[0]; }
    let t = fs::read_to_string(Settings::place()).unwrap_or_default(); let own = t.lines().filter_map(|l| l.split('#').next()?.split_once('=')).find(|(n, _)| n.trim() == "langue"); own.and_then(|(_, v)| language::named(v.trim())).unwrap_or(language::LANGUAGES[0])
}
/// What the disc has in it.
pub fn spoken(l: &Language) -> &'static str { if l.voices.is_some() { &words::WITH_VOICES } else { &words::WITHOUT_VOICES }.now() }
pub fn installed(folder: &Path) -> bool { folder.join(LIST).is_file() && folder.join(PROGRAM).is_file() }
/// Reads the version recorded in the first line of installation.txt.
pub fn installed_version(folder: &Path) -> Option<String> {
    let first = fs::read_to_string(folder.join(LIST)).ok()?.lines().next()?.trim_start().to_string();
    let pos = first.find("version ")? + "version ".len();
    let version = first[pos..].split(|c: char| c == ':' || c.is_whitespace()).next()?.trim();
    (!version.is_empty()).then(|| version.to_string())
}
/// The first folder of this path that exists.
fn existing(p: &Path) -> PathBuf { p.ancestors().find(|a| a.is_dir()).unwrap_or(Path::new("/")).into() }
pub fn free_room(p: &Path) -> u64 { sys::room(&existing(p)) }
/// The high definition films are always made, with the installer's own ffmpeg or the computer's; or why they are not.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Films { Yes(Kind), Own(Kind), #[default] No, NoTool, NoCard, NoRoom }
impl Films { /// The same, once the room is known.
    pub fn into(self, folder: &Path, size: u64, dlss: Option<network::Driver>) -> Films { if self.kind().is_some() && !films_fit(folder, size, self, dlss) { Films::NoRoom } else { self } }
    pub fn kind(self) -> Option<Kind> { if let Films::Yes(k) | Films::Own(k) = self { Some(k) } else { None } }
    fn tool(self) -> bool { matches!(self, Films::Own(_)) }
    /// What to tell the player before it begins.
    pub fn said(self) -> Vec<String> { let mut v = vec![]; if self.kind() == Some(Kind::H264) { v.push(words::FILMS_H264.now().into()); } v } }
/// What the player wants.
#[derive(Clone)]
pub struct Plan { pub source: PathBuf, pub folder: PathBuf, pub shortcut: bool, pub films: Films, pub dlss: Option<network::Driver>, pub language: Language, pub settings: Vec<(&'static str, String)>, pub early: Option<std::sync::Arc<early::Early>> } // dlss: the driver to suit
/// What must still be written in the chosen folder, and in the player's own (the films).
pub fn needed(folder: &Path, size: u64, films: Films, dlss: Option<network::Driver>) -> (u64, u64) {
    let have = |p: PathBuf| fs::metadata(p).map_or(0, |m| m.len()); let there: u64 = fs::read_dir(crate::films::folder()).into_iter().flatten().flatten().filter_map(|e| Some(e.metadata().ok()?.len())).sum();
    (if have(folder.join(IMAGE)) == size { 0 } else { size.saturating_sub(early::held(folder)) } + MARGIN + parts_of(0, films, dlss).iter().filter(|p| p.0 != Share::Films).map(|p| p.1).sum::<u64>(), films.kind().map_or(0, |k| films_size(k).saturating_sub(there)))
}
/// Left free besides: the player's saves, and what the game keeps from one time to the next.
const MARGIN: u64 = 100 << 20;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Share { Disc, Films, Dlss, Ffmpeg, Program }
/// Everything that is written, and how much each takes: the game, the films made again, the library that rebuilds pictures, the tool that makes the films (taken away afterwards), the program and its notes.
pub fn parts_of(size: u64, films: Films, dlss: Option<network::Driver>) -> Vec<(Share, u64)> {
    static OWN: std::sync::OnceLock<u64> = std::sync::OnceLock::new(); let own = *OWN.get_or_init(|| parts::own_size() + include_bytes!("../photos/credits.txt").len() as u64 + setup::files().iter().map(|f| f.1.len() as u64).sum::<u64>() + (32 << 10));
    let mut v = vec![(Share::Disc, size), (Share::Films, films.kind().map_or(0, films_size)), (Share::Dlss, dlss.and_then(|d| network::suitable(d).next()).map_or(0, |l| l.size)), (Share::Ffmpeg, if films.tool() { ffmpeg::room() } else { 0 }), (Share::Program, own)]; v.retain(|p| p.1 > 0); v
}
/// All that together, whatever is already there.
pub fn whole(size: u64, films: Films, dlss: Option<network::Driver>) -> u64 { parts_of(size, films, dlss).iter().map(|p| p.1).sum() }
/// The same in words, one after the other.
pub fn shares(size: u64, films: Films, dlss: Option<network::Driver>) -> String {
    let much = |n: u64| if n < 999_500_000 { mega(n as f64 / 1e6) } else { giga(n) };
    parts_of(size, films, dlss).into_iter().map(|(s, n)| match s { Share::Disc => words::SHARE_DISC.with(&[&much(n)]), Share::Films => words::SHARE_FILMS.with(&[&much(n)]), Share::Dlss => format!("{} {}", dlss.map_or(Maker::Nvidia, |d| d.0).short(), much(n)), Share::Ffmpeg => words::SHARE_FFMPEG.with(&[&much(n)]), Share::Program => words::SHARE_PROGRAM.with(&[&much(n)]) }).collect::<Vec<_>>().join(" + ")
}
/// Is the disc's copy already there, from a former installation?
pub fn kept(folder: &Path, size: u64) -> bool { installed(folder) && fs::metadata(folder.join(IMAGE)).is_ok_and(|m| m.len() == size) }
/// Why the game cannot go there.
pub fn refused(folder: &Path, size: u64, dlss: Option<network::Driver>) -> Option<String> {
    if !folder.is_absolute() || folder.components().any(|c| c == Component::ParentDir) || folder.parent().is_none() { return Some(words::FULL_PATH.now().into()); } if folder.exists() && !folder.is_dir() { return Some(words::IS_FILE.now().into()); }
    if !installed(folder) && fs::read_dir(folder).is_ok_and(|mut d| d.next().is_some()) { return Some(words::NOT_EMPTY.now().into()); } let near = existing(folder); if !sys::writable(&near) { return Some(words::NO_RIGHT.with(&[&near.to_string_lossy()])); } if size >> 32 != 0 && !sys::large_files(&near) { return Some(words::FAT.now().into()); }
    let (want, free) = (needed(folder, size, Films::No, dlss).0, free_room(folder)); (free < want).then(|| words::LACKING.with(&[&giga(free), &giga(want)]))
}
/// Is there room for the high definition films too?
pub fn films_fit(folder: &Path, size: u64, films: Films, dlss: Option<network::Driver>) -> bool {
    let (here, there) = needed(folder, size, films, dlss); let to = PathBuf::from(crate::films::folder()); let same = sys::same_drive(&existing(folder), &existing(&to)); let want = here + if same { there } else { 0 };
    free_room(folder) >= want && (same || free_room(&to) >= there)
}
/// The stages, in order, for the screens to list.
impl Plan { pub fn maker(&self) -> Maker { self.dlss.map_or(Maker::None, |d| d.0) } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage { Program, Disc, Settings, Dlss, Shortcut, Ffmpeg, Films }
impl Stage { pub fn title(self, whose: Maker) -> String { words::by(whose, match self { Stage::Program => &words::STAGE_PROGRAM, Stage::Disc => &words::STAGE_DISC, Stage::Settings => &words::STAGE_SETTINGS, Stage::Dlss => &words::STAGE_DLSS, Stage::Shortcut => &words::STAGE_SHORTCUT, Stage::Ffmpeg => &words::STAGE_FFMPEG, Stage::Films => &words::STAGE_FILMS }.now()) } }
pub fn stages(p: &Plan) -> Vec<Stage> { let mut v = vec![Stage::Program, Stage::Disc, Stage::Settings]; if p.dlss.is_some() { v.push(Stage::Dlss); } if p.shortcut { v.push(Stage::Shortcut); } if p.films.tool() { v.push(Stage::Ffmpeg); } if p.films.kind().is_some() { v.push(Stage::Films); } v }
pub type Say<'a> = dyn FnMut(Stage, f32, String) + 'a;
/// The files written so far, and what to undo if it goes wrong.
struct Work<'a> { p: &'a Plan, list: Vec<String>, new: bool, stop: &'a dyn Fn() -> bool }
fn trouble(p: &Path, e: std::io::Error) -> String { format!("{} : {}", p.display(), match e.kind() { _ if sys::drive_full(&e) => words::NO_MORE_ROOM.now().into(), std::io::ErrorKind::PermissionDenied => words::WRITE_REFUSED.now().into(), std::io::ErrorKind::ReadOnlyFilesystem => words::READ_ONLY.now().into(), _ => e.to_string() }) }
impl Work<'_> {
    /// Written aside then put in place, so that a game being played is not disturbed.
    fn put(&mut self, name: &str, data: &[u8], run: bool) -> Result<(), String> {
        let to = self.p.folder.join(name); let part = self.p.folder.join(format!("{name}.part")); if let Some(d) = to.parent() { fs::create_dir_all(d).map_err(|e| trouble(d, e))?; }
        fs::write(&part, data).and_then(|_| sys::may_run(&part, run)).and_then(|_| fs::rename(&part, &to)).map_err(|e| { let _ = fs::remove_file(&part); trouble(&to, e) })?; self.note(name); Ok(())
    }
    fn note(&mut self, name: &str) { if !self.list.iter().any(|n| n == name) { self.list.push(name.into()); } }
    fn keep_list(&mut self) -> Result<(), String> { self.note(LIST); let mut t = words::LIST_HEAD.with(&[VERSION]) + "\n"; for n in &self.list { t += n; t.push('\n'); } self.put(LIST, t.as_bytes(), false) }
    fn program(&mut self) -> Result<(), String> {
        let me = parts::own_program().map_err(|e| words::CANNOT_READ_ITSELF.with(&[&e.to_string()]))?; self.put(PROGRAM, &me, true)?; self.put("photo-credits.txt", include_bytes!("../photos/credits.txt").trim_ascii_start(), false)?;
        if !Command::new(self.p.folder.join(PROGRAM)).arg("version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) { return Err(words::NO_PROGRAMS.now().into()); }
        for (n, d, run) in setup::files() { self.put(n, &d, run)?; } let name = words::NOTE_NAME.now();
        for n in words::NOTE_NAME.all().iter().filter(|n| **n != name) { if self.list.iter().any(|l| l == n) { let _ = fs::remove_file(self.p.folder.join(n)); self.list.retain(|l| l != n); } } self.put(name, if crate::settings::OLD { words::note_simple(&sys::data()) } else { words::note(self.p.maker()) }.as_bytes(), false)?;
        self.keep_list()
    }
    fn disc(&mut self, said: &mut dyn FnMut(f32, String), notes: &mut Vec<String>) -> Result<(), String> {
        let to = self.p.folder.join(IMAGE); let part = self.p.folder.join(format!("{IMAGE}.part")); let gently = Storage::of(&self.p.folder).portable(); let open = |p: &Path| fs::File::open(p).map_err(|e| trouble(p, e));
        let mut speak = |what: &Text, f: f32, speed: f64| said(f, words::pace(what, 4.66e9 * (1.0 - f as f64), speed));
        if let Seen::Good(size) = disc::look(&to) && let from = disc::Disc(open(&to)?, size) && disc::copy(&from, None, false, self.stop, &mut |f, v| speak(&words::CHECKING_OLD, f, v))? == disc::WHOLE { self.note(IMAGE); return Ok(()); }
        if let Some(e) = &self.p.early { // copied ahead: moved, or copied again to another drive, and then checked
            let (sum, at) = e.wait(self.stop, &mut |f, v| speak(&words::COPYING, f, v))?; if fs::rename(&at, &part).is_err() {
                let from = disc::Disc(open(&at)?, fs::metadata(&at).map_err(|e| trouble(&at, e))?.len()); let file = fs::File::create(&part).map_err(|e| trouble(&part, e))?; let r = disc::copy(&from, Some(&file), gently, self.stop, &mut |f, v| speak(&words::MOVING, f, v)).and_then(|s| { said(1.0, words::LAST_DATA.now().into()); file.sync_all().map_err(|e| trouble(&part, e))?; if s == sum { Ok(()) } else { Err(words::MOVED_BADLY.now().into()) } }); if let Err(e) = r { drop(file); let _ = fs::remove_file(&part); return Err(e); }
            } return self.settle(sum, &part, &to, notes);
        }
        let from = disc::Original::open(&self.p.source, None, self.stop)?; let file = fs::OpenOptions::new().write(true).create(true).truncate(true).open(&part).map_err(|e| trouble(&part, e))?;
        let shared = !self.p.source.starts_with("/dev") && !disc::feigned(&self.p.source) && open(&self.p.source).is_ok_and(|f| disc::share(&f, &file)); let r = disc::copy(&from, (!shared).then_some(&file), gently, self.stop, &mut |f, v| speak(if shared { &words::CHECKING } else { &words::COPYING }, f, v)).and_then(|sum| { said(1.0, words::LAST_DATA.now().into()); file.sync_all().map_err(|e| trouble(&part, e))?; Ok(sum) });
        let sum = match r { Ok(s) => s, Err(e) => { drop(file); let _ = fs::remove_file(&part); return Err(e); } };
        self.settle(sum, &part, &to, notes)
    }
    /// The copy takes its place.
    fn settle(&mut self, sum: u32, part: &Path, to: &Path, notes: &mut Vec<String>) -> Result<(), String> { if sum != disc::WHOLE { notes.push(words::DIFFERS.with(&[&format!("{sum:08x}")])); } fs::rename(part, to).map_err(|e| trouble(to, e))?; self.note(IMAGE); Ok(()) }
    fn settings(&self, notes: &mut Vec<String>) {
        let place = Settings::place(); let had = Path::new(&place).exists(); let s = Settings::new(Some(place)); s.keep("langue", self.p.language.name); if had { notes.push(words::KEPT.now().into()); } else { for (n, v) in &self.p.settings { s.keep(n, v); } }
    }
    fn shortcut(&self) -> Result<(), String> {
        let iso = guard(|| Iso::open(&self.p.folder.join(IMAGE).to_string_lossy()))?; let d = iso.find(icon::FILE).ok_or(words::NO_ICON.now())?; setup::make_shortcut(&self.p.folder, &|s| icon::picture(&d, s))
    }
    fn films(&self, said: &mut dyn FnMut(f32, String)) -> Result<(), String> {
        let mut c = Command::new(self.p.folder.join(PROGRAM)); sys::apart(c.arg(self.p.folder.join(IMAGE)).arg("films")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()); let mut p = c.spawn().map_err(|e| e.to_string())?; let from = p.stderr.take().unwrap(); let (tell, told) = std::sync::mpsc::channel(); let mut last = String::new();
        std::thread::spawn(move || for l in BufReader::new(from).lines().map_while(Result::ok) { if tell.send(l).is_err() { break; } });
        loop {
            while let Ok(l) = told.recv_timeout(std::time::Duration::from_millis(50)) { if let Some((n, name)) = l.strip_prefix("[films]").and_then(|l| l.split_once('%')) && let Ok(n) = n.trim().parse::<f32>() { said(n / 100.0, words::FILM_DONE.with(&[name.replace("(already there)", "").trim()])); } else { last = l; } }
            if (self.stop)() { sys::stop_all(&mut p); let _ = p.wait(); clean_films(); return Err(words::FILMS_HALTED.now().into()); }
            if let Some(s) = p.try_wait().map_err(|e| e.to_string())? { return if s.success() { Ok(()) } else if s.code() == Some(convert::NO_WAY) { Err(words::no_films().into()) } else { Err(last.trim_start_matches("error: ").into()) }; }
        }
    }
}
/// Puts ffmpeg in place, unless every film is already there.
fn tool(w: &mut Work, said: &mut dyn FnMut(f32, String)) -> Result<(), String> {
    let folder = &w.p.folder; let kinds = if w.p.films.kind() == Some(Kind::H264) { &[Kind::H264][..] } else { &Kind::ALL }; if guard(|| convert::missing(&Iso::open(&folder.join(IMAGE).to_string_lossy()), kinds)) == Ok(false) { return Ok(()); }
    for n in ffmpeg::FILES { w.note(n); } w.keep_list()?; ffmpeg::install(folder, w.stop, said)
}
/// Once the films are made, or if it cannot make them, it has no use.
fn drop_tool(w: &mut Work) { if w.list.iter().any(|n| n == convert::TOOL) { for n in ffmpeg::FILES { let _ = fs::remove_file(w.p.folder.join(n)); } let _ = fs::remove_dir(w.p.folder.join(convert::TOOL).parent().unwrap()); w.list.retain(|n| !ffmpeg::FILES.contains(&n.as_str())); let _ = w.keep_list(); } }
fn clean_films() { for f in fs::read_dir(crate::films::folder()).into_iter().flatten().flatten() { if f.path().extension().is_some_and(|x| x == "part" || x == "glsl") { let _ = fs::remove_file(f.path()); } } }
/// Does it all; what the player should know at the end, or why it stopped. What is not essential only leaves a note. Stopped before the
/// game is ready, it leaves nothing behind.
fn clean_parts(folder: &Path) {
    let Ok(root) = folder.canonicalize() else { return };
    fn walk(dir: &Path, root: &Path) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
            let path = entry.path();
            if meta.file_type().is_symlink() { continue; }
            if meta.is_dir() { if path.starts_with(root) { walk(&path, root); } }
            else if path.extension().is_some_and(|e| e == "part") { let _ = fs::remove_file(path); }
        }
    }
    walk(&root, &root);
}

pub fn install(p: &Plan, stop: &dyn Fn() -> bool, said: &mut Say) -> Result<Vec<String>, String> {
    early::clean_old(); clean_parts(&p.folder); if p.folder.is_dir() { ffmpeg::clean(&p.folder); } if installed(&p.folder) || p.folder.is_dir() { for n in [IMAGE, PROGRAM, LIST].into_iter().chain(setup::files().iter().map(|f| f.0)) { let _ = fs::remove_file(p.folder.join(format!("{n}.part"))); } } // what an installation cut short left there
    let mut notes = vec![]; let had = installed(&p.folder); let parents: Vec<PathBuf> = p.folder.ancestors().take_while(|a| !a.exists()).map(PathBuf::from).collect(); fs::create_dir_all(&p.folder).map_err(|e| trouble(&p.folder, e))?;
    let old = if had { listed(&p.folder) } else { vec![] }; let mut w = Work { p, list: old, new: !had, stop }; said(Stage::Program, 0.0, String::new());
    let first = w.program().and_then(|_| { said(Stage::Disc, 0.0, words::READING.now().into()); w.disc(&mut |f, t| said(Stage::Disc, f, t), &mut notes) }).and_then(|_| w.keep_list());
    if let Err(e) = first { if w.new { let _ = w.keep_list(); let _ = erase(&p.folder); for d in &parents { let _ = fs::remove_dir(d); } } return Err(e); }
    said(Stage::Settings, 0.0, String::new()); w.settings(&mut notes);
    if let Some(driver) = p.dlss {
        said(Stage::Dlss, 0.0, words::by(driver.0, words::CONNECTING.now())); let own = driver.0.library().0; let d = p.folder.join(own); let say = |t: &str| words::by(driver.0, t); let r = network::install(&d, driver, stop, &mut |f, t| said(Stage::Dlss, f, t));
        match r { Ok(v) => { for f in fs::read_dir(&d).into_iter().flatten().flatten() { w.note(&format!("{own}/{}", f.file_name().to_string_lossy())); } notes.push(say(&words::DLSS_DONE.with(&[&v]))); } Err(e) if e == STOPPED => notes.push(say(words::DLSS_ASIDE.now())), Err(e) => notes.push(say(&words::DLSS_NOT.with(&[&e]))) } w.keep_list()?;
    }
    if p.shortcut { said(Stage::Shortcut, 0.0, String::new()); if let Err(e) = w.shortcut() { notes.push(words::NO_SHORTCUT.with(&[&e, PLAY])); } }
    match p.films { Films::NoRoom => notes.push(words::FILMS_NO_ROOM.now().into()), Films::NoTool => notes.push(words::FILMS_NOT.with(&[words::no_films()])), Films::NoCard => notes.push(words::FILMS_NOT.with(&[words::FILMS_NO_CARD.now()])), _ => {} }
    let mut without = None; if p.films.tool() { said(Stage::Ffmpeg, 0.0, words::UNPACKING.now().into()); if let Err(e) = tool(&mut w, &mut |f, t| said(Stage::Ffmpeg, f, t)) { drop_tool(&mut w); if e == STOPPED { notes.push(words::FILMS_NOT.with(&[words::FFMPEG_ASIDE.now()])); return Ok(notes); } without = Some(words::FFMPEG_NOT.with(&[&e])); } } // the computer's own may still do
    if p.films.kind().is_some() { said(Stage::Films, 0.0, words::FIRST_FILMS.now().into()); match w.films(&mut |f, t| said(Stage::Films, f, t)) { Ok(()) => drop_tool(&mut w), Err(e) => { if e == words::no_films() { drop_tool(&mut w); } notes.push(words::FILMS_NOT.with(&[without.as_ref().filter(|_| e == words::no_films()).unwrap_or(&e)])); } } } Ok(notes)
}
fn listed(folder: &Path) -> Vec<String> { fs::read_to_string(folder.join(LIST)).unwrap_or_default().lines().filter(|l| !l.starts_with('#') && !l.is_empty() && Path::new(l).components().all(|c| matches!(c, Component::Normal(_))) && folder.join(l).is_file()).map(String::from).collect() }
/// Walks only real directories below the installation root; an intermediate symlink must never redirect cleanup elsewhere.
fn safe_parent(root: &Path, relative: &Path) -> Option<PathBuf> {
    let mut at = root.to_path_buf();
    for component in relative.parent()?.components() {
        let Component::Normal(name) = component else { return None };
        at.push(name);
        let kind = fs::symlink_metadata(&at).ok()?.file_type();
        if !kind.is_dir() || kind.is_symlink() { return None; }
    }
    Some(at)
}
fn erase(folder: &Path) -> Result<(), String> {
    let Ok(root) = folder.canonicalize() else { return Ok(()) };
    let l = listed(&root);
    let mut failures = vec![];
    for n in &l {
        let relative = Path::new(n);
        let Some(parent) = safe_parent(&root, relative) else { continue };
        let Some(name) = relative.file_name() else { continue };
        let file = parent.join(name);
        if fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_file() || m.file_type().is_symlink()) { if let Err(e) = fs::remove_file(&file) { failures.push(format!("{}: {e}", file.display())); } }
    }
    for n in &l {
        for d in Path::new(n).ancestors().skip(1).filter(|d| !d.as_os_str().is_empty()) {
            let Some(parent) = safe_parent(&root, d) else { continue };
            let Some(name) = d.file_name() else { continue };
            let dir = parent.join(name);
            if fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_dir() && !m.file_type().is_symlink()) { if let Err(e) = fs::remove_dir(&dir) { if e.kind() != std::io::ErrorKind::DirectoryNotEmpty { failures.push(format!("{}: {e}", dir.display())); } } }
        }
    }
    if fs::symlink_metadata(folder).is_ok() { if let Err(e) = fs::remove_dir(folder) { if e.kind() != std::io::ErrorKind::DirectoryNotEmpty { failures.push(format!("{}: {e}", folder.display())); } } }
    if failures.is_empty() { Ok(()) } else { Err(failures.join("; ")) }
}
/// The game's Memory Card (see card_folder in ee/kernel.rs), if there is something on it.
pub fn saves() -> Option<PathBuf> { let d = sys::data().join("card1"); fs::read_dir(&d).ok()?.next()?.ok()?; Some(d) }
/// A folder as people write it.
pub fn short(p: &Path) -> String { p.strip_prefix(sys::home()).map_or_else(|_| p.display().to_string(), |p| format!("~/{}", p.display())) }
/// Takes away what was installed, the shortcut if it is this one's, and, if asked, the films and the saves. Settings stay.
pub fn remove(folder: &Path, films: bool, save: bool) -> Result<(), String> {
    if !installed(folder) { return Err(words::NOT_INSTALLED.with(&[&folder.to_string_lossy()])); }
    let erased = erase(folder);
    if let Err(e) = erased { return Err(e); }
    let real = |p: &Path| p.canonicalize().unwrap_or_default(); if setup::shortcut().is_some_and(|f| real(&f) == real(folder)) { setup::drop_shortcut(); }
    if films { let d = PathBuf::from(crate::films::folder()); for f in fs::read_dir(&d).into_iter().flatten().flatten() { if f.path().extension().is_some_and(|x| x == "hevc" || x == "h264" || x == "idx") { let _ = fs::remove_file(f.path()); } } let _ = fs::remove_dir(d); }
    if save && let Some(d) = saves() { parts::erase_folder(&d).map_err(|e| words::SAVE_STUCK.with(&[&short(&d), &e.to_string()]))?; } Ok(())
}
/// Is this start of the program one of the installer's? Then does its work.
pub fn started(args: &[String]) -> Option<i32> {
    let me = std::env::current_exe().ok()?; let named = me.file_name()?.to_string_lossy().to_lowercase().contains("install"); let first = args.get(1).map(String::as_str);
    match first { Some("version") => { println!("{VERSION}"); return Some(0); } Some("probe") => return Some(guard(|| machine::probe(args.get(2).map(String::as_str))).unwrap_or_else(|e| { eprintln!("error: {e}"); 1 })), Some("install" | "uninstall") => {} _ if named => {} _ => return None }
    setup::begin();
    let rest = &args[if matches!(first, Some("install" | "uninstall")) { 2 } else { 1 }.min(args.len())..]; let gone = (first == Some("uninstall")).then(|| rest.iter().find(|a| !a.starts_with("--")).map(PathBuf::from).unwrap_or_else(|| me.parent().unwrap_or(Path::new("/")).into()));
    if gone.as_deref().is_some_and(setup::step_aside) { return Some(0); } words::speak(&proposed_language(gone.is_some())); sys::heed_the_end(); early::clean_old(); parts::clean_old();
    let code = if rest.iter().any(|a| a.starts_with("--")) { text::run(rest, gone) } else { guard(|| screens::run(gone.clone())).unwrap_or_else(|e| { eprintln!("{e}"); text::run(rest, gone) }) }; early::end();
    setup::end(); Some(code)
}
