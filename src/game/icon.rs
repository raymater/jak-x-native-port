//! The picture of the game's saves, as the console's memory card browser shows it: a small textured model, read from the
//! player's own disc and drawn here for the window, the task bar and the desktop. Nothing of it is kept in the port.
pub const FILE: &str = "DRIVERS/SAVEGAME.ICO";
fn half(d: &[u8], at: usize) -> Option<u16> { Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().unwrap())) }
fn word(d: &[u8], at: usize) -> Option<usize> { Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().unwrap()) as usize) }
fn number(d: &[u8], at: usize) -> Option<f32> { Some(half(d, at)? as i16 as f32 / 4096.0) }
#[derive(Clone, Copy)]
struct Corner { at: [f32; 3], uv: [f32; 2], color: [f32; 3] }
struct Model { corners: Vec<Corner>, texture: Vec<u16> }
const SIDE: usize = 128;                           // of the texture
fn model(d: &[u8]) -> Option<Model> {
    if word(d, 0)? != 0x10000 { return None; } let (shapes, kind, n) = (word(d, 4)?, word(d, 8)?, word(d, 16)?); if !(1..=8).contains(&shapes) || n > 0x10000 || n % 3 != 0 { return None; } let mut at = 20;
    let mut corners = Vec::with_capacity(n); for _ in 0..n { let r = at + shapes * 8 + 8; let c = d.get(r + 4..r + 8)?; corners.push(Corner { at: [number(d, at)?, number(d, at + 2)?, number(d, at + 4)?], uv: [number(d, r)?, number(d, r + 2)?], color: [0, 1, 2].map(|i| c[i] as f32 / 255.0) }); at = r + 8; }
    let frames = word(d, at + 16)?; at += 20; for _ in 0..frames { at += 8 + word(d, at + 4)? * 8; } // the movements
    let all = SIDE * SIDE; let mut texture = Vec::with_capacity(all);
    if kind & 8 == 0 { for i in 0..all { texture.push(half(d, at + i * 2)?); } } else {
        let end = at + 4 + word(d, at)?; at += 4;
        while at < end && texture.len() < all { let c = half(d, at)? as usize; at += 2; if c < 0xff00 { let v = half(d, at)?; at += 2; texture.extend(std::iter::repeat_n(v, c)); } else { for _ in 0..0x10000 - c { texture.push(half(d, at)?); at += 2; } } }
        if texture.len() < all { return None; }
    }
    Some(Model { corners, texture })
}
/// Turned towards us, seen from a little above: from the side its tail would leave it very small in a task bar.
const TURN: f32 = 1.2;
const TILT: f32 = 0.25;
/// The model, `size` points wide and high: red, green, blue, opacity.
pub fn picture(d: &[u8], size: usize) -> Option<Vec<u8>> {
    const FINE: usize = 4; let mut m = model(d)?; let (s, c) = TURN.sin_cos(); let (ts, tc) = TILT.sin_cos();
    for q in &mut m.corners { let [x, y, z] = q.at; let (x, z) = (x * c + z * s, z * c - x * s); q.at = [x, y * tc + z * ts, z * tc - y * ts]; }
    let n = size * FINE; let mut lo = [f32::MAX; 2]; let mut hi = [f32::MIN; 2]; for c in &m.corners { for i in 0..2 { lo[i] = lo[i].min(c.at[i]); hi[i] = hi[i].max(c.at[i]); } }
    let k = n as f32 * 0.97 / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-3); let place = |c: &Corner| [(c.at[0] - (lo[0] + hi[0]) / 2.0) * k + n as f32 / 2.0, (c.at[1] - (lo[1] + hi[1]) / 2.0) * k + n as f32 / 2.0, c.at[2]];
    let texel = |x: i32, y: i32| { let v = m.texture[(y.rem_euclid(SIDE as i32) as usize) * SIDE + x.rem_euclid(SIDE as i32) as usize]; [0, 5, 10].map(|s| (v >> s & 31) as f32 / 31.0) };
    let mut far = vec![f32::MAX; n * n]; let mut fine = vec![[0f32; 3]; n * n];
    for t in m.corners.as_chunks::<3>().0 {
        let p = [0, 1, 2].map(|i| place(&t[i])); let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]); if area.abs() < 1e-6 { continue; }
        let span = |i: usize| { let v = p.map(|q| q[i]); (v.iter().copied().fold(f32::MAX, f32::min).floor().max(0.0) as usize, (v.iter().copied().fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(n)) }; let ((x0, x1), (y0, y1)) = (span(0), span(1));
        for y in y0..y1 { for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5); let edge = |a: [f32; 3], b: [f32; 3]| ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area; let w = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])]; if w.iter().any(|v| *v < 0.0) { continue; }
            let mix = |f: &dyn Fn(usize) -> f32| w[0] * f(0) + w[1] * f(1) + w[2] * f(2); let z = mix(&|i| p[i][2]); let o = y * n + x; if z >= far[o] { continue; } far[o] = z;
            let (u, v) = (mix(&|i| t[i].uv[0]) * SIDE as f32 - 0.5, mix(&|i| t[i].uv[1]) * SIDE as f32 - 0.5); let (i, j) = (u.floor(), v.floor()); let (a, b) = (u - i, v - j); let (i, j) = (i as i32, j as i32); let (c00, c10, c01, c11) = (texel(i, j), texel(i + 1, j), texel(i, j + 1), texel(i + 1, j + 1));
            fine[o] = std::array::from_fn(|c| ((c00[c] * (1.0 - a) + c10[c] * a) * (1.0 - b) + (c01[c] * (1.0 - a) + c11[c] * a) * b) * mix(&|i| t[i].color[c]));
        } }
    }
    let mut o = Vec::with_capacity(size * size * 4);
    for y in 0..size { for x in 0..size {
        let mut sum = [0f32; 3]; let mut inside = 0f32; for j in 0..FINE { for i in 0..FINE { let a = (y * FINE + j) * n + x * FINE + i; if far[a] < f32::MAX { inside += 1.0; for c in 0..3 { sum[c] += fine[a][c]; } } } }
        for s in sum { o.push((s / inside.max(1.0) * 255.0 + 0.5).min(255.0) as u8); } o.push((inside * 255.0 / (FINE * FINE) as f32 + 0.5) as u8);
    } }
    Some(o)
}
/// Of the files for the desktop.
pub const SIZES: [usize; 9] = [16, 22, 24, 32, 48, 64, 128, 256, 512];
/// What the window manager wants: width, height, then the points, for several sizes.
pub fn for_window(d: &[u8]) -> Vec<u32> { let mut o = vec![]; for s in [16, 32, 48, 64, 128, 256] { if let Some(p) = picture(d, s) { o.extend([s as u32; 2]); o.extend(p.as_chunks::<4>().0.iter().map(|c| u32::from_be_bytes([c[3], c[0], c[1], c[2]]))); } } o }
/// A picture file any desktop reads.
pub fn png(rgba: &[u8], size: usize) -> Vec<u8> {
    let mut raw = vec![]; for l in rgba.chunks(size * 4) { raw.push(0); raw.extend_from_slice(l); }
    let mut z = vec![0x78, 1]; let blocks = raw.chunks(65535); let last = blocks.len() - 1; for (i, b) in blocks.enumerate() { z.push((i == last) as u8); z.extend((b.len() as u16).to_le_bytes()); z.extend((!(b.len() as u16)).to_le_bytes()); z.extend_from_slice(b); }
    let (mut a, mut b) = (1u32, 0u32); for v in &raw { a = (a + *v as u32) % 65521; b = (b + a) % 65521; } z.extend((b << 16 | a).to_be_bytes());
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec(); let mut head = vec![]; head.extend((size as u32).to_be_bytes()); head.extend((size as u32).to_be_bytes()); head.extend([8, 6, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] {
        o.extend((data.len() as u32).to_be_bytes()); let from = o.len(); o.extend_from_slice(kind); o.extend_from_slice(data); let mut c = !0u32; for v in &o[from..] { c ^= *v as u32; for _ in 0..8 { c = if c & 1 != 0 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }; } } o.extend((!c).to_be_bytes());
    }
    o
}
