//! The picture shown between two of the game's: draws again what the game has just drawn, with everything halfway (between.rs), on
//! surfaces of its own. On its own thread, while the renderer goes on with the game's next picture, so that the game is never held.
use crate::core::{crew::{both, copy}, locks::Hold};
use super::between::{Bunch, Kind, List, Matcher, NONE, Point, View};
use super::display::{Feed, Lent};
use super::rebuild::{Network, jitter};
use super::renderer::{Area, BOTH, DEPTH, FILM, FOG, Push, REGION, REPEAT, State, Target, corner, fitted, make};
use super::vk::*;
use crate::core::hash::{bytes_of, hash_wide};
use crate::core::stop::guard;
use crate::gs::gs::{Eye, Gs, f};
use crate::shader;
use crate::sys;
use std::ptr::null;
use std::sync::{Arc, Mutex, mpsc::{Receiver, Sender, channel}};
/// A run of triangles as it was drawn: which of the recorded points it is made of, the depth in use, where it read and where
/// it drew. late: laid over the scene, and left to be drawn here once DLSS has made it; shift: by how much it was moved for DLSS.
#[derive(Clone, Copy)]
pub(super) struct Drawn { pub state: State, pub pipes: [VkPipeline; 4], pub depth: Option<usize>, pub first: u32, pub n: u32, pub from: Area, pub to: Area, pub late: bool, pub shift: Option<[f32; 2]> }
/// The second surface of one that reads itself, for what is read.
pub(super) fn ready(vk: &Vk, t: &mut Target, c: VkCommandBuffer) { if !t.copy.there() { t.copy = vk.image(t.image.w, t.image.h, vk.fine, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, 1, c); } }
/// Milliseconds the graphics processor may take for one picture of the game, DLSS included.
const FULL: f64 = 15.0;
const WAY: VkFormat = VK_FORMAT_R16G16_SFLOAT;
/// Halfway, things are not quite at the same place: so much more around (console pixels).
const AROUND: i32 = 24;
/// One picture of the game, kept so that it can be drawn again. order: for each corner of each triangle, its point; unsteady: a
/// surface changed on the way.
#[derive(Default)]
pub(super) struct Record { pub list: List, pub order: Vec<u32>, pub runs: Vec<Drawn>, pub unsteady: bool, pub told: Vec<(u64, bool)> } // told: what moves by itself, and what does not (`between::Habits`)
impl Record {
    /// The solid things of the scene.
    fn solid(d: &Drawn, scene: usize) -> bool { let s = &d.state; s.color == Some(scene) && d.depth.is_some() && s.source.is_none() && s.passes > 0 && s.compare == VK_COMPARE_OP_GREATER_OR_EQUAL && s.pass[0].blend == 0 && s.pass[0].zwrite }
    /// The game first copies the picture before to the one shown, then draws the next: which is which (the one shown, the scene).
    pub fn roles(&self, shown: Option<usize>) -> Result<(usize, usize), usize> {
        let r = &self.runs; let shown = shown.ok_or(1usize)?; let copy = r.iter().position(|d| d.state.color == Some(shown)).ok_or(1usize)?; let scene = r[copy].state.source.ok_or(1usize)?; let on = |d: &Drawn| d.state.color == Some(scene); if scene == shown || !r[copy..].iter().any(on) || r[..copy].iter().any(on) { return Err(1); } Ok((shown, scene))
    }
    /// The depth of the scene.
    fn under(&self, scene: usize) -> Option<usize> { self.runs.iter().find(|d| Self::solid(d, scene)).and_then(|d| d.depth) }
    /// The pieces of the screen where something of the picture before may have left the view, in the order their first solid thing is drawn.
    fn cuts(&self, was: &Record, shown: usize, scene: usize) -> Vec<[i32; 4]> {
        let mut cuts: Vec<[i32; 4]> = vec![]; for d in self.runs.iter().filter(|d| !d.late && d.state.color != Some(shown) && Self::solid(d, scene)) { if cuts.len() < CUTS && !cuts.contains(&d.state.sc) && was.runs.iter().any(|w| w.state.sc == d.state.sc && Self::solid(w, scene)) { cuts.push(d.state.sc); } } cuts
    }
    fn clear(&mut self) { self.list.clear(); self.order.clear(); self.runs.clear(); self.unsteady = false; self.told.clear(); }
    /// Ends a bunch of points that began at `at`. What is drawn on small surfaces (car paint, reflections) stays as it is.
    pub fn note(&mut self, gs: &Gs, kind: u32, at: u32, paint: u64) {
        let r = &gs.r; let c = gs.context(); if f(r[0x4c + c], 16, 6) < 8 { return; } let p = r[0] as u32 & 0x7ff; let (b, x, t, off) = (r[0x4c + c], r[0x40 + c], r[6 + c], r[0x18 + c]); let l = &mut self.list; let n = l.points.len() as u32 - at; let textured = p & 16 != 0;
        let view = View { part: hash_wide(bytes_of(&[b & 0x3f01ff, x]), 0), from: [f(off, 0, 16) as f32 * 0.0625, f(off, 32, 16) as f32 * 0.0625], area: [f(x, 0, 11) as f32, f(x, 32, 11) as f32, f(x, 16, 11) as f32 + 1.0, f(x, 48, 11) as f32 + 1.0], page: f(b, 0, 9) }; let v = match l.views.iter().rposition(|v| *v == view) { Some(v) => v, None => { l.views.push(view); l.views.len() - 1 } };
        let key = hash_wide(bytes_of(&[(p as u64) << 32 | n as u64, if textured { t } else { 0 }, b, x, r[0x47 + c], if p & 64 != 0 { r[0x42 + c] } else { 0 }]), 0);
        let kind = if !textured { Kind::Plain } else if kind != 6 && f(t, 0, 14) == f(b, 0, 9) * 32 { Kind::Shadow } else { Kind::Textured }; l.bunches.push(Bunch { key, paint, view: v as u32, at, n, kind });
    }
}
/// The scene the game has just drawn for DLSS. high: the surface to fill from it; from, to: the two sizes; shift: how it was moved; step: how many
/// there were before; light: only what moves by itself was kept, the rest follows from the camera; paint: draws a picture on `high`.
pub(super) struct Under { pub scene: usize, pub high: Target, pub from: (u32, u32), pub to: (u32, u32), pub shift: [f32; 2], pub step: u32, pub mode: u32, pub light: bool, pub paint: VkPipeline }
impl Under {
    /// Where the scene goes on the large surface, and which part of a small one it is.
    fn fits(&self, on: &Image, from: &Image) -> (VkRect2D, [f32; 4]) { let (w, h) = (self.to.0.min(on.w), self.to.1.min(on.h)); (rect(0, 0, w, h), [0.0, 0.0, w as f32 / self.to.0 as f32 * self.from.0 as f32 / from.w as f32, h as f32 / self.to.1 as f32 * self.from.1 as f32 / from.h as f32]) }
}
/// All it takes to draw one: `shown`: the surface that goes to the screen, `area`: which part of it; `size`, `shape`: of the picture
/// lent by the window; `after`: the number by which the window knows it is ready;
/// `ahead`: the game's own picture goes to the window from here, `tick`: when;
/// `busy`: milliseconds the graphics processor needed for the game's own picture, lately.
pub(super) struct Job { pub record: Record, pub eyes: Vec<[Eye; 2]>, pub targets: Vec<Target>, pub shown: Option<usize>, pub area: [f32; 4], pub size: (u32, u32), pub shape: f32, pub after: u64, pub busy: f64, pub between: bool, pub ahead: bool, pub tick: i64, pub under: Option<Under> }
/// What it needs from the renderer, once and for all.
pub(super) struct Tools { pub vk: Arc<Vk>, pub feed: Feed, pub layout: VkPipelineLayout, pub paint: VkPipeline, pub smooth: VkSampler, pub plain: VkSampler, pub black: VkImageView, pub shots: bool, pub latest: bool, pub dlss: Option<Arc<Mutex<Box<dyn Network>>>>, pub motion: Option<(VkShaderModule, VkShaderModule, VkShaderModule, VkShaderModule)> }
enum Order { Draw(Box<Job>), Forget }
/// The former record, to be filled again, and the picture made, for the tests.
struct Answer { record: Record, view: Option<VkImageView>, gpu: f64, error: Option<String> }
pub(super) struct Replay { orders: Option<Sender<Order>>, answers: Receiver<Answer>, busy: bool, pub spare: Record, pub view: Option<VkImageView>, pub gpu: f64, thread: Option<std::thread::JoinHandle<()>> }
impl Replay {
    pub fn new(tools: Tools) -> Replay {
        let (orders, todo) = channel(); let (tell, answers) = channel();
        let thread = std::thread::Builder::new().name("in between".into()).spawn(move || { sys::enter_thread("in between"); let mut w = Worker::new(tools); let r = guard(|| w.work(&todo, &tell)); if let Err(e) = r { let _ = tell.send(Answer { record: Record::default(), view: None, gpu: 0.0, error: Some(e) }); } }).expect("thread");
        Replay { orders: Some(orders), answers, busy: false, spare: Record::default(), view: None, gpu: 0.0, thread: Some(thread) }
    }
    pub fn draw(&mut self, j: Job) { self.busy = true; if let Some(o) = &self.orders { let _ = o.send(Order::Draw(Box::new(j))); } }
    /// Until it has sent all its commands: the renderer's next ones may change what they read.
    pub fn wait(&mut self) {
        if !std::mem::take(&mut self.busy) { return; } let Ok(a) = self.answers.recv() else { crate::stop!("the pictures in between ended") }; if let Some(e) = a.error { crate::stop!("{e}"); } self.spare = a.record; self.view = a.view; self.gpu = a.gpu;
    }
    /// What comes next has nothing to do with what came before.
    pub fn forget(&mut self) { self.wait(); self.view = None; if let Some(o) = &self.orders { let _ = o.send(Order::Forget); } }
}
impl Drop for Replay { fn drop(&mut self) { self.orders = None; if let Some(t) = self.thread.take() { let _ = t.join(); } } }
#[derive(Default)]
struct Frame { pool: VkCommandPool, cmds: [VkCommandBuffer; PARTS], fence: VkFence, points: Buffer, order: Buffer, pending: bool, sent: i64, dead: Vec<Image> } // sent: when
const FLIGHT: usize = 3;
/// The commands are written while the movement is still being searched, for they hardly depend on it. Only what has just left the view
/// does: it goes just before the first solid thing of each piece of the screen, so there the commands are cut, and that slips in
/// between. Then comes the end, for what needs all the rest. Pieces of the screen: one for each player, and some to spare.
const CUTS: usize = 8;
const PARTS: usize = CUTS * 2 + 2;
/// Corners of triangles in one picture.
const ROOM: u64 = 1 << 20;
/// The game comes first. A picture in between is not even begun while the graphics processor is still busy with the one before; and
/// when more than a quarter of so many could not be shown, there are none for a while, twice as long each time (in pictures).
const TRIAL: u64 = 60;
/// One in between costs as much as the game's own. Where that takes more than half of the time there is (milliseconds), there is no
/// room for a second one, and going on would delay the game's: none for so many pictures.
const HALF: f64 = 8.5;
/// The first time a few, twice as many when it happens again soon.
const PAUSE: [u32; 2] = [2, 20];
/// If the one before was sent less than so long ago (nanoseconds), it is not the graphics processor that is behind.
const RECENT: i64 = 11_000_000;
const REST: [u32; 2] = [20, 3840];
/// Why there was none: surfaces changed, unknown order of drawing, another shot, no room, the graphics processor or the screen behind.
const WHY: [&str; 7] = ["surfaces", "order", "another shot", "no room", "behind", "resting", "heavy scene"];
/// What it takes to find where everything goes. was, scene: the picture before and which surface held it; more: triangles that have just left the view, and gone, the runs that draw them.
#[derive(Default)]
struct Seek { was: Record, scene: Option<usize>, matcher: Matcher, places: Vec<Point>, more: Vec<u32>, gone: Vec<Drawn>, time: i64 }
impl Seek {
    /// scene: only when there is to be a picture in between; stale: the one before was missed. Is it the same shot?
    fn find(&mut self, eyes: &[[Eye; 2]], list: &mut List, told: Option<&mut Vec<(u64, bool)>>, corners: usize, scene: Option<usize>, stale: bool) -> bool {
        let from = sys::now(); self.matcher.eyes.clear(); self.matcher.eyes.extend_from_slice(eyes); self.more.clear(); self.gone.clear(); let same = !self.was.runs.is_empty() && match told { Some(t) => self.matcher.lightly(&self.was.list, list, &mut self.places, t), None => self.matcher.halfway(&self.was.list, list, &mut self.places) };
        if !same { self.places.clear(); self.places.extend_from_slice(&list.points); } else if let Some(s) = scene { self.leave(s, list, corners, stale); } self.time += sys::now() - from; same
    }
    /// Adds what has just left the view: the triangles of the picture before that `Matcher::leaving` has kept.
    fn leave(&mut self, scene: usize, list: &List, corners: usize, stale: bool) {
        let before = self.scene.replace(scene); if stale || before != Some(scene) { return; } self.matcher.leaving(&self.was.list, list, &mut self.places); let to = &self.matcher.gone;
        for d in self.was.runs.iter().filter(|d| Record::solid(d, scene)) {
            let first = (corners + self.more.len()) as u32; for t in self.was.order[d.first as usize..][..d.n as usize].chunks_exact(3) { let t = [t[0], t[1], t[2]].map(|i| to[i as usize]); if !t.contains(&NONE) { self.more.extend(t); } }
            let n = (corners + self.more.len()) as u32 - first; if n > 0 { let s = &d.state; let mut to = Area::default(); to.add(s.sc[0] + s.dx, s.sc[1], s.sc[2] + s.dx, s.sc[3]); self.gone.push(Drawn { first, n, to, ..*d }); }
        }
    }
}
struct Worker {
    t: Tools, frames: [Frame; FLIGHT], at: usize, seek: Seek, twins: Vec<Target>, stale: bool, // stale: the twins missed a picture; since: how many had been asked for, and shown, at the last look; rest, pause: how many to go without; heavy: how many the last time, calm: how long ago; next: how many next time
    targets: Vec<Target>, open: bool, color: Option<usize>, depth: Option<usize>, times: VkQueryPool, gpu: f64, rest: u32, pause: u32, heavy: u32, calm: u32, next: u32, since: (u64, u64), asked: u64, made: u64, alone: [u64; WHY.len()], time: i64, up: Up, waits: InOrder, shot: Option<VkImageView>, // shot: what was made, for the tests
}
/// What DLSS needs besides the scene. next: the surface that shows the game's latest picture; way: how each point moved; out: what it makes; tall: the depth of what is laid over; follows: it knows the picture before; late: how many pictures in a row took too long; still: draws how the still world moved.
#[derive(Default)]
struct Up { next: Option<Target>, way: Image, out: Image, tall: Image, pipe: VkPipeline, as_is: Vec<((u32, bool), VkPipeline)>, follows: bool, made: u64, late: u32, still: VkPipeline }
unsafe impl Send for Worker {}
unsafe impl Send for Tools {}
unsafe impl Send for Job {}
unsafe impl Send for Answer {}
impl Worker {
    fn new(t: Tools) -> Worker {
        let vk = &t.vk; let frames = std::array::from_fn(|_| { let (pool, cmds) = vk.commands(); Frame { pool, cmds, fence: vk.fence(), points: vk.buffer(8 << 20, VK_BUFFER_USAGE_VERTEX_BUFFER_BIT, false), order: vk.buffer(ROOM * 4, VK_BUFFER_USAGE_INDEX_BUFFER_BIT, false), ..Default::default() } });
        let q = VkQueryPoolCreateInfo { queryType: VK_QUERY_TYPE_TIMESTAMP, queryCount: FLIGHT as u32 * 2, ..Default::default() }; let mut times = VkQueryPool(0); check(vk.vkCreateQueryPool(vk.device, &q, null(), &mut times), "clock");
        Worker { t, frames, at: 0, seek: Seek::default(), twins: vec![], stale: true, targets: vec![], open: false, color: None, depth: None, times, gpu: 0.0, rest: 0, pause: 0, heavy: PAUSE[0], calm: 1000, next: REST[0], since: (0, 0), asked: 0, made: 0, alone: Default::default(), time: 0, up: Up::default(), waits: InOrder::default(), shot: None }
    }
    fn work(&mut self, todo: &Receiver<Order>, tell: &Sender<Answer>) {
        while let Ok(o) = todo.recv() {
            let Order::Draw(mut j) = o else { self.seek.was.clear(); self.drop_twins(); self.up.follows = false; continue };
            let from = sys::now(); self.shot = None; match self.draw(&mut j) { Ok(()) => { self.made += 1; self.time += sys::now() - from; } Err(why) => { self.alone[why] += 1; self.stale = true; } } let view = self.shot;
            let told = std::mem::take(&mut j.record.told); let mut old = std::mem::replace(&mut self.seek.was, j.record); old.clear(); old.told = told; if tell.send(Answer { record: old, view, gpu: self.gpu, error: None }).is_err() { return; } self.seek.was.list.index();
        }
    }
    fn bury(&mut self, i: Image) { if i.there() { self.frames[self.at].dead.push(i); } }
    fn drop_twins(&mut self) { for t in std::mem::take(&mut self.twins) { for i in [t.image, t.many, t.copy] { self.bury(i); } } self.stale = true; }
    /// Is there to be a picture in between, and from which surfaces?
    fn wanted(&mut self, j: &Job) -> Result<(usize, usize), usize> {
        let r = &j.record; if !j.between { return Err(5); } if r.unsteady || self.seek.was.unsteady || self.seek.was.runs.is_empty() || r.runs.iter().any(|d| d.state.pass[..d.state.passes].iter().any(|p| p.flags & FILM != 0)) { return Err(0); }
        let roles = r.roles(j.shown)?; if !self.t.shots { self.may(j.busy)?; } Ok(roles)
    }
    fn draw(&mut self, j: &mut Job) -> Result<(), usize> {
        let mut roles = self.wanted(j); if j.under.is_none() { self.up.follows = false; if let Err(e) = roles { return Err(e); } } let under = j.under.is_some();
        let vk = self.t.vk.clone(); let d = vk.device; let q = self.at as u32 * 2; let f = &mut self.frames[self.at];
        if std::mem::take(&mut f.pending) {
            check(vk.vkWaitForFences(d, 1, &f.fence, 1, 5_000_000_000), "waiting for the graphics processor"); vk.vkResetFences(d, 1, &f.fence); let mut t = [0u64; 2];
            if vk.vkGetQueryPoolResults(d, self.times, q, 2, 16, t.as_mut_ptr().cast(), 8, VK_QUERY_RESULT_64_BIT) == VK_SUCCESS { let ms = (t[1] - t[0]) as f64 * vk.props.limits.timestampPeriod as f64 / 1e6; self.gpu += (ms - self.gpu) * if self.gpu == 0.0 { 1.0 } else { 0.05 }; }
        }
        for mut i in f.dead.drain(..) { vk.destroy(&mut i); }
        let need = (j.record.list.points.len() * if under { 5 } else { 3 } / 2 * size_of::<Point>()) as u64; if need > f.points.size { vk.destroy_buffer(&mut f.points); f.points = vk.buffer((need * 5 / 4).next_multiple_of(1 << 20), VK_BUFFER_USAGE_VERTEX_BUFFER_BIT, false); }
        let need = j.record.order.len() as u64 * 6; if need > f.order.size { vk.destroy_buffer(&mut f.order); f.order = vk.buffer((need * 5 / 4).next_multiple_of(1 << 20), VK_BUFFER_USAGE_INDEX_BUFFER_BIT, false); }
        let (room, corners) = ((f.points.size as usize / size_of::<Point>()).saturating_sub(if under { j.record.list.points.len() } else { 0 }), j.record.order.len()); let most = f.order.size as usize / 4; if j.record.list.points.len() > room || corners > most { return Err(3); }
        vk.vkResetCommandPool(d, f.pool, 0); let [first, .., c] = f.cmds; vk.start(first); vk.vkCmdResetQueryPool(first, self.times, q, 2); vk.vkCmdWriteTimestamp(first, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, self.times, q);
        // Where everything goes, and meanwhile the commands. What is drawn goes to surfaces of its own; what is only read is the game's.
        self.targets = std::mem::take(&mut j.targets); let high = self.targets.len(); if let Some(u) = &j.under { self.targets.push(Target { page: u.high.page | 1 << 16, ..u.high }); } let real = if under { self.targets.clone() } else { vec![] };
        let shift = j.under.as_ref().map(|u| jitter(u.step * 2 + 1)); let mut seek = std::mem::take(&mut self.seek); let scene = roles.ok().map(|r| r.1); let stale = self.stale; let cuts = roles.map_or(vec![], |(shown, scene)| if stale || seek.scene != Some(scene) { vec![] } else { j.record.cuts(&seek.was, shown, scene) });
        let (mut follows, mut own) = (false, vec![]); let light = j.under.as_ref().is_some_and(|u| u.light); let Record { list, order, runs, told, .. } = &mut j.record; let (runs, order) = (&runs[..], &order[..]); let (eyes, seeker) = (&j.eyes, &mut seek);
        both(|| follows = seeker.find(eyes, list, light.then_some(told), corners, scene, stale), || { unsafe { std::ptr::copy_nonoverlapping(order.as_ptr().cast::<u8>(), self.frames[self.at].order.data, size_of_val(order)); } own = self.most(runs, roles.ok(), &cuts, under.then_some(high), shift, first); });
        let r = &j.record; let base = r.list.points.len(); if !follows && roles.is_ok() { roles = Err(2); } if seek.places.len() > room || corners + seek.more.len() > most { seek.places.truncate(base); seek.more.clear(); seek.gone.clear(); }
        if under && !self.t.shots { self.up.late = if roles.is_err() && self.gpu + j.busy > FULL { self.up.late + 1 } else { 0 }; if self.up.late > 180 && let Some(d) = &self.t.dlss { self.up.late = 0; d.hold().give_up(); } }
        let f = &self.frames[self.at]; let own_from = size_of_val(&seek.places[..]) as u64; unsafe { copy(&seek.places, f.points.data); if under { copy(&r.list.points, f.points.data.add(own_from as usize)); } std::ptr::copy_nonoverlapping(seek.more.as_ptr(), f.order.data.cast::<u32>().add(corners), seek.more.len()); }
        // What has just left the view, where it belongs.
        let cmds = f.cmds; let mut all = vec![first]; let before = scene.map(|s| self.targets[s].fresh);
        for (k, cut) in cuts.iter().enumerate() {
            if seek.gone.iter().any(|g| g.state.sc == *cut) { let c = cmds[k * 2 + 1]; vk.start(c); self.waits.restart(); self.give(c, 0); for g in seek.gone.iter().filter(|g| g.state.sc == *cut) { self.run(&self.moved(g, shift), c); } self.end(c); check(vk.vkEndCommandBuffer(c), "command buffer"); all.push(c); }
            all.push(cmds[k * 2 + 2]);
        }
        if let (Some(s), Some(f)) = (scene, before) { self.targets[s].fresh = f; } self.seek = seek; // already counted when it was cut
        vk.start(c); self.waits.restart(); self.give(c, 0); all.push(c); let to = if roles.is_ok() { self.t.feed.take(j.size.0, j.size.1, c) } else { None }; if roles.is_ok() && to.is_none() && !self.t.shots { roles = Err(3); }
        let mut view = None; if let Ok((shown, scene)) = roles {
            if let Some(u) = &j.under {
                self.raise(u, r, shift.unwrap(), 0, high, c, own_from); self.over(u, r, shift.unwrap(), high, c);
                for d in r.runs.iter().filter(|d| d.state.color == Some(shown)) { let mut d = *d; if d.state.source == Some(scene) { d.state.source = Some(high); } self.run(&d, c); } self.end(c); self.resolve(shown, Area::default(), c);
            }
            let v = self.targets[shown].image.view; view = Some(v); if let Some(l) = &to { let (area, clear) = fitted(j.size.0, j.size.1, j.shape); vk.barrier(c); vk.paint(c, self.t.paint, self.t.layout, BOTH, self.t.smooth, v, l.scene.view, area, clear, &j.area); }
        }
        self.twins.extend(self.targets.iter().zip(&own).filter(|(_, o)| **o).map(|(t, _)| *t));
        // The game's own picture.
        let mut next = None; if let Some(u) = &j.under { self.targets = real; if !follows { self.up.follows = false; } self.raise(u, r, u.shift, if roles.is_ok() { 1 } else { 2 }, high, c, own_from); self.give(c, own_from); self.over(u, r, u.shift, high, c); self.end(c); if j.ahead && let Some(shown) = j.shown { (next, view) = self.next(&j, shown, u.scene, high, view, c); } }
        self.send([to, next], j, &all); self.shot = view; match roles { Ok(_) => Ok(()), Err(e) => Err(e) }
    }
    /// The commands that do not wait for where things go: all of them, or with DLSS (`high`: its surface) the small scene. Which surfaces have one of their own?
    fn most(&mut self, runs: &[Drawn], roles: Option<(usize, usize)>, cuts: &[[i32; 4]], high: Option<usize>, shift: Option<[f32; 2]>, mut c: VkCommandBuffer) -> Vec<bool> {
        let vk = self.t.vk.clone(); let mut own = vec![false; self.targets.len()]; self.waits.restart(); self.give(c, 0);
        if let Some((shown, scene)) = roles {
            for d in runs { for i in [d.state.color, d.depth].into_iter().flatten() { own[i] = true; } } if let Some(h) = high { own[h] = true; } let mut old = std::mem::take(&mut self.twins); for i in (0..own.len()).filter(|i| own[*i]) { self.targets[i] = self.twin(i, &mut old, c); } self.stale = false; for t in old { for i in [t.image, t.many, t.copy] { self.bury(i); } }
            let last = |d: &Drawn| d.state.color == Some(shown); let mut k = 0;
            for d in runs.iter().filter(|d| !d.late && !last(d)) {
                if cuts.get(k).is_some_and(|s| *s == d.state.sc) && Record::solid(d, scene) {
                    self.end(c); check(vk.vkEndCommandBuffer(c), "command buffer"); k += 1; c = self.frames[self.at].cmds[k * 2]; vk.start(c); self.waits.restart(); self.give(c, 0);
                    let s = &d.state; let t = &mut self.targets[scene]; if t.many.there() { t.fresh.add(s.sc[0] + s.dx, s.sc[1], s.sc[2] + s.dx, s.sc[3]); } // whatever slips in there
                }
                self.run(&self.moved(d, shift), c);
            }
            if high.is_none() { for d in runs.iter().filter(|d| last(d)) { self.run(d, c); } self.end(c); self.resolve(shown, Area::default(), c); }
        }
        self.end(c); check(vk.vkEndCommandBuffer(c), "command buffer"); own
    }
    /// From where the points are read.
    fn give(&self, c: VkCommandBuffer, at: u64) { let f = &self.frames[self.at]; self.t.vk.vkCmdBindVertexBuffers(c, 0, 1, &f.points.buffer, &at); self.t.vk.vkCmdBindIndexBuffer(c, f.order.buffer, 0, VK_INDEX_TYPE_UINT32); }
    /// The same run, moved for DLSS by another amount.
    fn moved(&self, d: &Drawn, to: Option<[f32; 2]>) -> Drawn { let mut d = *d; if let (Some(was), Some(to), Some(i)) = (d.shift, to, d.state.color) { let t = &self.targets[i].image; d.state.push.place[2] += (to[0] - was[0]) * 2.0 / t.w as f32; d.state.push.place[3] += (to[1] - was[1]) * 2.0 / t.h as f32; } d }
    /// What the game lays over the scene, at full size: some of it can be behind something, so it starts with the depth of the small one.
    fn over(&mut self, u: &Under, r: &Record, shift: [f32; 2], high: usize, c: VkCommandBuffer) {
        if !r.runs.iter().any(|d| d.late) { return; } let vk = self.t.vk.clone(); let on = *self.targets[high].canvas(); let t = &self.up.tall; if (t.w, t.h, t.samples) != (on.w, on.h, on.samples) { let old = std::mem::take(&mut self.up.tall); self.bury(old); self.up.tall = make(&vk, true, on.w, on.h, on.samples, c); }
        self.end(c); vk.barrier(c); vk.vkCmdClearDepthStencilImage(c, self.up.tall.image, VK_IMAGE_LAYOUT_GENERAL, &VkClearDepthStencilValue::default(), 1, &whole(VK_IMAGE_ASPECT_DEPTH_BIT)); vk.barrier(c);
        if let Some(depth) = r.under(u.scene) {
            let from = self.targets[depth].image; let (area, mut part) = u.fits(&on, &from); part[0] += shift[0] / from.w as f32; part[1] += shift[1] / from.h as f32; let pipe = self.as_is(on.samples, true); let tall = self.up.tall; vk.begin(c, &mut self.waits, &on, Some(&tall), Some(&from)); vk.vkCmdSetViewport(c, 0, 1, &VkViewport { x: 0.0, y: 0.0, width: area.extent.width as f32, height: area.extent.height as f32, minDepth: 0.0, maxDepth: 1.0 }); vk.vkCmdSetScissor(c, 0, 1, &area);
            vk.vkCmdSetDepthWriteEnable(c, 1); vk.vkCmdSetDepthCompareOp(c, VK_COMPARE_OP_ALWAYS); vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, pipe); vk.give_texture(c, self.t.layout, self.t.plain, from.view); vk.vkCmdPushConstants(c, self.t.layout, BOTH, 0, 16, part.as_ptr().cast()); vk.vkCmdDraw(c, 3, 1, 0, 0); vk.vkCmdEndRendering(c); vk.barrier(c);
        }
        let tall = self.targets.len(); self.targets.push(Target { depth: true, image: self.up.tall, many: Image::default(), ..self.targets[high] });
        for d in r.runs.iter().filter(|d| d.late) { let mut d = *d; d.state.color = Some(high); d.depth = Some(tall); self.run(&d, c); } self.end(c); self.targets.truncate(tall);
    }
    /// DLSS: from the small scene to the surface `high`. kind: 0 the picture in between, 1 the game's after one, 2 the game's alone.
    #[allow(clippy::too_many_arguments)]
    fn raise(&mut self, u: &Under, r: &Record, shift: [f32; 2], kind: u32, high: usize, c: VkCommandBuffer, now: u64) {
        let vk = self.t.vk.clone(); let Some(dlss) = self.t.dlss.clone() else { return }; let small = self.targets[u.scene]; let Some(depth) = r.under(u.scene) else { return }; let depth = self.targets[depth].image; self.end(c);
        if (self.up.way.w, self.up.way.h) != (small.image.w, small.image.h) { let old = std::mem::take(&mut self.up.way); self.bury(old); self.up.way = vk.image(small.image.w, small.image.h, WAY, VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, 1, c); }
        if (self.up.out.w, self.up.out.h) != u.to {
            let old = std::mem::take(&mut self.up.out); self.bury(old); self.up.out = vk.image(u.to.0, u.to.1, vk.fine, VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_STORAGE_BIT | VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, 1, c); self.up.follows = false;
        }
        let (way, out) = (self.up.way, self.up.out); vk.barrier(c); vk.vkCmdClearColorImage(c, way.image, VK_IMAGE_LAYOUT_GENERAL, &VkClearColorValue::default(), 1, &whole(VK_IMAGE_ASPECT_COLOR_BIT)); vk.barrier(c);
        if self.up.follows && u.light {
            if self.up.still.0 == 0 { let (_, _, vs, ..) = self.t.motion.unwrap(); let fs = shader!(vk, "still.frag"); self.up.still = vk.full_pipeline(self.t.layout, vs, fs, WAY, 1, false); vk.vkDestroyShaderModule(vk.device, fs, null()); }
            let m = &self.seek.matcher; let mut views: Vec<_> = (0..r.list.views.len().min(m.cameras.len())).filter_map(|i| Some((m.sure[i], &r.list.views[i], m.cameras[i]?))).filter(|v| (small.page..small.page + small.bw).contains(&v.1.page)).collect(); views.sort_by_key(|v| v.0); // the surest last, over the others
            for (_, v, k) in views { let dx = ((v.page - small.page) * 64) as f32; let (a, b) = (corner((v.area[0] + dx) * small.sx + 0.5, v.area[1] * small.sy + 0.5, &small.image), corner((v.area[2] + dx) * small.sx + 0.5, v.area[3] * small.sy + 0.5, &small.image)); if b.x <= a.x || b.y <= a.y { continue; }
                let line = |i: usize| [k.m[i][0], k.m[i][1], k.m[i][2], k.t[i]]; let p: Vec<f32> = [line(0), line(1), line(2), [small.sx, small.sy, shift[0], shift[1]], [dx, 0.0, 0.0, 0.0]].concat(); vk.paint(c, self.up.still, self.t.layout, BOTH, self.t.plain, depth.view, way.top, rect(a.x, a.y, (b.x - a.x) as u32, (b.y - a.y) as u32), None, &p); }
        }
        if self.up.follows {
            if self.up.pipe.0 == 0 { self.up.pipe = self.motion_pipe(); } vk.begin(c, &mut self.waits, &way, Some(&depth), None); vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, self.up.pipe); let f = &self.frames[self.at]; vk.vkCmdBindVertexBuffers(c, 0, 2, [f.points.buffer; 2].as_ptr(), [now, 0].as_ptr()); vk.vkCmdSetDepthCompareOp(c, VK_COMPARE_OP_GREATER_OR_EQUAL); vk.vkCmdSetDepthWriteEnable(c, 0);
            for d in r.runs.iter().filter(|d| d.state.color == Some(u.scene) && d.shift.is_some() && d.n > 0) {
                let Some(p) = d.state.pass[..d.state.passes].iter().find(|p| p.zwrite) else { continue }; let mut s = self.moved(d, Some(shift)).state; let view = if let Some(i) = s.source { self.targets[i].image.view } else { s.view }; s.push.flags = p.flags & !FOG; s.push.fog = [kind as f32, small.sx, small.sy, (p.blend != 0) as u32 as f32];
                let t = &small; let (a, b) = (corner((s.sc[0] + s.dx) as f32 * t.sx + 0.5, s.sc[1] as f32 * t.sy + 0.5, &t.image), corner((s.sc[2] + s.dx) as f32 * t.sx + 0.5, s.sc[3] as f32 * t.sy + 0.5, &t.image)); vk.vkCmdSetScissor(c, 0, 1, &rect(a.x, a.y, (b.x - a.x).max(0) as u32, (b.y - a.y).max(0) as u32));
                vk.give_texture(c, self.t.layout, if s.sampler.0 != 0 { s.sampler } else { self.t.plain }, if view.0 != 0 { view } else { self.t.black }); vk.vkCmdPushConstants(c, self.t.layout, BOTH, 0, size_of::<Push>() as u32, (&raw const s.push).cast()); vk.vkCmdDrawIndexed(c, d.n, 1, d.first, 0, 0);
            }
            vk.vkCmdEndRendering(c);
        }
        vk.barrier(c); let mut n = dlss.hold(); if n.prepare(&vk, c, u.from, u.to, u.mode) { n.run(&vk, c, &small.image, &depth, &way, &out, shift, !self.up.follows, if kind == 2 { 16.683 } else { 8.342 }); self.up.made += 1; } let good = n.works(); drop(n); vk.barrier(c); self.up.follows = true;
        // Its colours, then what the console keeps in the alpha channel.
        let t = self.targets[high]; let on = *t.canvas(); let (area, whole) = u.fits(&on, &small.image); let part = [area.extent.width as f32 / u.to.0 as f32, area.extent.height as f32 / u.to.1 as f32];
        vk.paint(c, u.paint, self.t.layout, BOTH, self.t.smooth, if good { out.view } else { small.image.view }, on.top, area, None, &if good { [0.0, 0.0, part[0], part[1]] } else { whole }); let pipe = self.as_is(on.samples, false); vk.paint(c, pipe, self.t.layout, BOTH, self.t.plain, small.image.view, on.top, area, None, &whole);
        if t.many.there() { self.targets[high].fresh = Area { x0: 0, y0: 0, x1: t.w() as i32, y1: t.h as i32 }; } self.give(c, 0);
    }
    fn motion_pipe(&self) -> VkPipeline {
        let (vs, fs, ..) = self.t.motion.unwrap(); let vb = [0, 1].map(|binding| VkVertexInputBindingDescription { binding, stride: size_of::<Point>() as u32, inputRate: VK_VERTEX_INPUT_RATE_VERTEX }); let at = |location, binding, format, offset| VkVertexInputAttributeDescription { location, binding, format, offset };
        let va = [at(0, 0, VK_FORMAT_R32G32B32_SFLOAT, 0), at(1, 0, VK_FORMAT_R32G32B32_SFLOAT, 12), at(2, 0, VK_FORMAT_R8G8B8A8_UNORM, 24), at(3, 0, VK_FORMAT_R32_SFLOAT, 28), at(4, 1, VK_FORMAT_R32G32B32_SFLOAT, 0)]; let input = VkPipelineVertexInputStateCreateInfo { vertexBindingDescriptionCount: 2, pVertexBindingDescriptions: vb.as_ptr(), vertexAttributeDescriptionCount: 5, pVertexAttributeDescriptions: va.as_ptr(), ..Default::default() };
        self.t.vk.pipeline(self.t.layout, vs, fs, &input, WAY, DEPTH, 1, &VkPipelineColorBlendAttachmentState { colorWriteMask: 3, ..Default::default() })
    }
    /// Copies the alpha channel, or a depth.
    fn as_is(&mut self, samples: u32, depth: bool) -> VkPipeline {
        if let Some(p) = self.up.as_is.iter().find(|p| p.0 == (samples, depth)) { return p.1; } let (.., vs, fs) = self.t.motion.unwrap(); let p = self.t.vk.pipeline(self.t.layout, vs, fs, &VkPipelineVertexInputStateCreateInfo::default(), self.t.vk.fine, if depth { DEPTH } else { VK_FORMAT_UNDEFINED }, samples, &VkPipelineColorBlendAttachmentState { colorWriteMask: if depth { 0 } else { 8 }, ..Default::default() }); self.up.as_is.push(((samples, depth), p)); p
    }
    /// Is there time for one more?
    fn may(&mut self, busy: f64) -> Result<(), usize> {
        self.calm += 1; if busy > HALF && self.pause == 0 { self.heavy = if self.calm > 90 { PAUSE[0] } else { (self.heavy * 2).min(PAUSE[1]) }; self.pause = self.heavy; self.calm = 0; } if self.pause > 0 { self.pause -= 1; self.since = (self.asked, self.t.feed.between()); return Err(6); }
        if self.rest > 0 { self.rest -= 1; self.since = (self.asked, self.t.feed.between()); return Err(5); } self.asked += 1;
        if self.asked - self.since.0 >= TRIAL {
            let shown = self.t.feed.between(); let enough = shown - self.since.1 >= TRIAL * 3 / 4; self.since = (self.asked, shown); if enough { self.next = REST[0]; } else { self.rest = self.next; self.next = (self.next * 2).min(REST[1]); return Err(5); }
        }
        let f = &self.frames[(self.at + FLIGHT - 1) % FLIGHT]; if f.pending && sys::now() - f.sent > RECENT && self.t.vk.vkGetFenceStatus(self.t.vk.device, f.fence) == VK_NOT_READY { return Err(4); } Ok(())
    }
    /// The game's latest picture goes to the window at once: as the game will show it, one picture later, by copying the scene to the surface on the screen.
    fn next(&mut self, j: &Job, shown: usize, scene: usize, high: usize, view: Option<VkImageView>, c: VkCommandBuffer) -> (Option<Lent>, Option<VkImageView>) {
        let to = self.t.feed.take(j.size.0, j.size.1, c); if to.is_none() && !self.t.shots { return (None, view); }
        let t = self.targets[shown]; let same = |a: &Image, b: &Image| (a.w, a.h, a.samples) == (b.w, b.h, b.samples); let mut own = match self.up.next.take() { Some(o) if same(&o.image, &t.image) && same(&o.many, &t.many) => o, o => { if let Some(o) = o { for i in [o.image, o.many, o.copy] { self.bury(i); } } let vk = self.t.vk.clone(); let new = |from: &Image| if from.there() { make(&vk, false, from.w, from.h, from.samples, c) } else { Image::default() }; Target { image: new(&t.image), many: new(&t.many), copy: Image::default(), ..t } } };
        own = Target { image: own.image, many: own.many, copy: own.copy, fresh: Area::default(), ..t }; self.targets[shown] = own;
        for d in j.record.runs.iter().filter(|d| d.state.color == Some(shown)) { let mut d = *d; if d.state.source == Some(scene) { d.state.source = Some(high); } self.run(&d, c); } self.end(c); self.resolve(shown, Area::default(), c); let own = std::mem::replace(&mut self.targets[shown], t); self.up.next = Some(own);
        if let Some(l) = &to { let vk = self.t.vk.clone(); let (area, clear) = fitted(j.size.0, j.size.1, j.shape); vk.barrier(c); vk.paint(c, self.t.paint, self.t.layout, BOTH, self.t.smooth, own.image.view, l.scene.view, area, clear, &j.area); } (to, if self.t.latest { Some(own.image.view) } else { view })
    }
    fn send(&mut self, to: [Option<Lent>; 2], j: &Job, all: &[VkCommandBuffer]) {
        let vk = &self.t.vk; let f = &mut self.frames[self.at]; let c = *all.last().unwrap(); vk.vkCmdWriteTimestamp(c, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, self.times, self.at as u32 * 2 + 1); vk.barrier(c); check(vk.vkEndCommandBuffer(c), "command buffer");
        let i: Vec<_> = all.iter().map(|c| VkCommandBufferSubmitInfo { commandBuffer: *c, ..Default::default() }).collect(); let out = VkSemaphoreSubmitInfo { semaphore: self.t.feed.ready(), value: j.after, stageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, ..Default::default() };
        vk.submit(vk.queue, &VkSubmitInfo2 { commandBufferInfoCount: i.len() as u32, pCommandBufferInfos: i.as_ptr(), signalSemaphoreInfoCount: to.iter().any(Option::is_some) as u32, pSignalSemaphoreInfos: &out, ..Default::default() }, f.fence); f.pending = true; f.sent = sys::now(); self.at = (self.at + 1) % FLIGHT; for (l, between) in to.into_iter().zip([true, false]) { if let Some(mut l) = l { l.between = between; l.tick = j.tick; self.t.feed.give(l, j.after); } }
    }
    /// A surface like that one. Kept from one picture to the next, as the game's are; after a gap it starts again from the game's.
    fn twin(&mut self, i: usize, old: &mut Vec<Target>, c: VkCommandBuffer) -> Target {
        let t = self.targets[i]; let same = |a: &Image, b: &Image| (a.w, a.h, a.samples, a.there()) == (b.w, b.h, b.samples, b.there()); let like = Target { fresh: Area::default(), copy: Image::default(), ..t };
        let kept = old.iter().position(|o| (o.page, o.bw, o.depth) == (t.page, t.bw, t.depth) && same(&o.image, &t.image) && same(&o.many, &t.many)).map(|k| old.swap_remove(k)); if let Some(o) = kept && !self.stale { return Target { fresh: o.fresh, image: o.image, many: o.many, copy: o.copy, ..like }; }
        let vk = self.t.vk.clone(); let new = |from: &Image| if from.there() { make(&vk, t.depth, from.w, from.h, from.samples, c) } else { Image::default() }; let o = kept.unwrap_or_else(|| Target { image: new(&t.image), many: new(&t.many), ..like });
        for (from, to) in [(t.image, o.image), (t.many, o.many)] { if from.there() { vk.copy(c, &mut self.waits, &from, &to, VkOffset3D::default(), VkOffset3D { x: from.w as i32, y: from.h as i32, z: 0 }); } } Target { image: o.image, many: o.many, copy: o.copy, fresh: t.fresh, ..like }
    }
    fn begin(&mut self, color: usize, depth: Option<usize>, from: Option<Image>, c: VkCommandBuffer) {
        if self.open && self.color == Some(color) && self.depth == depth && from.is_none_or(|i| !self.waits.fresh(&i)) { if let Some(i) = &from { self.waits.reads(i); } return; }
        self.end(c); self.t.vk.begin(c, &mut self.waits, self.targets[color].canvas(), depth.map(|d| self.targets[d].canvas()), from.as_ref()); self.open = true; self.color = Some(color); self.depth = depth;
    }
    fn end(&mut self, c: VkCommandBuffer) { if std::mem::take(&mut self.open) { self.t.vk.vkCmdEndRendering(c); } }
    fn resolve(&mut self, i: usize, need: Area, c: VkCommandBuffer) { let mut t = self.targets[i]; if let Some((a, b)) = t.unresolved(need) { self.end(c); self.t.vk.resolve(c, &mut self.waits, &t.many, &t.image, a, b); } self.targets[i] = t; }
    /// The same as the renderer's `flush`, with everything already decided.
    fn run(&mut self, d: &Drawn, c: VkCommandBuffer) {
        let vk = self.t.vk.clone(); let mut s = d.state; let color = s.color.unwrap(); let mut view = s.view; let mut read = None;
        if let Some(i) = s.source {
            let folds = s.pass[..s.passes].iter().any(|p| p.flags & (REPEAT[0] | REPEAT[1] | REGION[0] | REGION[1]) != 0); let from = d.from.wider(AROUND, &self.targets[i]); self.resolve(i, if folds { Area::default() } else { from }, c); let image = self.targets[i].image; view = image.view; read = Some(image);
            if s.looped && !self.targets[i].many.there() { self.end(c); let t = &mut self.targets[i]; ready(&vk, t, c); view = t.copy.view; read = Some(t.copy); let (a, b) = t.around(&from); if b.x > a.x && b.y > a.y { vk.copy(c, &mut self.waits, &t.image, &t.copy, a, b); } }
        }
        self.begin(color, d.depth, read, c); let t = &self.targets[color]; let (a, b) = (corner((s.sc[0] + s.dx) as f32 * t.sx + 0.5, s.sc[1] as f32 * t.sy + 0.5, t.canvas()), corner((s.sc[2] + s.dx) as f32 * t.sx + 0.5, s.sc[3] as f32 * t.sy + 0.5, t.canvas())); vk.vkCmdSetScissor(c, 0, 1, &rect(a.x, a.y, (b.x - a.x).max(0) as u32, (b.y - a.y).max(0) as u32));
        vk.vkCmdSetDepthCompareOp(c, s.compare); vk.give_texture(c, self.t.layout, if s.sampler.0 != 0 { s.sampler } else { self.t.plain }, if view.0 != 0 { view } else { self.t.black });
        for (q, pipe) in s.pass[..s.passes].iter().zip(&d.pipes).filter(|(q, _)| q.mask != 0 || q.zwrite) {
            s.push.flags = q.flags; s.push.strength = q.strength; vk.vkCmdPushConstants(c, self.t.layout, BOTH, 0, size_of::<Push>() as u32, (&raw const s.push).cast()); vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, *pipe); vk.vkCmdSetDepthWriteEnable(c, q.zwrite as u32); vk.vkCmdDrawIndexed(c, d.n, 1, d.first, 0, 0);
        }
        if t.many.there() { let mut to = d.to.wider(AROUND, t); to.cut(&[s.sc[0] + s.dx, s.sc[1], s.sc[2] + s.dx, s.sc[3]]); if !to.empty() { self.targets[color].fresh.add(to.x0, to.y0, to.x1, to.y1); } }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let vk = self.t.vk.clone(); let d = vk.device; for f in &self.frames { if f.pending { vk.vkWaitForFences(d, 1, &f.fence, 1, 5_000_000_000); } } self.drop_twins();
        if let Some(t) = self.up.next.take() { for mut i in [t.image, t.many, t.copy] { vk.destroy(&mut i); } }
        for f in &mut self.frames { for mut i in f.dead.drain(..) { vk.destroy(&mut i); } vk.destroy_buffer(&mut f.points); vk.destroy_buffer(&mut f.order); vk.vkDestroyFence(d, f.fence, null()); vk.vkDestroyCommandPool(d, f.pool, null()); } vk.vkDestroyQueryPool(d, self.times, null()); for i in [&mut self.up.way, &mut self.up.out, &mut self.up.tall] { vk.destroy(i); } for p in self.up.as_is.iter().map(|p| p.1).chain([self.up.pipe, self.up.still]) { if p.0 != 0 { vk.vkDestroyPipeline(d, p, null()); } } if let Some((a, b, _, e)) = self.t.motion { for m in [a, b, e] { vk.vkDestroyShaderModule(d, m, null()); } } if self.up.made > 0 { eprintln!("[dlss] {} pictures", self.up.made); }
        if self.made > 0 { let n = self.made as f64 * 1e6; let why: Vec<String> = WHY.iter().zip(self.alone).filter(|(_, n)| *n > 0).map(|(w, n)| format!("{w} {n}")).collect(); eprintln!("[between] {} pictures made ({}); each: {:.2} ms of work, {:.2} of it to find the movement, {:.2} ms of graphics processor", self.made, if why.is_empty() { "always".into() } else { format!("not made: {}", why.join(", ")) }, self.time as f64 / n, self.seek.time as f64 / n, self.gpu); }
    }
}
