//! How many pictures per second the screen shows, the one where the window is, and whether it waits for each picture instead of showing them at a fixed
//! pace (variable refresh rate: G-Sync, FreeSync, Adaptive-Sync, HDMI VRR). Asked to the system once per second, on a thread of its own.
use super::window::Place;
use crate::core::stop::env;
use crate::settings::Controls;
use crate::sys::rate::Rate;
pub use crate::sys::rate::screens;
use std::sync::{Arc, atomic::Ordering::Relaxed};
/// able: the screen and the card can do it; on: it is at work now, for certain; least: the lowest pace the screen follows, in pictures per second.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Vrr { pub able: bool, pub on: bool, pub least: f32 }
/// HDR. able: the screen can show it; on: the system has it at work there; peak: the brightest it says it can be, in candelas per square metre, 0 if it does not say; white: how bright
/// the system shows the white of ordinary programs there, 0 if it does not say.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Hdr { pub able: bool, pub on: bool, pub peak: f32, pub white: f32 }
/// One screen: its size, its pictures per second, and what else it can do.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Seen { pub w: u32, pub h: u32, pub hz: f32, pub vrr: Vrr, pub hdr: Hdr }
/// The lowest pace when the screen does not tell it: that of most of them.
pub const LEAST: f32 = 48.0;
/// The same as the screen itself describes it, in the data every screen gives (EDID). Some name it in a block made for it: AMD's, HDMI's, DisplayID's; the
/// others only say that any pace suits them, between two limits.
#[cfg_attr(all(target_os = "macos", not(test)), allow(dead_code))]
pub fn described(e: &[u8]) -> Option<f32> {
    if e.len() < 128 || e[..8] != [0, 255, 255, 255, 255, 255, 255, 0] { return None; } let sure = |least: u8| Some(if least > 0 { least as f32 } else { LEAST });
    let limits = (54..126).step_by(18).map(|o| &e[o..o + 18]).find(|d| d[..4] == [0, 0, 0, 0xfd]).map(|d| (d[5] as u32 + if d[4] & 3 == 3 { 255 } else { 0 }, d[6] as u32 + if d[4] & 2 != 0 { 255 } else { 0 }));
    for b in e[128..].as_chunks::<128>().0 { match b[0] {
        2 => { let end = (b[2] as usize).clamp(4, 127); let mut o = 4; while o < end { let (kind, n) = (b[o] >> 5, b[o] as usize & 31); let Some(d) = b.get(o + 1..o + 1 + n) else { break }; o += 1 + n;
            if kind == 3 && d.starts_with(&[0x1a, 0, 0]) && n >= 7 && d[6] > d[5] { return sure(d[5]); } // AMD FreeSync
            if (kind == 3 && d.starts_with(&[0xd8, 0x5d, 0xc4]) || kind == 7 && d.first() == Some(&0x79)) && n >= 10 && d[8] & 63 != 0 { return sure(d[8] & 63); } // HDMI Forum
        } }
        0x70 => { let end = (5 + b[2] as usize).min(127); let mut o = 5; while o + 3 <= end { let n = b[o + 2] as usize; if b[o] == 0x2b && n > 0 { return Some(limits.map_or(LEAST, |l| l.0 as f32)); } if b[o] == 0 && n == 0 { break; } o += 3 + n; } } // Adaptive-Sync, by DisplayID
        _ => {}
    } }
    let any_pace = e[18] == 1 && e[19] >= 4 && e[24] & 1 != 0 && e[20] & 0x8f == 0x85; limits.filter(|l| any_pace && l.1 > l.0 + 10).map(|l| l.0 as f32) // over DisplayPort
}
/// Can the screen show HDR, by the same description? The brightest it can be, 0 if it does not say. (CTA-861.3: the curve named ST 2084 is the one of HDR10.)
#[cfg_attr(all(target_os = "macos", not(test)), allow(dead_code))]
pub fn bright(e: &[u8]) -> Option<f32> {
    if e.len() < 128 || e[..8] != [0, 255, 255, 255, 255, 255, 255, 0] { return None; }
    for b in e[128..].as_chunks::<128>().0 { if b[0] != 2 { continue; } let end = (b[2] as usize).clamp(4, 127); let mut o = 4; while o < end { let (kind, n) = (b[o] >> 5, b[o] as usize & 31); let Some(d) = b.get(o + 1..o + 1 + n) else { break }; o += 1 + n;
        if kind == 7 && n >= 3 && d[0] == 6 { return (d[1] & 4 != 0).then(|| d.get(3).filter(|v| **v > 0).map_or(0.0, |v| 50.0 * 2f32.powf(*v as f32 / 32.0))); }
    } } None
}
/// PS2RT_HDR, for the tests: "0" for a screen without it, "off" for one where it is not at work, else the brightest it can be.
fn forced_hdr() -> Option<Hdr> { let v = env("PS2RT_HDR")?; let peak: f32 = v.parse().unwrap_or(0.0); Some(Hdr { able: v != "0", on: peak > 0.0, peak, white: 0.0 }) }
/// PS2RT_VRR, for the tests: "0" for a screen without it, or the lowest pace of one where it is at work; "48/120" also says the screen's own pace.
fn forced() -> Option<Vrr> { let v: f32 = env("PS2RT_VRR")?.split('/').next()?.parse().ok()?; Some(Vrr { able: v > 0.0, on: v > 0.0, least: v }) }
/// Keeps `controls.refresh` and `controls.vrr` up to date for as long as the program runs. Without an answer they stay at 0.
pub fn watch(window: Place, controls: Arc<Controls>) {
    let window = (window.0 as usize, window.1); let known = (forced().unwrap_or_default(), forced_hdr().unwrap_or_default()); controls.see(known); std::thread::spawn(move || {
        crate::sys::enter_thread("screen rate"); let Some(mut r) = Rate::new((window.0 as *mut _, window.1)) else { return }; let mut was = None;
        while let Some(v) = r.ask() {
            if let Some((hz, vrr, hdr)) = v {
                let hz = env("PS2RT_VRR").and_then(|t| t.split_once('/')?.1.parse().ok()).unwrap_or(hz);
                let vrr = forced().unwrap_or(vrr); if controls.refresh.swap(hz.to_bits(), Relaxed) != hz.to_bits() { eprintln!("[screen] {hz:.2} pictures per second"); } let hdr = forced_hdr().unwrap_or(hdr); controls.see((vrr, hdr));
                if was.is_none_or(|w: (Vrr, Hdr)| (w.1.able, w.1.on) != (hdr.able, hdr.on)) { eprintln!("[screen] HDR: {}", if hdr.on { format!("on, up to {:.0} cd/m2, white at {:.0}", hdr.peak, hdr.white) } else if hdr.able { "possible, not at work".into() } else { "no".to_string() }); }
                if was.is_none_or(|w| w.0 != vrr) { eprintln!("[screen] variable refresh rate: {}", if vrr.on { format!("on, from {:.0} pictures per second", vrr.least) } else if vrr.able { "possible, not at work".into() } else { "no".to_string() }); } was = Some((vrr, hdr));
            } std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}
/// Without vertical synchronisation, which pictures are left out: some drivers wait for the screen all the same, and a screen slower than the game would slow it down. due: when the next
/// picture is expected; held: how long the screen made the last one wait; left: how many were left out in a row. In nanoseconds.
#[cfg(target_arch = "x86")]
#[derive(Default)]
pub struct Turn { due: i64, pub held: i64, left: u32 }
#[cfg(target_arch = "x86")]
impl Turn {
    /// A picture is there, now: is it shown?
    pub fn shows(&mut self, now: i64) -> bool {
        const PERIOD: i64 = 16_683_350; self.due += PERIOD; if now < self.due || now > self.due + 6 * PERIOD { self.due = now; } let show = now - self.due < PERIOD * 5 / 4 || self.held < 2_000_000 || self.left >= 2; self.left = if show { 0 } else { self.left + 1 }; show
    }
}
