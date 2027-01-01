//! Textures drawn afresh with more points (finer.comp, learned.comp), apart from the picture: they leave in batches of their own, small enough not to delay
//! it, and a counting semaphore tells when each is done. Meanwhile the game's own texture shows. The part of the card that calculates beside the
//! drawing was tried for this: no faster, and NVIDIA's driver 620 lost the card once in fifteen first launches.
use super::decode::{Decoder, Level, Step};
use super::vk::*;
use crate::gs::vram::Vram;
use std::{collections::VecDeque, ptr::null, sync::Arc};
/// Batches of textures, and lists of commands, under way at the same time.
const BATCHES: usize = 3;
const SLICES: usize = 4;
const RAW: u64 = 6 << 20;
/// The most points of one batch, as the console has them: what the decoder has room for.
const MOST: u64 = 1 << 17;
struct Slice { pool: VkCommandPool, cmd: VkCommandBuffer, value: u64, cost: u64 }
/// A texture as the console stores it, to be drawn `times` larger.
pub struct Order<'a> { pub levels: &'a [Level], pub palette: &'a [u32], pub texa: u64, pub times: u32, pub over: [bool; 2], pub fill: bool, pub packed: bool } // packed: into blocks, four times smaller
/// `clock` counts batches that are there, `beat` the lists of commands that are done. A batch leaves over several pictures, so that none of them is late.
pub struct Finer { vk: Arc<Vk>, clock: VkSemaphore, beat: VkSemaphore, value: u64, beats: u64, raws: [(Buffer, u64); BATCHES], slices: [Slice; SLICES], times: VkQueryPool, speed: f64, steps: VecDeque<Step>, open: bool, used: u64, points: u64, decoder: Decoder, made: u64, late: u64, wait: u64, whole: bool }
impl Finer {
    /// `whole`: a batch leaves at once, for pictures that must not depend on the computer's speed.
    pub fn new(vk: Arc<Vk>, whole: bool) -> Finer {
        let slices = std::array::from_fn(|_| { let (pool, [cmd]) = vk.commands_for(0, VK_COMMAND_POOL_CREATE_TRANSIENT_BIT); Slice { pool, cmd, value: 0, cost: 0 } }); let mut times = VkQueryPool(0); let q = VkQueryPoolCreateInfo { queryType: VK_QUERY_TYPE_TIMESTAMP, queryCount: SLICES as u32 * 2, ..Default::default() }; check(vk.vkCreateQueryPool(vk.device, &q, null(), &mut times), "query pool");
        Finer { clock: vk.semaphore(true), beat: vk.semaphore(true), value: 0, beats: 0, raws: std::array::from_fn(|_| (vk.buffer(RAW, VK_BUFFER_USAGE_STORAGE_BUFFER_BIT, false), 0)), slices, times, speed: 3e8, steps: VecDeque::new(), open: false, used: 0, points: 0, decoder: Decoder::new(vk.clone(), 96 << 20), made: 0, late: 0, wait: 0, whole, vk }
    }
    fn at(&self, s: VkSemaphore) -> u64 { let mut v = 0; check(self.vk.vkGetSemaphoreCounterValue(self.vk.device, s, &mut v), "reading the clock"); v }
    /// Starts a list of commands; None: they are all under way.
    fn start(&mut self) -> Option<VkCommandBuffer> {
        let (n, vk) = (self.beats as usize % SLICES, self.vk.clone()); let s = &self.slices[n]; if s.value > 0 && self.at(self.beat) < s.value { if !self.whole { return None; } self.until(self.beat, s.value); }
        let q = n as u32 * 2; if s.cost > 1 << 24 { let mut t = [0u64; 2]; if vk.vkGetQueryPoolResults(vk.device, self.times, q, 2, 16, t.as_mut_ptr().cast(), 8, VK_QUERY_RESULT_64_BIT) == VK_SUCCESS { let ms = t[1].saturating_sub(t[0]) as f64 * vk.props.limits.timestampPeriod as f64 / 1e6; if ms > 0.05 { self.speed = self.speed * 0.8 + s.cost as f64 / ms * 0.2; } } }
        let c = s.cmd; vk.vkResetCommandPool(vk.device, s.pool, 0); vk.start(c); vk.vkCmdResetQueryPool(c, self.times, q, 2); vk.vkCmdWriteTimestamp(c, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, self.times, q); self.slices[n].cost = 0; Some(c)
    }
    /// Takes this texture into the next batch: the picture to be, and the value the clock has when it is there. None: no room now, ask again at another picture.
    pub fn add(&mut self, v: &Vram, o: &Order) -> Option<(Image, u64)> {
        let at = self.value as usize % BATCHES;
        if !self.open { let busy = self.raws[at].1; if busy > 0 && self.whole { self.until(self.clock, busy); } if !self.steps.is_empty() || (busy > 0 && self.at(self.clock) < busy) || self.start().is_none() { self.late += 1; return None; } self.used = 0; self.points = 0; self.open = true; }
        let vk = self.vk.clone(); let (w, h) = (o.levels[0].w * o.times, o.levels[0].h * o.times); let points = o.levels[0].w as u64 * o.levels[0].h as u64; let (raw, _) = &self.raws[at]; let c = self.slices[self.beats as usize % SLICES].cmd; let bytes: u64 = o.levels.iter().map(|l| Decoder::weight(l, o.palette)).sum();
        if (self.points > 0 && self.points + points > MOST) || self.used + bytes > RAW { self.late += 1; return None; } self.points += points; self.made += 1;
        let extra = o.times.ilog2(); self.decoder.packed = o.packed; let image = vk.image(w, h, if o.packed { VK_FORMAT_BC7_UNORM_BLOCK } else { VK_FORMAT_R8G8B8A8_UNORM }, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, o.levels.len() as u32 + extra, 1, c);
        for (i, l) in o.levels.iter().enumerate() { assert!(self.decoder.add(c, raw, &mut self.used, v, *l, o.palette, o.texa, image.image, i as u32 + extra)); if i == 0 { self.decoder.enlarge(c, raw, o.times, o.over, o.fill, image.image); } }
        Some((image, self.value + 1))
    }
    /// Sends off the next part of what there is to do: about `ms` milliseconds of the card's time.
    pub fn send(&mut self, ms: f64) {
        let vk = self.vk.clone(); let c = if std::mem::take(&mut self.open) { self.value += 1; let at = (self.value - 1) as usize % BATCHES; self.raws[at].1 = self.value; let c = self.slices[self.beats as usize % SLICES].cmd; self.decoder.first(c, &self.raws[at].0); self.steps = self.decoder.steps().into(); c } else if self.steps.is_empty() { return; } else { match self.start() { Some(c) => c, None => return } };
        let (n, raw) = (self.beats as usize % SLICES, &self.raws[(self.value - 1) as usize % BATCHES].0); let most = if self.whole { u64::MAX } else { (self.speed * ms) as u64 }; let (mut cost, mut bound) = (0, None); vk.barrier(c);
        while let Some(s) = self.steps.front() { if cost > 0 && cost + s.cost() > most { break; } cost += s.cost(); self.decoder.step(c, raw, s, &mut bound); self.steps.pop_front(); }
        vk.barrier(c); vk.vkCmdWriteTimestamp(c, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, self.times, n as u32 * 2 + 1); check(vk.vkEndCommandBuffer(c), "command buffer"); self.beats += 1; self.slices[n].value = self.beats; self.slices[n].cost = cost;
        let i = VkCommandBufferSubmitInfo { commandBuffer: c, ..Default::default() }; let s = [(self.beat, self.beats), (self.clock, self.value)].map(|(semaphore, value)| VkSemaphoreSubmitInfo { semaphore, value, stageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, ..Default::default() });
        vk.submit(vk.queue, &VkSubmitInfo2 { commandBufferInfoCount: 1, pCommandBufferInfos: &i, signalSemaphoreInfoCount: if self.steps.is_empty() { 2 } else { 1 }, pSignalSemaphoreInfos: s.as_ptr(), ..Default::default() }, VkFence(0));
    }
    fn until(&self, s: VkSemaphore, v: u64) { let w = VkSemaphoreWaitInfo { semaphoreCount: 1, pSemaphores: &s, pValues: &v, ..Default::default() }; check(self.vk.vkWaitSemaphores(self.vk.device, &w, 5_000_000_000), "waiting for textures"); }
    /// How far the clock is; `until`: waits for that value, for pictures that must not depend on the computer's speed.
    pub fn reached(&self, until: Option<u64>) -> u64 { if let Some(v) = until { self.until(self.clock, v); } self.at(self.clock) }
    /// A texture of that value is going to be drawn with: what the next picture has to wait for, though it is there already.
    pub fn used(&mut self, value: u64) { self.wait = self.wait.max(value); }
    pub fn waits(&mut self) -> Option<(VkSemaphore, u64)> { let v = std::mem::take(&mut self.wait); (v != 0).then_some((self.clock, v)) }
    pub fn report(&self) { if self.made > 0 { eprintln!("[textures] drawn afresh: {} in {} batches, {} parts, put off {} times; {:.0} million products a millisecond", self.made, self.value, self.beats, self.late, self.speed / 1e6); } }
}
impl Drop for Finer { fn drop(&mut self) { let (vk, d) = (self.vk.clone(), self.vk.device); vk.all_idle(); for (b, _) in &mut self.raws { vk.destroy_buffer(b); } for s in &self.slices { vk.vkDestroyCommandPool(d, s.pool, null()); } vk.vkDestroyQueryPool(d, self.times, null()); for s in [self.clock, self.beat] { vk.vkDestroySemaphore(d, s, null()); } } }
