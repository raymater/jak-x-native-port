//! The portable mode's own way of rebuilding pictures (gather.frag), for graphics processors whose maker has none here: AMD's, those of handheld consoles
//! above all. It belongs to the port and works anywhere. As it takes a scene of any size, that size may change from one moment to the next (`Reach`).
use super::rebuild::Network;
use super::vk::*;
use crate::shader;
use std::ptr::null;
const KEPT: VkFormat = VK_FORMAT_R16G16B16A16_SFLOAT;
/// How many small pictures count at most.
const MOST: f32 = 14.0;
pub struct Gather { set: VkDescriptorSetLayout, layout: VkPipelineLayout, vs: VkShaderModule, fs: VkShaderModule, plain: VkShaderModule, pipe: VkPipeline, copy: VkPipeline, sampler: VkSampler, kept: [Image; 2], at: usize, from: (u32, u32), fresh: bool }
unsafe impl Send for Gather {}
impl Gather {
    /// None where shaders of this kind are not translated (Metal: Apple has its own).
    pub fn open(vk: &Vk) -> Option<Gather> {
        if cfg!(target_os = "macos") { return None; }
        let b: Vec<_> = (0..4).map(|binding| VkDescriptorSetLayoutBinding { binding, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, descriptorCount: 1, stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT, ..Default::default() }).collect(); let (set, layout) = vk.layouts(&b, VK_SHADER_STAGE_FRAGMENT_BIT, 32);
        let (vs, fs, plain) = (shader!(vk, "full.vert"), shader!(vk, "gather.frag"), shader!(vk, "show.frag")); let edge = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE; let i = VkSamplerCreateInfo { magFilter: VK_FILTER_LINEAR, minFilter: VK_FILTER_LINEAR, addressModeU: edge, addressModeV: edge, addressModeW: edge, ..Default::default() }; let mut sampler = VkSampler(0); check(vk.vkCreateSampler(vk.device, &i, null(), &mut sampler), "sampler");
        Some(Gather { set, layout, vs, fs, plain, pipe: vk.full_pipeline(layout, vs, fs, KEPT, 1, false), copy: vk.full_pipeline(layout, vs, plain, vk.fine, 1, false), sampler, kept: Default::default(), at: 0, from: (0, 0), fresh: true })
    }
}
impl Network for Gather {
    fn prepare(&mut self, vk: &Vk, c: VkCommandBuffer, from: (u32, u32), to: (u32, u32), _: u32) -> bool {
        self.from = from; if (self.kept[0].w, self.kept[0].h) != to { if self.kept[0].there() { vk.all_idle(); } for i in &mut self.kept { vk.destroy(i); *i = vk.image(to.0, to.1, KEPT, COLOR_USE, 1, 1, c); } self.fresh = true; } true
    }
    fn run(&mut self, vk: &Vk, c: VkCommandBuffer, color: &Image, depth: &Image, motion: &Image, out: &Image, jitter: [f32; 2], fresh: bool, _: f32) {
        let (old, new) = (self.kept[self.at], self.kept[1 - self.at]); self.at = 1 - self.at; let all = rect(0, 0, new.w, new.h); let i = [color.view, depth.view, motion.view, old.view].map(|v| VkDescriptorImageInfo { sampler: self.sampler, imageView: v, imageLayout: VK_IMAGE_LAYOUT_GENERAL });
        let give = |n: usize, i: &VkDescriptorImageInfo| VkWriteDescriptorSet { dstBinding: n as u32, descriptorCount: 1, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, pImageInfo: i, ..Default::default() }; let w: Vec<_> = i.iter().enumerate().map(|(n, i)| give(n, i)).collect();
        vk.paint_with(c, self.pipe, self.layout, VK_SHADER_STAGE_FRAGMENT_BIT, &w, new.top, all, None, &[self.from.0 as f32, self.from.1 as f32, new.w as f32, new.h as f32, jitter[0], jitter[1], (fresh || std::mem::take(&mut self.fresh)) as u32 as f32, MOST]);
        let i = VkDescriptorImageInfo { sampler: self.sampler, imageView: new.view, imageLayout: VK_IMAGE_LAYOUT_GENERAL }; vk.paint_with(c, self.copy, self.layout, VK_SHADER_STAGE_FRAGMENT_BIT, &[give(0, &i)], out.top, all, None, &[0.0, 0.0, 1.0, 1.0]);
    }
    fn give_up(&mut self) {}
    fn try_again(&mut self) { self.fresh = true; }
    fn works(&self) -> bool { true }
    fn close(&mut self, vk: &Vk) {
        let d = vk.device; for i in &mut self.kept { vk.destroy(i); } for p in [self.pipe, self.copy] { vk.vkDestroyPipeline(d, p, null()); } for m in [self.vs, self.fs, self.plain] { vk.vkDestroyShaderModule(d, m, null()); } vk.vkDestroySampler(d, self.sampler, null()); vk.vkDestroyPipelineLayout(d, self.layout, null()); vk.vkDestroyDescriptorSetLayout(d, self.set, null());
    }
}
/// How many times smaller the scene may be drawn, from the finest on.
pub const SIZES: [f32; 7] = [1.0, 1.15, 1.3, 1.5, 1.72, 2.0, 2.3];
/// Milliseconds of the graphics processor, out of the 16.7 of a picture: past the first, the scene gets smaller at once; it only grows again if it
/// would then stay under the second.
const HIGH: f64 = 13.5;
const CALM: f64 = 11.5;
/// Pictures between two changes; how long all must be well before a larger size is tried, and how much longer at most after failures.
const REST: u32 = 12;
const TRY: [u32; 2] = [90, 3600];
/// The size the scene is drawn at, so that no picture is late: from how long the last ones took. A graphics processor that saves its strength slows down when it
/// has little to do, and so seems busy: hence sizes are tried, and trying costs more and more patience where it fails.
pub struct Reach { at: usize, load: f64, since: u32, well: u32, patience: u32, tried: bool, pub changes: u32 }
impl Default for Reach { fn default() -> Reach { Reach { at: 3, load: 0.0, since: 0, well: 0, patience: TRY[0], tried: false, changes: 0 } } }
impl Reach {
    /// What a picture of `lines` allows: never more than 900 for the scene, nor less than the console's own 448.
    fn within(lines: u32) -> (usize, usize) { let lo = SIZES.iter().position(|s| lines as f32 / s <= 905.0).unwrap_or(SIZES.len() - 1); (lo, SIZES.iter().rposition(|s| lines as f32 / s >= 448.0).unwrap_or(0).max(lo)) }
    pub fn times(&self, lines: u32) -> f32 { let (lo, hi) = Self::within(lines); SIZES[self.at.clamp(lo, hi)] }
    /// One more picture took that long. Did the size change?
    pub fn see(&mut self, ms: f64, lines: u32) -> bool {
        let (lo, hi) = Self::within(lines); self.at = self.at.clamp(lo, hi); self.load += (ms - self.load) * if ms > self.load { 0.35 } else { 0.1 }; self.since += 1; if self.since < REST { return false; }
        if self.load > HIGH { self.well = 0; if self.tried { self.patience = (self.patience * 2).min(TRY[1]); self.tried = false; } if self.at < hi { let far = (self.load / HIGH > 1.35) as usize; self.go((self.at + 1 + far).min(hi)); return true; } return false; }
        if self.at == lo { return false; } let more = (SIZES[self.at] / SIZES[self.at - 1]).powi(2) as f64; if self.load * more < CALM { self.well += 1; } else { self.well = 0; } // as if all of it grew with the size: it is a little less
        if self.tried && self.since > 600 { self.tried = false; self.patience = TRY[0]; } if self.well >= self.patience { self.go(self.at - 1); self.tried = true; return true; } false
    }
    fn go(&mut self, to: usize) { self.load *= (SIZES[self.at] as f64 / SIZES[to] as f64).powi(2); self.at = to; self.since = 0; self.well = 0; self.changes += 1; }
}
