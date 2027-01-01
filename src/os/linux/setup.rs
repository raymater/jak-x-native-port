//! What an installation is made of on Linux: the program, the two scripts, the entry of the desktop's menu.
use crate::game::icon;
use crate::installer::{in_container, words};
use crate::sys::{home, told};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
const MANIFEST: &str = include_str!("../../../config/nvidia_icd.debian.json");
pub const PROGRAM: &str = "ps2rt";
/// What the player starts by hand when there is no shortcut.
pub const PLAY: &str = "jouer.sh";
const REMOVE: &str = "desinstaller.sh";
/// What stands beside the program: name, contents, is it to be run?
pub fn files() -> Vec<(&'static str, Vec<u8>, bool)> { vec![("config/nvidia_icd.debian.json", MANIFEST.into(), false), (PLAY, include_bytes!("../../installer/play.sh").to_vec(), true), (REMOVE, include_bytes!("../../installer/remove.sh").to_vec(), true)] }
fn share() -> PathBuf { told("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")) }
fn entry() -> PathBuf { share().join("applications/jakx.desktop") }
pub fn proposed() -> PathBuf { home().join("Jeux/Jak X") }
/// The folder the shortcut of the menu starts the game from.
pub fn shortcut() -> Option<PathBuf> { let t = fs::read_to_string(entry()).ok()?; let l = t.lines().find_map(|l| l.strip_prefix("Exec=\""))?; let end = l.find(".sh\"")? + 3; Path::new(&l[..end].replace("%%", "%").replace('\\', "")).parent().map(PathBuf::from) }
/// `picture`: the shortcut's, as large as asked.
pub fn make_shortcut(folder: &Path, picture: &dyn Fn(usize) -> Option<Vec<u8>>) -> Result<(), String> {
    let icons = share().join("icons/hicolor"); let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for s in icon::SIZES { let f = icons.join(format!("{s}x{s}/apps/jakx.png")); let Some(p) = picture(s) else { return Err(words::NO_ICON.now().into()) }; fs::create_dir_all(f.parent().unwrap()).and_then(|_| fs::write(&f, icon::png(&p, s))).map_err(|e| at(&f, e))?; }
    let quote = |n: &str| { let mut t = String::from("\""); for c in folder.join(n).to_string_lossy().chars() { match c { '\\' => t += r"\\\\", '"' | '`' | '$' => { t += r"\\"; t.push(c); } '%' => t += "%%", _ => t.push(c) } } t + "\"" }; let e = entry();
    let t = format!("[Desktop Entry]\nType=Application\nName=Jak X\nComment=Jak X: Combat Racing\nExec={}\nIcon={}\nTerminal=false\nCategories=Game;\nStartupWMClass=jakx\nActions=Remove;\n\n[Desktop Action Remove]\nName={}\nExec={}\n", quote(PLAY), icons.join("256x256/apps/jakx.png").display(), words::REMOVE_NAME.now(), quote(REMOVE));
    fs::create_dir_all(e.parent().unwrap()).and_then(|_| fs::write(&e, t)).map_err(|x| at(&e, x))?; refresh(); Ok(())
}
pub fn drop_shortcut() { let _ = fs::remove_file(entry()); for s in icon::SIZES { let _ = fs::remove_file(share().join(format!("icons/hicolor/{s}x{s}/apps/jakx.png"))); } refresh(); }
fn refresh() { let _ = crate::installer::host("sh").args(["-c", "command -v kbuildsycoca6 && kbuildsycoca6; command -v update-desktop-database && update-desktop-database \"$1\"", "sh"]).arg(share().join("applications")).stdout(Stdio::null()).status(); }
/// Starts the game, which goes on without the installer.
pub fn could_have_more() -> bool { false }
pub fn play(folder: &Path) { let mut c = Command::new(folder.join(PLAY)); if told("VK_ICD_FILENAMES").is_some_and(|f| f == manifest()) { c.env_remove("VK_ICD_FILENAMES"); } let _ = super::apart(&mut c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); }
/// The driver's description used inside a container, for as long as the installer runs.
fn manifest() -> PathBuf { std::env::temp_dir().join(format!("jakx-{}.json", std::process::id())) }
/// Before the installer looks for the graphics card.
pub fn begin() { let own = Path::new("/usr/lib/x86_64-linux-gnu/libGLX_nvidia.so.0").exists() && !Path::new("/usr/lib64/libGLX_nvidia.so.0").exists() && told("VK_ICD_FILENAMES").is_none() && fs::write(manifest(), MANIFEST).is_ok(); unsafe { std::env::remove_var("VK_INSTANCE_LAYERS"); if own { std::env::set_var("VK_ICD_FILENAMES", manifest()); } } }
pub fn end() { let _ = fs::remove_file(manifest()); }
pub fn terminal() {}
/// To remove the game the program must not be in the way of its own removal: here it never is.
pub fn step_aside(_: &Path) -> bool { false }
fn read(p: &str) -> String { fs::read_to_string(p).unwrap_or_default() }
fn after<'a>(t: &'a str, name: &str, sign: char) -> Option<&'a str> { t.lines().find_map(|l| { let (n, v) = l.split_once(sign)?; (n.trim() == name).then(|| v.trim().trim_matches('"')) }) }
/// The system's name, the version of its core, the memory in gigabytes.
pub fn facts() -> (String, String, f32) {
    let os = if in_container() { crate::installer::host("cat").arg("/etc/os-release").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default() } else { read("/etc/os-release") };
    (after(&os, "PRETTY_NAME", '=').unwrap_or("Linux").into(), read("/proc/sys/kernel/osrelease").trim().into(), after(&read("/proc/meminfo"), "MemTotal", ':').and_then(|v| v.split(' ').next()?.parse::<f32>().ok()).unwrap_or(0.0) / 1048576.0)
}
/// The version of NVIDIA's driver, from what its kernel module says.
pub fn driver(_card: &str) -> Option<[u32; 3]> { driver_from(&read("/proc/driver/nvidia/version")) }
fn driver_from(t: &str) -> Option<[u32; 3]> {
    let w = t.lines().find(|l| l.starts_with("NVRM"))?.split_whitespace().find(|w| w.contains('.') && w.split('.').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit())))?; let mut v = [0; 3]; for (v, p) in v.iter_mut().zip(w.split('.')) { *v = p.parse().ok()?; } Some(v)
}
