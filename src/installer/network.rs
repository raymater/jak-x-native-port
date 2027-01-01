//! The library that rebuilds pictures, NVIDIA's DLSS or Intel's XeSS: which one suits the driver, fetched from its maker's own public folder, checked, then tried by the driver itself.
use super::{STOPPED, machine, words};
use crate::core::stop::env;
use crate::video::rebuild::Maker;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
pub fn licence(m: Maker) -> &'static str { if m == Maker::Intel { "https://github.com/intel/xess/blob/main/LICENSE.txt" } else { "https://github.com/NVIDIA/DLSS/blob/main/LICENSE.txt" } }
/// A driver, and whose.
pub type Driver = (Maker, [u32; 3]);
/// `sum`: its fingerprint in its maker's repository (git's: the SHA-1 of a short header, then of the file). `driver`: the oldest that takes it.
#[derive(Debug, PartialEq)]
pub struct Library { maker: Maker, pub version: &'static str, pub size: u64, sum: &'static str, driver: [u32; 3] }
const fn of(maker: Maker, version: &'static str, size: u64, sum: &'static str, driver: [u32; 3]) -> Library { Library { maker, version, size, sum, driver } }
/// The newest first. NVIDIA's guide (9.7): Linux drivers from 510.60.02 on take every library from 2.4 on, older ones none of those; the 310 family asks
/// for 535.101. Version 310.6.0 is left out: developers found that it lacks the signature drivers want.
#[cfg(not(windows))]
const LIBRARIES: [Library; 3] = [
    of(Maker::Nvidia, "310.9.16", 59481944, "c0d8c62499ba768b125243a975dd8bc861d46dee", [535, 101, 0]),
    of(Maker::Nvidia, "310.5.3", 55310200, "08d7063b7db5e0d5ff4e1e5900816527a2db65ec", [535, 101, 0]),
    of(Maker::Nvidia, "3.7.20", 43768312, "3ebcc40a78b2fde07249e2a234fa05e8e43bb776", [510, 60, 2]),
];
#[cfg(windows)]
const LIBRARIES: [Library; 4] = [
    of(Maker::Nvidia, "310.9.16", 58956912, "23c4672e4a31ef303e8f98ff4f0d146bd1718ccf", [535, 0, 0]),
    of(Maker::Nvidia, "310.5.3", 54779504, "6004172e07e13663e8be56b44ec51a47ee77450c", [535, 0, 0]),
    of(Maker::Nvidia, "3.7.20", 51281960, "59c36c2d33d2268053a8bf498813025c91646bc1", [512, 15, 0]),
    of(Maker::Intel, "3.0.2", 77795704, "548837c12b215d189884d54db0a480cd3bf2bfd1", [0; 3]),
];
pub fn suitable((maker, driver): Driver) -> impl Iterator<Item = &'static Library> { LIBRARIES.iter().filter(move |l| l.maker == maker && driver >= l.driver) }
impl Library {
    pub fn file(&self) -> String { if cfg!(windows) { self.maker.library().1.into() } else { format!("libnvidia-ngx-dlss.so.{}", self.version) } }
    fn address(&self) -> String {
        let place = env("PS2RT_DLSS_PLACE"); let (home, folder) = match self.maker { Maker::Intel => ("https://raw.githubusercontent.com/intel/xess", "bin"), _ => ("https://raw.githubusercontent.com/NVIDIA/DLSS", if cfg!(windows) { "lib/Windows_x86_64/rel" } else { "lib/Linux_x86_64/rel" }) };
        format!("{}/v{}/{folder}/{}", place.as_deref().unwrap_or(home), self.version, self.file())
    }
}
/// SHA-1, only to recognise a file.
struct Sha { h: [u32; 5], part: Vec<u8>, size: u64 }
impl Sha {
    fn new() -> Sha { Sha { h: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0], part: vec![], size: 0 } }
    fn block(h: &mut [u32; 5], b: &[u8]) {
        let mut w = [0u32; 80]; for i in 0..16 { w[i] = u32::from_be_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()); } for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1); } let [mut a, mut b, mut c, mut d, mut e] = *h;
        for (i, w) in w.iter().enumerate() { let (f, k) = match i / 20 { 0 => (b & c | !b & d, 0x5a827999), 1 => (b ^ c ^ d, 0x6ed9eba1), 2 => (b & c | b & d | c & d, 0x8f1bbcdc), _ => (b ^ c ^ d, 0xca62c1d6u32) }; let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w); (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t); }
        for (h, v) in h.iter_mut().zip([a, b, c, d, e]) { *h = h.wrapping_add(v); }
    }
    fn add(&mut self, b: &[u8]) { self.size += b.len() as u64; self.part.extend_from_slice(b); let n = self.part.len() / 64 * 64; for b in self.part[..n].chunks(64) { Self::block(&mut self.h, b); } self.part.drain(..n); }
    fn end(mut self) -> String { let bits = self.size * 8; self.part.push(0x80); while self.part.len() % 64 != 56 { self.part.push(0); } self.part.extend(bits.to_be_bytes()); for b in self.part.chunks(64) { Self::block(&mut self.h, b); } self.h.iter().map(|v| format!("{v:08x}")).collect() }
}
fn genuine(p: &Path, size: u64, sum: &str) -> bool {
    let Ok(mut f) = std::fs::File::open(p) else { return false }; if f.metadata().map_or(0, |m| m.len()) != size { return false; } let mut s = Sha::new(); s.add(format!("blob {size}\0").as_bytes()); let mut b = vec![0; 1 << 20]; loop { match f.read(&mut b) { Ok(0) => return s.end() == sum, Ok(n) => s.add(&b[..n]), Err(_) => return false } }
}
fn start(from: &str, to: &Path) -> Result<Child, String> {
    let quiet = |c: &mut Command| crate::sys::quiet(c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn(); let mut c = Command::new("curl"); c.args(["-fsSL", "--retry", "3", "--connect-timeout", "15", "--speed-time", "30", "--speed-limit", "1000", "-C", "-", "-o"]).arg(to); if from.starts_with("https:") { c.args(["--proto", "=https"]); }
    quiet(c.arg(from)).or_else(|_| quiet(Command::new("wget").args(["-q", "-c", "--timeout=30", "--tries=3", "-O"]).arg(to).arg(from))).map_err(|_| words::NO_CURL.now().into())
}
/// `size`: what to expect, to say how far it is. Cut short, it goes on from there, as long as it gets further.
pub fn fetch(from: &str, to: &Path, size: u64, seal: &str, stop: &dyn Fn() -> bool, said: &mut dyn FnMut(f32)) -> Result<(), String> {
    let part = PathBuf::from(format!("{}.part", to.display())); let clean = |e: &str| { let _ = std::fs::remove_file(&part); Err(e.to_string()) }; let _ = std::fs::remove_file(&part); let got = || std::fs::metadata(&part).map_or(0, |m| m.len()); let (mut p, mut before, mut tries) = (start(from, &part)?, 0, 0);
    let end = loop { match p.try_wait() { Ok(Some(s)) => { tries += 1; if got() >= size { break genuine(&part, size, seal); } if tries >= 12 { break false; } if s.success() || got() <= before { before = got(); p = start(from, &part)?; } else { before = got(); p = start(from, &part)?; } } Ok(None) => {} Err(_) => break false } if stop() { let _ = p.kill(); let _ = p.wait(); return clean(STOPPED); } said((got() as f32 / size as f32).min(1.0)); std::thread::sleep(Duration::from_millis(50)); };
    if !end { return clean(if got() == size { words::NOT_GENUINE.now() } else { words::NOT_RECEIVED.now() }); } if !genuine(&part, size, seal) { return clean(words::NOT_GENUINE.now()); } std::fs::rename(&part, to).map_err(|e| e.to_string())
}
/// Puts the newest library the driver accepts into `folder`; says which. Those already there and genuine are kept.
pub fn install(folder: &Path, driver: Driver, stop: &dyn Fn() -> bool, said: &mut dyn FnMut(f32, String)) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?; let mut why = String::new();
    for l in suitable(driver) {
        let to = folder.join(l.file()); if !genuine(&to, l.size, l.sum) { if let Err(e) = fetch(&l.address(), &to, l.size, l.sum, stop, &mut |p| said(p * 0.95, words::LIBRARY.with(&[l.version, &words::mega(p as f64 * l.size as f64 / 1e6), &words::mega(l.size as f64 / 1e6)]))) { if e == STOPPED { return Err(e); } if why.is_empty() { why = e; } continue; } }
        said(0.97, words::TRYING.with(&[l.version])); if machine::ask_card(Some(folder)).is_ok_and(|c| c.dlss) { return Ok(l.version.into()); } let _ = std::fs::remove_file(&to); if why.is_empty() { why = words::DRIVER_REFUSED.now().into(); }
    } let _ = std::fs::remove_dir(folder); Err(if why.is_empty() { words::DRIVER_OLD.now().into() } else { why })
}
