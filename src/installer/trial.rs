//! Is the computer fast enough? Two short trials that resemble the game's work, measured against what a race costs. Their scales come
//! from a computer where both were timed: Ryzen 7 3800X and GeForce RTX 3070, races played without waiting on some of the cores only.
use crate::video::vk::*;
use crate::{shader, sys};
use std::{hint::black_box, ptr::null};
/// The game keeps three threads busy: its own processor, the vector unit with the pictures' geometry, and drawing.
const THREADS: usize = 3;
/// What the slowest of a thousand pictures leaves of a sixtieth of a second, times how long the trial takes there (milliseconds).
const PROCESSOR: f32 = 1.28 * 3.35;
const GRAPHICS: f32 = 5.3 * 4.71;
/// Mixed work, as the translated game does: whole numbers and branches nobody can foresee, reads all over a few megabytes, matrices.
fn work(memory: &mut [u32], seed: u32) -> u32 {
    let mut x = seed | 1; let mask = memory.len() - 1; let mut v = [1.0f32, 2.0, 3.0, 1.0]; let m = [[0.9f32, 0.1, 0.0, 0.0], [-0.1, 0.9, 0.05, 0.0], [0.0, -0.05, 0.95, 0.0], [0.01, 0.02, 0.03, 1.0]]; let mut sum = 0u32;
    for i in 0..400_000u32 {
        x ^= x << 13; x ^= x >> 17; x ^= x << 5; let at = (x >> 7) as usize & mask; let old = memory[at];
        if x & 3 == 0 { memory[at] = old.wrapping_add(x); } else if old & 64 != 0 { sum = sum.rotate_left(5) ^ old; } else { sum = sum.wrapping_add(x / (i % 7 + 1)); }
        if i % 4 == 0 { let mut o = [0.0f32; 4]; for (r, c) in m.iter().zip(v) { for (o, r) in o.iter_mut().zip(r) { *o += r * c; } } let l = 1.0 / (o[0] * o[0] + o[1] * o[1] + o[2] * o[2] + 0.1).sqrt(); v = o.map(|o| o * l); }
    }
    sum ^ v[0].to_bits()
}
/// Milliseconds for one round on each of the threads at once: the best of a few series, the computer having other things to do.
fn processor_time() -> f32 {
    const ROUNDS: u32 = 25; let mut memory = vec![vec![1u32; 1 << 20]; THREADS]; let mut series = || { let t = sys::now(); std::thread::scope(|s| for m in &mut memory { s.spawn(|| for i in 0..ROUNDS { black_box(work(black_box(m), i + 1)); }); }); sys::now() - t };
    (0..5).map(|_| series()).min().unwrap() as f32 / 1e6 / ROUNDS as f32
}
/// How many times the least the game needs. A poor result may come from what the computer does elsewhere just then (an update, the copy of the disc): it is tried again before it is believed.
pub fn processor() -> f32 { let mut t = processor_time(); for _ in 0..3 { if PROCESSOR / t >= 1.15 { break; } std::thread::sleep(std::time::Duration::from_millis(1500)); t = t.min(processor_time()); } eprintln!("[trial] processor: {t:.3} ms"); PROCESSOR / t }
/// Milliseconds for a hundred enlargements of one picture.
fn graphics_time(vk: &Vk) -> f32 {
    const W: u32 = 1280; const H: u32 = 720; let (pool, [c]) = vk.commands_for::<1>(0, VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT); let send = || { check(vk.vkEndCommandBuffer(c), "commands"); let b = VkCommandBufferSubmitInfo { commandBuffer: c, ..Default::default() }; vk.submit(vk.queue, &VkSubmitInfo2 { commandBufferInfoCount: 1, pCommandBufferInfos: &b, ..Default::default() }, VkFence(0)); vk.idle(vk.queue); };
    vk.start(c); let mut i = [(); 2].map(|_| vk.image(W, H, vk.fine, COLOR_USE | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, 1, c)); for i in &i { vk.vkCmdClearColorImage(c, i.image, VK_IMAGE_LAYOUT_GENERAL, &VkClearColorValue { float32: [0.3, 0.5, 0.2, 1.0] }, 1, &whole(VK_IMAGE_ASPECT_COLOR_BIT)); } send();
    let (vs, fs) = (shader!(vk, "full.vert"), shader!(vk, "easu.frag")); let (set, layout) = vk.layout(VK_SHADER_STAGE_FRAGMENT_BIT, 48); let pipe = vk.full_pipeline(layout, vs, fs, vk.fine, 1, false); let mut sampler = VkSampler(0); check(vk.vkCreateSampler(vk.device, &VkSamplerCreateInfo { magFilter: VK_FILTER_LINEAR, minFilter: VK_FILTER_LINEAR, ..Default::default() }, null(), &mut sampler), "sampler");
    let area = VkRect2D { extent: VkExtent2D { width: W, height: H }, ..Default::default() }; let from = sys::now(); let mut best = i64::MAX;
    while sys::now() - from < 700_000_000 { // long enough for a card at rest to wake up
        vk.start(c); for k in 0..100 { vk.paint(c, pipe, layout, VK_SHADER_STAGE_FRAGMENT_BIT, sampler, i[k & 1].view, i[k & 1 ^ 1].view, area, None, &[W as f32, H as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]); } let t = sys::now(); send(); best = best.min(sys::now() - t);
    }
    let d = vk.device; vk.vkDestroyPipeline(d, pipe, null()); vk.vkDestroySampler(d, sampler, null()); vk.vkDestroyPipelineLayout(d, layout, null()); vk.vkDestroyDescriptorSetLayout(d, set, null()); for m in [vs, fs] { vk.vkDestroyShaderModule(d, m, null()); } for i in &mut i { vk.destroy(i); } vk.vkDestroyCommandPool(d, pool, null());
    best as f32 / 1e6
}
pub fn graphics(vk: &Vk) -> f32 { let t = graphics_time(vk); eprintln!("[trial] graphics card: {t:.3} ms"); GRAPHICS / t }
