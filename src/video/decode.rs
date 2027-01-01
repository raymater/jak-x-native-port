//! Textures are decoded by the graphics processor: the main one only copies the pages of console memory they lie in.
use super::vk::*;
use crate::gs::gs::f;
use crate::gs::vram::{self, Vram};
use crate::shader;
use std::{ffi::c_void, ptr::null, sync::Arc};
/// One level of a texture in console memory.
#[derive(Clone, Copy)]
pub struct Level { pub psm: u32, pub bp: u32, pub bw: u32, pub x: u32, pub y: u32, pub w: u32, pub h: u32 }
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Job { source: u32, first: u32, target: u32, map: u32, unit: u32, page_w: u32, page_h: u32, bp: u32, pitch: u32, x: u32, y: u32, w: u32, h: u32, kind: u32, down: u32, keep: u32, palette: u32, texa: u32 }
/// A texture drawn afresh, larger (finer.comp).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Larger { stage: u32, times: u32, w: u32, h: u32, over_x: u32, over_y: u32, source: u32, lines: u32, wrong: u32, a: u32, b: u32, slope: u32, target: u32 }
/// The order of its stages: which one, then whether it works on the points of the original (0), of the larger one (1) or of half of that (2).
const STAGES: [(u32, u32); 11] = [(0, 0), (1, 1), (2, 0), (3, 1), (2, 0), (3, 1), (4, 1), (5, 1), (6, 1), (7, 1), (8, 2)];
/// The colours of the same texture as a small network draws them (learned.comp), once finer.comp is through with how opaque they are.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Learned { stage: u32, times: u32, w: u32, h: u32, over_x: u32, over_y: u32, fill: u32, source: u32, weights: u32, seen: u32, kept: u32, made: u32, large: u32, wrong: u32, target: u32 }
/// A level to be packed into blocks (pack.comp): from where, to where (in words), and its size.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Pack { source: u32, target: u32, w: u32, h: u32 }
impl Pack { fn words(w: u32, h: u32) -> u32 { w.div_ceil(4) * h.div_ceil(4) * 4 } }
/// A part of the work for textures drawn larger, with the size it covers and how many products it takes, more or less.
pub enum Step { Barrier, Pack(Pack), Draw(Larger, u32, u32, u64), Think(Learned, u32, u32, u64), Copy(u64, VkImage, u32, u32, u32) }
impl Step { pub fn cost(&self) -> u64 { match self { Step::Draw(.., n) | Step::Think(.., n) => *n, _ => 0 } } }
/// What the network has learnt, in half precision, layer after layer.
static LEARNT: &[u8] = include_bytes!("textures.net");
/// Numbers that go from point to point inside it, and how many times its middle repeats.
const WIDE: u32 = 32; const BLOCKS: u32 = 4;
/// Its stages: which one, the first weight of the layer it goes through, and whether it works on the points of the original.
fn thoughts() -> Vec<(u32, u32, bool)> {
    let size = |i: u32, o: u32| (o / 4 * (9 * i * 4 + 4)) / 2; let mut at = size(4, WIDE); let mut v = vec![(0, 0, true), (1, 0, true)]; for _ in 0..BLOCKS { for s in [2, 3] { v.push((s, at, true)); at += size(WIDE, WIDE); } } v.push((4, at, true)); debug_assert_eq!((at + size(WIDE, 48)) as usize * 4, LEARNT.len()); v.extend([(5, 0, true), (6, 0, false)]); v
}
/// The formats whose pixels lie differently in a page, with log2 of a block's pixels and of a page's size.
const PLACES: [(u32, u32, u32, u32); 8] = [(vram::CT32, 6, 6, 5), (vram::Z32, 6, 6, 5), (vram::CT16, 7, 6, 6), (vram::CT16S, 7, 6, 6), (vram::Z16, 7, 6, 6), (vram::Z16S, 7, 6, 6), (vram::T8, 8, 7, 6), (vram::T4, 9, 7, 7)];
pub struct Decoder { vk: Arc<Vk>, set: VkDescriptorSetLayout, layout: VkPipelineLayout, module: VkShaderModule, pipe: VkPipeline, finer: VkShaderModule, enlarge: VkPipeline, learned: VkShaderModule, think: VkPipeline, pack: VkPipeline, /// Whether the textures given from now on are packed into blocks: their pictures must have been made for that.
    pub packed: bool, weights: u32, places: Buffer, work: Buffer, room: u64, maps: [u32; 8], ready: bool, at: u64, jobs: Vec<(Job, VkImage, u32, u32)>, larger: Vec<(Larger, Learned, VkImage, u32)> } // the last of each: where it is packed, 0 if it is not
