//! How each gamepad and its buttons look: their shape, colours and marks, drawn by this program itself. Used by the page of controls and, inside the game,
//! wherever the game shows a button of the console's own controller.
use crate::ink::{Ink, Tone, thin};
use crate::input::gamepad::{Kind, Model};
use Model::*;
/// Beyond the sixteen buttons by bit number: the two sticks, and the cross as a whole, sideways, and up and down.
pub const LEFT_STICK: usize = 16;
pub const RIGHT_STICK: usize = 17;
pub const CROSS_PAD: usize = 18;
pub const SIDEWAYS: usize = 19;
pub const UP_DOWN: usize = 20;
pub const SIGNS: usize = 21;
const WHITE: Tone = 0xf4f6fa;
fn sony(m: Model) -> bool { matches!(m.kind(), Kind::Sixaxis | Kind::DualShock | Kind::DualSense) }
/// What is printed on a button; empty: a sign, not a word.
pub fn printed(m: Model, b: usize) -> &'static str {
    match m.kind() {
        Kind::Xbox | Kind::Other => match b { 0 if m == Xbox360 => "Back", 0 => "View", 3 if m == Xbox360 => "Start", 3 => "Menu", 8..12 if m == SteamDeck => ["L2", "R2", "L1", "R1"][b - 8], 1 | 2 if m == SteamDeck => ["L3", "R3"][b - 1], 1 | 2 => ["LS", "RS"][b - 1], 8 => "LT", 9 => "RT", 10 => "LB", 11 => "RB", 12 => "Y", 13 => "B", 14 => "A", 15 => "X", _ => "" },
        Kind::Switch => match b { 0 => "−", 3 => "+", 1 => "L", 2 => "R", 8 => "ZL", 9 => "ZR", 10 => "L", 11 => "R", 12 => "X", 13 => "A", 14 => "B", 15 => "Y", _ => "" },
        k => match b { 0 => match k { Kind::Sixaxis => "SELECT", Kind::DualShock => "SHARE", _ => "Create" }, 3 => match k { Kind::Sixaxis => "START", Kind::DualShock => "OPTIONS", _ => "Options" }, 1 => "L3", 2 => "R3", 8 => "L2", 9 => "R2", 10 => "L1", 11 => "R1", _ => "" },
    }
}
/// The colours of a round button: its top, its bottom, its edge, its mark.
fn face(m: Model, b: usize) -> [Tone; 4] {
    let i = b - 12; match m { // triangle, circle, cross, square; or by place: top, right, bottom, left
        Xbox360 => [[0xffd95c, 0xe39a00, 0x3a2c05, WHITE], [0xf26a5a, 0xae120c, 0x3a0a08, WHITE], [0x9ad95a, 0x46901a, 0x12300a, WHITE], [0x5cabf5, 0x1450a8, 0x081c3c, WHITE]][i],
        Xbox | Other => [0x34363b, 0x0e0e10, 0x6a6e76, [0xffc93c, 0xf4503f, 0x7fd13b, 0x47a0f7][i]], Elite | Elite2 => [0x303237, 0x0b0b0d, 0x5d6068, 0xb4b8c0], SwitchPro => [0x56585d, 0x33353a, 0x85888f, WHITE], Switch2Pro => [0x2e2f33, 0x131416, 0x6d7078, WHITE],
        Sixaxis | DualShock3 => [0x35363b, 0x060607, 0x62656d, [0x3fd0ab, 0xf4626a, 0x8fb4f4, 0xea9bd0][i]], DualShock4 => [0x3b3d43, 0x202126, 0x74777f, [0x3fcdb0, 0xf0606c, 0x86a8ea, 0xdc92cd][i]], DualSense => [0xffffff, 0xd2d6de, 0x9a9fab, 0x666a75], DualSenseEdge => [0x34353b, 0x0f0f12, 0x7b7f88, 0xd4d7df],
        SteamDeck | GpdWin4 | LegionGo => [0x2b2d32, 0x08080a, 0x656972, WHITE], RogAlly => [0x3a2c30, 0x120c0e, 0x6a5e64, 0xc9ccd4],
    }
}
/// What the rest of it is made of: the plastic of triggers and small buttons from top to bottom, its edge, its marks.
fn body(m: Model) -> [Tone; 4] { match m { DualSense => [0xfafbfd, 0xcdd1da, 0x9a9fab, 0x4d515b], Xbox360 => [0x4a4c52, 0x1d1e21, 0x8b8f98, WHITE], SwitchPro => [0x57595e, 0x303237, 0x8b8f97, WHITE], _ => [0x44464c, 0x18191c, 0x868a93, WHITE] } }
fn mark(i: &mut Ink, m: Model, b: usize, c: Tone, k: f32) {
    if !sony(m) { i.word(0.0, 0.0, 47.0 * k, 90.0, c, printed(m, b)); return; } let t = 7.5 * k; match b { 12 => { i.line(&format!("M0 {}L{} {}L{} {}Z", -27.0 * k, 25.0 * k, 16.0 * k, -25.0 * k, 16.0 * k), t, c); } 13 => { i.ring(0.0, 0.0, 23.0 * k, t, c); } 14 => { let v = 19.5 * k; i.line(&format!("M{} {}L{v} {v}M{v} {}L{} {v}", -v, -v, -v, -v), t, c); } _ => { let v = 20.0 * k; i.frame(-v, -v, v * 2.0, v * 2.0, 0.5, t, c); } }
}
/// The four directions, those of `on` lit (bits: up, right, down, left).
fn cross(i: &mut Ink, m: Model, on: u8, lit: Tone) {
    let [top, bottom, edge, _] = body(m); let turn = |p: [f32; 2], d: usize| match d { 0 => p, 1 => [-p[1], p[0]], 2 => [-p[0], -p[1]], _ => [p[1], -p[0]] }; let shape = |l: &[[f32; 2]], d: usize| -> String { let mut t = String::new(); for (n, p) in l.iter().enumerate() { let q = turn(*p, d); t += &format!("{}{} {}", if n == 0 { "M" } else { "L" }, q[0], q[1]); } t + "Z" };
    if sony(m) { // four arrows whose points meet
        for d in 0..4 { let p = shape(&[[-14.0, -46.0], [14.0, -46.0], [14.0, -22.0], [0.0, -7.0], [-14.0, -22.0]], d); let is = on >> d & 1 != 0; i.line(&p, 5.0, edge); i.fill(&p, if is { lit } else { top }, if is { lit } else { bottom }); if !is || m.kind() == Kind::DualSense { let a = shape(&[[0.0, -40.0], [6.5, -31.0], [-6.5, -31.0]], d); i.fill(&a, if is { 0x30343c } else { edge }, if is { 0x30343c } else { edge }); } } return;
    }
    if matches!(m, Xbox360 | Elite | Elite2) { let steel = m != Xbox360; i.disc(0.0, 0.0, 48.0, if steel { 0xb9bdc6 } else { 0x5a5d64 }, if steel { 0x6a6e78 } else { 0x26272b }); i.ring(0.0, 0.0, 46.5, 3.0, if steel { 0xe3e6ec } else { 0x9ea2ab }); }
    let r = if matches!(m, Xbox360 | Elite | Elite2) { 38.0 } else { 46.0 }; let plus = "M-15 -R L15 -R L15 -15L R -15L R 15L15 15L15 R L-15 R L-15 15L -R 15L -R -15L-15 -15Z".replace('R', &r.to_string()); i.line(&plus, 6.0, edge); i.fill(&plus, top, bottom);
    for d in 0..4 { let is = on >> d & 1 != 0; if is { let p = shape(&[[-13.0, -r + 2.0], [13.0, -r + 2.0], [13.0, -13.0], [0.0, 0.0], [-13.0, -13.0]], d); i.fill(&p, lit, lit); } let a = shape(&[[0.0, -r + 6.0], [7.0, -r + 16.0], [-7.0, -r + 16.0]], d); let c = if is { 0x23252a } else { edge }; i.fill(&a, c, c); }
}
/// A stick seen from above; `word`: on its top.
fn stick(i: &mut Ink, m: Model, word: &str, press: bool) {
    let [top, bottom, edge, _] = if m == DualSense { body(DualShock4) } else { body(m) }; let ring = match m { Switch2Pro => 0xe6e8ee, Elite | Elite2 => 0xa4a8b2, _ => edge }; i.disc(0.0, 0.0, 46.0, 0x0b0b0d, 0x1e1f23); i.ring(0.0, 0.0, 44.5, 4.0, ring); i.disc(0.0, 0.0, 34.0, top, bottom); i.ring(0.0, 0.0, 33.0, 3.0, edge); i.disc(0.0, 0.0, 25.0, bottom, top);
    if !word.is_empty() { i.word(0.0, if press { -3.0 } else { 0.0 }, 24.0, 44.0, WHITE, word); } if press { i.fill("M-10 15L10 15L0 24Z", 0xffd24a, 0xffd24a); }
}
/// One button, in a square of 100 around the drawing's zero. `b`: its bit number, or one of the constants above.
pub fn button(i: &mut Ink, m: Model, b: usize) {
    let [top, bottom, edge, ink] = body(m); let lit = if m == DualSense { 0x3b8cff } else { 0xffd24a };
    match b {
        12..16 => {
            let [a, z, rim, c] = face(m, b); i.disc(0.0, 0.0, 47.0, rim, rim); i.disc(0.0, 0.0, 43.5, a, z); let gloss = !matches!(m, DualShock4 | SwitchPro | Switch2Pro); if m == Xbox360 { i.word(1.5, 2.5, 47.0, 90.0, thin(0, 0.45), printed(m, b)); } mark(i, m, b, c, if m == Xbox360 { 1.0 } else { 1.06 });
            if gloss { i.oval(0.0, -23.0, 31.0, 16.0, thin(0xffffff, if m == Xbox360 { 0.55 } else { 0.22 }), thin(0xffffff, 0.02)); }
        }
        4..8 => cross(i, m, 1 << (b - 4), lit), CROSS_PAD => cross(i, m, 15, lit), SIDEWAYS => cross(i, m, 0b1010, lit), UP_DOWN => cross(i, m, 0b0101, lit),
        8..12 => {
            let side = if b % 2 == 0 { 1.0 } else { -1.0 }; let p = if b >= 10 { "M-46 20L-46 0C-45 -17 -34 -26 -16 -26L38 -26C44 -26 47 -23 47 -17L47 18C47 24 44 27 38 27L-38 27C-43 27 -46 25 -46 20Z" } else { "M-30 46C-40 46 -45 40 -44 30C-41 -6 -30 -42 4 -46C28 -48 43 -38 43 -22L43 34C43 42 39 46 31 46Z" };
            let l: String = if side > 0.0 { p.into() } else { crate::ink::outline(p).iter().map(|(l, _)| l.iter().enumerate().map(|(n, q)| format!("{}{} {}", if n == 0 { "M" } else { "L" }, -q[0], q[1])).collect::<String>() + "Z").collect() };
            i.fill(&l, top, bottom).line(&l, 4.0, edge).word(side * if b < 10 { 3.0 } else { 0.0 }, if b < 10 { 4.0 } else { 0.5 }, if b < 10 { 34.0 } else { 32.0 }, 70.0, ink, printed(m, b));
        }
        1 | 2 => stick(i, m, printed(m, b), true), LEFT_STICK => stick(i, m, "L", false), RIGHT_STICK => stick(i, m, "R", false),
        _ => small(i, m, b == 3, true),
    }
}
/// The two small buttons of the middle: `right`: the one that pauses. `large`: with what is printed beside it.
fn small(i: &mut Ink, m: Model, right: bool, large: bool) {
    let [top, bottom, edge, ink] = body(m); let b = if right { 3 } else { 0 };
    match m.kind() {
        Kind::Switch => { i.disc(0.0, 0.0, 44.0, edge, edge).disc(0.0, 0.0, 40.0, top, bottom).line(if right { "M-20 0L20 0M0 -20L0 20" } else { "M-20 0L20 0" }, 9.0, ink); }
        Kind::Xbox | Kind::Other if m != Xbox360 => { i.disc(0.0, 0.0, 44.0, edge, edge).disc(0.0, 0.0, 40.0, top, bottom); if right { i.line("M-19 -13L19 -13M-19 0L19 0M-19 13L19 13", 6.0, ink); } else { i.frame(-21.0, -17.0, 27.0, 21.0, 2.0, 5.0, ink).bar(-8.0, -6.0, 31.0, 25.0, 3.0, bottom, bottom).frame(-5.0, -3.0, 27.0, 21.0, 2.0, 5.0, ink); } }
        Kind::Xbox | Kind::Other => { i.bar(-46.0, -28.0, 92.0, 56.0, 28.0, edge, edge).bar(-42.0, -24.0, 84.0, 48.0, 24.0, top, bottom).fill(if right { "M-11 -15L17 0L-11 15Z" } else { "M11 -15L-17 0L11 15Z" }, ink, ink); }
        Kind::Sixaxis => { let y = if large { -14.0 } else { 0.0 }; i.from_here(0.0, y, |i| { let p = if right { "M-22 -17L26 0L-22 17Z" } else { "M-26 -14L26 -14L26 14L-26 14Z" }; i.line(p, 9.0, edge).line(p, 4.0, top).fill(p, top, bottom); }); if large { i.word(0.0, 30.0, 20.0, 96.0, WHITE, printed(m, b)); } }
        Kind::DualShock => { let y = if large { 14.0 } else { 0.0 }; i.bar(-13.0, y - 27.0, 26.0, 54.0, 13.0, edge, edge).bar(-9.5, y - 23.5, 19.0, 47.0, 9.5, top, bottom); if large { i.word(0.0, -31.0, 20.0, 98.0, WHITE, printed(m, b)); } }
        Kind::DualSense => {
            let y = if large { 16.0 } else { 0.0 }; i.bar(-13.0, y - 27.0, 26.0, 54.0, 13.0, edge, edge).bar(-9.5, y - 23.5, 19.0, 47.0, 9.5, top, bottom); if large { let c = 0xe9ecf2; i.line(if right { "M-15 -43L15 -43M-15 -32L15 -32M-15 -21L15 -21" } else { "M0 -46L0 -26M-19 -40L-11 -25M19 -40L11 -25" }, 5.5, c); }
        }
    }
}
/// A key of the keyboard with what it bears, `wide` for 100 of height; `lit`: its colour if it has a use.
pub fn key(i: &mut Ink, label: &str, wide: f32, lit: Option<Tone>) {
    let (top, bottom) = lit.map_or((0x474c58, 0x2b2f39), |c| (c, c)); i.bar(-wide / 2.0 + 2.0, -48.0, wide - 4.0, 96.0, 14.0, 0x15171c, 0x0b0c10).bar(-wide / 2.0 + 5.0, -45.0, wide - 10.0, 84.0, 11.0, top, bottom); let arrow = match label { "↑" => "M0 -26L0 18M-17 -9L0 -26L17 -9", "↓" => "M0 -22L0 22M-17 5L0 22L17 5", "←" => "M-24 -2L24 -2M-7 -19L-24 -2L-7 15", "→" => "M-24 -2L24 -2M7 -19L24 -2L7 15", _ => "" };
    if !arrow.is_empty() { i.line(arrow, 8.0, WHITE); } else { i.word(0.0, -3.0, if label.chars().count() == 1 { 42.0 } else { 27.0 }, wide - 26.0, WHITE, label); }
}
/// A small keyboard, 72 by 48.
pub fn board(i: &mut Ink) { i.bar(-34.0, -20.0, 68.0, 40.0, 6.0, 0x8d94a4, 0x5b6170).bar(-31.5, -17.5, 63.0, 35.0, 4.0, 0x2b2f39, 0x1a1d24); for r in 0..3 { for c in 0..6 { let x = -28.5 + c as f32 * 9.7; i.bar(x, -14.5 + r as f32 * 8.6, 8.0, 7.0, 1.6, if (r, c) == (1, 1) || (r, c) == (1, 2) || (r, c) == (0, 2) || (r, c) == (1, 3) { 0xffd24a } else { 0xdfe3ec }, 0xb4bac8); } } i.bar(-18.0, 11.2, 36.0, 4.6, 1.6, 0xdfe3ec, 0xb4bac8); }
/// What an action does, as a sign in a square of 24. Beyond the actions: 24 the steering wheel, 25 the four ways, 26 nothing, 27 a layout, 28 the vibration, 29 two players, 30 as at first, 31 a loudspeaker.
pub fn deed(i: &mut Ink, d: usize) {
    let t = 2.0; let c = WHITE; match d {
        16 => { i.line("M20 19C20 11 16 8 5 8M9.5 3.5L5 8L9.5 12.5", t, c); } 17 => { i.line("M4 19C4 11 8 8 19 8M14.5 3.5L19 8L14.5 12.5", t, c); } 14 => { i.line("M5.5 19C0 12 4 4 12 4C20 4 24 12 18.5 19", t, c).line("M12 14L16.5 8", t + 0.4, c).disc(12.0, 14.5, 2.2, c, c); } 15 => { i.ring(12.0, 12.0, 6.0, t, c).line("M4.5 6C1.8 9.5 1.8 14.5 4.5 18M19.5 6C22.2 9.5 22.2 14.5 19.5 18M12 9L12 12.5", t, c).disc(12.0, 15.2, 1.1, c, c); }
        13 => { i.line("M5 21C5 15 11 14 11 8M11 21C11 16 17 14 17 8M13.5 6.5L17 3L20.5 6.5M8.4 8.6L11 6", t, c); } 8 => { i.line("M12 16L12 4M7 9L12 4L17 9M4 20.5L20 20.5", t, c); } 9 => { i.line("M12.5 2.5C13 8 18.5 9.5 18.5 15C18.5 19 15.5 21.5 12 21.5C8.5 21.5 5.5 19 5.5 15C5.5 12 7.5 10.5 8.5 8C9.5 9.5 10 10.5 10.5 11C12 9 12.7 6 12.5 2.5Z", t, c); }
        11 => { i.ring(12.0, 12.0, 6.5, t, c).line("M12 2.5L12 7M12 17L12 21.5M2.5 12L7 12M17 12L21.5 12", t, c).disc(12.0, 12.0, 1.4, c, c); } 10 => { i.disc(10.5, 14.5, 6.8, c, c).line("M15.3 9.7L17.5 7.5C19 6 20.5 7 21 5M10.5 7.7L10.5 7.7", t + 0.4, c); } 12 => { i.frame(2.5, 4.5, 19.0, 10.5, 4.5, t, c).line("M12 15L12 20.5M8 20.5L16 20.5M13.5 7.5L10 9.8L13.5 12", t, c); } 3 => { i.line("M8.5 5.5L8.5 18.5M15.5 5.5L15.5 18.5", 3.4, c); }
        4 | 18 | 22 => { i.line("M12 19L12 5M6.5 10.5L12 5L17.5 10.5", t, c); } 6 | 19 | 23 => { i.line("M12 5L12 19M6.5 13.5L12 19L17.5 13.5", t, c); } 7 | 20 => { i.line("M19 12L5 12M10.5 6.5L5 12L10.5 17.5", t, c); } 5 | 21 => { i.line("M5 12L19 12M13.5 6.5L19 12L13.5 17.5", t, c); }
        24 => { i.ring(12.0, 12.0, 9.0, 2.6, c).ring(12.0, 12.0, 2.4, t, c).line("M3.5 11L9.6 12M20.5 11L14.4 12M12 14.4L12 21", t, c); } 25 => { i.line("M12 3L12 21M3 12L21 12M9 6L12 3L15 6M9 18L12 21L15 18M6 9L3 12L6 15M18 9L21 12L18 15", 1.8, c); } 27 => { i.line("M4 8L20 8M4 16L20 16", t, c).disc(9.0, 8.0, 3.0, c, c).disc(15.0, 16.0, 3.0, c, c); }
        28 => { i.frame(8.0, 4.0, 8.0, 16.0, 2.5, t, c).line("M4.5 8L4.5 16M19.5 8L19.5 16M1.5 10L1.5 14M22.5 10L22.5 14", t, c); } 29 => { i.ring(8.0, 8.0, 3.4, t, c).ring(16.8, 9.0, 2.7, t, c).line("M2 20C2 11.5 14 11.5 14 20M16.5 14.5C20 14.5 22 16.5 22 20", t, c); } 30 => { i.line("M5 12C5 7.5 8.5 5 12 5C16 5 19 8 19 12C19 16 16 19 12 19C9.5 19 7.5 18 6.3 16.2M2 9L5 12.5L8.5 9.5", t, c); } 31 => { i.line("M4 9.5L4 14.5L7.5 14.5L12 18.5L12 5.5L7.5 9.5Z", t, c).line("M15 9C16.6 10.8 16.6 13.2 15 15M17.8 6.2C21.2 9.6 21.2 14.4 17.8 17.8", t, c); } _ => { i.line("M7 12L17 12", t, thin(c, 0.6)); }
    }
}
