//! Image processing unit: the console's MPEG-2 block decoder. Commands that run out of input pause and resume at the last
//! completed step when more data arrives.
use crate::core::stop::env_on;
use crate::stop;
use std::sync::LazyLock;
// ---- MPEG-2 variable length codes (ISO/IEC 13818-2 annex B), as (value, code) lists. Coefficients are run << 6 | level.
#[derive(Clone, Copy)]
struct Entry { value: i16, len: u8 }
struct Table<const N: usize> { e: [Entry; N] }
impl<const N: usize> Table<N> {
    /// Built by the compiler, which refuses codes that hide one another.
    const fn new(bits: u32, first: &[(i16, &str)], second: &[(i16, &str)]) -> Self {
        let mut t = Table { e: [Entry { value: 0, len: 0 }; N] }; let mut k = 0;
        while k < first.len() + second.len() {
            let (value, code) = if k < first.len() { first[k] } else { second[k - first.len()] };
            let code = code.as_bytes(); let (mut v, mut n) = (0usize, 0usize);
            while n < code.len() { v = v << 1 | (code[n] == b'1') as usize; n += 1; }
            let s = bits as usize - n; let mut i = v << s;
            while i < (v + 1) << s { assert!(t.e[i].len == 0); t.e[i] = Entry { value, len: n as u8 }; i += 1; }
            k += 1;
        }
        t
    }
}
const ESCAPE: i16 = 34;
const STUFFING: i16 = 35;
const EOB: i16 = 0x7ffe;
const ESC: i16 = 0x7fff;
// Macroblock types: 1 intra, 2 pattern, 4 backward, 8 forward, 16 quantiser
const COMMON: &[(i16, &str)] = &[
    (0x7fff, "000001"),(195, "000000011100"),(259, "000000010010"),(386, "000000011110"),(450, "000000010101"),(514, "000000010001"),(1089, "000000011111"),(1153, "000000011010"),
    (1217, "000000011001"),(1281, "000000010111"),(1345, "000000010110"),(70, "0000000010110"),(71, "0000000010101"),(133, "0000000010100"),(196, "0000000010011"),(323, "0000000010010"),(578, "0000000010001"),
    (642, "0000000010000"),(1409, "0000000011111"),(1473, "0000000011110"),(1537, "0000000011101"),(1601, "0000000011100"),(1665, "0000000011011"),(16, "00000000011111"),(17, "00000000011110"),
    (18, "00000000011101"),(19, "00000000011100"),(20, "00000000011011"),(21, "00000000011010"),(22, "00000000011001"),(23, "00000000011000"),(24, "00000000010111"),(25, "00000000010110"),
    (26, "00000000010101"),(27, "00000000010100"),(28, "00000000010011"),(29, "00000000010010"),(30, "00000000010001"),(31, "00000000010000"),(32, "000000000011000"),(33, "000000000010111"),
    (34, "000000000010110"),(35, "000000000010101"),(36, "000000000010100"),(37, "000000000010011"),(38, "000000000010010"),(39, "000000000010001"),(40, "000000000010000"),(72, "000000000011111"),
    (73, "000000000011110"),(74, "000000000011101"),(75, "000000000011100"),(76, "000000000011011"),(77, "000000000011010"),(78, "000000000011001"),(79, "0000000000010011"),(80, "0000000000010010"),
    (81, "0000000000010001"),(82, "0000000000010000"),(387, "0000000000010100"),(706, "0000000000011010"),(770, "0000000000011001"),(834, "0000000000011000"),(898, "0000000000010111"),(962, "0000000000010110"),
    (1026, "0000000000010101"),(1729, "0000000000011111"),(1793, "0000000000011110"),(1857, "0000000000011101"),(1921, "0000000000011100"),(1985, "0000000000011011")];
