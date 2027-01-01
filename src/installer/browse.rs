//! Choosing a folder or a disc image inside the installer's own window: with a gamepad, on a handheld console, the desktop's window for that cannot be used.
use super::{pictures::Sign, words};
use crate::sys;
use std::path::{Path, PathBuf};
/// How many lines are shown at once.
pub const SHOWN: usize = 10;
/// image: a disc image is wanted, else a folder; at: the folder shown, None for the list of places to begin with; first: the first line shown; closed: that folder cannot be read.
pub struct Browse { pub image: bool, pub at: Option<PathBuf>, pub lines: Vec<Line>, pub first: usize, pub closed: bool }
/// folder: it opens; else it is a file, to be taken.
#[derive(Clone, PartialEq, Debug)]
pub struct Line { pub name: String, pub path: PathBuf, pub folder: bool, pub sign: Sign }
/// The player's own folders, where the system puts them and under the names it shows, then the drives.
fn places() -> Vec<Line> {
    let home = sys::home(); let named = |p: &Path| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned()); let mut v = vec![Line { name: named(&home), path: home.clone(), folder: true, sign: Sign::Folder }];
    let told = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default(); for (key, usual) in [("DOWNLOAD", "Downloads"), ("DESKTOP", "Desktop"), ("DOCUMENTS", "Documents"), ("VIDEOS", "Videos")] {
        let own = told.lines().find_map(|l| l.strip_prefix(&format!("XDG_{key}_DIR="))).map(|p| p.trim_matches('"').replace("$HOME", &home.to_string_lossy())); let p = own.map_or_else(|| home.join(usual), PathBuf::from); if p != home && p.is_dir() { v.push(Line { name: named(&p), path: p, folder: true, sign: Sign::Folder }); }
    }
    v.extend(sys::roots().into_iter().map(|p| Line { name: if p == Path::new("/") { words::WHOLE_COMPUTER.now().into() } else { named(&p) }, path: p, folder: true, sign: Sign::Storage })); v
}
fn is_image(p: &Path) -> bool { p.extension().is_some_and(|e| ["iso", "img", "bin"].iter().any(|k| e.eq_ignore_ascii_case(k))) }
impl Browse {
    pub fn new(image: bool, from: Option<&Path>) -> Browse { let mut b = Browse { image, at: None, lines: vec![], first: 0, closed: false }; b.open(from.map(Path::to_path_buf)); b }
    pub fn open(&mut self, at: Option<PathBuf>) {
        (self.first, self.closed) = (0, false); self.at = at; let Some(d) = &self.at else { self.lines = places(); return }; let all = std::fs::read_dir(d); self.closed = all.is_err(); let mut v: Vec<Line> = all.into_iter().flatten().flatten().filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned(); if name.starts_with(['.', '$']) || name == "System Volume Information" { return None; } let path = e.path(); let folder = path.is_dir(); (folder || self.image && is_image(&path)).then_some(Line { name, path, folder, sign: if folder { Sign::Folder } else { Sign::Disc } })
        }).collect();
        v.sort_by_cached_key(|l| (l.folder, l.name.to_lowercase())); self.lines = v; // images first: they are what is looked for
    }
    /// The folder that holds this one, or the list of places; returns the line to stand on: the folder just left. None: already at the beginning.
    pub fn up(&mut self) -> Option<usize> {
        let from = self.at.clone()?; let top = places().iter().any(|p| p.path == from); self.open(if top { None } else { from.parent().map(Path::to_path_buf) }); let i = self.lines.iter().position(|l| l.path == from).unwrap_or(0); self.first = (i + 1).saturating_sub(SHOWN); Some(i - self.first)
    }
    pub fn roll(&mut self, by: i32) { self.first = (self.first as i32 + by).clamp(0, self.lines.len().saturating_sub(SHOWN) as i32) as usize; }
}
