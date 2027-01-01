//! The console's sound chip: two cores of 24 ADPCM voices with envelopes and a reverberation unit each, 48000 samples per second.
const MASK: u32 = 0xfffff; // one million 16-bit words
const EXP: u16 = 0x8000;
#[derive(Clone, Copy, Default)]
struct Volume { reg: u16, level: i32, wait: u32 }
#[derive(Clone, Copy, PartialEq, Default)]
enum Phase { #[default] Off, Attack, Decay, Sustain, Release }
#[derive(Clone, Copy, Default)]
struct Voice { vol: [Volume; 2], pitch: u16, adsr1: u16, adsr2: u16, ssa: u32, lsa: u32, nax: u32, h1: i32, h2: i32, buf: [i16; 31], at: u32, frac: u32, wait: u32, env: i32, out: i32, flags: u8, phase: Phase, lsa_set: bool, dry: [bool; 2], wet: [bool; 2], noise: bool, modulated: bool }
#[derive(Clone)]
struct Core {
    v: [Voice; 24], master: [Volume; 2], evol: [i16; 2], avol: [i16; 2], mmix: u16, attr: u16, mix: [u32; 6], irqa: u32, tsa: u32, endx: u32, esa: u32, eea: u32, pos: u32, irq_hit: bool,
    addr: [i32; 22], coef: [i16; 10], input: [[i16; 64]; 2], up: [[i16; 64]; 2], n: u32, noise_wait: u32, noise: i16, kon: u32, koff: u32,
}
impl Default for Core { fn default() -> Self { Core { v: [Voice::default(); 24], master: Default::default(), evol: [0; 2], avol: [0; 2], mmix: 0, attr: 0, mix: [0; 6], irqa: 0, tsa: 0, endx: 0, esa: 0, eea: 0xfffff, pos: 0, irq_hit: false, addr: [0; 22], coef: [0; 10], input: [[0; 64]; 2], up: [[0; 64]; 2], n: 0, noise_wait: 0, noise: 1, kon: 0, koff: 0 } } }
pub struct Spu2 { mem: Vec<i16>, c: [Core; 2], gauss: [i16; 512], other: [u16; 0x400], pub irqs: u32, pub effects: Option<[i32; 2]> } // irqs: raised since the owner last looked; effects: if asked for, what the last sample holds of them
fn clip(v: i32) -> i16 { v.clamp(-32768, 32767) as i16 }
fn mul(a: i32, b: i32) -> i32 { a.wrapping_mul(b) >> 15 }
fn hi(r: &mut u32, x: u16) { *r = (*r & 0xffff) | (x as u32 & 0x3f) << 16; }
fn lo(r: &mut u32, x: u16) { *r = (*r & !0xffff) | x as u32; }
/// One step of a slope: new wait, and how much to add.
fn slope(shift: i32, mut st: i32, exp: bool, down: bool, level: i32) -> (u32, i32) {
    let mut wait = if shift > 11 { (1u32 << (shift - 11)) - 1 } else { 0 }; st <<= (11 - shift).max(0); if exp { if !down && level > 0x6000 { wait = wait * 4 + 3; } if down { st = mul(st, level); } } (wait, st)
}
impl Volume {
    fn set(&mut self, v: u16) { self.reg = v; if v & 0x8000 == 0 { self.level = (v << 1) as i16 as i32; } }
    #[inline] fn step(&mut self) {
        if self.reg & 0x8000 == 0 { return; } if self.wait != 0 { self.wait -= 1; return; }
        let r = self.reg as i32; let (down, neg) = (r & 0x2000 != 0, r & 0x1000 != 0); let l = if neg { -self.level } else { self.level }; let (wait, st) = slope(r >> 2 & 31, if down { -8 + (r & 3) } else { 7 - (r & 3) }, r & 0x4000 != 0, down, l);
        self.wait = wait; let l = (l + st).clamp(0, 0x7fff); self.level = if neg { -l } else { l };
    }
}
impl Voice {
    fn envelope(&mut self) {
        if self.phase == Phase::Off { return; } if self.wait != 0 { self.wait -= 1; return; } let (a, b) = (self.adsr1, self.adsr2);
        let (exp, down, shift, st, target) = match self.phase {
            Phase::Attack => (a & EXP != 0, false, a >> 10 & 31, 7 - (a >> 8 & 3) as i32, 0x7fff), Phase::Decay => (true, true, a >> 4 & 15, -8, ((a & 15) as i32 + 1) << 11),
            Phase::Sustain => { let (down, s) = (b >> 14 & 1 != 0, (b >> 6 & 3) as i32); (b & EXP != 0, down, b >> 8 & 31, if down { -8 + s } else { 7 - s }, -1) } _ => (b >> 5 & 1 != 0, true, b & 31, -8, 0),
        };
        let (wait, st) = slope(shift as i32, st, exp, down, self.env); self.wait = wait; self.env = (self.env + st).clamp(0, 0x7fff);
        self.phase = match self.phase { Phase::Attack if self.env >= target => Phase::Decay, Phase::Decay if self.env <= target => Phase::Sustain, Phase::Release if self.env == 0 => Phase::Off, p => p };
    }
}
/// The core and register of an address in the block of main volumes.
fn main_part(at: u32) -> (usize, u32) { (((at - 0x760) / 0x28) as usize, (at - 0x760) % 0x28) }
/// Where the disc's driver keeps the music and the voices as they come from the disc; its sound banks are below.
const STREAMS: u32 = 0xf6000;
impl Default for Spu2 { fn default() -> Self { Self::new() } }
impl Spu2 {
    pub fn new() -> Spu2 {
        // the chip smooths between four samples with a bell curve; each phase adds up to one
        let pi = std::f64::consts::PI; let mut t = [0f64; 512]; for n in 0..512 { let k = n as f64 + 0.5; let s = (pi * k * 1.280 / 1024.0).sin(); let a = ((pi * k * 2.0 / 1023.0).cos() - 1.0) * 0.5; let b = ((pi * k * 4.0 / 1023.0).cos() - 1.0) * 0.08; t[511 - n] = s * (a + b + 1.0) / k; }
        let mut gauss = [0i16; 512]; for i in 0..128 { let s = t[i] + t[i + 256] + t[511 - i] + t[255 - i]; for k in [i, i + 256, 511 - i, 255 - i] { gauss[k] = (t[k] / s * 32640.0).round() as i16; } }
        Spu2 { mem: vec![0; 1 << 20], c: Default::default(), gauss, other: [0; 0x400], irqs: 0, effects: None }
    }
    fn touch(&mut self, at: u32) { for c in &mut self.c { if c.attr & 0x40 != 0 && at == c.irqa && !c.irq_hit { c.irq_hit = true; self.irqs += 1; } } }
    /// Decodes the next 28 samples of a voice. A silent voice still advances: drivers follow its position.
    fn block(&mut self, k: usize, i: usize, heard: bool) {
        const F1: [i32; 8] = [0, 60, 115, 98, 122, 0, 0, 0]; const F2: [i32; 8] = [0, 0, -52, -55, -60, 0, 0, 0];
        let watched = (self.c[0].attr | self.c[1].attr) & 0x40 != 0; let c = &mut self.c[k]; let v = &mut c.v[i];
        if v.flags & 1 != 0 { c.endx |= 1 << i; v.nax = v.lsa; if v.flags & 2 == 0 && !v.noise { v.phase = Phase::Off; v.env = 0; } } // the previous block was the last one
        let at = v.nax & !7; let head = self.mem[(at & MASK) as usize] as u16; let mut shift = head & 15; let fil = (head >> 4 & 7) as usize; v.flags = (head >> 8) as u8; if shift > 12 { shift = 9; }
        if v.flags & 4 != 0 && !v.lsa_set { v.lsa = at; } v.nax = (at + 8) & MASK;
        if heard {
            v.buf.copy_within(28..31, 0);
            for n in 0..28u32 { let w = self.mem[((at + 1 + n / 4) & MASK) as usize] as u16; let s = (((w >> ((n & 3) * 4)) << 12) as i16 as i32) >> shift; let s = clip(s + ((v.h1 * F1[fil] + v.h2 * F2[fil] + 32) >> 6)); v.h2 = v.h1; v.h1 = s as i32; v.buf[3 + n as usize] = s; }
        }
        if watched { for w in 1..8 { self.touch((at + w) & MASK); } self.touch(at); }
    }
    fn reverb(&mut self, k: usize, l: i32, r: i32) -> [i32; 2] {
        const FIR: [i32; 20] = [-1, 0, 2, 0, -10, 0, 35, 0, -103, 0, 266, 0, -616, 0, 1332, 0, -2960, 0, 10246, 16384]; // half rate and back
        fn filter(h: &[i16; 64], n: u32) -> i32 { let g = |i: u32| h[(n.wrapping_sub(i) & 63) as usize] as i32; let mut s = g(19) * FIR[19]; for i in (0..19).step_by(2) { s += (g(i) + g(38 - i)) * FIR[i as usize]; } s } // every other weight is zero
        let (c, mem) = (&mut self.c[k], &mut self.mem); c.n = c.n.wrapping_add(1); let now = (c.n & 63) as usize; c.input[0][now] = clip(l); c.input[1][now] = clip(r); let size = ((c.eea | 0xffff) + 1).wrapping_sub(c.esa);
        if c.n & 1 != 0 { c.up[0][now] = 0; c.up[1][now] = 0; }
        else {
            let there = size != 0 && size <= MASK; let on = c.attr & 0x80 != 0 && there; let (esa, pos) = (c.esa, c.pos); let cell = |a: i32| ((esa + (pos as i64 + a as i64).rem_euclid(size as i64) as u32) & MASK) as usize; let (a, q) = (c.addr, c.coef.map(|v| v as i32)); // q: iir, comb1-4, wall, apf1, apf2, in L, in R
            for e in 0..2 {
                let mut w = 0;
                if there {
                    let get = |m: &[i16], a: i32| m[cell(a)] as i32; let put = |m: &mut [i16], a: i32, v: i32| if on { m[cell(a)] = clip(v); };
                    let x = mul(clip(filter(&c.input[e], c.n) >> 15) as i32, q[8 + e]); let (same, diff) = (get(mem, a[2 + e] - 1), get(mem, a[10 + e] - 1));
                    let v = mul(clip(x + mul(get(mem, a[8 + e]), q[5])) as i32 - same, q[0]) + same; put(mem, a[2 + e], v); let v = mul(clip(x + mul(get(mem, a[16 + (e ^ 1)]), q[5])) as i32 - diff, q[0]) + diff; put(mem, a[10 + e], v);
                    w = mul(get(mem, a[4 + e]), q[1]) + mul(get(mem, a[6 + e]), q[2]) + mul(get(mem, a[12 + e]), q[3]) + mul(get(mem, a[14 + e]), q[4]);
                    for s in 0..2 { let at = a[18 + s * 2 + e]; let old = get(mem, at - a[s]); w = clip(w - mul(old, q[6 + s])) as i32; put(mem, at, w); w = clip(mul(w, q[6 + s]) + old) as i32; }
                }
                c.up[e][now] = clip(w);
            }
            if size != 0 { c.pos += 1; if c.pos >= size { c.pos = 0; } }
        }
        std::array::from_fn(|e| clip(filter(&c.up[e], c.n) >> 14) as i32)
    }
    pub fn sample(&mut self) -> [i16; 2] {
        let mut ext = [0i32; 2]; let mut effects = self.effects.map(|_| [0i32; 2]);
        for k in 0..2 {
            let c = &mut self.c[k];
            if c.kon | c.koff != 0 { for (i, v) in c.v.iter_mut().enumerate() {
                if c.koff >> i & 1 != 0 && v.phase != Phase::Off { v.phase = Phase::Release; v.wait = 0; }
                if c.kon >> i & 1 != 0 { v.nax = v.ssa & !7; v.h1 = 0; v.h2 = 0; v.buf = [0; 31]; v.flags = 0; v.at = 28; v.frac = 0; v.env = 0; v.wait = 0; v.phase = Phase::Attack; v.lsa_set = false; c.endx &= !(1 << i); }
            } c.kon = 0; c.koff = 0; }
            let clk = c.attr as u32 >> 8 & 63; c.noise_wait += 1; if c.noise_wait >= (0x8000 >> (clk >> 2)) / (4 + (clk & 3)) * 4 / 2 + 1 { c.noise_wait = 0; let n = c.noise as u16; c.noise = (n << 1 | ((n >> 15 ^ n >> 12 ^ n >> 11 ^ n >> 10 ^ 1) & 1)) as i16; }
            let (mut dry, mut wet, mut before) = ([0i32; 2], [0i32; 2], 0i32); let noise = c.noise as i32;
            for i in 0..24 {
                let v = &mut self.c[k].v[i]; let heard = v.phase != Phase::Off; let mut step = v.pitch as u32;
                if heard { if v.modulated && i != 0 { step = ((step as i32 * (before + 0x8000)) >> 15).clamp(0, 0x3fff) as u32; } step = step.min(0x3fff); }
                v.frac += step; while self.c[k].v[i].frac >= 0x1000 { let v = &mut self.c[k].v[i]; v.frac -= 0x1000; v.at += 1; if v.at > 28 { self.block(k, i, heard); self.c[k].v[i].at = 1; } }
                let v = &mut self.c[k].v[i]; if !heard { v.out = 0; before = 0; v.vol[0].step(); v.vol[1].step(); continue; }
                let s = if v.noise { noise } else { let g = (v.frac >> 4) as usize; let b = &v.buf[v.at as usize - 1..][..4]; let w = |i: usize, x: i16| (self.gauss[i] as i32 * x as i32) >> 15; w(0xff - g, b[0]) + w(0x1ff - g, b[1]) + w(0x100 + g, b[2]) + w(g, b[3]) };
                v.envelope(); let s = mul(s, v.env); v.out = s; before = s;
                for e in 0..2 { v.vol[e].step(); let o = mul(s, v.vol[e].level); if v.dry[e] { dry[e] += o; } if v.wet[e] { wet[e] += o; } if let Some(x) = &mut effects && v.ssa < STREAMS { x[e] += o; } }
            }
            let c = &self.c[k]; let m = c.mmix; let on = |b: usize, v: i32| if m >> b & 1 != 0 { v } else { 0 }; let back: [i32; 2] = std::array::from_fn(|e| mul(ext[e], c.avol[e] as i32));
            let total: [i32; 2] = std::array::from_fn(|e| on(11 - e, clip(dry[e]) as i32) + on(3 - e, back[e])); let send: [i32; 2] = std::array::from_fn(|e| on(9 - e, clip(wet[e]) as i32) + on(1 - e, back[e])); let echo = self.reverb(k, send[0], send[1]); let c = &mut self.c[k];
            for e in 0..2 { c.master[e].step(); ext[e] = clip(mul(clip(total[e] + mul(echo[e], c.evol[e] as i32)) as i32, c.master[e].level)) as i32; }
            self.touch(0x800); // the chip also records its outputs; nothing on the disc listens there
        }
        self.effects = effects; ext.map(|v| v as i16)
    }
    pub fn voices_on(&self) -> usize { self.c.iter().flat_map(|c| &c.v).filter(|v| v.phase != Phase::Off).count() }
    /// DMA between main sound memory and the chip.
    pub fn transfer(&mut self, k: usize, d: &mut [u8], to_chip: bool) {
        for w in d.chunks_exact_mut(2) { let at = self.c[k].tsa & MASK; let m = &mut self.mem[at as usize]; if to_chip { *m = i16::from_le_bytes([w[0], w[1]]); } else { w.copy_from_slice(&m.to_le_bytes()); } self.touch(at); self.c[k].tsa = (at + 1) & MASK; }
    }
    /// `at`: offset from 0x1f900000.
    pub fn write(&mut self, at: u32, x: u16) {
        self.other[(at as usize & 0x7ff) >> 1] = x; let s = x as i16; if at >= 0x7b0 { return; }
        if at >= 0x760 { let (k, r) = main_part(at); let c = &mut self.c[k]; let e = (r >> 1) as usize; match r { 0..4 => c.master[e].set(x), 4..8 => c.evol[e & 1] = s, 8..12 => c.avol[e & 1] = s, 20.. => c.coef[e - 10] = s, _ => {} } return; }
        let c = &mut self.c[(at >> 10 & 1) as usize]; let r = at & 0x3ff; let low = r & 2 != 0;
        match r {
            0..0x180 => { let v = &mut c.v[(r >> 4) as usize]; match r & 15 { 0 | 2 => v.vol[(r >> 1 & 1) as usize].set(x), 4 => v.pitch = x & 0x3fff, 6 => v.adsr1 = x, 8 => v.adsr2 = x, 10 => v.env = x as i32 & 0x7fff, _ => {} } }
            0x180..0x198 => { let k = ((r - 0x180) >> 2) as usize; let m = &mut c.mix[k]; *m = if low { (*m & 0xffff) | (x as u32 & 0xff) << 16 } else { (*m & 0xff0000) | x as u32 }; let m = *m; for (i, v) in c.v.iter_mut().enumerate() { let on = m >> i & 1 != 0; match k { 0 => v.modulated = on, 1 => v.noise = on, 2 => v.dry[0] = on, 3 => v.wet[0] = on, 4 => v.dry[1] = on, _ => v.wet[1] = on } } }
            0x1c0..0x2e0 => { let v = &mut c.v[((r - 0x1c0) / 12) as usize]; let q = (r - 0x1c0) % 12; let a = match q { 0..4 => &mut v.ssa, 4..8 => &mut v.lsa, _ => &mut v.nax }; if q & 2 != 0 { lo(a, x) } else { hi(a, x) } if (4..8).contains(&q) { v.lsa_set = true; } }
            0x2e4..0x33c => { let a = &mut c.addr[((r - 0x2e4) >> 2) as usize]; let v = if low { (*a as u32 & !0xffff) | x as u32 } else { (*a as u32 & 0xffff) | (x as u32) << 16 }; *a = (v << 12) as i32 >> 12; }
            0x198 => c.mmix = x, 0x19a => { c.attr = x; if x & 0x40 == 0 { c.irq_hit = false; } } 0x19c => hi(&mut c.irqa, x), 0x19e => lo(&mut c.irqa, x),
            0x1a0 => c.kon |= x as u32, 0x1a2 => c.kon |= (x as u32 & 0xff) << 16, 0x1a4 => c.koff |= x as u32, 0x1a6 => c.koff |= (x as u32 & 0xff) << 16,
            0x1a8 => hi(&mut c.tsa, x), 0x1aa => lo(&mut c.tsa, x), 0x1ac => { self.mem[(c.tsa & MASK) as usize] = s; c.tsa = (c.tsa + 1) & MASK; }
            0x2e0 => { hi(&mut c.esa, x); c.pos = 0; } 0x2e2 => { lo(&mut c.esa, x); c.pos = 0; } 0x33c => c.eea = (x as u32 & 15) << 16 | 0xffff, 0x340 | 0x342 => c.endx = 0, _ => {}
        }
    }
    pub fn read(&mut self, at: u32) -> u16 {
        let kept = self.other[(at as usize & 0x7ff) >> 1]; if at == 0x7c2 { return (0..2).map(|k| if self.c[k].irq_hit { 4 << k } else { 0 }).sum(); } if at >= 0x7b0 { return kept; }
        if at >= 0x760 { let (k, r) = main_part(at); return if (16..20).contains(&r) { self.c[k].master[(r >> 1 & 1) as usize].level as u16 } else { kept }; }
        let c = &mut self.c[(at >> 10 & 1) as usize]; let r = at & 0x3ff; let half = |a: u32, low: bool| if low { a as u16 } else { (a >> 16) as u16 };
        match r {
            0..0x180 => { let v = &c.v[(r >> 4) as usize]; match r & 15 { 10 => v.env as u16, 12 | 14 => v.vol[(r >> 1 & 1) as usize].level as u16, _ => kept } }
            0x1c0..0x2e0 => { let v = &c.v[((r - 0x1c0) / 12) as usize]; let q = (r - 0x1c0) % 12; half(match q { 0..4 => v.ssa, 4..8 => v.lsa, _ => v.nax }, q & 2 != 0) }
            0x1a0 | 0x1a2 | 0x1a4 | 0x1a6 => 0, 0x1a8 | 0x1aa => half(c.tsa, r & 2 != 0), 0x1ac => { let v = self.mem[(c.tsa & MASK) as usize] as u16; c.tsa = (c.tsa + 1) & MASK; v }
            0x340 | 0x342 => half(c.endx, r & 2 == 0), 0x344 => 0x80, // always ready
            _ => kept,
        }
    }
}
