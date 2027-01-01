//! Apple's MetalFX: a large, clean picture rebuilt from a smaller one and those before it. Part of macOS; Apple's own processors have it, and it says itself where it does not work.
use super::{metal, objc::*};
use crate::video::rebuild::{self, Network, Ready};
use crate::video::{vk::{Image, Vk}, vk_sys::*};
use crate::{class, msg};
use std::sync::OnceLock;
fn maker() -> Option<Id> { static M: OnceLock<Option<usize>> = OnceLock::new(); M.get_or_init(|| { if framework("MetalFX").is_null() { return None; } let c = class!("MTLFXTemporalScalerDescriptor"); (!c.is_null()).then_some(c as usize) }).map(|c| c as Id) }
/// Is there such a thing on this Mac?
pub fn supported() -> bool { let _p = Pool::new(); let (Some(c), Some(m)) = (maker(), metal::metal()) else { return false }; msg!(c, "supportsDevice:", Id = m.device => i8) != 0 }
pub struct MetalFx { scaler: Id, size: [u32; 4], uses: [usize; 4], failed: bool }
unsafe impl Send for MetalFx {}
const fn number(f: VkFormat) -> usize { match f { VK_FORMAT_R16G16B16A16_UNORM => 110, VK_FORMAT_R16G16B16A16_SFLOAT => 115, VK_FORMAT_B8G8R8A8_UNORM => 80, _ => 70 } }
impl MetalFx { pub fn open(_: &Vk) -> (Option<MetalFx>, Ready) { if !supported() { return (None, Ready::No); } eprintln!("[metalfx] ready"); (Some(MetalFx { scaler: NIL, size: [0; 4], uses: [0; 4], failed: false }), Ready::Yes) } }
impl Network for MetalFx {
    fn prepare(&mut self, vk: &Vk, _: VkCommandBuffer, from: (u32, u32), to: (u32, u32), mode: u32) -> bool {
        let size = [from.0, from.1, to.0, to.1]; if size == self.size { return !self.failed; } vk.idle(vk.queue); self.size = size; drop_it(self.scaler); let _p = Pool::new(); let m = metal::metal().unwrap(); let color = number(vk.fine);
        let d = msg!(msg!(maker().unwrap(), "alloc" => Id), "init" => Id); msg!(d, "setColorTextureFormat:", usize = color); msg!(d, "setDepthTextureFormat:", usize = 252); msg!(d, "setMotionTextureFormat:", usize = 65); msg!(d, "setOutputTextureFormat:", usize = color);
        msg!(d, "setInputWidth:", usize = from.0 as usize); msg!(d, "setInputHeight:", usize = from.1 as usize); msg!(d, "setOutputWidth:", usize = to.0 as usize); msg!(d, "setOutputHeight:", usize = to.1 as usize);
        self.scaler = msg!(d, "newTemporalScalerWithDevice:", Id = m.device => Id); drop_it(d); self.failed = self.scaler.is_null(); if self.failed { eprintln!("[metalfx] cannot start"); return false; } let s = self.scaler;
        self.uses = [msg!(s, "colorTextureUsage" => usize), msg!(s, "depthTextureUsage" => usize), msg!(s, "motionTextureUsage" => usize), msg!(s, "outputTextureUsage" => usize)]; eprintln!("[metalfx] {}: {}x{} to {}x{}", rebuild::MODES[mode as usize].0, from.0, from.1, to.0, to.1); true
    }
    /// The picture was drawn moved by `jitter`: a point of it shows what lies that much before its middle, which is what the scaler wants told.
    fn run(&mut self, _: &Vk, c: VkCommandBuffer, color: &Image, depth: &Image, motion: &Image, out: &Image, jitter: [f32; 2], fresh: bool, _: f32) {
        if self.failed { return; } let _p = Pool::new(); let s = self.scaler; let all = [color, depth, motion, out].map(|i| metal::seen(i.view).texture()); if all.iter().zip(self.uses).any(|(t, u)| msg!(*t, "usage" => usize) & u != u) { self.failed = true; eprintln!("[metalfx] stopped: wants pictures made for {:?}", self.uses); return; }
        let [a, b, m, o] = all; msg!(s, "setColorTexture:", Id = a); msg!(s, "setDepthTexture:", Id = b); msg!(s, "setMotionTexture:", Id = m); msg!(s, "setOutputTexture:", Id = o);
        msg!(s, "setJitterOffsetX:", f32 = jitter[0]); msg!(s, "setJitterOffsetY:", f32 = jitter[1]); msg!(s, "setMotionVectorScaleX:", f32 = 1.0); msg!(s, "setMotionVectorScaleY:", f32 = 1.0); msg!(s, "setInputContentWidth:", usize = self.size[0] as usize); msg!(s, "setInputContentHeight:", usize = self.size[1] as usize); msg!(s, "setReset:", i8 = fresh as i8); msg!(s, "setDepthReversed:", i8 = 1); msg!(s, "encodeToCommandBuffer:", Id = metal::orders(c).buffer);
    }
    fn give_up(&mut self) { self.failed = true; eprintln!("[metalfx] too heavy for this Mac at this size: left aside"); }
    fn try_again(&mut self) { self.failed = false; self.size = [0; 4]; }
    fn works(&self) -> bool { !self.failed }
    fn close(&mut self, _: &Vk) { drop_it(self.scaler); self.scaler = NIL; self.size = [0; 4]; }
}
