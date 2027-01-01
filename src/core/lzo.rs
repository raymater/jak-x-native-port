//! LZO1X expansion and the "oZlB" archives of the disc.
use crate::stop;
/// Expands one LZO1X stream at the end of `out`. Returns the number of input bytes consumed.
pub fn lzo_expand(input: &[u8], out: &mut Vec<u8>) -> usize {
    struct In<'a> { d: &'a [u8], at: usize }
    impl In<'_> {
        #[inline] fn get(&mut self) -> usize { let Some(&b) = self.d.get(self.at) else { stop!("LZO input overrun") }; self.at += 1; b as usize }
        fn extend(&mut self, base: usize) -> usize { let mut n = base; loop { let b = self.get(); if b != 0 { return n + b; } n += 255; } }
        #[inline] fn lits(&mut self, n: usize, out: &mut Vec<u8>) { let Some(s) = self.d.get(self.at..self.at + n) else { stop!("LZO literal overrun") }; out.extend_from_slice(s); self.at += n; }
    }
    let mut i = In { d: input, at: 0 }; let start = out.len(); let mut state = 0;
    if input.first().is_some_and(|&b| b > 17) { let n = i.get() - 17; i.lits(n, out); state = n.min(4); }
    loop {
        let t = i.get(); let (len, dist, next);
        if t < 16 {
            if state == 0 { let n = if t != 0 { t } else { i.extend(15) } + 3; i.lits(n, out); state = 4; continue; }
            dist = (t >> 2) + (i.get() << 2) + if state == 4 { 2049 } else { 1 }; len = if state == 4 { 3 } else { 2 }; next = t & 3;
        } else if t >= 64 {
            len = (t >> 5) + 1; dist = (i.get() << 3) + (t >> 2 & 7) + 1; next = t & 3;
        } else {
            let mid = t >= 32; let m = if mid { 31 } else { 7 }; len = if t & m != 0 { t & m } else { i.extend(m) } + 2;
            let d = i.get(); let d = d | i.get() << 8; next = d & 3;
            dist = if mid { (d >> 2) + 1 } else { 16384 + ((t & 8) << 11) + (d >> 2) };
            if !mid && dist == 16384 { return i.at; }
        }
        if dist > out.len() - start { stop!("LZO match before start"); }
        let from = out.len() - dist;
        if dist >= len { out.extend_from_within(from..from + len); } else { for k in 0..len { let b = out[from + k]; out.push(b); } }
        i.lits(next, out); state = next;
    }
}
/// What every block of an archive gives, but the last.
const BLOCK: usize = 0x8000;
/// Expands a whole archive: total size, then length-prefixed blocks of 32 KB. They do not depend on each other: several threads share them.
pub fn expand_archive(f: &[u8]) -> Vec<u8> {
    let r32 = |o: usize| match f.get(o..o + 4) { Some(b) => u32::from_le_bytes(b.try_into().unwrap()), None => stop!("truncated archive") };
    if r32(0) != 0x426c5a6f { return f.to_vec(); }
    let total = r32(4) as usize; let mut o = 8; let mut blocks = Vec::with_capacity(total / BLOCK + 1); let mut left = total;
    while left > 0 {
        while o + 4 <= f.len() && r32(o) == 0 { o += 4; } // padding between blocks
        let mut n = r32(o) as usize; o += 4; let stored = n == 0xffffffff; let gives = left.min(BLOCK); // marker: the block did not compress
        if stored { n = gives; }
        let Some(b) = f.get(o..o + n) else { stop!("bad archive block") };
        blocks.push((b, stored)); left -= gives; o = (o + n + 3) & !3;
    }
    let mut out = vec![0; total]; let good = std::sync::atomic::AtomicBool::new(true);
    let work = |(to, (b, stored)): (&mut [u8], (&[u8], bool))| { if stored { to.copy_from_slice(b); return; } let mut v = Vec::with_capacity(BLOCK); lzo_expand(b, &mut v); if v.len() == to.len() { to.copy_from_slice(&v); } else { good.store(false, std::sync::atomic::Ordering::Relaxed); } };
    let all = out.chunks_mut(BLOCK).zip(blocks); if total > BLOCK * 8 { super::crew::share(all, work); } else { all.for_each(work); }
    if !good.into_inner() { stop!("archive size mismatch"); }
    out
}
