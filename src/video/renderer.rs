//! Draws the console's primitives with Vulkan at the resolution of the display. Pictures the console renders are kept as GPU
//! images ("targets"); everything uploaded by the game stays in the model's memory and is turned into textures on demand.
use crate::core::locks::Hold;
use super::between::{Habits, Point as Vtx};
use super::replay::{Drawn, Job, Record, Replay, Tools, Under, ready};
use super::finer::{Finer, Order};
use super::decode::{Decoder, Level};
use super::display::{COLOR, Display, Feed, Lent, Light, Steps};
use super::rebuild::{self, Network};
use super::maker;
use super::film::Films;
use super::gather::{Gather, Reach};
use super::fonts::{self, Sheet};
use super::letters::{self, Letters};
use crate::signs::{self, Fate, Piece, Pieces, Signs};
use super::map::{self, Map};
use super::vk::*;
use crate::core::hash::{Map64, bytes_of, hash_bytes, hash_wide};
use crate::core::stop::{env, env_on};
use crate::gs::gs::{Eye, Gs, Sink, Vertex, f};
use crate::gs::vram;
use crate::settings::{Can, Controls, VideoSettings};
use crate::{films, shader, stop};
use std::collections::{HashMap, HashSet};
use std::ptr::null;
use std::sync::{Arc, Mutex};
pub(super) const DEPTH: VkFormat = VK_FORMAT_D32_SFLOAT;
const REST: f32 = 1.0 / 1048576.0;               // 1/65536 of a sixteenth of a pixel
pub(super) const Z_SCALE: f32 = 1.0 / 16777216.0;
pub(super) const BOTH: VkShaderStageFlags = VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT;
// What the shader is told, as in gs.frag.
const TEXTURE: i32 = 1;
const USE_ALPHA: i32 = 2;
pub(super) const FOG: i32 = 4;
pub(super) const REGION: [i32; 2] = [8, 16];
const FORCE_ALPHA: i32 = 32;
const KEEP_FAILED: i32 = 64;
const SMOOTH: i32 = 128;
pub(super) const REPEAT: [i32; 2] = [256, 512];
const BOX_FILTER: i32 = 1024;
const NO_ALPHA: i32 = 2048;
const ENTER: i32 = 16384;
const LEAVE: i32 = 32768;
const SHADE: i32 = 1 << 24;
const TURNED: i32 = 1 << 25;
const POINT: i32 = 1 << 26;
pub(super) const FILM: i32 = 1 << 27;                        // a video picture
const CRISP: i32 = 1 << 28;
const LETTERS: i32 = 1 << 29;
const WHOLE: i32 = 1 << 30;
/// From here on, not a depth (see `between`).
const FLAT: f32 = 0.9;
/// So many pictures must have gone the expected way before DLSS begins.
const CALM: u32 = 4;
/// How much finer the surfaces made of layers are. (Their layers are only smoothed: sharper outlines there would cost a fifth of the drawing time.)
const LAYERS: f32 = 4.0;
/// Whether there is time for it: at 120 pictures per second, a picture with many points and samples already takes all there is, unless DLSS makes it lighter.
fn layered(s: &VideoSettings) -> bool { s.dlss > 0 || !s.between || s.w * s.h * s.samples <= 1920 * 1080 * 4 }
/// How much more detailed the textures are with DLSS, besides what makes up for the smaller size.
const FINER: f32 = 0.5;
/// Memory for the triangles of a picture, and for its textures as the console stores them: three times what a race takes, and twice as much from the first time it is not enough.
const ROOMS: [u64; 2] = [24 << 20, 16 << 20];
const COUNT_UP: u32 = 1 << 28;                   // passes that add to or take from the alpha channel
const COUNT_DOWN: u32 = 1 << 29;
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Area { pub x0: i32, pub y0: i32, pub x1: i32, pub y1: i32 }
impl Default for Area { fn default() -> Self { Area { x0: 1 << 20, y0: 1 << 20, x1: -(1 << 20), y1: -(1 << 20) } } }
impl Area {
    #[inline] pub fn add(&mut self, a: i32, b: i32, c: i32, d: i32) { self.x0 = self.x0.min(a); self.y0 = self.y0.min(b); self.x1 = self.x1.max(c); self.y1 = self.y1.max(d); }
    pub fn empty(&self) -> bool { self.x0 >= self.x1 || self.y0 >= self.y1 }
    pub fn meets(&self, o: &Area) -> bool { self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1 }
    /// Just outside of the view: it may have been inside a moment ago.
    #[inline] fn near(&self, sc: &[i32; 4]) -> bool { self.x0 < sc[2] + 96 && self.x1 > sc[0] - 96 && self.y0 < sc[3] + 96 && self.y1 > sc[1] - 96 }
    /// With some more around, inside of that surface. What was empty, or not all inside, stays as it is: it means something else.
    pub fn wider(&self, n: i32, t: &Target) -> Area { let (w, h) = (t.w() as i32, t.h as i32); if self.empty() || self.x0 < 0 || self.y0 < 0 || self.x1 > w || self.y1 > h { return *self; } Area { x0: (self.x0 - n).max(0), y0: (self.y0 - n).max(0), x1: (self.x1 + n).min(w), y1: (self.y1 + n).min(h) } }
    #[inline] pub fn cut(&mut self, sc: &[i32; 4]) { self.x0 = self.x0.max(sc[0]); self.y0 = self.y0.max(sc[1]); self.x1 = self.x1.min(sc[2]); self.y1 = self.y1.min(sc[3]); }
}
#[derive(Clone, Copy, Default)]
/// `many`: multisampled; `fresh`: not yet resolved (console pixels); `turned`: the game sees this depth upside down.
pub(super) struct Target { pub page: u32, pub bw: u32, pub h: u32, pub depth: bool, pub sx: f32, pub sy: f32, pub image: Image, pub many: Image, pub copy: Image, pub fresh: Area, pub drawn: u64, pub turned: bool }
impl Target {
    pub fn w(&self) -> u32 { self.bw * 64 }
    /// What has to be resolved before `need` is read (console pixels; empty: everywhere); it is then taken as done.
    pub fn unresolved(&mut self, need: Area) -> Option<(VkOffset3D, VkOffset3D)> {
        if !self.many.there() || self.fresh.empty() || self.depth { return None; } let mut g = self.fresh; let whole = [0, 0, self.w() as i32, self.h as i32];
        if !need.empty() && need.x0 >= 0 && need.y0 >= 0 && need.x1 <= whole[2] && need.y1 <= whole[3] { g.cut(&[need.x0 - 3, need.y0 - 3, need.x1 + 3, need.y1 + 3]); if g.empty() { return None; } } // outside: the texture repeats, no telling what is read
        if g == self.fresh { self.fresh = Area::default(); } let (sx, sy) = (self.sx, self.sy); let (a, b) = (corner(g.x0 as f32 * sx - 1.0, g.y0 as f32 * sy - 1.0, &self.many), corner(g.x1 as f32 * sx + 2.0, g.y1 as f32 * sy + 2.0, &self.many)); (b.x > a.x && b.y > a.y).then_some((a, b))
    }
    /// The points around a piece of it.
    pub fn around(&self, p: &Area) -> (VkOffset3D, VkOffset3D) { (corner(p.x0 as f32 * self.sx - 2.0, p.y0 as f32 * self.sy - 2.0, &self.image), corner(p.x1 as f32 * self.sx + 3.0, p.y1 as f32 * self.sy + 3.0, &self.image)) }
    pub fn canvas(&self) -> &Image { if self.many.there() { &self.many } else { &self.image } }
}
struct Texture { image: Image, used: u64, brief: bool, mips: u32, born: u64, wants: bool, near: bool } // brief: a video picture, never seen again; wants: a finer one may take its place; near: its points have once been about as large as the picture's
#[derive(Clone, Copy, Default)]
struct Memo { q: [u64; 5], uploads: u64, key: u64, view: VkImageView, frame: u64, mips: u32 }
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Push { pub place: [f32; 4], tex: [f32; 4], region: [f32; 4], pub fog: [f32; 4], pub flags: i32, aref: f32, fix: f32, pub strength: f32 }
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Pass { pub blend: u32, pub mask: u32, pub zwrite: bool, pub flags: i32, pub strength: f32 }
/// Everything a run of triangles shares. Targets are named by their place in the list.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct State { pub color: Option<usize>, depth: Option<usize>, pub source: Option<usize>, pub view: VkImageView, pub sampler: VkSampler, pub push: Push, pub pass: [Pass; 4], pub passes: usize, pub compare: VkCompareOp, pub sc: [i32; 4], tw: f32, th: f32, ox: i32, oy: i32, pub looped: bool, turns: bool, pub dx: i32, letters: bool, key: u64 }
impl Default for State { fn default() -> Self { State { color: None, depth: None, source: None, view: VkImageView(0), sampler: VkSampler(0), push: Push::default(), pass: Default::default(), passes: 0, compare: VK_COMPARE_OP_NEVER, sc: [0; 4], tw: 1.0, th: 1.0, ox: 0, oy: 0, looped: false, turns: false, dx: 0, letters: false, key: 0 } } }
/// The scene drawn for DLSS: smaller, without other smoothing, and moved by less than a point each time. That surface takes the place of the usual
/// one while the game draws the scene, then `Replay` fills the usual one from it. What the game lays over the scene (`hud`) is put
/// aside until then, and drawn at full size.
/// scene: the surface the game draws the scene on, as seen at the last picture; on: the same, if DLSS is in use; now: the small one is in place; aside: the other
/// one of the two; before: how many pictures in a row went as expected; odd: this one does not; changed: it was not so at the last picture; over: the piece of the picture `hud` was seen in.
#[derive(Default)]
struct Low { scene: Option<usize>, on: Option<usize>, now: bool, aside: Target, step: u32, shift: [f32; 2], before: u32, odd: bool, changed: bool, hud: bool, over: Option<[i32; 4]>, solid: bool }
/// The game copies the scene of the picture before to the surface on the screen, then draws the next scene: what one sees is always one picture old. The copy is
/// known, so it is made again at once, on a surface of our own, and the window shows the latest. shown, scene: the two surfaces; copies: the runs that copy, with their points, what they read and where they draw;
/// touched: the surfaces drawn on before; drawn: the scene has been since; odd: something else goes to the screen; on: it was so at the last picture; own: our surface.
#[derive(Default)]
struct Ahead { shown: Option<usize>, scene: Option<usize>, copies: Vec<(State, Vec<Vtx>, Area, Area)>, touched: Vec<usize>, drawn: bool, odd: bool, on: bool, own: [Image; 2], off: bool, latest: bool, view: VkImageView } // off, latest, view: diagnosis
/// Pictures under way at the same time.
const FLIGHT: usize = 3;
#[derive(Default)]
struct Frame { pool: VkCommandPool, cmd: VkCommandBuffer, setup: VkCommandBuffer, fence: VkFence, vertices: Buffer, staging: Buffer, v_at: u64, s_at: u64, dead: Vec<Image>, pending: bool, timed: bool } // dead: replaced since, but still in use
/// What the game draws with (blending, channels written, depth, whether every point is kept), as numbered in `pipeline`: on surfaces with one
/// sample per point, and on the picture itself. Found by playing; one that is missing is made when it is needed.
const KNOWN: [&[u32]; 2] = [
    &[0x101c000, 0x101e201, 0x1020000, 0x103c000, 0x103e021, 0x103e1e1, 0x103e201, 0x1c000, 0x1e021, 0x1e201, 0x1e821, 0x3e021],
    &[0x10060000, 0x20060000, 0x1020000, 0x103c000, 0x103e201, 0x105e028, 0x1060000, 0x107c000, 0x107e021, 0x107e028, 0x107e201, 0x107e821, 0x3c000, 0x5e021, 0x5e028, 0x5e201, 0x62201, 0x7c000, 0x7e021, 0x7e028, 0x7e201, 0x7e821]];
