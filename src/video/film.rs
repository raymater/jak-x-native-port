//! The films made again in high definition (see src/films), decoded by the video unit of the graphics card, a few pictures ahead.
//! The game goes on reading and decoding its own film, which alone sets the pace: what it shows is recognised, and the same picture
//! is taken from the new film. Without a new film, or without a video unit, the game's own picture is drawn.
use crate::core::locks::{Hold, Rest};
use super::vk::*;
use crate::core::stop::{env_on, guard};
use crate::films::{self, Index, Kind, Print};
use crate::{shader, sys};
use std::ptr::null;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
/// Pictures kept, and how many of them are made in advance.
pub const KEPT: usize = 8;
const AHEAD: i64 = 4;
/// The decoder's pictures, then their two parts copied apart: ten bits for H.265, eight for H.264.
pub fn formats(kind: Kind) -> (VkFormat, [VkFormat; 2]) { match kind { Kind::H265 => (VK_FORMAT_G10X6_B10X6R10X6_2PLANE_420_UNORM_3PACK16, [VK_FORMAT_R16_UNORM, VK_FORMAT_R16G16_UNORM]), Kind::H264 => (VK_FORMAT_G8_B8R8_2PLANE_420_UNORM, [VK_FORMAT_R8_UNORM, VK_FORMAT_R8G8_UNORM]) } }
/// What the brightest value of a part stands for, in steps of eight bits.
fn steps(kind: Kind) -> f32 { match kind { Kind::H265 => 65535.0 / 256.0, Kind::H264 => 255.0 } }
const FINAL: VkFormat = VK_FORMAT_A2B10G10R10_UNORM_PACK32;
/// Pictures that differ by more than this (160 for one step of brightness) are not the same.
const SAME: u32 = 500;
#[derive(Clone, Copy, Default)]
struct Slot { film: u32, picture: i64, value: u64, busy: u64, light: VkImageView, tint: VkImageView, steps: f32 } // value: when it is decoded; busy: the last frame that reads it
#[derive(Default)]
struct Desk { film: u32, name: String, own: Option<(&'static [u8], Kind)>, index: Option<Arc<Index>>, wanted: i64, slots: [Slot; KEPT], done: u64, w: u32, h: u32, stop: bool, dead: bool, decoded: u64 }
struct Exchange { desk: Mutex<Desk>, wake: Condvar, clock: VkSemaphore }
pub struct Films {
    vk: Arc<Vk>, x: Arc<Exchange>, thread: Option<std::thread::JoinHandle<()>>, patient: bool, picture: Image, shown: (u32, i64), set: VkDescriptorSetLayout, layout: VkPipelineLayout, pipe: VkPipeline, sampler: VkSampler, vs: VkShaderModule, fs: VkShaderModule,
    film: u32, last: i64, print: Option<(VkImageView, Print, u64)>, frames: u64, drawn: u64, wait: u64, given: u64, late: u64, lost: u64,
}
impl Films {
    /// `patient`: a run without a window, where every picture must be the right one however long it takes.
    pub fn new(vk: Arc<Vk>, patient: bool) -> Option<Films> {
        if vk.films.is_empty() || env_on("PS2RT_NO_FILMS") { return None; } let x = Arc::new(Exchange { desk: Mutex::default(), wake: Condvar::new(), clock: vk.semaphore(true) });
        let bind = |binding| VkDescriptorSetLayoutBinding { binding, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, descriptorCount: 1, stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT, ..Default::default() }; let (set, layout) = vk.layouts(&[bind(0), bind(1)], VK_SHADER_STAGE_FRAGMENT_BIT, 4);
        let (vs, fs) = (shader!(vk, "full.vert"), shader!(vk, "film.frag")); let pipe = vk.full_pipeline(layout, vs, fs, FINAL, 1, false); let mut sampler = VkSampler(0);
        let s = VkSamplerCreateInfo { magFilter: VK_FILTER_LINEAR, minFilter: VK_FILTER_LINEAR, addressModeU: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, addressModeV: VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, ..Default::default() }; check(vk.vkCreateSampler(vk.device, &s, null(), &mut sampler), "sampler");
        let (v, y) = (vk.clone(), x.clone()); let thread = std::thread::spawn(move || {
            sys::enter_thread("films"); let mut worker = None; let r = guard(|| work(&v, &y, &mut worker)); if let Err(e) | Ok(Err(e)) = r { eprintln!("[films] {e}; the game's own films are shown"); }
            y.desk.hold().dead = true; y.wake.notify_all(); drop(worker);
        });
        Some(Films { vk, x, thread: Some(thread), patient, picture: Image::default(), shown: (0, -1), set, layout, pipe, sampler, vs, fs, film: 0, last: -1, print: None, frames: 0, drawn: 0, wait: 0, given: 0, late: 0, lost: 0 })
    }
    /// Once per frame: a film the game has started gets ready.
    pub fn tick(&mut self) {
        self.frames += 1; let (n, name) = films::asked(); if n == self.film || (self.drawn + 3 > self.frames && self.last >= 0) { return; } // the end of the former film is still on the screen
        self.film = n; self.last = -1; self.print = None; let mut d = self.x.desk.hold(); d.film = n; d.name = name; d.index = None; d.wanted = 0; drop(d); self.x.wake.notify_all();
    }
    /// A video of the program's own instead: how many pictures it has, once the first can be asked for.
    pub fn open(&mut self, video: &'static [u8], kind: Kind) -> Option<usize> {
        if !self.vk.films.contains(&kind) { return None; } self.film += 1; self.last = -1; let mut d = self.x.desk.hold(); d.name = "logo".into(); (d.film, d.own, d.index, d.wanted) = (self.film, Some((video, kind)), None, 0); self.x.wake.notify_all(); let end = std::time::Instant::now() + Duration::from_secs(3);
        loop { if let Some(i) = &d.index { return Some(i.shots.len()); } let left = end.saturating_duration_since(std::time::Instant::now()); if d.dead || left.is_zero() { return None; } d = self.x.wake.rest_for(d, left); }
    }
    /// What a submission must wait for: a point of a counting semaphore.
    pub fn waits(&mut self) -> Option<(VkSemaphore, u64)> { let v = std::mem::take(&mut self.wait); (v != 0).then_some((self.x.clock, v)) }
    /// Every frame up to this one is finished.
    pub fn finished(&mut self, frame: u64) { self.x.desk.hold().done = frame; self.x.wake.notify_all(); }
    /// The new picture that replaces the one the game shows. `original`: names it; `print`: reads it; `frame`: the one being prepared.
    pub fn show(&mut self, original: VkImageView, print: impl FnOnce() -> Print, frame: u64, setup: VkCommandBuffer) -> Option<VkImageView> {
        self.drawn = self.frames; let index = { let d = self.x.desk.hold(); if d.dead { return None; } d.index.clone()? }; let n = index.prints.len() as i64;
        let (p, since) = match self.print { Some((v, p, t)) if v == original => (p, t), _ => (print(), self.frames) }; let new = since == self.frames && self.print.is_none_or(|q| q.0 != original); self.print = Some((original, p, since));
        if new || self.last < 0 {
            // the nearest picture among those that follow; the next one, all else being equal
            let next = self.last + 1; let best = |from: i64, to: i64| (from.max(0)..to.min(n)).map(|i| (films::distance(&p, &index.prints[i as usize]), i)).min_by_key(|(d, i)| (d * 8 + (i - next).unsigned_abs().min(400) as u32, *i));
            let mut found = best(self.last.max(0), next + 90); if found.is_none_or(|f| f.0 > SAME) { found = best(0, n); }
            match found { Some((d, i)) if d <= SAME => self.last = i, _ => { self.lost += 1; return None; } }
        }
        // while a still picture lasts, the pictures to come are followed by the clock
        let still = self.last + (self.frames - since) as i64 / 2; let wanted = if still < n && films::distance(&index.prints[still as usize], &p) < SAME / 4 { still } else { self.last };
        self.give(wanted, frame, setup)
    }
    /// The picture of that number, or the former one if it is not there in time.
    pub fn picture(&mut self, number: i64, frame: u64, setup: VkCommandBuffer) -> Option<VkImageView> { self.last = number; self.give(number, frame, setup) }
    fn give(&mut self, wanted: i64, frame: u64, setup: VkCommandBuffer) -> Option<VkImageView> {
        let name = (self.film, self.last); let mut d = self.x.desk.hold(); if wanted != d.wanted { d.wanted = wanted; self.x.wake.notify_all(); } if self.shown == name { return Some(self.picture.view); }
        let end = std::time::Instant::now() + Duration::from_millis(if self.patient { 5000 } else if self.shown.0 != self.film { 60 } else { 10 }); let at = self.last as usize % KEPT;
        let s = loop { let s = &mut d.slots[at]; if (s.film, s.picture) == name { s.busy = frame; break Some(*s); } let left = end.saturating_duration_since(std::time::Instant::now()); if left.is_zero() || d.dead { break None; } d = self.x.wake.rest_for(d, left); }; let (w, h) = (d.w, d.h); drop(d);
        let Some(s) = s else { self.late += 1; return (self.shown.0 == self.film).then_some(self.picture.view); }; self.given += 1;
        let vk = &self.vk; if (self.picture.w, self.picture.h) != (w, h) { if self.picture.there() { return None; } self.picture = vk.image(w, h, FINAL, COLOR_USE, 1, 1, setup); }
        let i = [s.light, s.tint].map(|v| VkDescriptorImageInfo { sampler: self.sampler, imageView: v, imageLayout: VK_IMAGE_LAYOUT_GENERAL }); let writes: [_; 2] = std::array::from_fn(|n| VkWriteDescriptorSet { dstBinding: n as u32, descriptorCount: 1, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, pImageInfo: &i[n], ..Default::default() });
        vk.paint_with(setup, self.pipe, self.layout, VK_SHADER_STAGE_FRAGMENT_BIT, &writes, self.picture.view, rect(0, 0, w, h), Some(rect(0, 0, w, h)), &[s.steps]); self.shown = name; self.wait = self.wait.max(s.value); Some(self.picture.view)
    }
    pub fn report(&self) { let d = self.x.desk.hold(); if d.decoded > 0 { eprintln!("[films] pictures decoded={} shown={} late={} not recognised={}", d.decoded, self.given, self.late, self.lost); } }
}
impl Drop for Films {
    fn drop(&mut self) {
        self.x.desk.hold().stop = true; self.x.wake.notify_all(); if let Some(t) = self.thread.take() { let _ = t.join(); } let (vk, d) = (&self.vk, self.vk.device); vk.all_idle(); vk.destroy(&mut self.picture);
        vk.vkDestroyPipeline(d, self.pipe, null()); vk.vkDestroyPipelineLayout(d, self.layout, null()); vk.vkDestroyDescriptorSetLayout(d, self.set, null()); vk.vkDestroySampler(d, self.sampler, null()); vk.vkDestroyShaderModule(d, self.vs, null()); vk.vkDestroyShaderModule(d, self.fs, null()); vk.vkDestroySemaphore(d, self.x.clock, null());
    }
}
// ---- the decoder, in its own thread
#[cfg(not(target_os = "macos"))] use super::unit::{Decoder, Video};
#[cfg(target_os = "macos")] use sys::film::{Decoder, Video};
/// Where a video is read from: a converted film, or the program itself.
enum Source { File(std::fs::File), Own(&'static [u8]) }
impl Source {
    /// How much could be read, at most what `to` holds.
    fn read(&self, to: &mut [u8], at: u64) -> usize {
        match self { Source::File(f) => { let n = f.metadata().map_or(0, |m| m.len()).saturating_sub(at).min(to.len() as u64) as usize; if crate::sys::read_at(f, &mut to[..n], at).is_ok() { n } else { 0 } } Source::Own(d) => { let d = d.get(at as usize..).unwrap_or(&[]); let n = d.len().min(to.len()); to[..n].copy_from_slice(&d[..n]); n } }
    }
}
fn work(vk: &Arc<Vk>, x: &Exchange, decoder: &mut Option<Decoder>) -> Result<(), String> {
    let mut film = 0; let mut now: Option<(Source, Arc<Index>, Video)> = None; let mut next = 0i64;
    loop {
        // what to do next
        let mut d = x.desk.hold(); if d.stop { return Ok(()); }
        if d.film != film {
            film = d.film; let (name, own) = (d.name.clone(), d.own); drop(d); next = 0; now = None;
            let found = match own { Some((v, k)) => Some((Index { shots: films::convert::shots(v, k), prints: vec![] }, Source::Own(v), k)), None => vk.films.iter().find_map(|k| Some((Index::load(&name, *k)?, Source::File(std::fs::File::open(k.film(&name)).ok()?), *k))) };
            let Some((index, file, kind)) = found else { continue }; let index = Arc::new(index); let mut start = vec![0; 4096]; let n = file.read(&mut start, 0);
            let Some(h) = Video::read(&start[..n], kind) else { eprintln!("[films] {name}: unexpected video, converted by another version?"); continue }; let biggest = index.shots.iter().map(|s| s.size as u64).max().unwrap(); let size = h.size(); let (w, high, _) = size;
            if decoder.as_ref().is_some_and(|c| !c.suits(kind, size, biggest)) { decoder.as_ref().unwrap().rest(); let mut d = x.desk.hold(); while !d.stop && d.slots.iter().any(|s| s.busy > d.done) { d = x.wake.rest(d); } d.slots = Default::default(); drop(d); *decoder = None; }
            if decoder.is_none() { *decoder = Some(Decoder::new(vk, x.clock, &h, biggest.max(2 << 20))?); } let c = decoder.as_mut().unwrap(); c.describe(&h)?;
            let mut d = x.desk.hold(); (d.w, d.h) = (w, high); if d.film == film { d.index = Some(index.clone()); eprintln!("[films] {name} in {w}x{high}, {}, decoded by the graphics card", kind.name()); } drop(d); x.wake.notify_all(); now = Some((file, index, h)); continue;
        }
        let Some((file, index, h)) = &now else { drop(x.wake.rest(d)); continue }; let n = index.shots.len() as i64; let wanted = d.wanted.clamp(0, n - 1);
        let key = (0..=wanted).rev().find(|i| index.shots[*i as usize].key).unwrap_or(0); if wanted < next - KEPT as i64 + 1 || key > next { next = key; } // another place of the film
        let at = next as usize % KEPT; if next >= n || next > wanted + AHEAD || d.slots[at].busy > d.done { drop(x.wake.rest(d)); continue; }
        d.slots[at].film = 0; drop(d); let shot = index.shots[next as usize]; let c = decoder.as_mut().unwrap(); c.wait(at)?;
        let room = c.room(at, shot.size as usize); if file.read(room, shot.at) < room.len() { return Err("a film cannot be read to its end".into()); }
        let value = c.decode(h, at, shot.size, next)?; let [light, tint] = c.seen(at); let mut d = x.desk.hold(); let busy = d.slots[at].busy; d.slots[at] = Slot { film, picture: next, value, busy, light, tint, steps: steps(h.kind()) }; d.decoded += 1; drop(d); x.wake.notify_all(); next += 1;
    }
}
