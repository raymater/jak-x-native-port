//! The high definition films, decoded by the video unit of the Mac: VideoToolbox, the system's own way to it. It gives each picture in the
//! computer's memory, from where the graphics processor takes it. Same manners as the decoder of the other systems (src/video/unit.rs).
use super::objc::*;
use crate::films::Kind;
use crate::video::{film::{KEPT, formats}, vk::*};
use crate::{class, library, msg};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::{Arc, OnceLock};
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct Time { value: i64, scale: i32, flags: u32, epoch: i64 }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct Extent { pub w: i32, pub h: i32 }
type Landed = extern "C" fn(*mut c_void, *mut c_void, i32, u32, Id, Time, Time);
#[repr(C)] pub struct Record { pub call: Landed, pub with: *mut c_void }
library!(Toolbox [c"/System/Library/Frameworks/VideoToolbox.framework/VideoToolbox"] {
    fn VTIsHardwareDecodeSupported(u32) -> u8;
    fn VTDecompressionSessionCreate(Id, Id, Id, Id, *const Record, *mut Id) -> i32;
    fn VTDecompressionSessionDecodeFrame(Id, Id, u32, *mut c_void, *mut u32) -> i32;
    fn VTDecompressionSessionWaitForAsynchronousFrames(Id) -> i32;
    fn VTDecompressionSessionInvalidate(Id);
});
library!(Media [c"/System/Library/Frameworks/CoreMedia.framework/CoreMedia"] {
    fn CMVideoFormatDescriptionCreateFromHEVCParameterSets(Id, usize, *const *const u8, *const usize, i32, Id, *mut Id) -> i32;
    fn CMVideoFormatDescriptionCreateFromH264ParameterSets(Id, usize, *const *const u8, *const usize, i32, *mut Id) -> i32;
    fn CMVideoFormatDescriptionGetDimensions(Id) -> Extent;
    fn CMBlockBufferCreateWithMemoryBlock(Id, *mut c_void, usize, Id, *const c_void, usize, usize, u32, *mut Id) -> i32;
    fn CMSampleBufferCreateReady(Id, Id, Id, isize, isize, *const c_void, isize, *const usize, *mut Id) -> i32;
});
library!(Points [c"/System/Library/Frameworks/CoreVideo.framework/CoreVideo"] {
    fn CVPixelBufferLockBaseAddress(Id, u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(Id, u64) -> i32;
    fn CVPixelBufferGetPixelFormatType(Id) -> u32;
    fn CVPixelBufferGetPlaneCount(Id) -> usize;
    fn CVPixelBufferGetWidthOfPlane(Id, usize) -> usize;
    fn CVPixelBufferGetHeightOfPlane(Id, usize) -> usize;
    fn CVPixelBufferGetBytesPerRowOfPlane(Id, usize) -> usize;
    fn CVPixelBufferGetBaseAddressOfPlane(Id, usize) -> *const u8;
});
library!(Base [c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation"] { fn CFRelease(Id); });
struct Parts { toolbox: Toolbox, media: Media, points: Points, base: Base, format_key: usize, fast_key: usize, no_allocator: usize }
unsafe impl Send for Parts {}
unsafe impl Sync for Parts {}
fn parts() -> Option<&'static Parts> {
    static P: OnceLock<Option<Parts>> = OnceLock::new(); P.get_or_init(|| { let known = |lib: &str, n: &str| { let k = constant(framework(lib), n) as usize; (k != 0).then_some(k) }; Some(Parts { toolbox: Toolbox::open()?, media: Media::open()?, points: Points::open()?, base: Base::open()?, format_key: known("CoreVideo", "kCVPixelBufferPixelFormatTypeKey")?, fast_key: known("VideoToolbox", "kVTVideoDecoderSpecification_EnableHardwareAcceleratedVideoDecoder")?, no_allocator: known("CoreFoundation", "kCFAllocatorNull")? }) }).as_ref()
}
/// The kind of video, and how its pictures are wanted: brightness and colour apart, in ten bits (at the top of sixteen) or in eight.
fn codes(k: Kind) -> (u32, u32) { let n = |t: &[u8; 4]| u32::from_be_bytes(*t); match k { Kind::H265 => (n(b"hvc1"), n(b"x420")), Kind::H264 => (n(b"avc1"), n(b"420v")) } }
/// The kinds of films this Mac decodes without tiring its processor.
pub fn able() -> Vec<Kind> { let Some(p) = parts() else { return vec![] }; Kind::ALL.into_iter().filter(|k| !(*k == Kind::H265 && crate::core::stop::env_on("PS2RT_NO_H265")) && unsafe { (p.toolbox.VTIsHardwareDecodeSupported)(codes(*k).0) } != 0).collect() }
/// Something of the system's, given back in the end.
struct Own(Id);
impl Drop for Own { fn drop(&mut self) { if !self.0.is_null() { unsafe { (parts().unwrap().base.CFRelease)(self.0); } } } }
fn well(r: i32, what: &str) -> Result<(), String> { if r == 0 { Ok(()) } else { Err(format!("{what} failed ({r})")) } }
/// The units of a video, without the marks between them.
fn units(d: &[u8]) -> Vec<&[u8]> {
    let mut marks = vec![]; let mut i = 0; while i + 3 <= d.len() { if d[i + 2] > 1 { i += 3; } else if d[i..i + 3] == [0, 0, 1] { marks.push(i + 3); i += 3; } else { i += 1; } } let ends: Vec<usize> = marks.iter().skip(1).map(|m| m - 3).chain([d.len()]).collect();
    marks.into_iter().zip(ends).map(|(a, b)| { let mut b = b; while b > a && d[b - 1] == 0 { b -= 1; } &d[a..b] }).filter(|u| u.len() > 2).collect()
}
/// What a video says of itself at its beginning.
pub struct Video { kind: Kind, description: Own, w: u32, h: u32 }
impl Video {
    pub fn read(d: &[u8], kind: Kind) -> Option<Video> {
        let p = parts()?; let which = |u: &[u8]| match kind { Kind::H265 => (u[0] >> 1 & 63) as u32, Kind::H264 => (u[0] & 31) as u32 }; let all = units(d); let wanted: &[u32] = match kind { Kind::H265 => &[32, 33, 34], Kind::H264 => &[7, 8] };
        let sets = wanted.iter().map(|w| all.iter().find(|u| which(u) == *w).copied()).collect::<Option<Vec<&[u8]>>>()?; let (at, sizes): (Vec<*const u8>, Vec<usize>) = sets.iter().map(|s| (s.as_ptr(), s.len())).unzip(); let mut o = NIL;
        let r = unsafe { match kind { Kind::H265 => (p.media.CMVideoFormatDescriptionCreateFromHEVCParameterSets)(NIL, at.len(), at.as_ptr(), sizes.as_ptr(), 4, NIL, &mut o), Kind::H264 => (p.media.CMVideoFormatDescriptionCreateFromH264ParameterSets)(NIL, at.len(), at.as_ptr(), sizes.as_ptr(), 4, &mut o) } }; if r != 0 || o.is_null() { return None; }
        let description = Own(o); let e = unsafe { (p.media.CMVideoFormatDescriptionGetDimensions)(o) }; (e.w > 0 && e.h > 0 && e.w <= 8192 && e.h <= 8192 && e.w % 2 == 0 && e.h % 2 == 0).then_some(Video { kind, description, w: e.w as u32, h: e.h as u32 })
    }
    pub fn kind(&self) -> Kind { self.kind }
    /// Its size; the system sees by itself to how many pictures the decoder keeps.
    pub fn size(&self) -> (u32, u32, u32) { (self.w, self.h, 1) }
}
/// Where a decoded picture goes: straight into the memory the graphics processor reads.
struct Landing { to: *mut u8, w: usize, h: usize, format: u32, wide: usize, said: Option<Result<(), String>> }
extern "C" fn landed(_: *mut c_void, with: *mut c_void, status: i32, _: u32, image: Id, _: Time, _: Time) { if !with.is_null() { let l = unsafe { &mut *with.cast::<Landing>() }; l.said = Some(if status != 0 || image.is_null() { Err(format!("a picture of the film is refused ({status})")) } else { l.take(image) }); } }
impl Landing {
    fn take(&mut self, image: Id) -> Result<(), String> {
        if self.to.is_null() { return Ok(()); } let p = &parts().unwrap().points; unsafe {
            if (p.CVPixelBufferGetPixelFormatType)(image) != self.format || (p.CVPixelBufferGetPlaneCount)(image) != 2 { return Err("the pictures of the film come in another form".into()); } well((p.CVPixelBufferLockBaseAddress)(image, 1), "reading a picture")?; let mut to = self.to; let mut r = Ok(()); // 1: only to be read
            for k in 0..2 {
                let (rows, line, step, from) = (self.h >> k, self.w * self.wide, (p.CVPixelBufferGetBytesPerRowOfPlane)(image, k), (p.CVPixelBufferGetBaseAddressOfPlane)(image, k)); if from.is_null() || step < line || (p.CVPixelBufferGetHeightOfPlane)(image, k) < rows || (p.CVPixelBufferGetWidthOfPlane)(image, k) < self.w >> k { r = Err("the pictures of the film have another size".into()); break; }
                for y in 0..rows { to.copy_from_nonoverlapping(from.add(y * step), line); to = to.add(line); }
            } (p.CVPixelBufferUnlockBaseAddress)(image, 1); r
        }
    }
}
/// Two pieces of memory in turn: one is filled while the graphics processor may still read the other.
const TURNS: usize = 2;
pub struct Decoder { vk: Arc<Vk>, clock: VkSemaphore, session: Own, description: Id, kind: Kind, w: u32, h: u32, given: Vec<u8>, since: Vec<Vec<u8>>, pool: VkCommandPool, cmd: [VkCommandBuffer; TURNS], data: [Buffer; TURNS], turned: [u64; TURNS], planes: [[Image; 2]; KEPT], sent: [u64; KEPT], value: u64 } // since: what was decoded from the last picture that stands alone
impl Decoder {
    pub fn new(vk: &Arc<Vk>, clock: VkSemaphore, v: &Video, _: u64) -> Result<Decoder, String> {
        let (w, h) = (v.w, v.h); let mut value = 0; vk.vkGetSemaphoreCounterValue(vk.device, clock, &mut value); let (pool, cmd) = vk.commands_for::<TURNS>(0, VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT); let size = (w * h * 3 / 2) as u64 * Self::wide(v.kind) as u64; // a decoder made before may have counted already
        vk.start(cmd[0]); let planes = std::array::from_fn(|_| std::array::from_fn(|k| vk.image(w >> k, h >> k, formats(v.kind).1[k], VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT, 1, 1, cmd[0]))); check(vk.vkEndCommandBuffer(cmd[0]), "film commands");
        Ok(Decoder { vk: vk.clone(), clock, session: Own(NIL), description: NIL, kind: v.kind, w, h, given: vec![], since: vec![], pool, cmd, data: std::array::from_fn(|_| vk.buffer(size, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, false)), turned: [0; TURNS], planes, sent: [0; KEPT], value })
    }
    fn wide(kind: Kind) -> usize { match kind { Kind::H265 => 2, Kind::H264 => 1 } }
    pub fn suits(&self, kind: Kind, (w, h, _): (u32, u32, u32), _: u64) -> bool { (self.kind, self.w, self.h) == (kind, w, h) }
    /// Another film: `v` must live as long as it is decoded.
    pub fn describe(&mut self, v: &Video) -> Result<(), String> { self.rest(); self.since.clear(); self.description = v.description.0; self.open() }
    /// The system takes its decoder back at times: when the computer sleeps, or changes graphics processor.
    fn open(&mut self) -> Result<(), String> {
        self.close(); let p = parts().ok_or("VideoToolbox is missing")?; let _p = Pool::new(); let number = |n: u32| msg!(class!("NSNumber"), "numberWithUnsignedInt:", u32 = n => Id); let one = |k: usize, v: Id| msg!(class!("NSDictionary"), "dictionaryWithObject:forKey:", Id = v, Id = k as Id => Id);
        let (wanted, fast) = (one(p.format_key, number(codes(self.kind).1)), one(p.fast_key, number(1))); let r = Record { call: landed, with: null_mut() }; let mut s = NIL; well(unsafe { (p.toolbox.VTDecompressionSessionCreate)(NIL, self.description, fast, wanted, &r, &mut s) }, "opening the video unit")?; self.session = Own(s); Ok(())
    }
    fn close(&mut self) { if !self.session.0.is_null() { unsafe { (parts().unwrap().toolbox.VTDecompressionSessionInvalidate)(self.session.0); } self.session = Own(NIL); } }
    fn reached(&self, value: u64) -> Result<(), String> { if value == 0 { return Ok(()); } let w = VkSemaphoreWaitInfo { semaphoreCount: 1, pSemaphores: &self.clock, pValues: &value, ..Default::default() }; let r = self.vk.vkWaitSemaphores(self.vk.device, &w, 2_000_000_000); if r == VK_SUCCESS { Ok(()) } else { Err(format!("the graphics processor does not answer ({r})")) } }
    pub fn wait(&self, at: usize) -> Result<(), String> { self.reached(self.sent[at]) }
    pub fn rest(&self) { let _ = self.reached(self.sent.into_iter().max().unwrap_or(0)); }
    /// Where the next picture must be put before it is decoded.
    pub fn room(&mut self, _: usize, size: usize) -> &mut [u8] { self.given.resize(size, 0); &mut self.given }
    pub fn seen(&self, at: usize) -> [VkImageView; 2] { self.planes[at].map(|i| i.view) }
    /// Has one picture decoded; `d`: its units, each after its length.
    fn feed(&self, d: &[u8], to: *mut u8) -> Result<(), String> {
        let p = parts().unwrap(); let _p = Pool::new(); let mut b = NIL; well(unsafe { (p.media.CMBlockBufferCreateWithMemoryBlock)(NIL, d.as_ptr().cast_mut().cast(), d.len(), p.no_allocator as Id, null(), 0, d.len(), 0, &mut b) }, "a piece of the film")?; let b = Own(b); // the memory stays ours
        let mut s = NIL; let n = d.len(); well(unsafe { (p.media.CMSampleBufferCreateReady)(NIL, b.0, self.description, 1, 0, null(), 1, &n, &mut s) }, "a piece of the film")?; let s = Own(s);
        let mut l = Landing { to, w: self.w as usize, h: self.h as usize, format: codes(self.kind).1, wide: Self::wide(self.kind), said: None }; let r = unsafe { let r = (p.toolbox.VTDecompressionSessionDecodeFrame)(self.session.0, s.0, 0, (&raw mut l).cast(), null_mut()); (p.toolbox.VTDecompressionSessionWaitForAsynchronousFrames)(self.session.0); r }; well(r, "decoding the film")?; l.said.unwrap_or_else(|| Err("the video unit gave nothing".into()))
    }
    /// Decodes the picture put in `room`, and puts it in place `at`.
    pub fn decode(&mut self, _: &Video, at: usize, _: u32, number: i64) -> Result<u64, String> {
        let mut d = Vec::with_capacity(self.given.len() + 16); let mut key = false; for u in units(&self.given) { d.extend((u.len() as u32).to_be_bytes()); d.extend(u); key |= match self.kind { Kind::H265 => (16..32).contains(&(u[0] >> 1 & 63)), Kind::H264 => u[0] & 31 == 5 }; }
        if key { self.since.clear(); } else if self.since.is_empty() { return Err(format!("picture {number} of the film is not as expected")); } let turn = self.value as usize % TURNS; self.reached(self.turned[turn])?; let to = self.data[turn].data;
        let mut r = self.feed(&d, to); for pause in [0, 100, 400, 1500] { // with a new decoder, once more from the last picture that stands alone; a computer that wakes up may need a moment
            if r.is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(pause)); r = self.open().and_then(|_| { for old in &self.since { self.feed(old, null_mut())?; } self.feed(&d, to) });
        } r?; self.since.push(d);
        let (vk, c) = (&self.vk, self.cmd[turn]); check(vk.vkResetCommandBuffer(c, 0), "command buffer"); vk.start(c); let light = (self.w * self.h) as u64 * Self::wide(self.kind) as u64;
        for (from, i) in [0, light].into_iter().zip(&self.planes[at]) { let r = VkBufferImageCopy { bufferOffset: from, imageSubresource: VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, layerCount: 1, ..Default::default() }, imageExtent: VkExtent3D { width: i.w, height: i.h, depth: 1 }, ..Default::default() }; vk.vkCmdCopyBufferToImage(c, self.data[turn].buffer, i.image, VK_IMAGE_LAYOUT_GENERAL, 1, &r); }
        check(vk.vkEndCommandBuffer(c), "film commands"); self.value += 1; let done = VkSemaphoreSubmitInfo { semaphore: self.clock, value: self.value, stageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, ..Default::default() }; let b = VkCommandBufferSubmitInfo { commandBuffer: c, ..Default::default() };
        vk.submit(vk.queue, &VkSubmitInfo2 { commandBufferInfoCount: 1, pCommandBufferInfos: &b, signalSemaphoreInfoCount: 1, pSignalSemaphoreInfos: &done, ..Default::default() }, VkFence(0)); self.turned[turn] = self.value; self.sent[at] = self.value; Ok(self.value)
    }
}
impl Drop for Decoder { fn drop(&mut self) { self.rest(); self.close(); let vk = self.vk.clone(); vk.vkDestroyCommandPool(vk.device, self.pool, null()); for i in self.planes.iter_mut().flatten() { vk.destroy(i); } for b in &mut self.data { vk.destroy_buffer(b); } } }
unsafe impl Send for Own {}
unsafe impl Send for Decoder {}
