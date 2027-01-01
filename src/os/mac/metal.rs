//! Metal, Apple's own way to the graphics processor, under the few functions of Vulkan the engine uses: a Mac has no Vulkan. Each function
//! here has the name and the manners of Vulkan's and does its work with Metal's objects. What the two do alike goes straight
//! through; what Metal sees to by itself (memory, the order between passes) is left to it.
//! The shaders are the same as everywhere, written in Metal's language when the program is built (translate.rs).
use crate::core::locks::Hold;
use super::objc::*;
use crate::video::vk_sys::*;
use crate::{class, msg};
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null;
use std::sync::{Mutex, OnceLock, atomic::{AtomicU64, Ordering::*}};
pub(super) const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/shaders.metal"));
macro_rules! known { ($($f:literal $n:literal),*) => { &[$((include_bytes!(concat!(env!("OUT_DIR"), "/", $f, ".spv")), $n)),*] }; }
/// The engine hands over Vulkan's form of a shader: here is which one that is.
static SHADERS: &[(&[u8], &str)] = known!["as_is.frag" "as_is_frag", "decode.comp" "decode_comp", "easu.frag" "easu_frag", "film.frag" "film_frag", "finer.comp" "finer_comp", "final.frag" "final_frag", "full.vert" "full_vert", "hdr.frag" "hdr_frag", "fxaa.frag" "fxaa_frag", "learned.comp" "learned_comp", "gs.frag" "gs_frag", "gs.vert" "gs_vert", "gs_motion.frag" "gs_motion_frag", "gs_motion.vert" "gs_motion_vert", "gs_solid.frag" "gs_solid_frag", "overlay.frag" "overlay_frag", "overlay.vert" "overlay_vert", "remake.frag" "remake_frag", "sharpen.frag" "sharpen_frag", "show.frag" "show_frag", "still.frag" "still_frag"];
const PUSH: usize = 8; // the place of the numbers given with each drawing, after the buffers
/// Pools for a queue of its own: the window's (display.rs).
pub const ON_SCREEN: u32 = 1 << 30;
#[repr(C)] #[derive(Clone, Copy)] struct Size { w: usize, h: usize, d: usize }
#[repr(C)] #[derive(Clone, Copy)] struct Place { x: usize, y: usize, z: usize }
#[repr(C)] #[derive(Clone, Copy)] struct Clear { v: [f64; 4] }
#[repr(C)] #[derive(Clone, Copy)] struct View6 { v: [f64; 6] }
#[repr(C)] #[derive(Clone, Copy, PartialEq)] struct Cut { x: usize, y: usize, w: usize, h: usize }
#[repr(C)] #[derive(Clone, Copy)] struct Span { at: usize, n: usize }
pub struct Metal { pub device: Id, queues: [Line; 2], library: OnceLock<Option<usize>>, depths: Mutex<[usize; 16]>, averages: Mutex<Vec<((usize, usize), usize)>>, chip: bool }
unsafe impl Send for Metal {}
unsafe impl Sync for Metal {}
/// A queue, and the last work given to it.
struct Line { queue: Id, last: Mutex<usize> }
impl Line {
    fn commit(&self, b: Id) { let mut l = self.last.hold(); msg!(b, "commit"); drop_it(*l as Id); *l = keep(b) as usize; }
    fn rest(&self) { let b = keep(*self.last.hold() as Id); if !b.is_null() { msg!(b, "waitUntilCompleted"); complain(b); drop_it(b); } }
}
/// What the graphics processor said of work that failed.
fn complain(b: Id) { if msg!(b, "status" => usize) == 5 { let _p = Pool::new(); static TIMES: AtomicU64 = AtomicU64::new(0); if TIMES.fetch_add(1, Relaxed) < 5 { eprintln!("[metal] {}", said(msg!(b, "error" => Id))); } } }
fn library() -> Id { static L: OnceLock<usize> = OnceLock::new(); *L.get_or_init(|| { framework("CoreGraphics"); framework("Metal") as usize }) as Id }
/// The Mac's graphics processor, if it speaks Metal 3.
pub fn metal() -> Option<&'static Metal> {
    static M: OnceLock<Option<Metal>> = OnceLock::new();
    M.get_or_init(|| {
        let _p = Pool::new(); let make = super::library_symbol(library(), "MTLCreateSystemDefaultDevice")?; let device = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> Id>(make)() }; if device.is_null() { return None; }
        if !family(device, 5001) { eprintln!("[metal] {}: Metal 3 is needed", read(msg!(device, "name" => Id))); return None; }
        let queue = || Line { queue: msg!(device, "newCommandQueue" => Id), last: Mutex::new(0) }; Some(Metal { device, queues: [queue(), queue()], library: OnceLock::new(), depths: Mutex::default(), averages: Mutex::default(), chip: msg!(device, "hasUnifiedMemory" => i8) != 0 })
    }).as_ref()
}
fn family(d: Id, f: isize) -> bool { msg!(d, "supportsFamily:", isize = f => i8) != 0 }
fn me() -> &'static Metal { metal().unwrap() }
impl Metal {
    pub fn name(&self) -> String { let _p = Pool::new(); read(msg!(self.device, "name" => Id)) }
    /// M3 and later: memory given to shaders as they run (Dynamic Caching), without anything to ask for.
    pub fn dynamic(&self) -> bool { family(self.device, 1009) }
    fn shaders(&self) -> Option<Id> {
        self.library.get_or_init(|| {
            let _p = Pool::new(); let o = msg!(msg!(class!("MTLCompileOptions"), "alloc" => Id), "init" => Id); msg!(o, "setPreserveInvariance:", i8 = 1); let mut e = NIL;
            let l = msg!(self.device, "newLibraryWithSource:options:error:", Id = text(SOURCE), Id = o, *mut Id = &mut e => Id); drop_it(o); if l.is_null() { eprintln!("[metal] the shaders do not compile: {}", said(e)); } (!l.is_null()).then_some(l as usize)
        }).map(|l| l as Id)
    }
    fn function(&self, name: &str, samples: i32) -> Option<Id> {
        let l = self.shaders()?; let v = msg!(msg!(class!("MTLFunctionConstantValues"), "alloc" => Id), "init" => Id); msg!(v, "setConstantValue:type:atIndex:", *const c_void = (&raw const samples).cast(), usize = 29, usize = 0); let mut e = NIL;
        let f = msg!(l, "newFunctionWithName:constantValues:error:", Id = text(name), Id = v, *mut Id = &mut e => Id); drop_it(v); if f.is_null() { eprintln!("[metal] {name}: {}", said(e)); return None; } Some(f)
    }
    fn depth(&self, compare: u32, write: bool) -> Id {
        let mut d = self.depths.hold(); let at = compare as usize & 7 | (write as usize) << 3; if d[at] == 0 { let s = msg!(msg!(class!("MTLDepthStencilDescriptor"), "alloc" => Id), "init" => Id); msg!(s, "setDepthCompareFunction:", usize = compare as usize); msg!(s, "setDepthWriteEnabled:", i8 = write as i8); d[at] = msg!(self.device, "newDepthStencilStateWithDescriptor:", Id = s => Id) as usize; drop_it(s); } d[at] as Id
    }
    /// A pipeline that draws a whole picture; for the average of several samples.
    fn average(&self, format: usize) -> Option<Id> {
        let mut a = self.averages.hold(); if let Some(p) = a.iter().find(|p| p.0.0 == format) { return Some(p.1 as Id); } let p = pipeline(self, "full_vert", "average_frag", 1, format, 0, 1, None, None)?; a.push(((format, 1), p as usize)); Some(p)
    }
    fn counts(&self) -> u32 { [2u32, 4, 8].into_iter().filter(|n| msg!(self.device, "supportsTextureSampleCount:", usize = *n as usize => i8) != 0).fold(1, |a, n| a | n) }
}
/// Vulkan's number of a format, Metal's, and the bytes of a point.
const FORMATS: [(VkFormat, usize, u64); 12] = [(VK_FORMAT_A2B10G10R10_UNORM_PACK32, 90, 4), (VK_FORMAT_R8_UNORM, 10, 1), (VK_FORMAT_R16_UNORM, 20, 2), (VK_FORMAT_R8G8_UNORM, 30, 2), (VK_FORMAT_R32_SFLOAT, 55, 4), (VK_FORMAT_R16G16_UNORM, 60, 4), (VK_FORMAT_R16G16_SFLOAT, 65, 4), (VK_FORMAT_R8G8B8A8_UNORM, 70, 4), (VK_FORMAT_B8G8R8A8_UNORM, 80, 4), (VK_FORMAT_R16G16B16A16_UNORM, 110, 8), (VK_FORMAT_R16G16B16A16_SFLOAT, 115, 8), (VK_FORMAT_D32_SFLOAT, 252, 4)];
fn format(f: VkFormat) -> (usize, u64) { FORMATS.iter().find(|x| x.0 == f).map_or((0, 4), |x| (x.1, x.2)) }
pub struct Picture { texture: Id, format: usize, bytes: u64, w: u32, h: u32, mips: u32, samples: u32 } // of the window: another texture each time
pub struct Seen { picture: *const Picture, own: Id } // own: a part of the picture, else its whole
impl Seen { pub fn texture(&self) -> Id { if self.own.is_null() { unsafe { (*self.picture).texture } } else { self.own } } }
struct Memory { shared: bool, bound: Id }
struct Holder { buffer: Id, size: u64 }
struct Event { event: Id, at: AtomicU64 } // at: the last value asked for, when it is a fence
struct Module { name: &'static str }
#[derive(Clone, Copy)] struct Pipe { state: Id }
struct Times { slots: Mutex<Vec<(usize, bool)>> } // whose beginning or end
struct Chain { layer: Id, pictures: [*mut Picture; 3], drawable: [Id; 3], at: usize, size: [u32; 2] }
struct Commands { all: Vec<*mut Orders>, line: usize }
#[derive(Clone, Copy, PartialEq)] enum Kind { None, Draw, Copy, Compute }
const VIEW: u32 = 1; const CUT: u32 = 2; const DEPTH: u32 = 4; const PIPE: u32 = 8; const NUMBERS: u32 = 16; const SOURCES: u32 = 32; const CORNERS: u32 = 64;
/// What is being recorded. Metal forgets everything from one pass to the next: what is in force is said again when needed (`stale`).
pub struct Orders { line: usize, pub buffer: Id, coder: Id, kind: Kind, on: [Id; 2], on_size: [u32; 2], stale: u32, view: [f64; 6], cut: Cut, compare: u32, write: bool, pipe: Pipe, numbers: [u8; 128], numbers_n: usize, texture: [Id; 2], sampler: [Id; 2], corners: [(Id, usize); 2], order: (Id, usize, usize), sources: [Id; 2], seen: [Id; 2] }
fn boxed<T>(v: T) -> u64 { Box::into_raw(Box::new(v)) as u64 }
unsafe fn free<T>(h: u64) -> Option<Box<T>> { (h != 0).then(|| unsafe { Box::from_raw(h as *mut T) }) }
fn at<T>(h: u64) -> &'static mut T { unsafe { &mut *(h as *mut T) } }
/// The orders behind Vulkan's name for them, with nothing under way: for MetalFX (scaler.rs).
pub fn orders(c: VkCommandBuffer) -> &'static mut Orders { let o: &mut Orders = at(c.0); o.close(); o }
pub fn seen(v: VkImageView) -> &'static Seen { at(v.0) }
fn pass(on: [Id; 2], clear: Option<[f64; 4]>, clear_depth: Option<f64>) -> Id {
    let d = msg!(class!("MTLRenderPassDescriptor"), "renderPassDescriptor" => Id);
    if !on[0].is_null() { let a = msg!(msg!(d, "colorAttachments" => Id), "objectAtIndexedSubscript:", usize = 0 => Id); msg!(a, "setTexture:", Id = on[0]); msg!(a, "setLoadAction:", usize = if clear.is_some() { 2 } else { 1 }); msg!(a, "setStoreAction:", usize = 1); if let Some(v) = clear { msg!(a, "setClearColor:", Clear = Clear { v }); } }
    if !on[1].is_null() { let a = msg!(d, "depthAttachment" => Id); msg!(a, "setTexture:", Id = on[1]); msg!(a, "setLoadAction:", usize = if clear_depth.is_some() { 2 } else { 1 }); msg!(a, "setStoreAction:", usize = 1); if let Some(v) = clear_depth { msg!(a, "setClearDepth:", f64 = v); } } d
}
impl Orders {
    fn new(line: usize) -> Orders { Orders { line, buffer: NIL, coder: NIL, kind: Kind::None, on: [NIL; 2], on_size: [0; 2], stale: !0, view: [0.0; 6], cut: Cut { x: 0, y: 0, w: 0, h: 0 }, compare: 7, write: false, pipe: Pipe { state: NIL }, numbers: [0; 128], numbers_n: 0, texture: [NIL; 2], sampler: [NIL; 2], corners: [(NIL, 0); 2], order: (NIL, 0, 1), sources: [NIL; 2], seen: [NIL; 2] } }
    fn start(&mut self) { self.stop(); *self = Orders::new(self.line); let _p = Pool::new(); self.buffer = keep(msg!(me().queues[self.line].queue, "commandBuffer" => Id)); }
    fn stop(&mut self) { self.close(); drop_it(self.buffer); self.buffer = NIL; }
    /// Ends the pass under way.
    fn close(&mut self) { if self.kind != Kind::None { msg!(self.coder, "endEncoding"); drop_it(self.coder); self.coder = NIL; self.kind = Kind::None; } }
    fn open(&mut self, k: Kind, c: Id) -> Id { self.coder = keep(c); self.kind = k; self.stale = !0; self.seen = [NIL; 2]; c }
    fn copies(&mut self) -> Id { if self.kind == Kind::Copy { return self.coder; } self.close(); let _p = Pool::new(); let c = msg!(self.buffer, "blitCommandEncoder" => Id); self.open(Kind::Copy, c) }
    /// Draws on these pictures: the pass under way goes on if they are the same.
    fn draws(&mut self, on: [Id; 2], size: [u32; 2], clear: Option<[f64; 4]>) {
        if self.kind == Kind::Draw && self.on == on && clear.is_none() { return; } self.close(); let _p = Pool::new(); let c = msg!(self.buffer, "renderCommandEncoderWithDescriptor:", Id = pass(on, clear, None) => Id); self.open(Kind::Draw, c); self.on = on; self.on_size = size;
    }
    fn wipe(&mut self, on: [Id; 2], colour: [f64; 4], depth: f64) { self.close(); let _p = Pool::new(); let d = pass(on, Some(colour), Some(depth)); let c = msg!(self.buffer, "renderCommandEncoderWithDescriptor:", Id = d => Id); msg!(c, "endEncoding"); }
    /// Says what changed since the last drawing. False: nothing of it would show.
    fn ready(&mut self) -> bool {
        let e = self.coder; let s = std::mem::take(&mut self.stale); let k = self.cut; let (w, h) = (k.w.min((self.on_size[0] as usize).saturating_sub(k.x)), k.h.min((self.on_size[1] as usize).saturating_sub(k.y))); if w == 0 || h == 0 || self.kind != Kind::Draw { self.stale = s; return false; } // Metal refuses a piece that goes beyond the picture
        if s & VIEW != 0 { msg!(e, "setViewport:", View6 = View6 { v: self.view }); } if s & CUT != 0 { msg!(e, "setScissorRect:", Cut = Cut { w, h, ..k }); }
        if s & DEPTH != 0 { msg!(e, "setDepthStencilState:", Id = me().depth(self.compare, self.write)); } if s & PIPE != 0 { msg!(e, "setRenderPipelineState:", Id = self.pipe.state); }
        if s & NUMBERS != 0 && self.numbers_n > 0 { let (p, n) = (self.numbers.as_ptr().cast::<c_void>(), self.numbers_n); msg!(e, "setVertexBytes:length:atIndex:", *const c_void = p, usize = n, usize = PUSH); msg!(e, "setFragmentBytes:length:atIndex:", *const c_void = p, usize = n, usize = PUSH); }
        if s & SOURCES != 0 { for i in 0..2 { if !self.texture[i].is_null() { msg!(e, "setFragmentTexture:atIndex:", Id = self.texture[i], usize = i); msg!(e, "setFragmentSamplerState:atIndex:", Id = self.sampler[i], usize = i); } } }
        if s & CORNERS != 0 { for i in 0..2 { let (b, at) = self.corners[i]; if b.is_null() { continue; } if self.seen[i] == b { msg!(e, "setVertexBufferOffset:atIndex:", usize = at, usize = i); } else { msg!(e, "setVertexBuffer:offset:atIndex:", Id = b, usize = at, usize = i); self.seen[i] = b; } } } true
    }
}
type Calls = *const VkAllocationCallbacks;
const OK: VkResult = VK_SUCCESS;
const FAILED: VkResult = VK_ERROR_INITIALIZATION_FAILED;
extern "C" fn nothing() -> VkResult { OK }
extern "C" fn create_instance(_: *const VkInstanceCreateInfo, _: Calls, to: *mut VkInstance) -> VkResult { if metal().is_none() { return VK_ERROR_INCOMPATIBLE_DRIVER; } unsafe { *to = VkInstance(1); } OK }
extern "C" fn create_surface(_: VkInstance, i: *const [usize; 5], _: Calls, to: *mut VkSurfaceKHR) -> VkResult { let layer = unsafe { (*i)[4] } as Id; msg!(layer, "setDevice:", Id = me().device); unsafe { *to = VkSurfaceKHR(layer as u64); } OK }
/// One of anything: "how many, then which".
unsafe fn give<T: Copy>(v: &[T], n: *mut u32, to: *mut T) -> VkResult { unsafe { if to.is_null() { *n = v.len() as u32; return OK; } let k = (*n as usize).min(v.len()); to.copy_from_nonoverlapping(v.as_ptr(), k); *n = k as u32; if k < v.len() { VK_INCOMPLETE } else { OK } } }
extern "C" fn devices(_: VkInstance, n: *mut u32, to: *mut VkPhysicalDevice) -> VkResult { unsafe { give(&[VkPhysicalDevice(1)], n, to) } }
extern "C" fn no_extensions(_: VkPhysicalDevice, _: *const c_char, n: *mut u32, _: *mut VkExtensionProperties) -> VkResult { unsafe { *n = 0; } OK }
extern "C" fn properties(_: VkPhysicalDevice, to: *mut VkPhysicalDeviceProperties) {
    let m = me(); let p = unsafe { &mut *to }; *p = Default::default(); p.apiVersion = 1 << 22 | 3 << 12; p.vendorID = 0x106b; p.deviceType = if m.chip { VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU } else { VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU };
    let n = m.name(); for (o, c) in p.deviceName[..255].iter_mut().zip(n.bytes()) { *o = c as c_char; } let l = &mut p.limits; l.maxImageDimension2D = 16384; l.maxSamplerAnisotropy = 16.0; l.timestampPeriod = 1.0; l.framebufferColorSampleCounts = m.counts(); l.framebufferDepthSampleCounts = l.framebufferColorSampleCounts;
}
extern "C" fn memory_properties(_: VkPhysicalDevice, to: *mut VkPhysicalDeviceMemoryProperties) {
    let m = unsafe { &mut *to }; *m = Default::default(); m.memoryTypeCount = 2; m.memoryHeapCount = 2; m.memoryTypes[0] = VkMemoryType { propertyFlags: VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT, heapIndex: 0 }; m.memoryTypes[1] = VkMemoryType { propertyFlags: VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT | VK_MEMORY_PROPERTY_HOST_CACHED_BIT, heapIndex: 1 };
    m.memoryHeaps[0] = VkMemoryHeap { size: msg!(me().device, "recommendedMaxWorkingSetSize" => u64), flags: 1 }; m.memoryHeaps[1] = VkMemoryHeap { size: 4 << 30, flags: 0 };
}
extern "C" fn families(_: VkPhysicalDevice, n: *mut u32, to: *mut VkQueueFamilyProperties2) { unsafe { *n = 1; if !to.is_null() { (*to).queueFamilyProperties = VkQueueFamilyProperties { queueFlags: 7, queueCount: 2, timestampValidBits: 64, ..Default::default() }; } } }
extern "C" fn format_properties(_: VkPhysicalDevice, _: VkFormat, to: *mut VkFormatProperties) { unsafe { *to = VkFormatProperties { linearTilingFeatures: 0, optimalTilingFeatures: !0, bufferFeatures: 0 }; } }
extern "C" fn image_properties(_: VkPhysicalDevice, _: VkFormat, _: VkImageType, _: VkImageTiling, _: VkImageUsageFlags, _: VkImageCreateFlags, to: *mut VkImageFormatProperties) -> VkResult { let p = unsafe { &mut *to }; *p = Default::default(); p.sampleCounts = me().counts(); OK }
extern "C" fn create_device(_: VkPhysicalDevice, _: *const VkDeviceCreateInfo, _: Calls, to: *mut VkDevice) -> VkResult { let m = me(); eprintln!("[metal] {}, Metal 3{}{}", m.name(), if m.chip { ", memory shared with the processor" } else { "" }, if m.dynamic() { ", Dynamic Caching" } else { "" }); unsafe { *to = VkDevice(1); } OK }
extern "C" fn queue(_: VkDevice, _: u32, i: u32, to: *mut VkQueue) { unsafe { *to = VkQueue(1 + i.min(1) as u64); } }
fn line(q: VkQueue) -> &'static Line { &me().queues[(q.0 - 1) as usize] }
extern "C" fn queue_idle(q: VkQueue) -> VkResult { line(q).rest(); OK }
extern "C" fn device_idle(_: VkDevice) -> VkResult { for l in &me().queues { l.rest(); } OK }
// --- memory, buffers, pictures
extern "C" fn allocate(_: VkDevice, i: *const VkMemoryAllocateInfo, _: Calls, to: *mut VkDeviceMemory) -> VkResult { unsafe { *to = VkDeviceMemory(boxed(Memory { shared: (*i).memoryTypeIndex == 1, bound: NIL })); } OK }
extern "C" fn free_memory(_: VkDevice, m: VkDeviceMemory, _: Calls) { unsafe { free::<Memory>(m.0); } }
extern "C" fn map(_: VkDevice, m: VkDeviceMemory, _: u64, _: u64, _: u32, to: *mut *mut c_void) -> VkResult { let m: &mut Memory = at(m.0); if m.bound.is_null() { return VK_ERROR_MEMORY_MAP_FAILED; } unsafe { *to = msg!(m.bound, "contents" => *mut c_void); } OK }
extern "C" fn create_buffer(_: VkDevice, i: *const VkBufferCreateInfo, _: Calls, to: *mut VkBuffer) -> VkResult { unsafe { *to = VkBuffer(boxed(Holder { buffer: NIL, size: (*i).size })); } OK }
extern "C" fn buffer_needs(_: VkDevice, b: VkBuffer, to: *mut VkMemoryRequirements) { let b: &mut Holder = at(b.0); unsafe { *to = VkMemoryRequirements { size: b.size.next_multiple_of(256), alignment: 256, memoryTypeBits: 3 }; } }
extern "C" fn bind_buffer(_: VkDevice, b: VkBuffer, m: VkDeviceMemory, _: u64) -> VkResult { let (b, m): (&mut Holder, &mut Memory) = (at(b.0), at(m.0)); b.buffer = msg!(me().device, "newBufferWithLength:options:", usize = b.size.max(16) as usize, usize = if m.shared { 0 } else { 0x20 } => Id); m.bound = b.buffer; if b.buffer.is_null() { VK_ERROR_OUT_OF_DEVICE_MEMORY } else { OK } }
extern "C" fn destroy_buffer(_: VkDevice, b: VkBuffer, _: Calls) { if let Some(b) = unsafe { free::<Holder>(b.0) } { drop_it(b.buffer); } }
extern "C" fn create_image(_: VkDevice, i: *const VkImageCreateInfo, _: Calls, to: *mut VkImage) -> VkResult {
    let i = unsafe { &*i }; let (f, bytes) = format(i.format); if f == 0 { eprintln!("[metal] picture format {}", i.format); return VK_ERROR_FORMAT_NOT_SUPPORTED; } let u = i.usage; let use_ = 1 | if u & VK_IMAGE_USAGE_STORAGE_BIT != 0 { 6 } else { 0 } | if u & (VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT) != 0 || (u & VK_IMAGE_USAGE_TRANSFER_DST_BIT != 0 && i.mipLevels == 1) { 4 } else { 0 }; // wiping is a pass, there
    let d = msg!(msg!(class!("MTLTextureDescriptor"), "alloc" => Id), "init" => Id); msg!(d, "setTextureType:", usize = if i.samples > 1 { 4 } else { 2 }); msg!(d, "setPixelFormat:", usize = f); msg!(d, "setWidth:", usize = i.extent.width as usize); msg!(d, "setHeight:", usize = i.extent.height as usize); msg!(d, "setMipmapLevelCount:", usize = i.mipLevels as usize); msg!(d, "setSampleCount:", usize = i.samples as usize); msg!(d, "setStorageMode:", usize = 2); msg!(d, "setUsage:", usize = use_);
    let texture = msg!(me().device, "newTextureWithDescriptor:", Id = d => Id); drop_it(d); if texture.is_null() { return VK_ERROR_OUT_OF_DEVICE_MEMORY; } unsafe { *to = VkImage(boxed(Picture { texture, format: f, bytes, w: i.extent.width, h: i.extent.height, mips: i.mipLevels, samples: i.samples })); } OK
}
extern "C" fn image_needs(_: VkDevice, i: VkImage, to: *mut VkMemoryRequirements) { let i: &mut Picture = at(i.0); let n = i.w as u64 * i.h as u64 * i.bytes * i.samples as u64; unsafe { *to = VkMemoryRequirements { size: (if i.mips > 1 { n * 4 / 3 } else { n }).next_multiple_of(256), alignment: 256, memoryTypeBits: 1 }; } }
extern "C" fn destroy_image(_: VkDevice, i: VkImage, _: Calls) { if let Some(i) = unsafe { free::<Picture>(i.0) } { drop_it(i.texture); } }
extern "C" fn create_view(_: VkDevice, i: *const VkImageViewCreateInfo, _: Calls, to: *mut VkImageView) -> VkResult {
    let i = unsafe { &*i }; let p: &mut Picture = at(i.image.0); let r = &i.subresourceRange; let whole = r.baseMipLevel == 0 && (r.levelCount == p.mips || r.levelCount == !0); let own = if whole { NIL } else { msg!(p.texture, "newTextureViewWithPixelFormat:textureType:levels:slices:", usize = p.format, usize = if p.samples > 1 { 4 } else { 2 }, Span = Span { at: r.baseMipLevel as usize, n: r.levelCount as usize }, Span = Span { at: 0, n: 1 } => Id) };
    unsafe { *to = VkImageView(boxed(Seen { picture: p, own })); } OK
}
extern "C" fn destroy_view(_: VkDevice, v: VkImageView, _: Calls) { if let Some(v) = unsafe { free::<Seen>(v.0) } { drop_it(v.own); } }
extern "C" fn create_sampler(_: VkDevice, i: *const VkSamplerCreateInfo, _: Calls, to: *mut VkSampler) -> VkResult {
    let i = unsafe { &*i }; let d = msg!(msg!(class!("MTLSamplerDescriptor"), "alloc" => Id), "init" => Id); let way = |m: VkSamplerAddressMode| match m { VK_SAMPLER_ADDRESS_MODE_REPEAT => 2usize, _ => 0 };
    msg!(d, "setMinFilter:", usize = i.minFilter as usize); msg!(d, "setMagFilter:", usize = i.magFilter as usize); msg!(d, "setMipFilter:", usize = i.mipmapMode as usize + 1); msg!(d, "setSAddressMode:", usize = way(i.addressModeU)); msg!(d, "setTAddressMode:", usize = way(i.addressModeV)); msg!(d, "setLodMinClamp:", f32 = i.minLod); msg!(d, "setLodMaxClamp:", f32 = i.maxLod); msg!(d, "setMaxAnisotropy:", usize = if i.anisotropyEnable != 0 { i.maxAnisotropy.clamp(1.0, 16.0) as usize } else { 1 });
    let s = msg!(me().device, "newSamplerStateWithDescriptor:", Id = d => Id); drop_it(d); unsafe { *to = VkSampler(s as u64); } OK
}
extern "C" fn destroy_sampler(_: VkDevice, s: VkSampler, _: Calls) { drop_it(s.0 as Id); }
// --- shaders and pipelines
extern "C" fn create_module(_: VkDevice, i: *const VkShaderModuleCreateInfo, _: Calls, to: *mut VkShaderModule) -> VkResult { let code = unsafe { std::slice::from_raw_parts((*i).pCode.cast::<u8>(), (*i).codeSize) }; let Some(s) = SHADERS.iter().find(|s| s.0 == code) else { return FAILED }; unsafe { *to = VkShaderModule(boxed(Module { name: s.1 })); } OK }
extern "C" fn destroy_module(_: VkDevice, m: VkShaderModule, _: Calls) { unsafe { free::<Module>(m.0); } }
extern "C" fn destroy_pipeline(_: VkDevice, p: VkPipeline, _: Calls) { if let Some(p) = unsafe { free::<Pipe>(p.0) } { drop_it(p.state); } }
/// Metal's number of what a colour is multiplied by.
fn factor(f: VkBlendFactor) -> usize { [0, 1, 2, 3, 6, 7, 4, 5, 8, 9, 11, 12, 13, 14, 10, 15, 16, 17, 18][f as usize] }
#[allow(clippy::too_many_arguments)]
fn pipeline(m: &Metal, vs: &str, fs: &str, samples: i32, color: usize, depth: usize, count: usize, input: Option<&VkPipelineVertexInputStateCreateInfo>, blend: Option<&VkPipelineColorBlendAttachmentState>) -> Option<Id> {
    let _p = Pool::new(); let f = [m.function(vs, samples)?, m.function(fs, samples)?]; let d = msg!(msg!(class!("MTLRenderPipelineDescriptor"), "alloc" => Id), "init" => Id); msg!(d, "setVertexFunction:", Id = f[0]); msg!(d, "setFragmentFunction:", Id = f[1]); for f in f { drop_it(f); }
    msg!(d, "setRasterSampleCount:", usize = count); if depth != 0 { msg!(d, "setDepthAttachmentPixelFormat:", usize = depth); } let a = msg!(msg!(d, "colorAttachments" => Id), "objectAtIndexedSubscript:", usize = 0 => Id); msg!(a, "setPixelFormat:", usize = color);
    if let Some(b) = blend {
        let k = b.colorWriteMask; msg!(a, "setWriteMask:", usize = ((k & 1) << 3 | (k & 2) << 1 | (k & 4) >> 1 | (k & 8) >> 3) as usize); // red first there, last here
        if b.blendEnable != 0 { msg!(a, "setBlendingEnabled:", i8 = 1); msg!(a, "setSourceRGBBlendFactor:", usize = factor(b.srcColorBlendFactor)); msg!(a, "setDestinationRGBBlendFactor:", usize = factor(b.dstColorBlendFactor)); msg!(a, "setRgbBlendOperation:", usize = b.colorBlendOp as usize); msg!(a, "setSourceAlphaBlendFactor:", usize = factor(b.srcAlphaBlendFactor)); msg!(a, "setDestinationAlphaBlendFactor:", usize = factor(b.dstAlphaBlendFactor)); msg!(a, "setAlphaBlendOperation:", usize = b.alphaBlendOp as usize); }
    }
    if let Some(i) = input && i.vertexAttributeDescriptionCount > 0 {
        let v = msg!(class!("MTLVertexDescriptor"), "vertexDescriptor" => Id); let (l, t) = (msg!(v, "layouts" => Id), msg!(v, "attributes" => Id)); let (bindings, attributes) = unsafe { (std::slice::from_raw_parts(i.pVertexBindingDescriptions, i.vertexBindingDescriptionCount as usize), std::slice::from_raw_parts(i.pVertexAttributeDescriptions, i.vertexAttributeDescriptionCount as usize)) };
        for b in bindings { msg!(msg!(l, "objectAtIndexedSubscript:", usize = b.binding as usize => Id), "setStride:", usize = b.stride as usize); }
        for x in attributes { let o = msg!(t, "objectAtIndexedSubscript:", usize = x.location as usize => Id); msg!(o, "setFormat:", usize = match x.format { VK_FORMAT_R32_SFLOAT => 28, VK_FORMAT_R32G32_SFLOAT => 29, VK_FORMAT_R32G32B32_SFLOAT => 30, VK_FORMAT_R32G32B32A32_SFLOAT => 31, VK_FORMAT_R8G8B8A8_UNORM => 9, f => { eprintln!("[metal] corner format {f}"); return None; } }); msg!(o, "setOffset:", usize = x.offset as usize); msg!(o, "setBufferIndex:", usize = x.binding as usize); }
        msg!(d, "setVertexDescriptor:", Id = v);
    }
    let mut e = NIL; let s = msg!(m.device, "newRenderPipelineStateWithDescriptor:error:", Id = d, *mut Id = &mut e => Id); drop_it(d); if s.is_null() { eprintln!("[metal] {vs} and {fs}: {}", said(e)); return None; } Some(s)
}
extern "C" fn create_pipelines(_: VkDevice, _: VkPipelineCache, n: u32, i: *const VkGraphicsPipelineCreateInfo, _: Calls, to: *mut VkPipeline) -> VkResult {
    for k in 0..n as usize {
        let i = unsafe { &*i.add(k) }; let st = unsafe { std::slice::from_raw_parts(i.pStages, 2) }; let r = unsafe { &*i.pNext.cast::<VkPipelineRenderingCreateInfo>() }; let name = |k: usize| at::<Module>(st[k].module.0).name; let known = st[1].pSpecializationInfo; let samples = if known.is_null() { 1 } else { unsafe { *(*known).pData.cast::<i32>() } };
        let color = format(unsafe { *r.pColorAttachmentFormats }).0; let depth = if r.depthAttachmentFormat == VK_FORMAT_UNDEFINED { 0 } else { format(r.depthAttachmentFormat).0 }; let (input, count, blend) = unsafe { (&*i.pVertexInputState, (*i.pMultisampleState).rasterizationSamples as usize, &*(*i.pColorBlendState).pAttachments) };
        let Some(state) = pipeline(me(), name(0), name(1), samples, color, depth, count, Some(input), Some(blend)) else { return FAILED }; unsafe { *to.add(k) = VkPipeline(boxed(Pipe { state })); }
    } OK
}
extern "C" fn create_computes(_: VkDevice, _: VkPipelineCache, n: u32, i: *const VkComputePipelineCreateInfo, _: Calls, to: *mut VkPipeline) -> VkResult {
    let _p = Pool::new(); for k in 0..n as usize { let Some(f) = me().function(at::<Module>(unsafe { (*i.add(k)).stage.module.0 }).name, 1) else { return FAILED }; let mut e = NIL; let state = msg!(me().device, "newComputePipelineStateWithFunction:error:", Id = f, *mut Id = &mut e => Id); drop_it(f); if state.is_null() { eprintln!("[metal] {}", said(e)); return FAILED; } unsafe { *to.add(k) = VkPipeline(boxed(Pipe { state })); } } OK
}
/// Things Metal has no need of: one name does for all.
extern "C" fn create_nothing(_: VkDevice, _: *const c_void, _: Calls, to: *mut u64) -> VkResult { unsafe { *to = 1; } OK }
extern "C" fn cache_data(_: VkDevice, _: VkPipelineCache, n: *mut usize, _: *mut c_void) -> VkResult { unsafe { *n = 0; } OK } // the system keeps the compiled shaders itself
// --- what tells that something is done
extern "C" fn create_event(_: VkDevice, _: *const c_void, _: Calls, to: *mut u64) -> VkResult { unsafe { *to = boxed(Event { event: msg!(me().device, "newSharedEvent" => Id), at: AtomicU64::new(0) }); } OK }
/// The simple kind only links the window's pictures to the work, which Metal does by itself: only the kind that counts is real.
extern "C" fn create_semaphore(d: VkDevice, i: *const VkSemaphoreCreateInfo, c: Calls, to: *mut VkSemaphore) -> VkResult { let mut v = 0; if !unsafe { (*i).pNext }.is_null() { create_event(d, null(), c, &mut v); } unsafe { *to = VkSemaphore(v); } OK }
extern "C" fn destroy_event(_: VkDevice, e: u64, _: Calls) { if let Some(e) = unsafe { free::<Event>(e) } { drop_it(e.event); } }
fn reached(e: Id) -> u64 { msg!(e, "signaledValue" => u64) }
fn wait_for(e: Id, v: u64, ns: u64) -> VkResult { if reached(e) >= v { return OK; } if msg!(e, "waitUntilSignaledValue:timeoutMS:", u64 = v, u64 = (ns / 1_000_000).clamp(1, 1 << 30) => i8) != 0 { OK } else { VK_TIMEOUT } }
extern "C" fn semaphore_value(_: VkDevice, s: VkSemaphore, to: *mut u64) -> VkResult { unsafe { *to = reached(at::<Event>(s.0).event); } OK }
extern "C" fn wait_semaphores(_: VkDevice, i: *const VkSemaphoreWaitInfo, ns: u64) -> VkResult { let i = unsafe { &*i }; for k in 0..i.semaphoreCount as usize { let (s, v) = unsafe { (*i.pSemaphores.add(k), *i.pValues.add(k)) }; let r = wait_for(at::<Event>(s.0).event, v, ns); if r != OK { return r; } } OK }
extern "C" fn wait_fences(_: VkDevice, n: u32, f: *const VkFence, _: u32, ns: u64) -> VkResult { for k in 0..n as usize { let e: &mut Event = at(unsafe { (*f.add(k)).0 }); let r = wait_for(e.event, e.at.load(Acquire), ns); if r != OK { for l in &me().queues { let b = *l.last.hold() as Id; if !b.is_null() { complain(b); } } return r; } } OK }
extern "C" fn fence_status(_: VkDevice, f: VkFence) -> VkResult { let e: &mut Event = at(f.0); if reached(e.event) >= e.at.load(Acquire) { OK } else { VK_NOT_READY } }
extern "C" fn submit(q: VkQueue, n: u32, s: *const VkSubmitInfo2, fence: VkFence) -> VkResult {
    let _p = Pool::new(); let l = line(q); let extra = || msg!(l.queue, "commandBuffer" => Id);
    for k in 0..n as usize {
        let s = unsafe { &*s.add(k) }; let part = |p: *const VkSemaphoreSubmitInfo, n: u32| (0..n as usize).map(move |i| unsafe { &*p.add(i) }).filter(|x| x.semaphore.0 != 0);
        let mut before = NIL; for w in part(s.pWaitSemaphoreInfos, s.waitSemaphoreInfoCount) { if before.is_null() { before = extra(); } msg!(before, "encodeWaitForEvent:value:", Id = at::<Event>(w.semaphore.0).event, u64 = w.value); } if !before.is_null() { l.commit(before); }
        let mut all: Vec<Id> = (0..s.commandBufferInfoCount as usize).map(|i| { let o: &mut Orders = at(unsafe { (*s.pCommandBufferInfos.add(i)).commandBuffer.0 }); o.close(); o.buffer }).collect(); if all.is_empty() { all.push(extra()); } let last = *all.last().unwrap();
        for w in part(s.pSignalSemaphoreInfos, s.signalSemaphoreInfoCount) { msg!(last, "encodeSignalEvent:value:", Id = at::<Event>(w.semaphore.0).event, u64 = w.value); }
        if fence.0 != 0 && k + 1 == n as usize { let f: &mut Event = at(fence.0); let v = f.at.fetch_add(1, AcqRel) + 1; msg!(last, "encodeSignalEvent:value:", Id = f.event, u64 = v); } for b in all { l.commit(b); }
    } OK
}
extern "C" fn create_times(_: VkDevice, i: *const VkQueryPoolCreateInfo, _: Calls, to: *mut VkQueryPool) -> VkResult { unsafe { *to = VkQueryPool(boxed(Times { slots: Mutex::new(vec![(0, false); (*i).queryCount as usize]) })); } OK }
extern "C" fn destroy_times(_: VkDevice, p: VkQueryPool, _: Calls) { if let Some(t) = unsafe { free::<Times>(p.0) } { for s in t.slots.hold().iter() { drop_it(s.0 as Id); } } }
extern "C" fn note_time(c: VkCommandBuffer, stage: VkPipelineStageFlagBits, p: VkQueryPool, i: u32) { let o: &mut Orders = at(c.0); let mut s = at::<Times>(p.0).slots.hold(); drop_it(s[i as usize].0 as Id); s[i as usize] = (keep(o.buffer) as usize, stage != VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT); }
extern "C" fn read_times(_: VkDevice, p: VkQueryPool, from: u32, n: u32, _: usize, to: *mut c_void, step: u64, _: u32) -> VkResult {
    let s = at::<Times>(p.0).slots.hold(); for k in 0..n as usize { let (b, end) = s[from as usize + k]; let b = b as Id; if b.is_null() || msg!(b, "status" => usize) < 4 { return VK_NOT_READY; } let t = if end { msg!(b, "GPUEndTime" => f64) } else { msg!(b, "GPUStartTime" => f64) }; unsafe { *to.byte_add(k * step as usize).cast::<u64>() = (t * 1e9) as u64; } } OK
}
// --- recording
extern "C" fn create_pool(_: VkDevice, i: *const VkCommandPoolCreateInfo, _: Calls, to: *mut VkCommandPool) -> VkResult { unsafe { *to = VkCommandPool(boxed(Commands { all: vec![], line: ((*i).flags & ON_SCREEN != 0) as usize })); } OK }
extern "C" fn destroy_pool(_: VkDevice, p: VkCommandPool, _: Calls) { if let Some(p) = unsafe { free::<Commands>(p.0) } { for o in p.all { unsafe { Box::from_raw(o) }.stop(); } } }
extern "C" fn create_orders(_: VkDevice, i: *const VkCommandBufferAllocateInfo, to: *mut VkCommandBuffer) -> VkResult { let i = unsafe { &*i }; let p: &mut Commands = at(i.commandPool.0); for k in 0..i.commandBufferCount as usize { let o = Box::into_raw(Box::new(Orders::new(p.line))); p.all.push(o); unsafe { *to.add(k) = VkCommandBuffer(o as u64); } } OK }
extern "C" fn reset_pool(_: VkDevice, p: VkCommandPool, _: u32) -> VkResult { for o in &at::<Commands>(p.0).all { unsafe { (**o).stop(); } } OK }
extern "C" fn reset_orders(c: VkCommandBuffer, _: u32) -> VkResult { at::<Orders>(c.0).stop(); OK }
extern "C" fn begin(c: VkCommandBuffer, _: *const VkCommandBufferBeginInfo) -> VkResult { at::<Orders>(c.0).start(); OK }
extern "C" fn end(c: VkCommandBuffer) -> VkResult { at::<Orders>(c.0).close(); OK }
extern "C" fn barrier(c: VkCommandBuffer, _: *const VkDependencyInfo) { let o: &mut Orders = at(c.0); if o.kind == Kind::Compute { o.close(); } } // Metal watches over the others
extern "C" fn begin_rendering(c: VkCommandBuffer, r: *const VkRenderingInfo) {
    let r = unsafe { &*r }; let a = unsafe { &*r.pColorAttachments }; let v = seen(a.imageView); let p = unsafe { &*v.picture }; let depth = if r.pDepthAttachment.is_null() { NIL } else { seen(unsafe { (*r.pDepthAttachment).imageView }).texture() };
    let clear = (a.loadOp == VK_ATTACHMENT_LOAD_OP_CLEAR).then(|| unsafe { a.clearValue.color.float32 }.map(|v| v as f64)); at::<Orders>(c.0).draws([v.texture(), depth], [p.w, p.h], clear);
}
extern "C" fn end_rendering(_: VkCommandBuffer) {} // the next thing to do ends it, unless it draws on the same picture
extern "C" fn set_view(c: VkCommandBuffer, _: u32, _: u32, v: *const VkViewport) { let v = unsafe { &*v }; let o: &mut Orders = at(c.0); o.view = [v.x, v.y, v.width, v.height, v.minDepth, v.maxDepth].map(|x| x as f64); o.stale |= VIEW; }
extern "C" fn set_cut(c: VkCommandBuffer, _: u32, _: u32, r: *const VkRect2D) { let r = unsafe { &*r }; let o: &mut Orders = at(c.0); let k = Cut { x: r.offset.x.max(0) as usize, y: r.offset.y.max(0) as usize, w: (r.extent.width as i64 + r.offset.x.min(0) as i64).max(0) as usize, h: (r.extent.height as i64 + r.offset.y.min(0) as i64).max(0) as usize }; if k != o.cut { o.cut = k; o.stale |= CUT; } }
extern "C" fn set_write(c: VkCommandBuffer, on: u32) { let o: &mut Orders = at(c.0); if o.write != (on != 0) { o.write = on != 0; o.stale |= DEPTH; } }
extern "C" fn set_compare(c: VkCommandBuffer, k: VkCompareOp) { let o: &mut Orders = at(c.0); if o.compare != k as u32 { o.compare = k as u32; o.stale |= DEPTH; } }
extern "C" fn bind_pipeline(c: VkCommandBuffer, _: VkPipelineBindPoint, p: VkPipeline) { let o: &mut Orders = at(c.0); let p = *at::<Pipe>(p.0); if p.state != o.pipe.state { o.pipe = p; o.stale |= PIPE; } }
extern "C" fn numbers(c: VkCommandBuffer, _: VkPipelineLayout, _: u32, from: u32, n: u32, d: *const c_void) { let o: &mut Orders = at(c.0); let (from, n) = (from as usize, n as usize); unsafe { o.numbers[from..from + n].copy_from_slice(std::slice::from_raw_parts(d.cast(), n)); } o.numbers_n = from + n; o.stale |= NUMBERS; }
extern "C" fn sources(c: VkCommandBuffer, _: VkPipelineBindPoint, _: VkPipelineLayout, _: u32, n: u32, w: *const VkWriteDescriptorSet) {
    let o: &mut Orders = at(c.0); for k in 0..n as usize { let w = unsafe { &*w.add(k) }; let i = w.dstBinding as usize; if w.descriptorType == VK_DESCRIPTOR_TYPE_STORAGE_BUFFER { o.sources[i] = at::<Holder>(unsafe { (*w.pBufferInfo).buffer.0 }).buffer; } else { let s = unsafe { &*w.pImageInfo }; o.texture[i] = seen(s.imageView).texture(); o.sampler[i] = s.sampler.0 as Id; } } o.stale |= SOURCES;
}
extern "C" fn corners(c: VkCommandBuffer, first: u32, n: u32, b: *const VkBuffer, from: *const u64) { let o: &mut Orders = at(c.0); for k in 0..n as usize { let (b, at_) = unsafe { (*b.add(k), *from.add(k)) }; o.corners[first as usize + k] = (at::<Holder>(b.0).buffer, at_ as usize); } o.stale |= CORNERS; }
extern "C" fn order(c: VkCommandBuffer, b: VkBuffer, from: u64, t: VkIndexType) { at::<Orders>(c.0).order = (at::<Holder>(b.0).buffer, from as usize, (t == VK_INDEX_TYPE_UINT32) as usize); }
extern "C" fn draw(c: VkCommandBuffer, n: u32, _: u32, first: u32, _: u32) { let o: &mut Orders = at(c.0); if n > 0 && o.ready() { msg!(o.coder, "drawPrimitives:vertexStart:vertexCount:", usize = 3, usize = first as usize, usize = n as usize); } }
extern "C" fn draw_order(c: VkCommandBuffer, n: u32, _: u32, first: u32, _: i32, _: u32) { let o: &mut Orders = at(c.0); if n > 0 && o.ready() { let (b, from, wide) = o.order; msg!(o.coder, "drawIndexedPrimitives:indexCount:indexType:indexBuffer:indexBufferOffset:", usize = 3, usize = n as usize, usize = wide, Id = b, usize = from + first as usize * (2 << wide)); } }
extern "C" fn dispatch(c: VkCommandBuffer, x: u32, y: u32, z: u32) {
    let o: &mut Orders = at(c.0); if o.kind != Kind::Compute { o.close(); let _p = Pool::new(); let e = msg!(o.buffer, "computeCommandEncoderWithDispatchType:", usize = 1 => Id); o.open(Kind::Compute, e); } let (e, s) = (o.coder, std::mem::take(&mut o.stale)); // several at once: Vulkan's manners, with a barrier where it matters
    if s & PIPE != 0 { msg!(e, "setComputePipelineState:", Id = o.pipe.state); } if s & SOURCES != 0 { for i in 0..2 { if !o.sources[i].is_null() { msg!(e, "setBuffer:offset:atIndex:", Id = o.sources[i], usize = 0, usize = i); } } } if s & NUMBERS != 0 { msg!(e, "setBytes:length:atIndex:", *const c_void = o.numbers.as_ptr().cast(), usize = o.numbers_n, usize = PUSH); }
    msg!(e, "dispatchThreadgroups:threadsPerThreadgroup:", Size = Size { w: x as usize, h: y as usize, d: z as usize }, Size = Size { w: 8, h: 8, d: 1 });
}
extern "C" fn clear_color(c: VkCommandBuffer, i: VkImage, _: VkImageLayout, v: *const VkClearColorValue, _: u32, _: *const VkImageSubresourceRange) { at::<Orders>(c.0).wipe([at::<Picture>(i.0).texture, NIL], unsafe { (*v).float32 }.map(|v| v as f64), 0.0); }
extern "C" fn clear_depth(c: VkCommandBuffer, i: VkImage, _: VkImageLayout, v: *const VkClearDepthStencilValue, _: u32, _: *const VkImageSubresourceRange) { at::<Orders>(c.0).wipe([NIL, at::<Picture>(i.0).texture], [0.0; 4], unsafe { (*v).depth } as f64); }
extern "C" fn copy_buffer(c: VkCommandBuffer, a: VkBuffer, b: VkBuffer, n: u32, r: *const VkBufferCopy) { let e = at::<Orders>(c.0).copies(); for k in 0..n as usize { let r = unsafe { &*r.add(k) }; msg!(e, "copyFromBuffer:sourceOffset:toBuffer:destinationOffset:size:", Id = at::<Holder>(a.0).buffer, usize = r.srcOffset as usize, Id = at::<Holder>(b.0).buffer, usize = r.dstOffset as usize, usize = r.size as usize); } }
fn place(o: VkOffset3D) -> Place { Place { x: o.x as usize, y: o.y as usize, z: 0 } }
fn size(e: VkExtent3D) -> Size { Size { w: e.width as usize, h: e.height as usize, d: 1 } }
/// Bytes from one line to the next, where the numbers lie in a buffer.
fn pitch(p: &Picture, r: &VkBufferImageCopy) -> usize { (if r.bufferRowLength != 0 { r.bufferRowLength } else { r.imageExtent.width }) as usize * p.bytes as usize }
extern "C" fn copy_in(c: VkCommandBuffer, b: VkBuffer, i: VkImage, _: VkImageLayout, n: u32, r: *const VkBufferImageCopy) {
    let e = at::<Orders>(c.0).copies(); let p: &mut Picture = at(i.0); for k in 0..n as usize { let r = unsafe { &*r.add(k) }; let line = pitch(p, r); msg!(e, "copyFromBuffer:sourceOffset:sourceBytesPerRow:sourceBytesPerImage:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:", Id = at::<Holder>(b.0).buffer, usize = r.bufferOffset as usize, usize = line, usize = line * r.imageExtent.height as usize, Size = size(r.imageExtent), Id = p.texture, usize = 0, usize = r.imageSubresource.mipLevel as usize, Place = place(r.imageOffset)); }
}
extern "C" fn copy_out(c: VkCommandBuffer, i: VkImage, _: VkImageLayout, b: VkBuffer, n: u32, r: *const VkBufferImageCopy) {
    let e = at::<Orders>(c.0).copies(); let p: &mut Picture = at(i.0); for k in 0..n as usize { let r = unsafe { &*r.add(k) }; let line = pitch(p, r); msg!(e, "copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toBuffer:destinationOffset:destinationBytesPerRow:destinationBytesPerImage:", Id = p.texture, usize = 0, usize = r.imageSubresource.mipLevel as usize, Place = place(r.imageOffset), Size = size(r.imageExtent), Id = at::<Holder>(b.0).buffer, usize = r.bufferOffset as usize, usize = line, usize = line * r.imageExtent.height as usize); }
}
extern "C" fn copy_image(c: VkCommandBuffer, a: VkImage, _: VkImageLayout, b: VkImage, _: VkImageLayout, n: u32, r: *const VkImageCopy) {
    let o: &mut Orders = at(c.0); for k in 0..n as usize { let r = unsafe { &*r.add(k) }; if r.extent.width == 0 || r.extent.height == 0 { continue; } let e = o.copies(); msg!(e, "copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:", Id = at::<Picture>(a.0).texture, usize = 0, usize = r.srcSubresource.mipLevel as usize, Place = place(r.srcOffset), Size = size(r.extent), Id = at::<Picture>(b.0).texture, usize = 0, usize = r.dstSubresource.mipLevel as usize, Place = place(r.dstOffset)); }
}
/// Metal makes the average of the samples for whole pictures only: a drawing does it for a piece.
extern "C" fn resolve(c: VkCommandBuffer, a: VkImage, _: VkImageLayout, b: VkImage, _: VkImageLayout, n: u32, r: *const VkImageResolve) {
    let o: &mut Orders = at(c.0); let (from, to): (&mut Picture, &mut Picture) = (at(a.0), at(b.0)); let Some(pipe) = me().average(to.format) else { return }; o.draws([to.texture, NIL], [to.w, to.h], None); let e = o.coder;
    msg!(e, "setRenderPipelineState:", Id = pipe); msg!(e, "setDepthStencilState:", Id = me().depth(7, false)); msg!(e, "setViewport:", View6 = View6 { v: [0.0, 0.0, to.w as f64, to.h as f64, 0.0, 1.0] }); msg!(e, "setFragmentTexture:atIndex:", Id = from.texture, usize = 0);
    for k in 0..n as usize { let r = unsafe { &*r.add(k) }; let (x, y) = (r.dstOffset.x.max(0) as usize, r.dstOffset.y.max(0) as usize); let (w, h) = ((r.extent.width as usize).min((to.w as usize).saturating_sub(x)), (r.extent.height as usize).min((to.h as usize).saturating_sub(y))); if w == 0 || h == 0 { continue; } msg!(e, "setScissorRect:", Cut = Cut { x, y, w, h }); msg!(e, "drawPrimitives:vertexStart:vertexCount:", usize = 3, usize = 0, usize = 3); } o.stale = !0;
}
// --- the window
/// The colours the window's pictures are in: those of ordinary screens, or the same in proportion to their light, which may be brighter than white (macOS 10.11 and later).
fn paint_in(layer: Id, hdr: bool) {
    #[cfg(target_os = "macos")] { let c = super::window::colours(hdr); if !c.is_null() { msg!(layer, "setColorspace:", Id = c); } } msg!(layer, "setWantsExtendedDynamicRangeContent:", i8 = hdr as i8);
}
fn drawable_size(layer: Id) -> [u32; 2] { let s = msg!(layer, "drawableSize" => Pair); [s.x as u32, s.y as u32] }
extern "C" fn surface_support(_: VkPhysicalDevice, _: u32, _: VkSurfaceKHR, to: *mut u32) -> VkResult { unsafe { *to = 1; } OK }
extern "C" fn surface_facts(_: VkPhysicalDevice, s: VkSurfaceKHR, to: *mut VkSurfaceCapabilitiesKHR) -> VkResult { let [w, h] = drawable_size(s.0 as Id); let k = unsafe { &mut *to }; *k = Default::default(); k.minImageCount = 3; k.maxImageCount = 3; k.currentExtent = VkExtent2D { width: w, height: h }; k.currentTransform = VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR; OK }
extern "C" fn surface_formats(_: VkPhysicalDevice, _: VkSurfaceKHR, n: *mut u32, to: *mut VkSurfaceFormatKHR) -> VkResult { unsafe { give(&[VkSurfaceFormatKHR { format: VK_FORMAT_B8G8R8A8_UNORM, colorSpace: VK_COLOR_SPACE_SRGB_NONLINEAR_KHR }, VkSurfaceFormatKHR { format: VK_FORMAT_R16G16B16A16_SFLOAT, colorSpace: VK_COLOR_SPACE_EXTENDED_SRGB_LINEAR_EXT }], n, to) } }
extern "C" fn surface_modes(_: VkPhysicalDevice, _: VkSurfaceKHR, n: *mut u32, to: *mut VkPresentModeKHR) -> VkResult { unsafe { give(&[VK_PRESENT_MODE_FIFO_KHR, VK_PRESENT_MODE_IMMEDIATE_KHR], n, to) } }
extern "C" fn create_chain(_: VkDevice, i: *const VkSwapchainCreateInfoKHR, _: Calls, to: *mut VkSwapchainKHR) -> VkResult {
    let i = unsafe { &*i }; let layer = i.surface.0 as Id; let (f, bytes) = format(i.imageFormat); let (w, h) = (i.imageExtent.width, i.imageExtent.height); let _p = Pool::new(); msg!(layer, "setPixelFormat:", usize = f); msg!(layer, "setFramebufferOnly:", i8 = 1); let hdr = i.imageColorSpace == VK_COLOR_SPACE_EXTENDED_SRGB_LINEAR_EXT; paint_in(layer, hdr); msg!(layer, "setMaximumDrawableCount:", usize = 3); msg!(layer, "setDisplaySyncEnabled:", i8 = (i.presentMode != VK_PRESENT_MODE_IMMEDIATE_KHR) as i8);
    unsafe { *to = VkSwapchainKHR(boxed(Chain { layer, pictures: std::array::from_fn(|_| Box::into_raw(Box::new(Picture { texture: NIL, format: f, bytes, w, h, mips: 1, samples: 1 }))), drawable: [NIL; 3], at: 0, size: [w, h] })); } OK
}
extern "C" fn destroy_chain(_: VkDevice, c: VkSwapchainKHR, _: Calls) { if let Some(c) = unsafe { free::<Chain>(c.0) } { for d in c.drawable { drop_it(d); } for p in c.pictures { drop(unsafe { Box::from_raw(p) }); } } }
extern "C" fn chain_pictures(_: VkDevice, c: VkSwapchainKHR, n: *mut u32, to: *mut VkImage) -> VkResult { let c: &mut Chain = at(c.0); unsafe { give(&c.pictures.map(|p| VkImage(p as u64)), n, to) } }
extern "C" fn acquire(_: VkDevice, c: VkSwapchainKHR, _: u64, _: VkSemaphore, _: VkFence, to: *mut u32) -> VkResult {
    let c: &mut Chain = at(c.0); if drawable_size(c.layer) != c.size { return VK_ERROR_OUT_OF_DATE_KHR; } let _p = Pool::new(); let d = msg!(c.layer, "nextDrawable" => Id); if d.is_null() { return VK_TIMEOUT; } // hidden window
    let i = (c.at + 1) % 3; c.at = i; drop_it(c.drawable[i]); c.drawable[i] = keep(d); let t = msg!(d, "texture" => Id); unsafe { (*c.pictures[i]).texture = t; *to = i as u32; } if [msg!(t, "width" => usize) as u32, msg!(t, "height" => usize) as u32] != c.size { return VK_ERROR_OUT_OF_DATE_KHR; } OK
}
extern "C" fn present(q: VkQueue, p: *const VkPresentInfoKHR) -> VkResult {
    let p = unsafe { &*p }; let _p = Pool::new(); let l = line(q); for k in 0..p.swapchainCount as usize { let (c, i) = unsafe { (at::<Chain>((*p.pSwapchains.add(k)).0), *p.pImageIndices.add(k) as usize) }; let d = std::mem::replace(&mut c.drawable[i], NIL); if d.is_null() { continue; } let b = msg!(l.queue, "commandBuffer" => Id); msg!(b, "presentDrawable:", Id = d); l.commit(b); drop_it(d); } OK
}
extern "C" fn find(_: u64, n: *const c_char) -> *const c_void { function(unsafe { CStr::from_ptr(n) }.to_str().unwrap_or("")).map_or(null(), |p| p.cast_const()) }
/// Vulkan's functions by name, as its own library gives them.
pub fn function(name: &str) -> Option<*mut c_void> {
    macro_rules! table { ($($($n:literal)|+ => $f:expr),* $(,)?) => { match name { $($($n)|+ => $f as *mut c_void,)* _ => return None } }; }
    Some(table! {
        "vkGetInstanceProcAddr" => find, "vkGetDeviceProcAddr" => find, "vkCreateInstance" => create_instance, "vkDestroyInstance" => nothing, "vkCreateMetalSurface" | "vkCreateXcbSurfaceKHR" => create_surface, "vkDestroySurfaceKHR" => nothing, "vkEnumeratePhysicalDevices" => devices, "vkEnumerateDeviceExtensionProperties" => no_extensions,
        "vkGetPhysicalDeviceProperties" => properties, "vkGetPhysicalDeviceMemoryProperties" => memory_properties, "vkGetPhysicalDeviceQueueFamilyProperties2" => families, "vkGetPhysicalDeviceFormatProperties" => format_properties, "vkGetPhysicalDeviceImageFormatProperties" => image_properties, "vkCreateDevice" => create_device, "vkDestroyDevice" => nothing, "vkGetDeviceQueue" => queue, "vkQueueWaitIdle" => queue_idle, "vkDeviceWaitIdle" => device_idle,
        "vkAllocateMemory" => allocate, "vkFreeMemory" => free_memory, "vkMapMemory" => map, "vkCreateBuffer" => create_buffer, "vkGetBufferMemoryRequirements" => buffer_needs, "vkBindBufferMemory" => bind_buffer, "vkDestroyBuffer" => destroy_buffer, "vkCreateImage" => create_image, "vkGetImageMemoryRequirements" => image_needs, "vkBindImageMemory" => nothing, "vkDestroyImage" => destroy_image, "vkCreateImageView" => create_view, "vkDestroyImageView" => destroy_view, "vkCreateSampler" => create_sampler, "vkDestroySampler" => destroy_sampler,
        "vkCreateShaderModule" => create_module, "vkDestroyShaderModule" => destroy_module, "vkCreateGraphicsPipelines" => create_pipelines, "vkCreateComputePipelines" => create_computes, "vkDestroyPipeline" => destroy_pipeline, "vkCreatePipelineCache" => create_nothing, "vkDestroyPipelineCache" => nothing, "vkGetPipelineCacheData" => cache_data, "vkCreateDescriptorSetLayout" => create_nothing, "vkDestroyDescriptorSetLayout" => nothing, "vkCreatePipelineLayout" => create_nothing, "vkDestroyPipelineLayout" => nothing,
        "vkCreateFence" => create_event, "vkDestroyFence" => destroy_event, "vkResetFences" => nothing, "vkWaitForFences" => wait_fences, "vkGetFenceStatus" => fence_status, "vkCreateSemaphore" => create_semaphore, "vkDestroySemaphore" => destroy_event, "vkGetSemaphoreCounterValue" => semaphore_value, "vkWaitSemaphores" => wait_semaphores, "vkQueueSubmit2" => submit, "vkCreateQueryPool" => create_times, "vkDestroyQueryPool" => destroy_times, "vkCmdResetQueryPool" => nothing, "vkCmdWriteTimestamp" => note_time, "vkGetQueryPoolResults" => read_times,
        "vkCreateCommandPool" => create_pool, "vkDestroyCommandPool" => destroy_pool, "vkAllocateCommandBuffers" => create_orders, "vkResetCommandPool" => reset_pool, "vkResetCommandBuffer" => reset_orders, "vkBeginCommandBuffer" => begin, "vkEndCommandBuffer" => end, "vkCmdPipelineBarrier2" => barrier, "vkCmdBeginRendering" => begin_rendering, "vkCmdEndRendering" => end_rendering, "vkCmdSetViewport" => set_view, "vkCmdSetScissor" => set_cut, "vkCmdSetDepthWriteEnable" => set_write, "vkCmdSetDepthCompareOp" => set_compare,
        "vkCmdBindPipeline" => bind_pipeline, "vkCmdPushConstants" => numbers, "vkCmdPushDescriptorSetKHR" => sources, "vkCmdBindVertexBuffers" => corners, "vkCmdBindIndexBuffer" => order, "vkCmdDraw" => draw, "vkCmdDrawIndexed" => draw_order, "vkCmdDispatch" => dispatch, "vkCmdClearColorImage" => clear_color, "vkCmdClearDepthStencilImage" => clear_depth, "vkCmdCopyBuffer" => copy_buffer, "vkCmdCopyBufferToImage" => copy_in, "vkCmdCopyImageToBuffer" => copy_out, "vkCmdCopyImage" => copy_image, "vkCmdResolveImage" => resolve,
        "vkGetPhysicalDeviceSurfaceSupportKHR" => surface_support, "vkGetPhysicalDeviceSurfaceCapabilitiesKHR" => surface_facts, "vkGetPhysicalDeviceSurfaceFormatsKHR" => surface_formats, "vkGetPhysicalDeviceSurfacePresentModesKHR" => surface_modes, "vkCreateSwapchainKHR" => create_chain, "vkDestroySwapchainKHR" => destroy_chain, "vkGetSwapchainImagesKHR" => chain_pictures, "vkAcquireNextImageKHR" => acquire, "vkQueuePresentKHR" => present,
    })
}
