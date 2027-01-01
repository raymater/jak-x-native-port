//! The kind of drive the game is on: how its files are best read depends on it.
use std::path::{Path, PathBuf};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Storage {
    /// Many requests at once, answered in any order.
    Nvme,
    /// Fast anywhere, but behind a narrow link: 0.5 GB/s.
    Sata,
    /// Solid state, the link is not known: read as the one before.
    Ssd,
    /// Every jump costs ten milliseconds.
    Hard,
    /// A USB stick or drive: one thing at a time, through a cable that may be slow, and a chip that tires.
    Usb,
    /// A memory card.
    Card,
    #[default] Unknown,
}
/// How a USB drive is connected: megabits per second, and whether it could do better in another socket.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Link { pub megabits: u32, pub held_back: bool }
impl Storage {
    /// The drive under this file or folder, or under the folder where it will be. PS2RT_STORAGE=nvme, sata, ssd or hdd says it instead.
    pub fn of(p: &Path) -> Storage {
        match crate::core::stop::env("PS2RT_STORAGE").as_deref() { Some("nvme") => return Storage::Nvme, Some("sata") => return Storage::Sata, Some("ssd") => return Storage::Ssd, Some("hdd") => return Storage::Hard, Some("usb") => return Storage::Usb, Some("sd") => return Storage::Card, _ => {} }
        crate::sys::storage(&Self::there(p))
    }
    /// The nearest folder above that exists.
    fn there(p: &Path) -> PathBuf {
        let p = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) }; let there: PathBuf = p.ancestors().find(|a| a.exists()).unwrap_or(Path::new("/")).into(); there.canonicalize().unwrap_or(there)
    }
    /// Its connection, where the system says it.
    pub fn link(p: &Path) -> Option<Link> { crate::sys::usb_link(&Self::there(p)) }
    /// Slow, unsteady, and it can be pulled out.
    pub fn portable(self) -> bool { matches!(self, Storage::Usb | Storage::Card) }
    pub fn name(self) -> &'static str { match self { Storage::Nvme => "NVMe SSD", Storage::Sata => "SATA SSD", Storage::Ssd => "SSD", Storage::Hard => "hard disk", Storage::Usb => "USB drive", Storage::Card => "memory card", Storage::Unknown => "unknown drive" } }
}
