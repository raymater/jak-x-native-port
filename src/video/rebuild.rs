//! Rebuilding a large, clean picture from a smaller one and those shown before it. Each maker of graphics processors has its own way:
//! NVIDIA's DLSS, Intel's XeSS, Apple's MetalFX. What the game asks of them is the same.
use super::vk::{Image, Vk};
use super::vk_sys::VkCommandBuffer;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Maker { #[default] None, Nvidia, Intel, Apple }
static MAKER: AtomicU8 = AtomicU8::new(0);
/// Whose graphics processor this is, as far as this is concerned; known once Vulkan has started.
pub fn maker() -> Maker { [Maker::None, Maker::Nvidia, Maker::Intel, Maker::Apple][MAKER.load(Relaxed) as usize] }
pub fn found(m: Maker) { MAKER.store(m as u8, Relaxed); }
impl Maker {
    /// From the name of the graphics processor.
    pub fn of(card: &str) -> Maker { if card.contains("NVIDIA") || card.contains("GeForce") { Maker::Nvidia } else if card.contains("Intel") { Maker::Intel } else if card.contains("Apple") { Maker::Apple } else { Maker::None } }
    pub fn vendor(self) -> &'static str { match self { Maker::Intel => "Intel", Maker::Apple => "Apple", _ => "NVIDIA" } }
    /// What the maker calls it, without its own name.
    pub fn short(self) -> &'static str { match self { Maker::Intel => "XeSS", Maker::Apple => "MetalFX", _ => "DLSS" } }
    pub fn name(self) -> String { format!("{} {}", self.vendor(), self.short()) }
    /// At full size: smoothing only.
    pub fn native(self) -> &'static str { match self { Maker::Intel => "XeSS Native AA", Maker::Apple => "MetalFX AA", _ => "DLAA" } }
    /// The folder of its library, and how the name of that begins.
    pub fn library(self) -> (&'static str, &'static str) { match self { Maker::Intel => ("xess", "libxess.dll"), _ => ("dlss", if cfg!(windows) { "nvngx_dlss.dll" } else { "libnvidia-ngx-dlss.so" }) } }
}
/// The choices: name in the settings file, how many times smaller the scene is drawn.
pub const MODES: [(&str, f32); 5] = [("non", 1.0), ("dlaa", 1.0), ("qualite", 1.5), ("equilibre", 1.724), ("performance", 2.0)];
/// How many times smaller; Intel has a step of its own.
pub fn scale(mode: u32) -> f32 { if maker() == Maker::Intel && mode == 3 { 1.7 } else { MODES[mode as usize].1 } }
/// Can it be used here? No: not such a card, or one without the needed units; Missing: all it takes is the library.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Ready { #[default] No, Missing, Yes }
/// Where the player, or the installer, may have put the library.
pub fn folders(m: Maker) -> Vec<PathBuf> {
    let (own, name) = m.library(); let mut f = vec![]; if let Some(d) = crate::core::stop::env("PS2RT_DLSS_LIBRARY") { return vec![d.into()]; } f.push(PathBuf::from(own)); if let Ok(p) = std::env::current_exe() { for d in p.ancestors().skip(1).take(3) { f.push(d.join(own)); } }
    f.push(crate::sys::data().join(own));
    f.retain(|d| std::fs::read_dir(d).is_ok_and(|l| l.flatten().any(|e| e.file_name().to_string_lossy().starts_with(name)))); f.into_iter().filter_map(|d| d.canonicalize().ok()).collect()
}
pub trait Network: Send {
    /// Has the network ready for these sizes. The one before must no longer be in use by the graphics processor.
    fn prepare(&mut self, vk: &Vk, c: VkCommandBuffer, from: (u32, u32), to: (u32, u32), mode: u32) -> bool;
    /// One picture. jitter: by how much the scene was moved, in points of the small picture; fresh: nothing to do with the one before.
    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, vk: &Vk, c: VkCommandBuffer, color: &Image, depth: &Image, motion: &Image, out: &Image, jitter: [f32; 2], fresh: bool, ms: f32);
    /// Too much for this graphics card: the usual way then, until the player makes another choice.
    fn give_up(&mut self);
    fn try_again(&mut self);
    fn works(&self) -> bool;
    /// To be called once the graphics processor has nothing left to do with it.
    fn close(&mut self, vk: &Vk);
}
/// The one this computer has.
pub fn open(vk: &Vk) -> (Option<Box<dyn Network>>, Ready) {
    fn some<N: Network + 'static>(n: (Option<N>, Ready)) -> (Option<Box<dyn Network>>, Ready) { (n.0.map(|n| Box::new(n) as Box<dyn Network>), n.1) }
    match maker() { Maker::Nvidia => some(super::dlss::Dlss::open(vk)), Maker::Intel => some(super::xess::Xess::open(vk)), #[cfg(target_os = "macos")] Maker::Apple => some(crate::sys::scaler::MetalFx::open(vk)), _ => (None, Ready::No) }
}
/// Where inside of a point the scene is drawn, picture after picture, so that several of them together show more than one could:
/// Halton's sequence, from -0.5 to 0.5.
pub fn jitter(i: u32) -> [f32; 2] { [2, 3].map(|base| { let (mut i, mut f, mut r) = (i + 1, 1.0f32, 0.0); while i > 0 { f /= base as f32; r += f * (i % base) as f32; i /= base; } r - 0.5 }) }
