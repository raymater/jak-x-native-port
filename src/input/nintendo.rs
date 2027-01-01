//! The Nintendo Switch 2 Pro Controller: over a cable it stays silent until it has been asked for its reports, by orders on its second channel.
//! Recent systems do it (Linux from 7.4 on); this is for the others. Known from what others have published, and never tried on a real one.
use super::*;
/// One after the other, each followed by an answer. The last two choose the kind of report and start them.
pub const WAKE: [&[u8]; 10] = [
    &[7, 0x91, 0, 1, 0, 0, 0, 0], &[0xc, 0x91, 0, 2, 0, 4, 0, 0, 0x27, 0, 0, 0], &[0x11, 0x91, 0, 1, 0, 0, 0, 0], &[0xa, 0x91, 0, 8, 0, 0x14, 0, 0, 1, 255, 255, 255, 255, 255, 255, 255, 255, 0x35, 0, 0x46, 0, 0, 0, 0, 0, 0, 0, 0], &[0xc, 0x91, 0, 4, 0, 4, 0, 0, 0x27, 0, 0, 0],
    &[1, 0x91, 0, 0xc, 0, 0, 0, 0], &[1, 0x91, 0, 1, 0, 0, 0, 0], &[8, 0x91, 0, 2, 0, 4, 0, 0, 1, 0, 0, 0], &[3, 0x91, 0, 0xa, 0, 4, 0, 0, 9, 0, 0, 0], &[3, 0x91, 0, 0xd, 0, 8, 0, 0, 1, 0, 255, 255, 255, 255, 255, 255],
];
/// The lamp of a player.
pub fn lamp(player: usize) -> [u8; 16] { let mut o = [0; 16]; o[..8].copy_from_slice(&[9, 0x91, 0, 7, 0, 8, 0, 0]); o[8] = [1, 3][player & 1]; o }
/// `r` begins with the kind of report, 9. False: about something else.
pub fn read(r: &[u8], p: &mut PadState) -> bool {
    if r.len() < 12 || r[0] != 9 { return false; } p.buttons = 0;
    for (b, l) in [(r[3], [CROSS, CIRCLE, SQUARE, TRIANGLE, R1, R2, START, R3]), (r[4], [DOWN, RIGHT, LEFT, UP, L1, L2, SELECT, L3])] { for (i, k) in l.into_iter().enumerate() { if b >> i & 1 != 0 { p.buttons |= k; } } }
    let stick = |b: &[u8]| { let (x, y) = (b[0] as i32 | (b[1] as i32 & 15) << 8, b[1] as i32 >> 4 | (b[2] as i32) << 4); let f = |v: i32| ((v - 2048) * 128 / 1500 + 128).clamp(0, 255) as u8; (f(x), 255 - f(y)) }; // 12 bits each; they do not reach the ends
    ((p.lx, p.ly), (p.rx, p.ry)) = (stick(&r[6..9]), stick(&r[9..12])); true
}
