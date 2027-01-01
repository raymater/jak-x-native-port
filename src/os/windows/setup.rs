//! What an installation is made of on Windows: the program, the entry of the Start menu, the line in the list of installed programs.
use super::{Handle, com, wide};
use crate::installer::{VERSION, words};
use crate::sys::home;
#[cfg(not(target_arch = "x86"))] use crate::sys::told;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::null_mut;
pub const PROGRAM: &str = "Jak X.exe";
/// What the player starts by hand when there is no shortcut.
pub const PLAY: &str = PROGRAM;
const ICON: &str = "Jak X.ico";
#[link(name = "advapi32")]
unsafe extern "system" { fn RegGetValueW(k: Handle, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, to: *mut c_void, n: *mut u32) -> i32; fn RegSetKeyValueW(k: Handle, sub: *const u16, name: *const u16, kind: u32, v: *const c_void, n: u32) -> i32; fn RegDeleteTreeW(k: Handle, sub: *const u16) -> i32; }
#[link(name = "kernel32")]
unsafe extern "system" { fn GlobalMemoryStatusEx(m: *mut [u64; 8]) -> i32; fn AttachConsole(p: u32) -> i32; }
#[cfg(target_arch = "x86")] use crate::installer::parts::Lack;
#[cfg(target_arch = "x86")]
unsafe extern "system" { fn GetSystemDefaultUILanguage() -> u16; }
#[link(name = "ntdll")]
unsafe extern "system" { fn RtlGetVersion(v: *mut [u32; 71]) -> i32; }
const PLAYER: Handle = 0xffff_ffff_8000_0001u64 as Handle;
const COMPUTER: Handle = 0xffff_ffff_8000_0002u64 as Handle;
const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\JakX";
/// What the registry keeps as it is, without meaning.
pub fn bytes(sub: &str, name: &str) -> Option<Vec<u8>> { let mut b = vec![0u8; 4096]; let mut n = b.len() as u32; (unsafe { RegGetValueW(COMPUTER, wide(sub).as_ptr(), wide(name).as_ptr(), 0xffff, null_mut(), b.as_mut_ptr().cast(), &mut n) } == 0).then(|| { b.truncate(n as usize); b }) }
/// A text of the registry.
pub fn text(player: bool, sub: &str, name: &str) -> Option<String> { let mut b = [0u16; 1024]; let mut n = 2048; (unsafe { RegGetValueW(if player { PLAYER } else { COMPUTER }, wide(sub).as_ptr(), wide(name).as_ptr(), 2, null_mut(), b.as_mut_ptr().cast(), &mut n) } == 0).then(|| String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or(&[]))) }
fn keep(name: &str, v: &str) { let v = wide(v); unsafe { RegSetKeyValueW(PLAYER, wide(ENTRY).as_ptr(), wide(name).as_ptr(), 1, v.as_ptr().cast(), v.len() as u32 * 2); } }
fn keep_number(name: &str, v: u32) { unsafe { RegSetKeyValueW(PLAYER, wide(ENTRY).as_ptr(), wide(name).as_ptr(), 4, (&raw const v).cast(), 4); } }
/// What stands beside the program: nothing here.
pub fn files() -> Vec<(&'static str, Vec<u8>, bool)> { vec![] }
pub fn proposed() -> PathBuf { home().join("Games").join("Jak X") }
#[cfg(target_arch = "x86")] // elsewhere before Vista, and in the language of the system
fn link() -> Option<PathBuf> { Some(super::ancient::folder(2)?.join("Jak X.lnk")) }
#[cfg(not(target_arch = "x86"))]
fn link() -> Option<PathBuf> { Some(told("APPDATA")?.join(r"Microsoft\Windows\Start Menu\Programs\Jak X.lnk")) }
/// The folder the entry of the Start menu starts the game from.
pub fn shortcut() -> Option<PathBuf> { text(true, ENTRY, "InstallLocation").map(PathBuf::from) }
/// One size of an icon as it was before Vista: rows from the bottom, blue first, then a mask.
#[cfg(target_arch = "x86")]
fn plain_icon(p: &[u8], s: usize) -> Vec<u8> { let mut o = vec![]; for v in [40, s as u32, s as u32 * 2] { o.extend(v.to_le_bytes()); } o.extend([1, 0, 32, 0]); o.extend([0; 24]); for y in (0..s).rev() { for x in 0..s { let c = &p[(y * s + x) * 4..][..4]; o.extend([c[2], c[1], c[0], c[3]]); } } o.extend(vec![0; s.div_ceil(32) * 4 * s]); o }
/// A picture file as Windows wants it for its icons: each size as a PNG; the old ones only know the plain sort, up to 48 points.
fn icon_file(picture: &dyn Fn(usize) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let all: Vec<(usize, Vec<u8>)> = if crate::settings::OLD { &[16, 24, 32, 48][..] } else { &[16, 24, 32, 48, 64, 128, 256] }.iter().map(|&s| { let p = picture(s)?; #[cfg(target_arch = "x86")] return Some((s, plain_icon(&p, s))); #[cfg(not(target_arch = "x86"))] Some((s, crate::game::icon::png(&p, s))) }).collect::<Option<_>>()?; let mut o = vec![0, 0, 1, 0, all.len() as u8, 0]; let mut at = 6 + 16 * all.len();
    for (s, p) in &all { o.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]); o.extend((p.len() as u32).to_le_bytes()); o.extend((at as u32).to_le_bytes()); at += p.len(); } for (_, p) in &all { o.extend(p); } Some(o)
}
pub fn make_shortcut(folder: &Path, picture: &dyn Fn(usize) -> Option<Vec<u8>>) -> Result<(), String> {
    let icon = folder.join(ICON); fs::write(&icon, icon_file(picture).ok_or(words::NO_ICON.now())?).map_err(|e| format!("{}: {e}", icon.display()))?; let (program, to) = (folder.join(PROGRAM), link().ok_or("APPDATA")?);
    if !com::write_shortcut(&to, &program, "", &icon, "Jak X: Combat Racing") { return Err(to.display().to_string()); }
    for (n, v) in [("DisplayName", "Jak X: Combat Racing".to_string()), ("DisplayVersion", VERSION.into()), ("DisplayIcon", icon.display().to_string()), ("InstallLocation", folder.display().to_string()), ("UninstallString", format!("\"{}\" desinstaller", program.display()))] { keep(n, &v); } keep_number("NoModify", 1); keep_number("NoRepair", 1); Ok(())
}
pub fn drop_shortcut() { if let Some(f) = shortcut() { let _ = fs::remove_file(f.join(ICON)); } if let Some(l) = link() { let _ = fs::remove_file(l); } unsafe { RegDeleteTreeW(PLAYER, wide(ENTRY).as_ptr()); } }
/// Starts the game, which goes on without the installer.
pub fn play(folder: &Path) { let mut c = Command::new(folder.join(PROGRAM)); let _ = c.current_dir(folder).spawn(); }
/// Started from a terminal, the installer writes there.
pub fn begin() { terminal(); }
pub fn terminal() { unsafe { AttachConsole(!0); } }
const ASIDE: &str = "jakx-desinstaller-";
/// Windows does not let a program that runs be removed: the work is given to a copy of it, elsewhere. True: done by that one.
pub fn step_aside(folder: &Path) -> bool {
    let Ok(me) = std::env::current_exe() else { return false }; if me.parent().map(|p| p.canonicalize().ok()) != Some(folder.canonicalize().ok()) { return false; }
    let copy = std::env::temp_dir().join(format!("{ASIDE}{}.exe", std::process::id())); let rest: Vec<String> = std::env::args().skip(2).filter(|a| a.starts_with("--")).collect(); if fs::copy(&me, &copy).is_err() { return false; }
    let r = Command::new(&copy).current_dir(std::env::temp_dir()).arg("desinstaller").arg(folder).args(&rest).spawn(); match r { Ok(mut p) => { if !rest.is_empty() { std::process::exit(p.wait().ok().and_then(|s| s.code()).unwrap_or(1)); } true } Err(_) => false }
}
/// The copy made above goes away a moment after its end.
pub fn end() { if let Ok(me) = std::env::current_exe() && me.file_name().is_some_and(|n| n.to_string_lossy().starts_with(ASIDE)) { let _ = { use std::os::windows::process::CommandExt; super::quiet(Command::new("cmd").raw_arg(format!("/d /s /c \"ping -n 3 127.0.0.1 >nul & del \"{}\"\"", me.display()))).spawn() }; } }
/// The system's name, the version of its core, the memory in gigabytes.
pub fn facts() -> (String, String, f32) {
    let mut v = [0u32; 71]; v[0] = 284; unsafe { RtlGetVersion(&mut v); } let at = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"; let name = text(false, at, "ProductName").unwrap_or("Windows".into()); let name = if v[3] >= 22000 { name.replace("Windows 10", "Windows 11") } else { name }; let turn = text(false, at, "DisplayVersion").unwrap_or_default(); // Windows 11 still calls itself 10 there
    let mut m = [0u64; 8]; m[0] = 64; unsafe { GlobalMemoryStatusEx(&mut m); } (format!("{name} {turn}").trim().into(), format!("NT {}.{}.{}", v[1], v[2], v[3]), m[1] as f32 / (1u64 << 30) as f32)
}
/// The version of the driver as its maker writes it: NVIDIA's is the last five digits of the one Windows gives it, Intel's the last two numbers.
pub fn driver(card: &str) -> Option<[u32; 3]> {
    let at = |i: u32| format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}");
    let v = (0..32).find(|i| text(false, &at(*i), "DriverDesc").is_some_and(|d| { let d = d.trim_start_matches("NVIDIA "); !d.is_empty() && card.ends_with(d) })).and_then(|i| text(false, &at(i), "DriverVersion"))?; if card.contains("Intel") { numbers(&v) } else { version(&v) }
}
/// What must be installed before the game can be: Windows 2000 needs its last service pack, and everything before Vista DirectX 9.0c.
#[cfg(target_arch = "x86")]
pub fn lack() -> Option<Lack> {
    let mut v = [0u32; 71]; v[0] = 284; unsafe { RtlGetVersion(&mut v); } if (v[1], v[2]) == (5, 0) && v[69] & 0xffff < 4 { return Some(Lack::Pack(match unsafe { GetSystemDefaultUILanguage() } { l if l & 0x3ff == 0x0c => "FR", l if l & 0x3ff == 7 => "DE", l if l & 0x3ff == 10 => "ES", l if l & 0x3ff == 16 => "IT", l if l & 0x3ff == 25 => "RU", 0x416 => "BR", l if l & 0x3ff == 22 => "PT", _ => "EN" })); }
    let known = v[1] >= 6 || text(false, r"SOFTWARE\Microsoft\DirectX", "Version").is_some_and(|t| t.as_str() >= "4.09.00.0904"); (!known || crate::video::nine::look().is_none()).then_some(Lack::DirectX)
}
#[cfg(target_arch = "x86")]
pub fn windows_2000() -> bool { let mut v = [0u32; 71]; v[0] = 284; unsafe { RtlGetVersion(&mut v); } v[1] == 5 && v[2] == 0 }
/// Could this computer have the other installer's version of the game? Windows 10 or later in 64 bits (the variable is set for a 32-bit program there only), and a processor that has what it needs.
#[cfg(target_arch = "x86")]
pub fn could_have_more() -> bool { let mut v = [0u32; 71]; v[0] = 284; unsafe { RtlGetVersion(&mut v); } v[1] >= 10 && std::env::var_os("PROCESSOR_ARCHITEW6432").is_some() && std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") && std::arch::is_x86_feature_detected!("bmi2") }
#[cfg(target_arch = "x86_64")]
pub fn could_have_more() -> bool { false }
fn numbers(t: &str) -> Option<[u32; 3]> { let mut n = t.rsplit('.').map(|n| n.parse().ok()); let (b, a) = (n.next()??, n.next()??); Some([a, b, 0]) }
fn version(t: &str) -> Option<[u32; 3]> { let d: String = t.chars().filter(char::is_ascii_digit).collect(); let d = d.get(d.len().checked_sub(5)?..)?; Some([d[..3].parse().ok()?, d[3..].parse().ok()?, 0]) }
