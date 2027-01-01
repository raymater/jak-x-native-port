//! The way from the console's finished picture to the screen: smoothing, enlarging, sharpening, colours, then the window.
//! Works on a thread and a graphics queue of its own, so that the desktop never holds the game back.
use crate::core::locks::{Hold, Rest};
use super::{overlay::Overlay, rate::Hdr, vk::*};
use crate::core::stop::{env_on, guard};
use crate::settings::Controls;
use crate::{shader, stop, sys};
use std::collections::HashMap;
use std::ptr::null;
use std::sync::{Arc, Condvar, Mutex, atomic::{AtomicU64, Ordering::Relaxed}};
pub const COLOR: VkFormat = VK_FORMAT_R8G8B8A8_UNORM;
const FRAGMENT: VkShaderStageFlags = VK_SHADER_STAGE_FRAGMENT_BIT;
/// Pictures between two steps.
#[derive(Default)]
pub struct Steps([Image; 5]); // the last: the whole picture and what is written over it, before it leaves for an HDR screen
#[derive(Clone, Copy, PartialEq, Default)]
enum Stage { #[default] Free, Filling, Waiting, Showing }
#[derive(Clone, Copy, Default)]
struct Slot { scene: Image, after: u64, used: u64, stage: Stage, film: bool, between: bool, tick: i64 }
/// A picture lent to the renderer: `at` names it when it comes back.
pub struct Lent { at: usize, pub scene: Image, pub film: bool, pub between: bool, pub tick: i64 } // film: a video, which also gets some sharpening; between: drawn halfway between the game's one before and its own; tick: when the console would have shown it
#[derive(Clone, Copy)]
enum Kind { Fxaa, Easu, Sharpen, Last, Hdr }
/// How a picture leaves for an HDR screen. white: how bright the white of films, menus and texts is, in candelas per square metre; more: how many times brighter the brightest lights of a race are, 1 for none;
/// share: macOS takes light in proportion to its own white.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light { pub white: f32, pub more: f32, pub share: bool }
/// Brighter than white, but not up to what the screen can do at most: it only holds that for a moment, on a small part of itself, and nothing of the game was made for more.
fn most(h: &Hdr) -> f32 { if h.peak > 0.0 { (0.9 * h.peak / white(h)).clamp(1.0, 2.5) } else { 2.0 } }
/// The white the system gives to ordinary programs, so that the game's looks the same; else the one agreed upon for HDR (BT.2408).
fn white(h: &Hdr) -> f32 { if h.white > 0.0 { h.white.clamp(80.0, 480.0) } else { 203.0 } }
/// Holds more than white, and can be drawn over, on every card.
const LIT: VkFormat = VK_FORMAT_R16G16B16A16_SFLOAT;
/// The finishing steps, usable from any thread.
struct Finisher { vk: Arc<Vk>, controls: Arc<Controls>, set_layout: VkDescriptorSetLayout, layout: VkPipelineLayout, sampler: VkSampler, vs: VkShaderModule, fs: [VkShaderModule; 5], pipes: Mutex<HashMap<(VkFormat, u32), VkPipeline>> }
impl Finisher {
    fn new(vk: Arc<Vk>, controls: Arc<Controls>) -> Finisher {
        let vs = shader!(vk, "full.vert"); let fs = [shader!(vk, "fxaa.frag"), shader!(vk, "easu.frag"), shader!(vk, "sharpen.frag"), shader!(vk, "final.frag"), shader!(vk, "hdr.frag")]; let (set_layout, layout) = vk.layout(FRAGMENT, 48);
        let edge = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE; let i = VkSamplerCreateInfo { magFilter: VK_FILTER_LINEAR, minFilter: VK_FILTER_LINEAR, addressModeU: edge, addressModeV: edge, addressModeW: edge, ..Default::default() }; let mut sampler = VkSampler(0); check(vk.vkCreateSampler(vk.device, &i, null(), &mut sampler), "sampler");
        Finisher { vk, controls, set_layout, layout, sampler, vs, fs, pipes: Mutex::default() }
    }
    fn fit(&self, i: &mut Image, w: u32, h: u32, c: VkCommandBuffer, dead: &mut Vec<Image>) { self.fit_as(i, w, h, self.vk.fine, c, dead); }
    fn fit_as(&self, i: &mut Image, w: u32, h: u32, f: VkFormat, c: VkCommandBuffer, dead: &mut Vec<Image>) { if i.there() && i.w == w && i.h == h { return; } if i.there() { dead.push(*i); } *i = self.vk.image(w, h, f, COLOR_USE, 1, 1, c); }
    fn pass(&self, c: VkCommandBuffer, k: Kind, from: VkImageView, to: VkImageView, f: VkFormat, area: VkRect2D, p: [f32; 12]) {
        let pipe = *self.pipes.hold().entry((f, k as u32)).or_insert_with(|| self.vk.full_pipeline(self.layout, self.vs, self.fs[k as usize], f, 1, false)); self.vk.paint(c, pipe, self.layout, FRAGMENT, self.sampler, from, to, area, None, &p);
    }
    /// The finishing steps, what is written over the picture, and the way to the screen.
    #[allow(clippy::too_many_arguments)]
    fn whole(&self, over: &mut Overlay, c: VkCommandBuffer, scene: &Image, film: bool, t: &mut Steps, dead: &mut Vec<Image>, to: VkImageView, f: VkFormat, area: VkRect2D, light: Option<Light>) {
        let sheet = self.controls.sheet(); let Some(l) = light else { self.finish(c, scene, film, t, dead, to, f, area, 0.0); over.draw(c, &sheet, to, f, area); return }; let (w, h) = (area.extent.width, area.extent.height); let mut lit = std::mem::take(&mut t.0[4]); self.fit_as(&mut lit, w, h, LIT, c, dead);
        self.finish(c, scene, film, t, dead, lit.view, LIT, rect(0, 0, w, h), if film { 1.0 } else { l.more }); over.draw(c, &sheet, lit.view, LIT, rect(0, 0, w, h)); let mut p = [0.0; 12]; p[..4].copy_from_slice(&[w as f32, h as f32, l.white, l.share as u8 as f32]); self.pass(c, Kind::Hdr, lit.view, to, f, area, p); t.0[4] = lit;
    }
    #[allow(clippy::too_many_arguments)]
    fn finish(&self, c: VkCommandBuffer, scene: &Image, film: bool, t: &mut Steps, dead: &mut Vec<Image>, to: VkImageView, f: VkFormat, area: VkRect2D, more: f32) {
        let set = self.controls.video(); let crisp = if set.sharpen <= 0.0 { 0.85 } else { set.sharpen }; let mut from = scene.view; let (mut w, mut h) = (scene.w, scene.h); let VkExtent2D { width: ow, height: oh } = area.extent; let grow = set.fsr > 0 && ow >= w && oh >= h && (ow > w || oh > h);
        let numbers = |v: &[f32]| { let mut p = [0.0; 12]; p[..v.len()].copy_from_slice(v); p }; let [a, b, s, small, _] = &mut t.0; let (sw, sh) = (w as f32, h as f32);
        if set.fxaa && !film { self.fit(a, w, h, c, dead); self.pass(c, Kind::Fxaa, from, a.view, self.vk.fine, rect(0, 0, w, h), numbers(&[sw, sh, 1.0 / sw, 1.0 / sh, 0.75])); from = a.view; }
        if grow { self.fit(b, ow, oh, c, dead); self.pass(c, Kind::Easu, from, b.view, self.vk.fine, rect(0, 0, ow, oh), numbers(&[sw, sh])); from = b.view; (w, h) = (ow, oh); }
        // A smaller window: the picture is reduced first, so that the sharpening shows, and costs less.
        else if (film || set.sharpen > 0.0) && ow <= w && oh <= h && (ow < w || oh < h) { self.fit(small, ow, oh, c, dead); self.pass(c, Kind::Last, from, small.view, self.vk.fine, rect(0, 0, ow, oh), numbers(&[sw, sh, ow as f32, oh as f32])); from = small.view; (w, h) = (ow, oh); }
        let (sw, sh) = (w as f32, h as f32);
        if grow || film || set.sharpen > 0.0 { self.fit(s, w, h, c, dead); self.pass(c, Kind::Sharpen, from, s.view, self.vk.fine, rect(0, 0, w, h), numbers(&[sw, sh, 0.0, 0.0, crisp, if grow || film { 0.0 } else { 1.0 }])); from = s.view; }
        self.pass(c, Kind::Last, from, to, f, area, numbers(&[sw, sh, ow as f32, oh as f32, set.colours as f32, set.crt, 224.0, set.vivid, more]));
    }
}
impl Drop for Finisher {
    fn drop(&mut self) {
        let (vk, d) = (&self.vk, self.vk.device); for p in self.pipes.get_mut().unwrap_or_else(|e| e.into_inner()).values() { vk.vkDestroyPipeline(d, *p, null()); } for m in self.fs.iter().chain([&self.vs]) { vk.vkDestroyShaderModule(d, *m, null()); }
        vk.vkDestroySampler(d, self.sampler, null()); vk.vkDestroyPipelineLayout(d, self.layout, null()); vk.vkDestroyDescriptorSetLayout(d, self.set_layout, null());
    }
}
#[derive(Default)]
struct Desk { slots: [Slot; 7], stop: bool, error: Option<String>, skipped: u64, report: String }
struct Exchange { desk: Mutex<Desk>, wake: Condvar, ready: VkSemaphore, done: VkSemaphore, between: AtomicU64 } // between: how many pictures in between were shown
/// Where finished pictures are handed over to the window, from any thread.
#[derive(Clone)]
pub struct Feed { vk: Arc<Vk>, x: Arc<Exchange>, window: bool, trace: bool }
pub struct Display { vk: Arc<Vk>, finisher: Arc<Finisher>, overlay: Overlay, x: Arc<Exchange>, thread: Option<std::thread::JoinHandle<()>>, pub feed: Feed }
impl Display {
    pub fn new(vk: Arc<Vk>, controls: Arc<Controls>, window: bool) -> Display {
        let finisher = Arc::new(Finisher::new(vk.clone(), controls.clone())); let x = Arc::new(Exchange { desk: Mutex::default(), wake: Condvar::new(), ready: vk.semaphore(true), done: vk.semaphore(true), between: AtomicU64::new(0) });
        let thread = window.then(|| { let (f, x) = (finisher.clone(), x.clone()); std::thread::spawn(move || { sys::enter_thread("display"); let r = guard(|| Screen::new(f, &x).work(&x)); if let Err(e) = r { x.desk.hold().error = Some(e); } }) });
        let feed = Feed { vk: vk.clone(), x: x.clone(), window, trace: env_on("PS2RT_TRACE_PACE") }; Display { overlay: Overlay::new(vk.clone()), vk, finisher, x, thread, feed }
    }
    /// For pictures taken by the tests.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(&mut self, c: VkCommandBuffer, scene: &Image, film: bool, t: &mut Steps, dead: &mut Vec<Image>, to: VkImageView, f: VkFormat, area: VkRect2D, light: Option<Light>) { self.finisher.whole(&mut self.overlay, c, scene, film, t, dead, to, f, area, light); }
    pub fn release(&self, t: &mut Steps) { for i in &mut t.0 { self.vk.destroy(i); } }
    pub fn report(&self) { let d = self.x.desk.hold(); if self.thread.is_some() { eprintln!("[display] {}, skipped={}", d.report, d.skipped); } }
}
impl Feed {
    fn skip(&self, d: &mut Desk) { d.skipped += 1; if self.trace { eprintln!("[display] skipped a picture at {:.2}", sys::now() as f64 / 1e9 % 10000.0); } }
    /// A picture of that size to fill, or none if the screen is behind.
    pub fn take(&self, w: u32, h: u32, setup: VkCommandBuffer) -> Option<Lent> {
        if !self.window { return None; } let mut v = 0; check(self.vk.vkGetSemaphoreCounterValue(self.vk.device, self.x.done, &mut v), "display clock"); let mut d = self.x.desk.hold(); if let Some(e) = &d.error { stop!("display: {e}"); }
        let Some(at) = d.slots.iter().position(|s| s.stage == Stage::Free && s.used <= v) else { self.skip(&mut d); return None }; let s = &mut d.slots[at]; s.stage = Stage::Filling;
        if s.scene.w != w || s.scene.h != h { self.vk.destroy(&mut s.scene); s.scene = self.vk.image(w, h, self.vk.fine, COLOR_USE, 1, 1, setup); } Some(Lent { at, scene: s.scene, film: false, between: false, tick: 0 })
    }
    /// It is filled once `ready` reaches that value. Those of the last period may still wait for their turn; older ones no longer matter.
    pub fn give(&self, l: Lent, after: u64) {
        let mut d = self.x.desk.hold(); while let Some(o) = d.slots.iter_mut().find(|s| s.stage == Stage::Waiting && (l.tick == 0 || s.tick < l.tick - PERIOD * 3 / 2)) { o.stage = Stage::Free; self.skip(&mut d); }
        let s = &mut d.slots[l.at]; s.after = after; s.film = l.film; s.between = l.between; s.tick = l.tick; s.stage = Stage::Waiting; drop(d); self.x.wake.notify_one();
    }
    pub fn ready(&self) -> VkSemaphore { self.x.ready }
    /// How many pictures in between were shown.
    pub fn between(&self) -> u64 { self.x.between.load(Relaxed) }
}
impl Drop for Display {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() { self.x.desk.hold().stop = true; self.x.wake.notify_all(); let _ = t.join(); } let (vk, d) = (&self.vk, self.vk.device); vk.all_idle();
        for s in &mut self.x.desk.hold().slots { vk.destroy(&mut s.scene); } vk.vkDestroySemaphore(d, self.x.ready, null()); vk.vkDestroySemaphore(d, self.x.done, null());
    }
}
#[derive(Default)]
struct Frame { pool: VkCommandPool, cmd: VkCommandBuffer, fence: VkFence, acquired: VkSemaphore, pending: bool, dead: Vec<Image> }
/// The window's side, alive on the display thread only. light: the window takes HDR; glow: how far the lights of the race have come, from 0 to 1.
struct Screen { f: Arc<Finisher>, overlay: Overlay, vk: Arc<Vk>, frames: [Frame; 3], at: usize, steps: Steps, ready: VkSemaphore, done: VkSemaphore, done_at: u64, chain: VkSwapchainKHR, format: VkFormat, size: VkExtent2D, images: Vec<(VkImage, VkImageView, VkSemaphore)>, stale: bool, mode: VkPresentModeKHR, calm: VkPresentModeKHR, wish: (bool, bool, bool), light: Option<Light>, glow: f32, flip: Flip, direct: u64, shown: u64, waited: i64, handed: i64, beat: Beat, trace: bool }
/// The way pictures are handed to the screen, by what the player wants and what the screen does. Vertical synchronisation: each at a refresh of the screen, or at once if
/// it comes late. Without it: at once if the screen waits for the pictures, else the newest at each refresh.
fn way(vsync: bool, vrr: bool) -> VkPresentModeKHR { match (vsync, vrr) { (true, _) => VK_PRESENT_MODE_FIFO_RELAXED_KHR, (false, true) => VK_PRESENT_MODE_IMMEDIATE_KHR, (false, false) => VK_PRESENT_MODE_MAILBOX_KHR } }
/// Two of these ways may cut a picture in half (tearing): when it arrives while the screen is still drawing the one before. Such a picture takes a way that never does, from this
/// list; all of them do if the driver cannot tell pictures apart.
const CALM: [VkPresentModeKHR; 3] = [VK_PRESENT_MODE_MAILBOX_KHR, LATEST_READY, VK_PRESENT_MODE_FIFO_KHR];
/// The way of the swapchain, and the one of the pictures that would be cut. also: the ways it can pass to.
fn ways(want: VkPresentModeKHR, has: &[VkPresentModeKHR], also: impl Fn(VkPresentModeKHR) -> Vec<VkPresentModeKHR>) -> (VkPresentModeKHR, VkPresentModeKHR) {
    let calm = |l: &[VkPresentModeKHR]| CALM.into_iter().find(|m| l.contains(m)); let alone = calm(has).unwrap_or(VK_PRESENT_MODE_FIFO_KHR); if CALM.contains(&want) || !has.contains(&want) { return (alone, alone); }
    let also: Vec<_> = also(want).into_iter().filter(|m| has.contains(m)).collect(); calm(&also).map_or((alone, alone), |c| (want, c))
}
/// When the last picture reached the screen, at the soonest and at the latest: what tells whether the next one can go straight to it.
#[derive(Default)]
struct Flip { from: i64, at: i64 }
impl Flip {
    /// The picture is drawn, and it is now. each: the time the screen takes to draw one; vrr: the lowest pace it follows. True: nothing is being drawn on the screen, or, without variable refresh,
    /// its next refresh cannot have passed yet: it goes straight there without being cut.
    fn straight(&mut self, now: i64, each: i64, vrr: Option<f32>) -> bool {
        const SPARE: i64 = 200_000; let known = self.at != 0 && each > 0; let Some(least) = vrr else { let gap = now - self.at; self.at = now; return known && gap > 0 && gap < each - each / 50 - SPARE; };
        let once = known && now - self.from < (0.95e9 / least.max(1.0) as f64) as i64; let ok = once && now - self.at > each + each / 50 + SPARE; // slower than its lowest pace, the screen shows a picture twice, nobody knows when
        self.at = if ok { now } else if once { now.max(self.at + each) } else { now + each.max(PERIOD / 4) }; self.from = now; ok
    }
}
/// When to show what: at even intervals, each picture as long after the game's own clock as it takes for nearly all of them to be ready, and no longer.
/// With pictures in between, these come first, and the game's half a period later.
#[derive(Default)]
struct Beat { took: std::collections::VecDeque<i64>, hold: i64, left: u32, late: u64, between: u64, uneven: i64, last: i64, delay: i64, timed: u64 } // took: how long after the clock the last ones were ready; hold: how long after it they are shown, often less than nothing; left: how many of the game's until there is nothing in between any more; uneven: total of the differences from an even pace; delay, timed: total of `hold`, and how many
/// Nanoseconds: between two pictures of the console, and what is kept besides to absorb their unevenness.
const PERIOD: i64 = 16_683_350;
const MARGIN: i64 = 700_000;
/// `hold` follows how long the last pictures took, but for the few slowest, which come too late. By how much it may grow and shrink at each one.
const LATELY: usize = 128;
const FEW: [usize; 2] = [2, 8]; // more when there are some in between, for these may be a little late
const MORE: i64 = 1_000_000;
const LESS: i64 = 100_000;
const SOON: i64 = 1_000_000;
impl Beat {
    /// After its own time, by half a period if there are others in between.
    fn half(&self, between: bool) -> i64 { if !between && self.left > 0 { PERIOD / 2 } else { 0 } }
    fn due(&self, tick: i64, between: bool) -> i64 { tick + self.hold + self.half(between) }
    /// It was seen to be ready at that time. False: it has nothing to do with the clock.
    fn learn(&mut self, tick: i64, between: bool, now: i64) -> bool {
        let took = now + MARGIN - tick - self.half(between); if tick == 0 || took.abs() > PERIOD * 2 { return false; } if self.took.len() == LATELY { self.took.pop_front(); } self.took.push_back(took); let mut all: Vec<_> = self.took.iter().copied().collect(); all.sort_unstable_by(|a, b| b.cmp(a)); let aim = all[all.len() * FEW[(self.left > 0) as usize] / LATELY].clamp(-PERIOD, PERIOD);
        self.hold = if self.timed == 0 { aim } else { aim.clamp(self.hold - LESS, self.hold + MORE) }; self.timed += 1; self.delay += self.hold; true
    }
    /// One of the game's is about to be shown, or one in between.
    fn count(&mut self, between: bool) { if between { self.left = 8; } else { self.left = self.left.saturating_sub(1); } }
    fn shown(&mut self, now: i64) { let step = if self.left > 0 { PERIOD / 2 } else { PERIOD }; let gap = now - self.last; if self.last != 0 && gap < PERIOD * 3 { self.uneven += (gap - step).abs(); } self.last = now; }
}
impl Screen {
    fn new(f: Arc<Finisher>, x: &Exchange) -> Screen {
        let vk = f.vk.clone(); let frames = std::array::from_fn(|_| { let (pool, [cmd]) = vk.commands_for_screen(); Frame { pool, cmd, fence: vk.fence(), acquired: vk.semaphore(false), pending: false, dead: vec![] } });
        Screen { f, overlay: Overlay::new(vk.clone()), vk, frames, at: 0, steps: Steps::default(), ready: x.ready, done: x.done, done_at: 0, chain: VkSwapchainKHR(0), format: 0, size: Default::default(), images: vec![], stale: true, mode: 0, calm: 0, wish: (true, false, false), light: None, glow: 0.0, flip: Flip::default(), direct: 0, shown: 0, waited: 0, handed: 0, beat: Beat::default(), trace: env_on("PS2RT_TRACE_SHOWN") }
    }
    fn work(&mut self, x: &Exchange) {
        loop {
            let (at, s) = { x.between.store(self.beat.between, Relaxed); let mut d = x.desk.hold(); loop { if d.stop { d.report = self.report(); return; } if let Some(i) = (0..d.slots.len()).filter(|i| d.slots[*i].stage == Stage::Waiting).min_by_key(|i| (self.beat.due(d.slots[*i].tick, d.slots[*i].between), d.slots[*i].after)) {
                let early = self.beat.due(d.slots[i].tick, d.slots[i].between) - sys::now() - SOON; if self.beat.left > 0 && !d.slots[i].between && early > 0 && early < PERIOD { d = x.wake.rest_for(d, std::time::Duration::from_nanos(early as u64)); continue; } // the one in between may still come, and goes first
                d.slots[i].stage = Stage::Showing; break (i, d.slots[i]);
            } d = x.wake.rest(d); } };
            let used = if self.wait(&s) { self.show(&s) } else { None }; let mut d = x.desk.hold(); let r = self.report(); let s = &mut d.slots[at]; if let Some(u) = used { s.used = u; } s.stage = Stage::Free; d.report = r;
        }
    }
    /// Until the picture is drawn, and its turn has come. False: too late for it.
    fn wait(&mut self, s: &Slot) -> bool {
        let tell = |b: &Beat| if self.trace { eprintln!("[shown] {} {:.3} {:.3} {:.3}", s.between as u8, sys::now() as f64 / 1e6, s.tick as f64 / 1e6, b.hold as f64 / 1e6); };
        if s.tick == 0 { self.beat.shown(sys::now()); tell(&self.beat); return true; } // as soon as it can be
        if s.between && self.beat.left == 0 { self.beat.left = 8; return false; } // the first one only says that more will come: the game's was not held for it
        self.beat.count(s.between); let mut v = 0; check(self.vk.vkGetSemaphoreCounterValue(self.vk.device, self.ready, &mut v), "display clock"); let (early, due) = (v >= s.after, self.beat.due(s.tick, s.between)); let last = due.max(sys::now()) + if s.between { PERIOD / 5 } else { PERIOD * 5 / 6 };
        if !early { let i = VkSemaphoreWaitInfo { semaphoreCount: 1, pSemaphores: &self.ready, pValues: &s.after, ..Default::default() }; let r = self.vk.vkWaitSemaphores(self.vk.device, &i, (last - sys::now()).max(0) as u64); check(r, "waiting for a picture"); }
        // the game's was made to wait for the one in between: when it was ready, nobody knows
        let now = sys::now(); let held = early && !s.between && self.beat.left > 0; let timed = s.tick != 0 && !held && self.beat.learn(s.tick, s.between, now); if timed || held { if s.between && now > due + PERIOD / 5 { self.beat.late += 1; return false; } let due = self.beat.due(s.tick, s.between); if due > now { sys::sleep_until(due); } } // the graphics processor may be behind: then it is shown as soon as it is ready
        self.beat.between += s.between as u64; self.beat.shown(sys::now()); tell(&self.beat); true
    }
    fn report(&self) -> String { let n = self.shown.max(1) as f64 * 1e6; let b = &self.beat; format!("shown={}, in between={} (late {}), uneven by {:.2} ms, {:.1} ms after the clock, waiting for a window picture: {:.2} ms, handing it over: {:.2} ms, mode {} ({} straight, the others {}), {} pictures of {}x{}", self.shown, b.between, b.late, b.uneven as f64 / n, b.delay as f64 / 1e6 / b.timed.max(1) as f64, self.waited as f64 / n, self.handed as f64 / n, self.mode, self.direct, self.calm, self.images.len(), self.size.width, self.size.height) }
    /// Returns the value `done` will reach when the picture is free again.
    fn show(&mut self, s: &Slot) -> Option<u64> {
        let vk = self.vk.clone(); let d = vk.device; let f = &mut self.frames[self.at]; if f.pending { check(vk.vkWaitForFences(d, 1, &f.fence, 1, 5_000_000_000), "waiting for the display"); vk.vkResetFences(d, 1, &f.fence); f.pending = false; }
        for mut i in f.dead.drain(..) { vk.destroy(&mut i); }
        let set = self.f.controls.video(); let vrr = self.f.controls.vrr(); let hdr = self.f.controls.hdr(); let wish = (set.vsync, vrr.is_some(), hdr.is_some()); if crate::video::window::size().is_some_and(|s| s != (self.size.width, self.size.height)) { self.stale = true; } if wish != self.wish { self.wish = wish; self.stale = true; } if self.stale { self.swapchain(); } if self.chain.0 == 0 { return None; }
        let f = &mut self.frames[self.at]; self.at = (self.at + 1) % 3; let mut n = 0; let t = sys::now(); let r = vk.vkAcquireNextImageKHR(d, self.chain, 100_000_000, f.acquired, VkFence(0), &mut n); self.waited += sys::now() - t;
        match r { VK_ERROR_OUT_OF_DATE_KHR => { self.stale = true; return None; } VK_TIMEOUT | VK_NOT_READY => return None, VK_SUBOPTIMAL_KHR => self.stale = true, _ => check(r, "asking for a window picture") } // timeout: hidden window
        let (image, view, done) = self.images[n as usize]; vk.vkResetCommandPool(d, f.pool, 0); let c = f.cmd; vk.start(c); let part = VK_IMAGE_ASPECT_COLOR_BIT; vk.turn(c, image, part, 1, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_GENERAL);
        let all = VkImageSubresourceRange { aspectMask: part, levelCount: 1, layerCount: 1, ..Default::default() }; vk.vkCmdClearColorImage(c, image, VK_IMAGE_LAYOUT_GENERAL, &VkClearColorValue::default(), 1, &all);
        let (w, h, sw, sh) = (self.size.width as u64, self.size.height as u64, s.scene.w as u64, s.scene.h as u64); let (pw, ph) = (w.min((h * sw + sh / 2) / sh) as u32, h.min((w * sh + sw / 2) / sw) as u32); // the picture keeps its shape, with borders if the window has another one
        let area = rect((self.size.width - pw) as i32 / 2, (self.size.height - ph) as i32 / 2, pw, ph); let race = !s.film && self.f.controls.race.load(Relaxed); self.glow = if race { (self.glow + 0.03).min(1.0) } else { 0.0 }; // the lights come up at the start of a race, without a jump
        let light = self.light.map(|l| Light { more: 1.0 + (l.more - 1.0) * self.glow, ..l }); self.f.whole(&mut self.overlay, c, &s.scene, s.film, &mut self.steps, &mut f.dead, view, self.format, area, light);
        vk.turn(c, image, part, 1, VK_IMAGE_LAYOUT_GENERAL, VK_IMAGE_LAYOUT_PRESENT_SRC_KHR); check(vk.vkEndCommandBuffer(c), "command buffer"); self.done_at += 1;
        let sem = |semaphore, value| VkSemaphoreSubmitInfo { semaphore, value, stageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, ..Default::default() }; let before = [sem(f.acquired, 0), sem(self.ready, s.after)]; let after = [sem(done, 0), sem(self.done, self.done_at)]; let b = VkCommandBufferSubmitInfo { commandBuffer: c, ..Default::default() };
        vk.submit(vk.screen_queue, &VkSubmitInfo2 { waitSemaphoreInfoCount: 2, pWaitSemaphoreInfos: before.as_ptr(), commandBufferInfoCount: 1, pCommandBufferInfos: &b, signalSemaphoreInfoCount: 2, pSignalSemaphoreInfos: after.as_ptr(), ..Default::default() }, f.fence); f.pending = true;
        let mut mode = self.mode; if self.calm != mode { // once it is drawn, and no sooner, it is known whether it would be cut
            let i = VkSemaphoreWaitInfo { semaphoreCount: 1, pSemaphores: &self.done, pValues: &self.done_at, ..Default::default() }; let drawn = vk.vkWaitSemaphores(d, &i, PERIOD as u64) == 0; let hz = self.f.controls.refresh(); let each = if hz > 0.0 { (1e9 / hz as f64) as i64 } else { 0 }; if self.flip.straight(sys::now(), if drawn { each } else { 0 }, vrr) { self.direct += 1; } else { mode = self.calm; }
        }
        let how = VkSwapchainPresentModeInfoEXT { swapchainCount: 1, pPresentModes: &mode, ..Default::default() }; let p = VkPresentInfoKHR { pNext: if self.calm != self.mode { (&raw const how).cast() } else { null() }, waitSemaphoreCount: 1, pWaitSemaphores: &done, swapchainCount: 1, pSwapchains: &self.chain, pImageIndices: &n, ..Default::default() }; let t = sys::now(); let r = vk.present(&p); self.handed += sys::now() - t; self.shown += 1; self.f.controls.shown.fetch_add(1, Relaxed);
        if r == VK_ERROR_OUT_OF_DATE_KHR || r == VK_SUBOPTIMAL_KHR { self.stale = true; } else { check(r, "presentation"); } Some(self.done_at)
    }
    fn clear_views(&mut self) { let d = self.vk.device; for (_, v, s) in self.images.drain(..) { self.vk.vkDestroyImageView(d, v, null()); self.vk.vkDestroySemaphore(d, s, null()); } }
    fn swapchain(&mut self) {
        let vk = self.vk.clone(); let (d, g, s) = (vk.device, vk.gpu, vk.surface); vk.idle(vk.screen_queue); self.clear_views(); let mut k = VkSurfaceCapabilitiesKHR::default(); check(vk.vkGetPhysicalDeviceSurfaceCapabilitiesKHR(g, s, &mut k), "surface"); let old = std::mem::take(&mut self.chain);
        if k.currentExtent.width == !0 { let (width, height) = crate::video::window::size().unwrap_or((1280, 720)); k.currentExtent = VkExtent2D { width, height }; } // under Wayland the window has the size of what is drawn
        if k.currentExtent.width == 0 || k.currentExtent.height == 0 { vk.vkDestroySwapchainKHR(d, old, null()); return; } // minimised
        let formats: Vec<VkSurfaceFormatKHR> = list(|n, p| { vk.vkGetPhysicalDeviceSurfaceFormatsKHR(g, s, n, p); }); let deep = formats.iter().find(|x| x.format == LIT && x.colorSpace == VK_COLOR_SPACE_EXTENDED_SRGB_LINEAR_EXT && cfg!(target_os = "macos") || matches!(x.format, VK_FORMAT_A2B10G10R10_UNORM_PACK32 | VK_FORMAT_A2R10G10B10_UNORM_PACK32) && x.colorSpace == VK_COLOR_SPACE_HDR10_ST2084_EXT); self.f.controls.deep.store(if deep.is_some() { 1 } else { 2 }, Relaxed);
        let hdr = self.f.controls.hdr(); let was = self.light; self.light = hdr.filter(|_| deep.is_some()).map(|h| Light { white: white(&h), more: most(&h), share: deep.unwrap().format == LIT }); if was != self.light { eprintln!("[screen] {}", match self.light { Some(l) if l.share => format!("HDR: lights up to {:.1} times brighter than white", l.more), Some(l) => format!("HDR, 10 bits: white at {:.0} cd/m2, lights up to {:.0}", l.white, l.white * l.more), None if hdr.is_some() => "HDR is not offered for this window".into(), None => "HDR off".into() }); }
        let Some(pick) = deep.filter(|_| self.light.is_some()).or_else(|| formats.iter().find(|x| (x.format == VK_FORMAT_B8G8R8A8_UNORM || x.format == COLOR) && x.colorSpace == VK_COLOR_SPACE_SRGB_NONLINEAR_KHR)).or(formats.first()) else { stop!("the window accepts no picture format") };
        let modes: Vec<VkPresentModeKHR> = list(|n, p| { vk.vkGetPhysicalDeviceSurfacePresentModesKHR(g, s, n, p); }); let want = way(self.wish.0, self.wish.1); let now = (self.mode, self.calm); (self.mode, self.calm) = ways(want, &modes, |m| vk.along_with(m)); self.flip = Flip::default();
        if now != (self.mode, self.calm) { let name = |m| match m { VK_PRESENT_MODE_IMMEDIATE_KHR => "IMMEDIATE", VK_PRESENT_MODE_MAILBOX_KHR => "MAILBOX", VK_PRESENT_MODE_FIFO_KHR => "FIFO", VK_PRESENT_MODE_FIFO_RELAXED_KHR => "FIFO_RELAXED", LATEST_READY => "FIFO_LATEST_READY", _ => "?" }; eprintln!("[screen] V-Sync {}, VRR {}: {}{}", if self.wish.0 { "on" } else { "off" }, if self.wish.1 { "on" } else { "off" }, name(self.mode), if self.calm != self.mode { format!(", {} for the pictures it would cut", name(self.calm)) } else if self.mode != want { format!(" ({}: {})", name(want), if modes.contains(&want) { "the driver cannot keep it from cutting pictures" } else { "not offered by the driver" }) } else { String::new() }); }
        let both = [self.mode, self.calm]; let pair = VkSwapchainPresentModesCreateInfoEXT { presentModeCount: 2, pPresentModes: both.as_ptr(), ..Default::default() };
        let count = k.minImageCount.max(if k.maxImageCount != 0 { k.maxImageCount.min(4) } else { 4 });
        let c = VkSwapchainCreateInfoKHR { pNext: if self.calm != self.mode { (&raw const pair).cast() } else { null() }, surface: s, minImageCount: count, imageFormat: pick.format, imageColorSpace: pick.colorSpace, imageExtent: k.currentExtent, imageArrayLayers: 1, imageUsage: VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, preTransform: k.currentTransform, compositeAlpha: VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR, presentMode: self.mode, clipped: 1, oldSwapchain: old, ..Default::default() };
        check(vk.vkCreateSwapchainKHR(d, &c, null(), &mut self.chain), "window pictures"); vk.vkDestroySwapchainKHR(d, old, null()); self.format = pick.format; self.size = k.currentExtent; self.f.controls.window.store((self.size.width as u64) << 32 | self.size.height as u64, Relaxed); self.stale = false; let chain = self.chain;
        if let Some(l) = self.light.filter(|l| !l.share && vk.tells) { // what the screen has to expect: the colours of ordinary screens, and lights no brighter than ours
            let at = |x, y| VkXYColorEXT { x, y }; let m = VkHdrMetadataEXT { displayPrimaryRed: at(0.64, 0.33), displayPrimaryGreen: at(0.30, 0.60), displayPrimaryBlue: at(0.15, 0.06), whitePoint: at(0.3127, 0.3290), maxLuminance: l.white * l.more, minLuminance: 0.0, maxContentLightLevel: l.white * l.more, maxFrameAverageLightLevel: l.white, ..Default::default() }; vk.vkSetHdrMetadataEXT(d, 1, &chain, &m);
        }
        for image in list(|n, p| { vk.vkGetSwapchainImagesKHR(d, chain, n, p); }) {
            let v = VkImageViewCreateInfo { image, viewType: VK_IMAGE_VIEW_TYPE_2D, format: pick.format, subresourceRange: VkImageSubresourceRange { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, levelCount: 1, layerCount: 1, ..Default::default() }, ..Default::default() }; let mut view = VkImageView(0); check(vk.vkCreateImageView(d, &v, null(), &mut view), "image view"); self.images.push((image, view, vk.semaphore(false)));
        }
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        let vk = self.vk.clone(); let d = vk.device; vk.idle(vk.screen_queue); self.clear_views(); vk.vkDestroySwapchainKHR(d, self.chain, null()); for i in &mut self.steps.0 { vk.destroy(i); }
        for f in &mut self.frames { for mut i in f.dead.drain(..) { vk.destroy(&mut i); } vk.vkDestroyFence(d, f.fence, null()); vk.vkDestroySemaphore(d, f.acquired, null()); vk.vkDestroyCommandPool(d, f.pool, null()); }
    }
}
