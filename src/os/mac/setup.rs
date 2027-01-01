//! What an installation is made of on macOS: two applications, one that plays and one that removes, beside the copy of the disc.
use crate::installer::{VERSION, words};
use crate::sys::{data, home};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
pub const PROGRAM: &str = "Jak X.app/Contents/MacOS/ps2rt";
/// What the player starts by hand when there is no shortcut.
pub const PLAY: &str = "Jak X.app";
const REMOVE: &str = "Jak X Uninstall.app";
const ICON: &str = "Contents/Resources/jakx.icns";
/// What the system wants to know of an application. `game`: its Game Mode (macOS 14 and later, Apple processors) gives it the processors first and the gamepads and headphones a quicker radio, whenever it fills the screen.
pub fn plist(id: &str, name: &str, program: &str, game: bool) -> String {
    let mut t = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n"); let mut say = |k: &str, v: &str| { t += &format!("\t<key>{k}</key>\n\t{v}\n"); }; let s = |v: &str| format!("<string>{v}</string>");
    for (k, v) in [("CFBundlePackageType", "APPL"), ("CFBundleInfoDictionaryVersion", "6.0"), ("CFBundleIdentifier", id), ("CFBundleName", name), ("CFBundleDisplayName", name), ("CFBundleExecutable", program), ("CFBundleIconFile", "jakx"), ("CFBundleShortVersionString", VERSION), ("CFBundleVersion", VERSION), ("LSMinimumSystemVersion", "13.0"), ("NSRemovableVolumesUsageDescription", "Jak X is installed from your own game disc.")] { say(k, &s(v)); }
    say("NSHighResolutionCapable", "<true/>"); if game { say("LSApplicationCategoryType", &s("public.app-category.racing-games")); for k in ["LSSupportsGameMode", "GCSupportsGameMode"] { say(k, "<true/>"); } } t + "</dict>\n</plist>\n"
}
/// What stands beside the program: name, contents, is it to be run?
pub fn files() -> Vec<(&'static str, Vec<u8>, bool)> {
    let remove = "#!/bin/sh\nhere=$(cd \"$(dirname \"$0\")/../../..\" && pwd) || exit 1\ncd /\nexec \"$here/Jak X.app/Contents/MacOS/ps2rt\" desinstaller \"$here\"\n";
    vec![("Jak X.app/Contents/Info.plist", plist("org.jakx.port", "Jak X", "ps2rt", true).into(), false), ("Jak X.app/Contents/PkgInfo", b"APPL????".to_vec(), false), ("Jak X Uninstall.app/Contents/Info.plist", plist("org.jakx.port.uninstall", "Jak X Uninstall", "uninstall", false).into(), false), ("Jak X Uninstall.app/Contents/MacOS/uninstall", remove.into(), true)]
}
fn mark() -> PathBuf { data().join("installed") }
pub fn proposed() -> PathBuf { home().join("Applications/Jak X") }
/// The folder where the game was last installed.
pub fn shortcut() -> Option<PathBuf> { let t = fs::read_to_string(mark()).ok()?; let p = PathBuf::from(t.trim()); p.is_absolute().then_some(p) }
/// A picture file as macOS wants it for its icons: each size as a PNG.
fn icon_file(picture: &dyn Fn(usize) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let mut o = vec![]; for (n, s) in [(b"icp4", 16), (b"ic11", 32), (b"icp5", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512)] { let p = crate::game::icon::png(&picture(s)?, s); o.extend(n); o.extend((p.len() as u32 + 8).to_be_bytes()); o.extend(p); }
    let mut f = b"icns".to_vec(); f.extend((o.len() as u32 + 8).to_be_bytes()); f.extend(o); Some(f)
}
pub fn make_shortcut(folder: &Path, picture: &dyn Fn(usize) -> Option<Vec<u8>>) -> Result<(), String> {
    let i = icon_file(picture).ok_or(words::NO_ICON.now())?; let put = |to: PathBuf, d: &[u8]| fs::create_dir_all(to.parent().unwrap()).and_then(|_| fs::write(&to, d)).map_err(|e| format!("{}: {e}", to.display())); for a in [PLAY, REMOVE] { put(folder.join(a).join(ICON), &i)?; let _ = Command::new("/usr/bin/touch").arg(folder.join(a)).status(); } put(mark(), folder.to_string_lossy().as_bytes())
}
pub fn drop_shortcut() { if let Some(f) = shortcut() { for a in [PLAY, REMOVE] { let _ = fs::remove_file(f.join(a).join(ICON)); let _ = fs::remove_dir(f.join(a).join("Contents/Resources")); } let _ = fs::remove_file(f.join(".DS_Store")); } let _ = fs::remove_file(mark()); } // the last: the system's own note of how the folder was looked at
/// Starts the game, which goes on without the installer.
pub fn could_have_more() -> bool { false }
pub fn play(folder: &Path) { let _ = Command::new("/usr/bin/open").arg("-n").arg(folder.join(PLAY)).stdin(Stdio::null()).status(); }
pub fn begin() {}
pub fn end() {}
pub fn terminal() {}
/// To remove the game the program must not be in the way of its own removal: here it never is.
pub fn step_aside(_: &Path) -> bool { false }
/// The system's name, the version of its core, the memory in gigabytes.
pub fn facts() -> (String, String, f32) {
    let v = super::words_of(c"kern.osproductversion"); let name = match v.split('.').next() { Some("13") => " Ventura", Some("14") => " Sonoma", Some("15") => " Sequoia", Some("26") => " Tahoe", Some("27") => " Golden Gate", _ => "" };
    let m = super::told_by(c"hw.memsize").and_then(|b| Some(u64::from_ne_bytes(b.try_into().ok()?))).unwrap_or(0); (format!("macOS{name} {v}").trim().into(), format!("Darwin {}", super::words_of(c"kern.osrelease")), m as f32 / (1u64 << 30) as f32)
}
/// The drivers are part of the system here.
pub fn driver(_: &str) -> Option<[u32; 3]> { None }
