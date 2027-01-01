//! Intel's XeSS, for Arc graphics processors: super sampling and native anti-aliasing, by Intel's library for Windows (`libxess.dll`),
//! whose Vulkan part has these two. Its frame generation and low latency exist for DirectX 12 only.
use super::rebuild::{self, Maker, Network, Ready};
use super::vk::{Image, Vk, aspect, whole};
use super::vk_sys::*;
use crate::core::stop::env_on;
use crate::sys;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;
type Handle = *mut c_void;
type Names = *const *const c_char;
crate::library!(Calls [c"libxess.dll"] {
    fn xessVKGetRequiredInstanceExtensions(*mut u32, *mut Names, *mut u32) -> i32;
    fn xessVKGetRequiredDeviceExtensions(VkInstance, VkPhysicalDevice, *mut u32, *mut Names) -> i32;
    fn xessVKGetRequiredDeviceFeatures(VkInstance, VkPhysicalDevice, *mut *mut c_void) -> i32;
    fn xessVKCreateContext(VkInstance, VkPhysicalDevice, VkDevice, *mut Handle) -> i32;
    fn xessVKInit(Handle, *const Start) -> i32;
    fn xessVKExecute(Handle, VkCommandBuffer, *const Run) -> i32;
    fn xessDestroyContext(Handle) -> i32;
});
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct View { view: VkImageView, image: VkImage, range: VkImageSubresourceRange, format: VkFormat, w: u32, h: u32 }
fn view(i: &Image) -> View { View { view: i.view, image: i.image, range: whole(aspect(i.format)), format: i.format, w: i.w, h: i.h } }
#[repr(C)]
struct Start { to: [u32; 2], quality: u32, flags: u32, nodes: [u32; 2], buffers: VkDeviceMemory, buffers_at: u64, textures: VkDeviceMemory, textures_at: u64, cache: VkPipelineCache }
#[repr(C)]
struct Run { color: View, motion: View, depth: View, exposure: View, mask: View, out: View, jitter: [f32; 2], bright: f32, fresh: u32, from: [u32; 2], bases: [[u32; 2]; 6] }
const DEPTH_NEAR_IS_GREATER: u32 = 2;
const EIGHT_BIT_COLOURS: u32 = 64;
/// Intel's numbers for the choices: native anti-aliasing, 1.5 times, 1.7 times, twice.
const QUALITY: [u32; 5] = [106, 106, 104, 103, 102];
/// The library, if it is there: looked for before Vulkan starts, since it has requests about that.
fn calls() -> Option<&'static Calls> {
    static CALLS: OnceLock<Option<Calls>> = OnceLock::new();
    CALLS.get_or_init(|| { if !cfg!(windows) { return None; } let d = rebuild::folders(Maker::Intel).into_iter().next()?; let n = d.join(Maker::Intel.library().1); let n = CString::new(n.to_str()?.trim_start_matches(r"\\?\")).ok()?; let c = sys::open_library(&[&n]).and_then(Calls::of); if c.is_none() { eprintln!("[xess] the library does not load"); } c }).as_ref()
}
fn names(n: u32, v: Names) -> impl Iterator<Item = &'static CStr> { (0..n as usize).map(move |i| unsafe { CStr::from_ptr(*v.add(i)) }) }
/// What the library wants of the instance of Vulkan.
pub fn of_instance() -> Vec<&'static CStr> { let Some(c) = calls() else { return vec![] }; let (mut n, mut v, mut version) = (0, std::ptr::null(), 0); if unsafe { (c.xessVKGetRequiredInstanceExtensions)(&mut n, &mut v, &mut version) } < 0 { return vec![]; } names(n, v).collect() }
/// What it wants of the device: extensions, and `features` completed. None: not on this graphics processor.
pub fn of_device(instance: VkInstance, gpu: VkPhysicalDevice, features: &mut *mut c_void) -> Option<Vec<&'static CStr>> {
    let c = calls()?; let (mut n, mut v) = (0, std::ptr::null()); let r = unsafe { (c.xessVKGetRequiredDeviceExtensions)(instance, gpu, &mut n, &mut v) }; if r < 0 { eprintln!("[xess] not for this graphics processor ({r})"); return None; }
    let r = unsafe { (c.xessVKGetRequiredDeviceFeatures)(instance, gpu, features) }; if r < 0 { eprintln!("[xess] not for this graphics processor ({r})"); return None; } Some(names(n, v).collect())
}
/// Tried on other makers' cards too, for tests.
pub fn forced() -> bool { env_on("PS2RT_XESS") }
pub struct Xess { c: &'static Calls, made: Handle, size: [u32; 5], failed: bool }
unsafe impl Send for Xess {}
impl Xess {
    pub fn open(vk: &Vk) -> (Option<Xess>, Ready) {
        if !cfg!(windows) { return (None, Ready::No); } let Some(c) = calls() else { return (None, if vk.name().contains("Arc") { Ready::Missing } else { Ready::No }) }; if !vk.networks { return (None, Ready::No); }
        let mut made = null_mut(); let r = unsafe { (c.xessVKCreateContext)(vk.instance, vk.gpu, vk.device, &mut made) }; if r < 0 { eprintln!("[xess] not available on this computer ({r})"); return (None, Ready::No); } eprintln!("[xess] ready"); (Some(Xess { c, made, size: [0; 5], failed: false }), Ready::Yes)
    }
}
impl Network for Xess {
    fn prepare(&mut self, vk: &Vk, _: VkCommandBuffer, from: (u32, u32), to: (u32, u32), mode: u32) -> bool {
        let size = [from.0, from.1, to.0, to.1, mode]; if size == self.size { return !self.failed; } vk.idle(vk.queue); self.size = size;
        let s = Start { to: [to.0, to.1], quality: QUALITY[mode as usize], flags: DEPTH_NEAR_IS_GREATER | EIGHT_BIT_COLOURS, nodes: [1; 2], buffers: VkDeviceMemory(0), buffers_at: 0, textures: VkDeviceMemory(0), textures_at: 0, cache: vk.cache };
        let r = unsafe { (self.c.xessVKInit)(self.made, &s) }; self.failed = r < 0; if self.failed { eprintln!("[xess] cannot start ({r})"); } else { eprintln!("[xess] {}: {}x{} to {}x{}", rebuild::MODES[mode as usize].0, from.0, from.1, to.0, to.1); } !self.failed
    }
    fn run(&mut self, vk: &Vk, c: VkCommandBuffer, color: &Image, depth: &Image, motion: &Image, out: &Image, jitter: [f32; 2], fresh: bool, _: f32) {
        if self.failed { return; } let [w, h, ..] = self.size; let turn = |from, to| for i in [color, depth, motion] { vk.turn(c, i.image, aspect(i.format), i.mips, from, to); }; turn(VK_IMAGE_LAYOUT_GENERAL, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
        let r = Run { color: view(color), motion: view(motion), depth: view(depth), exposure: View::default(), mask: View::default(), out: view(out), jitter, bright: 1.0, fresh: fresh as u32, from: [w, h], bases: [[0; 2]; 6] };
        let r = unsafe { (self.c.xessVKExecute)(self.made, c, &r) }; if r < 0 { self.failed = true; eprintln!("[xess] stopped ({r})"); } turn(VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, VK_IMAGE_LAYOUT_GENERAL);
    }
    fn give_up(&mut self) { self.failed = true; eprintln!("[xess] too heavy for this graphics card at this size: left aside"); }
    fn try_again(&mut self) { self.failed = false; self.size = [0; 5]; }
    fn works(&self) -> bool { !self.failed }
    fn close(&mut self, _: &Vk) { if !self.made.is_null() { unsafe { (self.c.xessDestroyContext)(self.made); } self.made = null_mut(); } }
}
