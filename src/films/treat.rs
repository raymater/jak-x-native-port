//! The treatment of tools/film.glsl by this program's own shaders (src/video/shaders/remake.frag), for the computers whose ffmpeg cannot do it on the
//! graphics card: a Mac has no Vulkan, which ffmpeg needs for that. ffmpeg still reads the disc's film and writes the new one; the pictures pass through here.
use super::{H, Kind, W};
use crate::{shader, video::vk::*};
use std::ptr::null;
/// The new pictures, and how much is given at each turn: the picture without its blocks, then, below, the one of the disc.
pub const LARGE: (u32, u32) = (W as u32 * 4, H as u32 * 4);
pub const GIVEN: usize = W * H * 3;
const HALF: VkFormat = VK_FORMAT_R16G16B16A16_SFLOAT;
/// One picture on its way: what it is made from, what it becomes.
struct Turn { cmd: VkCommandBuffer, fence: VkFence, from: Buffer, to: Buffer, sent: bool }
/// `y`: brightness, `c`: colour, `w`: slopes and lines; the number tells how many times the size of the disc's picture.
#[derive(Default)] struct Pictures { y1: [Image; 3], c1: [Image; 2], y2: Image, y4: [Image; 3], w4: [Image; 2], out: [Image; 2] }
impl Pictures { fn all(&mut self) -> impl Iterator<Item = &mut Image> { self.y1.iter_mut().chain(&mut self.c1).chain([&mut self.y2]).chain(&mut self.y4).chain(&mut self.w4).chain(&mut self.out) } }
pub struct Treat<'a> { vk: &'a Vk, set: VkDescriptorSetLayout, layout: VkPipelineLayout, pipes: Vec<(VkFormat, VkPipeline)>, sampler: VkSampler, shaders: [VkShaderModule; 2], pool: VkCommandPool, turns: [Turn; 2], next: usize, p: Pictures, numbers: [f32; 2], bytes: usize }
/// Can this graphics processor do it? Nearly all can: it must draw in sixteen bits (0x80: VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BIT).
pub fn able(vk: &Vk) -> bool { let need = 0x80 | VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT; [VK_FORMAT_R16_UNORM, VK_FORMAT_R16G16_UNORM, HALF].into_iter().all(|f| { let mut p = VkFormatProperties::default(); vk.vkGetPhysicalDeviceFormatProperties(vk.gpu, f, &mut p); p.optimalTilingFeatures & need == need }) }
impl<'a> Treat<'a> {
    pub fn new(vk: &'a Vk, kind: Kind) -> Treat<'a> {
        let bind = |binding| VkDescriptorSetLayoutBinding { binding, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, descriptorCount: 1, stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT, ..Default::default() }; let (set, layout) = vk.layouts(&[bind(0), bind(1)], VK_SHADER_STAGE_FRAGMENT_BIT, 12); let shaders = [shader!(vk, "full.vert"), shader!(vk, "remake.frag")];
        let (out, numbers, bytes) = match kind { Kind::H265 => ([VK_FORMAT_R16_UNORM, VK_FORMAT_R16G16_UNORM], [4.0, 64.0 / 65535.0], 2), Kind::H264 => ([VK_FORMAT_R8_UNORM, VK_FORMAT_R8G8_UNORM], [1.0, 1.0 / 255.0], 1) };
        let mut formats = vec![VK_FORMAT_R16_UNORM, VK_FORMAT_R16G16_UNORM, HALF]; formats.extend(out); formats.sort(); formats.dedup(); let pipes = formats.into_iter().map(|f| (f, vk.full_pipeline(layout, shaders[0], shaders[1], f, 1, false))).collect();
        let edge = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE; let mut sampler = VkSampler(0); check(vk.vkCreateSampler(vk.device, &VkSamplerCreateInfo { magFilter: VK_FILTER_LINEAR, minFilter: VK_FILTER_LINEAR, addressModeU: edge, addressModeV: edge, ..Default::default() }, null(), &mut sampler), "sampler");
        let (pool, cmd) = vk.commands_for::<2>(0, VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT); let (w, h) = (W as u32, H as u32); let (lw, lh) = LARGE; let whole = (lw * lh * 3 / 2) as u64 * bytes as u64;
        let turns = cmd.map(|cmd| Turn { cmd, fence: vk.fence(), from: vk.buffer((W * H * 3 / 2) as u64, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, false), to: vk.buffer(whole, VK_BUFFER_USAGE_TRANSFER_DST_BIT, true), sent: false });
        vk.start(cmd[0]); let make = |w, h, f, more| vk.image(w, h, f, COLOR_USE | more, 1, 1, cmd[0]); let (r, rg) = (VK_FORMAT_R16_UNORM, VK_FORMAT_R16G16_UNORM); let (give, take) = (VK_IMAGE_USAGE_TRANSFER_DST_BIT, VK_IMAGE_USAGE_TRANSFER_SRC_BIT);
        let p = Pictures { y1: [make(w, h, VK_FORMAT_R8_UNORM, give), make(w, h, r, 0), make(w, h, r, 0)], c1: [make(w / 2, h / 2, VK_FORMAT_R8G8_UNORM, give), make(w / 2, h / 2, rg, 0)], y2: make(w * 2, h * 2, r, 0), y4: std::array::from_fn(|_| make(lw, lh, r, 0)), w4: std::array::from_fn(|_| make(lw, lh, HALF, 0)), out: [make(lw, lh, out[0], take), make(lw / 2, lh / 2, out[1], take)] };
        let mut t = Treat { vk, set, layout, pipes, sampler, shaders, pool, turns, next: 0, p, numbers, bytes }; t.send(0); t.wait(0); t.turns[0].sent = false; t
    }
    fn send(&mut self, at: usize) { let t = &mut self.turns[at]; check(self.vk.vkEndCommandBuffer(t.cmd), "commands"); let b = VkCommandBufferSubmitInfo { commandBuffer: t.cmd, ..Default::default() }; self.vk.submit(self.vk.queue, &VkSubmitInfo2 { commandBufferInfoCount: 1, pCommandBufferInfos: &b, ..Default::default() }, t.fence); t.sent = true; }
    fn wait(&self, at: usize) { let t = &self.turns[at]; check(self.vk.vkWaitForFences(self.vk.device, 1, &t.fence, 1, 60_000_000_000), "the graphics processor's answer"); check(self.vk.vkResetFences(self.vk.device, 1, &t.fence), "fence"); }
    /// One step: `a`, `b`: what it reads; `to`: what it draws.
    fn step(&self, c: VkCommandBuffer, what: u32, a: &Image, b: Option<&Image>, to: &Image) {
        let i = [a, b.unwrap_or(a)].map(|i| VkDescriptorImageInfo { sampler: self.sampler, imageView: i.view, imageLayout: VK_IMAGE_LAYOUT_GENERAL }); let writes: [_; 2] = std::array::from_fn(|n| VkWriteDescriptorSet { dstBinding: n as u32, descriptorCount: 1, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, pImageInfo: &i[n], ..Default::default() });
        let pipe = self.pipes.iter().find(|p| p.0 == to.format).unwrap().1; let area = rect(0, 0, to.w, to.h); self.vk.paint_with(c, pipe, self.layout, VK_SHADER_STAGE_FRAGMENT_BIT, &writes, to.view, area, Some(area), &[what as f32, self.numbers[0], self.numbers[1]]);
    }
    /// Gives a picture (NV12) and says which of the two turns it took; the one before may still be under way.
    fn start(&mut self, given: &[u8]) {
        let at = self.next; self.next ^= 1; let t = &self.turns[at]; let c = t.cmd; let vk = self.vk; let light = W * H; unsafe { let to = t.from.data; to.copy_from_nonoverlapping(given.as_ptr(), light); to.add(light).copy_from_nonoverlapping(given[light * 2..].as_ptr(), light / 2); }
        check(vk.vkResetCommandBuffer(c, 0), "command buffer"); vk.start(c); vk.barrier(c); let part = |from: usize, i: &Image| VkBufferImageCopy { bufferOffset: from as u64, imageSubresource: VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, layerCount: 1, ..Default::default() }, imageExtent: VkExtent3D { width: i.w, height: i.h, depth: 1 }, ..Default::default() };
        let p = &self.p; for (from, i) in [(0, &p.y1[0]), (light, &p.c1[0])] { vk.vkCmdCopyBufferToImage(c, t.from.buffer, i.image, VK_IMAGE_LAYOUT_GENERAL, 1, &part(from, i)); }
        self.step(c, 0, &p.y1[0], None, &p.y1[1]); self.step(c, 1, &p.y1[1], None, &p.y1[2]); self.step(c, 2, &p.y1[2], None, &p.y2); self.step(c, 2, &p.y2, None, &p.y4[0]);
        self.step(c, 3, &p.y4[0], None, &p.w4[0]); self.step(c, 4, &p.w4[0], None, &p.w4[1]); self.step(c, 5, &p.w4[1], None, &p.w4[0]); self.step(c, 6, &p.y4[0], Some(&p.w4[0]), &p.y4[1]); self.step(c, 7, &p.y4[1], None, &p.y4[2]); self.step(c, 8, &p.y4[1], Some(&p.y4[2]), &p.out[0]);
        self.step(c, 0, &p.c1[0], None, &p.c1[1]); self.step(c, 9, &p.c1[1], None, &p.out[1]);
        for (from, i) in [(0, &p.out[0]), (LARGE.0 as usize * LARGE.1 as usize * self.bytes, &p.out[1])] { vk.vkCmdCopyImageToBuffer(c, i.image, VK_IMAGE_LAYOUT_GENERAL, t.to.buffer, 1, &part(from, i)); } vk.barrier(c); self.send(at);
    }
    /// The oldest of the pictures under way, ready to be written (P010 or NV12); none if nothing is.
    fn end(&mut self, at: usize) -> Option<&[u8]> { if !std::mem::take(&mut self.turns[at].sent) { return None; } self.wait(at); Some(unsafe { std::slice::from_raw_parts(self.turns[at].to.data, LARGE.0 as usize * LARGE.1 as usize * 3 / 2 * self.bytes) }) }
    /// Every picture `next` gives, treated, to `write`, in order: one is made while the former is written.
    pub fn run(&mut self, mut next: impl FnMut(&mut [u8]) -> bool, mut write: impl FnMut(&[u8]) -> bool) -> bool {
        let mut given = vec![0u8; GIVEN]; while next(&mut given) { self.start(&given); if let Some(d) = self.end(self.next) && !write(d) { return false; } } self.end(self.next ^ 1).is_none_or(write)
    }
}
impl Drop for Treat<'_> {
    fn drop(&mut self) {
        let (vk, d) = (self.vk, self.vk.device); for i in 0..2 { if self.turns[i].sent { self.wait(i); } let t = &mut self.turns[i]; vk.vkDestroyFence(d, t.fence, null()); vk.destroy_buffer(&mut t.from); vk.destroy_buffer(&mut t.to); } for i in self.p.all() { vk.destroy(i); } vk.vkDestroyCommandPool(d, self.pool, null());
        for p in &self.pipes { vk.vkDestroyPipeline(d, p.1, null()); } vk.vkDestroySampler(d, self.sampler, null()); vk.vkDestroyPipelineLayout(d, self.layout, null()); vk.vkDestroyDescriptorSetLayout(d, self.set, null()); for m in self.shaders { vk.vkDestroyShaderModule(d, m, null()); }
    }
}
