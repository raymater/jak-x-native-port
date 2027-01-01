//! `ps2rt game.iso films`: makes the high definition films, with ffmpeg doing the heavy work.
use super::{*, treat::Treat};
use crate::core::iso::{Iso, Part};
use crate::core::stop::{env_on, guard};
use crate::{stop, video::vk::Vk};
#[cfg(not(target_os = "macos"))] use crate::video::{avc, headers};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
/// The treatment, on the graphics card: see tools/film.glsl. Where ffmpeg cannot do it, this program does (treat.rs), between an ffmpeg that reads and one that writes.
const SHADER: &str = include_str!("../../tools/film.glsl");
const SHADER_FILE: &str = "film.glsl";
const BLOCKS: &str = "deblock=filter=strong:block=8:alpha=0.05:beta=0.03:gamma=0.03:delta=0.03";
const LIGHT: &str = "BLOCKS,format=yuv444p16,UPlibplacebo=w=2560:h=1792:upscaler=ewa_lanczos:custom_shader_path=film.glsl:deband=true:deband_iterations=1:deband_threshold=2:deband_grain=0:colorspace=smpte170m:range=tv:format=FORMATDOWN";
const DEVICE: [&str; 4] = ["-init_hw_device", "vulkan=v:0", "-filter_hw_device", "v"];
/// `shared`: ffmpeg opens the graphics card and lends it to libplacebo, the only way up to ffmpeg 5; some later ones refuse it, but let libplacebo do it alone.
fn light(kind: Kind, shared: bool) -> String { LIGHT.replace("BLOCKS", BLOCKS).replace("UP", if shared { "hwupload," } else { "" }).replace("DOWN", if shared { ",hwdownload,format=FORMAT" } else { "" }).replace("FORMAT", points(kind)) }
/// How the points of the pictures given to the coder are written.
fn points(kind: Kind) -> &'static str { match kind { Kind::H265 => "p010le", Kind::H264 => "nv12" } }
/// A way of writing the films. One picture refers only to the one before, and every thirtieth stands alone: simple to decode from any point.
/// How to make the films here: what writes them, what treats them, and with which ffmpeg.
pub type Way = (&'static Coder, By, PathBuf);
/// Who treats the pictures on the graphics card: ffmpeg, which opens the card itself or lets libplacebo do it; or this program.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum By { Shared, Alone, Us }
const MAC: bool = cfg!(target_os = "macos");
#[derive(Clone, Copy)] pub struct Coder { pub kind: Kind, card: bool, words: &'static str }
/// The best first. H.264 only when nothing writes H.265, or nothing reads it.
const CODERS: &[Coder] = if MAC { APPLE } else { &OTHERS };
/// Those of a Mac, first the ones of its graphics processor. Theirs are only told how much to write, not how well: the program is for Intel processors, and VideoToolbox knows a quality on Apple's alone.
const APPLE: &[Coder] = &[
    Coder { kind: Kind::H265, card: true, words: "-c:v hevc_videotoolbox -profile:v main10 -b:v 18M -bf 0 -g 30" },
    Coder { kind: Kind::H264, card: true, words: "-c:v h264_videotoolbox -profile:v high -b:v 26M -bf 0 -g 30" },
    OTHERS[1], OTHERS[3],
];
const OTHERS: [Coder; 5] = [
    Coder { kind: Kind::H265, card: true, words: "-c:v hevc_nvenc -preset p5 -tune hq -profile:v main10 -rc vbr -cq 24 -b:v 0 -bf 0 -refs 1 -dpb_size 1 -g 30 -no-scenecut 1 -forced-idr 1" },
    Coder { kind: Kind::H265, card: false, words: "-c:v libx265 -preset fast -crf 18 -pix_fmt yuv420p10le -x265-params log-level=error:bframes=0:ref=1:keyint=30:min-keyint=30:scenecut=0:open-gop=0:weightp=0:repeat-headers=1" },
    Coder { kind: Kind::H264, card: true, words: "-c:v h264_nvenc -preset p5 -tune hq -profile:v high -rc vbr -cq 21 -b:v 0 -bf 0 -refs 1 -dpb_size 1 -g 30 -no-scenecut 1 -forced-idr 1" },
    Coder { kind: Kind::H264, card: false, words: "-c:v libx264 -preset fast -crf 17 -profile:v high -pix_fmt yuv420p -x264-params log-level=error:bframes=0:ref=1:keyint=30:min-keyint=30:scenecut=0:open-gop=0:weightp=0:aq-mode=3" },
    Coder { kind: Kind::H264, card: false, words: "-c:v libopenh264 -profile:v high -coder cabac -pix_fmt yuv420p -rc_mode quality -b:v 60M -maxrate 200M -qmin 18 -qmax 26 -g 30" },
];
/// Where the installer puts the ffmpeg it carries: in the folder of the game.
pub const TOOL: &str = if cfg!(windows) { "ffmpeg/ffmpeg.exe" } else { "ffmpeg/ffmpeg" };
/// The folder of the game, from this program's place: a Mac's program lies deep in its application.
fn game_folder(program: &Path, mac: bool) -> Option<&Path> { program.ancestors().nth(if mac { 4 } else { 1 }) }
/// The one in the folder of the game, then the computer's own.
fn tools() -> Vec<PathBuf> { std::env::current_exe().ok().and_then(|p| Some(game_folder(&p, cfg!(target_os = "macos"))?.join(TOOL))).filter(|p| p.is_file()).into_iter().chain([PathBuf::from("ffmpeg")]).collect() }
pub fn works(tool: &Path, args: &[&str]) -> bool {
    for _ in 0..50 { match crate::sys::quiet(Command::new(tool).args(["-v", "quiet", "-nostdin"]).args(args)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() { Err(e) if cfg!(unix) && e.raw_os_error() == Some(26) => std::thread::sleep(std::time::Duration::from_millis(20)), r => return r.is_ok_and(|s| s.success()) } } false // just written, and still held for an instant by another program being started
}
/// How to make the films here: the first way of writing that works, of those whose films can be played, and who treats the pictures. Each is really tried.
pub fn way(played: &[Kind]) -> Option<Way> { tools().into_iter().find_map(|t| with(played, t)) }
fn with(played: &[Kind], tool: PathBuf) -> Option<Way> {
    let writes = |c: &&Coder| { let given = format!("color=s=2560x1792:d=0.1,format={}", points(c.kind)); let mut a = vec!["-f", "lavfi", "-i", &given]; a.extend(c.words.split(' ')); a.extend(["-f", "null", "-"]); works(&tool, &a) }; let treats = |kind: Kind, s: bool| { let g = light(kind, s).replace("custom_shader_path=film.glsl:", ""); let mut a = if s { DEVICE.to_vec() } else { vec![] }; a.extend(["-f", "lavfi", "-i", "color=s=640x448:d=0.1,format=yuv420p", "-vf", &g, "-f", "null", "-"]); works(&tool, &a) }; let of = || CODERS.iter().filter(|c| played.contains(&c.kind));
    std::thread::scope(|s| { let kind = of().next()?.kind; let ours = MAC || env_on("PS2RT_OWN_TREATMENT"); let [a, b] = [true, false].map(|x| s.spawn(move || !ours && treats(kind, x))); let coder = of().find(writes); let (a, b) = (a.join().unwrap_or(false), b.join().unwrap_or(false)); let by = if a { By::Shared } else if b { By::Alone } else { By::Us }; Some((coder?, by)) }).map(|(c, s)| (c, s, tool)) // starting ffmpeg takes a second or two each time: all at once
}
/// Places of the pictures inside a finished video.
pub fn shots(d: &[u8], how: Kind) -> Vec<Shot> {
    let mut v: Vec<Shot> = vec![]; let mut units: Vec<usize> = vec![]; let mut i = 0; while i + 3 < d.len() { if d[i + 2] > 1 { i += 3; } else if d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 1 { units.push(i); i += 3; } else { i += 1; } } units.push(d.len());
    for u in units.windows(2) {
        let head = d[u[0] + 3]; if u[1] - u[0] < 6 { continue; } let (picture, key, first) = match how { Kind::H265 => { let k = head >> 1 & 63; (k < 32, k >= 16, d[u[0] + 5] >> 7 != 0) } Kind::H264 => { let k = head & 31; (k == 1 || k == 5, k == 5, d[u[0] + 4] >> 7 != 0) } };
        if !picture { continue; } let mut end = u[1]; while end > u[0] && d[end - 1] == 0 { end -= 1; } // zeros before the next mark belong to it
        if first { v.push(Shot { at: u[0] as u64, size: (end - u[0]) as u32, key }); } else if let Some(s) = v.last_mut() { s.size = (end as u64 - s.at) as u32; }
    } v
}
/// Pictures per second of a film of the disc, as its header says.
fn rate(film: &[u8]) -> &'static str { match film.get(7).map(|b| b & 15) { Some(1) => "24000/1001", Some(2) => "24", Some(3) => "25", Some(5) => "30", _ => "30000/1001" } }
/// `y`: the brightness of a picture of the disc.
fn seen(y: &[u8]) -> Print { print(|a, b| ((y[b as usize * W + a as usize] as i32 - 16) * 255 / 219).clamp(0, 255) as u32) }
fn one(film: &[u8], name: &str, folder: &str, way: &Way, vk: &Vk) -> Result<(), String> { let (prints, d) = if way.1 == By::Us { made_here(film, name, folder, way, vk)? } else { made_there(film, name, folder, way)? }; keep(prints, &d, name, folder, way.0.kind) }
/// The same without ffmpeg's help for the treatment: one reads the disc's film, one writes the new one, and the pictures pass through this program in between.
fn made_here(film: &[u8], name: &str, folder: &str, (coder, _, tool): &Way, vk: &Vk) -> Result<(Vec<Print>, Vec<u8>), String> {
    let part = format!("{folder}/{name}.part"); let graph = format!("[0:v]split[a][b];[a]{BLOCKS}[v];[v][b]vstack,format=nv12"); let start = |c: &mut Command, to: Stdio| crate::sys::quiet(c).stdin(Stdio::piped()).stdout(to).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg does not start ({e})"));
    let mut reader = start(Command::new(tool).args(["-v", "error", "-f", "mpegvideo", "-i", "pipe:0", "-filter_complex", &graph, "-fps_mode", "passthrough", "-f", "rawvideo", "pipe:1"]), Stdio::piped())?; let size = format!("{}x{}", treat::LARGE.0, treat::LARGE.1); let mut c = Command::new(tool);
    c.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", points(coder.kind), "-video_size", &size, "-framerate", rate(film), "-i", "pipe:0"]).args(coder.words.split(' ')).args(["-colorspace", "smpte170m", "-color_range", "tv", "-f", coder.kind.ending(), &part]);
    let mut writer = match start(&mut c, Stdio::null()) { Ok(w) => w, Err(e) => { let _ = reader.kill(); let _ = reader.wait(); return Err(e); } }; let (mut film_to, mut from) = (reader.stdin.take().unwrap(), reader.stdout.take().unwrap()); let mut to = writer.stdin.take(); let mut said = [reader.stderr.take().unwrap(), writer.stderr.take().unwrap()]; let mut words = [String::new(), String::new()]; let mut prints = vec![];
    let r = std::thread::scope(|s| {
        s.spawn(move || { let _ = film_to.write_all(film); }); for (p, w) in said.iter_mut().zip(&mut words) { s.spawn(|| { let _ = p.read_to_string(w); }); }
        let r = guard(|| { 
            let next = |d: &mut [u8]| { 
            let more = from.read_exact(d).is_ok(); if more { prints.push(seen(&d[W * H..])); } more }; Treat::new(vk, coder.kind).run(next, |d| to.as_mut().unwrap().write_all(d).is_ok()) }); drop(from); drop(to.take()); r
    });
    let well = [reader.wait(), writer.wait()].iter().all(|s| s.as_ref().is_ok_and(|s| s.success())); let all = r?; if !well || !all { return Err(words.join(" ").trim().into()); } std::fs::read(&part).map_err(|e| e.to_string()).map(|d| (prints, d))
}
fn made_there(film: &[u8], name: &str, folder: &str, (coder, by, tool): &Way) -> Result<(Vec<Print>, Vec<u8>), String> { let shared = &(*by == By::Shared);
    let part = format!("{name}.part"); let light = light(coder.kind, *shared); let graph = format!("[0:v]split[a][b];[a]{light}[v];[b]extractplanes=y[k]");
    let mut c = Command::new(tool); crate::sys::quiet(&mut c).current_dir(folder).args(["-v", "error", "-y"]).args(if *shared { &DEVICE[..] } else { &[] }).args(["-f", "mpegvideo", "-i", "pipe:0", "-filter_complex", &graph, "-map", "[v]", "-fps_mode", "passthrough"]);
    c.args(coder.words.split(' ')).args(["-colorspace", "smpte170m", "-color_range", "tv", "-f", coder.kind.ending(), &part, "-map", "[k]", "-fps_mode", "passthrough", "-f", "rawvideo", "pipe:1"]);
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg does not start ({e})"))?; let (mut to, mut from, mut said) = (p.stdin.take().unwrap(), p.stdout.take().unwrap(), p.stderr.take().unwrap()); let mut prints = vec![]; let mut words = String::new();
    std::thread::scope(|s| {
        s.spawn(move || { let _ = to.write_all(film); }); s.spawn(|| { let _ = said.read_to_string(&mut words); });
        let mut y = vec![0u8; W * H]; while from.read_exact(&mut y).is_ok() { prints.push(seen(&y)); }
    });
    if !p.wait().is_ok_and(|s| s.success()) { return Err(words.trim().into()); } std::fs::read(format!("{folder}/{part}")).map_err(|e| e.to_string()).map(|d| (prints, d))
}
fn keep(prints: Vec<Print>, d: &[u8], name: &str, folder: &str, kind: Kind) -> Result<(), String> {
    let index = Index { shots: shots(d, kind), prints }; #[cfg(target_os = "macos")] let read = crate::sys::film::Video::read(&d[..d.len().min(4096)], kind).is_some();
    #[cfg(not(target_os = "macos"))] let read = match kind { Kind::H265 => headers::read(d).is_some(), Kind::H264 => avc::read(d).is_some() };
    if index.shots.len() != index.prints.len() || index.shots.is_empty() || !read { return Err(format!("unexpected video: {} pictures for {}", index.shots.len(), index.prints.len())); }
    std::fs::rename(format!("{folder}/{name}.part"), kind.film(name)).and_then(|_| std::fs::write(kind.index(name), index.to_bytes())).map_err(|e| e.to_string())
}
fn had(name: &str, played: &[Kind]) -> bool { played.iter().any(|k| Index::load(name, *k).is_some() && std::fs::metadata(k.film(name)).is_ok()) }
fn names(iso: &Iso) -> impl Iterator<Item = String> { iso.files().into_iter().filter(|n| n.starts_with("STR/") && n.ends_with(".M2V")) }
fn all(iso: &Iso) -> Vec<(String, Part<'_>)> { names(iso).filter_map(|n| iso.find(&n).map(|d| (short(&n), d))).collect() }
/// Are there films still to be made?
pub fn missing(iso: &Iso, played: &[Kind]) -> bool { names(iso).any(|n| !had(&short(&n), played)) }
/// What `run` gives back when no ffmpeg here can make them.
pub const NO_WAY: i32 = 3;
/// `only`: the films wanted, or all of them. Those already made are kept, so an interrupted conversion goes on where it was.
pub fn run(iso: &Iso, only: &[String]) -> i32 {
    let folder = folder(); if let Err(e) = std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(format!("{folder}/{SHADER_FILE}"), SHADER)) { stop!("{folder}: {e}"); }
    let vk = Vk::new(None); let played = vk.films.clone(); if played.is_empty() { stop!("this graphics card plays neither H.265 nor H.264"); }
    let mut films = all(iso); films.retain(|f| only.is_empty() || only.contains(&f.0)); if films.iter().all(|f| had(&f.0, &played)) { eprintln!("[films] finished: all of them were there"); let _ = std::fs::remove_file(format!("{folder}/{SHADER_FILE}")); return 0; }
    let Some(way) = way(&played) else { eprintln!("error: {}", if tools().iter().any(|t| works(t, &["-version"])) { "this ffmpeg writes neither H.265 nor H.264" } else { "ffmpeg is needed to convert the films" }); let _ = std::fs::remove_file(format!("{folder}/{SHADER_FILE}")); return NO_WAY }; let coder = way.0; if way.1 == By::Us { if !treat::able(&vk) { let _ = std::fs::remove_file(format!("{folder}/{SHADER_FILE}")); eprintln!("error: this graphics card cannot treat the films"); return NO_WAY; } eprintln!("[films] the pictures are treated by this program"); } if coder.kind == Kind::H264 { eprintln!("[films] H.265 is not available here: the films are made in H.264"); } if !coder.card { eprintln!("[films] this graphics card does not encode video: the processor will, which takes much longer"); }
    films.sort_by_key(|f| std::cmp::Reverse(f.1.len())); let all: usize = films.iter().map(|f| f.1.len()).sum(); let (next, done, failed) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicU32::new(0)); eprintln!("[films] {} films, into {folder}", films.len());
    std::thread::scope(|s| for _ in 0..3 { s.spawn(|| while let Some((name, d)) = films.get(next.fetch_add(1, Ordering::Relaxed)) {
        let had = had(name, &played); let r = if had { Ok(()) } else { one(d, name, &folder, &way, &vk) }; let part = (done.fetch_add(d.len(), Ordering::Relaxed) + d.len()) * 100 / all.max(1);
        match r { Ok(()) => eprintln!("[films] {part:3} %  {name}{}", if had { " (already there)" } else { "" }), Err(e) => { failed.fetch_add(1, Ordering::Relaxed); let _ = std::fs::remove_file(format!("{folder}/{name}.part")); eprintln!("[films] {name}: {e}"); } }
    }); });
    let _ = std::fs::remove_file(format!("{folder}/{SHADER_FILE}")); let n = failed.load(Ordering::Relaxed); eprintln!("[films] {}", if n == 0 { "finished".into() } else { format!("{n} films could not be converted; the game plays the original ones") }); (n != 0) as i32
}
