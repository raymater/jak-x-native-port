//! What the port writes over the finished picture: its own menu and the counter of pictures per second. Placed in a
//! drawing 1080 lines high whose middle column is zero, so that it looks the same whatever the size of the window.
use super::vk::*;
use crate::ink::Ink;
use crate::input::gamepad::Model;
use crate::{looks, shader};
use std::collections::HashMap;
use std::ptr::null;
use std::sync::{Arc, OnceLock};
#[derive(Clone, Copy)]
pub struct Letter { x: f32, y: f32, pub w: f32, pub h: f32, pub left: f32, pub top: f32, pub advance: f32 }
impl Letter {
    /// How far inside its outline a place of the letter is, in pixels of its picture.
    pub fn far(&self, u: f32, v: f32) -> f32 { let f = font(); let (x, y) = (self.x + u - 0.5, self.y + v - 0.5); let (a, b) = (x.floor(), y.floor()); let (fx, fy) = (x - a, y - b); let dot = |x: f32, y: f32| if x < 0.0 || y < 0.0 || x >= f.w as f32 || y >= f.h as f32 { 0.0 } else { f.picture[y as usize * f.w as usize + x as usize] as f32 / 255.0 }; ((dot(a, b) * (1.0 - fx) + dot(a + 1.0, b) * fx) * (1.0 - fy) + (dot(a, b + 1.0) * (1.0 - fx) + dot(a + 1.0, b + 1.0) * fx) * fy - 0.5) * 12.0 }
}
/// One letter, or a question mark in place of one that cannot be drawn.
pub fn letter(c: char) -> Letter { let l = &font().letters; l.get(&c).copied().unwrap_or(l[&'?']) }
struct Font { letters: HashMap<char, Letter>, w: u32, h: u32, picture: &'static [u8] }
const SIZE: f32 = 48.0; // of the letters in the picture
fn font() -> &'static Font {
    static F: OnceLock<Font> = OnceLock::new();
    F.get_or_init(|| {
        let b: &[u8] = include_bytes!("font.bin"); let n = |i: usize| u16::from_le_bytes([b[i * 2], b[i * 2 + 1]]); let count = n(2) as usize;
        let letters = (0..count).map(|i| { let v = |j| n(3 + i * 8 + j); let s = |j| v(j) as i16 as f32; (char::from_u32(v(0) as u32).unwrap_or('?'), Letter { x: s(1), y: s(2), w: s(3), h: s(4), left: s(5), top: s(6), advance: s(7) / 64.0 }) }).collect();
        Font { letters, w: n(0) as u32, h: n(1) as u32, picture: &b[6 + count * 16..] }
    })
}
/// Can this letter be drawn?
pub fn known(c: char) -> bool { font().letters.contains_key(&c) }
pub type Color = [f32; 4];
#[derive(Clone, Copy, PartialEq)]
pub struct Quad { at: [f32; 4], uv: [f32; 4], color: Color, more: [f32; 2], art: Option<Art> } // more: kind (0 box, 1 letter, 2 drawing), then corner radius or size of the letter
/// A drawing of our own, made at the very size it is shown at.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Art { Pad(Model), Button(Model, u8), Deed(u8), Keyboard }
impl Art {
    pub fn dots(self, w: usize, h: usize) -> Vec<[u8; 4]> {
        let square = |tall: f32| { let mut i = Ink::new(w, h, tall); i.from(tall * w as f32 / h as f32 / 2.0, tall / 2.0); i };
        match self { Art::Pad(m) => crate::photos::pad(m, w, h), Art::Button(m, b) => { let mut i = square(100.0); looks::button(&mut i, m, b as usize); i.done() } Art::Deed(d) => { let mut i = Ink::new(w, h, 24.0); looks::deed(&mut i, d as usize); i.done() } Art::Keyboard => { let mut i = square(48.0); looks::board(&mut i); i.done() } }
    }
}
#[derive(Clone, Default, PartialEq)]
pub struct Sheet(Vec<Quad>);
impl Sheet {
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn box_(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) { self.0.push(Quad { at: [x, y, w, h], uv: [0.0, 0.0, 1.0, 1.0], color, more: [0.0, radius], art: None }); }
    /// `much`: how opaque it is.
    pub fn art(&mut self, x: f32, y: f32, w: f32, h: f32, a: Art, much: f32) { self.0.push(Quad { at: [x, y, w, h], uv: [0.0, 0.0, 1.0, 1.0], color: [1.0, 1.0, 1.0, much], more: [2.0, 0.0], art: Some(a) }); }
    /// A line along these corners, each beside or above the one before, and a ring around the last: the line stops at its edge.
    pub fn wire(&mut self, l: &[[f32; 2]], r: f32, c: Color) {
        const T: f32 = 5.0; let end = l[l.len() - 1]; let dark = [0.0, 0.0, 0.0, 0.45]; // a dark edge first: it may cross a white gamepad
        for (more, c) in [(4.0, dark), (0.0, [c[0], c[1], c[2], 1.0])] { let t = T + more; for (i, p) in l.windows(2).enumerate() { let (a, mut b) = (p[0], p[1]); if i + 2 == l.len() { for k in 0..2 { if a[k] != b[k] { b[k] -= (b[k] - a[k]).signum() * r; } } } let (x, y) = (a[0].min(b[0]), a[1].min(b[1])); self.box_(x - t / 2.0, y - t / 2.0, (a[0] - b[0]).abs() + t, (a[1] - b[1]).abs() + t, t / 2.0, c); } }
        for (r, c) in [(r + 2.5, dark), (r - 2.5, dark), (r, c)] { self.0.push(Quad { at: [end[0] - r, end[1] - r, r * 2.0, r * 2.0], uv: [0.0, 0.0, 1.0, 1.0], color: c, more: [3.0, r], art: None }); }
    }
    pub fn width(size: f32, t: &str) -> f32 { let f = font(); t.chars().map(|c| f.letters.get(&c).or(f.letters.get(&'?')).map_or(0.0, |l| l.advance)).sum::<f32>() * size / SIZE }
    /// `y`: the line the letters stand on; `align`: 0 starts at x, 0.5 centred, 1 ends at x; never wider than `most`.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, y: f32, size: f32, align: f32, most: f32, color: Color, t: &str) {
        let f = font(); let wide = Self::width(size, t); let size = if wide > most { size * most / wide } else { size }; let k = size / SIZE; let mut x = x - wide.min(most) * align;
        for c in t.chars() {
            let Some(l) = f.letters.get(&c).or(f.letters.get(&'?')) else { continue }; let (fw, fh) = (f.w as f32, f.h as f32);
            if l.w > 0.0 { self.0.push(Quad { at: [x + l.left * k, y - l.top * k, l.w * k, l.h * k], uv: [l.x / fw, l.y / fh, l.w / fw, l.h / fh], color, more: [1.0, k], art: None }); } x += l.advance * k;
        }
    }
}
impl Sheet {
    /// The same drawing as the graphics card's (see overlay.frag), by the processor alone: the installer must be able to say that the card does not suit.
    pub fn paint(&self, to: &mut [u32], w: usize, h: usize) {
        let (f, k) = (font(), h as f32 / 1080.0); let dot = |x: i32, y: i32| if x < 0 || y < 0 || x >= f.w as i32 || y >= f.h as i32 { 0.0 } else { f.picture[y as usize * f.w as usize + x as usize] as f32 / 255.0 };
        for q in &self.0 {
            let [x, y, qw, qh] = [q.at[0] * k + w as f32 / 2.0, q.at[1] * k, q.at[2] * k, q.at[3] * k]; if let Some(a) = q.art { let (iw, ih) = (qw.round().max(1.0) as usize, qh.round().max(1.0) as usize); let d = a.dots(iw, ih); let (ox, oy) = (x.round() as i32, y.round() as i32); for j in 0..ih { for i in 0..iw { let (px, py) = (ox + i as i32, oy + j as i32); if px < 0 || py < 0 || px >= w as i32 || py >= h as i32 { continue; } let s = d[j * iw + i]; let p = &mut to[py as usize * w + px as usize]; let much = q.color[3]; let mut o = 0; for n in 0..3 { o = o << 8 | ((s[n] as f32 * much + (*p >> (16 - 8 * n) & 255) as f32 * (1.0 - s[3] as f32 / 255.0 * much) + 0.5) as u32).min(255); } *p = o; } } continue; }
            let letter = q.more[0] == 1.0; let s = q.more[1] * k; let edge = (s * 3.0).clamp(1.0, (6.0 * s).max(1.0)); let span = |a: f32, n: f32, most: usize| ((a.floor().max(0.0) as usize).min(most), ((a + n).ceil().max(0.0) as usize).min(most));
            let ((x0, x1), (y0, y1)) = (span(x, qw, w), span(y, qh, h)); let plain = q.more[0] == 0.0; // well inside a plain box, every point of a line changes the same way: a table says how
            for j in y0..y1 {
                let py = j as f32 + 0.5 - y; if py < 0.0 || py > qh { continue; } let v = py / qh; let shade = if letter { 1.0 } else { 1.08 - 0.16 * v }; let c: [f32; 3] = std::array::from_fn(|i| q.color[i] * shade);
                let within = plain && py >= s + 1.0 && py <= qh - s - 1.0 && qw > 64.0; let (a0, a1) = if within { (((x + 1.0).ceil().max(x0 as f32) as usize).min(x1), ((x + qw - 1.0).floor().max(0.0) as usize).min(x1)) } else { (x1, x1) }; let a1 = a1.max(a0);
                if a1 > a0 { let a = q.color[3]; let hide = 1.0 - a; if hide < 1.0 { let t: [[u32; 256]; 3] = std::array::from_fn(|i| std::array::from_fn(|v| ((c[i] * a + v as f32 / 255.0 * hide).clamp(0.0, 1.0) * 255.0 + 0.5) as u32)); for p in &mut to[j * w + a0..j * w + a1] { *p = t[0][(*p >> 16 & 255) as usize] << 16 | t[1][(*p >> 8 & 255) as usize] << 8 | t[2][(*p & 255) as usize]; } } }
                for (i, p) in to[j * w + x0..j * w + x1].iter_mut().enumerate() {
                    if x0 + i >= a0 && x0 + i < a1 { continue; } let px = (x0 + i) as f32 + 0.5 - x; if px < 0.0 || px > qw { continue; }
                    let (inside, dark) = if letter {
                        let (u, v) = ((q.uv[0] + q.uv[2] * px / qw) * f.w as f32 - 0.5, (q.uv[1] + q.uv[3] * v) * f.h as f32 - 0.5); let (a, b) = (u.floor(), v.floor()); let (fu, fv, a, b) = (u - a, v - b, a as i32, b as i32);
                        let t = (dot(a, b) * (1.0 - fu) + dot(a + 1, b) * fu) * (1.0 - fv) + (dot(a, b + 1) * (1.0 - fu) + dot(a + 1, b + 1) * fu) * fv; let d = (t - 0.5) * 12.0 * s; ((d + 0.5).clamp(0.0, 1.0), (d + 0.5 + edge).clamp(0.0, 1.0) * 0.85)
                    } else { let (a, b) = ((px - qw / 2.0).abs() - qw / 2.0 + s, (py - qh / 2.0).abs() - qh / 2.0 + s); let d = a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - s; ((0.5 - d).clamp(0.0, 1.0) * if q.more[0] == 3.0 { (d + qh * 0.09 + 0.5).clamp(0.0, 1.0) } else { 1.0 }, 0.0) };
                    let a = inside * q.color[3]; let hide = 1.0 - (a + (1.0 - inside) * dark * q.color[3]); if hide >= 1.0 { continue; } let mut o = 0; for i in 0..3 { let old = (*p >> (16 - 8 * i) & 255) as f32 / 255.0; o = o << 8 | ((c[i] * a + old * hide).clamp(0.0, 1.0) * 255.0 + 0.5) as u32; } *p = o;
                }
            }
        }
    }
}
impl Sheet {
    /// For a 4:3 screen: our pages, drawn for 16:9, made smaller so that they fit. What hides the whole screen still does.
    pub fn narrowed(&self) -> Sheet { let all = |q: &Quad| q.at[2] >= 4000.0; if !self.0.iter().any(all) { return self.clone(); } Sheet(self.0.iter().map(|q| if all(q) { *q } else { let [x, y, w, h] = q.at; Quad { at: [x * 0.75, y * 0.75 + 135.0, w * 0.75, h * 0.75], more: [q.more[0], q.more[1] * 0.75], ..*q } }).collect()) }
    /// The same as a layer to lay over any picture: which piece of the screen it covers, and its points, 0xAARRGGBB with colours already dimmed by how
    /// opaque they are. Painted over black, then over white: what differs is what shows through.
    pub fn layer(&self, w: usize, h: usize) -> Option<([i32; 4], Vec<u32>)> {
        let k = h as f32 / 1080.0; let mut r = [i32::MAX, i32::MAX, i32::MIN, i32::MIN]; for q in &self.0 { let [x, y] = [q.at[0] * k + w as f32 / 2.0, q.at[1] * k]; for (i, v) in [x.floor() as i32 - 1, y.floor() as i32 - 1].into_iter().enumerate() { r[i] = r[i].min(v); } for (i, v) in [(x + q.at[2] * k).ceil() as i32 + 1, (y + q.at[3] * k).ceil() as i32 + 1].into_iter().enumerate() { r[i + 2] = r[i + 2].max(v); } }
        let r = [r[0].max(0), r[1].max(0), r[2].min(w as i32), r[3].min(h as i32)]; if r[0] >= r[2] || r[1] >= r[3] { return None; } let [black, white] = [0, 0xffffff].map(|c| { let mut p = vec![c; w * h]; self.paint(&mut p, w, h); p }); let mut o = Vec::with_capacity(((r[2] - r[0]) * (r[3] - r[1])) as usize);
        for y in r[1] as usize..r[3] as usize { for x in r[0] as usize..r[2] as usize { let (b, v) = (black[y * w + x], white[y * w + x]); let clear = (v >> 8 & 255).saturating_sub(b >> 8 & 255); o.push((255 - clear) << 24 | b); } } Some((r, o))
    }
}
/// Draws the sheets. Belongs to one thread.
pub struct Overlay { vk: Arc<Vk>, set: VkDescriptorSetLayout, layout: VkPipelineLayout, vs: VkShaderModule, fs: VkShaderModule, sampler: VkSampler, pipes: HashMap<VkFormat, VkPipeline>, letters: Image, staging: Buffer, arts: HashMap<(Art, u32, u32), (Image, Buffer)> }
impl Overlay {
    pub fn new(vk: Arc<Vk>) -> Overlay {
        let (set, layout) = vk.layout(VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT, 64); let edge = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE; let mut sampler = VkSampler(0);
        let i = VkSamplerCreateInfo { magFilter: VK_FILTER_LINEAR, minFilter: VK_FILTER_LINEAR, addressModeU: edge, addressModeV: edge, addressModeW: edge, ..Default::default() }; check(vk.vkCreateSampler(vk.device, &i, null(), &mut sampler), "sampler");
        Overlay { set, layout, vs: shader!(vk, "overlay.vert"), fs: shader!(vk, "overlay.frag"), sampler, pipes: HashMap::new(), letters: Image::default(), staging: Buffer::default(), arts: HashMap::new(), vk }
    }
    fn pixels(q: &Quad, k: f32) -> (u32, u32) { ((q.at[2] * k).round().max(1.0) as u32, (q.at[3] * k).round().max(1.0) as u32) }
    /// Over `area` of the picture `to`.
    pub fn draw(&mut self, c: VkCommandBuffer, sheet: &Sheet, to: VkImageView, f: VkFormat, area: VkRect2D) {
        if sheet.is_empty() { return; } let vk = self.vk.clone();
        if !self.letters.there() {
            let f = font(); self.staging = vk.buffer(f.picture.len() as u64, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, false); unsafe { std::ptr::copy_nonoverlapping(f.picture.as_ptr(), self.staging.data, f.picture.len()); } self.letters = vk.image(f.w, f.h, VK_FORMAT_R8_UNORM, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, VK_SAMPLE_COUNT_1_BIT, c);
            let r = VkBufferImageCopy { imageSubresource: VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, layerCount: 1, ..Default::default() }, imageExtent: VkExtent3D { width: f.w, height: f.h, depth: 1 }, ..Default::default() }; vk.vkCmdCopyBufferToImage(c, self.staging.buffer, self.letters.image, VK_IMAGE_LAYOUT_GENERAL, 1, &r);
        }
        for q in &sheet.0 { if let Some(a) = q.art { let size = Self::pixels(q, area.extent.height as f32 / 1080.0); self.arts.entry((a, size.0, size.1)).or_insert_with(|| {
            let d = a.dots(size.0 as usize, size.1 as usize); let b = vk.buffer(d.len() as u64 * 4, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, false); unsafe { std::ptr::copy_nonoverlapping(d.as_ptr().cast(), b.data, d.len() * 4); } let i = vk.image(size.0, size.1, VK_FORMAT_R8G8B8A8_UNORM, VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT, 1, VK_SAMPLE_COUNT_1_BIT, c);
            let r = VkBufferImageCopy { imageSubresource: VkImageSubresourceLayers { aspectMask: VK_IMAGE_ASPECT_COLOR_BIT, layerCount: 1, ..Default::default() }, imageExtent: VkExtent3D { width: size.0, height: size.1, depth: 1 }, ..Default::default() }; vk.vkCmdCopyBufferToImage(c, b.buffer, i.image, VK_IMAGE_LAYOUT_GENERAL, 1, &r); (i, b)
        }); } }
        let pipe = *self.pipes.entry(f).or_insert_with(|| vk.full_pipeline(self.layout, self.vs, self.fs, f, VK_SAMPLE_COUNT_1_BIT, true)); let a = VkRenderingAttachmentInfo { imageView: to, imageLayout: VK_IMAGE_LAYOUT_GENERAL, loadOp: VK_ATTACHMENT_LOAD_OP_LOAD, storeOp: VK_ATTACHMENT_STORE_OP_STORE, ..Default::default() };
        let r = VkRenderingInfo { renderArea: area, layerCount: 1, colorAttachmentCount: 1, pColorAttachments: &a, ..Default::default() }; vk.barrier(c); vk.vkCmdBeginRendering(c, &r); let (w, h) = (area.extent.width as f32, area.extent.height as f32); let k = h / 1080.0;
        let v = VkViewport { x: area.offset.x as f32, y: area.offset.y as f32, width: w, height: h, minDepth: 0.0, maxDepth: 1.0 }; vk.vkCmdSetViewport(c, 0, 1, &v); vk.vkCmdSetScissor(c, 0, 1, &area); vk.vkCmdSetDepthWriteEnable(c, 0); vk.vkCmdSetDepthCompareOp(c, VK_COMPARE_OP_ALWAYS); vk.give_texture(c, self.layout, self.sampler, self.letters.view); vk.vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, pipe);
        let mut given = self.letters.view;
        for q in &sheet.0 {
            let view = q.art.map_or(self.letters.view, |a| { let s = Self::pixels(q, k); self.arts[&(a, s.0, s.1)].0.view }); if view != given { given = view; vk.give_texture(c, self.layout, self.sampler, view); }
            let [mut x, mut y, mut qw, mut qh] = q.at; if q.art.is_some() { let s = Self::pixels(q, k); let half = w / 2.0; (x, y, qw, qh) = (((x * k + half).round() - half) / k, (y * k).round() / k, s.0 as f32 / k, s.1 as f32 / k); } let s = [q.more[1] * k, if q.more[0] == 1.0 { (q.more[1] * k * 3.0).clamp(1.0, (6.0 * q.more[1] * k).max(1.0)) } else { qw * k }]; let mut p = [0f32; 16];
            p[..4].copy_from_slice(&[x * k * 2.0 / w, y / 540.0 - 1.0, qw * k * 2.0 / w, qh / 540.0]); p[4..8].copy_from_slice(&q.uv); p[8..12].copy_from_slice(&q.color); p[12..].copy_from_slice(&[q.more[0], s[0], s[1], qh * k]);
            vk.vkCmdPushConstants(c, self.layout, VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT, 0, 64, p.as_ptr().cast()); vk.vkCmdDraw(c, 6, 1, 0, 0);
        }
        vk.vkCmdEndRendering(c); vk.barrier(c);
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        let vk = self.vk.clone(); let d = vk.device; for p in self.pipes.values() { vk.vkDestroyPipeline(d, *p, null()); } for m in [self.vs, self.fs] { vk.vkDestroyShaderModule(d, m, null()); }
        vk.vkDestroySampler(d, self.sampler, null()); vk.vkDestroyPipelineLayout(d, self.layout, null()); vk.vkDestroyDescriptorSetLayout(d, self.set, null()); for (mut i, mut b) in std::mem::take(&mut self.arts).into_values() { vk.destroy(&mut i); vk.destroy_buffer(&mut b); } vk.destroy(&mut self.letters); vk.destroy_buffer(&mut self.staging);
    }
}
