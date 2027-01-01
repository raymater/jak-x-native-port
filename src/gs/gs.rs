//! Software reference model of the Graphics Synthesizer: the yardstick for the Vulkan renderer, and what stands between
//! the game's registers and that renderer.
use super::queue::Shared;
use super::vram::{self, Vram};
use crate::core::hash::{Map64, bytes_of, hash_bytes, hash_wide};
use crate::core::stop::env_on;
use crate::core::simd::{_mm_cvttss_si32, _mm_set_ss};
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, LazyLock};
/// `n` bits of a register from bit `lo`.
#[inline(always)] pub fn f(v: u64, lo: u32, n: u32) -> u32 { (v >> lo & ((1 << n) - 1)) as u32 }
#[inline] fn int(v: f32) -> i32 { unsafe { _mm_cvttss_si32(_mm_set_ss(v)) } }
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Vertex { pub x: i32, pub y: i32, pub z: u32, pub c: [u8; 4], pub s: f32, pub t: f32, pub q: f32, pub u: i32, pub v: i32, pub fog: u8, pub rest: u32 } // rest: what rounding took from x and y, in 1/65536 of their unit
/// A camera of the game: how it turns places into positions on the screen (m, by lines), and where the middle of its view is.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
#[repr(C)]
pub struct Eye { pub m: [f32; 16], pub centre: [f32; 2], pub far: f32, pub rest: f32 }
/// Hardware renderer, when there is one.
pub trait Sink: Send {
    fn draw(&mut self, gs: &mut Gs, kind: u32, v: &[Vertex; 3]);
    /// Packed vertices of 48 bytes: texture, colour, position with fog.
    fn run(&mut self, gs: &mut Gs, p: &[u8]);
    fn holds(&mut self, gs: &Gs, tex0: u64) -> bool;
    /// Shows the picture the console would be sending out.
    fn vsync(&mut self, gs: &mut Gs, pmode: u64, fb: [u64; 2], disp: [u64; 2]);
    /// That picture, as shown, or the one in between that follows it.
    fn capture(&mut self, gs: &mut Gs, between: bool) -> (Vec<u32>, u32, u32);
    fn report(&self);
}
/// Per frame buffer: how many pixels were drawn, and how many of them were not black (diagnosis).
#[derive(Default, Clone, Copy)]
pub struct Tally { pub drawn: u64, pub lit: u64, pub tex_lit: u64, pub prims: u64, pub tex0: u64, pub alpha: u64, pub test: u64, pub prim: u32, pub rgba: u32 }
#[derive(Default, Clone, Copy)]
struct Tex { bp: u32, bw: u32, psm: u32, w: u32, h: u32, tfx: u32, tcc: bool, linear: bool, clamp: u64 }
#[derive(Default, Clone, Copy)]
struct Out { sx0: i32, sx1: i32, sy0: i32, sy1: i32, fbp: u32, fbw: u32, fpsm: u32, mask: u32, zbp: u32, zpsm: u32, zmask: bool, alpha: u64, test: u64, blend: bool, fba: bool }
#[derive(Default)]
struct Stored { data: Vec<u8>, used: u64, waiting: u32 }
struct Pending { buf: u64, pos: u64, size: u64, hash: u64, alive: bool, grid: Arc<Grid>, left: Blocks } // left: the blocks that memory does not have yet
/// A set of blocks of 256 bytes, and the pages of 8 KB they are in.
#[derive(Clone)]
pub struct Blocks { pages: [u64; 8], bits: [u64; 256] }
impl Default for Blocks { fn default() -> Blocks { Blocks { pages: [0; 8], bits: [0; 256] } } }
impl Blocks {
    pub fn set(&mut self, b: u32) { let b = b as usize & 0x3fff; self.pages[b >> 11] |= 1 << (b >> 5 & 63); self.bits[b >> 6] |= 1 << (b & 63); }
    fn meets(&self, o: &Blocks) -> bool { self.pages.iter().zip(&o.pages).any(|(a, b)| a & b != 0) && self.bits.iter().zip(&o.bits).fold(0, |s, (a, b)| s | a & b) != 0 }
    fn common(&self, o: &Blocks) -> Blocks { Blocks { pages: self.pages, bits: std::array::from_fn(|i| self.bits[i] & o.bits[i]) } }
    fn remove(&mut self, o: &Blocks) { for (a, b) in self.bits.iter_mut().zip(&o.bits) { *a &= !b; } }
    fn empty(&self) -> bool { self.bits.iter().fold(0, |s, a| s | a) == 0 }
    /// Is none of these outside `o`?
    fn within(&self, o: &Blocks) -> bool { self.bits.iter().zip(&o.bits).fold(0, |s, (a, b)| s | a & !b) == 0 }
    pub fn join(&mut self, o: &Blocks) { for (a, b) in self.pages.iter_mut().zip(&o.pages).chain(self.bits.iter_mut().zip(&o.bits)) { *a |= b; } }
}
/// Where the blocks of a rectangle lie: the same rectangles come back picture after picture.
struct Grid { at: Vec<Cell>, order: Vec<(u16, u32)>, size: (u32, u32), blocks: Blocks, covered: Blocks } // covered: those it fills completely; size: of a block, in points; order: the cells by block
struct Cell { block: u16, whole: bool, x: u16, y: u16 }
impl Grid {
    fn new(psm: u32, bp: u32, bw: u32, x0: u32, y0: u32, w: u32, h: u32) -> Grid {
        use vram::*; let part = matches!(psm, T8H | T4HL | T4HH | CT24 | Z24); let half = bits(psm) == 16; // `part`: leaves some bits of each word
        let (bx, by, shift) = if psm == T4 { (32, 16, 9) } else if psm == T8 { (16, 16, 8) } else if half { (16, 8, 7) } else { (8, 8, 6) }; let (xa, ya) = (x0 / bx * bx, y0 / by * by); let mut g = Grid { at: vec![], order: vec![], size: (bx, by), blocks: Blocks::default(), covered: Blocks::default() };
        for y in (ya..y0 + h).step_by(by as usize) { for x in (xa..x0 + w).step_by(bx as usize) {
            let block = address(psm, bp, bw, x & 2047, y & 2047) >> shift & 0x3fff; let whole = !part && x >= x0 && y >= y0 && x + bx <= x0 + w && y + by <= y0 + h;
            g.blocks.set(block); if whole { g.covered.set(block); } g.at.push(Cell { block: block as u16, whole, x: (x - xa) as u16, y: (y - ya) as u16 });
        } } g.order = g.at.iter().enumerate().map(|(i, c)| (c.block, i as u32)).collect(); g.order.sort_unstable(); g
    }
    /// The cells that hold these blocks, in no particular order but for those of a same block.
    fn cells(&self, of: &Blocks) -> impl Iterator<Item = &Cell> {
        of.bits.iter().enumerate().flat_map(|(i, b)| { let mut b = *b; std::iter::from_fn(move || { if b == 0 { return None; } let k = b.trailing_zeros(); b &= b - 1; Some((i as u32 * 64 + k) as u16) }) })
            .flat_map(|b| { let from = self.order.partition_point(|c| c.0 < b); self.order[from..].iter().take_while(move |c| c.0 == b).map(|c| &self.at[c.1 as usize]) })
    }
}
pub struct Gs {
    pub vram: Vram, pub sink: Option<Box<dyn Sink>>, hard: bool,
    pub source: Option<Arc<Shared>>, pub hashes: Map64<u64>, // names of data that stays in place, by address; to be emptied when it goes
    pub drawing: bool,                           // diagnosis: primitives can be skipped to fast-forward; transfers never are
    pub tally: BTreeMap<u32, Tally>, cur: Tally,
    pub trace: Option<Box<dyn Write + Send>>, pub probe: (i32, i32), line: String, line_count: u32, bounds: [i32; 4], // diagnosis: one line per run of primitives drawn with the same state
    pub r: [u64; 128],
    pub dirty: bool,                             // some drawing state changed since the last primitive
    // For the hardware renderer: `stamp` names the content of every 256-byte block, so that a texture is recognised wherever it lies.
    pub stamp: Box<[u64; 16384]>, pub slot: [u64; 16], pub uploads: u64, // name of each 16-colour part of the palette; counts changes of the memory
    pub page_up: [u64; 512], pub serial: u64,    // when each 8 KB page last received data
    up_hash: u64, up_open: bool, unique: u64,
    // Textures sent whole are kept by content and written to memory only when somebody reads it: most never are.
    store: Map64<Stored>, pending: Vec<Pending>, place: Map64<u32>, alive: usize, stored: usize, grids: Map64<Arc<Grid>>, gather: Vec<u8>, pouring: bool, cluts: Map64<Box<[u32; 256]>>,
    plain: bool,                                 // diagnosis: without these two short cuts
    pub rest: u32, pub tick: i64, pub eyes: [Eye; 2], pub exact: bool,              // `rest` for the next vertex; whether packets carry it
    pub(crate) q: [Vertex; 3], pub(crate) n: usize, pub(crate) z: u32, pub(crate) pos: u64, pub(crate) fog: u8, tex: Tex, out: Out, pub clut: [u32; 256],
    bit_buf: u64, bit_count: u32, tx: u32, ty: u32, active: bool,
}
impl Default for Gs { fn default() -> Self { Self::new() } }
impl Gs {
    pub fn new() -> Gs {
        Gs {
            vram: Vram::new(), sink: None, hard: false, source: None, hashes: Default::default(), drawing: true, tally: BTreeMap::new(), cur: Tally::default(), trace: None, probe: (-1, -1), line: String::new(), line_count: 0, bounds: [0; 4],
            r: [0; 128], dirty: true, stamp: vec![0; 16384].into_boxed_slice().try_into().unwrap(), slot: [0; 16], uploads: 1, page_up: [0; 512], serial: 1, up_hash: 0, up_open: false, unique: 0,
            store: Default::default(), pending: vec![], place: Default::default(), tick: 0, alive: 0, stored: 0, grids: Default::default(), gather: vec![], pouring: false, cluts: Default::default(), plain: env_on("PS2RT_PLAIN_GS"), rest: 0, eyes: Default::default(), exact: false,
            q: [Vertex::default(); 3], n: 0, z: 0, pos: 0, fog: 0, tex: Tex::default(), out: Out::default(), clut: [0; 256], bit_buf: 0, bit_count: 0, tx: 0, ty: 0, active: false,
        }
    }
    pub fn hard(&self) -> bool { self.hard }
    pub fn attach(&mut self, sink: Box<dyn Sink>) { self.sink = Some(sink); self.hard = true; }
    /// Lends the renderer out, so that it can use this object while it works.
    pub fn with_sink<T>(&mut self, go: impl FnOnce(&mut Gs, &mut dyn Sink) -> T) -> T { let mut s = self.sink.take().expect("renderer in use"); let r = go(self, &mut *s); self.sink = Some(s); r }
    /// The drawing context in use, 0 or 1.
    #[inline] pub fn context(&self) -> usize { (self.r[0] >> 9 & 1) as usize }
    pub fn expand16(&self, v: u32) -> u32 {
        let a = self.r[0x3b]; let alpha = if v & 0x8000 != 0 { f(a, 32, 8) } else if f(a, 15, 1) != 0 && v & 0x7fff == 0 { 0 } else { f(a, 0, 8) };
        (v & 31) << 3 | (v & 0x3e0) << 6 | (v & 0x7c00) << 9 | alpha << 24
    }
    fn load_clut(&mut self, t: u64) {
        if f(t, 61, 3) == 0 { return; }
        let (psm, bp, cp, csa) = (f(t, 20, 6), f(t, 37, 14), f(t, 51, 4), f(t, 56, 5)); let n = if matches!(psm, vram::T4 | vram::T4HL | vram::T4HH) { 16u32 } else { 256 };
        if psm != vram::T8 && psm != vram::T8H && n == 256 { return; }
        let csm2 = f(t, 55, 1) != 0;
        if self.hard { // the same colours are loaded again and again: recognise them by name
            let s = |i: u32| self.stamp[((bp + i) & 0x3fff) as usize]; let mut k = [cp as u64 | (n as u64) << 8, self.r[0x3b], s(0), s(1), s(2), s(3)]; if csm2 { self.unique += 1; k[2] = self.unique; }
            let name = hash_bytes(&bytes_of(&k)[..if n == 16 { 24 } else { 48 }], 3); let mut same = true;
            for i in 0..n / 16 { let s = &mut self.slot[((csa + i) & 15) as usize]; let v = name.wrapping_add((i as u64).wrapping_mul(0x9e3779b97f4a7c15)); if *s != v { *s = v; same = false; } }
            if same { return; }
            self.dirty = true;
            if !csm2 {
                if let Some(c) = self.cluts.get(&name) { for k in 0..n { self.clut[((csa * 16 + k) & 255) as usize] = c[k as usize]; } return; }
                let mut need = Blocks::default(); for i in 0..n.div_ceil(64) { need.set(bp + i); } self.settle_blocks(need); self.read_clut(t, n);
                let mut c = Box::new([0; 256]); for k in 0..n { c[k as usize] = self.clut[((csa * 16 + k) & 255) as usize]; }
                self.cluts.insert(name, c); if self.cluts.len() > 8192 { self.cluts.clear(); } return;
            }
            self.settle();
        }
        self.read_clut(t, n);
    }
    fn read_clut(&mut self, t: u64, n: u32) {
        // The palette is a small rectangle in memory: positions relative to its first element never change.
        static PLACE: LazyLock<[[u16; 512]; 3]> = LazyLock::new(|| [vram::CT32, vram::CT16, vram::CT16S].map(|p| std::array::from_fn(|i| { let i = i as u32;
            (if i < 256 { vram::address(p, 0, 1, (i & 7) | (i >> 1 & 8), (i >> 4 & 14) | (i >> 3 & 1)) } else { vram::address(p, 0, 1, i & 7, i >> 3 & 1) }) as u16 })));
        let (bp, cp, csa) = (f(t, 37, 14), f(t, 51, 4), f(t, 56, 5)); let csm2 = f(t, 55, 1) != 0; let tc = self.r[0x1c]; let wide = vram::bits(cp) != 16; let alpha = f(self.r[0x3b], 0, 8) << 24;
        let at = &PLACE[if wide { 0 } else if cp == vram::CT16 { 1 } else { 2 }][if n == 16 { 256 } else { 0 }..]; let base = bp * if wide { 64 } else { 128 };
        for i in 0..n {
            let v = if csm2 { self.vram.read(cp, bp, f(tc, 0, 6), f(tc, 6, 6) * 16 + i, f(tc, 12, 10)) } else if wide { self.vram.word(base + at[i as usize] as u32) } else { self.vram.half(base + at[i as usize] as u32) as u32 };
            self.clut[((csa * 16 + i) & 255) as usize] = if cp == vram::CT32 { v } else if wide { (v & 0xffffff) | alpha } else { self.expand16(v) };
        }
    }
    fn setup(&mut self) {
        let r = &self.r; let (p, c) = (r[0], self.context()); let (t, b, z, s) = (r[6 + c], r[0x4c + c], r[0x4e + c], r[0x40 + c]);
        self.tex = Tex { bp: f(t, 0, 14), bw: f(t, 14, 6), psm: f(t, 20, 6), w: 1 << f(t, 26, 4).min(10), h: 1 << f(t, 30, 4).min(10), tfx: f(t, 35, 2), tcc: f(t, 34, 1) != 0, linear: f(r[0x14 + c], 5, 1) != 0, clamp: r[8 + c] };
        self.out = Out { sx0: f(s, 0, 11) as i32, sx1: f(s, 16, 11) as i32, sy0: f(s, 32, 11) as i32, sy1: f(s, 48, 11) as i32, fbp: f(b, 0, 9) * 32, fbw: f(b, 16, 6), fpsm: f(b, 24, 6), mask: (b >> 32) as u32, zbp: f(z, 0, 9) * 32, zpsm: f(z, 24, 4) | 0x30, zmask: f(z, 32, 1) != 0, alpha: r[0x42 + c], test: r[0x47 + c], blend: p >> 6 & 1 != 0, fba: r[0x4a + c] & 1 != 0 };
    }
    pub fn write(&mut self, reg: u32, v: u64) {
        let reg = (reg & 127) as usize; if reg & 0x7c == 0x50 { self.pour(); } if self.r[reg] != v { self.r[reg] = v; if reg == 0 || (reg > 5 && reg != 0x0a && reg != 0x0c && reg != 0x0d) { self.dirty = true; } }
        match reg {
            0x00 => self.n = 0,
            0x04 | 0x0c => { self.pos = v; self.z = (v >> 32) as u32 & 0xffffff; self.fog = (v >> 56) as u8; self.kick(reg == 4); } // XYZF: 24-bit depth plus fog
            0x05 | 0x0d => { self.pos = v; self.z = (v >> 32) as u32; self.fog = (self.r[0x0a] >> 56) as u8; self.kick(reg == 5); }
            0x06 | 0x07 => self.load_clut(v),
            0x16 | 0x17 => { let m = 0xffffffe003f00000; let t = (self.r[reg - 0x10] & !m) | (v & m); self.r[reg - 0x10] = t; self.load_clut(t); } // TEX2
            0x53 => {
                if self.trace.is_some() { self.trace_end(); let (b, o, s) = (self.r[0x50], self.r[0x51], self.r[0x52]);
                    let l = format!("move dir={} src={:04x}/{}/{:02x} dst={:04x}/{}/{:02x} at={},{} from={},{} size={}x{}", v & 3, f(b, 0, 14), f(b, 16, 6), f(b, 24, 6), f(b, 32, 14), f(b, 48, 6), f(b, 56, 6), f(o, 32, 11), f(o, 48, 11), f(o, 0, 11), f(o, 16, 11), f(s, 0, 12), f(s, 32, 12)); self.say(&l); }
                if self.hard { if self.up_open { self.stamp_upload(false); } let (b, q) = (self.r[0x50], self.r[0x51]); self.up_hash = hash_bytes(bytes_of(&[f(b, 56, 6) as u64, self.r[0x52], (f(q, 32, 6) | f(q, 48, 5) << 6) as u64]), 7); }
                self.active = v & 3 == 0; self.tx = 0; self.ty = 0; self.bit_count = 0; self.bit_buf = 0; if v & 3 == 2 { self.transfer_local(); }
            }
            0x54 => self.image(&v.to_le_bytes()),
            _ => {}
        }
    }
    pub fn image(&mut self, p: &[u8]) { if self.active { self.image_data(p); if !self.active && self.up_open { self.stamp_upload(false); } } }
    fn image_data(&mut self, mut p: &[u8]) {
        let (b, pos, sz) = (self.r[0x50], self.r[0x51], self.r[0x52]); let (bp, bw, psm, w, h, x0, y0) = (f(b, 32, 14), f(b, 48, 6), f(b, 56, 6), f(sz, 0, 12), f(sz, 32, 12), f(pos, 32, 11), f(pos, 48, 11)); let n = vram::bits(psm);
        if w == 0 || h == 0 { self.active = false; return; }
        if self.hard {
            let all = (w as u64 * h as u64 * n as u64).div_ceil(8) as usize; // sent in several pieces: put together first
            if !self.pouring && !self.plain && (!self.gather.is_empty() || (self.tx == 0 && self.ty == 0 && self.bit_count == 0 && !self.up_open && p.len() < all)) {
                let more = all - self.gather.len(); if p.len() < more { self.gather.extend_from_slice(p); return; }
                let mut g = std::mem::take(&mut self.gather); g.extend_from_slice(&p[..more]); self.image_data(&g); g.clear(); if g.capacity() <= 1 << 20 { self.gather = g; } return;
            }
            let whole = self.tx == 0 && self.ty == 0 && self.bit_count == 0 && !self.up_open && p.len() >= all;
            if whole && all >= 1024 && self.source.as_ref().is_some_and(|s| s.lasting(&p[..all])) { let (name, seed) = (hash_bytes(bytes_of(&[p.as_ptr() as usize as u64, self.up_hash]), 9), self.up_hash); self.up_hash = *self.hashes.entry(name).or_insert_with(|| hash_wide(&p[..all], seed)); }
            else { self.up_hash = hash_wide(if whole { &p[..all] } else { p }, self.up_hash); }
            if whole && self.stamp_upload(true) { self.active = false; return; } // sent again unchanged
            if whole && !self.plain && (w as u64 * n as u64) & 7 == 0 { self.defer(&p[..all]); self.active = false; self.stamp_upload(false); return; }
            let g = self.upload_grid(); self.settle_blocks(g.blocks.clone()); self.up_open = true;
        }
        while self.active {
            if self.bit_count == 0 && self.tx * n & 7 == 0 { // whole pixels from here on: write the longest run the data allows
                let mut run = ((w - self.tx) as u64).min(p.len() as u64 * 8 / n as u64) as u32; if n == 4 && run < w - self.tx { run &= !1; }
                let used = ((run * n + 7) / 8) as usize; // an odd 4-bit row shares its last byte with the next row
                if run != 0 && run * n & 7 == 0 {
                    self.vram.write_row(psm, bp, bw, x0 + self.tx, (y0 + self.ty) & 2047, run, p); p = &p[used..]; self.tx += run;
                    if self.tx >= w { self.tx = 0; self.ty += 1; if self.ty >= h { self.active = false; } }
                    continue;
                }
            }
            while self.bit_count < n { let Some((&b, rest)) = p.split_first() else { return }; self.bit_buf |= (b as u64) << self.bit_count; self.bit_count += 8; p = rest; }
            self.vram.write(psm, bp, bw, (x0 + self.tx) & 2047, (y0 + self.ty) & 2047, (self.bit_buf & ((1 << n) - 1)) as u32);
            self.bit_buf >>= n; self.bit_count -= n; self.tx += 1;
            if self.tx >= w { self.tx = 0; self.ty += 1; if self.ty >= h { self.active = false; } }
        }
    }
    /// What has come of a transfer that is not complete goes to memory after all.
    fn pour(&mut self) { if self.gather.is_empty() { return; } let g = std::mem::take(&mut self.gather); self.pouring = true; self.image(&g); self.pouring = false; }
    /// `buf`: address, width and format as in the registers; then the corner and the size of the rectangle.
    fn grid(&mut self, buf: u32, at: (u32, u32), size: (u32, u32)) -> Arc<Grid> {
        if self.grids.len() > 8192 { self.grids.clear(); } let name = hash_bytes(bytes_of(&[buf as u64 | (at.0 as u64) << 32 | (at.1 as u64) << 48, size.0 as u64 | (size.1 as u64) << 32]), 13);
        self.grids.entry(name).or_insert_with(|| { let b = buf as u64; Arc::new(Grid::new(f(b, 24, 6), f(b, 0, 14), f(b, 16, 6), at.0, at.1, size.0, size.1)) }).clone()
    }
    fn upload_grid(&mut self) -> Arc<Grid> { let (b, pos, sz) = (self.r[0x50], self.r[0x51], self.r[0x52]); self.grid((b >> 32) as u32 & 0x3f3f3fff, (f(pos, 32, 11), f(pos, 48, 11)), (f(sz, 0, 12), f(sz, 32, 12))) }
    /// Names the blocks the last transfer wrote. With `compare`: only tells whether memory already holds this very data.
    fn stamp_upload(&mut self, compare: bool) -> bool {
        if !compare { self.up_open = false; self.uploads += 1; } self.dirty = true; self.serial += 1; let g = self.upload_grid();
        for c in &g.at {
            let at = c.block as usize; let s = hash_bytes(bytes_of(&[self.up_hash, (c.x as u64) << 32 | c.y as u64]), if c.whole { 1 } else { self.stamp[at].wrapping_add(2) }); self.page_up[at >> 5] = self.serial;
            if !compare { self.stamp[at] = s; } else if self.stamp[at] != s { return false; }
        }
        true
    }
    fn drop_pending(&mut self, i: usize) { let q = &mut self.pending[i]; if !q.alive { return; } q.alive = false; self.alive -= 1; if let Some(s) = self.store.get_mut(&q.hash) { s.waiting -= 1; } }
    fn defer(&mut self, p: &[u8]) {
        let serial = self.serial; let s = self.store.entry(self.up_hash).or_default(); s.used = serial; if s.data.is_empty() { s.data = p.to_vec(); self.stored += p.len(); } s.waiting += 1;
        let k = [self.r[0x50] >> 32, self.r[0x51] >> 32 & 0x7ff07ff, self.r[0x52]]; let at = self.pending.len() as u32; // the very same rectangle again: the former content is gone
        if let Some(old) = self.place.insert(hash_bytes(bytes_of(&k), 5), at) { self.drop_pending(old as usize); }
        let grid = self.upload_grid(); self.pending.push(Pending { buf: k[0], pos: k[1], size: k[2], hash: self.up_hash, alive: true, left: grid.blocks.clone(), grid }); self.alive += 1; if self.pending.len() > 512 { self.tidy(); }
        if self.stored > 256 << 20 { self.settle(); let stored = &mut self.stored; self.store.retain(|_, s| { let go = s.used + 4000 < serial || *stored > 384 << 20; if go { *stored -= s.data.len(); } !go }); }
    }
    /// Forgets the uploads of which nothing is left: later ones cover them.
    fn tidy(&mut self) {
        let mut covered = Blocks::default(); for i in (0..self.pending.len()).rev() { if !self.pending[i].alive { continue; } let g = self.pending[i].grid.clone(); if self.pending[i].left.within(&covered) { self.drop_pending(i); } else { covered.join(&g.covered); } }
        self.pending.retain(|q| q.alive); self.place.clear(); for (i, q) in self.pending.iter().enumerate() { self.place.insert(hash_bytes(bytes_of(&[q.buf, q.pos, q.size]), 5), i as u32); } if self.pending.len() > 384 { self.settle(); }
    }
    /// Writes the uploads that are still waiting into `vram`.
    pub fn settle(&mut self) { self.settle_these(None); }
    /// Only these blocks. The game sends its textures in long strips, of which a palette or a small picture needs very little.
    pub fn settle_blocks(&mut self, need: Blocks) { self.settle_these(Some(need)); }
    /// The blocks of a texture.
    pub fn settle_texture(&mut self, levels: impl Iterator<Item = (u32, u32, u32, [u32; 4])>) { let mut need = Blocks::default(); for (psm, bp, bw, [x, y, w, h]) in levels { let g = self.grid(bp | bw << 16 | psm << 24, (x, y), (w, h)); need.join(&g.blocks); } self.settle_blocks(need); }
    fn settle_these(&mut self, need: Option<Blocks>) {
        self.pour(); if self.alive == 0 { return; } let mut done = vec![];
        for (i, q) in self.pending.iter_mut().enumerate() {
            if !q.alive || need.as_ref().is_some_and(|n| !n.meets(&q.left)) { continue; }
            let psm = f(q.buf, 24, 6); let (bp, bw, n) = (f(q.buf, 0, 14), f(q.buf, 16, 6), vram::bits(psm)); let (w, h, x0, y0) = (f(q.size, 0, 12), f(q.size, 32, 12), f(q.pos, 0, 11), f(q.pos, 16, 11)); let row = (w * n / 8) as usize; let data = &self.store[&q.hash].data; let (bx, by) = q.grid.size; let (xa, ya) = (x0 / bx * bx, y0 / by * by);
            if need.is_none() && q.left.bits == q.grid.blocks.bits { for y in 0..h { self.vram.write_row(psm, bp, bw, x0, (y0 + y) & 2047, w, &data[row * y as usize..]); } }
            else {
                let now = need.as_ref().map(|n| n.common(&q.left)); for c in q.grid.cells(now.as_ref().unwrap_or(&q.left)) {
                    let (x, y) = (xa + c.x as u32, ya + c.y as u32); let (l, r) = (x.max(x0), (x + bx).min(x0 + w)); let skip = (l - x0) * n;
                    for y in y.max(y0)..(y + by).min(y0 + h) { let d = &data[row * (y - y0) as usize..]; if skip & 7 == 0 { self.vram.write_row(psm, bp, bw, l & 2047, y & 2047, r - l, &d[skip as usize / 8..]); } else { for x in l..r { let k = x - x0; self.vram.write(psm, bp, bw, x & 2047, y & 2047, (d[k as usize / 2] >> ((k & 1) * 4) & 15) as u32); } } }
                }
            }
            match &need { Some(n) => { q.left.remove(n); if q.left.empty() { done.push(i); } } None => done.push(i) }
        }
        for i in done { self.drop_pending(i); } if self.alive == 0 { self.pending.clear(); self.place.clear(); }
    }
    /// The game mixes palettes by drawing them: pictures of 16x16 are drawn here, in memory, where palettes are read from.
    #[inline] fn small(&self) -> bool { let c = self.context(); let (s, b) = (self.r[0x40 + c], self.r[0x4c + c]); (s >> 16 & 2047) < 16 && (s >> 48 & 2047) < 16 && b >> 16 & 63 == 1 && b >> 24 & 63 == 0 }
    fn draw_small(&mut self, kind: u32) -> bool {
        let c = self.context(); let page = f(self.r[0x4c + c], 0, 9); let t = self.r[6 + c]; let mut need = Blocks::default(); for i in 0..4 { need.set(page * 32 + i); }
        if self.r[0] & 16 != 0 { if self.with_sink(|g, s| s.holds(g, t)) { return false; } let g = self.grid((t & 0xfffff) as u32 & 0x3fff | f(t, 14, 6) << 16 | f(t, 20, 6) << 24, (0, 0), (1 << f(t, 26, 4).min(10), 1 << f(t, 30, 4).min(10))); need.join(&g.blocks); }
        self.settle_blocks(need); self.raster(kind); self.uploads += 1; self.serial += 1; self.page_up[page as usize] = self.serial; self.dirty = true;
        for i in 0..4 { let b = page as usize * 32 + i; self.stamp[b] = hash_bytes(&self.vram.mem[b * 256..][..256], 11); } // named by content: a palette that comes back is recognised
        true
    }
    /// Packed vertices of 48 bytes (texture, colour, position with fog): the form nearly all of them come in. False if they must go one register at a time.
    pub fn vertices(&mut self, p: &[u8]) -> bool {
        let prim = self.r[0] as u32; let kind = prim & 7; if self.plain || !self.hard || !self.drawing || self.trace.is_some() || !(3..=5).contains(&kind) || prim & 0x108 != 8 || self.small() { return false; }
        self.with_sink(|g, s| s.run(g, p)); true
    }
    fn transfer_local(&mut self) {
        let (b, pos, sz) = (self.r[0x50], self.r[0x51], self.r[0x52]); let size = (f(sz, 0, 12), f(sz, 32, 12)); let mut need = Blocks::default();
        for g in [self.grid(b as u32 & 0x3f3f3fff, (f(pos, 0, 11), f(pos, 16, 11)), size), self.upload_grid()] { need.join(&g.blocks); } self.settle_blocks(need);
        if self.hard { self.up_hash = self.serial.wrapping_mul(0x9e3779b97f4a7c15); self.stamp_upload(false); } // content seen nowhere else
        let (b, pos, sz) = (self.r[0x50], self.r[0x51], self.r[0x52]); let (w, h, dir) = (f(sz, 0, 12), f(sz, 32, 12), f(pos, 59, 2));
        for j in 0..h { for i in 0..w {
            let x = if dir & 2 != 0 { w - 1 - i } else { i }; let y = if dir & 1 != 0 { h - 1 - j } else { j };
            let v = self.vram.read(f(b, 24, 6), f(b, 0, 14), f(b, 16, 6), (f(pos, 0, 11) + x) & 2047, (f(pos, 16, 11) + y) & 2047);
            self.vram.write(f(b, 56, 6), f(b, 32, 14), f(b, 48, 6), (f(pos, 32, 11) + x) & 2047, (f(pos, 48, 11) + y) & 2047, v);
        } }
    }
    // ---- trace
    fn say(&mut self, l: &str) { if let Some(t) = &mut self.trace { let _ = writeln!(t, "{l}"); } }
    pub fn trace_end(&mut self) { if self.trace.is_some() && self.line_count > 0 { let b = self.bounds.map(|v| v >> 4); let l = format!("{} n={} box={},{}..{},{}", self.line, self.line_count, b[0], b[1], b[2], b[3]); self.say(&l); } self.line_count = 0; }
    fn trace_draw(&mut self, kind: u32) {
        let r = &self.r; let (p, c) = (r[0] as u32, self.context()); let (b, z, t, a, e, x, t1) = (r[0x4c + c], r[0x4e + c], r[6 + c], r[0x42 + c], r[0x47 + c], r[0x40 + c], r[0x14 + c]);
        let mut l = format!("draw prim={:03x} fb={:03x}/{}/{:02x} mask={:08x} z={:03x}/{:x}{} test={:05x} sc={}-{},{}-{}", p & 0x7ff, f(b, 0, 9), f(b, 16, 6), f(b, 24, 6), b >> 32, f(z, 0, 9), f(z, 24, 4), if f(z, 32, 1) != 0 { "m" } else { "" }, e & 0x7ffff, f(x, 0, 11), f(x, 16, 11), f(x, 32, 11), f(x, 48, 11));
        if p & 64 != 0 { l += &format!(" alpha={:02x}/{:02x}", f(a, 0, 8), f(a, 32, 8)); }
        if p & 16 != 0 { l += &format!(" tex={:04x}/{}/{:02x} {}x{} tfx={}{} cb={:04x}/{:x}/{} tex1={:x} clamp={:x} mip={:x}", f(t, 0, 14), f(t, 14, 6), f(t, 20, 6), 1 << f(t, 26, 4), 1 << f(t, 30, 4), f(t, 35, 2), if f(t, 34, 1) != 0 { "a" } else { "" }, f(t, 37, 14), f(t, 51, 4), f(t, 56, 5), t1, r[8 + c], if f(t1, 2, 3) != 0 { r[0x34 + c] } else { 0 }); }
        if r[0x4a + c] & 1 != 0 { l += " fba"; } if r[0x49] & 1 != 0 { l += " pabe"; } if r[0x46] & 1 == 0 { l += " wrapcol"; } if r[0x45] & 1 != 0 { l += " dither"; }
        if self.line != l { self.trace_end(); self.line = l; }
        let v = match kind { 6 | 1 | 2 => 2, 0 => 1, _ => 3 }; if self.line_count == 0 { self.bounds = [1 << 20, 1 << 20, -(1 << 20), -(1 << 20)]; } self.line_count += 1;
        for q in &self.q[..v] { let b = &mut self.bounds; *b = [b[0].min(q.x), b[1].min(q.y), b[2].max(q.x), b[3].max(q.y)]; }
    }
    // ---- drawing
    fn kick(&mut self, draw: bool) {
        const NEED: [usize; 8] = [1, 2, 2, 3, 3, 3, 2, 9];
        let kind = self.r[0] as u32 & 7; if kind == 7 { return; }
        let (pos, rgba, st, uv, off) = (self.pos, self.r[1], self.r[2], self.r[3], self.r[0x18 + self.context()]);
        self.q[self.n] = Vertex {
            x: f(pos, 0, 16) as i32 - f(off, 0, 16) as i32, y: f(pos, 16, 16) as i32 - f(off, 32, 16) as i32, z: self.z, c: (rgba as u32).to_le_bytes(), s: f32::from_bits(st as u32), t: f32::from_bits((st >> 32) as u32), q: f32::from_bits((rgba >> 32) as u32),
            u: f(uv, 0, 14) as i32, v: f(uv, 16, 14) as i32, fog: self.fog, rest: self.rest,
        };
        self.rest = 0; self.n += 1; if self.n < NEED[kind as usize] { return; }
        if draw && self.trace.is_some() { self.trace_draw(kind); }
        if draw && self.drawing {
            if !self.hard { self.raster(kind); }
            else if !self.small() || !self.draw_small(kind) { let q = self.q; self.with_sink(|g, s| s.draw(g, kind, &q)); }
        }
        match kind { 4 => { self.q[0] = self.q[1]; self.q[1] = self.q[2]; self.n = 2; } 5 => { self.q[1] = self.q[2]; self.n = 2; } 2 => { self.q[0] = self.q[1]; self.n = 1; } _ => self.n = 0 }
    }
    fn raster(&mut self, kind: u32) {
        self.setup(); let c = self.context(); let key = self.out.fbp / 32 | self.out.fbw << 9; let r = &self.r; let was = self.tally.get(&key).copied().unwrap_or_default();
        self.cur = Tally { prims: was.prims + 1, tex0: r[6 + c], alpha: r[0x42 + c], test: r[0x47 + c], prim: r[0] as u32, rgba: r[1] as u32, ..was };
        let q = self.q; if kind == 6 { self.sprite(&q[0], &q[1]); } else if kind >= 3 { self.triangle(&q[0], &q[1], &q[2]); }
        self.tally.insert(key, self.cur);
    }
    fn texel(&self, u: i32, v: i32) -> u32 {
        let wrap = |x: i32, mode: u32, lo: u32, hi: u32, size: i32| (match mode { 0 => x & (size - 1), 1 => x.clamp(0, size - 1), 2 => if x < lo as i32 { lo as i32 } else if x > hi as i32 { hi as i32 } else { x }, _ => ((x as u32 & lo) | hi) as i32 }) as u32;
        let t = &self.tex; let k = t.clamp; let u = wrap(u, f(k, 0, 2), f(k, 4, 10), f(k, 14, 10), t.w as i32); let v = wrap(v, f(k, 2, 2), f(k, 24, 10), f(k, 34, 10), t.h as i32);
        let x = self.vram.read(t.psm, t.bp, t.bw, u, v);
        match t.psm {
            vram::T8 | vram::T8H => self.clut[x as usize],
            vram::T4 | vram::T4HL | vram::T4HH => self.clut[((f(self.r[6 + self.context()], 56, 5) * 16 + x) & 255) as usize],
            vram::CT16 | vram::CT16S => self.expand16(x),
            vram::CT24 => x | if f(self.r[0x3b], 15, 1) != 0 && x == 0 { 0 } else { f(self.r[0x3b], 0, 8) } << 24,
            _ => x,
        }
    }
    fn pixel(&mut self, x: i32, y: i32, mut z: u32, col: [f32; 4], mut u: f32, mut v: f32, fog: f32) {
        let o = self.out; let p = self.r[0] as u32; let mut c = col.map(|v| int(v).clamp(0, 255)); let (px, py) = (x as u32, y as u32);
        if p & 16 != 0 {
            let t: [i32; 4];
            if self.tex.linear {
                u -= 0.5; v -= 0.5; let (fu, fv) = (u.floor(), v.floor()); let (a, b) = (u - fu, v - fv); let (iu, iv) = (int(fu), int(fv)); let (ju, jv) = (iu.wrapping_add(1), iv.wrapping_add(1));
                let k = [self.texel(iu, iv), self.texel(ju, iv), self.texel(iu, jv), self.texel(ju, jv)];
                t = std::array::from_fn(|i| { let g = |n: usize| (k[n] >> (i * 8) & 255) as f32; int((g(0) * (1.0 - a) + g(1) * a) * (1.0 - b) + (g(2) * (1.0 - a) + g(3) * a) * b) });
            } else { let k = self.texel(int(u.floor()), int(v.floor())); t = std::array::from_fn(|i| (k >> (i * 8) & 255) as i32); }
            let va = c[3]; self.cur.tex_lit += (t[0] | t[1] | t[2] != 0) as u64; let tfx = self.tex.tfx;
            for i in 0..3 { c[i] = if tfx == 1 { t[i] } else { ((t[i] * c[i] >> 7) + if tfx >= 2 { va } else { 0 }).min(255) }; }
            if self.tex.tcc { c[3] = match tfx { 0 => (t[3] * va >> 7).min(255), 2 => (t[3] + va).min(255), _ => t[3] }; }
        }
        if p & 32 != 0 { let g = int(fog); for i in 0..3 { c[i] = (c[i] * g + f(self.r[0x3d], i as u32 * 8, 8) as i32 * (256 - g)) >> 8; } }
        let t = o.test; let (mut wc, mut wz, mut wa) = (true, !o.zmask, true);
        if f(t, 0, 1) != 0 {
            let (r, a) = (f(t, 4, 8) as i32, c[3]); let ok = match f(t, 1, 3) { 0 => false, 1 => true, 2 => a < r, 3 => a <= r, 4 => a == r, 5 => a >= r, 6 => a > r, _ => a != r };
            if !ok { match f(t, 12, 2) { 0 => return, 1 => wz = false, 2 => wc = false, _ => { wz = false; wa = false; } } }
        }
        let d = self.vram.read(o.fpsm, o.fbp, o.fbw, px, py); let half = vram::bits(o.fpsm) == 16;
        if f(t, 14, 1) != 0 && (if half { d >> 15 & 1 } else { d >> 31 }) != f(t, 15, 1) && o.fpsm != vram::CT24 { return; }
        if f(t, 16, 1) != 0 {
            let zt = f(t, 17, 2); if zt == 0 { return; }
            z = z.min(match vram::bits(o.zpsm) { 16 => 0xffff, 24 => 0xffffff, _ => !0 });
            if zt >= 2 { let dz = self.vram.read(o.zpsm, o.zbp, o.fbw, px, py); if if zt == 2 { z < dz } else { z <= dz } { return; } }
            if wz { self.vram.write(o.zpsm, o.zbp, o.fbw, px, py, z); }
        }
        if !wc { return; }
        let d32 = if half { (d & 31) << 3 | (d & 0x3e0) << 6 | (d & 0x7c00) << 9 | (d & 0x8000) << 16 } else if o.fpsm == vram::CT24 { d | 0x80000000 } else { d };
        if o.blend && !(f(self.r[0x49], 0, 1) != 0 && c[3] & 0x80 == 0) {
            let q = o.alpha; let k = match f(q, 4, 2) { 0 => c[3], 1 => (d32 >> 24) as i32, _ => f(q, 32, 8) as i32 };
            for i in 0..3 { let pick = [c[i], (d32 >> (i * 8) & 255) as i32, 0, 0]; let g = |n| pick[f(q, n, 2) as usize]; c[i] = ((g(0) - g(2)) * k >> 7) + g(6); }
        }
        for v in &mut c[..3] { *v = if self.r[0x46] & 1 != 0 { (*v).clamp(0, 255) } else { *v & 255 }; }
        if o.fba { c[3] |= 0x80; }
        let mut s = c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16 | (c[3] as u32) << 24; let m = o.mask | if wa { 0 } else { 0xff000000 }; s = (s & !m) | (d32 & m);
        if self.trace.is_some() && (x, y) == self.probe {
            let mut l = format!("hit {} | z={z:08x} color={s:08x} old={d32:08x}", self.line);
            for w in &self.q { l += &format!(" ({:.1},{:.1},{:08x} st={},{},{} c={:02x}{:02x}{:02x}{:02x})", w.x as f32 / 16.0, w.y as f32 / 16.0, w.z, w.s, w.t, w.q, w.c[0], w.c[1], w.c[2], w.c[3]); } self.say(&l);
        }
        self.cur.drawn += 1; self.cur.lit += (s & 0xffffff != 0) as u64;
        self.vram.write(o.fpsm, o.fbp, o.fbw, px, py, if half { (s >> 3 & 31) | (s >> 6 & 0x3e0) | (s >> 9 & 0x7c00) | (s >> 16 & 0x8000) } else { s });
    }
    fn sprite(&mut self, a: &Vertex, b: &Vertex) {
        if a.x == b.x || a.y == b.y { return; }
        let o = self.out; let x0 = ((a.x.min(b.x) + 15) >> 4).max(o.sx0); let x1 = ((a.x.max(b.x) + 15) >> 4).min(o.sx1 + 1); let y0 = ((a.y.min(b.y) + 15) >> 4).max(o.sy0); let y1 = ((a.y.max(b.y) + 15) >> 4).min(o.sy1 + 1);
        let uv = self.r[0] >> 8 & 1 != 0; let q = if b.q == 0.0 { 1.0 } else { b.q }; let (w, h) = (self.tex.w as f32, self.tex.h as f32); let c = b.c.map(|v| v as f32);
        let at = |p: &Vertex| if uv { (p.u as f32 / 16.0, p.v as f32 / 16.0) } else { (p.s / q * w, p.t / q * h) }; let ((ua, va), (ub, vb)) = (at(a), at(b));
        for y in y0..y1 { for x in x0..x1 { self.pixel(x, y, b.z, c, ua + (ub - ua) * (x * 16 - a.x) as f32 / (b.x - a.x) as f32, va + (vb - va) * (y * 16 - a.y) as f32 / (b.y - a.y) as f32, b.fog as f32); } }
    }
    fn triangle(&mut self, a: &Vertex, b0: &Vertex, c0: &Vertex) {
        let (mut b, mut c) = (*b0, *c0); let mut area = (b.x - a.x) as i64 * (c.y - a.y) as i64 - (b.y - a.y) as i64 * (c.x - a.x) as i64; if area == 0 { return; }
        if area < 0 { std::mem::swap(&mut b, &mut c); area = -area; }
        let o = self.out; let x0 = ((a.x.min(b.x).min(c.x) + 15) >> 4).max(o.sx0); let x1 = (a.x.max(b.x).max(c.x) >> 4).min(o.sx1); let y0 = ((a.y.min(b.y).min(c.y) + 15) >> 4).max(o.sy0); let y1 = (a.y.max(b.y).max(c.y) >> 4).min(o.sy1);
        let edge = |p: &Vertex, q: &Vertex, x: i32, y: i32| (q.x - p.x) as i64 * (y - p.y) as i64 - (q.y - p.y) as i64 * (x - p.x) as i64;
        let bias = |p: &Vertex, q: &Vertex| if q.y - p.y < 0 || (q.y == p.y && q.x > p.x) { 0 } else { -1 }; // top-left rule
        let pr = self.r[0]; let (gour, uv) = (pr & 8 != 0, pr >> 8 & 1 != 0); let (w, h) = (self.tex.w as f64, self.tex.h as f64);
        for y in y0..=y1 { for x in x0..=x1 {
            let (e0, e1, e2) = (edge(&b, &c, x * 16, y * 16), edge(&c, a, x * 16, y * 16), edge(a, &b, x * 16, y * 16));
            if e0 + bias(&b, &c) < 0 || e1 + bias(&c, a) < 0 || e2 + bias(a, &b) < 0 { continue; }
            let k0 = e0 as f64 / area as f64; let k1 = e1 as f64 / area as f64; let k2 = 1.0 - k0 - k1; let mix = |p: f64, q: f64, r: f64| p * k0 + q * k1 + r * k2;
            let col = std::array::from_fn(|i| if gour { mix(a.c[i] as f64, b.c[i] as f64, c.c[i] as f64) as f32 } else { c0.c[i] as f32 });
            let (u, v) = if uv { ((mix(a.u as f64, b.u as f64, c.u as f64) / 16.0) as f32, (mix(a.v as f64, b.v as f64, c.v as f64) / 16.0) as f32) }
                else { let mut q = mix(a.q as f64, b.q as f64, c.q as f64); if q == 0.0 { q = 1.0; } ((mix(a.s as f64, b.s as f64, c.s as f64) / q * w) as f32, (mix(a.t as f64, b.t as f64, c.t as f64) / q * h) as f32) };
            self.pixel(x, y, mix(a.z as f64, b.z as f64, c.z as f64).clamp(0.0, 4294967295.0) as u32, col, u, v, mix(a.fog as f64, b.fog as f64, c.fog as f64) as f32);
        } }
    }
    /// Reads back one display circuit as RGBA; the arguments are the console's own registers DISPFB and DISPLAY.
    pub fn scanout(&self, fb: u64, disp: u64) -> (Vec<u32>, u32, u32) {
        let w = ((f(disp, 32, 12) + 1) / (f(disp, 23, 4) + 1)).min(1024); let h = ((f(disp, 44, 11) + 1) / (f(disp, 27, 2) + 1)).min(1024); let psm = f(fb, 15, 5); let mut px = Vec::with_capacity((w * h) as usize);
        for y in 0..h { for x in 0..w { let v = self.vram.read(psm, f(fb, 0, 9) * 32, f(fb, 9, 6), (x + f(fb, 32, 11)) & 2047, (y + f(fb, 43, 11)) & 2047); px.push(if vram::bits(psm) == 16 { self.expand16(v) } else { v }); } }
        (px, w, h)
    }
}
