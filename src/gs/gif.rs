//! Decodes GIF packets into GS register writes. Each path keeps its own packet state.
use super::gs::Gs;
use super::queue::{RenderQueue, Shared};
use crate::core::stop::env_on;
use std::collections::BTreeMap;
use std::sync::Arc;
#[derive(Clone, Copy, Default)]
struct Path { regs: u64, loops: u32, nreg: u32, at: u32, flg: u32, q: u32 } // q: what a packed colour takes along; 1 again at the start of each tag
type Counts = BTreeMap<u32, u64>;
#[derive(Default)]
struct Stats { queued: u32, prims: Counts, tex_formats: Counts, frames: Counts, depths: Counts, alphas: Counts, transfers: Counts }
pub struct Gif { pub gs: Gs, paths: [Path; 4], r: [u64; 128], stats: Option<Box<Stats>>, packets: u64, image_quads: u64 }
/// Where packets go: decoded at once, or handed to another core which decodes them.
pub enum Port { Direct(Box<Gif>), Queue { queue: Box<RenderQueue>, source: Option<Arc<Shared>> } }
impl Port {
    pub fn feed(&mut self, path: u32, p: &[u8]) {
        match self {
            Port::Direct(g) => g.decode(path as usize, p),
            Port::Queue { queue, source } => if p.len() >= 1024 && source.as_ref().is_some_and(|s| s.lasting(p)) { queue.refer(path + 1, p) } else { queue.add(path + 1, p) },
        }
    }
}
impl Gif {
    pub fn new(gs: Gs) -> Gif { Gif { gs, paths: [Path::default(); 4], r: [0; 128], stats: env_on("PS2RT_STATS").then(Default::default), packets: 0, image_quads: 0 } }
    fn count(&mut self, reg: u32, v: u64) {
        let Some(s) = &mut self.stats else { return }; let r = &self.r;
        match reg {
            0x00 => s.queued = 0,
            0x04 | 0x05 | 0x0c | 0x0d => {
                const NEED: [u32; 8] = [1, 2, 2, 3, 3, 3, 2, 1]; // vertices for the first primitive of each type
                let prim = r[0] as u32; let kind = prim & 7; let need = NEED[kind as usize]; s.queued += 1; if s.queued < need { return; }
                s.queued = if matches!(kind, 2 | 4 | 5) { need - 1 } else { 0 }; if reg > 5 || kind == 7 { return; }
                let c = (prim >> 9 & 1) as usize; let add = |m: &mut Counts, k: u32| *m.entry(k).or_default() += 1; add(&mut s.prims, prim & 0x1ff);
                if prim >> 4 & 1 != 0 { add(&mut s.tex_formats, (r[6 + c] >> 20) as u32 & 0x3f); }
                let (b, z) = (r[0x4c + c], r[0x4e + c]); add(&mut s.frames, (b & 0x1ff) as u32 | ((b >> 16 & 0x3f) as u32) << 9 | ((b >> 24 & 0x3f) as u32) << 16);
                add(&mut s.depths, (z & 0x1ff) as u32 | ((z >> 24 & 15) as u32) << 16 | ((z >> 32 & 1) as u32) << 24); if prim >> 6 & 1 != 0 { add(&mut s.alphas, (r[0x42 + c] & 0xff) as u32); }
            }
            0x53 => *s.transfers.entry(((v & 3) << 8) as u32 | (r[0x50] >> 56) as u32 & 0x3f).or_default() += 1,
            _ => {}
        }
    }
    #[inline] fn write(&mut self, reg: u32, v: u64) { self.r[reg as usize & 127] = v; self.gs.write(reg, v); if self.stats.is_some() { self.count(reg, v); } }
    pub fn decode(&mut self, path: usize, mut p: &[u8]) {
        self.gs.exact = path == 3; // path 3: VU1 packets carrying exact positions
        let mut s = self.paths[path]; let word = |p: &[u8], o: usize| u64::from_le_bytes(p[o..o + 8].try_into().unwrap());
        while p.len() >= 16 {
            let (lo, hi) = (word(p, 0), word(p, 8));
            if s.loops == 0 {
                p = &p[16..]; self.packets += 1; s = Path { regs: hi, loops: lo as u32 & 0x7fff, nreg: if lo >> 60 != 0 { (lo >> 60) as u32 } else { 16 }, at: 0, flg: (lo >> 58 & 3) as u32, q: 1f32.to_bits() };
                if s.loops != 0 && s.flg == 0 && lo >> 46 & 1 != 0 { self.write(0, lo >> 47 & 0x7ff); }
                continue;
            }
            let quads = p.len() / 16;
            if s.flg >= 2 { let n = quads.min(s.loops as usize); self.image_quads += n as u64; self.gs.image(&p[..n * 16]); p = &p[n * 16..]; s.loops -= n as u32; continue; }
            if s.flg == 0 && s.nreg == 3 && s.at == 0 && quads >= 3 && s.regs & 0xfff == 0x412 && self.stats.is_none() {
                let n = (s.loops as usize).min(quads / 3);
                if self.gs.vertices(&p[..n * 48]) { let q = word(p, n * 48 - 40); p = &p[n * 48..]; s.loops -= n as u32; s.q = q as u32; self.r[1] = (self.r[1] & 0xffffffff) | q << 32; continue; }
            }
            p = &p[16..]; let r = (s.regs >> (s.at * 4)) as u32 & 15;
            let step = |s: &mut Path| { s.at += 1; if s.at == s.nreg { s.at = 0; s.loops -= 1; } };
            if s.flg == 1 { // REGLIST: two 64-bit values per quad
                self.write(r, lo); step(&mut s);
                if s.loops != 0 { self.write((s.regs >> (s.at * 4)) as u32 & 15, hi); step(&mut s); }
                continue;
            }
            match r {
                1 => self.write(1, (lo & 0xff) | (lo >> 24 & 0xff00) | (hi & 0xff) << 16 | (hi >> 32 & 0xff) << 24 | (s.q as u64) << 32),
                2 => { self.write(2, lo); s.q = hi as u32; }
                3 => self.write(3, (lo & 0x3fff) | (lo >> 32 & 0x3fff) << 16),
                4 | 5 => {
                    self.gs.rest = if path == 3 { (lo >> 16) as u32 & 0xffff | ((lo >> 48) as u32) << 16 } else { 0 };
                    let at = (lo & 0xffff) | (lo >> 32 & 0xffff) << 16; let v = if r == 4 { at | (hi >> 4 & 0xffffff) << 32 | (hi >> 36 & 0xff) << 56 } else { at | hi << 32 };
                    self.write(if hi >> 47 & 1 != 0 { r + 8 } else { r }, v);
                }
                0xe => self.write(hi as u32 & 0xff, lo),
                0xf => {}
                _ => self.write(r, lo),
            }
            step(&mut s);
        }
        self.paths[path] = s;
    }
    pub fn report(&self) {
        const KINDS: [&str; 8] = ["point", "line", "linestrip", "tri", "tristrip", "trifan", "sprite", "?"];
        eprintln!("[gs] packets={} image-quads={}", self.packets, self.image_quads); let Some(s) = &self.stats else { return };
        let on = |k: u32, b: u32, t: &'static str| if k & b != 0 { t } else { "" };
        eprintln!("[gs] primitives:{}", s.prims.iter().map(|(&k, n)| format!(" {}{}{}{}{}{}={n}", KINDS[k as usize & 7], on(k, 8, "+gouraud"), on(k, 16, "+tex"), on(k, 32, "+fog"), on(k, 64, "+alpha"), on(k, 256, "+uv"))).collect::<String>());
        for (name, m) in [("texture formats", &s.tex_formats), ("frame buffers (page | width<<9 | format<<16)", &s.frames), ("depth (page | format<<16 | masked<<24)", &s.depths), ("alpha equations", &s.alphas), ("transfers (dir<<8 | format)", &s.transfers)] { eprintln!("[gs] {name}:{}", m.iter().map(|(k, n)| format!(" {k:x}={n}")).collect::<String>()); }
    }
}
