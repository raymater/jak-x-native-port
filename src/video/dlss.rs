//! NVIDIA's DLSS, by the part of its driver that runs its image networks (NGX). The network itself is a library NVIDIA gives to
//! developers (`libnvidia-ngx-dlss.so`), which the driver checks and loads from one of the folders told to it; without it, or
//! with another maker's graphics processor, none of this is used.
use super::rebuild::{self, MODES, Maker, Network, Ready};
use super::vk::{Image, Vk, whole};
use super::vk_sys::*;
use crate::core::stop::env_on;
use std::ffi::{CStr, c_char, c_int, c_void};
#[cfg(windows)] type Wide = u16;
#[cfg(not(windows))] type Wide = i32;
use std::ptr::{null, null_mut};
crate::library!(Ngx [c"libnvidia-ngx.so.1"] {
    fn NVSDK_NGX_VULKAN_Init_ProjectID_Ext(*const c_char, c_int, *const c_char, *const Wide, VkInstance, VkPhysicalDevice, VkDevice, *const c_void, *const c_void, c_int, *const Common) -> u32;
    fn NVSDK_NGX_VULKAN_GetCapabilityParameters(*mut *mut Bag) -> u32;
    fn NVSDK_NGX_VULKAN_CreateFeature1(VkDevice, VkCommandBuffer, c_int, *mut Bag, *mut *mut c_void) -> u32;
    fn NVSDK_NGX_VULKAN_EvaluateFeature(VkCommandBuffer, *const c_void, *const Bag, *const c_void) -> u32;
    fn NVSDK_NGX_VULKAN_ReleaseFeature(*mut c_void) -> u32;
    fn NVSDK_NGX_VULKAN_Shutdown1(VkDevice) -> u32;
});
/// The part of the driver that runs the networks: Windows has it in a folder the driver tells.
#[cfg(not(windows))] fn driver_part() -> Option<Ngx> { Ngx::open() }
#[cfg(windows)] fn driver_part() -> Option<Ngx> {
    let told = [(r"SOFTWARE\NVIDIA Corporation\Global\NGXCore", "FullPath"), (r"SYSTEM\CurrentControlSet\Services\nvlddmkm\NGXCore", "NGXPath")]; told.into_iter().filter_map(|(k, n)| crate::sys::setup::text(false, k, n)).find_map(|d| { let n = std::ffi::CString::new(format!(r"{}\_nvngx.dll", d.trim_end_matches('\\'))).ok()?; Ngx::of(crate::sys::open_library(&[&n])?) })
}
/// Where to look for the networks, and who hears the messages.
#[repr(C)]
struct Common { paths: *const *const Wide, n: u32, inner: *mut c_void, log: Option<extern "C" fn(*const c_char, c_int, c_int)>, level: c_int, quiet: bool }
/// The driver's set of named values, a C++ object: its functions in the order they are declared, eight to set then eight to read; Microsoft's compiler puts those of the same name the other way round.
const SET_FLOAT: usize = if cfg!(windows) { 6 } else { 1 };
const SET_WHOLE: usize = if cfg!(windows) { 4 } else { 3 };
const SET_PLACE: usize = if cfg!(windows) { 0 } else { 7 };
const GET_WHOLE: usize = 8 + SET_WHOLE;
#[repr(C)]
struct Bag { calls: *const [*const c_void; 17] }
impl Bag {
    fn whole(&self, n: &CStr) -> Option<u32> { let mut v = 0u32; let f: unsafe extern "C" fn(*const Bag, *const c_char, *mut u32) -> u32 = unsafe { std::mem::transmute((*self.calls)[GET_WHOLE]) }; (unsafe { f(self, n.as_ptr(), &mut v) } == 1).then_some(v) }
    fn set_float(&mut self, n: &CStr, v: f32) { let f: unsafe extern "C" fn(*mut Bag, *const c_char, f32) = unsafe { std::mem::transmute((*self.calls)[SET_FLOAT]) }; unsafe { f(self, n.as_ptr(), v) } }
    fn set(&mut self, n: &CStr, v: u32) { let f: unsafe extern "C" fn(*mut Bag, *const c_char, u32) = unsafe { std::mem::transmute((*self.calls)[SET_WHOLE]) }; unsafe { f(self, n.as_ptr(), v) } }
    fn set_place(&mut self, n: &CStr, v: *const c_void) { let f: unsafe extern "C" fn(*mut Bag, *const c_char, *const c_void) = unsafe { std::mem::transmute((*self.calls)[SET_PLACE]) }; unsafe { f(self, n.as_ptr(), v) } }
}
/// A picture, as NGX wants it described.
#[repr(C)]
struct Resource { view: VkImageView, image: VkImage, range: VkImageSubresourceRange, format: VkFormat, w: u32, h: u32, kind: c_int, writes: bool }
fn resource(i: &Image, writes: bool) -> Resource { Resource { view: i.view, image: i.image, range: whole(super::vk::aspect(i.format)), format: i.format, w: i.w, h: i.h, kind: 0, writes } }
extern "C" fn say(m: *const c_char, _: c_int, _: c_int) { eprint!("[ngx] {}", unsafe { CStr::from_ptr(m) }.to_string_lossy()); }
/// NVIDIA's numbers for the choices: at full size, then ever smaller.
const QUALITY: [u32; 5] = [0, 5, 2, 1, 0];
#[cfg(windows)] fn wide(s: &str) -> Vec<Wide> { s.trim_start_matches(r"\\?\").encode_utf16().chain([0]).collect() }
#[cfg(not(windows))] fn wide(s: &str) -> Vec<Wide> { s.chars().map(|c| c as i32).chain([0]).collect() }
const OK: u32 = 1;
/// The reconstruction made for ray tracing, which the driver itself contains: only for tests of all that surrounds the network.
const TRIAL: &str = "PS2RT_DLSS_TRIAL";
pub struct Dlss { n: Ngx, device: VkDevice, bag: *mut Bag, made: *mut c_void, size: [u32; 5], trial: bool, guides: [Image; 3], failed: bool }
unsafe impl Send for Dlss {}
impl Dlss {
    pub fn open(vk: &Vk) -> (Option<Dlss>, Ready) {
        if !vk.networks { return (None, Ready::No); } let trial = env_on(TRIAL); let folders = rebuild::folders(Maker::Nvidia); if folders.is_empty() && !trial { return (None, Ready::Missing); } let Some(n) = driver_part() else { return (None, Ready::No) };
        let paths: Vec<Vec<Wide>> = folders.iter().map(|d| wide(&d.to_string_lossy())).collect(); let list: Vec<*const Wide> = paths.iter().map(|p| p.as_ptr()).collect(); let own = vk.cache_file("ngx"); let _ = std::fs::create_dir_all(&own); let own = wide(&own);
        let c = Common { paths: list.as_ptr(), n: list.len() as u32, inner: null_mut(), log: Some(say), level: env_on("PS2RT_DLSS_LOG") as i32, quiet: true }; let (instance, device) = vk.finders();
        let r = unsafe { (n.NVSDK_NGX_VULKAN_Init_ProjectID_Ext)(c"6f1c1b9e-5b0a-4c57-9d0e-2f3f7a1f9a11".as_ptr(), 0, c"1.0".as_ptr(), own.as_ptr(), vk.instance, vk.gpu, vk.device, instance, device, 0x15, &c) }; if r != OK { eprintln!("[dlss] not available on this computer ({r:x})"); return (None, Ready::No); }
        let mut d = Dlss { n, device: vk.device, bag: null_mut(), made: null_mut(), size: [0; 5], trial, guides: Default::default(), failed: false }; let r = unsafe { (d.n.NVSDK_NGX_VULKAN_GetCapabilityParameters)(&mut d.bag) }; if r != OK || d.bag.is_null() { return (None, Ready::No); }
        let name = if trial { c"SuperSamplingDenoising.Available" } else { c"SuperSampling.Available" }; if unsafe { (*d.bag).whole(name) } != Some(1) { let why = unsafe { (*d.bag).whole(c"SuperSampling.FeatureInitResult") }; eprintln!("[dlss] the driver refuses the library ({:x})", why.unwrap_or(0)); unsafe { (d.n.NVSDK_NGX_VULKAN_Shutdown1)(d.device); } return (None, Ready::No); }
        eprintln!("[dlss] ready"); (Some(d), Ready::Yes)
    }
    fn release(&mut self) { if !self.made.is_null() { unsafe { (self.n.NVSDK_NGX_VULKAN_ReleaseFeature)(self.made); } self.made = null_mut(); } self.failed = false; }
}
impl Network for Dlss {
    fn prepare(&mut self, vk: &Vk, c: VkCommandBuffer, from: (u32, u32), to: (u32, u32), mode: u32) -> bool {
        let size = [from.0, from.1, to.0, to.1, mode]; if size == self.size { return !self.failed; } vk.idle(vk.queue); self.release(); self.size = size; let b = unsafe { &mut *self.bag };
        for (n, v) in [(c"CreationNodeMask", 1), (c"VisibilityNodeMask", 1), (c"Width", from.0), (c"Height", from.1), (c"OutWidth", to.0), (c"OutHeight", to.1), (c"PerfQualityValue", QUALITY[mode as usize]), (c"DLSS.Feature.Create.Flags", if self.trial { 1 | 2 | 8 } else { 2 | 8 | 64 }), (c"DLSS.Enable.Output.Subrects", 0)] { b.set(n, v); } // movements at the size drawn, depth from far to near, brightness by itself
        if self.trial { for (n, v) in [(c"DLSS.Denoise.Mode", 1), (c"DLSS.Roughness.Mode", 0), (c"DLSS.Use.HW.Depth", 1)] { b.set(n, v); } }
        let r = unsafe { (self.n.NVSDK_NGX_VULKAN_CreateFeature1)(self.device, c, if self.trial { 13 } else { 1 }, self.bag, &mut self.made) }; self.failed = r != OK; if self.failed { eprintln!("[dlss] cannot start ({r:x})"); } else { eprintln!("[dlss] {}: {}x{} to {}x{}", MODES[mode as usize].0, from.0, from.1, to.0, to.1); }
        if self.trial && !self.failed { for (i, v) in [[0.5, 0.5, 0.5, 1.0], [0.0, 0.0, 1.0, 0.0], [1.0; 4]].into_iter().enumerate() { let g = &mut self.guides[i]; *g = vk.image(from.0, from.1, VK_FORMAT_R16G16B16A16_SFLOAT, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, 1, c); vk.vkCmdClearColorImage(c, g.image, VK_IMAGE_LAYOUT_GENERAL, &VkClearColorValue { float32: v }, 1, &whole(VK_IMAGE_ASPECT_COLOR_BIT)); } }
        !self.failed
    }
    fn run(&mut self, _: &Vk, c: VkCommandBuffer, color: &Image, depth: &Image, motion: &Image, out: &Image, jitter: [f32; 2], fresh: bool, ms: f32) {
        if self.failed { return; } let b = unsafe { &mut *self.bag }; let [w, h, ..] = self.size; let r = [resource(color, false), resource(depth, false), resource(motion, false), resource(out, true)];
        for (n, r) in [c"Color", c"Depth", c"MotionVectors", c"Output"].iter().zip(&r) { b.set_place(n, (&raw const *r).cast()); } b.set(c"DLSS.Render.Subrect.Dimensions.Width", w); b.set(c"DLSS.Render.Subrect.Dimensions.Height", h); b.set(c"Reset", fresh as u32);
        for (n, v) in [(c"Jitter.Offset.X", jitter[0]), (c"Jitter.Offset.Y", jitter[1]), (c"MV.Scale.X", 1.0), (c"MV.Scale.Y", 1.0), (c"Sharpness", 0.0), (c"DLSS.Pre.Exposure", 1.0), (c"DLSS.Exposure.Scale", 1.0), (c"FrameTimeDeltaInMsec", ms)] { b.set_float(n, v); }
        let g = self.guides.map(|g| resource(&g, false)); let one: [f32; 16] = std::array::from_fn(|i| (i % 5 == 0) as u32 as f32); if self.trial { for (n, r) in [(c"DLSS.Input.DiffuseAlbedo", &g[0]), (c"DLSS.Input.SpecularAlbedo", &g[0]), (c"GBuffer.Normals", &g[1]), (c"GBuffer.Roughness", &g[2])] { b.set_place(n, (&raw const *r).cast()); } for n in [c"WorldToViewMatrix", c"ViewToClipMatrix"] { b.set_place(n, one.as_ptr().cast()); } }
        let r = unsafe { (self.n.NVSDK_NGX_VULKAN_EvaluateFeature)(c, self.made, self.bag, null()) }; if r != OK { self.failed = true; eprintln!("[dlss] stopped ({r:x})"); }
    }
    fn give_up(&mut self) { if self.trial { return; } self.failed = true; eprintln!("[dlss] too heavy for this graphics card at this size: left aside"); }
    fn try_again(&mut self) { self.failed = false; self.size = [0; 5]; }
    fn works(&self) -> bool { !self.failed }
    fn close(&mut self, vk: &Vk) { self.release(); for g in &mut self.guides { vk.destroy(g); } unsafe { (self.n.NVSDK_NGX_VULKAN_Shutdown1)(self.device); } }
}
