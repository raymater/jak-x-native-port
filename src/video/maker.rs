//! Pictures in between made outside of this program: by NVIDIA's driver (Smooth Motion) or by the free layer that brings AMD's
//! Fluid Motion Frames to Linux. Both are Vulkan layers installed on the computer, which wait for a word in the environment. They only see the finished picture,
//! where `between` knows how everything moves: they are a choice, not the rule.
use super::vk::Vk;
use crate::core::stop::env;
/// Name in the settings file, name for the player, what the layer's own name contains.
pub const MAKERS: [(&str, &str, &str); 2] = [("smooth-motion", "Smooth Motion", "nv_present"), ("afmf", "AMD Fluid Motion Frames", "afmf")];
/// Where the layers of this computer describe themselves.
fn descriptions() -> Vec<String> {
    if !cfg!(target_os = "linux") { return vec![]; } // elsewhere the maker's own program switches it on
    let home = env("HOME").unwrap_or_default(); let own = env("XDG_DATA_HOME").filter(|d| !d.is_empty()).unwrap_or(home + "/.local/share"); let all = env("XDG_DATA_DIRS").filter(|d| !d.is_empty()).unwrap_or("/usr/local/share:/usr/share".into());
    let mut dirs = vec![own, "/etc".into()]; dirs.extend(all.split(':').map(String::from)); dirs.push("/usr/share".into()); dirs.iter().filter_map(|d| std::fs::read_dir(format!("{d}/vulkan/implicit_layer.d")).ok()).flat_map(|l| l.flatten()).filter_map(|f| std::fs::read_to_string(f.path()).ok()).collect()
}
/// The word that wakes a layer up: its name in the environment, and its value.
fn word(text: &str, layer: &str) -> Option<(String, String)> {
    let quoted = |s: &str| -> Vec<String> { s.split('"').skip(1).step_by(2).map(String::from).collect() };
    text.split("\"name\"").skip(1).find_map(|l| { quoted(l).first()?.to_lowercase().contains(layer).then_some(())?; let w = quoted(l.split_once("\"enable_environment\"")?.1.split_once('}')?.0); Some((w.first()?.clone(), w.get(1)?.clone())) })
}
/// Is it installed? (which: a place in `MAKERS`)
fn installed(which: usize) -> Option<(String, String)> { descriptions().iter().find_map(|t| word(t, MAKERS[which].2)) }
/// Before Vulkan starts: wakes up the one chosen.
pub fn wake(which: usize) { if let Some((n, v)) = installed(which) { eprintln!("[pictures] {} asked for", MAKERS[which].1); unsafe { std::env::set_var(n, v); } } }
/// Smooth Motion takes a GeForce RTX 40 or newer.
fn recent(name: &str) -> bool { name.contains("Ada") || name.contains("Blackwell") || (name.contains("GeForce") && name.split_once("RTX ").is_some_and(|(_, n)| n.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().is_ok_and(|n| n >= 4000))) }
/// Which one this computer can use, if any.
pub fn offered(vk: &Vk) -> Option<usize> { let which = match vk.props.vendorID { 0x10de if recent(&vk.name()) => 0, 0x1002 => 1, _ => return None }; installed(which).map(|_| which) }