static DC_LUMA: Table<512> = Table::new(9, &[], &[
    (0, "100"),(1, "00"),(2, "01"),(3, "101"),(4, "110"),(5, "1110"),(6, "11110"),(7, "111110"),(8, "1111110"),(9, "11111110"),(10, "111111110"),(11, "111111111")]);
static DC_CHROMA: Table<1024> = Table::new(10, &[], &[
    (0, "00"),(1, "01"),(2, "10"),(3, "110"),(4, "1110"),(5, "11110"),(6, "111110"),(7, "1111110"),(8, "11111110"),(9, "111111110"),(10, "1111111110"),(11, "1111111111")]);
static INCREMENT: Table<2048> = Table::new(11, &[], &[
    (1, "1"),(2, "011"),(3, "010"),(4, "0011"),(5, "0010"),(6, "00011"),(7, "00010"),(8, "0000111"),(9, "0000110"),(10, "00001011"),(11, "00001010"),(12, "00001001"),(13, "00001000"),(14, "00000111"),(15, "00000110"),
    (16, "0000010111"),(17, "0000010110"),(18, "0000010101"),(19, "0000010100"),(20, "0000010011"),(21, "0000010010"),(22, "00000100011"),(23, "00000100010"),(24, "00000100001"),(25, "00000100000"),(26, "00000011111"),(27, "00000011110"),
    (28, "00000011101"),(29, "00000011100"),(30, "00000011011"),(31, "00000011010"),(32, "00000011001"),(33, "00000011000"),(34, "00000001000"),(35, "00000001111")]);
static TYPE_I: Table<64> = Table::new(6, &[], &[
    (1, "1"),(17, "01")]);
static TYPE_P: Table<64> = Table::new(6, &[], &[
    (10, "1"),(2, "01"),(8, "001"),(1, "00011"),(26, "00010"),(18, "00001"),(17, "000001")]);
static TYPE_B: Table<64> = Table::new(6, &[], &[
    (12, "10"),(14, "11"),(4, "010"),(6, "011"),(8, "0010"),(10, "0011"),(1, "00011"),(30, "00010"),(26, "000011"),(22, "000010"),(17, "000001")]);
static MOTION: Table<1024> = Table::new(10, &[], &[
    (0, "1"),(1, "01"),(2, "001"),(3, "0001"),(4, "000011"),(5, "0000101"),(6, "0000100"),(7, "0000011"),(8, "000001011"),(9, "000001010"),(10, "000001001"),(11, "0000010001"),(12, "0000010000"),(13, "0000001111"),(14, "0000001110"),(15, "0000001101"),(16, "0000001100")]);
static PATTERN: Table<512> = Table::new(9, &[], &[
    (60, "111"),(4, "1101"),(8, "1100"),(16, "1011"),(32, "1010"),(12, "10011"),(48, "10010"),(20, "10001"),(40, "10000"),(28, "01111"),(44, "01110"),(52, "01101"),(56, "01100"),(1, "01011"),(61, "01010"),(2, "01001"),(62, "01000"),
    (24, "001111"),(36, "001110"),(3, "001101"),(63, "001100"),(5, "0010111"),(9, "0010110"),(17, "0010101"),(33, "0010100"),(6, "0010011"),(10, "0010010"),(18, "0010001"),(34, "0010000"),(7, "00011111"),(11, "00011110"),(19, "00011101"),(35, "00011100"),
    (13, "00011011"),(49, "00011010"),(21, "00011001"),(41, "00011000"),(14, "00010111"),(50, "00010110"),(22, "00010101"),(42, "00010100"),(15, "00010011"),(51, "00010010"),(23, "00010001"),(43, "00010000"),(25, "00001111"),(37, "00001110"),(26, "00001101"),
    (38, "00001100"),(29, "00001011"),(45, "00001010"),(53, "00001001"),(57, "00001000"),(30, "00000111"),(46, "00000110"),(54, "00000101"),(58, "00000100"),(31, "000000111"),(47, "000000110"),(55, "000000101"),(59, "000000100"),(27, "000000011"),(39, "000000010"),(0, "000000001")]);
