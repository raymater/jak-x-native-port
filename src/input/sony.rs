//! What Sony's gamepads have beyond a common one: the light bar, the trigger resistance and the fine vibrations of a DualShock 4 and a DualSense; the
//! buttons of a Sixaxis and a DualShock 3, which tell how hard they are pressed, as the console's own did. src/os sends the orders and brings the reports.
use super::{*, gamepad::Kind};
/// The first player's light is blue, the second's red.
pub const LIGHTS: [[u8; 3]; 2] = [[0, 0, 255], [255, 0, 0]];
fn crc(d: &[u8]) -> u32 { let mut c = !0u32; for v in std::iter::once(&0xa2u8).chain(d) { c ^= *v as u32; for _ in 0..8 { c = if c & 1 != 0 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }; } } !c } // 0xa2: how Bluetooth marks an order
fn sealed(mut r: Vec<u8>) -> Vec<u8> { let n = r.len() - 4; let c = crc(&r[..n]); r[n..].copy_from_slice(&c.to_le_bytes()); r }
/// Resistance from a third of the travel on; a click like that of a pump, for the turbo.
const PUSH: [u8; 11] = { let mut f = 0u32; let mut z = 0u16; let mut i = 3; while i < 10 { f |= 2 << (3 * i); z |= 1 << i; i += 1; } let (f, z) = (f.to_le_bytes(), z.to_le_bytes()); [0x21, z[0], z[1], f[0], f[1], f[2], f[3], 0, 0, 0, 0] };
const CLICK: [u8; 11] = [0x25, 1 << 3 | 1 << 6, 0, 5, 0, 0, 0, 0, 0, 0, 0];
const FREE: [u8; 11] = [5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/// The order that shows whose controller it is; `race`: the triggers of a DualSense resist; `shake`: the strengths of the large motor and of the small one, where the system does not see to them;
/// `voice`: its own loudspeaker is to be heard, or given back; None: left as it is.
pub fn order(kind: Kind, radio: bool, (player, race): (usize, bool), seq: u8, shake: Option<[u16; 2]>, voice: Option<bool>) -> Vec<u8> {
    let [r, g, b] = LIGHTS[player & 1];
    if kind == Kind::DualShock { let [large, small] = shake.unwrap_or_default().map(|v| (v >> 8) as u8); let mut own = [0u8; 23]; own[..10].copy_from_slice(&[2 | shake.is_some() as u8, 0, 0, small, large, r, g, b, 0, 0]); if voice == Some(true) { own[0] |= 0xb0; (own[18], own[19], own[21]) = (EARS, EARS, LOUD); } return if radio { let mut o = vec![0u8; 78]; o[0] = 0x11; o[1] = 0xc4; o[3..26].copy_from_slice(&own); sealed(o) } else { let mut o = vec![0u8; 32]; o[0] = 5; o[1..24].copy_from_slice(&own); o }; }
    let mut own = [0u8; 47]; own[0] = 4 | 8; if let Some(s) = shake { own[0] |= 1 | 2; own[2] = (s[1] >> 8) as u8; own[3] = (s[0] >> 8) as u8; } own[1] = 4 | 16; own[43] = [0x04, 0x0a][player & 1]; own[44..].copy_from_slice(&[r, g, b]); // triggers; light bar and the row of white lights: one or two lit
    own[10..21].copy_from_slice(if race { &CLICK } else { &FREE }); own[21..32].copy_from_slice(if race { &PUSH } else { &FREE });
    if let Some(on) = voice { own[0] |= 0x80; own[1] |= 0x80; if on { own[0] |= 0x20; own[5] = 0x64; own[7] = 0x30; own[37] = 2; } } // how loud, from the second channel, and 6 dB more; or as it was
    if radio { let mut o = vec![0u8; 78]; o[..3].copy_from_slice(&[0x31, seq << 4, 0x10]); o[3..50].copy_from_slice(&own); sealed(o) } else { let mut o = vec![0u8; 63]; o[0] = 2; o[1..48].copy_from_slice(&own); o }
}
/// How loud a DualShock 4 is set, in its headphones and by itself; how loud it plays is decided in the sound.
const EARS: u8 = 0x43;
const LOUD: u8 = 0x4f;
/// Sound for a DualShock 4 by radio: two frames, `count`: how many went before. Its light and its motors stay as they are.
pub fn sound(count: u16, frames: &[u8]) -> Vec<u8> {
    let mut o = vec![0u8; 334]; o[..4].copy_from_slice(&[0x15, 0xc0, 0xa2, 0xf0]); o[21..26].copy_from_slice(&[EARS, EARS, 0, LOUD, 0x85]); o[78..80].copy_from_slice(&count.to_le_bytes()); o[80] = 2; o[81..81 + frames.len()].copy_from_slice(frames); sealed(o) // 2: its own loudspeaker
}
/// What it tells of its buttons and sticks, where the system leaves that to us; `r` begins with the kind of report. False: about something else.
pub fn read(kind: Kind, radio: bool, r: &[u8], p: &mut PadState) -> bool {
    let (d, new) = match (kind, r.first(), radio) { (Kind::DualSense, Some(1), false) => (&r[1..], true), (Kind::DualSense, Some(0x31), _) if r.len() > 12 => (&r[2..], true), (Kind::DualShock, Some(0x11), _) if r.len() > 13 => (&r[3..], false), (_, Some(1), _) => (&r[1..], false), _ => return false };
    if d.len() < 10 { return false; } let b = if new { [d[7], d[8]] } else { [d[4], d[5]] }; (p.lx, p.ly, p.rx, p.ry) = (d[0], d[1], d[2], d[3]); (p.l2, p.r2) = if new { (d[4], d[5]) } else { (d[7], d[8]) };
    let round = [UP, UP | RIGHT, RIGHT, RIGHT | DOWN, DOWN, DOWN | LEFT, LEFT, LEFT | UP]; p.buttons = round.get(b[0] as usize & 15).copied().unwrap_or(0);
    for (i, k) in [SQUARE, CROSS, CIRCLE, TRIANGLE].into_iter().enumerate() { if b[0] >> (4 + i) & 1 != 0 { p.buttons |= k; } } for (i, k) in [L1, R1, 0, 0, SELECT, START, L3, R3].into_iter().enumerate() { if b[1] >> i & 1 != 0 { p.buttons |= k; } } if p.l2 > 30 { p.buttons |= L2; } if p.r2 > 30 { p.buttons |= R2; } true
}
/// Asked of a Sixaxis or a DualShock 3 plugged in by cable, it begins to speak.
pub const WAKE: [u8; 17] = { let mut b = [0; 17]; b[0] = 0xf2; b };
/// Which of the two it is: they carry the same numbers. `about`: what it answers when asked for its report 1. None: it does not say.
pub fn which(about: &[u8]) -> Option<super::gamepad::Model> { use super::gamepad::Model::*; match about { [_, 1, 3, ..] | [1, 3, 0, 5, ..] => Some(Sixaxis), [_, 1, 4, ..] | [1, 4, 0, 8, ..] => Some(DualShock3), _ => None } }
/// A Sixaxis or a DualShock 3: `r` begins with the kind of report, 1. False: about something else.
pub fn read_old(r: &[u8], p: &mut PadState) -> bool {
    if r.len() < 26 || r[0] != 1 || r[1] == 0xff { return false; } p.buttons = u16::from_le_bytes([r[2], 0]); // the first eight are in the console's own order
    for (i, k) in [L2, R2, L1, R1, TRIANGLE, CIRCLE, CROSS, SQUARE].into_iter().enumerate() { if r[3] >> i & 1 != 0 { p.buttons |= k; } }
    (p.lx, p.ly, p.rx, p.ry) = (r[6], r[7], r[8], r[9]); p.press = pressures(r); (p.l2, p.r2) = (p.press[8], p.press[9]); true
}
/// How hard each is pressed, by bit number.
pub fn pressures(r: &[u8]) -> [u8; 16] { let mut o = [0; 16]; if r.len() >= 26 && r[0] == 1 { for (i, k) in [UP, RIGHT, DOWN, LEFT, L2, R2, L1, R1, TRIANGLE, CIRCLE, CROSS, SQUARE].into_iter().enumerate() { o[k.trailing_zeros() as usize] = r[14 + i]; } } o }
/// Its order: the lamp of its player, and its motors (large, small). A Sixaxis has none and passes over them.
pub fn order_old(player: usize, shake: [u16; 2]) -> [u8; 36] {
    let mut o = [0u8; 36]; o[0] = 1; o[2] = 0xff; o[3] = (shake[1] > 0x3fff) as u8; o[4] = 0xff; o[5] = (shake[0] >> 8) as u8; o[10] = 2 << (player & 3); for i in 0..4 { o[11 + i * 5..16 + i * 5].copy_from_slice(&[0xff, 0x27, 0x10, 0, 0x32]); } o
}
/// The same, as Sony's own driver for Windows wants it.
pub fn order_driver(player: usize, shake: [u16; 2]) -> [u8; 49] {
    let mut o = [0u8; 49]; o[1] = if shake == [0; 2] { 1 } else { 2 }; if shake == [0; 2] { o[8 - (player & 3)] = 1; } else { o[5] = 0xff; o[6] = (shake[1] > 0x3fff) as u8; o[7] = 0xff; o[8] = (shake[0] >> 8) as u8; } o
}
