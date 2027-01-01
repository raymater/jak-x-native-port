//! 4 MB of GS local memory with the console's page/block/column addressing.
use std::sync::LazyLock;
pub const CT32: u32 = 0;
pub const CT24: u32 = 1;
pub const CT16: u32 = 2;
pub const CT16S: u32 = 0xa;
pub const T8: u32 = 0x13;
pub const T4: u32 = 0x14;
pub const T8H: u32 = 0x1b;
pub const T4HL: u32 = 0x24;
pub const T4HH: u32 = 0x2c;
pub const Z32: u32 = 0x30;
pub const Z24: u32 = 0x31;
pub const Z16: u32 = 0x32;
pub const Z16S: u32 = 0x3a;
pub const SIZE: usize = 4 << 20;
const BLOCK32: [[u8; 8]; 4] = [[0,1,4,5,16,17,20,21],[2,3,6,7,18,19,22,23],[8,9,12,13,24,25,28,29],[10,11,14,15,26,27,30,31]];
const BLOCK16: [[u8; 4]; 8] = [[0,2,8,10],[1,3,9,11],[4,6,12,14],[5,7,13,15],[16,18,24,26],[17,19,25,27],[20,22,28,30],[21,23,29,31]];
const BLOCK16S: [[u8; 4]; 8] = [[0,2,16,18],[1,3,17,19],[8,10,24,26],[9,11,25,27],[4,6,20,22],[5,7,21,23],[12,14,28,30],[13,15,29,31]];
const COL16: [[u8; 16]; 2] = [[0,2,8,10,16,18,24,26,1,3,9,11,17,19,25,27],[4,6,12,14,20,22,28,30,5,7,13,15,21,23,29,31]];
const COL8: [[u8; 16]; 4] = [[0,4,16,20,32,36,48,52,2,6,18,22,34,38,50,54],[8,12,24,28,40,44,56,60,10,14,26,30,42,46,58,62],[33,37,49,53,1,5,17,21,35,39,51,55,3,7,19,23],[41,45,57,61,9,13,25,29,43,47,59,63,11,15,27,31]];
const COL4: [[u8; 32]; 4] = [[0,8,32,40,64,72,96,104,2,10,34,42,66,74,98,106,4,12,36,44,68,76,100,108,6,14,38,46,70,78,102,110],[16,24,48,56,80,88,112,120,18,26,50,58,82,90,114,122,20,28,52,60,84,92,116,124,22,30,54,62,86,94,118,126],
    [65,73,97,105,1,9,33,41,67,75,99,107,3,11,35,43,69,77,101,109,5,13,37,45,71,79,103,111,7,15,39,47],[81,89,113,121,17,25,49,57,83,91,115,123,19,27,51,59,85,93,117,125,21,29,53,61,87,95,119,127,23,31,55,63]];