static COEFF0: Table<65536> = Table::new(16, COMMON, &[
    (0x7ffe, "10"),(1, "11"),(65, "011"),(2, "0100"),(129, "0101"),(3, "00101"),(193, "00111"),(257, "00110"),(66, "000110"),(321, "000111"),(385, "000101"),(449, "000100"),
    (4, "0000110"),(130, "0000100"),(513, "0000111"),(577, "0000101"),(5, "00100110"),(6, "00100001"),(67, "00100101"),(194, "00100100"),(641, "00100111"),(705, "00100011"),(769, "00100010"),(833, "00100000"),
    (7, "0000001010"),(68, "0000001100"),(131, "0000001011"),(258, "0000001111"),(322, "0000001001"),(897, "0000001110"),(961, "0000001101"),(1025, "0000001000"),(8, "000000011101"),(9, "000000011000"),
    (10, "000000010011"),(11, "000000010000"),(69, "000000011011"),(132, "000000010100"),(12, "0000000011010"),(13, "0000000011001"),(14, "0000000011000"),(15, "0000000010111")]);
static COEFF1: Table<65536> = Table::new(16, COMMON, &[
    (0x7ffe, "0110"),(1, "10"),(65, "010"),(2, "110"),(129, "00101"),(3, "0111"),(193, "00111"),(257, "000110"),(66, "00110"),(321, "000111"),(385, "0000110"),(449, "0000100"),
    (4, "11100"),(130, "0000111"),(513, "0000101"),(577, "1111000"),(5, "11101"),(6, "000101"),(67, "1111001"),(194, "00100110"),(641, "1111010"),(705, "00100001"),(769, "00100101"),(833, "00100100"),
    (7, "000100"),(68, "00100111"),(131, "11111100"),(258, "11111101"),(322, "000000100"),(897, "000000101"),(961, "000000111"),(1025, "0000001101"),(8, "1111011"),(9, "1111100"),(10, "00100011"),
    (11, "00100010"),(69, "00100000"),(132, "0000001100"),(12, "11111010"),(13, "11111011"),(14, "11111110"),(15, "11111111")]);
const ZIGZAG: [u8; 64] = [0,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63];
const ALTERNATE: [u8; 64] = [0,8,16,24,1,9,2,10,17,25,32,40,48,56,57,49,41,33,26,18,3,11,4,12,19,27,34,42,50,58,35,43,51,59,20,28,5,13,6,14,21,29,36,44,52,60,37,45,53,61,22,30,7,15,23,31,38,46,54,62,39,47,55,63];
const NON_LINEAR: [u8; 32] = [0,1,2,3,4,5,6,7,8,10,12,14,16,18,20,22,24,28,32,36,40,44,48,52,56,64,72,80,88,96,104,112];

