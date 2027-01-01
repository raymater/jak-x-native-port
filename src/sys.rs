//! What the system offers beyond the standard library: the same names on Linux, Windows and macOS (src/os), and what is common to them.
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::*, fence};
#[cfg_attr(target_os = "linux", path = "os/linux.rs")]
#[cfg_attr(windows, path = "os/windows.rs")]
#[cfg_attr(target_os = "macos", path = "os/mac.rs")]
mod os;
#[cfg(all(target_arch = "x86_64", not(target_os = "macos")))]
#[path = "os/old.rs"]
mod old;
pub use os::*;
/// Names the calling thread and gives it the console's float rules: tiny numbers are zero.
pub fn enter_thread(name: &str) { name_thread(name); flush_tiny(); }
pub fn flush_tiny() {
    unsafe { let mut csr = 0u32; std::arch::asm!("stmxcsr [{}]", in(reg) &mut csr, options(nostack)); csr |= 0x8040; std::arch::asm!("ldmxcsr [{}]", in(reg) &csr, options(nostack, readonly)); }
}
/// While it lives, this thread rounds floats towards zero.
pub struct Truncate(u32);
impl Truncate { pub fn new() -> Truncate { unsafe { let mut old = 0u32; std::arch::asm!("stmxcsr [{}]", in(reg) &mut old, options(nostack)); let csr = old | 0x6000; std::arch::asm!("ldmxcsr [{}]", in(reg) &csr, options(nostack, readonly)); Truncate(old) } } }
impl Drop for Truncate { fn drop(&mut self) { unsafe { std::arch::asm!("ldmxcsr [{}]", in(reg) &self.0, options(nostack, readonly)); } } }
/// A position that one thread moves and another waits for.
#[repr(align(64))]
#[derive(Default)]
pub struct Mark { at: AtomicU64, waiting: AtomicU32 }
impl Mark {
    #[inline] pub fn get(&self) -> u64 { self.at.load(Acquire) }
    pub fn set(&self, v: u64) {
        self.at.store(v, Release); fence(SeqCst);
        if self.waiting.load(Relaxed) != 0 { self.waiting.store(0, Relaxed); wake(self.at.as_ptr().cast()); }
    }
    /// Returns once the position is no longer `old`. Most waits are very short: a brief spin comes first.
    pub fn wait(&self, old: u64) {
        for _ in 0..4000 { if self.get() != old { return; } std::hint::spin_loop(); }
        while self.get() == old {
            self.waiting.store(1, SeqCst); fence(SeqCst); if self.get() != old { return; }
            wait_while(self.at.as_ptr().cast(), old as u32); // on the low half
        }
    }
}
/// A table of functions of a system library, found when the program runs: the game still starts where one is missing.
/// (Windows has its own way of calling them, on 32 bits.)
#[cfg(not(target_os = "macos"))]
#[macro_export]
macro_rules! library { ($($t:tt)*) => { $crate::library_of! { "system" $($t)* } }; }
#[cfg(target_os = "macos")]
#[macro_export]
macro_rules! library { ($($t:tt)*) => { $crate::library_of! { "C" $($t)* } }; }
#[macro_export]
macro_rules! library_of {
    ($abi:literal $name:ident [$($file:literal),+] { $(fn $f:ident($($t:ty),* $(,)?) $(-> $r:ty)?;)* }) => {
        #[allow(non_snake_case, private_interfaces)]
        pub struct $name { $(pub $f: unsafe extern $abi fn($($t),*) $(-> $r)?),* }
        impl $name { #[allow(dead_code)] pub fn open() -> Option<$name> { Self::of($crate::sys::open_library(&[$($file),+])?) } pub fn of(lib: *mut std::ffi::c_void) -> Option<$name> { Some($name { $($f: unsafe { std::mem::transmute::<*mut std::ffi::c_void, unsafe extern $abi fn($($t),*) $(-> $r)?>($crate::sys::library_symbol(lib, stringify!($f))?) }),* }) } }
    };
}
/// A folder told by a variable of the environment, if it is not empty.
fn told(n: &str) -> Option<std::path::PathBuf> { std::env::var_os(n).filter(|v| !v.is_empty()).map(std::path::PathBuf::from) }
/// The player's own folders; `data`: the saves and the films; `config`: the settings; `cache`: passing files.
pub fn home() -> std::path::PathBuf { told(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or(".".into()) }
static ENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Has the system asked the program to stop?
pub fn ending() -> bool { ENDING.load(Relaxed) }
/// The version of the system's core, said in the player's language.
pub fn kernel_words(v: &str) -> String { if cfg!(target_os = "linux") { crate::installer::words::KERNEL.with(&[v]) } else { v.into() } }
/// What the graphics processor must know, as the player may read it: the texts say it of Vulkan.
pub fn graphics_words(t: &str) -> String { if cfg!(target_os = "macos") { t.replace("Vulkan 1.3", "Metal 3") } else { t.into() } }
/// Can the program run here at all? Else says why to the player: Rosetta, by which an Apple processor runs it, knows the instructions it needs from macOS 15 on.
pub fn may_start() -> bool { #[cfg(target_os = "macos")] if !os::able() { os::alert(crate::installer::words::NEEDS_MACOS.now()); return false; }
    #[cfg(target_arch = "x86")] if crate::core::simd::__cpuid(1).ecx & 1 == 0 { #[cfg(windows)] alert("This computer is too old for Jak X: its processor lacks SSE3.\n\nCet ordinateur est trop ancien pour Jak X : son processeur n’a pas SSE3."); return false; } true }
/// The state of a disc drive.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tray { Empty, Open, Busy, Disc }
/// The processor's own name for itself.
pub fn processor() -> String { #[cfg(target_os = "macos")] return os::chip(); #[cfg(not(target_os = "macos"))] says() }
#[cfg(not(target_os = "macos"))]
fn says() -> String { use crate::core::simd::__cpuid; if __cpuid(0x8000_0000).eax < 0x8000_0004 { return String::new(); } let b: Vec<u8> = (2..5).flat_map(|i| { let r = __cpuid(0x8000_0000 + i); [r.eax, r.ebx, r.ecx, r.edx] }).flat_map(u32::to_le_bytes).take_while(|c| *c != 0).collect(); String::from_utf8_lossy(&b).trim().into() }
/// A file that stands beside the program, or beside the application that holds it (macOS).
pub fn beside(name: &str) -> Option<std::path::PathBuf> { let me = std::env::current_exe().ok()?.canonicalize().ok()?; let up = if cfg!(target_os = "macos") { 4 } else { 1 }; me.ancestors().skip(1).take(up).map(|d| d.join(name)).find(|p| p.is_file()) }

/// `give_back`, apart from the game's threads: what the card's programs took while they were made is of no more use to the game. Then now and again.
pub fn keep_tidy() { let _ = std::thread::Builder::new().name("memory".into()).spawn(|| for n in 0.. { std::thread::sleep(std::time::Duration::from_secs(12 << n.min(4))); let from = now(); give_back(); if crate::core::stop::env_on("PS2RT_TRACE_LOAD") { eprintln!("[memory] freed memory given back in {:.1} ms at {:.2}", (now() - from) as f64 / 1e6, now() as f64 / 1e9 % 10000.0); } }); }