impl Decoder {
    /// `room`: for what is being decoded, in the card's memory.
    pub fn new(vk: Arc<Vk>, room: u64) -> Decoder {
        let (mut maps, mut all) = ([0; 8], vec![]);
        for (m, (psm, _, pw, ph)) in maps.iter_mut().zip(PLACES) { *m = all.len() as u32; for y in 0..1 << ph { for x in 0..1 << pw { all.push(vram::address(psm, 0, 2, x, y)); } } }
        while all.len() % 4 != 0 { all.push(0); } let weights = all.len() as u32; all.extend(LEARNT.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))); while all.len() % 4 != 0 { all.push(0); }
        let places = vk.buffer(all.len() as u64 * 4, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, false); unsafe { std::ptr::copy_nonoverlapping(all.as_ptr().cast(), places.data, all.len() * 4); }
        let work = vk.gpu_buffer(room, VK_BUFFER_USAGE_TRANSFER_SRC_BIT | VK_BUFFER_USAGE_TRANSFER_DST_BIT | VK_BUFFER_USAGE_STORAGE_BUFFER_BIT);
        let (set, layout) = vk.compute_layout(2, size_of::<Job>() as u32); let module = shader!(vk, "decode.comp"); let pipe = vk.compute_pipeline(layout, module); let finer = shader!(vk, "finer.comp"); let enlarge = vk.compute_pipeline(layout, finer); let learned = shader!(vk, "learned.comp"); let think = vk.compute_pipeline(layout, learned); let pack = if vk.blocks_of_4 { let m = shader!(vk, "pack.comp"); let p = vk.compute_pipeline(layout, m); vk.vkDestroyShaderModule(vk.device, m, null()); p } else { VkPipeline(0) };
        Decoder { set, layout, module, pipe, finer, enlarge, learned, think, pack, packed: false, weights, at: places.size, places, work, room, maps, ready: false, jobs: vec![], larger: vec![], vk }
    }
    /// The most console memory `add` copies for a level, with its palette, in bytes.
    pub fn weight(l: &Level, palette: &[u32]) -> u64 { let (_, _, page_w, page_h) = Self::places(l.psm).1; let pitch = (l.bw >> (page_w - 6)) as u64; let rows = ((l.y + l.h - 1) >> page_h) as u64 - (l.y >> page_h) as u64; (rows * pitch + ((l.x + l.w - 1) >> page_w) as u64 + 1).min(512) * 8192 + palette.len() as u64 * 4 + 16 }
    fn places(psm: u32) -> (usize, (u32, u32, u32, u32)) { let like = match psm { vram::CT24 | vram::T8H | vram::T4HL | vram::T4HH => vram::CT32, vram::Z24 => vram::Z32, p => p }; let i = PLACES.iter().position(|p| p.0 == like).unwrap_or(0); (i, PLACES[i]) }
    /// Plans one level; `palette` holds a colour for every index. `raw` takes the pages, from `at` on; false if it lacks room.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, c: VkCommandBuffer, raw: &Buffer, at: &mut u64, v: &Vram, l: Level, palette: &[u32], texa: u64, image: VkImage, mip: u32) -> bool {
        let (i, (_, unit, page_w, page_h)) = Self::places(l.psm);
        let pitch = l.bw >> (page_w - 6); let page = |x: u32, y: u32| (y >> page_h) * pitch + (x >> page_w); let from = page(l.x, l.y); let blocks = ((page(l.x + l.w - 1, l.y + l.h - 1) + 1 - from) * 32).min(16384); let first = (l.bp + from * 32) & 16383;
        let plain = (l.w * l.h + 3) & !3; let (bytes, out) = (blocks as usize * 256, (plain + if self.packed { Pack::words(l.w, l.h) } else { 0 }) as u64 * 4); if *at + bytes as u64 + palette.len() as u64 * 4 > raw.size || self.places.size + out > self.room { return false; } if self.at + out > self.room { self.flush(c, raw); }
        let to = unsafe { std::slice::from_raw_parts_mut(raw.data.add(*at as usize), bytes + palette.len() * 4) }; let (pages, colours) = to.split_at_mut(bytes); let start = first as usize * 256; let whole = bytes.min(vram::SIZE - start);
        pages[..whole].copy_from_slice(&v.mem[start..start + whole]); pages[whole..].copy_from_slice(&v.mem[..bytes - whole]); for (o, p) in colours.chunks_exact_mut(4).zip(palette) { o.copy_from_slice(&p.to_le_bytes()); }
        let (down, keep) = match l.psm { vram::CT24 | vram::Z24 => (0, 0xffffff), vram::T8H => (24, 255), vram::T4HL => (24, 15), vram::T4HH => (28, 15), vram::T8 => (0, 255), vram::T4 => (0, 15), _ if unit == 7 => (0, 0xffff), _ => (0, !0) };
        let kind = if !palette.is_empty() { 1 } else if unit == 7 { 2 } else if l.psm == vram::CT24 { 3 } else { 0 };
        self.jobs.push((Job { source: (*at / 4) as u32, first, target: (self.at / 4) as u32, map: self.maps[i], unit, page_w, page_h, bp: l.bp, pitch, x: l.x, y: l.y, w: l.w, h: l.h, kind, down, keep, palette: ((*at + bytes as u64) / 4) as u32, texa: f(texa, 0, 8) | f(texa, 15, 1) << 15 | f(texa, 32, 8) << 16 }, image, mip, if self.packed { (self.at / 4) as u32 + plain } else { 0 }));
        *at += (to.len() as u64 + 15) & !15; self.at += (out + 15) & !15; true
    }
    /// Plans what draws the texture whose first level was just added afresh, `times` larger, into the levels before its own. `over`: whether it goes on from one side to the other; `fill`: what does not show is given the colour beside it.
    pub fn enlarge(&mut self, c: VkCommandBuffer, raw: &Buffer, times: u32, over: [bool; 2], fill: bool, image: VkImage) {
        let (j, _, mip, _) = self.jobs.last().copied().unwrap(); let (small, large) = (j.w * j.h, j.w * j.h * times * times); let need = [small * 3, small * 4, large * 2, large * 2, large, large + large / 4, small * 2, small * WIDE / 2, small * WIDE / 2, small * 32, small * 2, if self.packed { (0..times.ilog2()).map(|m| Pack::words(j.w * times >> m, j.h * times >> m)).sum::<u32>() + 4 } else { 0 }]; let all: u32 = need.iter().sum(); let room = |at: u64| at + all as u64 * 4 <= self.room;
        debug_assert_eq!(1 << mip, times); if !room(self.at) { let last = self.jobs.pop().unwrap(); self.flush(c, raw); let mut j = last; let plain = (small + 3) & !3; j.0.target = (self.at / 4) as u32; if j.3 != 0 { j.3 = j.0.target + plain; } self.at += (plain + if j.3 != 0 { Pack::words(j.0.w, j.0.h) } else { 0 }) as u64 * 4; self.jobs.push(j); }
        let source = self.jobs.last().unwrap().0.target; let mut at = (self.at / 4) as u32; let [lines, wrong, a, b, slope, target, seen, kept, made, wide, lack, blocks] = need.map(|n| { let v = at; at += n; v }); self.at = (at as u64 * 4 + 15) & !15;
        self.larger.push((Larger { stage: 0, times, w: j.w, h: j.h, over_x: over[0] as u32, over_y: over[1] as u32, source, lines, wrong, a, b, slope, target }, Learned { stage: 0, times, w: j.w, h: j.h, over_x: over[0] as u32, over_y: over[1] as u32, fill: fill as u32, source, weights: 0, seen, kept, made, large: wide, wrong: lack, target }, image, if self.packed { (blocks + 3) & !3 } else { 0 }));
    }
    /// Records everything planned.
    pub fn flush(&mut self, c: VkCommandBuffer, raw: &Buffer) { self.first(c, raw); let steps = self.steps(); let mut pipe = None; for s in &steps { self.step(c, raw, s, &mut pipe); } if !steps.is_empty() { self.vk.barrier(c); } }
    /// Records the levels that are only decoded.
    pub fn first(&mut self, c: VkCommandBuffer, raw: &Buffer) {
        self.at = self.places.size; if self.jobs.is_empty() { return; } let vk = &self.vk; vk.barrier(c);
        if !self.ready { self.ready = true; let r = VkBufferCopy { size: self.places.size, ..Default::default() }; vk.vkCmdCopyBuffer(c, self.places.buffer, self.work.buffer, 1, &r); vk.barrier(c); }
        vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_COMPUTE, self.pipe); vk.give_buffers(c, self.layout, &[raw.buffer, self.work.buffer]);
        for (j, ..) in &self.jobs { vk.vkCmdPushConstants(c, self.layout, VK_SHADER_STAGE_COMPUTE_BIT, 0, size_of::<Job>() as u32, (&raw const *j).cast()); vk.vkCmdDispatch(c, j.w.div_ceil(8), j.h.div_ceil(8), 1); }
        vk.barrier(c); let all = std::mem::take(&mut self.jobs); let mut first = true; for (j, _, _, to) in all.iter().filter(|j| j.3 != 0) { if std::mem::take(&mut first) { self.packing(c, raw); } self.pack(c, &Pack { source: j.target, target: *to, w: j.w, h: j.h }); } if !first { vk.barrier(c); }
        for (j, image, mip, to) in all { self.copy(c, if to != 0 { to } else { j.target } as u64 * 4, image, mip, j.w, j.h); }
    }
    fn packing(&self, c: VkCommandBuffer, raw: &Buffer) { let vk = &self.vk; vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_COMPUTE, self.pack); vk.give_buffers(c, self.layout, &[raw.buffer, self.work.buffer]); }
    fn pack(&self, c: VkCommandBuffer, p: &Pack) { let vk = &self.vk; vk.vkCmdPushConstants(c, self.layout, VK_SHADER_STAGE_COMPUTE_BIT, 0, size_of::<Pack>() as u32, (&raw const *p).cast()); vk.vkCmdDispatch(c, p.w.div_ceil(32), p.h.div_ceil(32), 1); }
    fn copy(&self, c: VkCommandBuffer, from: u64, image: VkImage, mip: u32, width: u32, height: u32) {
        let part = VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, mipLevel: mip, layerCount: 1, ..Default::default() };
        let r = VkBufferImageCopy { bufferOffset: from, imageSubresource: part, imageExtent: VkExtent3D { width, height, depth: 1 }, ..Default::default() }; self.vk.vkCmdCopyBufferToImage(c, self.work.buffer, image, VK_IMAGE_LAYOUT_GENERAL, 1, &r);
    }
    /// What there is to do, in order, for the textures drawn larger; what `room` they took is free again once the last of it is recorded.
    pub fn steps(&mut self) -> Vec<Step> {
        let all = std::mem::take(&mut self.larger); let mut o = vec![]; if all.is_empty() { return o; }
        for (stage, on) in STAGES {
            if stage == 8 { for (stage, at, small) in thoughts() {
                o.push(Step::Barrier); for (_, l, ..) in &all { let n = if small { 1 } else { l.times }; let (w, h) = (l.w * n, l.h * n); let each = match stage { 1 => WIDE * 36, 2 | 3 => WIDE * WIDE * 9, 4 => WIDE * 48 * 9, _ => 200 }; o.push(Step::Think(Learned { stage, weights: self.weights + at, ..*l }, w, h, w as u64 * h as u64 * each as u64)); }
            } }
            o.push(Step::Barrier); for (l, ..) in &all { let n = [1, l.times, l.times / 2][on as usize]; if stage == 8 && l.times == 2 { continue; } let (w, h) = (l.w * n, l.h * n); o.push(Step::Draw(Larger { stage, ..*l }, w, h, w as u64 * h as u64 * 200)); }
        }
        let mut copies = vec![]; let mut first = true; o.push(Step::Barrier);
        for (l, _, image, blocks) in all { let (mut from, mut to) = (l.target, blocks); for mip in 0..l.times.ilog2() { let (w, h) = (l.w * l.times >> mip, l.h * l.times >> mip); if blocks != 0 { o.push(Step::Pack(Pack { source: from, target: to, w, h })); first = false; } copies.push(Step::Copy(if blocks != 0 { to } else { from } as u64 * 4, image, mip, w, h)); from += w * h; to += Pack::words(w, h); } }
        if !first { o.push(Step::Barrier); } o.extend(copies); o
    }
    /// Records one of them. `bound`: which program runs in this list of commands so far.
    pub fn step(&self, c: VkCommandBuffer, raw: &Buffer, s: &Step, bound: &mut Option<bool>) {
        let vk = &self.vk; let mut go = |learned: bool, size: usize, p: *const c_void, w: u32, h: u32| {
            if *bound != Some(learned) { *bound = Some(learned); vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_COMPUTE, if learned { self.think } else { self.enlarge }); vk.give_buffers(c, self.layout, &[raw.buffer, self.work.buffer]); }
            vk.vkCmdPushConstants(c, self.layout, VK_SHADER_STAGE_COMPUTE_BIT, 0, size as u32, p); vk.vkCmdDispatch(c, w.div_ceil(8), h.div_ceil(8), 1);
        };
        match s { Step::Barrier => vk.barrier(c), Step::Pack(p) => { *bound = None; self.packing(c, raw); self.pack(c, p); } Step::Draw(l, w, h, _) => go(false, size_of::<Larger>(), (&raw const *l).cast(), *w, *h), Step::Think(l, w, h, _) => go(true, size_of::<Learned>(), (&raw const *l).cast(), *w, *h), Step::Copy(from, image, mip, w, h) => self.copy(c, *from, *image, *mip, *w, *h) }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        let (vk, d) = (self.vk.clone(), self.vk.device); vk.vkDestroyPipeline(d, self.pipe, null()); vk.vkDestroyShaderModule(d, self.module, null()); vk.vkDestroyPipeline(d, self.enlarge, null()); vk.vkDestroyShaderModule(d, self.finer, null()); vk.vkDestroyPipeline(d, self.think, null()); if vk.blocks_of_4 { vk.vkDestroyPipeline(d, self.pack, null()); } vk.vkDestroyShaderModule(d, self.learned, null()); vk.vkDestroyPipelineLayout(d, self.layout, null()); vk.vkDestroyDescriptorSetLayout(d, self.set, null()); vk.destroy_buffer(&mut self.places); vk.destroy_buffer(&mut self.work);
    }
}