/// Rows 4-7 of an indexed block repeat rows 0-3 with the column halves exchanged; rows 8-15 repeat 0-7.
fn indexed<const N: usize>(t: &[[u8; N]; 4], x: u32, y: u32, half: u32) -> u32 {
    let r = (y & 3) as usize; let x = x as usize;
    let v = if y & 4 != 0 { (t[r ^ 2][x] as u32 + half).wrapping_add(if r < 2 { !0 } else { 1 }) } else { t[r][x] as u32 };
    v + if y & 8 != 0 { half * 2 } else { 0 }
}
/// Storage bits per pixel as transferred.
#[inline] pub fn bits(psm: u32) -> u32 { match psm { CT24 | Z24 => 24, CT16 | CT16S | Z16 | Z16S => 16, T8 | T8H => 8, T4 | T4HL | T4HH => 4, _ => 32 } }
/// Position of a pixel in units of the format's element (word, half, byte, nibble).
pub fn address(psm: u32, bp: u32, bw: u32, x: u32, y: u32) -> u32 {
    let z = if psm & 0x30 == 0x30 { 0x18 } else { 0 }; let u = |v: u8| v as u32;
    match psm {
        CT16 | CT16S | Z16 | Z16S => {
            let t = if psm & 8 != 0 { &BLOCK16S } else { &BLOCK16 }; let page = (y >> 6) * bw + (x >> 6); let blk = u(t[(y >> 3 & 7) as usize][(x >> 4 & 3) as usize]) ^ z;
            (((bp + page * 32 + blk) & 0x3fff) << 7) + (y >> 1 & 3) * 32 + u(COL16[(y & 1) as usize][(x & 15) as usize])
        }
        T8 => { let page = (y >> 6) * (bw >> 1) + (x >> 7); let blk = u(BLOCK32[(y >> 4 & 3) as usize][(x >> 4 & 7) as usize]); (((bp + page * 32 + blk) & 0x3fff) << 8) + indexed(&COL8, x & 15, y & 15, 64) }
        T4 => { let page = (y >> 7) * (bw >> 1) + (x >> 7); let blk = u(BLOCK16[(y >> 4 & 7) as usize][(x >> 5 & 3) as usize]); (((bp + page * 32 + blk) & 0x3fff) << 9) + indexed(&COL4, x & 31, y & 15, 128) }
        _ => {
            let page = (y >> 5) * bw + (x >> 6); let blk = u(BLOCK32[(y >> 3 & 3) as usize][(x >> 3 & 7) as usize]) ^ z;
            (((bp + page * 32 + blk) & 0x3fff) << 6) + (y >> 1 & 3) * 16 + (y & 1) * 2 + (x & 1) + (x >> 1 & 3) * 4
        }
    }
}
/// Position of every pixel inside its block: 32-bit, 16-bit, 8-bit and 4-bit layouts.
static INSIDE: LazyLock<[[[u16; 32]; 16]; 4]> = LazyLock::new(|| {
    const F: [(u32, u32, u32); 4] = [(CT32, 8, 8), (CT16, 16, 8), (T8, 16, 16), (T4, 32, 16)];
    std::array::from_fn(|k| std::array::from_fn(|y| std::array::from_fn(|x| address(F[k].0, 0, 2, x as u32 % F[k].1, y as u32 % F[k].2) as u16)))
});
fn layout(psm: u32) -> (usize, u32) { if psm == T8 { (2, 16) } else if psm == T4 { (3, 32) } else if bits(psm) == 16 { (1, 16) } else { (0, 8) } }
pub struct Vram { pub mem: Box<[u8; SIZE]> }
impl Default for Vram { fn default() -> Self { Self::new() } }
impl Vram {
    pub fn new() -> Vram { Vram { mem: vec![0u8; SIZE].into_boxed_slice().try_into().unwrap() } }
    // Every element address is below the size by construction; the masks tell the compiler so.
    #[inline] pub fn word(&self, a: u32) -> u32 { let a = (a & 0xfffff) as usize * 4; u32::from_le_bytes(self.mem[a..a + 4].try_into().unwrap()) }
    #[inline] pub fn half(&self, a: u32) -> u16 { let a = (a & 0x1fffff) as usize * 2; u16::from_le_bytes(self.mem[a..a + 2].try_into().unwrap()) }
    #[inline] fn set_word(&mut self, a: u32, v: u32) { let a = (a & 0xfffff) as usize * 4; self.mem[a..a + 4].copy_from_slice(&v.to_le_bytes()); }
    #[inline] fn set_half(&mut self, a: u32, v: u16) { let a = (a & 0x1fffff) as usize * 2; self.mem[a..a + 2].copy_from_slice(&v.to_le_bytes()); }
    #[inline] fn byte(&mut self, a: u32) -> &mut u8 { &mut self.mem[a as usize & (SIZE - 1)] }
    #[inline] fn fetch(&self, psm: u32, a: u32) -> u32 {
        match psm {
            T8 => self.mem[a as usize & (SIZE - 1)] as u32,
            T4 => self.mem[(a >> 1) as usize & (SIZE - 1)] as u32 >> ((a & 1) * 4) & 15,
            CT16 | CT16S | Z16 | Z16S => self.half(a) as u32,
            _ => { let v = self.word(a); match psm { CT24 | Z24 => v & 0xffffff, T8H => v >> 24, T4HL => v >> 24 & 15, T4HH => v >> 28, _ => v } }
        }
    }
    pub fn read(&self, psm: u32, bp: u32, bw: u32, x: u32, y: u32) -> u32 { self.fetch(psm, address(psm, bp, bw, x, y)) }
    pub fn write(&mut self, psm: u32, bp: u32, bw: u32, x: u32, y: u32, mut v: u32) {
        let a = address(psm, bp, bw, x, y);
        let m = match psm {
            T8 => { *self.byte(a) = v as u8; return; }
            T4 => { let b = self.byte(a >> 1); *b = if a & 1 != 0 { (*b & 15) | (v << 4) as u8 } else { (*b & 0xf0) | (v & 15) as u8 }; return; }
            CT16 | CT16S | Z16 | Z16S => { self.set_half(a, v as u16); return; }
            CT24 | Z24 => 0xffffff, T8H => { v <<= 24; 0xff000000 } T4HL => { v <<= 24; 0x0f000000 } T4HH => { v <<= 28; 0xf0000000 } _ => !0,
        };
        let o = self.word(a); self.set_word(a, (o & !m) | (v & m));
    }
    /// Writes `n` packed pixels of a row, `s` holding them as transferred.
    pub fn write_row(&mut self, psm: u32, bp: u32, bw: u32, x: u32, y: u32, n: u32, s: &[u8]) {
        let (k, width) = layout(psm); let inside = &INSIDE[k][(y & 15) as usize]; let mut i = 0;
        let nib = |i: usize| s[i >> 1] >> ((i & 1) * 4) & 15;
        while i < n {
            let px = (x + i) & 2047; let from = px & (width - 1); let take = (width - from).min(n - i); let base = address(psm, bp, bw, px - from, y).wrapping_sub(inside[0] as u32);
            let o = &inside[from as usize..(from + take) as usize]; let at = |o: u16| base.wrapping_add(o as u32); let i0 = i as usize;
            match psm {
                T8 => for (&o, &b) in o.iter().zip(&s[i0..]) { *self.byte(at(o)) = b; },
                T4 => for (j, &o) in o.iter().enumerate() { let (v, a) = (nib(i0 + j), at(o)); let b = self.byte(a >> 1); *b = if a & 1 != 0 { (*b & 15) | v << 4 } else { (*b & 0xf0) | v }; },
                CT16 | CT16S | Z16 | Z16S => for (&o, b) in o.iter().zip(s[i0 * 2..].chunks_exact(2)) { self.set_half(at(o), u16::from_le_bytes([b[0], b[1]])); },
                CT24 | Z24 => for (&o, b) in o.iter().zip(s[i0 * 3..].chunks_exact(3)) { let a = (at(o) & 0xfffff) as usize * 4; self.mem[a..a + 3].copy_from_slice(b); },
                T8H => for (&o, &b) in o.iter().zip(&s[i0..]) { *self.byte(at(o) * 4 + 3) = b; },
                T4HL | T4HH => for (j, &o) in o.iter().enumerate() { let v = nib(i0 + j); let b = self.byte(at(o) * 4 + 3); *b = if psm == T4HL { (*b & 0xf0) | v } else { (*b & 15) | v << 4 }; },
                _ => for (&o, b) in o.iter().zip(s[i0 * 4..].chunks_exact(4)) { self.set_word(at(o), u32::from_le_bytes([b[0], b[1], b[2], b[3]])); },
            }
            i += take;
        }
    }
    /// The reverse, one value per pixel.
    pub fn read_row(&self, psm: u32, bp: u32, bw: u32, x: u32, y: u32, out: &mut [u32]) {
        let (k, width) = layout(psm); let inside = &INSIDE[k][(y & 15) as usize]; let n = out.len() as u32; let mut i = 0;
        while i < n {
            let px = (x + i) & 2047; let from = px & (width - 1); let take = (width - from).min(n - i); let base = address(psm, bp, bw, px - from, y).wrapping_sub(inside[0] as u32);
            for (d, &o) in out[i as usize..(i + take) as usize].iter_mut().zip(&inside[from as usize..]) { *d = self.fetch(psm, base.wrapping_add(o as u32)); }
            i += take;
        }
    }
}
