//! The drives the game can go to, as the page of the location shows them: what each one is, how full, and where on it the game would be put.
//! What nobody installs on is left out: the partitions of the system's start, those of the memory, the tiny ones, and formats this computer hardly knows.
use super::{early, existing, installed, needed, words::{self, Text}, Films};
use crate::core::storage::Storage;
use crate::sys;
use std::path::{Path, PathBuf};
/// What the system says of one: where it is seen, its name if it has one, its format in small letters, all its room in bytes, and whether nothing may be written there.
#[derive(Clone, PartialEq, Debug)]
pub struct Volume { pub key: String, pub at: PathBuf, pub name: String, pub format: String, pub total: u64, pub locked: bool }
/// key: what tells it from the others; home: the player's own folder is on it; why: what keeps the game out.
#[derive(Clone, PartialEq, Debug)]
pub struct Disk { pub key: String, pub name: String, pub kind: Storage, pub total: u64, pub free: u64, pub folder: PathBuf, pub home: bool, pub why: Option<&'static Text> }
/// Smaller ones are not shown: the game alone takes five gigabytes.
const TINY: u64 = 8_000_000_000;
const KNOWN: [&str; 18] = ["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "bcachefs", "jfs", "zfs", "fuseblk", "ntfs", "ntfs3", "refs", "exfat", "apfs", "hfs", "vfat", "msdos"];
fn shown(v: &Volume) -> bool { v.total >= TINY && (KNOWN.contains(&v.format.as_str()) || v.format.starts_with("fat")) && !["/boot", "/efi", "/recovery"].iter().any(|p| v.at.starts_with(p)) }
/// The folder proposed there: the root when it may be written in, else a folder of the player's own.
fn folder(v: &Volume) -> Option<PathBuf> {
    if cfg!(windows) { return Some(free_name(&v.at)); } if sys::writable(&v.at) { return Some(free_name(&v.at)); } let user = sys::home().file_name().map(|n| n.to_owned()).unwrap_or_default();
    [v.at.join(&user), v.at.join("home").join(&user), v.at.join("Games"), v.at.join("Jeux")].into_iter().find(|p| !p.as_os_str().is_empty() && p.is_dir() && sys::writable(p) && sys::volume_key(p) == v.key).map(|p| free_name(&p))
}
/// "Jak X" there, or the first of "Jak X 2", "Jak X 3"… that holds nothing else.
fn free_name(at: &Path) -> PathBuf { (1..20).map(|i| at.join(if i == 1 { "Jak X".into() } else { format!("Jak X {i}") })).find(|p| installed(p) || std::fs::read_dir(p).map_or(!p.exists(), |mut d| d.next().is_none())).unwrap_or_else(|| at.join("Jak X")) }
/// All of them, the player's own first, then by room left. `old`: the former answer: a drive does not change kind.
pub fn all(size: u64, own: &Path, old: &[Disk]) -> Vec<Disk> {
    let home = sys::volume_key(&existing(own)); let mut v: Vec<Disk> = sys::volumes().into_iter().filter(shown).map(|v| {
        let mine = v.key == home; let to = if mine { Some(own.to_path_buf()) } else { folder(&v) }; let near = existing(to.as_deref().unwrap_or(&v.at)); let free = sys::room(&near) + early::held(&near);
        let why = if v.format == "vfat" || v.format == "msdos" || v.format.starts_with("fat") { Some(&words::DISK_FAT) } else if v.locked || to.is_none() { Some(&words::DISK_LOCKED) } else if free < needed(to.as_ref().unwrap(), size, Films::No, None).0 { Some(&words::DISK_SMALL) } else { None };
        let kind = old.iter().find(|o| o.key == v.key).map_or_else(|| Storage::of(&v.at), |o| o.kind); Disk { name: v.name, kind, total: v.total, free: free.min(v.total), folder: to.unwrap_or_else(|| v.at.join("Jak X")), home: mine, why, key: v.key }
    }).collect(); v.sort_by_key(|d| (!d.home, d.why.is_some(), !d.free)); v
}
