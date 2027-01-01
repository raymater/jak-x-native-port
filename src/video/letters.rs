//! The game's two sheets of letters and the little map of the track, drawn afresh from their outlines (see `fonts` and `map`) while the game goes on.
use crate::core::locks::Hold;
use super::vk::*;
use std::collections::HashMap;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};
/// What draws a picture: how many threads it may use, then its sizes, the largest first; None if it gives up.
pub type Work = Box<dyn FnOnce(usize) -> Option<Vec<Vec<u8>>> + Send>;
/// Its width and height, what a point of it holds, and the work.
pub type Order = ([u32; 2], VkFormat, Work);
type Drawn = Arc<Mutex<Option<Option<Vec<Vec<u8>>>>>>;
enum State { Other, Working(Drawn, [u32; 2], VkFormat), Ready(Image, Buffer) }
pub struct Letters { vk: Arc<Vk>, sheets: HashMap<u64, State>, wait: bool }
pub const SIZE: [u32; 2] = [256, 1024];
impl Letters {
    /// `wait`: until the pictures are drawn, for those that must not depend on the time it takes.
    pub fn new(vk: Arc<Vk>, wait: bool) -> Letters { Letters { vk, sheets: HashMap::new(), wait } }
    pub fn file(&self, key: u64) -> String { self.vk.cache_file(&format!("letters-{key:016x}")) }
    /// The new picture for the texture `key`, once it is drawn. `order` says how, if it is one to draw at all.
    pub fn show(&mut self, key: u64, setup: VkCommandBuffer, order: impl FnOnce() -> Option<Order>) -> Option<VkImageView> {
        let (vk, wait) = (&self.vk, self.wait); let state = self.sheets.entry(key).or_insert_with(|| {
            let Some((size, format, work)) = order() else { return State::Other }; let drawn = Drawn::default(); let give = drawn.clone(); let all = std::thread::available_parallelism().map_or(4, |n| n.get());
            let work = move |threads| { let d = work(threads); *give.hold() = Some(d); }; if wait { work(all); } else { let _ = std::thread::Builder::new().name("letters".into()).spawn(move || work((all / 4).max(1))); } State::Working(drawn, size, format)
        });
        if let State::Working(d, [w, h], format) = state && let Some(d) = d.try_lock().ok().and_then(|mut d| d.take()) {
            let Some(d) = d else { *state = State::Other; return None }; let (w, h) = (*w, *h); let image = vk.image(w, h, *format, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, d.len() as u32, 1, setup); let b = vk.buffer(d.iter().map(|l| l.len() as u64).sum(), VK_BUFFER_USAGE_TRANSFER_SRC_BIT, false); let mut at = 0;
            let parts: Vec<VkBufferImageCopy> = d.iter().enumerate().map(|(i, l)| { unsafe { std::ptr::copy_nonoverlapping(l.as_ptr(), b.data.add(at), l.len()); } let r = VkBufferImageCopy { bufferOffset: at as u64, imageSubresource: VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, mipLevel: i as u32, layerCount: 1, ..Default::default() }, imageExtent: VkExtent3D { width: w >> i, height: h >> i, depth: 1 }, ..Default::default() }; at += l.len(); r }).collect();
            vk.vkCmdCopyBufferToImage(setup, b.buffer, image.image, VK_IMAGE_LAYOUT_GENERAL, parts.len() as u32, parts.as_ptr()); vk.barrier(setup); *state = State::Ready(image, b);
        }
        if let State::Ready(i, _) = state { Some(i.view) } else { None }
    }
}
impl Drop for Letters { fn drop(&mut self) { for s in self.sheets.values_mut() { if let State::Ready(i, b) = s { self.vk.destroy(i); b.data = null_mut(); self.vk.destroy_buffer(b); } } } }
/// How opaque each point is, if they are those of letters: all white, from nothing to full by several steps.
pub fn opaque(colours: &[u32], points: impl Iterator<Item = usize>) -> Option<Vec<u8>> {
    let mut used = 0u32; let a: Vec<u8> = points.map(|p| { used |= 1 << p; (colours[p] >> 24) as u8 }).collect(); let of = |i: usize| used >> i & 1 != 0; let mut steps: Vec<u32> = (0..16).filter(|i| of(*i)).map(|i| colours[i] >> 24).collect(); steps.sort(); steps.dedup();
    ((0..16).filter(|i| of(*i) && colours[*i] >> 24 != 0).all(|i| colours[i] & 0xffffff == 0xffffff) && steps.len() >= 6 && steps[0] == 0 && steps[steps.len() - 1] == 128).then_some(a)
}
