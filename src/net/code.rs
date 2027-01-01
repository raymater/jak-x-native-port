//! A player's code: letters and digits that stand for the public address and port where others can reach that player.
use std::net::{Ipv4Addr, SocketAddrV4};
pub const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // without I, O, 0 and 1, which look alike
pub const LENGTH: usize = 12;
/// Twelve bits that tell a mistyped code from a true one.
fn check(v: u64) -> u64 { let mut c = 0x5a5u64; for i in 0..6 { c ^= v >> (i * 8) & 0xff; for _ in 0..8 { c = if c & 1 != 0 { c >> 1 ^ 0xf01 } else { c >> 1 }; } } c & 0xfff }
/// Neighbouring addresses must not give codes that look the same: the bits are spread, and can be put back.
const SPREAD: u64 = 0x9e37_79b9_7f4b;
const GATHER: u64 = { let mut x = 1u64; let mut i = 0; while i < 6 { x = x.wrapping_mul(2u64.wrapping_sub(SPREAD.wrapping_mul(x))); i += 1; } x };
const MASK: u64 = (1 << 48) - 1;
/// "ABCD-EFGH-JKLM".
pub fn of(a: SocketAddrV4) -> String {
    let v = (u32::from(*a.ip()) as u64) << 16 | a.port() as u64; let mut s = v.wrapping_mul(SPREAD) & MASK; s ^= s >> 24; s = s.wrapping_mul(SPREAD) & MASK; let all = s << 12 | check(v);
    let mut t = String::new(); for i in 0..LENGTH { if i > 0 && i % 4 == 0 { t.push('-'); } t.push(LETTERS[(all >> (55 - 5 * i) & 31) as usize] as char); } t
}
/// The letters of a code out of what was typed or pasted: capitals, no dashes nor spaces.
pub fn clean(t: &str) -> String { t.chars().map(|c| c.to_ascii_uppercase()).filter(|c| c.is_ascii() && LETTERS.contains(&(*c as u8))).take(LENGTH).collect() }
pub fn read(t: &str) -> Option<SocketAddrV4> {
    let t = clean(t); if t.len() != LENGTH { return None; } let mut all = 0u64; for c in t.bytes() { all = all << 5 | LETTERS.iter().position(|l| *l == c)? as u64; }
    let mut s = (all >> 12).wrapping_mul(GATHER) & MASK; s ^= s >> 24; let v = s.wrapping_mul(GATHER) & MASK; if check(v) != all & 0xfff { return None; }
    let a = SocketAddrV4::new(Ipv4Addr::from((v >> 16) as u32), v as u16); (a.port() != 0 && !a.ip().is_unspecified()).then_some(a)
}
