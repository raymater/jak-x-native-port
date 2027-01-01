//! Which screens have a variable refresh rate and HDR, and whether these are at work: told by the kernel (DRM), the same whatever the desktop. Only questions are
//! asked, which any program of the player in front of the screen may do; nothing is changed.
use crate::video::rate::{Hdr, LEAST, Vrr, bright, described};
use std::ffi::{c_int, c_void};
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
unsafe extern "C" { fn ioctl(f: c_int, what: u64, ...) -> c_int; }
#[repr(C)] #[derive(Default)] struct Resources { frames: u64, crtcs: u64, connectors: u64, encoders: u64, n: [u32; 4], size: [u32; 4] } // n: how many of each
#[repr(C)] #[derive(Default)] struct Connector { encoders: u64, modes: u64, properties: u64, values: u64, n_modes: u32, n_properties: u32, n_encoders: u32, encoder: u32, id: u32, kind: u32, number: u32, state: u32, mm: [u32; 2], points: u32, pad: u32 }
#[repr(C)] #[derive(Default)] struct Of { ids: u64, values: u64, n: u32, object: u32, kind: u32, pad: u32 }
#[repr(C)] struct Property { values: u64, blobs: u64, id: u32, flags: u32, name: [u8; 32], n: [u32; 2] }
#[repr(C)] struct Crtc { connectors: u64, n: u32, id: u32, frame: u32, x: u32, y: u32, gamma: u32, valid: u32, mode: [u8; 68] }
#[repr(C)] struct Blob { id: u32, n: u32, data: u64 }
const CRTC: u32 = 0xcccccccc;
const CONNECTOR: u32 = 0xc0c0c0c0;
const KINDS: [&str; 21] = ["Unknown", "VGA", "DVI-I", "DVI-D", "DVI-A", "Composite", "SVIDEO", "LVDS", "Component", "DIN", "DP", "HDMI-A", "HDMI-B", "TV", "eDP", "Virtual", "DSI", "DPI", "Writeback", "SPI", "USB"];
fn ask<T>(f: &File, number: u64, t: &mut T) -> bool { unsafe { ioctl(f.as_raw_fd(), 3 << 30 | (size_of::<T>() as u64) << 16 | 0x64 << 8 | number, (t as *mut T).cast::<c_void>()) == 0 } }
/// One screen that is lit. name: that of its socket, "DP-1"; size: that of its picture.
#[derive(Clone, Debug)]
pub struct Screen { pub name: String, pub size: (u32, u32), pub vrr: Vrr, pub hdr: Hdr }
fn properties(f: &File, object: u32, kind: u32) -> Vec<(String, u64)> {
    let mut o = Of { object, kind, ..Default::default() }; if !ask(f, 0xb9, &mut o) { return vec![]; } let n = o.n as usize; let (mut ids, mut values) = (vec![0u32; n], vec![0u64; n]); (o.ids, o.values) = (ids.as_mut_ptr() as u64, values.as_mut_ptr() as u64); if !ask(f, 0xb9, &mut o) || o.n as usize > n { return vec![]; }
    ids.iter().zip(&values).take(o.n as usize).filter_map(|(id, v)| { let mut p = Property { values: 0, blobs: 0, id: *id, flags: 0, name: [0; 32], n: [0; 2] }; ask(f, 0xaa, &mut p).then(|| (String::from_utf8_lossy(p.name.split(|c| *c == 0).next().unwrap_or(&[])).into_owned(), *v)) }).collect()
}
/// What the screen is told of the pictures' light: is it one of the curves of HDR (ST 2084, HLG)?
fn deep(f: &File, id: u64) -> bool { let mut d = [0u8; 64]; let mut b = Blob { id: id as u32, n: 64, data: d.as_mut_ptr() as u64 }; id != 0 && ask(f, 0xac, &mut b) && b.n >= 5 && matches!(d[4], 2 | 3) }
/// Every screen that is lit, on every card.
pub fn all() -> Vec<Screen> {
    let mut v = vec![]; for card in 0..16 {
        let Ok(f) = OpenOptions::new().read(true).write(true).open(format!("/dev/dri/card{card}")) else { continue }; let set = [3u64, 1]; unsafe { ioctl(f.as_raw_fd(), 1 << 30 | 16 << 16 | 0x64 << 8 | 0x0d, set.as_ptr()); } // told of everything, for this file alone
        let mut r = Resources::default(); if !ask(&f, 0xa0, &mut r) { continue; } let n = r.n; let mut ids = vec![0u32; n[2] as usize]; r = Resources { connectors: ids.as_mut_ptr() as u64, n: [0, 0, n[2], 0], ..Default::default() }; if !ask(&f, 0xa0, &mut r) || r.n[2] > n[2] { continue; }
        for id in ids.into_iter().take(r.n[2] as usize) {
            let mut mode = [0u8; 68]; let mut c = Connector { id, n_modes: 1, modes: mode.as_mut_ptr() as u64, ..Default::default() }; if !ask(&f, 0xa7, &mut c) || c.state != 1 { continue; } // one mode asked for: what is known is told, the screen itself is not disturbed
            let of = properties(&f, id, CONNECTOR); let get = |l: &[(String, u64)], n: &str| l.iter().find(|p| p.0 == n).map(|p| p.1); let Some(crtc) = get(&of, "CRTC_ID").filter(|c| *c != 0) else { continue };
            let mut k = Crtc { connectors: 0, n: 0, id: crtc as u32, frame: 0, x: 0, y: 0, gamma: 0, valid: 0, mode: [0; 68] }; if !ask(&f, 0xa1, &mut k) || k.valid == 0 { continue; } let two = |o: usize| u16::from_le_bytes([k.mode[o], k.mode[o + 1]]) as u32; let name = format!("{}-{}", KINDS.get(c.kind as usize).unwrap_or(&"Unknown"), c.number);
            let able = get(&of, "vrr_capable").is_some_and(|v| v != 0); let on = get(&properties(&f, crtc as u32, CRTC), "VRR_ENABLED").is_some_and(|v| v != 0); let edid = std::fs::read(format!("/sys/class/drm/card{card}-{name}/edid")).unwrap_or_default(); let least = described(&edid).unwrap_or(LEAST);
            let shown = deep(&f, get(&of, "HDR_OUTPUT_METADATA").unwrap_or(0)); let peak = bright(&edid);
            v.push(Screen { name, size: (two(4), two(14)), vrr: Vrr { able: able || on, on, least }, hdr: Hdr { able: shown || peak.is_some() && get(&of, "HDR_OUTPUT_METADATA").is_some(), on: shown, peak: peak.unwrap_or(0.0), white: 0.0 } });
        }
    } v
}
/// The one the desktop calls so, else the only one of that size, whichever way it is turned; X11 has names of its own with some drivers.
pub fn named(all: &[Screen], name: &str, size: (u32, u32)) -> (Vrr, Hdr) {
    if let Some(s) = all.iter().find(|s| s.name == name) { return (s.vrr, s.hdr); } if let [s] = all { return (s.vrr, s.hdr); } let mut like = all.iter().filter(|s| s.size == size || s.size == (size.1, size.0)); match (like.next(), like.next()) { (Some(s), None) => (s.vrr, s.hdr), _ => Default::default() }
}
