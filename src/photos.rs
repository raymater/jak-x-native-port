//! The gamepads as they are: a photograph of each, taken out of its background, and where its buttons are on it. Who took them: credits.txt.
use crate::input::gamepad::Model::{self, *};
use crate::installer::pictures::{Picture, jpeg};
use std::sync::{OnceLock, atomic::{AtomicU32, Ordering::Relaxed}};
/// How tall the sheet a photograph lies on is, when it is 400 wide; its middle is 0 across, and 0 down is a little below its top.
pub const TALL: f32 = 284.0;
pub const ABOVE: f32 = 17.0;
/// And how much room its light takes on every side.
pub const ROOM: f32 = 36.0;
/// Where the buttons are, by place: the sticks once as buttons and once as sticks. Then how far around them a ring goes: stick, cross, button, small button.
pub fn places(m: Model) -> ([[f32; 2]; 18], [f32; 4]) {
    let (p, r): ([[f32; 2]; 16], [f32; 4]) = match m {
        Xbox360 => ([[-34.2, 62.2], [-105.5, 57.0], [41.9, 103.2], [43.0, 60.7], [-62.5, 92.7], [-42.6, 107.4], [-64.6, 123.1], [-85.6, 108.4], [-92.4, 10.5], [128.0, 5.8], [-102.9, 25.0], [135.8, 21.8], [116.4, 33.9], [142.1, 55.9], [108.0, 79.0], [83.4, 57.0]], [55.0, 70.0, 30.0, 22.0]),
        Xbox | Other | GpdWin4 => ([[-18.9, 60.6], [-98.6, 55.7], [78.0, 122.9], [42.0, 60.6], [-42.7, 110.6], [-22.4, 131.6], [-42.7, 153.3], [-64.7, 133.3], [-88.1, -14.3], [102.4, -12.2], [-95.1, -1.3], [109.4, 1.2], [114.7, 34.7], [142.0, 64.1], [118.9, 90.7], [90.6, 62.7]], [58.0, 70.0, 31.0, 21.0]),
        Elite => ([[-33.2, 77.1], [-125.5, 75.0], [67.5, 148.4], [33.6, 77.1], [-59.8, 134.4], [-40.9, 153.6], [-59.8, 171.8], [-79.4, 154.3], [-95.1, -10.8], [92.0, -10.8], [-109.1, 3.3], [104.2, 3.3], [116.8, 45.2], [146.2, 76.0], [117.5, 107.5], [87.4, 75.7]], [60.0, 72.0, 34.0, 24.0]),
        Elite2 => ([[-29.5, 71.2], [-115.5, 61.2], [66.0, 138.3], [35.6, 71.2], [-55.7, 123.1], [-33.7, 145.1], [-55.7, 167.7], [-78.3, 145.1], [-92.4, -10.5], [93.9, -10.5], [-110.8, 4.0], [109.6, 4.0], [116.4, 42.8], [145.3, 74.8], [116.4, 102.1], [86.5, 72.2]], [66.0, 76.0, 33.0, 23.0]),
        SwitchPro => ([[-38.9, 42.3], [-102.9, 58.0], [46.6, 91.6], [54.5, 41.2], [-62.5, 84.8], [-45.2, 97.4], [-66.7, 111.6], [-83.5, 99.5], [-76.7, 11.6], [104.4, 10.5], [-95.0, 23.9], [120.1, 21.8], [107.5, 38.6], [135.8, 55.9], [102.3, 74.8], [75.0, 57.0]], [52.0, 65.0, 30.0, 20.0]),
        Switch2Pro => ([[-45.7, 50.7], [-122.5, 90.0], [67.0, 158.0], [65.5, 54.0], [-58.5, 130.5], [-37.5, 153.5], [-59.2, 175.5], [-80.5, 153.0], [-90.0, -4.5], [100.0, -0.7], [-112.5, 4.2], [125.0, 6.7], [129.5, 58.7], [163.7, 91.0], [126.7, 123.0], [92.0, 90.5]], [66.0, 80.0, 39.0, 27.0]),
        Sixaxis => ([[-28.4, 74.3], [-77.7, 108.9], [36.7, 105.3], [37.2, 74.8], [-98.7, 52.3], [-83.0, 69.6], [-111.8, 84.3], [-125.0, 70.6], [-76.7, 8.4], [143.7, 8.4], [-76.7, 25.0], [143.7, 25.0], [122.7, 47.5], [142.7, 71.2], [101.7, 93.2], [80.2, 70.1]], [52.0, 65.0, 28.0, 24.0]),
        DualShock3 => ([[-28.9, 74.3], [-76.7, 108.9], [36.1, 107.4], [36.7, 74.8], [-97.1, 51.2], [-84.0, 69.6], [-110.8, 83.8], [-124.4, 70.1], [-76.7, 8.4], [143.7, 8.4], [-76.7, 25.0], [143.7, 25.0], [119.0, 48.1], [143.7, 71.2], [100.7, 93.2], [79.7, 70.1]], [52.0, 65.0, 28.0, 24.0]),
        DualShock4 => ([[-56.2, 34.4], [-68.8, 102.6], [49.3, 101.6], [93.9, 33.4], [-99.8, 44.9], [-86.1, 61.7], [-113.9, 77.5], [-126.5, 61.7], [-76.7, 12.6], [149.0, 11.6], [-92.4, 25.0], [162.1, 25.0], [130.6, 37.6], [151.6, 60.7], [115.9, 81.7], [96.0, 60.1]], [52.0, 66.0, 28.0, 20.0]),
        DualSense => ([[-86.2, 9.2], [-52.0, 90.0], [70.5, 90.0], [91.2, 9.7], [-114.7, 29.2], [-93.7, 46.2], [-113.0, 64.2], [-133.5, 47.5], [-117.5, -5.7], [117.5, -5.7], [-127.5, -1.5], [127.5, -1.5], [121.2, 22.2], [150.5, 48.2], [124.2, 73.7], [95.5, 47.5]], [50.0, 72.0, 30.0, 23.0]),
        DualSenseEdge => ([[-92.4, 10.3], [-64.1, 97.9], [67.1, 96.3], [91.8, 10.3], [-124.4, 32.9], [-105.0, 49.6], [-126.0, 73.3], [-146.5, 49.6], [-116.0, -12.0], [117.5, -12.0], [-134.4, -1.3], [135.8, -1.3], [123.2, 23.9], [152.1, 52.3], [124.8, 79.0], [94.9, 50.7]], [54.0, 70.0, 30.0, 20.0]),
        SteamDeck => ([[-153.2, 56.5], [-139.2, 76.7], [140.0, 76.7], [153.2, 56.2], [-175.5, 62.5], [-165.0, 72.2], [-175.5, 82.5], [-185.5, 72.2], [-160.0, 41.0], [160.0, 41.0], [-150.0, 49.0], [150.0, 49.0], [175.0, 60.5], [186.7, 72.0], [175.0, 83.0], [163.0, 72.0]], [36.0, 40.0, 17.0, 17.0]),
        RogAlly => ([[-125.2, 84.0], [-170.0, 88.5], [140.7, 112.2], [125.2, 83.5], [-138.5, 107.5], [-128.5, 117.0], [-138.5, 126.5], [-148.5, 117.0], [-160.0, 42.0], [160.0, 42.0], [-150.0, 50.0], [150.0, 50.0], [165.7, 65.2], [178.2, 79.5], [165.5, 93.7], [151.7, 79.5]], [40.0, 42.0, 19.0, 18.0]),
        LegionGo => ([[-155.2, 167.2], [-175.7, 80.5], [153.7, 115.0], [-155.2, 149.0], [-155.2, 102.2], [-145.2, 111.7], [-155.2, 121.0], [-165.2, 111.7], [-160.0, 44.0], [160.0, 44.0], [-150.0, 50.0], [150.0, 50.0], [169.7, 70.5], [181.2, 82.2], [169.7, 93.5], [158.2, 82.2]], [38.0, 40.0, 17.0, 16.0]),
    };
    (std::array::from_fn(|i| if i < 16 { p[i] } else { p[i - 15] }), r)
}
/// No photograph of the GPD Win 4 may be used freely: that of an Xbox gamepad, whose buttons have the same names, stands for it.
/// The upper half of each file is the photograph, the lower half says what of it is the gamepad.
fn photo(m: Model) -> &'static Picture {
    static ALL: [OnceLock<Picture>; 16] = [const { OnceLock::new() }; 16]; let m = if matches!(m, Other | GpdWin4) { Xbox } else { m };
    ALL[m as usize].get_or_init(|| {
        let p = jpeg(match m { Xbox360 => include_bytes!("photos/xbox360.jpg"), Xbox | Other | GpdWin4 => include_bytes!("photos/xbox.jpg"), Elite => include_bytes!("photos/elite.jpg"), Elite2 => include_bytes!("photos/elite2.jpg"), SwitchPro => include_bytes!("photos/switchpro.jpg"), Switch2Pro => include_bytes!("photos/switch2pro.jpg"), Sixaxis => include_bytes!("photos/sixaxis.jpg"), DualShock3 => include_bytes!("photos/dualshock3.jpg"), DualShock4 => include_bytes!("photos/dualshock4.jpg"), DualSense => include_bytes!("photos/dualsense.jpg"), DualSenseEdge => include_bytes!("photos/dualsenseedge.jpg"), SteamDeck => include_bytes!("photos/steamdeck.jpg"), RogAlly => include_bytes!("photos/rogally.jpg"), LegionGo => include_bytes!("photos/legiongo.jpg") }).expect("photograph");
        let h = p.h / 2; let half = p.w * h; let dots = (0..half).map(|i| { let a = p.dots[half + i][1] as u32; let a = if a < 8 { 0 } else if a > 247 { 255 } else { a }; let c = p.dots[i]; [0, 1, 2, 3].map(|k| if k == 3 { a as u8 } else { (c[k] as u32 * a / 255) as u8 }) }).collect(); Picture { w: p.w, h, dots }
    })
}
/// Reading a photograph takes longer than a picture lasts: done ahead, on the side, once for each model.
pub fn ready(m: Model) { static ASKED: AtomicU32 = AtomicU32::new(0); if ASKED.fetch_or(1 << m as u32, Relaxed) >> m as u32 & 1 == 0 { let _ = std::thread::Builder::new().name("photograph".into()).spawn(move || { photo(m); }); } }
/// The gamepad with the room around it, on `w` by `h` points, before a light that follows its shape: most of them are black, and so is the page.
pub fn pad(m: Model, w: usize, h: usize) -> Vec<[u8; 4]> {
    let p = photo(m); let (sx, sy) = ((400.0 + 2.0 * ROOM) * 4.0 / w as f32, (TALL + 2.0 * ROOM) * 4.0 / h as f32); let mut o = Vec::with_capacity(w * h);
    // the light: the shape on squares of 16 points, made soft; the room is 9 of them wide
    let (lw, lh, room) = (p.w / 16 + 18, p.h / 16 + 18, ROOM * 4.0); let mut light: Vec<f32> = (0..lw * lh).map(|i| { let (x, y) = (i % lw, i / lw); if x < 9 || y < 9 || x >= lw - 9 || y >= lh - 9 { 0.0 } else { p.dots[((y - 9) * 16 + 8) * p.w + (x - 9) * 16 + 8][3] as f32 / 255.0 } }).collect();
    for _ in 0..3 { for (step, n) in [(1, lw), (lw, lh)] { let old = light.clone(); for (i, l) in light.iter_mut().enumerate() { let at = i / step % n; *l = (0..5).filter(|k| (2..n + 2).contains(&(at + k))).map(|k| old[i + k * step - 2 * step]).sum::<f32>() / 5.0; } } }
    // the points a place is made of, and how much of each: a curve that stays crisp, as wide as the photograph is made smaller
    let curve = |x: f32| { let x = x.abs(); if x < 1.0 { (1.5 * x - 2.5) * x * x + 1.0 } else if x < 2.0 { ((2.5 - 0.5 * x) * x - 4.0) * x + 2.0 } else { 0.0 } };
    let share = |i: usize, s: f32, n: usize| -> Vec<(usize, f32)> { let k = s.max(1.0); let c = (i as f32 + 0.5) * s - 0.5 - room; let all: Vec<(i32, f32)> = ((c - 2.0 * k).ceil() as i32..=(c + 2.0 * k).floor() as i32).map(|v| (v, curve((v as f32 - c) / k))).collect(); let sum: f32 = all.iter().map(|a| a.1).sum(); all.into_iter().filter(|a| a.0 >= 0 && a.0 < n as i32 && a.1 != 0.0).map(|(v, f)| (v as usize, f / sum)).collect() };
    let across: Vec<Vec<(usize, f32)>> = (0..w).map(|x| share(x, sx, p.w)).collect(); let mut narrow = vec![[0f32; 4]; w * p.h]; // first across, then down
    for (line, from) in narrow.chunks_exact_mut(w).zip(p.dots.chunks_exact(p.w)) { for (o, a) in line.iter_mut().zip(&across) { for (u, g) in a { for (o, d) in o.iter_mut().zip(from[*u]) { *o += d as f32 * g; } } } }
    for y in 0..h {
        let rows = share(y, sy, p.h); let v = ((y as f32 + 0.5) * sy / 16.0 - 0.5).clamp(0.0, lh as f32 - 1.001);
        for x in 0..w {
            let mut s = [0f32; 4]; for (v, f) in &rows { for (s, d) in s.iter_mut().zip(narrow[v * w + x]) { *s += d * f; } } let clear = s[3].clamp(0.0, 255.0); let s = [s[0].clamp(0.0, clear), s[1].clamp(0.0, clear), s[2].clamp(0.0, clear), clear];
            let u = ((x as f32 + 0.5) * sx / 16.0 - 0.5).clamp(0.0, lw as f32 - 1.001); let (i, fu, fv) = (v as usize * lw + u as usize, u.fract(), v.fract()); let l = (light[i] * (1.0 - fu) + light[i + 1] * fu) * (1.0 - fv) + (light[i + lw] * (1.0 - fu) + light[i + lw + 1] * fu) * fv;
            let l = 0.8 * l * (1.0 - s[3] / 255.0); let blue = [122.0, 150.0, 214.0, 255.0]; o.push([0, 1, 2, 3].map(|k| (s[k] + blue[k] * l + 0.5).min(255.0) as u8));
        }
    } o
}
