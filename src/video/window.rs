//! The game's window: what is common to the systems. Each has its own way to make one (src/os).
use std::ffi::c_void;
pub use crate::sys::window::{Window, size};
/// Where Vulkan draws. Linux: the connection to the X server and the window's number; Windows: the program and the window; macOS: the layer.
pub type Place = (*mut c_void, usize);
/// What a window with a pointer needs besides (the installer's): where it is, what was clicked and typed, and whether the picture must be put there again. away: another window has the keyboard.
#[derive(Default)]
pub struct Desk { pub at: [f32; 2], pub clicks: u32, pub wheel: i32, pub text: String, pub again: Vec<u32>, pub stale: bool, pub size: [u32; 2], pub away: bool }
/// Keys are told by Linux's numbers everywhere: the place of the key, whatever the layout.
pub const ENTER: u8 = 28;
pub const LEFT_ALT: u8 = 56;
pub const F11: u8 = 87;
/// The name of the shortcut: the desktop shows its picture for this window.
pub const ID: &str = "jakx";
/// A window larger than the screen keeps its shape and leaves room for the desktop.
pub fn fit(screen: [u32; 2], w: u32, h: u32) -> (u32, u32) { let k = (screen[0] as f32 * 0.92 / w as f32).min(screen[1] as f32 * 0.88 / h as f32); if k >= 0.92 { (w, h) } else { ((w as f32 * k) as u32, (h as f32 * k) as u32) } }
