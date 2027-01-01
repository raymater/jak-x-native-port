//! Small Vulkan layer: device, memory, images, buffers. Every image stays in the GENERAL layout.
pub use super::vk_sys::*;
use crate::core::locks::Hold;
use super::rebuild::{self, Maker};
use crate::core::stop::{env_number, env_on};
use crate::films::Kind;
use crate::{stop, sys};
use std::collections::BTreeMap;
use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};
use std::sync::{Mutex, MutexGuard, atomic::{AtomicBool, Ordering::Relaxed}};
pub fn check(r: VkResult, what: &str) { if r < 0 { stop!("Vulkan: {what} failed ({r})"); } }
#[macro_export]
macro_rules! shader { ($vk:expr, $name:literal) => { $vk.shader(include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".spv"))) }; }
#[derive(Clone, Copy, Default)]
pub struct Image { pub image: VkImage, pub view: VkImageView, pub top: VkImageView, pub format: VkFormat, pub w: u32, pub h: u32, pub mips: u32, pub samples: VkSampleCountFlagBits, block: usize, at: u64, pub size: u64 }
impl Image { pub fn there(&self) -> bool { self.image.0 != 0 } }
/// What was written, and read, since the graphics processor was last told to finish what it had before going on. Waiting empties it: only
/// what really depends on something unfinished waits, and dozens of small pictures that have nothing to do with each other are drawn at once.
/// other: something was done before that is not listed here.
pub struct InOrder { wrote: Vec<VkImage>, read: Vec<VkImage>, other: bool }
impl Default for InOrder { fn default() -> InOrder { InOrder { wrote: vec![], read: vec![], other: true } } }
impl InOrder {
    pub fn restart(&mut self) { self.wrote.clear(); self.read.clear(); self.other = true; }
    pub fn fresh(&self, i: &Image) -> bool { self.wrote.contains(&i.image) }
    pub fn reads(&mut self, i: &Image) { if !self.read.contains(&i.image) { self.read.push(i.image); } }
    fn next(&mut self, vk: &Vk, c: VkCommandBuffer, from: &[&Image], to: &[&Image]) {
        if self.other || from.iter().chain(to).any(|i| self.fresh(i)) || to.iter().any(|i| self.read.contains(&i.image)) { vk.follow(c); self.wrote.clear(); self.read.clear(); self.other = false; }
        for i in from { self.reads(i); } self.wrote.extend(to.iter().map(|i| i.image));
    }
}
#[derive(Clone, Copy)]
pub struct Buffer { pub buffer: VkBuffer, memory: VkDeviceMemory, pub data: *mut u8, pub size: u64 }
impl Default for Buffer { fn default() -> Self { Buffer { buffer: VkBuffer(0), memory: VkDeviceMemory(0), data: null_mut(), size: 0 } } }
struct Block { memory: VkDeviceMemory, kind: u32, size: u64, free: BTreeMap<u64, u64> }
impl Block {
    fn place(&mut self, size: u64, align: u64) -> Option<u64> {
        let (at, n) = self.free.iter().map(|(a, n)| (*a, *n)).find(|(a, n)| a.next_multiple_of(align) + size <= a + n)?; let start = at.next_multiple_of(align);
        self.free.remove(&at); if start > at { self.free.insert(at, start - at); } if start + size < at + n { self.free.insert(start + size, at + n - start - size); } Some(start)
    }
    fn give_back(&mut self, mut at: u64, mut size: u64) { // merged with its free neighbours
        if let Some(n) = self.free.remove(&(at + size)) { size += n; }
        if let Some((&a, &n)) = self.free.range(..at).next_back() { if a + n == at { self.free.remove(&a); at = a; size += n; } } self.free.insert(at, size);
    }
}
pub struct Vk {
    f: Api, pub instance: VkInstance, pub gpu: VkPhysicalDevice, pub device: VkDevice, pub queue: VkQueue, pub screen_queue: VkQueue, /// Where films are decoded, and its family; none if this graphics processor cannot.
    pub film_queue: Option<(VkQueue, u32)>,
    pub films: Vec<Kind>, pub surface: VkSurfaceKHR, pub cache: VkPipelineCache, pub props: VkPhysicalDeviceProperties,
    blocks: Mutex<Vec<Block>>, short: AtomicBool, queue_locks: [Mutex<()>; 3], memory: VkPhysicalDeviceMemoryProperties, cache_path: String, pub networks: bool, pub switch: bool, /// Can the screen be told how bright the pictures are?
    pub tells: bool, near: Option<u32>, /// Can it read textures packed into blocks (BC7)?
    pub blocks_of_4: bool, /// What pictures are drawn in: 16 bits per colour where the card has the room, so that layers of dark, transparent shades show no steps; else 8.
    pub fine: VkFormat, // queue_locks: of `queue`, of the screen's, of the films'
}
unsafe impl Send for Vk {}
unsafe impl Sync for Vk {}
impl std::ops::Deref for Vk { type Target = Api; fn deref(&self) -> &Api { &self.f } }
#[repr(C)]
struct Ground { kind: VkStructureType, next: *const c_void, flags: u32, connection: *mut c_void, window: usize } // of XCB and of Windows alike
/// VK_KHR_present_mode_fifo_latest_ready, newer than the system's Vulkan header: shows the newest finished picture at each
/// refresh, so that pictures never wait in a queue, and never tears.
#[repr(C)]
struct LatestReady { kind: u32, next: *mut std::ffi::c_void, on: u32 }
pub const LATEST_READY: i32 = 1000361000;
/// Asks a "how many, then which" question of Vulkan.
pub fn list<T: Default + Clone>(mut ask: impl FnMut(*mut u32, *mut T)) -> Vec<T> { let mut n = 0; ask(&mut n, null_mut()); let mut v = vec![T::default(); n as usize]; ask(&mut n, v.as_mut_ptr()); v.truncate(n as usize); v }
extern "C" fn missing() -> ! { eprintln!("error: this Vulkan driver lacks a function the game needs"); std::process::abort() }
/// The kind of memory through which the main processor writes straight into the graphics card's, if the whole of it is within reach: NVIDIA calls that Resizable BAR, AMD
/// Smart Access Memory. The PC's own settings decide; without it there is only a small window, left alone. Nothing to choose for the player.
fn window_on(m: &VkPhysicalDeviceMemoryProperties, card: bool) -> Option<u32> {
    if !card { return None; } let want = VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT | VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT; let least = if env_on("PS2RT_BAR") { 0 } else { 1 << 30 }; // the small window has 256 MB
    let kind = (0..m.memoryTypeCount).find(|i| { let t = &m.memoryTypes[*i as usize]; t.propertyFlags & want == want && m.memoryHeaps[t.heapIndex as usize].size > least }).filter(|_| !env_on("PS2RT_NO_BAR")); eprintln!("[vulkan] the whole memory of the card is {}", if kind.is_some() { "within reach (Resizable BAR)" } else { "not within reach (Resizable BAR is off)" }); kind
}
pub const COLOR_USE: VkImageUsageFlags = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT;
impl Vk {
    /// `window`: where to draw; without it, no presentation.
    pub fn new(window: Option<super::window::Place>) -> Vk {
        let Some(lib) = sys::open_library(sys::VULKAN) else { stop!("Vulkan is not installed ({})", sys::VULKAN[0].to_string_lossy()) };
        let symbol = |n: &CStr| sys::library_symbol(lib, n.to_str().unwrap()).map_or(null(), |p| p.cast_const()); let or_missing = |p: *const c_void| if p.is_null() { missing as *const c_void } else { p }; let mut f = Api::load(&mut |n| or_missing(symbol(n)));
        let app = VkApplicationInfo { pApplicationName: c"ps2rt".as_ptr(), pEngineName: c"ps2rt".as_ptr(), apiVersion: 1 << 22 | 3 << 12, ..Default::default() };
        let mut ext = vec![]; if window.is_some() { ext = vec![VK_KHR_SURFACE_EXTENSION_NAME.as_ptr(), sys::surface(window).0.as_ptr()]; } let known: Vec<VkExtensionProperties> = if window.is_some() && !cfg!(target_os = "macos") { list(|n, p| { f.vkEnumerateInstanceExtensionProperties(null(), n, p); }) } else { vec![] }; let free = [VK_KHR_GET_SURFACE_CAPABILITIES_2_EXTENSION_NAME, VK_EXT_SURFACE_MAINTENANCE_1_EXTENSION_NAME]; let free = free.map(|n| known.iter().any(|e| unsafe { CStr::from_ptr(e.extensionName.as_ptr()) } == n).then_some(n)); let free = [free[0], free[1]].into_iter().collect::<Option<Vec<_>>>().unwrap_or_default(); ext.extend(free.iter().map(|n| n.as_ptr())); if known.iter().any(|e| unsafe { CStr::from_ptr(e.extensionName.as_ptr()) } == VK_EXT_SWAPCHAIN_COLOR_SPACE_EXTENSION_NAME) { ext.push(VK_EXT_SWAPCHAIN_COLOR_SPACE_EXTENSION_NAME.as_ptr()); } // else HDR is never offered
        for n in super::xess::of_instance() { if !ext.iter().any(|e| unsafe { CStr::from_ptr(*e) } == n) { ext.push(n.as_ptr()); } } let layers = [c"VK_LAYER_KHRONOS_validation".as_ptr()];
        let mut i = VkInstanceCreateInfo { pApplicationInfo: &app, enabledExtensionCount: ext.len() as u32, ppEnabledExtensionNames: ext.as_ptr(), enabledLayerCount: env_on("PS2RT_VK_CHECK") as u32, ppEnabledLayerNames: layers.as_ptr(), ..Default::default() };
        let mut instance = VkInstance(0); let mut r = f.vkCreateInstance(&i, null(), &mut instance); if r == VK_ERROR_LAYER_NOT_PRESENT { eprintln!("[vulkan] validation layer not installed"); i.enabledLayerCount = 0; r = f.vkCreateInstance(&i, null(), &mut instance); } check(r, "instance creation");
        let mut surface = VkSurfaceKHR(0);
        if let Some((connection, window)) = window {
            let s = Ground { kind: sys::surface(Some((connection, window))).2, next: null(), flags: 0, connection, window }; let make = or_missing(symbol(sys::surface(Some((connection, window))).1));
            check(unsafe { std::mem::transmute::<*const c_void, unsafe extern "C" fn(VkInstance, *const Ground, *const c_void, *mut VkSurfaceKHR) -> VkResult>(make)(instance, &s, null(), &mut surface) }, "surface creation");
        }
        let mut best = None; // a real GPU first, and one that can show pictures
        for d in list(|n, p| { f.vkEnumeratePhysicalDevices(instance, n, p); }) {
            let mut p = VkPhysicalDeviceProperties::default(); f.vkGetPhysicalDeviceProperties(d, &mut p); let mut ok = 1; if surface.0 != 0 { f.vkGetPhysicalDeviceSurfaceSupportKHR(d, 0, surface, &mut ok); }
            let score = match p.deviceType { VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU => 3, VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU => 2, _ => 1 }; if ok != 0 && p.apiVersion >= 1 << 22 | 3 << 12 && best.as_ref().is_none_or(|b: &(i32, _, _)| score > b.0) { best = Some((score, d, p)); }
        }
        let Some((_, gpu, props)) = best else { if cfg!(target_os = "macos") { stop!("the graphics processor of this Mac does not know Metal 3") } stop!("no Vulkan 1.3 graphics processor found (is VK_ICD_FILENAMES set? see README)") };
        let mut memory = VkPhysicalDeviceMemoryProperties::default(); f.vkGetPhysicalDeviceMemoryProperties(gpu, &mut memory); eprintln!("[vulkan] {}", unsafe { CStr::from_ptr(props.deviceName.as_ptr()) }.to_string_lossy());
        let near = window_on(&memory, props.deviceType == VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU);
        let mut n = 0; f.vkGetPhysicalDeviceQueueFamilyProperties2(gpu, &mut n, null_mut()); let mut codecs = vec![VkQueueFamilyVideoPropertiesKHR::default(); n as usize]; let mut families: Vec<_> = codecs.iter_mut().map(|c| VkQueueFamilyProperties2 { pNext: (&raw mut *c).cast(), ..Default::default() }).collect(); f.vkGetPhysicalDeviceQueueFamilyProperties2(gpu, &mut n, families.as_mut_ptr());
        let families: Vec<_> = families.iter().map(|x| x.queueFamilyProperties).collect(); let queues = families.first().map_or(1, |q| q.queueCount.min(2)); let urgent = [1.0f32; 2];
        let mut q = vec![VkDeviceQueueCreateInfo { queueCount: queues, pQueuePriorities: urgent.as_ptr(), ..Default::default() }]; let mut dx = vec![VK_KHR_PUSH_DESCRIPTOR_EXTENSION_NAME.as_ptr()]; if surface.0 != 0 { dx.push(VK_KHR_SWAPCHAIN_EXTENSION_NAME.as_ptr()); }
        let known: Vec<VkExtensionProperties> = list(|n, p| { f.vkEnumerateDeviceExtensionProperties(gpu, null(), n, p); }); let has = |name: &CStr| known.iter().any(|e| unsafe { CStr::from_ptr(e.extensionName.as_ptr()) } == name);
        let video = [VK_KHR_VIDEO_QUEUE_EXTENSION_NAME, VK_KHR_VIDEO_DECODE_QUEUE_EXTENSION_NAME]; let reads: Vec<_> = [(Kind::H265, VK_KHR_VIDEO_DECODE_H265_EXTENSION_NAME, VK_VIDEO_CODEC_OPERATION_DECODE_H265_BIT_KHR), (Kind::H264, VK_KHR_VIDEO_DECODE_H264_EXTENSION_NAME, VK_VIDEO_CODEC_OPERATION_DECODE_H264_BIT_KHR)].into_iter().filter(|r| has(r.1) && !(r.0 == Kind::H265 && env_on("PS2RT_NO_H265"))).collect(); let need = VK_QUEUE_VIDEO_DECODE_BIT_KHR | VK_QUEUE_TRANSFER_BIT;
        let read_by = |i: usize| if families[i].queueFlags & need == need { reads.iter().filter(|r| codecs[i].videoCodecOperations & r.2 != 0).collect() } else { vec![] }; // which films this part of the card decodes
        let films = (0..families.len()).rev().max_by_key(|i| read_by(*i).len()).filter(|i| !read_by(*i).is_empty() && video.iter().all(|n| has(n))).map(|f| f as u32);
        if let Some(f) = films { q.push(VkDeviceQueueCreateInfo { queueFamilyIndex: f, queueCount: 1, pQueuePriorities: urgent.as_ptr(), ..Default::default() }); dx.extend(video.iter().copied().chain(read_by(f as usize).iter().map(|r| r.1)).map(|n| n.as_ptr())); }
        let switch = !free.is_empty() && has(VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME) && !env_on("PS2RT_NO_SWITCH"); if switch { dx.push(VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME.as_ptr()); }
        let tells = surface.0 != 0 && has(VK_EXT_HDR_METADATA_EXTENSION_NAME); if tells { dx.push(VK_EXT_HDR_METADATA_EXTENSION_NAME.as_ptr()); }
        let latest = [c"VK_KHR_present_mode_fifo_latest_ready", c"VK_EXT_present_mode_fifo_latest_ready"].into_iter().find(|n| surface.0 != 0 && has(n)); if let Some(n) = latest { dx.push(n.as_ptr()); }
        let ngx = [c"VK_NVX_binary_import", c"VK_NVX_image_view_handle"]; let nvidia = ngx.iter().all(|n| has(n)) && has(VK_KHR_PUSH_DESCRIPTOR_EXTENSION_NAME); if nvidia { dx.extend(ngx.iter().map(|n| n.as_ptr())); }
        let mut newest = LatestReady { kind: 1000361000, next: null_mut(), on: 1 }; let mut free = VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT { pNext: if latest.is_some() { (&raw mut newest).cast() } else { null_mut() }, swapchainMaintenance1: 1, ..Default::default() };
        let mut v12 = VkPhysicalDeviceVulkan12Features { pNext: if switch { (&raw mut free).cast() } else { free.pNext }, timelineSemaphore: 1, bufferDeviceAddress: nvidia as u32, ..Default::default() }; let mut v13 = VkPhysicalDeviceVulkan13Features { pNext: (&raw mut v12).cast(), dynamicRendering: 1, synchronization2: 1, maintenance4: 1, ..Default::default() };
        let packs = !cfg!(target_os = "macos") && { let mut p = VkFormatProperties::default(); f.vkGetPhysicalDeviceFormatProperties(gpu, VK_FORMAT_BC7_UNORM_BLOCK, &mut p); let need = VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT | VK_FORMAT_FEATURE_TRANSFER_DST_BIT; p.optimalTilingFeatures & need == need };
        let mut features = VkPhysicalDeviceFeatures2 { pNext: (&raw mut v13).cast(), features: VkPhysicalDeviceFeatures { samplerAnisotropy: 1, dualSrcBlend: 1, depthClamp: 1, sampleRateShading: 1, textureCompressionBC: packs as u32, ..Default::default() }, ..Default::default() };
        let intel = props.vendorID == 0x8086 || super::xess::forced(); let mut asked = (&raw mut features).cast(); let xess = if intel { super::xess::of_device(instance, gpu, &mut asked) } else { None }; for n in xess.iter().flatten() { if !dx.iter().any(|e| unsafe { CStr::from_ptr(*e) } == *n) { dx.push(n.as_ptr()); } }
        #[cfg(target_os = "macos")] let apple = sys::scaler::supported(); #[cfg(not(target_os = "macos"))] let apple = false;
        rebuild::found(if apple { Maker::Apple } else if intel { Maker::Intel } else if nvidia { Maker::Nvidia } else { Maker::None });
        let d = VkDeviceCreateInfo { pNext: asked.cast_const(), queueCreateInfoCount: q.len() as u32, pQueueCreateInfos: q.as_ptr(), enabledExtensionCount: dx.len() as u32, ppEnabledExtensionNames: dx.as_ptr(), ..Default::default() };
        let mut device = VkDevice(0); check(f.vkCreateDevice(gpu, &d, null(), &mut device), "device creation");
        let first = f; f = Api::load(&mut |n| { let p = first.vkGetDeviceProcAddr(device, n.as_ptr()); if !p.is_null() { return p; } let p = symbol(n); if p.is_null() { or_missing(first.vkGetInstanceProcAddr(instance, n.as_ptr())) } else { p } }); // straight to the driver
        let (mut queue, mut screen_queue) = (VkQueue(0), VkQueue(0)); f.vkGetDeviceQueue(device, 0, 0, &mut queue); f.vkGetDeviceQueue(device, 0, queues - 1, &mut screen_queue); let film_queue = films.map(|n| { let mut q = VkQueue(0); f.vkGetDeviceQueue(device, n, 0, &mut q); (q, n) });
        let fine = {
            const WIDE: VkFormat = VK_FORMAT_R16G16B16A16_UNORM; let mut p = VkFormatProperties::default(); f.vkGetPhysicalDeviceFormatProperties(gpu, WIDE, &mut p); let need = VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BLEND_BIT | VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT;
            let mut i = VkImageFormatProperties::default(); let many = f.vkGetPhysicalDeviceImageFormatProperties(gpu, WIDE, VK_IMAGE_TYPE_2D, VK_IMAGE_TILING_OPTIMAL, VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 0, &mut i) == 0 && i.sampleCounts & props.limits.framebufferColorSampleCounts & 15 == props.limits.framebufferColorSampleCounts & 15;
            let room = props.deviceType == VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU && (0..memory.memoryHeapCount as usize).any(|i| memory.memoryHeaps[i].flags & 1 != 0 && memory.memoryHeaps[i].size > 3 << 30);
            if many && p.optimalTilingFeatures & need == need && (room || env_on("PS2RT_FINE")) && !env_on("PS2RT_COARSE") { WIDE } else { VK_FORMAT_R8G8B8A8_UNORM }
        };
        #[cfg(target_os = "macos")] let film_kinds: Vec<Kind> = sys::film::able();
        #[cfg(not(target_os = "macos"))] let film_kinds: Vec<Kind> = films.map(|i| read_by(i as usize).iter().map(|r| r.0).filter(|k| super::unit::able(&f, gpu, *k)).collect()).unwrap_or_default();
        // compiled pipelines are kept between launches
        let dir = crate::sys::cache().join("ps2rt").to_string_lossy().into_owned(); let _ = std::fs::create_dir_all(&dir); let cache_path = dir + "/pipelines.bin"; let old = std::fs::read(&cache_path).unwrap_or_default();
        let c = VkPipelineCacheCreateInfo { initialDataSize: old.len(), pInitialData: old.as_ptr().cast(), ..Default::default() }; let mut cache = VkPipelineCache(0); check(f.vkCreatePipelineCache(device, &c, null(), &mut cache), "pipeline cache");
        Vk { f, instance, gpu, device, queue, screen_queue, film_queue: film_queue.filter(|_| !film_kinds.is_empty()), films: film_kinds, surface, cache, props, blocks: Mutex::default(), short: AtomicBool::new(false), queue_locks: Default::default(), memory, cache_path, blocks_of_4: packs, networks: nvidia && !intel || xess.is_some(), switch, tells, near, fine }
    }
    /// Where the driver's own libraries find Vulkan's functions.
    pub fn finders(&self) -> (*const c_void, *const c_void) { let lib = sys::open_library(sys::VULKAN).unwrap(); let of = |n| sys::library_symbol(lib, n).map_or(null(), |p| p.cast_const()); (of("vkGetInstanceProcAddr"), of("vkGetDeviceProcAddr")) }
    /// For the installer: the kind of card, its own memory (heaps flagged 1) in bytes, whether that memory is within reach, which films it decodes (1 for H.265, 2 for H.264), whether it may have its maker's way of rebuilding pictures.
    pub fn facts(&self) -> (&'static str, u64, bool, u32, bool) {
        let kind = match self.props.deviceType { VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU => "card", VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU => "chip", _ => "none" };
        let own = (0..self.memory.memoryHeapCount as usize).map(|i| &self.memory.memoryHeaps[i]).filter(|h| h.flags & 1 != 0).map(|h| h.size).max().unwrap_or(0); (kind, own, self.near.is_some(), self.films.iter().map(|k| 1 << *k as u32).sum(), match rebuild::maker() { Maker::Nvidia => self.networks && self.name().contains("RTX"), Maker::Intel => cfg!(windows) && self.name().contains("Arc"), Maker::Apple => true, _ => false })
    }
    pub fn name(&self) -> String { unsafe { CStr::from_ptr(self.props.deviceName.as_ptr()) }.to_string_lossy().into_owned() }
    pub fn kind(&self, bits: u32, want: VkMemoryPropertyFlags) -> u32 { match (0..self.memory.memoryTypeCount).find(|i| bits >> i & 1 != 0 && self.memory.memoryTypes[*i as usize].propertyFlags & want == want) { Some(i) => i, None => stop!("no suitable graphics memory") } }
    fn blocks(&self) -> MutexGuard<'_, Vec<Block>> { self.blocks.hold() }
    /// Whether the card's memory has once been full.
    pub fn short(&self) -> bool { self.short.load(Relaxed) }
    /// An image and its memory, without a view nor a layout.
    pub fn bare_image(&self, i: &VkImageCreateInfo) -> Image {
        let d = self.device; let mut r = Image { format: i.format, w: i.extent.width, h: i.extent.height, mips: i.mipLevels, samples: i.samples, ..Default::default() }; check(self.vkCreateImage(d, i, null(), &mut r.image), "image creation");
        let mut q = VkMemoryRequirements::default(); self.vkGetImageMemoryRequirements(d, r.image, &mut q); let mut kind = self.kind(q.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT); r.size = q.size;
        let mut blocks = self.blocks();
        (r.block, r.at) = blocks.iter_mut().enumerate().filter(|b| b.1.kind == kind || self.short() && q.memoryTypeBits >> b.1.kind & 1 != 0).find_map(|(i, b)| b.place(q.size, q.alignment).map(|a| (i, a))).unwrap_or_else(|| {
            let _t = crate::core::spent::on(crate::core::spent::On::Memory); let mut size = q.size.max(64 << 20); let mut memory = VkDeviceMemory(0);
            let own = kind; let taken: u64 = blocks.iter().filter(|b| b.kind == own).map(|b| b.size).sum(); let most = env_number("PS2RT_CARD_MEMORY").map_or(u64::MAX, |m| m << 20); // for tests: as if the card had no more, in MB
            let mut ask = |kind: u32, size: u64| { if kind == own && taken + size > most { return VK_ERROR_OUT_OF_DEVICE_MEMORY; } let a = VkMemoryAllocateInfo { allocationSize: size, memoryTypeIndex: kind, ..Default::default() }; self.vkAllocateMemory(d, &a, null(), &mut memory) };
            // Full card, other programs using it, say: just what is needed, then the computer's own memory, slower. Nothing more is drawn larger from then on.
            let mut e = ask(kind, size); if e != VK_SUCCESS {
                if !self.short.swap(true, Relaxed) { eprintln!("[video] the graphics card's memory is full: textures are no longer drawn larger"); }
                size = q.size; e = ask(kind, size); for k in (0..self.memory.memoryTypeCount).filter(|k| q.memoryTypeBits >> k & 1 != 0 && *k != own) { if e == VK_SUCCESS { break; } kind = k; e = ask(k, size); }
            } check(e, "graphics memory allocation");
            let mut b = Block { memory, kind, size, free: BTreeMap::from([(0, size)]) }; let at = b.place(q.size, q.alignment).unwrap(); blocks.push(b); (blocks.len() - 1, at)
        });
        check(self.vkBindImageMemory(d, r.image, blocks[r.block].memory, r.at), "image memory"); drop(blocks); r
    }
    /// `first`: where to record its first layout.
    pub fn image(&self, w: u32, h: u32, f: VkFormat, usage: VkImageUsageFlags, mips: u32, samples: VkSampleCountFlagBits, first: VkCommandBuffer) -> Image {
        let d = self.device; let i = VkImageCreateInfo { imageType: VK_IMAGE_TYPE_2D, format: f, extent: VkExtent3D { width: w, height: h, depth: 1 }, mipLevels: mips, arrayLayers: 1, samples, usage, ..Default::default() }; let mut r = self.bare_image(&i);
        let aspect = aspect(f); let mut v = VkImageViewCreateInfo { image: r.image, viewType: VK_IMAGE_VIEW_TYPE_2D, format: f, subresourceRange: VkImageSubresourceRange { aspectMask: aspect, levelCount: mips, layerCount: 1, ..Default::default() }, ..Default::default() };
        check(self.vkCreateImageView(d, &v, null(), &mut r.view), "image view"); v.subresourceRange.levelCount = 1; check(self.vkCreateImageView(d, &v, null(), &mut r.top), "image view");
        self.turn(first, r.image, aspect, mips, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_GENERAL); r
    }
    pub fn turn(&self, c: VkCommandBuffer, image: VkImage, aspect: VkImageAspectFlags, mips: u32, from: VkImageLayout, to: VkImageLayout) {
        let m = VkImageMemoryBarrier2 { srcStageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, srcAccessMask: VK_ACCESS_2_MEMORY_WRITE_BIT, dstStageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, dstAccessMask: VK_ACCESS_2_MEMORY_READ_BIT | VK_ACCESS_2_MEMORY_WRITE_BIT, oldLayout: from, newLayout: to, srcQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED, dstQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED, image, subresourceRange: VkImageSubresourceRange { aspectMask: aspect, levelCount: mips, layerCount: 1, ..Default::default() }, ..Default::default() };
        let d = VkDependencyInfo { imageMemoryBarrierCount: 1, pImageMemoryBarriers: &m, ..Default::default() }; self.vkCmdPipelineBarrier2(c, &d);
    }
    pub fn destroy(&self, i: &mut Image) {
        if !i.there() { return; } let d = self.device; if i.view.0 != 0 { self.vkDestroyImageView(d, i.view, null()); } if i.top.0 != 0 { self.vkDestroyImageView(d, i.top, null()); } self.vkDestroyImage(d, i.image, null());
        self.blocks()[i.block].give_back(i.at, i.size); *i = Image::default();
    }
    /// One the main processor writes, or reads.
    pub fn buffer(&self, size: u64, usage: VkBufferUsageFlags, read: bool) -> Buffer { self.host_buffer(size, usage, read, null()) }
    /// The same, with what the video unit wants to know of it.
    pub fn buffer_for(&self, size: u64, usage: VkBufferUsageFlags, next: *const c_void) -> Buffer { self.host_buffer(size, usage, false, next) }
    fn host_buffer(&self, size: u64, usage: VkBufferUsageFlags, read: bool, next: *const c_void) -> Buffer {
        if let (Some(near), false, true) = (self.near, read, next.is_null()) && let Some(mut b) = self.near_buffer(near, size, usage) { let mut p = null_mut(); check(self.vkMapMemory(self.device, b.memory, 0, VK_WHOLE_SIZE, 0, &mut p), "buffer mapping"); b.data = p.cast(); return b; }
        let mut b = self.some_buffer(next, size, usage, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT | if read { VK_MEMORY_PROPERTY_HOST_CACHED_BIT } else { 0 });
        let mut p = null_mut(); check(self.vkMapMemory(self.device, b.memory, 0, VK_WHOLE_SIZE, 0, &mut p), "buffer mapping"); b.data = p.cast(); b
    }
    /// One the main processor writes straight into the graphics card's own memory. None if there is no room left.
    fn near_buffer(&self, kind: u32, size: u64, usage: VkBufferUsageFlags) -> Option<Buffer> {
        let mut b = Buffer { size, ..Default::default() }; let d = self.device; let i = VkBufferCreateInfo { size, usage, ..Default::default() }; check(self.vkCreateBuffer(d, &i, null(), &mut b.buffer), "buffer creation"); let mut q = VkMemoryRequirements::default(); self.vkGetBufferMemoryRequirements(d, b.buffer, &mut q);
        let a = VkMemoryAllocateInfo { allocationSize: q.size, memoryTypeIndex: kind, ..Default::default() }; if q.memoryTypeBits >> kind & 1 == 0 || self.vkAllocateMemory(d, &a, null(), &mut b.memory) != VK_SUCCESS { self.vkDestroyBuffer(d, b.buffer, null()); return None; } check(self.vkBindBufferMemory(d, b.buffer, b.memory, 0), "buffer memory"); Some(b)
    }
    /// One only the graphics processor uses.
    pub fn gpu_buffer(&self, size: u64, usage: VkBufferUsageFlags) -> Buffer { self.some_buffer(null(), size, usage, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT) }
    fn some_buffer(&self, next: *const c_void, size: u64, usage: VkBufferUsageFlags, want: VkMemoryPropertyFlags) -> Buffer {
        let mut b = Buffer { size, ..Default::default() }; let d = self.device; let i = VkBufferCreateInfo { pNext: next, size, usage, ..Default::default() }; check(self.vkCreateBuffer(d, &i, null(), &mut b.buffer), "buffer creation");
        let mut q = VkMemoryRequirements::default(); self.vkGetBufferMemoryRequirements(d, b.buffer, &mut q);
        let a = VkMemoryAllocateInfo { allocationSize: q.size, memoryTypeIndex: self.kind(q.memoryTypeBits, want), ..Default::default() }; check(self.vkAllocateMemory(d, &a, null(), &mut b.memory), "buffer memory"); check(self.vkBindBufferMemory(d, b.buffer, b.memory, 0), "buffer memory"); b
    }
    pub fn destroy_buffer(&self, b: &mut Buffer) { if b.buffer.0 != 0 { self.vkDestroyBuffer(self.device, b.buffer, null()); self.vkFreeMemory(self.device, b.memory, null()); } *b = Buffer::default(); }
    pub fn shader(&self, code: &[u8]) -> VkShaderModule {
        let words: Vec<u32> = code.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect(); let i = VkShaderModuleCreateInfo { codeSize: code.len(), pCode: words.as_ptr(), ..Default::default() };
        let mut m = VkShaderModule(0); check(self.vkCreateShaderModule(self.device, &i, null(), &mut m), "shader creation"); m
    }
    /// Everything before is visible to everything after.
    pub fn barrier(&self, c: VkCommandBuffer) {
        let m = VkMemoryBarrier2 { srcStageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, srcAccessMask: VK_ACCESS_2_MEMORY_WRITE_BIT, dstStageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, dstAccessMask: VK_ACCESS_2_MEMORY_READ_BIT | VK_ACCESS_2_MEMORY_WRITE_BIT, ..Default::default() };
        let d = VkDependencyInfo { memoryBarrierCount: 1, pMemoryBarriers: &m, ..Default::default() }; self.vkCmdPipelineBarrier2(c, &d);
    }
    /// Several threads give work to the same part of the card, and Vulkan wants them one after another: a lock for each part.
    pub fn queue_guard(&self, q: VkQueue) -> MutexGuard<'_, ()> { let i = [self.queue, self.screen_queue].iter().position(|o| *o == q).unwrap_or(2); self.queue_locks[i].hold() }
    pub fn submit(&self, q: VkQueue, s: &VkSubmitInfo2, f: VkFence) { let _g = self.queue_guard(q); check(self.vkQueueSubmit2(q, 1, s, f), "submission"); }
    /// The ways of handing pictures to the screen that one swapchain made for `mode` can pass between.
    pub fn along_with(&self, mode: VkPresentModeKHR) -> Vec<VkPresentModeKHR> {
        if !self.switch { return vec![]; } let m = VkSurfacePresentModeEXT { presentMode: mode, ..Default::default() }; let i = VkPhysicalDeviceSurfaceInfo2KHR { pNext: (&raw const m).cast(), surface: self.surface, ..Default::default() }; let mut l = [0; 16];
        let mut all = VkSurfacePresentModeCompatibilityEXT { presentModeCount: 16, pPresentModes: l.as_mut_ptr(), ..Default::default() }; let mut c = VkSurfaceCapabilities2KHR { pNext: (&raw mut all).cast(), ..Default::default() }; let r = self.vkGetPhysicalDeviceSurfaceCapabilities2KHR(self.gpu, &i, &mut c); let n = all.presentModeCount.min(16) as usize; if r < 0 { vec![] } else { l[..n].to_vec() }
    }
    pub fn present(&self, p: &VkPresentInfoKHR) -> VkResult { let _g = self.queue_guard(self.screen_queue); self.vkQueuePresentKHR(self.screen_queue, p) }
    pub fn idle(&self, q: VkQueue) { let _g = self.queue_guard(q); check(self.vkQueueWaitIdle(q), "waiting for the graphics processor"); }
    /// Waits for the whole card.
    pub fn all_idle(&self) { let _g = self.queue_locks.each_ref().map(|l| l.hold()); self.vkDeviceWaitIdle(self.device); }
    pub fn fence(&self) -> VkFence { let mut f = VkFence(0); check(self.vkCreateFence(self.device, &VkFenceCreateInfo::default(), null(), &mut f), "fence"); f }
    /// `timeline`: one that counts, instead of a simple signal.
    pub fn semaphore(&self, timeline: bool) -> VkSemaphore {
        let t = VkSemaphoreTypeCreateInfo { semaphoreType: VK_SEMAPHORE_TYPE_TIMELINE, ..Default::default() }; let i = VkSemaphoreCreateInfo { pNext: if timeline { (&raw const t).cast() } else { null() }, ..Default::default() };
        let mut s = VkSemaphore(0); check(self.vkCreateSemaphore(self.device, &i, null(), &mut s), "semaphore"); s
    }
    pub fn commands<const N: usize>(&self) -> (VkCommandPool, [VkCommandBuffer; N]) { self.commands_for(0, VK_COMMAND_POOL_CREATE_TRANSIENT_BIT) }
    /// For the window's own queue. Metal wants to know as soon as the recording begins where the work will go.
    pub fn commands_for_screen<const N: usize>(&self) -> (VkCommandPool, [VkCommandBuffer; N]) { self.commands_for(0, VK_COMMAND_POOL_CREATE_TRANSIENT_BIT | if cfg!(target_os = "macos") { 1 << 30 } else { 0 }) }
    pub fn commands_for<const N: usize>(&self, family: u32, flags: VkCommandPoolCreateFlags) -> (VkCommandPool, [VkCommandBuffer; N]) {
        let (mut pool, mut c) = (VkCommandPool(0), [VkCommandBuffer(0); N]); let p = VkCommandPoolCreateInfo { queueFamilyIndex: family, flags, ..Default::default() }; check(self.vkCreateCommandPool(self.device, &p, null(), &mut pool), "command pool");
        let a = VkCommandBufferAllocateInfo { commandPool: pool, level: VK_COMMAND_BUFFER_LEVEL_PRIMARY, commandBufferCount: N as u32, ..Default::default() }; check(self.vkAllocateCommandBuffers(self.device, &a, c.as_mut_ptr()), "command buffers"); (pool, c)
    }
    pub fn start(&self, c: VkCommandBuffer) { let b = VkCommandBufferBeginInfo { flags: VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT, ..Default::default() }; check(self.vkBeginCommandBuffer(c, &b), "command buffer"); }
    /// What was drawn or copied before is visible to what is drawn or copied after. Lighter than `barrier`: the triangles of what
    /// follows are prepared meanwhile, which counts when the game goes from one surface to another two hundred times per picture.
    fn follow(&self, c: VkCommandBuffer) {
        let write = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT | VK_PIPELINE_STAGE_2_LATE_FRAGMENT_TESTS_BIT | VK_PIPELINE_STAGE_2_EARLY_FRAGMENT_TESTS_BIT | VK_PIPELINE_STAGE_2_ALL_TRANSFER_BIT;
        let m = VkMemoryBarrier2 { srcStageMask: write, srcAccessMask: VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT | VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT | VK_ACCESS_2_TRANSFER_WRITE_BIT, dstStageMask: write | VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT, dstAccessMask: VK_ACCESS_2_COLOR_ATTACHMENT_READ_BIT | VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT | VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_READ_BIT | VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT | VK_ACCESS_2_SHADER_READ_BIT | VK_ACCESS_2_TRANSFER_READ_BIT | VK_ACCESS_2_TRANSFER_WRITE_BIT, ..Default::default() };
        let d = VkDependencyInfo { memoryBarrierCount: 1, pMemoryBarriers: &m, ..Default::default() }; self.vkCmdPipelineBarrier2(c, &d);
    }
    /// Copies a piece of a picture to the same place of another.
    pub fn copy(&self, c: VkCommandBuffer, o: &mut InOrder, from: &Image, to: &Image, a: VkOffset3D, b: VkOffset3D) {
        let l = VkImageSubresourceLayers { aspectMask: aspect(from.format), layerCount: 1, ..Default::default() }; let r = VkImageCopy { srcSubresource: l, srcOffset: a, dstSubresource: l, dstOffset: a, extent: VkExtent3D { width: (b.x - a.x) as u32, height: (b.y - a.y) as u32, depth: 1 } };
        o.next(self, c, &[from], &[to]); self.vkCmdCopyImage(c, from.image, VK_IMAGE_LAYOUT_GENERAL, to.image, VK_IMAGE_LAYOUT_GENERAL, 1, &r); // drawing starts again with a barrier
    }
    /// The same, from several samples per point to one.
    pub fn resolve(&self, c: VkCommandBuffer, o: &mut InOrder, from: &Image, to: &Image, a: VkOffset3D, b: VkOffset3D) {
        let l = VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, layerCount: 1, ..Default::default() }; let r = VkImageResolve { srcSubresource: l, srcOffset: a, dstSubresource: l, dstOffset: a, extent: VkExtent3D { width: (b.x - a.x) as u32, height: (b.y - a.y) as u32, depth: 1 } };
        o.next(self, c, &[from], &[to]); self.vkCmdResolveImage(c, from.image, VK_IMAGE_LAYOUT_GENERAL, to.image, VK_IMAGE_LAYOUT_GENERAL, 1, &r);
    }
    /// Starts drawing on a picture, over what it holds. from: what it will read, if it is another picture drawn here.
    pub fn begin(&self, c: VkCommandBuffer, o: &mut InOrder, on: &Image, depth: Option<&Image>, from: Option<&Image>) {
        let to = |view| VkRenderingAttachmentInfo { imageView: view, imageLayout: VK_IMAGE_LAYOUT_GENERAL, loadOp: VK_ATTACHMENT_LOAD_OP_LOAD, storeOp: VK_ATTACHMENT_STORE_OP_STORE, ..Default::default() }; let a = to(on.top); let z = depth.map(|d| to(d.top));
        o.next(self, c, from.as_slice(), &[on, depth.unwrap_or(on)]); let r = VkRenderingInfo { renderArea: rect(0, 0, on.w, on.h), layerCount: 1, colorAttachmentCount: 1, pColorAttachments: &a, pDepthAttachment: z.as_ref().map_or(null(), |z| z), ..Default::default() }; self.vkCmdBeginRendering(c, &r);
        let v = VkViewport { x: 0.0, y: 0.0, width: on.w as f32, height: on.h as f32, minDepth: 0.0, maxDepth: 1.0 }; self.vkCmdSetViewport(c, 0, 1, &v);
    }
    /// One texture and some numbers: all that any drawing shader here receives.
    pub fn layout(&self, stages: VkShaderStageFlags, bytes: u32) -> (VkDescriptorSetLayout, VkPipelineLayout) {
        self.layouts(&[VkDescriptorSetLayoutBinding { descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, descriptorCount: 1, stageFlags: VK_SHADER_STAGE_FRAGMENT_BIT, ..Default::default() }], stages, bytes)
    }
    pub fn layouts(&self, b: &[VkDescriptorSetLayoutBinding], stages: VkShaderStageFlags, bytes: u32) -> (VkDescriptorSetLayout, VkPipelineLayout) {
        let d = VkDescriptorSetLayoutCreateInfo { flags: VK_DESCRIPTOR_SET_LAYOUT_CREATE_PUSH_DESCRIPTOR_BIT_KHR, bindingCount: b.len() as u32, pBindings: b.as_ptr(), ..Default::default() };
        let (mut set, mut layout) = (VkDescriptorSetLayout(0), VkPipelineLayout(0)); check(self.vkCreateDescriptorSetLayout(self.device, &d, null(), &mut set), "descriptor layout");
        let r = VkPushConstantRange { stageFlags: stages, offset: 0, size: bytes }; let l = VkPipelineLayoutCreateInfo { setLayoutCount: 1, pSetLayouts: &set, pushConstantRangeCount: 1, pPushConstantRanges: &r, ..Default::default() }; check(self.vkCreatePipelineLayout(self.device, &l, null(), &mut layout), "pipeline layout"); (set, layout)
    }
    /// Some buffers and some numbers, for a compute shader.
    pub fn compute_layout(&self, buffers: u32, bytes: u32) -> (VkDescriptorSetLayout, VkPipelineLayout) {
        let b: Vec<_> = (0..buffers).map(|binding| VkDescriptorSetLayoutBinding { binding, descriptorType: VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, descriptorCount: 1, stageFlags: VK_SHADER_STAGE_COMPUTE_BIT, ..Default::default() }).collect();
        self.layouts(&b, VK_SHADER_STAGE_COMPUTE_BIT, bytes)
    }
    pub fn compute_pipeline(&self, layout: VkPipelineLayout, module: VkShaderModule) -> VkPipeline {
        let _t = crate::core::spent::on(crate::core::spent::On::Pipeline);
        let i = VkComputePipelineCreateInfo { stage: VkPipelineShaderStageCreateInfo { stage: VK_SHADER_STAGE_COMPUTE_BIT, module, pName: c"main".as_ptr(), ..Default::default() }, layout, ..Default::default() };
        let mut p = VkPipeline(0); check(self.vkCreateComputePipelines(self.device, self.cache, 1, &i, null(), &mut p), "pipeline creation"); p
    }
    pub fn give_buffers(&self, c: VkCommandBuffer, layout: VkPipelineLayout, buffers: &[VkBuffer]) {
        let i: Vec<_> = buffers.iter().map(|b| VkDescriptorBufferInfo { buffer: *b, offset: 0, range: VK_WHOLE_SIZE }).collect();
        let w: Vec<_> = i.iter().enumerate().map(|(n, i)| VkWriteDescriptorSet { dstBinding: n as u32, descriptorCount: 1, descriptorType: VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, pBufferInfo: i, ..Default::default() }).collect();
        self.vkCmdPushDescriptorSetKHR(c, VK_PIPELINE_BIND_POINT_COMPUTE, layout, 0, w.len() as u32, w.as_ptr());
    }
    pub fn give_texture(&self, c: VkCommandBuffer, layout: VkPipelineLayout, sampler: VkSampler, view: VkImageView) {
        let i = VkDescriptorImageInfo { sampler, imageView: view, imageLayout: VK_IMAGE_LAYOUT_GENERAL }; let w = VkWriteDescriptorSet { descriptorCount: 1, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, pImageInfo: &i, ..Default::default() };
        self.vkCmdPushDescriptorSetKHR(c, VK_PIPELINE_BIND_POINT_GRAPHICS, layout, 0, 1, &w);
    }
    /// Draws a texture over a rectangle, with a pipeline made for `full.vert`.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&self, c: VkCommandBuffer, pipe: VkPipeline, layout: VkPipelineLayout, stages: VkShaderStageFlags, sampler: VkSampler, from: VkImageView, to: VkImageView, area: VkRect2D, clear: Option<VkRect2D>, push: &[f32]) {
        let i = VkDescriptorImageInfo { sampler, imageView: from, imageLayout: VK_IMAGE_LAYOUT_GENERAL }; let w = VkWriteDescriptorSet { descriptorCount: 1, descriptorType: VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, pImageInfo: &i, ..Default::default() };
        self.paint_with(c, pipe, layout, stages, &[w], to, area, clear, push);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paint_with(&self, c: VkCommandBuffer, pipe: VkPipeline, layout: VkPipelineLayout, stages: VkShaderStageFlags, from: &[VkWriteDescriptorSet], to: VkImageView, area: VkRect2D, clear: Option<VkRect2D>, push: &[f32]) {
        let a = VkRenderingAttachmentInfo { imageView: to, imageLayout: VK_IMAGE_LAYOUT_GENERAL, loadOp: if clear.is_some() { VK_ATTACHMENT_LOAD_OP_CLEAR } else { VK_ATTACHMENT_LOAD_OP_LOAD }, storeOp: VK_ATTACHMENT_STORE_OP_STORE, ..Default::default() };
        let r = VkRenderingInfo { renderArea: clear.unwrap_or(area), layerCount: 1, colorAttachmentCount: 1, pColorAttachments: &a, ..Default::default() }; self.barrier(c); self.vkCmdBeginRendering(c, &r);
        let v = VkViewport { x: area.offset.x as f32, y: area.offset.y as f32, width: area.extent.width as f32, height: area.extent.height as f32, minDepth: 0.0, maxDepth: 1.0 }; self.vkCmdSetViewport(c, 0, 1, &v); self.vkCmdSetScissor(c, 0, 1, &area); self.vkCmdSetDepthWriteEnable(c, 0); self.vkCmdSetDepthCompareOp(c, VK_COMPARE_OP_ALWAYS);
        self.vkCmdPushDescriptorSetKHR(c, VK_PIPELINE_BIND_POINT_GRAPHICS, layout, 0, from.len() as u32, from.as_ptr()); self.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, pipe); self.vkCmdPushConstants(c, layout, stages, 0, push.len() as u32 * 4, push.as_ptr().cast()); self.vkCmdDraw(c, 3, 1, 0, 0); self.vkCmdEndRendering(c); self.barrier(c);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn pipeline(&self, layout: VkPipelineLayout, vs: VkShaderModule, fs: VkShaderModule, input: &VkPipelineVertexInputStateCreateInfo, color: VkFormat, depth: VkFormat, samples: VkSampleCountFlagBits, blend: &VkPipelineColorBlendAttachmentState) -> VkPipeline {
        let _t = crate::core::spent::on(crate::core::spent::On::Pipeline);
        let stage = |stage, module| VkPipelineShaderStageCreateInfo { stage, module, pName: c"main".as_ptr(), ..Default::default() }; let mut st = [stage(VK_SHADER_STAGE_VERTEX_BIT, vs), stage(VK_SHADER_STAGE_FRAGMENT_BIT, fs)];
        let entry = VkSpecializationMapEntry { size: 4, ..Default::default() }; let known = VkSpecializationInfo { mapEntryCount: 1, pMapEntries: &entry, dataSize: 4, pData: (&raw const samples).cast() }; st[1].pSpecializationInfo = &known; // the shader's Samples
        let ia = VkPipelineInputAssemblyStateCreateInfo { topology: VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST, ..Default::default() }; let vp = VkPipelineViewportStateCreateInfo { viewportCount: 1, scissorCount: 1, ..Default::default() };
        let rs = VkPipelineRasterizationStateCreateInfo { polygonMode: VK_POLYGON_MODE_FILL, cullMode: VK_CULL_MODE_NONE, frontFace: VK_FRONT_FACE_CLOCKWISE, lineWidth: 1.0, ..Default::default() }; let ms = VkPipelineMultisampleStateCreateInfo { rasterizationSamples: samples, ..Default::default() };
        let ds = VkPipelineDepthStencilStateCreateInfo { depthTestEnable: (depth != VK_FORMAT_UNDEFINED) as u32, depthCompareOp: VK_COMPARE_OP_ALWAYS, maxDepthBounds: 1.0, ..Default::default() }; let cb = VkPipelineColorBlendStateCreateInfo { logicOp: VK_LOGIC_OP_COPY, attachmentCount: 1, pAttachments: blend, ..Default::default() };
        let dy = [VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR, VK_DYNAMIC_STATE_DEPTH_WRITE_ENABLE, VK_DYNAMIC_STATE_DEPTH_COMPARE_OP]; let di = VkPipelineDynamicStateCreateInfo { dynamicStateCount: 4, pDynamicStates: dy.as_ptr(), ..Default::default() };
        let r = VkPipelineRenderingCreateInfo { colorAttachmentCount: 1, pColorAttachmentFormats: &color, depthAttachmentFormat: depth, ..Default::default() };
        let g = VkGraphicsPipelineCreateInfo { pNext: (&raw const r).cast(), stageCount: 2, pStages: st.as_ptr(), pVertexInputState: input, pInputAssemblyState: &ia, pViewportState: &vp, pRasterizationState: &rs, pMultisampleState: &ms, pDepthStencilState: &ds, pColorBlendState: &cb, pDynamicState: &di, layout, ..Default::default() };
        let mut p = VkPipeline(0); check(self.vkCreateGraphicsPipelines(self.device, self.cache, 1, &g, null(), &mut p), "pipeline creation"); p
    }
    /// A pipeline for `paint`.
    pub fn full_pipeline(&self, layout: VkPipelineLayout, vs: VkShaderModule, fs: VkShaderModule, f: VkFormat, samples: VkSampleCountFlagBits, blend: bool) -> VkPipeline {
        let mut b = VkPipelineColorBlendAttachmentState { colorWriteMask: 15, ..Default::default() }; if blend { b.blendEnable = 1; b.srcColorBlendFactor = VK_BLEND_FACTOR_ONE; b.dstColorBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA; b.srcAlphaBlendFactor = VK_BLEND_FACTOR_ONE; }
        self.pipeline(layout, vs, fs, &VkPipelineVertexInputStateCreateInfo::default(), f, VK_FORMAT_UNDEFINED, samples, &b)
    }
    /// Where to keep what takes long to make again.
    pub fn cache_file(&self, name: &str) -> String { self.cache_path.replace("pipelines.bin", name) }
    pub fn save_pipelines(&self) { let mut n = 0; self.vkGetPipelineCacheData(self.device, self.cache, &mut n, null_mut()); let mut d = vec![0u8; n]; self.vkGetPipelineCacheData(self.device, self.cache, &mut n, d.as_mut_ptr().cast()); d.truncate(n); let _ = std::fs::write(&self.cache_path, d); }
}
pub(super) fn part_of(aspect: VkImageAspectFlags) -> VkImageSubresourceLayers { VkImageSubresourceLayers { aspectMask: aspect, layerCount: 1, ..Default::default() } }
pub fn whole(aspect: VkImageAspectFlags) -> VkImageSubresourceRange { VkImageSubresourceRange { aspectMask: aspect, levelCount: 1, layerCount: 1, ..Default::default() } }
pub fn aspect(f: VkFormat) -> VkImageAspectFlags { if f == VK_FORMAT_D32_SFLOAT { VK_IMAGE_ASPECT_DEPTH_BIT } else { VK_IMAGE_ASPECT_COLOR_BIT } }
pub fn rect(x: i32, y: i32, w: u32, h: u32) -> VkRect2D { VkRect2D { offset: VkOffset2D { x, y }, extent: VkExtent2D { width: w, height: h } } }
impl Drop for Vk {
    fn drop(&mut self) {
        self.save_pipelines(); let d = self.device; self.vkDestroyPipelineCache(d, self.cache, null()); for b in self.blocks.get_mut().unwrap_or_else(|e| e.into_inner()).drain(..) { self.f.vkFreeMemory(d, b.memory, null()); }
        self.vkDestroyDevice(d, null()); if self.surface.0 != 0 { self.vkDestroySurfaceKHR(self.instance, self.surface, null()); } self.vkDestroyInstance(self.instance, null());
    }
}
