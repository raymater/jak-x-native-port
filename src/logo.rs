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
/// 48 kHz, sixteen bits, two channels.
pub const SOUND: &[u8] = include_bytes!("logo/logo.pcm");
/// The part of the sound that goes with picture `n`.
pub fn sound(n: usize) -> &'static [u8] { let at = |n: usize| (n * 48000 * 1001 / 60000 * 4).min(SOUND.len()); &SOUND[at(n)..at(n + 1)] }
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