fn idct(input: &[i16; 64], out: &mut [i16; 64]) {
    static C: LazyLock<[f32; 64]> = LazyLock::new(|| {
        std::array::from_fn(|i| { let (x, u) = ((i / 8) as f64, (i % 8) as f64); (if u != 0.0 { 0.5 } else { 0.125f64.sqrt() } * ((2.0 * x + 1.0) * u * std::f64::consts::PI / 16.0).cos()) as f32 })
    });
    let c = &*C; let mut t = [0f32; 64];
    for v in 0..8 { for x in 0..8 { let mut a = 0f32; for u in 0..8 { a += c[x * 8 + u] * input[v * 8 + u] as f32; } t[v * 8 + x] = a; } }
    for x in 0..8 { for y in 0..8 { let mut a = 0f32; for v in 0..8 { a += c[y * 8 + v] * t[v * 8 + x]; } out[y * 8 + x] = a.round() as i32 as i16; } }
}
const ECD: u32 = 1 << 14;
const SCD: u32 = 1 << 15;
/// The input ran dry.
struct Starved;
type Step<T> = Result<T, Starved>;
/// Fetches the next input quadword from DMA, false when none is ready.
pub type Pull<'a> = &'a mut dyn FnMut(&mut [u8; 16]) -> bool;
#[derive(Clone, Copy, Default)]
struct State { bit: usize, out_size: usize, stage: u32, count: u32, ctrl: u32, dc: [i32; 3], qscale: u32 }
pub struct Ipu {
    s: State, saved: State, input: Vec<u8>, out: Vec<u8>, taken: usize,
    cmd: u32, result: u32, th0: u32, th1: u32, busy: bool,
    iq: [u8; 64], nq: [u8; 64],                  // quantiser matrices in natural order
    clut: [u16; 16], y: [i16; 256], c: [[i16; 64]; 2], // macroblock being decoded
    used: [u64; 16], errors: u64, trace: bool, dump: Option<std::fs::File>,
}
impl Default for Ipu { fn default() -> Self { Self::new() } }
impl Ipu {
    pub fn new() -> Ipu {
        let s = State { qscale: 1, ..Default::default() };
        let dump = crate::core::stop::env("PS2RT_DUMP_VIDEO").and_then(|p| std::fs::File::create(p).ok()); // diagnosis: frames as the game rebuilt them
        Ipu { s, saved: s, input: vec![], out: vec![], taken: 0, cmd: 0, result: 0, th0: 0, th1: 0, busy: false, iq: [0; 64], nq: [0; 64], clut: [0; 16], y: [0; 256], c: [[0; 64]; 2], used: [0; 16], errors: 0, trace: env_on("PS2RT_TRACE_IPU"), dump }
    }
    // ---- input
    fn fill(&mut self, pull: Pull) { let mut q = [0; 16]; while self.input.len() - self.s.bit / 128 * 16 < 160 && pull(&mut q) { self.input.extend_from_slice(&q); } }
    fn peek(&mut self, n: u32, pull: Pull) -> Step<u32> {
        while self.input.len() * 8 < self.s.bit + n as usize { let mut q = [0; 16]; if !pull(&mut q) { return Err(Starved); } self.input.extend_from_slice(&q); }
        if n == 0 { return Ok(0); }
        let b = self.s.bit >> 3; if let Some(w) = self.input.get(b..b + 8) { let v = u64::from_be_bytes(w.try_into().unwrap()); return Ok((v << (self.s.bit & 7) >> (64 - n)) as u32); }
        let mut v = 0u64; for i in 0..5 { v = v << 8 | self.input.get(b + i).copied().unwrap_or(0) as u64; }
        Ok((v >> (40 - (self.s.bit as u32 & 7) - n) & ((1 << n) - 1)) as u32)
    }
    fn get(&mut self, n: u32, pull: Pull) -> Step<u32> { let v = self.peek(n, pull)?; self.s.bit += n as usize; Ok(v) }
    fn skip(&mut self, mut n: u32, pull: Pull) -> Step<()> { while n > 0 { let k = n.min(32); self.get(k, pull)?; n -= k; } Ok(()) }
    fn commit(&mut self) {
        let drop = self.s.bit / 128 * 16;
        if drop >= 4096 { self.input.drain(..drop); self.s.bit -= drop * 8; } // rarely: moving the rest costs more than keeping what is read
        self.s.out_size = self.out.len(); self.saved = self.s;
    }
    pub fn push(&mut self, q: &[u8; 16], pull: Pull) -> bool { self.input.extend_from_slice(q); self.run(pull) }
    pub fn take(&mut self, q: &mut [u8]) {
        q[..16].copy_from_slice(&self.out[self.taken..self.taken + 16]); self.taken += 16;
        if self.taken == self.out.len() && !self.busy { self.out.clear(); self.taken = 0; self.s.out_size = 0; self.saved.out_size = 0; }
    }
    pub fn out_ready(&self) -> usize { (self.out.len() - self.taken) / 16 }
    // ---- registers
    fn queued(&self) -> u32 { (self.input.len() - self.s.bit / 128 * 16) as u32 / 16 }
    pub fn read_cmd(&self) -> u64 { self.result as u64 | (self.busy as u64) << 63 }
    pub fn read_bp(&self) -> u32 { let q = self.queued(); let fp = q.min(2); (self.s.bit & 127) as u32 | (q - fp).min(8) << 8 | fp << 16 }
    pub fn read_ctrl(&self) -> u32 { (self.s.ctrl & !0xff) | self.queued().saturating_sub(2).min(8) | (self.out_ready().min(8) as u32) << 4 | (self.busy as u32) << 31 }
    pub fn read_top(&mut self, pull: Pull) -> u64 { if self.busy { return 1 << 63; } self.peek(32, pull).map_or(1 << 63, |v| v as u64) }
    pub fn control(&mut self, v: u32) {
        if v & 1 << 30 != 0 { self.input.clear(); self.out.clear(); self.taken = 0; self.busy = false; self.s = State { qscale: 1, ..Default::default() }; self.saved = self.s; self.result = 0; return; }
        self.s.ctrl = (self.s.ctrl & 0xffff) | (v & 0x07f70000); self.saved.ctrl = self.s.ctrl;
    }
    /// Starts a command. True if it completed, which raises an interrupt.
    pub fn command(&mut self, v: u32, pull: Pull) -> bool {
        if self.trace { eprintln!("[ipu-cmd] {v:08x} fifo={} bytes at bit {}{}", self.input.len(), self.s.bit, if self.busy { " BUSY" } else { "" }); }
        if self.busy { stop!("IPU command written while busy"); }
        self.cmd = v; self.used[v as usize >> 28] += 1; self.busy = true; self.s.stage = 0; self.s.count = 0; self.commit(); self.run(pull)
    }
    /// Continues a paused command.
    pub fn run(&mut self, pull: Pull) -> bool {
        let mut finished = false;
        if self.busy {
            match self.execute(pull) {
                Ok(()) => { self.commit(); finished = true; }
                Err(Starved) => {
                    if self.trace { eprintln!("[ipu-wait] {:08x} with {} bits left", self.cmd, self.input.len() * 8 - self.saved.bit); }
                    self.out.truncate(self.saved.out_size.max(self.taken)); self.s = self.saved;
                }
            }
        }
        self.fill(pull); finished
    }
    fn next_start_code(&mut self, pull: Pull) -> Step<()> {
        self.s.ctrl &= !SCD;
        if self.peek(8, pull)? != 0 { return Ok(()); }
        self.s.bit = (self.s.bit + 7) & !7;
        while self.peek(24, pull)? == 0 { self.s.bit += 8; }
        if self.peek(24, pull)? == 1 { self.s.ctrl |= SCD; }
        Ok(())
    }
    // ---- decoding
    fn reset_dc(&mut self) { self.s.dc = [128 << (self.s.ctrl >> 16 & 3); 3]; }
    fn wrong(&mut self) { self.s.ctrl |= ECD; self.errors += 1; }
    /// One 8x8 block; `None` if the code is invalid.
    fn block(&mut self, intra: bool, comp: usize, code: u32, pull: Pull) -> Step<Option<[i16; 64]>> {
        let mut c = [0i16; 64]; let scan = if self.s.ctrl >> 20 & 1 != 0 { &ALTERNATE } else { &ZIGZAG }; let w = if intra { self.iq } else { self.nq }; let mpeg1 = self.s.ctrl >> 23 & 1 != 0;
        let qs = if self.s.ctrl >> 22 & 1 != 0 { NON_LINEAR[code as usize & 31] as i32 } else { code as i32 * 2 }; let (mut i, mut sum) = (0usize, 0i32);
        let mut put = |at: usize, v: i32| { let mut v = v.clamp(-2048, 2047); if mpeg1 && at != 0 && v != 0 && v & 1 == 0 { v -= v.signum(); } c[at] = v as i16; sum ^= v; };
        let t = if intra && self.s.ctrl >> 21 & 1 != 0 { &COEFF1 } else { &COEFF0 };
        if intra {
            let e = if comp != 0 { DC_CHROMA.e[self.peek(10, pull)? as usize] } else { DC_LUMA.e[self.peek(9, pull)? as usize] }; if e.len == 0 { return Ok(None); }
            self.s.bit += e.len as usize; let size = e.value as u32;
            if size != 0 { let mut d = self.get(size, pull)? as i32; if d < 1 << (size - 1) { d -= (1 << size) - 1; } self.s.dc[comp] += d; }
            put(0, self.s.dc[comp] << (3 - (self.s.ctrl >> 16 & 3) as i32)); i = 1;
        }
        let mut first = !intra;
        loop {
            let (run, mut level);
            if first && self.peek(1, pull)? != 0 { run = 0; level = if self.get(2, pull)? & 1 != 0 { -1 } else { 1 }; } // the first coefficient has a shorter code for 0/1
            else {
                let e = t.e[self.peek(16, pull)? as usize]; if e.len == 0 { return Ok(None); }
                self.s.bit += e.len as usize;
                if e.value == EOB { break; }
                if e.value == ESC {
                    run = self.get(6, pull)? as usize;
                    if mpeg1 { level = self.get(8, pull)? as i8 as i32; if level == 0 { level = self.get(8, pull)? as i32; } else if level == -128 { level = self.get(8, pull)? as i32 - 256; } }
                    else { level = self.get(12, pull)? as i32; if level & 0x800 != 0 { level -= 0x1000; } }
                    if level == 0 { return Ok(None); }
                } else { run = e.value as usize >> 6; level = e.value as i32 & 63; if self.get(1, pull)? != 0 { level = -level; } }
            }
            first = false; i += run; if i > 63 { return Ok(None); }
            let at = scan[i] as usize; i += 1; let q = w[at] as i32 * qs;
            put(at, if intra { level * q / 16 } else { (2 * level + level.signum()) * q / 32 });
        }
        if !mpeg1 && sum & 1 == 0 { c[63] ^= 1; } // mismatch control
        let mut out = [0; 64]; idct(&c, &mut out); Ok(Some(out))
    }
    fn macroblock(&mut self, intra: bool, cbp: u32, field: bool, code: u32, pull: Pull) -> Step<()> {
        self.y = [0; 256]; self.c = [[0; 64]; 2];
        for n in 0..6usize {
            if cbp >> (5 - n) & 1 == 0 { continue; }
            let Some(mut b) = self.block(intra, if n < 4 { 0 } else { n - 3 }, code, pull)? else { self.wrong(); return Ok(()) };
            let lo = if intra { 0 } else { -256 }; for v in &mut b { *v = (*v).clamp(lo, 255); }
            if n >= 4 { self.c[n - 4] = b; continue; }
            let d = (n & 1) * 8 + (n >> 1) * if field { 16 } else { 128 }; let step = if field { 32 } else { 16 };
            for r in 0..8 { self.y[d + r * step..][..8].copy_from_slice(&b[r * 8..][..8]); }
        }
        Ok(())
    }
    fn pack(&mut self, px: &[u8; 1024], dither: bool) { // RGBA32 macroblock to RGBA16
        const D: [[i32; 4]; 4] = [[-4, 0, -3, 1], [2, -2, 3, -1], [-3, 1, -4, 0], [3, -1, 2, -2]];
        for i in 0..256 {
            let q = |k: usize| ((px[i * 4 + k] as i32 + if dither { D[i >> 4 & 3][i & 3] } else { 0 }).clamp(0, 255) >> 3) as u16;
            let v = q(0) | q(1) << 5 | q(2) << 10 | if px[i * 4 + 3] == 0x40 { 0x8000 } else { 0 }; self.out.extend_from_slice(&v.to_le_bytes());
        }
    }
    fn color(&mut self, rgb16: bool, dither: bool, sign: bool) {
        let mut px = [0u8; 1024]; let flip = if sign { 0x80 } else { 0 };
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            let c = (i >> 5) * 8 + (i & 15) / 2; let (cb, cr, l) = (self.c[0][c] as i32 - 128, self.c[1][c] as i32 - 128, 0x95 * (self.y[i] as i32 - 16).max(0) >> 6);
            let rgb = [(l + (0xcc * cr >> 6) + 1) >> 1, (l + (-0x68 * cr >> 6) + (-0x32 * cb >> 6) + 1) >> 1, (l + (0x102 * cb >> 6) + 1) >> 1].map(|v| v.clamp(0, 255));
            let top = rgb[0].max(rgb[1]).max(rgb[2]) as u32;
            for k in 0..3 { p[k] = if top < self.th0 { 0 } else { rgb[k] as u8 } ^ flip; }
            p[3] = if top < self.th0 { 0 } else if top < self.th1 { 0x40 } else { 0x80 };
        }
        if rgb16 { self.pack(&px, dither); } else { self.out.extend_from_slice(&px); }
    }
    fn emit(&mut self, v: &[i16]) { for s in v { self.out.extend_from_slice(&s.to_le_bytes()); } }
    fn execute(&mut self, pull: Pull) -> Step<()> {
        let cmd = self.cmd; let (op, fb) = (cmd >> 28, cmd & 63); let bit = |n: u32| cmd >> n & 1 != 0;
        match op {
            0 => { self.input.clear(); self.s.bit = (cmd & 127) as usize; }
            1 => { // intra slice, straight to pixels
                if self.s.stage == 0 { self.s.ctrl &= !(ECD | SCD); self.s.qscale = cmd >> 16 & 31; self.skip(fb, pull)?; self.reset_dc(); self.s.stage = 1; self.commit(); }
                loop {
                    if self.s.stage == 1 {
                        let t = TYPE_I.e[self.peek(6, pull)? as usize]; if t.len == 0 { self.wrong(); break; }
                        self.s.bit += t.len as usize; let field = bit(24) && self.get(1, pull)? != 0; if t.value & 16 != 0 { self.s.qscale = self.get(5, pull)?; }
                        self.macroblock(true, 63, field, self.s.qscale, pull)?; if self.s.ctrl & ECD != 0 { break; }
                        self.color(bit(27), bit(26), bit(25)); self.s.stage = 2; self.s.count = 0; self.commit();
                    }
                    let e = INCREMENT.e[self.peek(11, pull)? as usize];
                    if e.len == 0 { self.next_start_code(pull)?; break; } // end of the slice
                    self.s.bit += e.len as usize;
                    if e.value == ESCAPE { self.s.count += 33; continue; }
                    if e.value == STUFFING { continue; }
                    if self.s.count + e.value as u32 > 1 { self.reset_dc(); }
                    self.s.stage = 1; self.commit();
                }
            }
            2 => { // one macroblock, as 16-bit samples
                self.s.ctrl &= !(ECD | SCD); self.skip(fb, pull)?; if bit(26) { self.reset_dc(); }
                let intra = bit(27); let mut cbp = 63;
                if !intra { let e = PATTERN.e[self.peek(9, pull)? as usize]; if e.len == 0 { self.wrong(); } else { self.s.bit += e.len as usize; cbp = e.value as u32; } }
                self.s.ctrl = (self.s.ctrl & !0x3f00) | cbp << 8;
                if self.s.ctrl & ECD == 0 { self.macroblock(intra, cbp, bit(25), cmd >> 16 & 31, pull)?; }
                let (y, c) = (self.y, self.c); self.emit(&y); self.emit(&c[0]); self.emit(&c[1]); self.next_start_code(pull)?;
            }
            3 => { // one code
                self.s.ctrl &= !ECD; self.skip(fb, pull)?; let mut e = Entry { value: 0, len: 0 }; let mut v = 0i32;
                match cmd >> 26 & 3 {
                    0 => { e = INCREMENT.e[self.peek(11, pull)? as usize]; v = match e.value { ESCAPE => 0x23, STUFFING => 0x22, n => n as i32 }; }
                    1 => { let i = self.peek(6, pull)? as usize; e = match self.s.ctrl >> 24 & 7 { 1 => TYPE_I.e[i], 2 => TYPE_P.e[i], _ => TYPE_B.e[i] }; v = e.value as i32; }
                    2 => { e = MOTION.e[self.peek(10, pull)? as usize]; v = e.value as i32; if v != 0 { let c = self.peek(e.len as u32 + 1, pull)?; e.len += 1; if c & 1 != 0 { v = -v; } } }
                    _ => if self.peek(1, pull)? == 0 { e.len = 1; } else { v = if self.peek(2, pull)? & 1 != 0 { -1 } else { 1 }; e.len = 2; },
                }
                if e.len == 0 { self.result = 0; self.wrong(); } else { self.s.bit += e.len as usize; self.result = (v as u32 & 0xffff) | (e.len as u32) << 16; }
            }
            4 => { self.skip(fb, pull)?; self.result = self.peek(32, pull)?; }
            5 => { self.skip(fb, pull)?; let mut t = [0u8; 64]; for v in &mut t { *v = self.get(8, pull)? as u8; } let m = if bit(27) { &mut self.nq } else { &mut self.iq }; for i in 0..64 { m[ZIGZAG[i] as usize] = t[i]; } }
            6 => for i in 0..16 { let v = self.get(8, pull)?; self.clut[i] = (v | self.get(8, pull)? << 8) as u16; },
            7 | 8 => while self.s.count < (cmd & 0x7ff) { // planar YUV (or RGBA32) macroblocks from memory; the low bits are a block count here, not bits to skip
                if op == 7 {
                    for i in 0..256 { self.y[i] = self.get(8, pull)? as i16; } for i in 0..128 { self.c[i / 64][i % 64] = self.get(8, pull)? as i16; }
                    if let Some(f) = &mut self.dump { let mut b = [0u8; 384]; for i in 0..256 { b[i] = self.y[i] as u8; } for i in 0..128 { b[256 + i] = self.c[i / 64][i % 64] as u8; } let _ = std::io::Write::write_all(f, &b); }
                    self.color(bit(27), bit(26), false);
                } else { if !bit(27) { stop!("IPU indexed colour output not written yet"); } let mut px = [0u8; 1024]; for v in &mut px { *v = self.get(8, pull)? as u8; } self.pack(&px, bit(26)); }
                self.s.count += 1; self.commit();
            },
            9 => { self.th0 = cmd & 0x1ff; self.th1 = cmd >> 16 & 0x1ff; }
            _ => stop!("unknown IPU command"),
        }
        if (1..=3).contains(&op) { self.peek(32, pull)?; } // a decoding command stays busy until the next 32 bits can be read from TOP
        self.busy = false; Ok(())
    }
    pub fn report(&self) {
        const N: [&str; 16] = ["BCLR", "IDEC", "BDEC", "VDEC", "FDEC", "SETIQ", "SETVQ", "CSC", "PACK", "SETTH", "?", "?", "?", "?", "?", "?"];
        let t: String = (0..16).filter(|&i| self.used[i] != 0).map(|i| format!(" {}={}", N[i], self.used[i])).collect();
        eprintln!("[ipu]{t} errors={}{}", self.errors, if self.busy { " (waiting for data)" } else { "" });
    }
}