fn pipeline(vk: &Vk, layout: VkPipelineLayout, [vs, fs, solid]: [VkShaderModule; 3], key: u32) -> VkPipeline {
    let vb = VkVertexInputBindingDescription { binding: 0, stride: size_of::<Vtx>() as u32, inputRate: VK_VERTEX_INPUT_RATE_VERTEX }; let at = |location, format, offset| VkVertexInputAttributeDescription { location, binding: 0, format, offset };
    let va = [at(0, VK_FORMAT_R32G32B32_SFLOAT, 0), at(1, VK_FORMAT_R32G32B32_SFLOAT, 12), at(2, VK_FORMAT_R8G8B8A8_UNORM, 24), at(3, VK_FORMAT_R32_SFLOAT, 28)]; let input = VkPipelineVertexInputStateCreateInfo { vertexBindingDescriptionCount: 1, pVertexBindingDescriptions: &vb, vertexAttributeDescriptionCount: 4, pVertexAttributeDescriptions: va.as_ptr(), ..Default::default() };
    let count = key & (COUNT_UP | COUNT_DOWN) != 0; // the console never blends alpha, but the shadows' count is made by blending it: without that, all that stands behind their volumes goes dark
    let b = VkPipelineColorBlendAttachmentState { blendEnable: (count || key & 0x3fff != 0) as u32, srcColorBlendFactor: (key & 31) as _, dstColorBlendFactor: (key >> 5 & 31) as _, colorBlendOp: (key >> 10 & 7) as _, srcAlphaBlendFactor: VK_BLEND_FACTOR_ONE, dstAlphaBlendFactor: if count { VK_BLEND_FACTOR_ONE } else { VK_BLEND_FACTOR_ZERO }, alphaBlendOp: if key & COUNT_DOWN != 0 { VK_BLEND_OP_REVERSE_SUBTRACT } else { VK_BLEND_OP_ADD }, colorWriteMask: key >> 14 & 15 };
    vk.pipeline(layout, vs, if key >> 24 & 1 != 0 { solid } else { fs }, &input, vk.fine, if key >> 18 & 1 != 0 { DEPTH } else { VK_FORMAT_UNDEFINED }, key >> 19 & 31, &b)
}
/// A run of two triangles put aside: the first of those that measure how much of a lamp shows. The game copies a piece of the scene to
/// 32x32 points, then halves that again and again down to 2x2, each time from the same surface: five passes and four copies for each lamp.
struct Held { s: State, batch: [Vtx; 6], origin: [u32; 6], known: usize, from: Area, to: Area } // known: how many of `origin` there are
/// PS2RT_SHOT_HDR=white,times: the pictures taken for the tests are those of an HDR screen, ten bits per colour.
fn shot_light() -> Option<Light> { let v = env("PS2RT_SHOT_HDR")?; let (white, more) = v.split_once(',')?; Some(Light { white: white.parse().ok()?, more: more.parse().ok()?, share: false }) }
/// The piece of a texture its wrapping mode confines it to.
#[derive(Clone, Copy)]
pub(super) struct Part { pub x: u32, pub y: u32, pub w: u32, pub h: u32 }
pub struct Renderer {
    vk: Arc<Vk>, controls: Arc<Controls>, version: u64, set: VideoSettings, display: Option<Display>,
    vs: VkShaderModule, fs: VkShaderModule, solid_fs: VkShaderModule, full_vs: VkShaderModule, show_fs: VkShaderModule, set_layout: VkDescriptorSetLayout, layout: VkPipelineLayout,
    pipelines: HashMap<u32, VkPipeline>, early: Arc<Mutex<HashMap<u32, VkPipeline>>>, maker: Option<std::thread::JoinHandle<()>>, show_pipes: HashMap<(VkFormat, u32), VkPipeline>, samplers: HashMap<u32, VkSampler>, worn: Vec<(u64, VkSampler)>, warned: HashSet<(&'static str, u64)>,
    targets: Vec<Target>, textures: Map64<Texture>, texture_bytes: u64, room: u32, tight: bool, memo: Vec<Memo>, decoder: Decoder, finer: Finer, arriving: Vec<(u64, u64, Image, u64)>, patient: bool, films: Option<Films>, letters: Option<Letters>, pieces: Pieces, signs: Option<Arc<Signs>>, key: u64, sent: u64,
    frames: [Frame; FLIGHT], rooms: [u64; 2], at: usize, frame: u64, s: State, batch: Vec<Vtx>, held: Vec<Held>, from: Area, to: Area, open: bool, on_color: Option<usize>, on_depth: Option<usize>,
    area: [f32; 4], shown_view: VkImageView, black: Image, given: u64, hide: u32, film: u32, sharp: bool, composed: bool, dlss: Option<Arc<Mutex<Box<dyn Network>>>>, ahead: Ahead, low: Low, own: bool, reach: Reach, pick: Option<(f32, f32, u64)>, origin: Vec<u32>, record: Record, recording: bool, sparing: bool, habits: Habits, replay: Option<Replay>, eyes: Vec<[Eye; 2]>, later: [Vec<Image>; 2], shots: bool, slower: f64, // slower: diagnosis, as if the graphics processor took so many times longer; sparing: only what moves by itself is kept (`Habits`), and what is laid over; origin: for each corner in `batch`, its place in the record; later: to be destroyed at the next pictures; shots: tests want the pictures in between
    times: VkQueryPool, gpu_frames: u64, gpu_time: f64, gpu_most: f64, gpu_last: f64, draws: u64, passes_n: u64, decodes: u64, copies: u64, order: InOrder,
}
unsafe impl Send for Renderer {}
/// A surface the console draws on; `samples`: 1 for one that can also be read.
pub(super) fn make(vk: &Vk, depth: bool, w: u32, h: u32, samples: u32, c: VkCommandBuffer) -> Image {
    let u = VK_IMAGE_USAGE_TRANSFER_SRC_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT | if depth { VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT } else { VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT } | if samples > 1 { 0 } else { VK_IMAGE_USAGE_SAMPLED_BIT }; vk.image(w, h, if depth { DEPTH } else { vk.fine }, u, 1, samples, c)
}
/// Where the picture goes in one of that size, if it has another shape, and what is to be black around it.
pub(super) fn fitted(sw: u32, sh: u32, shape: f32) -> (VkRect2D, Option<VkRect2D>) {
    let (w, h) = if shape > 0.0 { (sw.min((sh as f32 * shape).round() as u32), sh.min((sw as f32 / shape).round() as u32)) } else { (sw, sh) }; (rect((sw - w) as i32 / 2, (sh - h) as i32 / 2, w, h), (w != sw || h != sh).then(|| rect(0, 0, sw, sh)))
}
pub(super) fn corner(x: f32, y: f32, i: &Image) -> VkOffset3D { VkOffset3D { x: (x.floor() as i32).clamp(0, i.w as i32), y: (y.floor() as i32).clamp(0, i.h as i32), z: 0 } }
fn blend_key(s: VkBlendFactor, d: VkBlendFactor, o: VkBlendOp) -> u32 { s as u32 | (d as u32) << 5 | (o as u32) << 10 | 1 << 13 }
fn bit_width(v: u32) -> u32 { 32 - v.leading_zeros() }
/// Width and height a texture register describes.
pub(super) fn extent(t: u64) -> (u32, u32) { (1 << f(t, 26, 4).min(10), 1 << f(t, 30, 4).min(10)) }
pub(super) fn levels(t: u64, t1: u64) -> u32 { let (w, h) = extent(t); if f(t1, 6, 3) >= 2 { 1 + f(t1, 2, 3).min(6).min(bit_width(w.max(h)) - 1) } else { 1 } }
impl Renderer {
    pub fn new(vk: Arc<Vk>, controls: Arc<Controls>, window: bool) -> Renderer {
        let mut set = controls.video().drawn(); let can = vk.props.limits.framebufferColorSampleCounts & vk.props.limits.framebufferDepthSampleCounts; while set.samples > 1 && can & set.samples == 0 { set.samples /= 2; }
        let (set_layout, layout) = vk.layout(BOTH, size_of::<Push>() as u32); let frames = std::array::from_fn(|_| { let (pool, [cmd, setup]) = vk.commands(); Frame { pool, cmd, setup, fence: vk.fence(), vertices: vk.buffer(ROOMS[0], VK_BUFFER_USAGE_VERTEX_BUFFER_BIT, false), staging: vk.buffer(ROOMS[1], VK_BUFFER_USAGE_STORAGE_BUFFER_BIT, false), ..Default::default() } });
        let q = VkQueryPoolCreateInfo { queryType: VK_QUERY_TYPE_TIMESTAMP, queryCount: FLIGHT as u32 * 2, ..Default::default() }; let mut times = VkQueryPool(0); check(vk.vkCreateQueryPool(vk.device, &q, null(), &mut times), "clock");
        let pick = env("PS2RT_PICK").and_then(|p| { let mut n = p.split(',').map(|v| v.parse::<f64>().ok()); Some((n.next()?? as f32, n.next()?? as f32, n.next()?? as u64)) });
        let mut r = Renderer {
            version: controls.version(), set, display: None, vs: shader!(vk, "gs.vert"), fs: shader!(vk, "gs.frag"), solid_fs: shader!(vk, "gs_solid.frag"), full_vs: shader!(vk, "full.vert"), show_fs: shader!(vk, "show.frag"), set_layout, layout,
            pipelines: HashMap::new(), early: Default::default(), maker: None, show_pipes: HashMap::new(), samplers: HashMap::new(), worn: vec![], warned: HashSet::new(), targets: vec![], textures: Default::default(), texture_bytes: 0, tight: false, room: match vk.facts() { _ if env_on("PS2RT_PLAIN_TEXTURES") => 0, ("card", 5_500_000_000.., ..) => 2, ("card", 3_500_000_000.., ..) | ("chip", 8_000_000_000.., ..) => 1, _ => 0 }, memo: vec![Memo::default(); 4096], decoder: Decoder::new(vk.clone(), 48 << 20), finer: Finer::new(vk.clone(), !window), arriving: vec![], patient: !window, films: Films::new(vk.clone(), !window), pieces: Pieces::default(), signs: None, letters: (!env_on("PS2RT_PLAIN_LETTERS")).then(|| Letters::new(vk.clone(), !window)), key: 0, sent: 0,
            frames, rooms: ROOMS, at: 0, frame: 0, s: State::default(), batch: Vec::with_capacity(1 << 16), held: vec![], from: Area::default(), to: Area::default(), open: false, on_color: None, on_depth: None,
            area: [0.0, 0.0, 1.0, 1.0], shown_view: VkImageView(0), black: Image::default(), given: 0, hide: 0, film: 0, sharp: !env_on("PS2RT_SMALL_REFLECTIONS"), composed: !env_on("PS2RT_PLAIN_PAINT"), dlss: None, ahead: Ahead { off: env_on("PS2RT_ONE_LATER"), latest: env_on("PS2RT_SHOTS_LATEST"), ..Default::default() }, low: Low::default(), own: false, reach: Reach::default(), pick, origin: vec![], record: Record::default(), recording: false, sparing: false, habits: Habits::default(), replay: None, eyes: vec![], later: Default::default(), shots: env_on("PS2RT_SHOTS_BETWEEN"), slower: env("PS2RT_SLOWER").and_then(|v| v.parse().ok()).unwrap_or(1.0), times, gpu_frames: 0, gpu_time: 0.0, gpu_most: 0.0, gpu_last: 0.0, draws: 0, passes_n: 0, decodes: 0, copies: 0, order: InOrder::default(), vk: vk.clone(), controls: controls.clone(),
        };
        r.start(); r.display = Some(Display::new(vk.clone(), controls, window)); r.black = vk.image(1, 1, COLOR, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, 1, r.setup()); r.clear(&r.black); r.shown_view = r.black.view; r
    }
    /// Gets ready to show a video of the program's own, picture by picture. None: this graphics card does not decode it.
    pub fn open(&mut self, video: &'static [u8], kind: films::Kind) -> Option<usize> { self.films.as_mut()?.open(video, kind) }
    /// Shows a picture of that video, or keeps the former one if it is late.
    pub fn present(&mut self, number: usize) {
        let (frame, setup) = (self.sent + 1, self.setup()); self.frame += 1; if let Some(v) = self.films.as_mut().and_then(|f| f.picture(number as i64, frame, setup)) { self.shown_view = v; }
        let to = self.feed().take(self.set.w, self.set.h, setup); if let Some(t) = &to { self.show(t.scene.view); } self.submit(to, true);
    }
    /// The one for the game: with DLSS if this computer has it.
    pub fn for_game(vk: Arc<Vk>, controls: Arc<Controls>, window: bool) -> Renderer { let (d, ready) = rebuild::open(&vk); let (d, own) = match d { Some(d) => (Some(d), false), None => (Gather::open(&vk).map(|g| Box::new(g) as Box<dyn Network>), true) }; let own = own && d.is_some(); let maker = maker::offered(&vk); controls.learn(Can { dlss: ready, own, maker, making: maker.is_some_and(|m| m as u32 + 1 == controls.video().maker) }); let mut r = Renderer::new(vk, controls, window); r.own = own; r.prepare_pipelines(); r.dlss = d.map(|d| Arc::new(Mutex::new(d))); r }
    fn warn(&mut self, what: &'static str, detail: u64) { if self.warned.insert((what, detail)) { eprintln!("[video] {what} ({detail:x})"); } }
    fn feed(&self) -> &Feed { &self.display.as_ref().unwrap().feed }
    fn cmd(&self) -> VkCommandBuffer { self.frames[self.at].cmd }
    fn setup(&self) -> VkCommandBuffer { self.frames[self.at].setup }
    fn bury(&mut self, i: Image) { if i.there() { self.frames[self.at].dead.push(i); } }
    fn clear(&self, i: &Image) {
        let all = whole(aspect(i.format)); if i.format == DEPTH { self.vk.vkCmdClearDepthStencilImage(self.setup(), i.image, VK_IMAGE_LAYOUT_GENERAL, &VkClearDepthStencilValue::default(), 1, &all); } else { self.vk.vkCmdClearColorImage(self.setup(), i.image, VK_IMAGE_LAYOUT_GENERAL, &VkClearColorValue::default(), 1, &all); }
    }
    fn start(&mut self) {
        let vk = self.vk.clone(); let at = self.at; let f = &mut self.frames[at]; if f.pending { let _t = crate::core::spent::on(crate::core::spent::On::Card); check(vk.vkWaitForFences(vk.device, 1, &f.fence, 1, 5_000_000_000), "waiting for the graphics processor"); vk.vkResetFences(vk.device, 1, &f.fence); f.pending = false; } let q = at as u32 * 2;
        if f.timed { let mut t = [0u64; 2]; if vk.vkGetQueryPoolResults(vk.device, self.times, q, 2, 16, t.as_mut_ptr().cast(), 8, VK_QUERY_RESULT_64_BIT) == VK_SUCCESS { let ms = (t[1] - t[0]) as f64 * vk.props.limits.timestampPeriod as f64 / 1e6; if ms > 0.2 { self.gpu_time += ms; self.gpu_last = ms; self.gpu_most = self.gpu_most.max(ms); self.gpu_frames += 1; } } }
        for mut i in self.later[1].drain(..) { vk.destroy(&mut i); } self.later.swap(0, 1); self.later[0].append(&mut f.dead); // the two pictures in between sent after that one may still read them
        for (b, (room, usage)) in [&mut f.vertices, &mut f.staging].into_iter().zip(self.rooms.iter().zip([VK_BUFFER_USAGE_VERTEX_BUFFER_BIT, VK_BUFFER_USAGE_STORAGE_BUFFER_BIT])) { if b.size < *room { vk.destroy_buffer(b); *b = vk.buffer(*room, usage, false); } }
        f.v_at = 0; f.s_at = 0; vk.vkResetCommandPool(vk.device, f.pool, 0); vk.start(f.cmd); vk.start(f.setup); vk.vkCmdResetQueryPool(f.setup, self.times, q, 2); vk.vkCmdWriteTimestamp(f.setup, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, self.times, q); // once what was sent before is done: the end of the picture in between is not this one's work
        self.order.restart(); let now = self.sent; self.worn.retain(|(from, s)| { let still = now < from + 2 * FLIGHT as u64; if !still { vk.vkDestroySampler(vk.device, *s, null()); } still }); // the picture under way when they were replaced, and the ones in between, were still drawn with them
    }
    fn submit(&mut self, to: Option<Lent>, counted: bool) {
        if let Some(r) = &mut self.replay { r.wait(); } self.end(); let (vk, ready) = (self.vk.clone(), self.feed().ready()); let q = self.at as u32 * 2; let f = &mut self.frames[self.at]; vk.vkCmdWriteTimestamp(f.cmd, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, self.times, q + 1); f.timed = counted;
        self.decoder.flush(f.setup, &f.staging); vk.barrier(f.setup); check(vk.vkEndCommandBuffer(f.setup), "command buffer"); check(vk.vkEndCommandBuffer(f.cmd), "command buffer"); if to.is_some() { self.given += 1; }
        let c = [f.setup, f.cmd].map(|c| VkCommandBufferSubmitInfo { commandBuffer: c, ..Default::default() }); let out = VkSemaphoreSubmitInfo { semaphore: ready, value: self.given, stageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, ..Default::default() };
        let late: Vec<_> = self.films.as_mut().and_then(|f| f.waits()).into_iter().chain(self.finer.waits()).map(|(semaphore, value)| VkSemaphoreSubmitInfo { semaphore, value, stageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, ..Default::default() }).collect();
        vk.submit(vk.queue, &VkSubmitInfo2 { waitSemaphoreInfoCount: late.len() as u32, pWaitSemaphoreInfos: late.as_ptr(), commandBufferInfoCount: 2, pCommandBufferInfos: c.as_ptr(), signalSemaphoreInfoCount: to.is_some() as u32, pSignalSemaphoreInfos: &out, ..Default::default() }, f.fence); f.pending = true;
        if let Some(l) = to { self.feed().give(l, self.given); } self.at = (self.at + 1) % FLIGHT; self.start(); self.sent += 1; if let Some(f) = &mut self.films { f.finished(self.sent.saturating_sub(FLIGHT as u64 - 1)); }
    }
    // ---- fixed objects
    /// `linear`: when enlarging, reducing, and between levels; `clamp`: across and down.
    fn sampler(&mut self, linear: [bool; 3], clamp: [bool; 2], mips: u32) -> VkSampler { self.finer(linear, clamp, mips, false) }
    /// finer: the more detailed copies of a texture are used from further away, for DLSS to gather what they show over several pictures.
    fn finer(&mut self, linear: [bool; 3], clamp: [bool; 2], mips: u32, finer: bool) -> VkSampler {
        let bits = |v: &[bool]| v.iter().rev().fold(0, |a, b| a << 1 | *b as u32); let times = if finer { self.times() } else { 1.0 }; let bias = if finer { -times.log2() - FINER } else { 0.0 }; let (vk, most) = (&self.vk, self.set.anisotropy);
        *self.samplers.entry(bits(&linear) | bits(&clamp) << 3 | mips << 5 | (finer as u32) << 16 | ((times * 64.0) as u32) << 17).or_insert_with(|| {
            let filter = |b| if b { VK_FILTER_LINEAR } else { VK_FILTER_NEAREST }; let side = |b| if b { VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE } else { VK_SAMPLER_ADDRESS_MODE_REPEAT };
            let i = VkSamplerCreateInfo { magFilter: filter(linear[0]), minFilter: filter(linear[1]), mipmapMode: if linear[2] { VK_SAMPLER_MIPMAP_MODE_LINEAR } else { VK_SAMPLER_MIPMAP_MODE_NEAREST }, addressModeU: side(clamp[0]), addressModeV: side(clamp[1]), addressModeW: side(true), anisotropyEnable: (linear[0] && linear[1] && most > 1.0) as u32, maxAnisotropy: most.min(vk.props.limits.maxSamplerAnisotropy), compareOp: VK_COMPARE_OP_ALWAYS, mipLodBias: bias, maxLod: mips as f32 - 1.0, ..Default::default() };
            let mut s = VkSampler(0); check(vk.vkCreateSampler(vk.device, &i, null(), &mut s), "sampler"); s
        })
    }
    fn pipeline(&mut self, blend: u32, mask: u32, depth: bool, samples: u32, solid: bool) -> VkPipeline {
        let key = blend | mask << 14 | (depth as u32) << 18 | samples << 19 | (solid as u32) << 24; if let Some(p) = self.pipelines.get(&key) { return *p; }
        let made = self.early.hold().remove(&key); let p = made.unwrap_or_else(|| pipeline(&self.vk, self.layout, [self.vs, self.fs, self.solid_fs], key)); self.pipelines.insert(key, p); p
    }
    /// All that the game is known to use, made by another thread while it starts: nothing is left to compile in the middle of a race.
    fn prepare_pipelines(&mut self) {
        let (vk, layout, shaders, many, early) = (self.vk.clone(), self.layout, [self.vs, self.fs, self.solid_fs], self.set.samples, self.early.clone()); if let Some(t) = self.maker.take() { let _ = t.join(); }
        let mut keys: Vec<u32> = KNOWN[0].iter().map(|k| k | 1 << 19).chain(KNOWN[1].iter().map(|k| k | many << 19)).filter(|k| !self.pipelines.contains_key(k)).collect(); keys.sort_unstable(); keys.dedup();
        self.maker = std::thread::Builder::new().name("pipelines".into()).spawn(move || { for k in keys { if early.hold().contains_key(&k) { continue; } let p = pipeline(&vk, layout, shaders, k); if let Some(old) = early.hold().insert(k, p) { vk.vkDestroyPipeline(vk.device, old, null()); } } }).ok();
    }
    fn show_pipe(&mut self, samples: u32) -> VkPipeline { let (vk, l, vs, fs) = (&self.vk, self.layout, self.full_vs, self.show_fs); *self.show_pipes.entry((vk.fine, samples)).or_insert_with(|| vk.full_pipeline(l, vs, fs, vk.fine, samples, false)) }
    /// Copies a piece of a picture over a rectangle of another, at any size.
    fn paint(&mut self, from: VkImageView, piece: [f32; 4], to: VkImageView, samples: u32, area: VkRect2D, clear: Option<VkRect2D>) {
        let vk = self.vk.clone(); let l = self.layout; let pipe = self.show_pipe(samples);
        let s = self.sampler([true, true, false], [true; 2], 1); vk.paint(self.cmd(), pipe, l, BOTH, s, from, to, area, clear, &piece);
    }
    // ---- pictures rendered by the console
    fn make(&self, t: &Target, w: u32, h: u32, many: bool) -> Image {
        let i = make(&self.vk, t.depth, w, h, if many { self.set.samples } else { 1 }, self.setup()); self.clear(&i); i
    }
    fn scale(&self, bw: u32) -> (f32, f32) { if bw >= 8 { (self.set.w as f32 / (bw * 64) as f32, self.set.h as f32 / if bw == 8 { 416.0 } else { 448.0 }) } else { (1.0, 1.0) } }
    fn sampled(&self, t: &Target) -> bool { !(self.low.now && t.bw == 8 && (t.depth || self.low.aside.page == t.page)) && self.set.samples > 1 && t.sx > 1.0 && t.bw == 8 }
    fn target(&mut self, page: u32, bw: u32, bottom: i32, depth: bool, like: Option<usize>) -> usize {
        let mut need = ((bottom + 31) & !31).clamp(32, 1024) as u32; let like = like.map(|l| { let l = &self.targets[l]; (l.h, l.sx, l.sy) }); let found = self.targets.iter().position(|x| x.depth == depth && x.page == page && x.bw == bw);
        if let Some(i) = found { let t = &self.targets[i]; if t.h >= need && like.is_none_or(|l| t.h >= l.0 && t.sx == l.1 && t.many.there() == self.sampled(t)) { return i; } } if let Some(l) = like { need = need.max(l.0); }
        self.flush(); self.end(); self.record.unsteady = true; if !depth && found.is_some() && self.low.on == found { self.drop_low(); }
        let i = match found {
            None => { let (sx, sy) = like.map_or_else(|| self.scale(bw), |l| (l.1, l.2)); if like.is_none() && bw >= 8 { need = need.max(if bw == 8 { 416 } else { 448 }); } self.targets.push(Target { page, bw, h: 0, depth, sx, sy, image: Image::default(), many: Image::default(), copy: Image::default(), fresh: Area::default(), drawn: 0, turned: false }); self.targets.len() - 1 }
            Some(i) => { if let Some(l) = like { if self.targets[i].sx != l.1 || self.targets[i].many.there() != self.sampled(&self.targets[i]) { if self.low.before < CALM { self.warn("depth shared between pictures of different sizes", page as u64); } let t = &mut self.targets[i]; t.sx = l.1; t.sy = l.2; t.h = 0; let old = [std::mem::take(&mut t.image), std::mem::take(&mut t.many)]; for o in old { self.bury(o); } } } i }
        };
        let t = &self.targets[i]; let (w, h, old) = ((t.w() as f32 * t.sx).round() as u32, (need as f32 * t.sy).round() as u32, (t.h as f32 * t.sy).round() as u32); let many = self.sampled(t); let (a, b, c) = (t.image, t.many, t.copy);
        let image = if !many || !depth { self.make(t, w, h, false) } else { Image::default() }; let more = if many { self.make(t, w, h, true) } else { Image::default() };
        for (from, to) in [(a, image), (b, more)] { if from.there() && to.there() && old > 0 { let c = self.cmd(); self.vk.copy(c, &mut self.order, &from, &to, VkOffset3D::default(), VkOffset3D { x: w as i32, y: old.min(from.h) as i32, z: 0 }); } }
        for o in [a, b, c] { self.bury(o); }
        let t = &mut self.targets[i]; t.image = image; t.many = more; t.copy = Image::default(); t.h = need; i
    }
    /// Reflections: the game folds the whole picture into a square of 128 points, then lays it on the cars. That square is kept as fine as
    /// the picture itself. Only what triangles draw from the picture is concerned: rectangles make blurs, which must stay blurs.
    /// The other small surfaces are textures the game makes of several layers that slide over each other (water, energy, clouds, car paint). With
    /// points as large as theirs, a layer that slides by less than one gets blurred, then sharp again: finer, it just slides.
    fn enlarge(&mut self, i: usize, k: f32) {
        let t = &self.targets[i]; if t.bw >= 8 || t.depth || t.sx >= k { return; }
        self.flush(); self.end(); self.record.unsteady = true; let t = &self.targets[i]; let (w, h) = (t.w() * k as u32, t.h * k as u32); let image = self.make(t, w, h, false); self.paint(t.image.view, [0.0, 0.0, 1.0, 1.0], image.view, 1, rect(0, 0, w, h), None);
        let t = &mut self.targets[i]; let old = [std::mem::replace(&mut t.image, image), std::mem::take(&mut t.copy)]; (t.sx, t.sy) = (k, k); for o in old { self.bury(o); }
    }
    /// The scene begins: on the small surface, which starts with what the other holds.
    fn lower(&mut self, i: usize) {
        self.flush(); self.end(); self.resolve(i, Area::default()); let t = self.targets[i]; let (lw, lh) = self.low_size(); let (sx, sy) = (lw as f32 / 512.0, t.sy * lh as f32 / self.set.h as f32); let (w, h) = ((t.w() as f32 * sx).round() as u32, (t.h as f32 * sy).round() as u32);
        if (self.low.aside.image.w, self.low.aside.image.h) != (w, h) { let old = [std::mem::take(&mut self.low.aside.image), std::mem::take(&mut self.low.aside.copy)]; for o in old { self.bury(o); } let image = self.make(&Target { many: Image::default(), ..t }, w, h, false); self.low.aside.image = image; }
        if self.low.changed { self.record.unsteady = true; } let l = &mut self.low; (l.aside.page, l.aside.bw, l.aside.h, l.aside.sx, l.aside.sy, l.aside.fresh) = (t.page, t.bw, t.h, sx, sy, Area::default()); l.now = true; l.step = l.step.wrapping_add(1) & 0xffff; l.shift = rebuild::jitter(l.step * 2); self.swap(i);
        let to = self.targets[i].image; self.paint(t.image.view, [0.0, 0.0, 1.0, 1.0], to.view, 1, rect(0, 0, w, h), None);
    }
    /// How many times smaller the scene is drawn. With the port's own way of rebuilding it, that changes along the way.
    fn times(&self) -> f32 { if self.own { self.reach.times(self.set.h) } else { rebuild::scale(self.set.dlss) } }
    fn low_size(&self) -> (u32, u32) { let k = self.times(); ((self.set.w as f32 / k).round() as u32, (self.set.h as f32 / k).round() as u32) }
    fn swap(&mut self, i: usize) { let (t, a) = (&mut self.targets[i], &mut self.low.aside); std::mem::swap(&mut t.image, &mut a.image); std::mem::swap(&mut t.many, &mut a.many); std::mem::swap(&mut t.copy, &mut a.copy); std::mem::swap(&mut t.sx, &mut a.sx); std::mem::swap(&mut t.sy, &mut a.sy); std::mem::swap(&mut t.fresh, &mut a.fresh); }
    /// Back to the usual way, with whatever the small surface holds.
    fn drop_low(&mut self) {
        self.low.before = 0; self.low.changed = true; let Some(i) = self.low.on.take() else { return }; if !std::mem::take(&mut self.low.now) { return; } self.flush(); self.end(); self.swap(i); let (from, t) = (self.low.aside.image, self.targets[i]); let to = *t.canvas(); self.paint(from.view, [0.0, 0.0, 1.0, 1.0], to.top, to.samples, rect(0, 0, to.w, to.h), None); self.stale(i);
    }
    /// Its several samples per point have all changed.
    fn stale(&mut self, i: usize) { let t = &mut self.targets[i]; if t.many.there() { t.fresh = Area { x0: 0, y0: 0, x1: t.w() as i32, y1: t.h as i32 }; } }
    /// What this run of triangles is, for DLSS: laid over the scene, or moved with it.
    fn sort(&mut self, s: &State) -> (bool, bool) {
        let flat = self.batch.iter().all(|v| v.z >= FLAT); let p = &s.pass[0]; let l = &mut self.low;
        if !flat && p.blend == 0 && p.zwrite && s.source.is_none() { l.solid = true; l.hud = false; if l.over == Some(s.sc) { l.odd = true; } } // the scene again, over what was laid on it?
        else if flat && p.zwrite && p.mask == 15 && s.sampler.0 != 0 { l.hud = true; l.over = Some(s.sc); }
        (l.now && l.hud, l.now && !l.hud && !flat && !s.looped)
    }
    /// The player chose another size: every picture is made again, with what it holds.
    fn resize(&mut self, gs: &mut Gs, set: VideoSettings) {
        self.drop_low(); if let Some(d) = &self.dlss { d.hold().try_again(); } let old = std::mem::take(&mut self.low.aside); for i in [old.image, old.many, old.copy] { self.bury(i); } self.low = Low { step: self.low.step, ..Default::default() };
        self.flush(); self.end(); self.forget(); for i in 0..self.targets.len() { self.resolve(i, Area::default()); }
        let can = self.vk.props.limits.framebufferColorSampleCounts & self.vk.props.limits.framebufferDepthSampleCounts; self.set = set; while self.set.samples > 1 && can & self.set.samples == 0 { self.set.samples /= 2; }
        let big: HashSet<(u32, u32)> = self.targets.iter().filter(|t| !t.depth && t.bw >= 8).map(|t| (t.page, t.bw)).collect(); let mut old = std::mem::take(&mut self.targets);
        old.retain(|t| if t.depth { for i in [t.image, t.many, t.copy] { self.bury(i); } false } else { true }); // depth never outlives a picture
        for mut t in old {
            if big.contains(&(t.page, t.bw)) {
                (t.sx, t.sy) = self.scale(t.bw); let (w, h) = ((t.w() as f32 * t.sx).round() as u32, (t.h as f32 * t.sy).round() as u32); let image = self.make(&t, w, h, false); self.paint(t.image.view, [0.0, 0.0, 1.0, 1.0], image.view, 1, rect(0, 0, w, h), None);
                let many = if self.sampled(&t) { let m = self.make(&t, w, h, true); self.paint(t.image.view, [0.0, 0.0, 1.0, 1.0], m.view, self.set.samples, rect(0, 0, w, h), None); m } else { Image::default() };
                for i in [t.image, t.many, t.copy] { self.bury(i); } t.image = image; t.many = many; t.copy = Image::default();
            }
            self.targets.push(t);
        }
        let now = self.sent; self.worn.extend(self.samplers.drain().map(|s| (now, s.1))); self.s = State::default(); gs.dirty = true; self.hide = 2; if self.maker.is_some() { self.prepare_pipelines(); }
    }
    /// In split screen the second view is drawn into the same picture, some pages further right: how many pages, or 0.
    fn inside(&self, gs: &Gs, page: u32, bw: u32, right: i32) -> u32 {
        let mut best: Option<&Target> = None;
        for t in self.targets.iter().filter(|t| !t.depth && t.bw == bw) { if t.page == page { return 0; } if t.page < page && page < t.page + bw && ((page - t.page) * 64) as i32 + right <= t.w() as i32 && t.drawn >= gs.page_up[page as usize] && best.is_none_or(|b| t.drawn > b.drawn) { best = Some(t); } }
        best.map_or(0, |b| page - b.page)
    }
    /// The latest picture that holds the console address `bp`, and where in it.
    fn covering(&self, gs: &Gs, bp: u32, bw: u32, w: u32, h: u32) -> Option<(usize, i32, i32)> {
        let mut best: Option<(usize, i32, i32)> = None; let (page, b) = (bp >> 5, bp & 31); let bx = (b & 1) | (b >> 1 & 2) | (b >> 2 & 4); let by = (b >> 1 & 1) | (b >> 2 & 2);
        for (i, t) in self.targets.iter().enumerate() {
            if t.depth || page < t.page || page >= t.page + t.bw * (t.h / 32) || t.drawn < gs.page_up[page as usize] || best.is_some_and(|b| t.drawn <= self.targets[b.0].drawn) { continue; }
            let d = page - t.page; let (px, py) = (d % t.bw * 64 + bx * 8, d / t.bw * 32 + by * 8); if bw.max(1) != t.bw && (px % 64 + w > 64 || py % 32 + h > 32) { continue; } best = Some((i, px as i32, py as i32));
        }
        best
    }
    fn begin(&mut self, color: usize, depth: Option<usize>, from: Option<Image>) {
        if self.open && self.on_color == Some(color) && (self.on_depth == depth || depth.is_none()) && from.is_none_or(|i| !self.order.fresh(&i)) { if let Some(i) = &from { self.order.reads(i); } return; } self.end();
        let c = self.cmd(); self.vk.begin(c, &mut self.order, self.targets[color].canvas(), depth.map(|d| self.targets[d].canvas()), from.as_ref()); self.passes_n += 1; self.open = true; self.on_color = Some(color); self.on_depth = depth;
    }
    fn end(&mut self) { if self.open { self.vk.vkCmdEndRendering(self.cmd()); self.open = false; } self.on_color = None; self.on_depth = None; }
    /// Brings the plain version of a picture up to date, at least where `need` says (console pixels; empty: everywhere).
    fn resolve(&mut self, i: usize, need: Area) {
        let t = &mut self.targets[i]; let (many, image) = (t.many, t.image); if let Some((a, b)) = t.unresolved(need) { self.end(); let c = self.cmd(); self.vk.resolve(c, &mut self.order, &many, &image, a, b); self.copies += 1; }
    }
    // ---- textures uploaded by the game
    /// How many times more points a texture of that size is given, across and down: what the card's memory allows.
    /// How many times larger a texture is drawn afresh: as much as this picture can show of it, and this card can hold. Four levels: 720p, 1080p, 1440p, 2160p.
    fn finer_by(&self, w: u32, h: u32) -> u32 {
        let points = w * h; if w.min(h) < 4 || points > 0x20000 { return 1; } if self.vk.short() || self.tight { return 1; } if self.set.light { return if self.room > 0 { 2 } else { 1 }; } if self.room < 2 { return 1 + self.room; }
        let four = match self.set.h { ..=800 => 0x4000, ..=1100 => 0x8000, ..=1500 => 0x10000, _ => 0x20000 }; if points <= four { 4 } else { 2 }
    }
    /// `fine`: whether it may be drawn afresh with more points, and whether it goes on from one side to the other. Returns how many levels it has, too.
    fn texture(&mut self, gs: &mut Gs, t: u64, t1: u64, c: usize, part: Option<Part>, fine: Option<[bool; 2]>) -> (VkImageView, u32) {
        let psm = f(t, 20, 6); let (mut w, mut h) = extent(t); let four = matches!(psm, vram::T4 | vram::T4HL | vram::T4HH); let eight = matches!(psm, vram::T8 | vram::T8H); let half = vram::bits(psm) == 16;
        let (mut bp, mut bw) = ([0; 7], [0; 7]); bp[0] = f(t, 0, 14); bw[0] = f(t, 14, 6); let mut mips = levels(t, t1); let (mut x0, mut y0) = (0, 0); if let Some(p) = part { (x0, y0, w, h) = (p.x, p.y, p.w, p.h); mips = mips.min(bit_width(w.max(h))); }
        let fine = fine.filter(|_| four || eight).map(|over| (over, self.finer_by(w, h))).filter(|f| f.1 > 1); let mark = fine.map_or(0, |(o, n)| (n | (o[0] as u32) << 4 | (o[1] as u32) << 5 | f(t, 34, 1) << 6) as u64);
        let m = [gs.r[0x34 + c], gs.r[0x36 + c]]; for i in 1..mips as usize { let k = (i as u32 - 1) % 3 * 20; bp[i] = f(m[(i - 1) / 3], k, 14); bw[i] = f(m[(i - 1) / 3], k + 14, 6); }
        let csa = f(t, 56, 5) * 16; let paint = if four { gs.slot[(csa >> 4 & 15) as usize] } else if eight { hash_wide(bytes_of(&gs.slot), 1) } else { gs.r[0x3b] };
        let q = [t & 0x7ffffffff | (mips as u64) << 40 | mark << 48, paint, if mips > 1 { m[0] } else { 0 }, if mips > 4 { m[1] } else { 0 }, part.map_or(0, |_| x0 as u64 | (y0 as u64) << 16 | (w as u64) << 32 | (h as u64) << 48)];
        let memo = &mut self.memo[(hash_bytes(bytes_of(&q), 0) >> 20 & 4095) as usize]; if memo.uploads == gs.uploads && memo.q == q {
            let mut asks = false; self.key = memo.key; if memo.frame != self.frame { memo.frame = self.frame; if let Some(x) = self.textures.get_mut(&memo.key) { x.used = self.frame; asks = x.wants && (x.near || !self.set.light); } } if !asks { return (memo.view, memo.mips); }
        }
        let (block_w, block_h, shift) = match psm { vram::T4 => (32, 16, 9), vram::T8 => (16, 16, 8), _ if half => (16, 8, 7), _ => (8, 8, 6) }; let mut key = hash_bytes(bytes_of(&[f(t, 20, 14) as u64 | (mips as u64) << 20 | mark << 24, paint]), if part.is_some() { q[4] } else { 5 });
        for i in 0..mips as usize {
            let (lw, lh) = ((w >> i).max(1), (h >> i).max(1)); let small = w >> i < block_w || h >> i < block_h;
            for y in ((y0 >> i) & !(block_h - 1)..(y0 >> i) + lh).step_by(block_h as usize) { for x in ((x0 >> i) & !(block_w - 1)..(x0 >> i) + lw).step_by(block_w as usize) { let a = vram::address(psm, bp[i], bw[i], x, y); let mut s = gs.stamp[(a >> shift & 0x3fff) as usize]; if small { s = s.wrapping_add((a & ((1 << shift) - 1)) as u64); } key = (key ^ s).wrapping_mul(0x9e3779b97f4a7c15); key ^= key >> 32; } }
        }
        let frame = self.frame; let mut memo = Memo { q, uploads: gs.uploads, key, view: VkImageView(0), frame, mips }; let place = (hash_bytes(bytes_of(&q), 0) >> 20 & 4095) as usize; self.key = key;
        let palette = |gs: &Gs| -> Vec<u32> { if eight { gs.clut.to_vec() } else if four { (0..16).map(|i| gs.clut[(csa + i) as usize & 255]).collect() } else { vec![] } }; let level = |i: usize| Level { psm, bp: bp[i], bw: bw[i], x: x0 >> i, y: y0 >> i, w: (w >> i).max(1), h: (h >> i).max(1) }; let places = move |i: usize| (psm, bp[i], bw[i], [x0 >> i, y0 >> i, (w >> i).max(1), (h >> i).max(1)]);
        if let Some(x) = self.textures.get_mut(&key) {
            x.used = frame; memo.view = x.image.view; memo.mips = x.mips; self.memo[place] = memo;
            if x.wants && frame > x.born && (x.near || !self.set.light) && let Some((over, times)) = fine { // seen again: worth drawing afresh
                gs.settle_texture((0..mips as usize).map(places)); let levels: Vec<Level> = (0..mips as usize).map(level).collect(); if let Some((image, value)) = self.finer.add(&gs.vram, &Order { levels: &levels, palette: &palette(gs), texa: gs.r[0x3b], times, over, fill: f(t, 34, 1) != 0, packed: self.set.light && self.vk.blocks_of_4 }) { x.wants = false; self.arriving.push((value, key, image, frame)); }
            }
            return (memo.view, memo.mips);
        }
        self.decodes += 1; let image = self.vk.image(w, h, COLOR, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, mips, 1, self.setup()); self.texture_bytes += image.size; memo.view = image.view; self.memo[place] = memo; self.textures.insert(key, Texture { image, used: frame, brief: part.is_some_and(|p| p.w == 640), mips, born: frame, wants: fine.is_some(), near: false }); gs.settle_texture((0..mips as usize).map(places));
        let palette = palette(gs); let setup = self.setup(); let g = &mut self.frames[self.at];
        for i in 0..mips as usize { if !self.decoder.add(setup, &g.staging, &mut g.s_at, &gs.vram, level(i), &palette, gs.r[0x3b], image.image, i as u32) { stop!("too many textures in one frame"); } }
        (image.view, mips)
    }
    /// The finer textures that are ready take the place of the game's.
    fn settle_finer(&mut self, gs: &mut Gs) {
        let free = 16.6 - self.gpu_last * if self.replay.is_some() { 2.0 } else { 1.0 }; self.finer.send((free * 0.4).clamp(0.7, if self.set.light { 2.0 } else { 5.0 })); if self.arriving.is_empty() { return; } let now = self.frame; let until = if self.patient { self.arriving.iter().filter(|a| a.3 + 1 < now).map(|a| a.0).max() } else { None }; let reached = self.finer.reached(until).min(until.unwrap_or(if self.patient { 0 } else { u64::MAX })); let mut new = false;
        for (value, key, image, from) in std::mem::take(&mut self.arriving) {
            if value > reached { self.arriving.push((value, key, image, from)); continue; } self.finer.used(value);
            if let Some(x) = self.textures.get_mut(&key) { self.texture_bytes = self.texture_bytes + image.size - x.image.size; let old = std::mem::replace(&mut x.image, image); x.mips = image.mips; self.bury(old); new = true; } else { self.bury(image); }
        }
        if new { gs.dirty = true; gs.uploads += 1; } // what was known of them by their addresses is not true any more
    }
    // ---- drawing state
    fn blending(&mut self, gs: &Gs, mask: u32, alpha: u64, test: u64, blend: bool, zwrite: bool, flags: i32) {
        const ONE: VkBlendFactor = VK_BLEND_FACTOR_ONE; const ZERO: VkBlendFactor = VK_BLEND_FACTOR_ZERO; const K: VkBlendFactor = VK_BLEND_FACTOR_SRC1_COLOR; const IK: VkBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC1_COLOR; const DA: VkBlendFactor = VK_BLEND_FACTOR_DST_ALPHA;
        const ADD: VkBlendOp = VK_BLEND_OP_ADD; const SUB: VkBlendOp = VK_BLEND_OP_SUBTRACT; const REV: VkBlendOp = VK_BLEND_OP_REVERSE_SUBTRACT; let kind = alpha & 0xff;
        // Each step: how to blend, what the shader puts out, how strongly, and whether colours are written.
        let mut o = [(0u32, 0i32, 1.0f32, true); 2]; let mut n = 1;
        if blend {
            let [a, b, c, d] = [0, 2, 4, 6].map(|k| f(alpha, k, 2)); let (a, b, d) = (a.min(2), b.min(2), d.min(2)); self.s.push.fix = if c == 2 { f(alpha, 32, 8) as f32 / 128.0 } else { -1.0 }; let key = |s, d, op| blend_key(s, d, op);
            if a == b { if d == 1 { o[0].3 = false; } else if d == 2 { o[0].2 = 0.0; } }
            else if c == 1 { // scaled by what the picture's alpha holds, where 128 means 1: in two steps, because the GPU counts 255 as 1
                if (a, b, d) == (0, 2, 1) || (a, b, d) == (2, 0, 1) { let k = key(DA, ONE, if a == 0 { ADD } else { REV }); o = [(k, 0, 1.0, true), (k, 0, 127.0 / 128.0, true)]; n = 2; }
                else { self.warn("blending by the picture's own alpha is approximate", kind); o[0] = (key(DA, if d == 1 { VK_BLEND_FACTOR_ONE_MINUS_DST_ALPHA } else { ZERO }, ADD), 0, 1.0, true); }
            } else {
                match a * 9 + b * 3 + d {
                    3 => o[0] = (key(ONE, K, SUB), 2, 1.0, true), 4 => o[0] = (key(ONE, IK, ADD), 1, 1.0, true), 5 => o[0] = (key(ONE, K, SUB), 1, 1.0, true), 6 => o[0] = (0, 2, 1.0, true), 7 => o[0] = (key(ONE, ONE, ADD), 1, 1.0, true), 8 => o[0] = (0, 1, 1.0, true),
                    9 => o[0] = (key(ONE, K, ADD), 3, 1.0, true), k @ (10 | 11) => { o[0] = (key(ONE, K, REV), 1, 1.0, true); if k == 10 { self.warn("unusual blending", kind); } }
                    15 => o[0] = (key(ONE, K, ADD), 0, 1.0, true), 16 => o[0] = (key(VK_BLEND_FACTOR_DST_COLOR, ONE, ADD), 4, 1.0, true), 17 => o[0] = (key(ONE, K, ADD), 0, 0.0, true), 18 => o[0] = (0, 3, 1.0, true), 19 => o[0] = (key(ONE, ONE, REV), 1, 1.0, true), 20 | 23 => o[0].2 = 0.0,
                    21 => o[0] = (key(ONE, K, SUB), 0, 1.0, true), 22 => o[0] = (key(ONE, IK, ADD), 0, 0.0, true), _ => {}
                }
            }
        }
        let mut at = if f(test, 0, 1) != 0 { f(test, 1, 3) } else { 1 }; let fail = f(test, 12, 2); if at != 1 && fail == 1 && !zwrite { at = 1; } // colour written either way, depth never: no test needed
        self.s.passes = 0; let s = &mut self.s;
        let mut add = |m: u32, zw: bool, extra: i32| for (i, k) in o[..n].iter().enumerate() { let last = i + 1 == n; let mut mask = if k.3 { m } else { m & 8 }; if !last { mask &= 7; } s.pass[s.passes] = Pass { blend: k.0, mask, zwrite: zw && last, flags: flags | extra | (at << 16) as i32 | k.1 << 20, strength: k.2 }; s.passes += 1; };
        if at != 0 { add(mask, zwrite, 0); } if at != 1 { match fail { 1 => add(mask, false, KEEP_FAILED), 2 => add(0, zwrite, KEEP_FAILED), 3 => add(mask & 7, false, KEEP_FAILED), _ => {} } }
        if f(test, 14, 1) != 0 { self.warn("destination alpha test not handled", test); } if gs.r[0x49] & 1 != 0 && blend { self.warn("per-pixel blending switch not handled", kind); } if gs.r[0x46] & 1 == 0 { self.warn("colours that wrap instead of saturating", 0); }
    }
    fn prepare(&mut self, gs: &mut Gs, kind: u32, area: &Area) {
        let r = &gs.r; let p = r[0] as u32; let c = gs.context(); let (b, z, x, e, t, t1, al, cl) = (r[0x4c + c], r[0x4e + c], r[0x40 + c], r[0x47 + c], r[6 + c], r[0x14 + c], r[0x42 + c], r[8 + c]); let (fogc, fba) = (r[0x3d], r[0x4a + c]); let fpsm = f(b, 24, 6);
        if fpsm > 1 { self.warn("picture format not handled", fpsm as u64); } let page = f(b, 0, 9); let mut s = State { sc: [f(x, 0, 11) as i32, f(x, 32, 11) as i32, f(x, 16, 11) as i32 + 1, f(x, 48, 11) as i32 + 1], ..Default::default() };
        // For shadows seen from inside, the game turns the depth buffer over by drawing on it (white minus what is there), counts
        // the volumes from behind, and turns it back. The depth kept here stays as it is; comparisons are turned over instead.
        if kind == 6 && b >> 32 == 0xff000000 && p >> 6 & 1 != 0 && f(al, 0, 8) == 0xa4 && f(al, 32, 8) == 0x80 {
            if let Some(d) = self.targets.iter().position(|d| d.depth && d.page <= page && page < d.page + d.bw && d.bw == f(b, 16, 6)) { s.depth = Some(d); s.turns = true; self.s = s; return; }
        }
        let bw = f(b, 16, 6).max(1); let zt = if f(e, 16, 1) != 0 { f(e, 17, 2) } else { 1 }; let zwrite = f(z, 32, 1) == 0 && f(e, 16, 1) != 0; let bottom = s.sc[3].min(area.y1); let mut inside = self.inside(gs, page, bw, s.sc[2]); if inside > f(z, 0, 9) { inside = 0; }
        let col = self.target(page - inside, bw, bottom, false, None); if self.low.on == Some(col) && !self.low.now { self.lower(col); } let dep = (zt >= 2 || (zwrite && bw >= 8)).then(|| self.target(f(z, 0, 9) - inside, bw, bottom, true, Some(col))); // (creating a picture draws what is pending with the former state)
        if self.sharp && p & 16 != 0 && (3..=5).contains(&kind) && self.targets[col].bw < 8 && f(t, 20, 6) <= 1 && self.covering(gs, f(t, 0, 14), f(t, 14, 6), 8, 8).is_some_and(|(i, ..)| self.targets[i].bw >= 8) { self.enlarge(col, self.scale(8).0.ceil().clamp(1.0, 8.0)); }
        else if self.composed && layered(&self.set) && p & 80 == 80 && kind >= 3 && self.targets[col].bw < 8 && f(t1, 5, 1) != 0 && self.covering(gs, f(t, 0, 14), f(t, 14, 6), 8, 8).is_none() { self.enlarge(col, LAYERS); }
        s.dx = (inside * 64) as i32; s.color = Some(col); s.depth = dep; s.compare = [VK_COMPARE_OP_NEVER, VK_COMPARE_OP_ALWAYS, VK_COMPARE_OP_GREATER_OR_EQUAL, VK_COMPARE_OP_GREATER][zt as usize]; if zt == 0 { self.s = s; return; }
        let turned = dep.is_some_and(|d| self.targets[d].turned); if turned { if zt >= 2 { s.compare = if zt == 2 { VK_COMPARE_OP_LESS_OR_EQUAL } else { VK_COMPARE_OP_LESS }; } if zwrite { self.warn("depth written while turned over", 0); } }
        let t0 = &self.targets[col]; let (csx, csy) = (t0.sx, t0.sy); let enlarged = csx > 1.0 && t0.bw < 8; let u = &mut s.push; u.place = [2.0 / t0.w() as f32, 2.0 * t0.sy / t0.image.h as f32, 0.0, -1.0]; u.place[2] = -1.0 + s.dx as f32 * u.place[0]; u.aref = f(e, 4, 8) as f32; u.fix = -1.0; let mut flags = if turned { TURNED } else { 0 };
        if p & 16 != 0 {
            flags |= TEXTURE | if f(t, 34, 1) != 0 { USE_ALPHA } else { 0 } | (f(t, 35, 2) << 12) as i32; let psm = f(t, 20, 6); let (w, h) = extent(t); let mm = f(t1, 6, 3); let mut wrap = [f(cl, 0, 2), f(cl, 2, 2)]; s.tw = w as f32; s.th = h as f32; let lin = f(t1, 5, 1) != 0; let min = mm == 1 || mm >= 4; if !lin { flags |= POINT; } let uv = p >> 8 & 1 != 0;
            let mut from = self.covering(gs, f(t, 0, 14), f(t, 14, 6), if uv { 8 } else { w }, if uv { 8 } else { h }); if from.is_some() && psm > 1 { self.warn("a rendered picture is read in another format", f(t, 0, 14) as u64 | (psm as u64) << 16 | (page as u64) << 24); from = None; }
            if let Some((i, ox, oy)) = from {
                let g = &self.targets[i]; (s.ox, s.oy) = (ox, oy); s.source = Some(i); s.looped = i == col; let big = [g.w() as f32, g.image.h as f32 / g.sy]; let (gsx, gsy, small) = (g.sx, g.sy, g.bw < 8); u.tex = [w as f32 / big[0], h as f32 / big[1], ox as f32 / big[0], oy as f32 / big[1]]; if psm == 1 { flags |= NO_ALPHA; } let mut repeat = [false; 2];
                for (i, (o, n, scale)) in [(ox as f32, w as f32, gsx), (oy as f32, h as f32, gsy)].into_iter().enumerate() {
                    let half = 0.5 / scale; let all = o == 0.0 && n >= big[i]; repeat[i] = wrap[i] == 0 && o == 0.0 && n == big[i]; if uv || all { continue; }
                    if wrap[i] == 0 { flags |= REPEAT[i]; u.region[i] = o / big[i]; u.region[i + 2] = (o + n) / big[i]; } else { flags |= REGION[i]; u.region[i] = (o + half) / big[i]; u.region[i + 2] = (o + n - half) / big[i]; }
                }
                let finer = gsx > csx || enlarged || (gsx > 1.0 && g.bw < 8); s.sampler = self.sampler([lin || finer, min || finer, false], [!repeat[0], !repeat[1]], 1); if finer { flags |= BOX_FILTER | if gsx == LAYERS && small && lin && !uv { CRISP } else { 0 }; } else if gsx < csx && kind == 6 && lin { flags |= SMOOTH; } else if gsx < csx && gsx == 1.0 && small && lin && !uv && self.composed { flags |= BOX_FILTER | CRISP; } // a texture the game has composed (car paint, water): as clean as any other, near and far
            } else {
                // A texture confined to a piece of itself becomes a texture of its own, so that filtering never reaches beyond the piece.
                let film = csx > 1.0 && kind == 6 && uv && lin && psm <= 1 && f(t, 14, 6) == 10 && w == 1024 && h == 1024;
                let align = (1 << (levels(t, t1) - 1)) - 1; let full = [w, h]; let (mut at, mut size, mut all) = ([0; 2], full, true); u.tex = [1.0, 1.0, 0.0, 0.0]; let limits = [(f(cl, 4, 10), f(cl, 14, 10)), (f(cl, 24, 10), f(cl, 34, 10))];
                for i in 0..2 {
                    let ((lo, hi), n) = (limits[i], full[i]);
                    if wrap[i] == 2 && hi < n && lo <= hi && (lo != 0 || hi + 1 < n) && (lo | (hi - lo + 1)) & align == 0 { at[i] = lo; size[i] = hi - lo + 1; u.tex[i + 2] = -(lo as f32) / size[i] as f32; wrap[i] = 1; }
                    else if wrap[i] == 3 && lo & (lo + 1) == 0 && hi & lo == 0 && hi + lo < n && (hi | (lo + 1)) & align == 0 { at[i] = hi; size[i] = lo + 1; wrap[i] = 0; } else { continue; }
                    if size[i] != n { u.tex[i] = n as f32 / size[i] as f32; all = false; }
                }
                if film { size = [640, if f(gs.r[0x52], 32, 12) == 512 { 512 } else { 448 }]; u.tex = [1.6, 1024.0 / size[1] as f32, 0.0, 0.0]; at = [0; 2]; all = false; }
                let sheet = matches!(psm, vram::T4 | vram::T4HL | vram::T4HH) && [w, h] == letters::SIZE; let fine = (lin && !film && !sheet && wrap[0] < 2 && wrap[1] < 2).then(|| wrap.map(|m| m == 0));
                let (view, mips) = self.texture(gs, t, t1, c, (!all).then_some(Part { x: at[0], y: at[1], w: size[0], h: size[1] }), fine); s.view = view; s.key = self.key;
                if film && size[1] == films::H as u32 && let Some(mut p) = self.films.take() { // the same picture, from the film made again
                    let (bp, bw) = (f(t, 0, 14), f(t, 14, 6)); let (frame, setup) = (self.sent + 1, self.setup()); let read = || { gs.settle(); films::print(|x, y| { let c = u32::from_le_bytes(gs.vram.mem[vram::address(psm, bp, bw, x, y) as usize * 4..][..4].try_into().unwrap()); ((c & 255) * 299 + (c >> 8 & 255) * 587 + (c >> 16 & 255) * 114) / 1000 }) };
                    if let Some(v) = p.show(view, read, frame, setup) { s.view = v; } self.films = Some(p);
                }
                for i in 0..2 { let ((lo, hi), n) = (limits[i], full[i] as f32); if wrap[i] == 2 { flags |= REGION[i]; u.region[i] = (lo as f32 + 0.5) / n; u.region[i + 2] = (hi as f32 + 0.5) / n; } else if wrap[i] == 3 { flags |= REPEAT[i]; u.region[i] = hi as f32 / n; u.region[i + 2] = (hi + lo + 1) as f32 / n; } }
                let finer = self.low.now && !self.low.hud && mips > 1; s.sampler = self.finer([lin, min, mm == 3 || mm == 5 || mips > 1], wrap.map(|m| m == 1 || m == 2), mips, finer);
                if film { flags |= FILM; self.film = 6; } else if csx > 1.0 && lin && !(enlarged && csx == LAYERS) { flags |= CRISP; }
                let map = (psm == vram::T8 && w * h <= 128 * 128 && ((w >= 64 && h >= 64) || (w, h) == (64, 16))) || (psm == vram::CT16 && (w, h) == (16, 16));
                s.letters = sheet && all && self.signs.is_some() && self.letters.is_some();
                if flags & CRISP != 0 && (sheet || map) && all && levels(t, t1) == 1 && let Some(mut l) = self.letters.take() {
                    let setup = self.setup(); let csa = f(t, 56, 5) * 16; let (bp, bw) = (f(t, 0, 14), f(t, 14, 6)); let file = l.file(self.key);
                    let order = || -> Option<letters::Order> {
                        gs.settle(); let at = |i: u32| gs.vram.read(psm, bp, bw, i % w, i / w) as usize; let (wide, high) = (w as usize, h as usize);
                        if map { let of = |v: usize| if psm == vram::T8 { gs.clut[v & 255] } else { let v = v as u32; (v & 31) << 3 | (v & 0x3e0) << 6 | (v & 0x7c00) << 9 | f(gs.r[0x3b], if v & 0x8000 != 0 { 32 } else { 0 }, 8) << 24 }; let p: Vec<u32> = (0..w * h).map(|i| of(at(i))).collect(); let m = Map::read(wide, high, &p)?; return Some(([w, h].map(|n| n * map::FINE as u32), COLOR, Box::new(move |_| m.draw()))); }
                        let p: Vec<u32> = (0..16).map(|i| gs.clut[(csa + i) as usize & 255]).collect(); let s = Sheet::new(wide, high, &letters::opaque(&p, (0..w * h).map(|i| at(i) & 15))?); Some(([w, h].map(|n| n * fonts::FINE as u32), VK_FORMAT_R8G8_UNORM, Box::new(move |threads| Some(fonts::make(&s, &file, threads)))))
                    };
                    if let Some(v) = l.show(self.key, setup, order) { s.view = v; s.sampler = self.sampler([true; 3], [true; 2], if map { map::LEVELS } else { fonts::LEVELS } as u32); flags &= !CRISP; if sheet { flags |= LETTERS; } } self.letters = Some(l);
                }
            }
        }
        if p & 32 != 0 { flags |= FOG; for i in 0..3 { u.fog[i as usize] = f(fogc, i * 8, 8) as f32; } } if fba & 1 != 0 { flags |= FORCE_ALPHA; }
        let m = (b >> 32) as u32; let mut mask = 0; for i in 0..4 { let v = m >> (i * 8) & 255; if v != 255 { mask |= 1 << i; } if v != 0 && v != 255 { self.warn("part of a colour channel is masked", m as u64); } } if fpsm == 1 { mask &= 7; }
        // Shadow volumes: each triangle reads the picture's alpha and writes it back one higher (going in) or one lower (coming
        // out). The GPU's own blending does that count exactly, for every sample; then one rectangle darkens what is left counted.
        let blend = p >> 6 & 1 != 0; let same = s.looped && s.ox == s.dx && s.oy == 0 && f(t, 34, 1) != 0 && f(t, 35, 2) == 0 && (!blend || neutral(al));
        if same && (3..=5).contains(&kind) && mask == 8 && !zwrite && (f(e, 0, 1) == 0 || f(e, 1, 3) == 1) {
            s.source = None; s.looped = false; s.sampler = VkSampler(0); s.passes = 2; s.pass[0] = Pass { blend: COUNT_UP, mask: 8, zwrite: false, flags: ENTER | (flags & TURNED), strength: 1.0 }; s.pass[1] = Pass { blend: COUNT_DOWN, flags: LEAVE | (flags & TURNED), ..s.pass[0] }; self.s = s; return;
        }
        if same && kind == 6 && mask == 15 && !zwrite && zt == 1 && f(e, 0, 1) != 0 && f(e, 1, 3) == 7 && f(e, 12, 2) == 0 { u.region[0] = self.set.shadows * csx; u.region[1] = self.set.shadows * csy; u.region[2] = if self.set.light { 7.0 } else { 16.0 }; s.passes = 1; s.pass[0] = Pass { blend: 0, mask: 15, zwrite: false, flags: SHADE, strength: 1.0 }; self.s = s; return; }
        self.s = s; self.blending(gs, mask, al, e, blend, zwrite && dep.is_some(), flags);
    }
    /// Brings the state up to date with the registers before a primitive that covers `area`.
    #[inline] fn update(&mut self, gs: &mut Gs, kind: u32, area: &Area) {
        if !gs.dirty && self.s.color.is_none_or(|c| self.targets[c].h as i32 >= self.s.sc[3].min(area.y1)) { return; }
        let old = self.s; self.prepare(gs, kind, area); gs.dirty = false; if !self.batch.is_empty() && old != self.s { let now = std::mem::replace(&mut self.s, old); self.flush(); self.s = now; } // the pending triangles belong to the former state
    }
    /// Puts a run of triangles aside, to be drawn at full size over the scene.
    fn later(&mut self, mut s: State) {
        let t = self.low.aside; let samples = t.canvas().samples; (s.push.place[0], s.push.place[1]) = (2.0 / t.w() as f32, 2.0 * t.sy / t.image.h as f32); s.push.place[2] = -1.0 + s.dx as f32 * s.push.place[0]; let mut pipes = [VkPipeline(0); 4]; for (q, p) in s.pass[..s.passes].iter().zip(&mut pipes).filter(|(q, _)| q.mask != 0 || q.zwrite) { *p = self.pipeline(q.blend, q.mask, true, samples, solid(q.flags)); }
        let (from, to) = (std::mem::take(&mut self.from), std::mem::take(&mut self.to)); if self.origin.len() == self.batch.len() { let r = &mut self.record; r.runs.push(Drawn { state: s, pipes, depth: None, first: r.order.len() as u32, n: self.origin.len() as u32, from, to, late: true, shift: None }); r.order.append(&mut self.origin); } self.origin.clear(); self.batch.clear();
    }
    fn flush(&mut self) {
        if self.batch.is_empty() { self.from = Area::default(); self.to = Area::default(); if !self.held.is_empty() { self.release(); } return; }
        if !self.halving() { if !self.held.is_empty() { self.release(); } self.follow(); self.run_now(); }
    }
    /// Is this the next of the halvings of `Held`? It is put aside, and the last one draws the 2x2 points directly, each the mean of its quarter.
    fn halving(&mut self) -> bool {
        let s = &self.s; let q = &s.pass[0]; if self.batch.len() != 6 || q.flags & (REPEAT[0] | REPEAT[1] | REGION[0] | REGION[1]) != 0 || s.passes != 1 || (q.mask, q.blend, q.zwrite) != (8, 0, false) || s.source.is_none() || s.dx != 0 { return false; } let t = &self.targets[s.color.unwrap()]; if t.canvas().samples != 1 || (t.sx, t.sy) != (1.0, 1.0) { return false; }
        let is = |n: i32| (self.to.x0, self.to.y0, self.to.x1, self.to.y1) == (0, 0, n, n) && [0, 5].map(|i| (self.batch[i].x, self.batch[i].y)) == [(0.0, 0.0), (n as f32, n as f32)];
        let next = if !s.looped { q.flags & BOX_FILTER != 0 && is(32) } else if let Some(h) = self.held.first() {
            let n = 32 >> self.held.len(); let own = |v: &Vtx, k: f32| (v.s * s.push.tex[0] * t.image.w as f32 - k).abs() < 1e-3 && (v.t * s.push.tex[1] * t.image.h as f32 - k).abs() < 1e-3; h.s.color == s.color && q.flags == h.s.pass[0].flags & !BOX_FILTER && is(n) && own(&self.batch[0], 1.0) && own(&self.batch[5], 1.0 + n as f32 * 2.0)
        } else { false }; if !next { return false; }
        if !self.s.looped && !self.held.is_empty() { let (s, batch, origin, from, to) = (self.s, std::mem::take(&mut self.batch), std::mem::take(&mut self.origin), self.from, self.to); self.release(); (self.s, self.batch, self.origin, self.from, self.to) = (s, batch, origin, from, to); }
        let known = self.origin.len().min(6); let mut h = Held { s: self.s, batch: [Vtx::default(); 6], origin: [0; 6], known, from: std::mem::take(&mut self.from), to: std::mem::take(&mut self.to) }; h.batch.copy_from_slice(&self.batch); h.origin[..known].copy_from_slice(&self.origin[..known]); self.batch.clear(); self.origin.clear(); self.held.push(h);
        if self.held.len() == 5 { let kept = self.s; let mut h = self.held.swap_remove(0); self.held.clear(); h.s.pass[0].flags = h.s.pass[0].flags & !BOX_FILTER | WHOLE; h.s.push.place[0] /= 16.0; h.s.push.place[1] /= 16.0; h.to = Area { x0: 0, y0: 0, x1: 2, y1: 2 }; self.take_up(h); self.s = kept; }
        true
    }
    fn take_up(&mut self, h: Held) { self.s = h.s; self.batch.clear(); self.batch.extend_from_slice(&h.batch); self.origin.clear(); self.origin.extend_from_slice(&h.origin[..h.known]); self.from = h.from; self.to = h.to; self.run_now(); }
    /// Is what is drawn now to be kept, when only what moves by itself is?
    fn worth(&self) -> bool { let s = &self.s; s.color.is_some() && s.color == self.ahead.shown || self.low.hud || s.color.is_some_and(|c| self.targets[c].bw >= 8) && s.depth.is_some() && s.source.is_none() && s.pass[..s.passes].iter().any(|p| p.zwrite) && self.habits.worth(s.view.0) }
    /// Something else came: what was put aside is drawn as the game asked.
    fn release(&mut self) {
        let (s, batch, origin, from, to) = (self.s, std::mem::take(&mut self.batch), std::mem::take(&mut self.origin), self.from, self.to); for h in std::mem::take(&mut self.held) { self.take_up(h); }
        self.origin.clear(); (self.s, self.batch, self.origin, self.from, self.to) = (s, batch, origin, from, to);
    }
    fn follow(&mut self) {
        let (Some(c), a) = (self.s.color, &mut self.ahead) else { return };
        if Some(c) == a.shown { match self.s.source { Some(from) if from != c && !a.drawn && !self.s.looped && !a.touched.contains(&from) && a.scene.is_none_or(|s| s == from) => { a.scene = Some(from); if a.copies.len() < 64 { a.copies.push((self.s, self.batch.clone(), self.from, self.to)); } else { a.odd = true; } } _ => a.odd = true } }
        else if a.scene.is_none() { if !a.touched.contains(&c) { a.touched.push(c); } } else if a.scene == Some(c) { a.drawn = true; }
    }
    /// The latest scene, as the game will show it at the next picture. Then everything is as before.
    fn latest(&mut self, i: usize) -> VkImageView {
        let t = self.targets[i]; let same = |a: &Image, b: &Image| (a.w, a.h, a.samples) == (b.w, b.h, b.samples); let mut own = self.ahead.own; for (o, from) in own.iter_mut().zip([t.image, t.many]) { if !same(o, &from) { self.bury(*o); *o = if from.there() { make(&self.vk, false, from.w, from.h, from.samples, self.setup()) } else { Image::default() }; } } self.ahead.own = own;
        let before = (self.s, self.recording); self.recording = false; (self.targets[i].image, self.targets[i].many) = (own[0], own[1]); self.targets[i].fresh = Area::default(); for (s, batch, from, to) in std::mem::take(&mut self.ahead.copies) { (self.s, self.batch, self.from, self.to) = (s, batch, from, to); self.run_now(); } self.end(); self.resolve(i, Area::default());
        let v = self.targets[i].image.view; let now = &mut self.targets[i]; (now.image, now.many, now.fresh) = (t.image, t.many, t.fresh); (self.s, self.recording) = before; v
    }
    fn run_now(&mut self) {
        if self.pick.is_some() { self.inspect(); } if self.set.light { self.look(); } let mut shift = None; if self.s.color.is_some() && self.s.color == self.low.scene { let s = self.s; let (late, moved) = self.sort(&s); if late && (!self.sparing || self.origin.len() == self.batch.len()) { return self.later(s); } shift = moved.then_some(self.low.shift); }
        let vk = self.vk.clone(); let bytes = (self.batch.len() * size_of::<Vtx>()) as u64; let g = &self.frames[self.at]; if g.v_at + bytes > g.vertices.size || g.s_at > g.staging.size - (8 << 20) { for (r, full) in self.rooms.iter_mut().zip([g.v_at + bytes > g.vertices.size, g.s_at > g.staging.size - (8 << 20)]) { if full { *r = (*r * 2).min(96 << 20); } } self.submit(None, false); if bytes > self.frames[0].vertices.size { stop!("too many triangles in one run"); } }
        let mut s = self.s; if let (Some(j), Some(i)) = (shift, s.color) { let t = &self.targets[i].image; s.push.place[2] += j[0] * 2.0 / t.w as f32; s.push.place[3] += j[1] * 2.0 / t.h as f32; } let kept = s; let Some(color) = s.color else { stop!("triangles without a picture") }; let mut view = s.view; let mut read = None; let c = self.cmd(); let area = std::mem::take(&mut self.from);
        if let Some(i) = s.source {
            let folds = s.pass[..s.passes].iter().any(|p| p.flags & (REPEAT[0] | REPEAT[1] | REGION[0] | REGION[1]) != 0); self.resolve(i, if folds { Area::default() } else { area }); let t = &self.targets[i]; view = t.image.view; read = Some(t.image);
            if s.looped && !t.many.there() { // a picture that reads itself: work on a copy of the part it reads (with several samples, what was just resolved is one)
                self.end(); let setup = self.setup(); ready(&vk, &mut self.targets[i], setup); let t = &self.targets[i]; let (image, copy) = (t.image, t.copy); view = copy.view; read = Some(copy);
                let (a, b) = t.around(&area); if b.x > a.x && b.y > a.y { vk.copy(c, &mut self.order, &image, &copy, a, b); self.copies += 1; }
            }
        }
        let g = &mut self.frames[self.at]; unsafe { std::ptr::copy_nonoverlapping(self.batch.as_ptr().cast::<u8>(), g.vertices.data.add(g.v_at as usize), bytes as usize); } let (buffer, at) = (g.vertices.buffer, g.v_at); g.v_at += (bytes + 63) & !63; self.begin(color, s.depth, read);
        let t = &self.targets[color]; let ci = *t.canvas(); let a = corner((s.sc[0] + s.dx) as f32 * t.sx + 0.5, s.sc[1] as f32 * t.sy + 0.5, &ci); let b = corner((s.sc[2] + s.dx) as f32 * t.sx + 0.5, s.sc[3] as f32 * t.sy + 0.5, &ci); vk.vkCmdSetScissor(c, 0, 1, &rect(a.x, a.y, (b.x - a.x).max(0) as u32, (b.y - a.y).max(0) as u32));
        vk.vkCmdBindVertexBuffers(c, 0, 1, &buffer, &at); vk.vkCmdSetDepthCompareOp(c, s.compare); let sampler = if s.sampler.0 != 0 { s.sampler } else { self.sampler([false; 3], [true; 2], 1) }; vk.give_texture(c, self.layout, sampler, if view.0 != 0 { view } else { self.black.view });
        let mut pipes = [VkPipeline(0); 4]; for (q, old) in s.pass[..s.passes].iter().zip(&mut pipes).filter(|(q, _)| q.mask != 0 || q.zwrite) {
            s.push.flags = q.flags; s.push.strength = q.strength; vk.vkCmdPushConstants(c, self.layout, BOTH, 0, size_of::<Push>() as u32, (&raw const s.push).cast()); let pipe = self.pipeline(q.blend, q.mask, self.on_depth.is_some(), ci.samples, solid(q.flags));
            *old = pipe; vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, pipe); vk.vkCmdSetDepthWriteEnable(c, q.zwrite as u32); vk.vkCmdDraw(c, self.batch.len() as u32, 1, 0, 0); self.draws += 1;
        }
        if self.sparing && self.recording || self.origin.len() == self.batch.len() { let r = &mut self.record; r.runs.push(Drawn { state: kept, pipes, depth: self.on_depth, first: r.order.len() as u32, n: self.origin.len() as u32, from: area, to: self.to, late: false, shift }); r.order.append(&mut self.origin); }
        let to = std::mem::take(&mut self.to); let t = &mut self.targets[color]; if t.many.there() { t.fresh.add(to.x0, to.y0, to.x1, to.y1); } self.batch.clear();
    }
    /// Is a texture seen close enough to be worth drawing larger? Its points against those of the picture, for a few of the triangles.
    fn look(&mut self) {
        let s = &self.s; let Some(c) = s.color.filter(|_| s.key != 0 && s.source.is_none()) else { return }; let t = &self.targets[c]; let k = self.set.w as f32 / 512.0 * self.set.h as f32 / 416.0; let Some(x) = self.textures.get_mut(&s.key) else { return }; if !x.wants || x.near || t.bw < 8 { return; }
        for v in self.batch.chunks_exact(3).step_by(self.batch.len() / 36 + 1) { let area = |f: &dyn Fn(&Vtx) -> [f32; 2]| { let [a, b, c] = [f(&v[0]), f(&v[1]), f(&v[2])]; ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() }; if v.iter().any(|v| v.q <= 0.0) { continue; } if area(&|v| [v.s / v.q * s.tw, v.t / v.q * s.th]) < area(&|v| [v.x, v.y]) * k * 1.6 { x.near = true; return; } }
    }
    /// Diagnosis (PS2RT_PICK=x,y,picture): every triangle over one point (console pixels) in one picture.
    fn inspect(&self) {
        let Some((px, py, at)) = self.pick else { return }; let s = &self.s; let Some(t) = s.color.map(|c| &self.targets[c]) else { return }; if self.frame != at || t.bw != 8 { return; }
        for v in self.batch.chunks_exact(3) {
            let d: [f32; 3] = std::array::from_fn(|k| { let (a, b) = (v[k], v[(k + 1) % 3]); (b.x - a.x) * (py - a.y) - (b.y - a.y) * (px - a.x) }); if !(d.iter().all(|v| *v >= 0.0) || d.iter().all(|v| *v <= 0.0)) { continue; } let p = &s.pass[0];
            eprintln!("[pick] fb={:03x} passes={} blend={:x} flags={:x} mask={:x} cmp={} edge={d:?}{}", t.page, s.passes, p.blend, p.flags, p.mask, s.compare, v.iter().map(|v| format!(" ({:.4},{:.4},{:.7} st={:.4},{:.4} q={:.4} c={:02x?} f={})", v.x, v.y, v.z, v.s / v.q, v.t / v.q, v.q, v.c, v.fog)).collect::<String>());
        }
    }
    // ---- the pictures in between
    fn forget(&mut self) { self.record = Record::default(); self.origin.clear(); if let Some(r) = &mut self.replay { r.forget(); } }
    /// Once the picture is on its way, another thread makes the one to show after it: halfway to the next, which the game has already drawn.
    /// With DLSS, the same thread also makes the scene the game has just drawn into the picture that will be shown next.
    fn halfway(&mut self, shown: Option<usize>, ahead: bool, tick: i64) {
        let calm = self.film == 0 && self.hide == 0; let between = self.set.between && calm && (self.shots || self.controls.fast() && crate::core::crew::room()); let low = calm && self.set.dlss > 0 && self.dlss.as_ref().is_some_and(|d| d.hold().works()); let wanted = between || low; let sparing = self.set.light && low && !between; self.habits.next();
        if (wanted, sparing) != (self.recording, self.sparing) { (self.recording, self.sparing) = (wanted, sparing); self.drop_low(); self.forget(); return; } if !low { self.drop_low(); }
        if !wanted || self.record.runs.is_empty() { self.drop_low(); if wanted { let r = std::mem::take(&mut self.record); self.record = Record { order: r.order, runs: r.runs, ..Default::default() }; } return; }
        let scene = self.record.roles(shown).ok().map(|r| r.1); if self.low.now && scene != self.low.on { self.drop_low(); }
        if self.replay.is_none() {
            let (smooth, plain) = (self.sampler([true, true, false], [true; 2], 1), self.sampler([false; 3], [true; 2], 1)); let paint = [1, self.set.samples].map(|n| self.show_pipe(n)); let vk = self.vk.clone(); let motion = self.dlss.is_some().then(|| (shader!(vk, "gs_motion.vert"), shader!(vk, "gs_motion.frag"), self.full_vs, shader!(vk, "as_is.frag")));
            self.replay = Some(Replay::new(Tools { vk, feed: self.feed().clone(), layout: self.layout, paint: paint[0], smooth, plain, black: self.black.view, shots: self.shots, latest: self.ahead.latest, dlss: self.dlss.clone(), motion }));
        }
        let under = self.low.now.then(|| Under { scene: self.low.on.unwrap(), high: self.low.aside, from: self.low_size(), to: (self.set.w, self.set.h), shift: self.low.shift, step: self.low.step, mode: self.set.dlss, light: self.sparing, paint: self.show_pipe(self.low.aside.canvas().samples) });
        let l = &mut self.low; let fine = scene.is_some() && scene == l.scene && l.solid && !l.odd && (!self.record.unsteady || l.changed); l.before = if fine { l.before + 1 } else { 0 }; l.scene = scene; let on = scene.filter(|_| low && l.before >= CALM); l.changed = on != l.on;
        self.given += 1; let r = self.replay.as_mut().unwrap(); r.wait(); let spare = std::mem::take(&mut r.spare); self.habits.learn(&spare.told); let record = std::mem::replace(&mut self.record, spare); self.record.told.clear(); r.draw(Job { record, eyes: self.eyes.clone(), targets: self.targets.clone(), shown, area: self.area, size: (self.set.w, self.set.h), shape: self.controls.shape(), after: self.given, busy: self.gpu_last, between: between && (ahead || self.shots), ahead: ahead && self.low.now, tick, under });
        if std::mem::take(&mut self.low.now) { let i = self.low.on.unwrap(); self.swap(i); self.stale(i); } let l = &mut self.low; l.on = on; (l.hud, l.over, l.solid, l.odd) = (false, None, false, false);
        if self.own && self.low.on.is_some() { let ms = self.gpu_last + self.replay.as_ref().map_or(0.0, |r| r.gpu); if self.reach.see(ms * self.slower, self.set.h) { self.low.changed = true; } }
    }
    // ---- the picture on the screen
    fn show(&mut self, to: VkImageView) {
        let (area, clear) = fitted(self.set.w, self.set.h, self.controls.shape()); self.paint(self.shown_view, self.area, to, 1, area, clear);
    }
}
/// No point is ever refused.
/// A blending equation, (A - B) x C + D, that gives the source's own colour: the first two alike, and the last the source.
pub(super) fn neutral(alpha: u64) -> bool { alpha & 3 == alpha >> 2 & 3 && alpha >> 6 & 3 == 0 }
fn solid(flags: i32) -> bool { flags >> 16 & 7 == 1 && flags & (KEEP_FAILED | ENTER | LEAVE | SHADE) == 0 }
#[inline] pub(super) fn vtx(x: i32, y: i32, rest: u32) -> (f32, f32) { (x as f32 * 0.0625 + (rest & 0xffff) as f32 * REST, y as f32 * 0.0625 + (rest >> 16) as f32 * REST) }
impl Renderer {
    /// A piece of one of the buttons the game names? What the player holds is drawn there instead (see `signs`). True: nothing more to draw.
    fn sign(&mut self, gs: &mut Gs, v: &[Vtx]) -> bool {
        let bounds = |f: fn(&Vtx) -> [f32; 2]| v.iter().map(f).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[0]), a[3].max(p[1])]); let on = bounds(|v| [v.s / v.q * letters::SIZE[0] as f32, v.t / v.q * letters::SIZE[1] as f32]); if on[2] - on[0] > 27.0 || on[3] - on[1] > 35.0 { return false; }
        let (x, y, tall, n) = match self.pieces.see(Piece { cell: ((on[0] + 1.0) as i32 / 24, (on[1] + 1.0) as i32 / 32), at: bounds(|v| [v.x, v.y]), color: v[0].c }) { Fate::Keep => return false, Fate::Drop => return true, Fate::Sign { sign, x, y, tall, room, color, flat } => (x, y, (tall, room, color, flat), sign) }; let (tall, room, ink, flat) = tall;
        let Some(all) = self.signs.clone() else { return true }; let old = self.s; let color = old.color.unwrap(); let t = &self.targets[color]; let (sx, sy) = (t.sx, t.sy); let second = all.split && (old.dx > 0 || x * 2.0 > t.w() as f32); let sign = all.of[second as usize][n];
        let Some(mut l) = self.letters.take() else { return true }; let mut h = std::hash::DefaultHasher::new(); std::hash::Hash::hash(&(sign, flat), &mut h); let view = l.show(std::hash::Hasher::finish(&h), self.setup(), || Some(([(signs::TALL as f32 * sign.wide()) as u32, signs::TALL as u32], COLOR, Box::new(move |_| Some(sign.draw(flat).1))))); self.letters = Some(l); let Some(view) = view else { return true };
        self.flush(); let mut s = old; s.view = view; s.sampler = self.sampler([true; 3], [true; 2], signs::levels() as u32); s.letters = false; for p in &mut s.pass[..s.passes] { p.flags &= !(LETTERS | CRISP); } self.s = s;
        let l = sign.lay(x, y, tall, room, sy / sx); let a = Vtx { x: l[0], y: l[1], s: 0.0, t: 0.0, q: 1.0, c: [ink[0], ink[1], ink[2], v[0].c[3]], ..v[0] }; let b = Vtx { x: l[2], y: l[3], s: 1.0, t: 1.0, ..a }; let q = [a, Vtx { x: b.x, s: 1.0, ..a }, Vtx { y: b.y, t: 1.0, ..a }, b]; let six = [0, 1, 2, 2, 1, 3]; // a wide key grows to the left: words follow on the right
        let mut area = Area { x0: a.x.floor() as i32, y0: a.y.floor() as i32, x1: b.x.ceil() as i32, y1: b.y.ceil() as i32 }; area.cut(&s.sc);
        if !area.empty() {
            if self.recording { let p = &mut self.record.list.points; let at = p.len() as u32; p.extend_from_slice(&q); self.origin.extend(six.map(|i| at + i)); if !self.sparing { self.record.note(gs, 6, at, 0); } }
            gs.serial += 1; self.targets[color].drawn = gs.serial; self.to.add(area.x0 + s.dx, area.y0, area.x1 + s.dx, area.y1); self.batch.extend(six.map(|i| q[i as usize])); self.flush();
        }
        self.s = old; true
    }
}
impl Sink for Renderer {
    fn draw(&mut self, gs: &mut Gs, kind: u32, v: &[Vertex; 3]) {
        let p = gs.r[0] as u32; let n = match kind { 6 | 1 | 2 => 2, 0 => 1, _ => 3 }; let mut area = Area::default(); let more = if kind < 3 { 16 } else { 0 }; for a in &v[..n] { area.add(a.x >> 4, a.y >> 4, (a.x + 15 + more) >> 4, (a.y + 15 + more) >> 4); }
        self.update(gs, kind, &area); let s = self.s;
        if s.turns { if area.x0 == 0 && area.y0 == 0 { let d = &mut self.targets[s.depth.unwrap()]; d.turned = !d.turned; if v[1].c[..3] != [255; 3] { self.warn("depth turned over in an unusual way", v[1].c[0] as u64); } } return; }
        let Some(color) = s.color else { return }; if s.compare == VK_COMPARE_OP_NEVER { return; } let laid = v[..n].iter().all(|v| v.z.min(0xffffff) as f32 * Z_SCALE >= FLAT); let keep = self.recording && (!self.sparing || laid || self.worth()); let near = keep && !self.sparing && self.targets[color].bw >= 8 && area.near(&s.sc); area.cut(&s.sc); let seen = !area.empty(); if !seen && !keep { return; }
        let (uv, smooth) = (p >> 8 & 1 != 0, p & 8 != 0); let last = &v[n - 1]; let mut src = Area::default(); let mut o = [Vtx::default(); 6]; let mut count = 6;
        let put = |a: &Vertex| { let (x, y) = vtx(a.x, a.y, if kind != 6 { a.rest } else { 0 }); let (s, t, q) = if uv { (a.u as f32 / 16.0 / s.tw, a.v as f32 / 16.0 / s.th, 1.0) } else { (a.s, a.t, a.q) }; Vtx { x, y, z: a.z.min(0xffffff) as f32 * Z_SCALE, s, t, q, c: if smooth { a.c } else { last.c }, fog: a.fog as f32 } };
        if kind == 6 {
            if v[0].x == v[1].x || v[0].y == v[1].y { return; } let (mut a, mut b) = (put(&v[0]), put(&v[1])); a.c = b.c; for e in [&mut a.x, &mut a.y, &mut b.x, &mut b.y] { *e = e.ceil(); } if a.x == b.x || a.y == b.y { return; } // the console fills whole pixels; the game's 2D pieces count on it to join
            a.z = b.z; a.fog = b.fog; if !uv { let q = if b.q == 0.0 { 1.0 } else { b.q }; for e in [&mut a.s, &mut a.t, &mut b.s, &mut b.t] { *e /= q; } a.q = 1.0; b.q = 1.0; } let c = Vtx { x: b.x, s: b.s, ..a }; let d = Vtx { x: a.x, s: a.s, ..b }; o = [a, c, d, d, c, b];
            if s.source.is_some() { let e = (s.pass[0].flags & POINT == 0) as i32; src.add((a.s.min(b.s) * s.tw).floor() as i32 + s.ox - e, (a.t.min(b.t) * s.th).floor() as i32 + s.oy - e, (a.s.max(b.s) * s.tw).ceil() as i32 + s.ox + e, (a.t.max(b.t) * s.th).ceil() as i32 + s.oy + e); } 
            if s.looped && seen && !self.batch.is_empty() && s.pass[0].flags & SHADE == 0 { // does it read what this very run has just drawn? Filtering also reads the neighbours, unless each column, or row, reads itself. The darkening of shadows only reads what it leaves as it was
                let own = |p: f32, q: f32, o: i32, d: i32| (p + o as f32 - q - d as f32 - 0.5).abs() < 1e-3; let mut near = src; if own(a.s * s.tw, a.x, s.ox, s.dx) && own(b.s * s.tw, b.x, s.ox, s.dx) { (near.x0, near.x1) = (area.x0 + s.dx, area.x1 + s.dx); } if own(a.t * s.th, a.y, s.oy, 0) && own(b.t * s.th, b.y, s.oy, 0) { (near.y0, near.y1) = (area.y0, area.y1); } if near.meets(&self.to) { self.flush(); }
            }
        } else if n == 3 { for (o, v) in o.iter_mut().zip(v) { *o = put(v); } count = 3; if let Some(i) = s.source { let t = &self.targets[i]; src.add(0, 0, t.w() as i32, t.h as i32); } }
        else { // points and lines become rectangles one console pixel wide
            let (mut a, mut b) = (put(&v[0]), put(last)); if n == 1 { b.x += 1.0; a.y += 0.5; b.y += 0.5; } let (ex, ey) = if (b.x - a.x).abs() >= (b.y - a.y).abs() { (0.0, 0.5) } else { (0.5, 0.0) }; let at = |v: Vtx, k: f32| Vtx { x: v.x + ex * k, y: v.y + ey * k, ..v };
            o = [at(a, -1.0), at(a, 1.0), at(b, 1.0), at(a, -1.0), at(b, -1.0), at(b, 1.0)]; if let Some(i) = s.source { let t = &self.targets[i]; src.add(0, 0, t.w() as i32, t.h as i32); }
        }
        if s.letters { if self.sign(gs, &o[..count]) { return; } }
        if keep {
            let l = &mut self.record.list; let at = l.points.len() as u32; let four = kind == 6; if four { l.points.extend_from_slice(&[o[0], o[1], o[2], o[5]]); } else { l.points.extend_from_slice(&o[..count]); }
            if seen || near { if four { self.origin.extend([0, 1, 2, 2, 1, 3].map(|i| at + i)); } else { self.origin.extend(at..at + count as u32); } } if !self.sparing || !laid { self.record.note(gs, kind, at, s.view.0); } if !seen && !near { return; }
        }
        if seen { if self.to.empty() { gs.serial += 1; self.targets[color].drawn = gs.serial; } if s.source.is_some() { self.from.add(src.x0, src.y0, src.x1, src.y1); } self.to.add(area.x0 + s.dx, area.y0, area.x1 + s.dx, area.y1); } self.batch.extend_from_slice(&o[..count]);
    }
    /// The same as `draw`, for whole runs of Gouraud triangles with perspective texture coordinates.
    fn run(&mut self, gs: &mut Gs, p: &[u8]) {
        #[derive(Clone, Copy, Default)]
        struct V { d: Vtx, x: i32, y: i32, x1: i32, y1: i32, rest: u32, i: u32 }
        let kind = gs.r[0] as u32 & 7; let mut n = gs.n; let off = gs.r[0x18 + gs.context()]; let (ox, oy) = (f(off, 0, 16) as i32, f(off, 32, 16) as i32); let exact = gs.exact; let mut q = [V::default(); 3]; let mut keep = self.recording; if keep && self.sparing { if gs.dirty { self.update(gs, kind, &Area { x0: 0, y0: 0, x1: 1, y1: 1 }); } keep = self.worth() || p.len() >= 48 && (u32::from_le_bytes(p[40..44].try_into().unwrap()) >> 4 & 0xffffff) as f32 * Z_SCALE >= FLAT; } let spare = self.sparing; let first = self.record.list.points.len() as u32;
        for (o, a) in q.iter_mut().zip(&gs.q[..n]) { let (x, y) = vtx(a.x, a.y, a.rest); *o = V { d: Vtx { x, y, z: a.z.min(0xffffff) as f32 * Z_SCALE, s: a.s, t: a.t, q: a.q, c: a.c, fog: a.fog as f32 }, x: a.x, y: a.y, x1: (a.x + 15) >> 4, y1: (a.y + 15) >> 4, rest: a.rest, i: 0 }; if keep { let l = &mut self.record.list.points; o.i = l.len() as u32; l.push(o.d); } }
        let words = |p: &[u8]| -> [u32; 12] { unsafe { p.as_ptr().cast::<[u32; 12]>().read_unaligned() } }; let mut last = [0; 12]; self.batch.reserve(p.len() / 16);
        for g in p.chunks_exact(48) {
            let w = words(g); last = w; let x = (w[8] & 0xffff) as i32 - ox; let y = (w[9] & 0xffff) as i32 - oy; let rest = if exact { w[8] >> 16 | (w[9] & 0xffff0000) } else { 0 }; let (fx, fy) = vtx(x, y, rest);
            q[n] = V { d: Vtx { x: fx, y: fy, z: (w[10] >> 4 & 0xffffff) as f32 * Z_SCALE, s: f32::from_bits(w[0]), t: f32::from_bits(w[1]), q: f32::from_bits(w[2]), c: [w[4] as u8, w[5] as u8, w[6] as u8, w[7] as u8], fog: (w[11] >> 4 & 0xff) as f32 }, x, y, x1: (x + 15) >> 4, y1: (y + 15) >> 4, rest, i: 0 }; if keep { let l = &mut self.record.list.points; q[n].i = l.len() as u32; l.push(q[n].d); } n += 1; if n < 3 { continue; }
            if w[11] >> 15 & 1 == 0 {
                let mut area = Area { x0: q[0].x.min(q[1].x).min(q[2].x) >> 4, y0: q[0].y.min(q[1].y).min(q[2].y) >> 4, x1: q[0].x1.max(q[1].x1).max(q[2].x1), y1: q[0].y1.max(q[1].y1).max(q[2].y1) }; self.update(gs, kind, &area); let s = &self.s;
                if let (Some(color), true) = (s.color, s.compare != VK_COMPARE_OP_NEVER) {
                    let near = keep && !spare && self.targets[color].bw >= 8 && area.near(&s.sc); area.cut(&s.sc); if keep && (near || !area.empty()) { self.origin.extend([q[0].i, q[1].i, q[2].i]); if area.empty() { self.batch.extend_from_slice(&[q[0].d, q[1].d, q[2].d]); } }
                    if !area.empty() {
                        if self.to.empty() { gs.serial += 1; self.targets[color].drawn = gs.serial; } if let Some(i) = s.source { let t = &self.targets[i]; self.from.add(0, 0, t.w() as i32, t.h as i32); }
                        self.to.add(area.x0 + s.dx, area.y0, area.x1 + s.dx, area.y1); self.batch.extend_from_slice(&[q[0].d, q[1].d, q[2].d]);
                    }
                }
            }
            match kind { 4 => { q[0] = q[1]; q[1] = q[2]; n = 2; } 5 => { q[1] = q[2]; n = 2; } _ => n = 0 }
        }
        if p.len() < 48 { return; } if keep { self.record.note(gs, kind, first, self.s.view.0); }
        // registers and pending vertices as if everything had been written one by one
        let uv = gs.r[3]; for (a, v) in gs.q[..n].iter_mut().zip(&q) { *a = Vertex { x: v.x, y: v.y, z: (v.d.z * 16777216.0) as u32, c: v.d.c, s: v.d.s, t: v.d.t, q: v.d.q, fog: v.d.fog as u8, rest: v.rest, u: f(uv, 0, 14) as i32, v: f(uv, 16, 14) as i32 }; }
        let w = last; let (z, fog) = (w[10] >> 4 & 0xffffff, w[11] >> 4 & 0xff); gs.n = n; gs.r[2] = w[0] as u64 | (w[1] as u64) << 32; gs.r[1] = ((w[4] & 0xff) | (w[5] & 0xff) << 8 | (w[6] & 0xff) << 16 | (w[7] & 0xff) << 24) as u64 | (w[2] as u64) << 32;
        gs.pos = ((w[8] & 0xffff) | (w[9] & 0xffff) << 16) as u64 | (z as u64) << 32 | (fog as u64) << 56; gs.z = z; gs.fog = fog as u8; gs.r[if w[11] >> 15 & 1 != 0 { 0x0c } else { 4 }] = gs.pos;
    }
    fn holds(&mut self, gs: &Gs, t: u64) -> bool { let (w, h) = extent(t); self.covering(gs, f(t, 0, 14), f(t, 14, 6), w, h).is_some() }
    fn vsync(&mut self, gs: &mut Gs, pmode: u64, fb: [u64; 2], disp: [u64; 2]) {
        self.flush(); self.end(); let now = self.controls.signs(); if self.signs != now { self.signs = now; gs.dirty = true; } self.pieces.turn(); self.eyes.insert(0, gs.eyes); self.eyes.truncate(4); let mut shown = None; self.frame += 1; if let Some(f) = &mut self.films { f.tick(); } for t in &mut self.targets { t.turned = false; }
        let v = self.controls.version(); if v != self.version { self.version = v; let set = self.controls.video().drawn(); if (set.w, set.h, set.samples, set.anisotropy) != (self.set.w, self.set.h, self.set.samples, self.set.anisotropy) || set.dlss != self.set.dlss || set.light != self.set.light || layered(&set) != layered(&self.set) { self.resize(gs, set); } else { self.set = VideoSettings { samples: self.set.samples, ..set }; gs.dirty = true; } }
        self.shown_view = self.black.view; self.area = [0.0, 0.0, 1.0, 1.0];
        if pmode & 3 != 0 {
            let c = (pmode & 1 == 0) as usize; let (b, d) = (fb[c], disp[c]); let (page, bw) = (f(b, 0, 9), f(b, 9, 6)); let (w, h) = ((f(d, 32, 12) + 1) / (f(d, 23, 4) + 1), (f(d, 44, 11) + 1) / (f(d, 27, 2) + 1)); let (left, top) = (f(b, 32, 11), f(b, 43, 11));
            if let Some((i, x, y)) = self.covering(gs, page * 32, bw, w, h) { self.resolve(i, Area::default()); shown = Some(i); let t = &self.targets[i]; self.shown_view = t.image.view; let (tw, th) = (t.w() as f32, t.image.h as f32 / t.sy); self.area = [(left as i32 + x) as f32 / tw, (top as i32 + y) as f32 / th, (w as f32 / tw).min(1.0), (h as f32 / th).min(1.0)]; }
            else if gs.page_up[page as usize] != 0 { // a picture the game uploaded straight to the screen
                let t = (page * 32) as u64 | (bw as u64) << 14 | (f(b, 15, 5) as u64) << 20 | 10 << 26 | 9 << 30 | 1 << 34; self.shown_view = self.texture(gs, t, 0, 0, None, None).0; self.area = [left as f32 / 1024.0, top as f32 / 512.0, w as f32 / 1024.0, h as f32 / 512.0];
            }
        }
        let setup = self.setup(); let (w, h) = (self.set.w, self.set.h); self.film = self.film.saturating_sub(1); let a = &mut self.ahead; let ahead = !a.off && self.film == 0 && self.hide == 0 && !a.odd && a.drawn && a.shown.is_some() && a.shown == shown && !a.copies.is_empty(); let nothing = a.on && a.shown == shown && !a.odd && a.copies.is_empty(); a.view = VkImageView(0); let game = self.shown_view; a.on = ahead || nothing; // nothing new: what is on the screen is already later than what the game shows
        let apart = ahead && self.low.now && self.low.on == self.ahead.scene; if ahead && !apart { let v = self.latest(shown.unwrap()); self.ahead.view = v; self.shown_view = v; }
        let to = if self.hide > 0 { self.hide -= 1; None } else if apart || nothing { None } else { self.feed().take(w, h, setup) }; let to = to.map(|mut t| { t.film = self.film > 0; t.tick = gs.tick; t }); if let Some(t) = &to { self.show(t.scene.view); } self.shown_view = game; self.submit(to, true); self.halfway(shown, ahead, gs.tick); let a = &mut self.ahead; a.copies.clear(); a.touched.clear(); (a.shown, a.scene, a.drawn, a.odd) = (shown, None, false, false); self.settle_finer(gs);
        if self.frame % 32 == 0 { // textures not used for long leave
            // Those seen last go last, and only as many as it takes: what leaves too early comes back at once, over and over. If all of them are needed, none is drawn larger until there is room again.
            let (now, budget) = (self.frame, if self.set.light { [160, 224, 320][self.room as usize] << 20 } else if self.room > 1 { 1500 << 20 } else { 700 << 20 }); let mut most = if self.vk.short() { 60 } else { 1800 };
            if self.texture_bytes > budget { let mut old: Vec<(u64, u64)> = self.textures.values().map(|x| (now - x.used, x.image.size)).filter(|x| x.0 >= 60).collect(); old.sort_unstable_by_key(|x| !x.0); let mut left = self.texture_bytes; for (age, size) in old { if left <= budget / 8 * 7 { break; } left = left.saturating_sub(size); most = most.min(age - 1); } self.tight = left > budget; } else if self.texture_bytes < budget / 4 * 3 { self.tight = false; }
            let dead = &mut self.frames[self.at].dead; let mut freed = 0; self.textures.retain(|_, x| if now - x.used > if x.brief { 8 } else { most } { freed += x.image.size; dead.push(x.image); false } else { true }); if freed > 0 { self.texture_bytes -= freed; gs.dirty = true; gs.uploads += 1; }
        }
    }
    fn capture(&mut self, gs: &mut Gs, between: bool) -> (Vec<u32>, u32, u32) {
        if between { if let Some(r) = &mut self.replay { r.wait(); } let Some(v) = Some(self.ahead.view).filter(|v| self.ahead.latest && v.0 != 0).or(self.replay.as_ref().and_then(|r| r.view)) else { return (vec![], 0, 0) }; let real = std::mem::replace(&mut self.shown_view, v); let r = self.capture(gs, false); self.shown_view = real; return r; }
        let (mut w, mut h) = (self.set.w, self.set.h); if let Some((a, b)) = env("PS2RT_SHOT_SIZE").as_deref().and_then(|v| v.split_once('x')) { if let (Ok(a), Ok(b)) = (a.parse(), b.parse()) { (w, h) = (a, b); } } let vk = self.vk.clone();
        self.flush(); self.end(); let mut scene = vk.image(self.set.w, self.set.h, vk.fine, COLOR_USE, 1, 1, self.setup()); let light = shot_light(); let kind = if light.is_some() { VK_FORMAT_A2B10G10R10_UNORM_PACK32 } else { COLOR }; let mut i = vk.image(w, h, kind, COLOR_USE | VK_IMAGE_USAGE_TRANSFER_SRC_BIT, 1, 1, self.setup()); let mut b = vk.buffer(w as u64 * h as u64 * 4, VK_BUFFER_USAGE_TRANSFER_DST_BIT, true);
        self.show(scene.view); let c = self.cmd(); let (mut t, mut dead) = (Steps::default(), vec![]); self.display.as_mut().unwrap().finish(c, &scene, self.film > 0, &mut t, &mut dead, i.view, kind, rect(0, 0, w, h), light);
        let r = VkBufferImageCopy { imageSubresource: part_of(VK_IMAGE_ASPECT_COLOR_BIT), imageExtent: VkExtent3D { width: w, height: h, depth: 1 }, ..Default::default() }; vk.vkCmdCopyImageToBuffer(c, i.image, VK_IMAGE_LAYOUT_GENERAL, b.buffer, 1, &r); vk.barrier(c); self.submit(None, false); vk.idle(vk.queue);
        let px = unsafe { std::slice::from_raw_parts(b.data.cast::<u32>(), (w * h) as usize) }.to_vec(); vk.destroy_buffer(&mut b); vk.destroy(&mut i); vk.destroy(&mut scene); self.display.as_ref().unwrap().release(&mut t); (px, w, h)
    }
    fn report(&self) {
        eprintln!("[video] frames={} draws={} passes={} textures decoded={} kept={} ({:.0} MB) copies={} targets={} pipelines={}", self.frame, self.draws, self.passes_n, self.decodes, self.textures.len(), self.texture_bytes as f64 / 1e6, self.copies, self.targets.len(), self.pipelines.len());
        eprintln!("[video] graphics processor: {:.2} ms per picture, worst {:.2}", self.gpu_time / self.gpu_frames.max(1) as f64, self.gpu_most); self.finer.report(); if let Some(f) = &self.films { f.report(); } if self.own && self.reach.changes > 0 { eprintln!("[video] the scene is drawn {} times smaller, {} changes", self.times(), self.reach.changes); } if let Some(d) = &self.display { d.report(); }
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        if let Some(t) = self.maker.take() { let _ = t.join(); } self.replay = None; if let Some(d) = self.dlss.take() { self.vk.idle(self.vk.queue); d.hold().close(&self.vk); } let mut own = self.ahead.own; for i in &mut own { self.vk.idle(self.vk.queue); self.vk.destroy(i); } let low = &mut self.low.aside; for i in [&mut low.image, &mut low.many, &mut low.copy] { self.vk.destroy(i); } self.display = None; self.films = None; let vk = self.vk.clone(); let d = vk.device; vk.all_idle(); self.letters = None; for t in &mut self.targets { for i in [&mut t.image, &mut t.many, &mut t.copy] { vk.destroy(i); } } for t in self.textures.values_mut() { vk.destroy(&mut t.image); } for a in &mut self.arriving { vk.destroy(&mut a.2); } vk.destroy(&mut self.black);
        for f in &mut self.frames { for mut i in f.dead.drain(..).chain(self.later.iter_mut().flat_map(|l| l.drain(..))) { vk.destroy(&mut i); } vk.destroy_buffer(&mut f.vertices); vk.destroy_buffer(&mut f.staging); vk.vkDestroyFence(d, f.fence, null()); vk.vkDestroyCommandPool(d, f.pool, null()); }
        for p in self.pipelines.values().chain(self.show_pipes.values()).chain(self.early.hold().values()) { vk.vkDestroyPipeline(d, *p, null()); } for s in self.samplers.values().chain(self.worn.iter().map(|w| &w.1)) { vk.vkDestroySampler(d, *s, null()); } for m in [self.vs, self.fs, self.solid_fs, self.full_vs, self.show_fs] { vk.vkDestroyShaderModule(d, m, null()); }
        vk.vkDestroyQueryPool(d, self.times, null()); vk.vkDestroyPipelineLayout(d, self.layout, null()); vk.vkDestroyDescriptorSetLayout(d, self.set_layout, null());
    }
}
