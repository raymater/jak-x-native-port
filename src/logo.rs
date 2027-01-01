//! The "PlayStation 2" logo the console shows before a game: a video with its sound, kept in the program itself. It was recorded from this
//! engine running the console's own animation, in 2880x2160 and before any finishing step, so that it goes through the same ones as the game's
//! pictures. A graphics card that does not decode such videos goes straight to the game.
use crate::audio::Tape;
use crate::core::stop::{env_on, guard};
use crate::films::Kind;
use crate::front::Pace;
use crate::graphics::CYCLES_PER_PICTURE;
use crate::gs::gs::Sink;
use crate::input::Input;
use crate::settings::{Controls, Settings};
use crate::video::{renderer::Renderer, vk::Vk, window::Window};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, atomic::Ordering::Relaxed};
/// Made like the converted films: H.265 in ten bits, one picture referring only to the one before.
pub const VIDEO: &[u8] = include_bytes!("logo/logo.hevc");
/// H.264 fallback when Vulkan/H.265 decoding is not available.
pub const VIDEO_H264: &[u8] = include_bytes!("logo/logo.h264");
/// MPEG-2 fallback, Main Profile, limited to 1440x1080 by the embedded source.
pub const VIDEO_MPEG2: &[u8] = include_bytes!("logo/logo.m2v");
/// MPEG-2 pre-decoded frames for Windows DirectX 9, as one small PNG container (206 frames).
pub const VIDEO_DX9: &[u8] = include_bytes!("logo/logo-dx9.jak");
/// 48 kHz, sixteen bits, two channels.
pub const SOUND: &[u8] = include_bytes!("logo/logo.pcm");
/// The part of the sound that goes with picture `n`.
pub fn sound(n: usize) -> &'static [u8] { let at = |n: usize| (n * 48000 * 1001 / 60000 * 4).min(SOUND.len()); &SOUND[at(n)..at(n + 1)] }
/// The DirectX 9 MPEG-2 pre-decoded frames: 206 PNG pictures at 640x480.
pub fn dx9_frame(n: usize) -> Option<&'static [u8]> {
    let d = VIDEO_DX9;
    if d.get(..8)? != b"JAKXLOG1" { return None; }
    let count = u32::from_le_bytes(d.get(8..12)?.try_into().ok()?) as usize;
    if n >= count { return None; }
    let mut at = 12 + 8;
    for i in 0..=n {
        let size = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize;
        at += 4;
        let frame = d.get(at..at + size)?;
        at += size;
        if i == n { return Some(frame); }
    }
    None
}
/// Decode one of the pre-decoded MPEG-2 frames for Direct3D 9.
pub fn dx9_frame_rgba(n: usize) -> Option<(Vec<u32>, u32, u32)> {
    let d = dx9_frame(n)?;
    let p = crate::installer::pictures::png(d)?;
    let dots = p.dots.iter().map(|q| u32::from_be_bytes([q[3], q[0], q[1], q[2]])).collect();
    Some((dots, p.w as u32, p.h as u32))
}
/// Shows the pre-decoded MPEG-2 logo with Direct3D 9, for Windows 32-bit builds.
#[cfg(all(windows, target_arch = "x86"))]
pub fn play_dx9(nine: &mut crate::video::nine::Nine, window: &Option<Rc<RefCell<Window>>>, own: &Settings, controls: &Arc<Controls>) -> bool {
    let shape = controls.shape(); controls.set_shape(4.0 / 3.0); let r = guard(|| {
        let tape = (window.is_some() && !env_on("PS2RT_SILENT")).then(|| Tape::new(own.volume / 100.0)); let (mut input, mut pace, mut held) = (Input::new(), Pace::new(), true);
        for n in 0..206usize {
            if let Some(w) = window {
                pace.wait(n as u64 * CYCLES_PER_PICTURE); controls.paced.store(true, Relaxed); let mut w = w.borrow_mut(); w.poll(); if w.closed { return false; } input.update();
                let now = std::mem::take(&mut w.keys).iter().any(|k| k.1) || (0..2).any(|i| input.physical(i).buttons != 0); if now && !held && n > 15 { return true; } held = now;
            }
            if let Some(t) = &tape { t.add(sound(n)); } if !nine.logo_frame(n) { eprintln!("[logo] MPEG-2 frame {n} could not be shown"); return true; }
        } true
    }); controls.set_shape(shape); controls.paced.store(false, Relaxed); r.unwrap_or_else(|e| { eprintln!("[logo] not shown to its end: {e}"); true })
}
/// Shows it. False when the player has closed the window meanwhile.
pub fn play(vk: &Arc<Vk>, window: &Option<Rc<RefCell<Window>>>, own: &Settings, controls: &Arc<Controls>) -> bool {
    let shape = controls.shape(); controls.set_shape(4.0 / 3.0); let r = guard(|| {
        let mut r = Renderer::new(vk.clone(), controls.clone(), window.is_some()); let Some(count) = r.open(VIDEO, Kind::H265) else { eprintln!("[logo] this graphics card does not decode it: straight to the game"); return true };
        let tape = (window.is_some() && !env_on("PS2RT_SILENT")).then(|| Tape::new(own.volume / 100.0)); let (mut input, mut pace, mut held) = (Input::new(), Pace::new(), true);
        for n in 0..count {
            if let Some(w) = window {
                pace.wait(n as u64 * CYCLES_PER_PICTURE); controls.paced.store(true, Relaxed); let mut w = w.borrow_mut(); w.poll(); if w.closed { return false; } input.update();
                let now = std::mem::take(&mut w.keys).iter().any(|k| k.1) || (0..2).any(|i| input.physical(i).buttons != 0); if now && !held && n > 15 { return true; } held = now; // any button goes straight to the game
            }
            if let Some(t) = &tape { t.add(sound(n)); } r.present(n);
        } if env_on("PS2RT_TRACE_PACE") { r.report(); } true
    }); controls.set_shape(shape); controls.paced.store(false, Relaxed); r.unwrap_or_else(|e| { eprintln!("[logo] not shown to its end: {e}"); true })
}
