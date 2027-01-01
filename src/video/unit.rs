//! The decoder of the high definition films: the video unit of the graphics card, through Vulkan Video. macOS has its own (src/os/mac/film.rs).
use super::{avc, film::{KEPT, formats}, headers, vk::*};
use crate::films::{self, Kind};
use std::ptr::{null, null_mut};
use std::sync::Arc;
/// How the video is described everywhere; the parts point at one another.
struct Profile { h265: VkVideoDecodeH265ProfileInfoKHR, h264: VkVideoDecodeH264ProfileInfoKHR, info: VkVideoProfileInfoKHR, list: VkVideoProfileListInfoKHR }
impl Profile {
    fn new(kind: Kind) -> Box<Profile> {
        let (codec, depth) = match kind { Kind::H265 => (VK_VIDEO_CODEC_OPERATION_DECODE_H265_BIT_KHR, VK_VIDEO_COMPONENT_BIT_DEPTH_10_BIT_KHR), Kind::H264 => (VK_VIDEO_CODEC_OPERATION_DECODE_H264_BIT_KHR, VK_VIDEO_COMPONENT_BIT_DEPTH_8_BIT_KHR) };
        let mut p = Box::new(Profile { h265: VkVideoDecodeH265ProfileInfoKHR { stdProfileIdc: STD_VIDEO_H265_PROFILE_IDC_MAIN_10, ..Default::default() }, h264: VkVideoDecodeH264ProfileInfoKHR { stdProfileIdc: STD_VIDEO_H264_PROFILE_IDC_HIGH, pictureLayout: VK_VIDEO_DECODE_H264_PICTURE_LAYOUT_PROGRESSIVE_KHR, ..Default::default() },
            info: VkVideoProfileInfoKHR { videoCodecOperation: codec, chromaSubsampling: VK_VIDEO_CHROMA_SUBSAMPLING_420_BIT_KHR, lumaBitDepth: depth, chromaBitDepth: depth, ..Default::default() }, list: VkVideoProfileListInfoKHR { profileCount: 1, ..Default::default() } });
        p.info.pNext = match kind { Kind::H265 => (&raw const p.h265).cast(), Kind::H264 => (&raw const p.h264).cast() }; p.list.pProfiles = &p.info; p
    }
    /// What the card does with such videos, and what its pictures are used for: references and results, together or apart. An error if they are too large for it.
    fn study(&self, f: &Api, gpu: VkPhysicalDevice, kind: Kind, w: u32, h: u32) -> Result<(VkVideoCapabilitiesKHR, Vec<VkImageUsageFlags>), String> {
        let (mut h265, mut h264) = (VkVideoDecodeH265CapabilitiesKHR::default(), VkVideoDecodeH264CapabilitiesKHR::default()); let mut dec = VkVideoDecodeCapabilitiesKHR { pNext: match kind { Kind::H265 => (&raw mut h265).cast(), Kind::H264 => (&raw mut h264).cast() }, ..Default::default() };
        let mut caps = VkVideoCapabilitiesKHR { pNext: (&raw mut dec).cast(), ..Default::default() }; well(f.vkGetPhysicalDeviceVideoCapabilitiesKHR(gpu, &self.info, &mut caps), "video capabilities")?; caps.pNext = null_mut();
        if caps.maxCodedExtent.width < w || caps.maxCodedExtent.height < h { return Err("this graphics processor does not decode videos of this size".into()); } let together = dec.flags & VK_VIDEO_DECODE_CAPABILITY_DPB_AND_OUTPUT_COINCIDE_BIT_KHR != 0;
        let (reference, output) = (VK_IMAGE_USAGE_VIDEO_DECODE_DPB_BIT_KHR, VK_IMAGE_USAGE_VIDEO_DECODE_DST_BIT_KHR | VK_IMAGE_USAGE_TRANSFER_SRC_BIT); let uses = if together { vec![reference | output] } else { vec![reference, output] };
        for u in &uses { let i = VkPhysicalDeviceVideoFormatInfoKHR { pNext: (&raw const self.list).cast(), imageUsage: *u, ..Default::default() }; let l: Vec<VkVideoFormatPropertiesKHR> = list(|n, p| { f.vkGetPhysicalDeviceVideoFormatPropertiesKHR(gpu, &i, n, p); }); if !l.iter().any(|l| l.format == formats(kind).0 && l.imageTiling == VK_IMAGE_TILING_OPTIMAL) { return Err("this graphics processor does not decode videos to a known format".into()); } }
        Ok((caps, uses))
    }
}
/// Does this graphics processor decode the films, when they are made that way?
pub fn able(f: &Api, gpu: VkPhysicalDevice, kind: Kind) -> bool { Profile::new(kind).study(f, gpu, kind, films::W as u32 * 4, films::H as u32 * 4).is_ok() }
/// The headers of a video.
pub enum Video { H265(Box<headers::Headers>), H264(Box<avc::Headers>) }
impl Video {
    pub fn read(d: &[u8], kind: Kind) -> Option<Video> { match kind { Kind::H265 => headers::read(d).map(Video::H265), Kind::H264 => avc::read(d).map(Video::H264) } }
    pub fn kind(&self) -> Kind { match self { Video::H265(_) => Kind::H265, Video::H264(_) => Kind::H264 } }
    /// Its size, and how many pictures the decoder keeps.
    pub fn size(&self) -> (u32, u32, u32) { match self { Video::H265(h) => (h.w, h.h, h.slots), Video::H264(h) => (h.w, h.h, h.slots) } }
}
/// What was decoded in a place of the decoder's memory: its number in its group, and its place on the screen (even lines, odd lines).
#[derive(Clone, Copy, Default)]
struct Mark { number: u16, places: [i32; 2] }
/// What one picture says, in the words of its kind of video.
enum Told { H265(headers::Picture), H264(avc::Picture) }
pub struct Decoder {
    vk: Arc<Vk>, queue: VkQueue, clock: VkSemaphore, profile: Box<Profile>, caps: VkVideoCapabilitiesKHR, session: VkVideoSessionKHR, memory: Vec<VkDeviceMemory>, parameters: VkVideoSessionParametersKHR, started: bool,
    pool: VkCommandPool, cmd: [VkCommandBuffer; KEPT], sent: [u64; KEPT], value: u64, data: Buffer, most: u64, refs: Image, refs_view: VkImageView, out: Image, out_view: VkImageView, planes: [[Image; 2]; KEPT], slot: usize, kind: Kind, w: u32, h: u32, since: u32, marks: Vec<Mark>, // since: pictures decoded since one that stands alone
}
fn well(r: VkResult, what: &str) -> Result<(), String> { if r < 0 { Err(format!("{what} failed ({r})")) } else { Ok(()) } }
impl Decoder {
    pub fn new(vk: &Arc<Vk>, clock: VkSemaphore, v: &Video, biggest: u64) -> Result<Decoder, String> {
        let (queue, family) = vk.film_queue.unwrap(); let kind = v.kind(); let (w, h, slots) = v.size(); let profile = Profile::new(kind); let (d, extent) = (vk.device, VkExtent2D { width: w, height: h }); let (picture, parts) = formats(kind);
        let (caps, uses) = profile.study(vk, vk.gpu, kind, w, h)?; if caps.maxDpbSlots < slots { return Err("this graphics processor does not keep enough pictures for this video".into()); } let together = uses.len() == 1;
        let mut c = Decoder { vk: vk.clone(), queue, clock, profile, caps, session: VkVideoSessionKHR(0), memory: vec![], parameters: VkVideoSessionParametersKHR(0), started: false, pool: VkCommandPool(0), cmd: [VkCommandBuffer(0); KEPT], sent: [0; KEPT], value: 0, data: Buffer::default(), most: 0, refs: Image::default(), refs_view: VkImageView(0), out: Image::default(), out_view: VkImageView(0), planes: [[Image::default(); 2]; KEPT], slot: 0, kind, w, h, since: 0, marks: vec![Mark::default(); slots as usize] };
        vk.vkGetSemaphoreCounterValue(d, clock, &mut c.value); // a decoder made before may have counted already
        let s = VkVideoSessionCreateInfoKHR { queueFamilyIndex: family, pVideoProfile: &c.profile.info, pictureFormat: picture, maxCodedExtent: extent, referencePictureFormat: picture, maxDpbSlots: slots, maxActiveReferencePictures: (slots - 1).max(1), pStdHeaderVersion: &c.caps.stdHeaderVersion, ..Default::default() }; well(vk.vkCreateVideoSessionKHR(d, &s, null(), &mut c.session), "video session")?;
        let needs: Vec<VkVideoSessionMemoryRequirementsKHR> = list(|n, p| { vk.vkGetVideoSessionMemoryRequirementsKHR(d, c.session, n, p); }); let mut binds = vec![];
        for q in &needs { let r = &q.memoryRequirements; let a = VkMemoryAllocateInfo { allocationSize: r.size, memoryTypeIndex: (0..32).find(|i| r.memoryTypeBits >> i & 1 != 0).unwrap_or(0), ..Default::default() }; let mut m = VkDeviceMemory(0); well(vk.vkAllocateMemory(d, &a, null(), &mut m), "video memory")?; c.memory.push(m); binds.push(VkBindVideoSessionMemoryInfoKHR { memoryBindIndex: q.memoryBindIndex, memory: m, memoryOffset: 0, memorySize: r.size, ..Default::default() }); }
        well(vk.vkBindVideoSessionMemoryKHR(d, c.session, binds.len() as u32, binds.as_ptr()), "video memory")?;
        c.most = biggest.next_multiple_of(c.caps.minBitstreamBufferOffsetAlignment.max(c.caps.minBitstreamBufferSizeAlignment).max(256)); c.data = vk.buffer_for(c.most * KEPT as u64, VK_BUFFER_USAGE_VIDEO_DECODE_SRC_BIT_KHR, (&raw const c.profile.list).cast());
        let image = |usage, layers| { let i = VkImageCreateInfo { pNext: (&raw const c.profile.list).cast(), imageType: VK_IMAGE_TYPE_2D, format: picture, extent: VkExtent3D { width: w, height: h, depth: 1 }, mipLevels: 1, arrayLayers: layers, samples: 1, usage, ..Default::default() }; let r = vk.bare_image(&i);
            let v = VkImageViewCreateInfo { image: r.image, viewType: VK_IMAGE_VIEW_TYPE_2D_ARRAY, format: picture, subresourceRange: VkImageSubresourceRange { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, levelCount: 1, layerCount: layers, ..Default::default() }, ..Default::default() }; let mut view = VkImageView(0); check(vk.vkCreateImageView(d, &v, null(), &mut view), "image view"); (r, view) };
        let refs = image(uses[0], slots); let out = (!together).then(|| image(uses[1], 1)); (c.refs, c.refs_view) = refs; if let Some(o) = out { (c.out, c.out_view) = o; }
        let shared = [0, family]; for p in &mut c.planes { for (k, i) in p.iter_mut().enumerate() {
            let q = VkImageCreateInfo { imageType: VK_IMAGE_TYPE_2D, format: parts[k], extent: VkExtent3D { width: w >> k, height: h >> k, depth: 1 }, mipLevels: 1, arrayLayers: 1, samples: 1, usage: VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT, sharingMode: VK_SHARING_MODE_CONCURRENT, queueFamilyIndexCount: 2, pQueueFamilyIndices: shared.as_ptr(), ..Default::default() }; *i = vk.bare_image(&q);
            let v = VkImageViewCreateInfo { image: i.image, viewType: VK_IMAGE_VIEW_TYPE_2D, format: q.format, subresourceRange: VkImageSubresourceRange { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, levelCount: 1, layerCount: 1, ..Default::default() }, ..Default::default() }; check(vk.vkCreateImageView(d, &v, null(), &mut i.view), "image view");
        } }
        (c.pool, c.cmd) = vk.commands_for(family, VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT); Ok(c)
    }
    /// Can it do for such a video? Its size, how many pictures it keeps, and the largest of its pictures.
    pub fn suits(&self, kind: Kind, (w, h, slots): (u32, u32, u32), biggest: u64) -> bool { (self.kind, self.w, self.h) == (kind, w, h) && self.marks.len() >= slots as usize && self.most >= biggest }
    /// Where the next picture must be put before it is decoded.
    pub fn room(&mut self, at: usize, size: usize) -> &mut [u8] { assert!(size as u64 <= self.most); unsafe { std::slice::from_raw_parts_mut(self.data.data.add(at * self.most as usize), size) } }
    pub fn seen(&self, at: usize) -> [VkImageView; 2] { self.planes[at].map(|i| i.view) }
    pub fn describe(&mut self, v: &Video) -> Result<(), String> {
        self.rest(); let (vk, d) = (&self.vk, self.vk.device); if self.parameters.0 != 0 { vk.vkDestroyVideoSessionParametersKHR(d, self.parameters, null()); self.parameters.0 = 0; }
        let mut make = |next| { let i = VkVideoSessionParametersCreateInfoKHR { pNext: next, videoSession: self.session, ..Default::default() }; well(vk.vkCreateVideoSessionParametersKHR(d, &i, null(), &mut self.parameters), "video parameters") };
        match v {
            Video::H265(h) => { let a = VkVideoDecodeH265SessionParametersAddInfoKHR { stdVPSCount: 1, pStdVPSs: &h.vps, stdSPSCount: 1, pStdSPSs: &h.sps, stdPPSCount: 1, pStdPPSs: &h.pps, ..Default::default() }; let p = VkVideoDecodeH265SessionParametersCreateInfoKHR { maxStdVPSCount: 1, maxStdSPSCount: 1, maxStdPPSCount: 1, pParametersAddInfo: &a, ..Default::default() }; make((&raw const p).cast()) }
            Video::H264(h) => { let a = VkVideoDecodeH264SessionParametersAddInfoKHR { stdSPSCount: 1, pStdSPSs: &h.sps, stdPPSCount: 1, pStdPPSs: &h.pps, ..Default::default() }; let p = VkVideoDecodeH264SessionParametersCreateInfoKHR { maxStdSPSCount: 1, maxStdPPSCount: 1, pParametersAddInfo: &a, ..Default::default() }; make((&raw const p).cast()) }
        }
    }
    pub fn wait(&self, at: usize) -> Result<(), String> { if self.sent[at] == 0 { return Ok(()); } let w = VkSemaphoreWaitInfo { semaphoreCount: 1, pSemaphores: &self.clock, pValues: &self.sent[at], ..Default::default() }; let r = self.vk.vkWaitSemaphores(self.vk.device, &w, 2_000_000_000); if r == VK_SUCCESS { Ok(()) } else { Err(format!("the video unit does not answer ({r})")) } }
    pub fn rest(&self) { for i in 0..KEPT { let _ = self.wait(i); } }
    /// Decodes a picture already in its part of the buffer, and puts it in place `at`.
    pub fn decode(&mut self, v: &Video, at: usize, size: u32, number: i64) -> Result<u64, String> {
        let unit = unsafe { std::slice::from_raw_parts(self.data.data.add(at * self.most as usize), size as usize) }; let odd = || format!("picture {number} of the film is not as expected"); let slots = self.marks.len(); let most = v.size().2 as usize - 1;
        // `used`: how many pictures back are those it refers to
        let (key, told, used, mark): (bool, Told, Vec<usize>, Mark) = match v {
            Video::H265(h) => { let p = h.picture(unit).ok_or_else(odd)?; let used: Vec<usize> = p.refs.before.iter().filter(|r| r.1).map(|r| -r.0 as usize).collect(); if !p.refs.after.is_empty() || used.len() > 8 || used.iter().any(|k| *k > p.count as usize) { return Err(odd()); } (p.key, Told::H265(p), used, Mark::default()) }
            Video::H264(h) => {
                let p = h.picture(unit).ok_or_else(odd)?; let n = if p.key { 0 } else { self.since + 1 }; if p.number != n % h.numbers() { return Err(odd()); } // the former ones, as many as the decoder keeps
                let place = h.place(&p, n, self.marks[self.slot].places[0]); (p.key, Told::H264(p), (1..=most.min(n as usize)).collect(), Mark { number: p.number as u16, places: [place, place + p.bottom] })
            }
        };
        if used.len() > most || used.iter().any(|k| *k > most) || (!key && !self.started) { return Err(odd()); }
        let mut starts = vec![0u32]; let mut i = 3; while i + 3 < unit.len() { if unit[i + 2] > 1 { i += 3; } else if unit[i..i + 3] == [0, 0, 1] { starts.push(i as u32); i += 3; } else { i += 1; } } // slices
        let (vk, c) = (&self.vk, self.cmd[at]); let now = (self.slot + 1) % slots; let places: Vec<usize> = std::iter::once(now).chain(used.iter().map(|k| (now + slots - k) % slots)).collect(); /* taken in turn: this picture's, then those it refers to */ check(vk.vkResetCommandBuffer(c, 0), "command buffer"); vk.start(c); vk.barrier(c);
        let turn = |image: VkImage, layer: u32, layers: u32, from, to| { let m = VkImageMemoryBarrier2 { srcStageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, srcAccessMask: VK_ACCESS_2_MEMORY_WRITE_BIT, dstStageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, dstAccessMask: VK_ACCESS_2_MEMORY_READ_BIT | VK_ACCESS_2_MEMORY_WRITE_BIT, oldLayout: from, newLayout: to, srcQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED, dstQueueFamilyIndex: VK_QUEUE_FAMILY_IGNORED, image, subresourceRange: VkImageSubresourceRange { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, levelCount: 1, baseArrayLayer: layer, layerCount: layers, ..Default::default() }, ..Default::default() }; vk.vkCmdPipelineBarrier2(c, &VkDependencyInfo { imageMemoryBarrierCount: 1, pImageMemoryBarriers: &m, ..Default::default() }); };
        const REFERENCE: VkImageLayout = VK_IMAGE_LAYOUT_VIDEO_DECODE_DPB_KHR; let apart = self.out.there(); let fresh = !self.started; if fresh { turn(self.refs.image, 0, slots as u32, VK_IMAGE_LAYOUT_UNDEFINED, REFERENCE); } if self.sent[at] == 0 { for i in &self.planes[at] { turn(i.image, 0, 1, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_GENERAL); } }
        if apart { turn(self.out.image, 0, 1, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_VIDEO_DECODE_DST_KHR); } let coded = VkExtent2D { width: self.w, height: self.h };
        let place: Vec<_> = places.iter().map(|s| VkVideoPictureResourceInfoKHR { codedExtent: coded, baseArrayLayer: *s as u32, imageViewBinding: self.refs_view, ..Default::default() }).collect(); let marks: Vec<Mark> = std::iter::once(mark).chain(places[1..].iter().map(|s| self.marks[*s])).collect();
        let count = if let Told::H265(p) = &told { p.count as i32 } else { 0 }; let std5: Vec<_> = std::iter::once(&0).chain(&used).map(|k| StdVideoDecodeH265ReferenceInfo { PicOrderCntVal: count - *k as i32, ..Default::default() }).collect(); let info5: Vec<_> = std5.iter().map(|s| VkVideoDecodeH265DpbSlotInfoKHR { pStdReferenceInfo: s, ..Default::default() }).collect();
        let std4: Vec<_> = marks.iter().map(|m| StdVideoDecodeH264ReferenceInfo { FrameNum: m.number, PicOrderCnt: m.places, ..Default::default() }).collect(); let info4: Vec<_> = std4.iter().map(|s| VkVideoDecodeH264DpbSlotInfoKHR { pStdReferenceInfo: s, ..Default::default() }).collect();
        let info = |i: usize| -> *const std::ffi::c_void { match told { Told::H265(_) => (&raw const info5[i]).cast(), Told::H264(_) => (&raw const info4[i]).cast() } };
        let mut begun: Vec<_> = (0..places.len()).map(|i| VkVideoReferenceSlotInfoKHR { pNext: info(i), slotIndex: places[i] as i32, pPictureResource: &place[i], ..Default::default() }).collect(); let own = VkVideoReferenceSlotInfoKHR { ..begun[0] }; begun[0].slotIndex = -1; let n = used.len() as u32;
        let b = VkVideoBeginCodingInfoKHR { videoSession: self.session, videoSessionParameters: self.parameters, referenceSlotCount: 1 + n, pReferenceSlots: begun.as_ptr(), ..Default::default() }; vk.vkCmdBeginVideoCodingKHR(c, &b); if fresh { vk.vkCmdControlVideoCodingKHR(c, &VkVideoCodingControlInfoKHR { flags: VK_VIDEO_CODING_CONTROL_RESET_BIT_KHR, ..Default::default() }); }
        let (mut std5, mut std4) = (StdVideoDecodeH265PictureInfo { RefPicSetStCurrBefore: [0xff; 8], RefPicSetStCurrAfter: [0xff; 8], RefPicSetLtCurr: [0xff; 8], ..Default::default() }, StdVideoDecodeH264PictureInfo::default());
        match (v, &told) {
            (Video::H265(h), Told::H265(p)) => {
                use StdVideoDecodeH265PictureInfoFlags as F; let s = &mut std5; (s.sps_video_parameter_set_id, s.pps_seq_parameter_set_id, s.pps_pic_parameter_set_id) = (h.sps.sps_video_parameter_set_id, h.pps.pps_seq_parameter_set_id, h.pps.pps_pic_parameter_set_id); (s.PicOrderCntVal, s.NumBitsForSTRefPicSetInSlice, s.NumDeltaPocsOfRefRpsIdx) = (p.count as i32, p.bits as u16, p.guessed as u8);
                s.flags.bits = F::IsReference | if p.key { F::IrapPicFlag | F::IdrPicFlag } else { 0 } | if p.listed { F::short_term_ref_pic_set_sps_flag } else { 0 }; for (to, at) in s.RefPicSetStCurrBefore.iter_mut().zip(&places[1..]) { *to = *at as u8; }
            }
            (Video::H264(h), Told::H264(p)) => { use StdVideoDecodeH264PictureInfoFlags as F; std4 = StdVideoDecodeH264PictureInfo { seq_parameter_set_id: h.sps.seq_parameter_set_id, pic_parameter_set_id: h.pps.pic_parameter_set_id, frame_num: p.number as u16, idr_pic_id: p.group as u16, PicOrderCnt: mark.places, ..Default::default() }; std4.flags.bits = F::is_reference | if p.key { F::IdrPicFlag | F::is_intra } else { 0 }; }
            _ => return Err(odd()),
        }
        let q5 = VkVideoDecodeH265PictureInfoKHR { pStdPictureInfo: &mut std5, sliceSegmentCount: starts.len() as u32, pSliceSegmentOffsets: starts.as_ptr(), ..Default::default() }; let q4 = VkVideoDecodeH264PictureInfoKHR { pStdPictureInfo: &std4, sliceCount: starts.len() as u32, pSliceOffsets: starts.as_ptr(), ..Default::default() };
        let q: *const std::ffi::c_void = match told { Told::H265(_) => (&raw const q5).cast(), Told::H264(_) => (&raw const q4).cast() }; let whole = (size as u64).next_multiple_of(self.caps.minBitstreamBufferSizeAlignment);
        let to = if apart { VkVideoPictureResourceInfoKHR { codedExtent: coded, imageViewBinding: self.out_view, ..Default::default() } } else { place[0] };
        vk.vkCmdDecodeVideoKHR(c, &VkVideoDecodeInfoKHR { pNext: q, srcBuffer: self.data.buffer, srcBufferOffset: at as u64 * self.most, srcBufferRange: whole, dstPictureResource: to, pSetupReferenceSlot: &own, referenceSlotCount: n, pReferenceSlots: begun[1..].as_ptr(), ..Default::default() }); vk.vkCmdEndVideoCodingKHR(c, &VkVideoEndCodingInfoKHR::default());
        let (from, layer) = if apart { turn(self.out.image, 0, 1, VK_IMAGE_LAYOUT_VIDEO_DECODE_DST_KHR, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL); (self.out.image, 0) } else { turn(self.refs.image, now as u32, 1, REFERENCE, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL); (self.refs.image, now as u32) };
        for (k, i) in self.planes[at].iter().enumerate() { let r = VkImageCopy { srcSubresource: VkImageSubresourceLayers { aspectMask: [VK_IMAGE_ASPECT_PLANE_0_BIT, VK_IMAGE_ASPECT_PLANE_1_BIT][k], baseArrayLayer: layer, layerCount: 1, ..Default::default() }, dstSubresource: VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, layerCount: 1, ..Default::default() }, extent: VkExtent3D { width: i.w, height: i.h, depth: 1 }, ..Default::default() }; vk.vkCmdCopyImage(c, from, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, i.image, VK_IMAGE_LAYOUT_GENERAL, 1, &r); }
        if !apart { turn(self.refs.image, now as u32, 1, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, REFERENCE); } vk.barrier(c); well(vk.vkEndCommandBuffer(c), "film commands")?; self.value += 1;
        let done = VkSemaphoreSubmitInfo { semaphore: self.clock, value: self.value, stageMask: VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, ..Default::default() }; let b = VkCommandBufferSubmitInfo { commandBuffer: c, ..Default::default() }; let _g = vk.queue_guard(self.queue); well(vk.vkQueueSubmit2(self.queue, 1, &VkSubmitInfo2 { commandBufferInfoCount: 1, pCommandBufferInfos: &b, signalSemaphoreInfoCount: 1, pSignalSemaphoreInfos: &done, ..Default::default() }, VkFence(0)), "film submission")?;
        self.started = true; self.slot = now; self.marks[now] = mark; self.since = if key { 0 } else { self.since + 1 }; self.sent[at] = self.value; Ok(self.value)
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        self.rest(); let vk = self.vk.clone(); let d = vk.device; vk.vkDestroyCommandPool(d, self.pool, null()); if self.parameters.0 != 0 { vk.vkDestroyVideoSessionParametersKHR(d, self.parameters, null()); } if self.session.0 != 0 { vk.vkDestroyVideoSessionKHR(d, self.session, null()); } for m in &self.memory { vk.vkFreeMemory(d, *m, null()); }
        for (i, v) in [(&mut self.refs, self.refs_view), (&mut self.out, self.out_view)] { if v.0 != 0 { vk.vkDestroyImageView(d, v, null()); } vk.destroy(i); } for i in self.planes.iter_mut().flatten() { vk.destroy(i); } vk.destroy_buffer(&mut self.data);
    }
}
