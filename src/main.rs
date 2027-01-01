#![cfg_attr(windows, windows_subsystem = "windows")]
use ps2rt::core::hash::{bytes_of, hash_bytes};
use ps2rt::core::iso::Iso;
use ps2rt::game::{icon, language};
use ps2rt::core::memory::Memory;
use ps2rt::core::stop::{env, env_number, env_on, guard, number};
use ps2rt::ee::{ee::Ee, kernel::Kernel};
use ps2rt::graphics::{Graphics, Vsync};
use ps2rt::jit::ee_jit::EeJit;
use ps2rt::settings::{Controls, Settings};
use ps2rt::video::{maker, window::Window};
#[cfg(not(all(windows, target_arch = "x86")))]
use ps2rt::video::{renderer::Renderer, vk::Vk};
use ps2rt::front::{CLOSED, Front, NAME, load_elf};
use ps2rt::gs::gs::Sink;
use ps2rt::{audio::Audio, stop, sys};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
/// The name of the boot program, from the disc's SYSTEM.CNF.
fn boot_file(iso: &Iso) -> String { let Some(c) = iso.find("SYSTEM.CNF") else { stop!("SYSTEM.CNF missing") }; let t = String::from_utf8_lossy(&c).into_owned(); match t.split_once("cdrom0:").and_then(|t| t.1.split_once(';')) { Some((n, _)) => n.into(), None => stop!("no BOOT2 entry") } }
/// Comparison of engines and versions: a fingerprint of the whole machine.
fn print_hash(k: &mut Kernel, g: &Rc<RefCell<Graphics>>) {
    let s = &k.ee.s; let mut r = hash_bytes(bytes_of(&s.r), 1); r = hash_bytes(bytes_of(&[s.hi, s.lo]), r); let mut f = s.f.to_vec(); f.push(s.acc); r = hash_bytes(bytes_of(&f), r); r = hash_bytes(bytes_of(&[s.sa, s.pc, s.npc, s.fcc as u32]), r);
    let v = [s.vu.vf.as_slice(), &[s.vu.acc]].concat(); let v = hash_bytes(bytes_of(&s.vu.vi), hash_bytes(bytes_of(&v), 1));
    let m = &mut k.ee.mem; let mut h = hash_bytes(m.ram(), 1); h = hash_bytes(m.bytes(0x70000000, 0x4000).unwrap(), h); g.borrow_mut().sync(); let mut w = 1; for (a, n) in [(0x11000000, 0x1000), (0x11004000, 0x1000), (0x11008000, 0x8000)] { w = hash_bytes(m.bytes(a, n).unwrap(), w); }
    let [vu, gs] = g.borrow_mut().hash(w); eprintln!("[hash] {} ee={r:016x} vu0={v:016x} ram={h:016x} vu={vu:016x} gs={gs:016x}", k.ee.time());
}
fn run(path: &str, limit: Option<u64>) -> i32 {
    let iso = Arc::new(Iso::open_for_play(path)); let boot = boot_file(&iso); let Some(elf) = iso.find(&boot) else { stop!("boot file missing: {boot}") };
    let play = limit.is_none() || env_on("PS2RT_WINDOW"); let limit = limit.unwrap_or(!0 >> 1); if !play && !env_on("PS2RT_CARD") { unsafe { std::env::set_var("PS2RT_CARD", "") }; } // test runs start with an empty slot and leave the player's saves alone
    // The player's settings; test runs use the defaults unless told otherwise. The environment has the last word.
    let mut own = Settings::new(env("PS2RT_SETTINGS").or(play.then(Settings::place))); own.surround |= !play && env_on("PS2RT_SURROUND"); own.video.from_environment(); ps2rt::core::crew::gentle(own.video.light); let controls = Arc::new(Controls::new(own.video));
    let window = play.then(|| Rc::new(RefCell::new(Window::new(NAME, own.video.w, own.video.h, own.fullscreen || env_on("PS2RT_FULLSCREEN"))))); // outlives all that draws in it
    if let Some(w) = &window && let Some(d) = iso.find(icon::FILE) { w.borrow().icon(&icon::for_window(&d)); }
    if let Some(w) = &window { ps2rt::video::rate::watch(w.borrow().place(), controls.clone()); }
    if play { ps2rt::discord::show(own.discord); }
    if play && own.video.maker > 0 { maker::wake(own.video.maker as usize - 1); }
    let draw = play || !env_on("PS2RT_SOFTWARE");
    #[cfg(all(windows, target_arch = "x86"))]
    let sink = draw.then(|| {
        let mut nine = ps2rt::video::nine::Nine::new(controls.clone(), window.as_ref().map(|w| w.borrow().place()));
        if play && own.logo || env_on("PS2RT_LOGO") { if !ps2rt::logo::play_dx9(&mut nine, &window, &own, &controls) { return None; } }
        Some(Box::new(nine) as Box<dyn Sink>)
    }).flatten(); // the old Windows: Direct3D 9, MPEG-2 pre-decoded frames only
    #[cfg(not(all(windows, target_arch = "x86")))]
    let sink = {
    let vk = draw.then(|| Arc::new(Vk::new(window.as_ref().map(|w| w.borrow().place()))));
    if let Some(vk) = &vk && (play && own.logo || env_on("PS2RT_LOGO")) && !ps2rt::logo::play(vk, &window, &own, &controls) { return 0; }
    vk.map(|vk| Box::new(Renderer::for_game(vk, controls.clone(), play)) as Box<dyn Sink>)
    };
    let native = !env_on("PS2RT_INTERPRET"); let mut ee = Ee::new(Memory::new()); let graphics = Graphics::connect(&mut ee, native, native && !env_on("PS2RT_ONE_THREAD"), sink);
    let audio = Audio::new(iso.clone(), play && !env_on("PS2RT_SILENT"), env("PS2RT_WAV")); audio.volume(env_number("PS2RT_VOLUME").map_or(own.volume, |v| v as f32) / 100.0);
    let mut k = Kernel::new(ee, iso.clone()); k.language = own.language.map_or(language::ENGLISH, |l| l.console); k.input.vibration = own.vibration; k.input.speaker = own.speaker; k.input.share = own.share; k.input.bindings = own.bindings.clone(); let entry = load_elf(&mut k.ee.mem, &elf); k.ee.jump(entry); eprintln!("[boot] {boot} entry={entry:08x}");
    ps2rt::sys::keep_tidy(); k.host = Some(Box::new(Front::new(graphics.clone(), audio, boot.contains("SCES_532.86"), own, controls, window.clone()))); if native { k.jit = Some(EeJit::new(&mut k.ee)); }
    let every = env_number("PS2RT_HASH"); let from = sys::now();
    let mut code = 0; let result = guard(|| {
        if let Some(e) = every { let mut c = e.max(env_number("PS2RT_HASH_FROM").unwrap_or(0)); while c < limit { k.run(c); print_hash(&mut k, &graphics); c += e; } }
        k.run(limit); graphics.borrow_mut().sync(); if every.is_some() { print_hash(&mut k, &graphics); }
    });
    eprintln!("[stop] {}", match result { Ok(()) => "instruction limit".into(), Err(e) => { code = (e != CLOSED) as i32; if code != 0 && play { sys::alert(&e); } e } });
    let s = &k.ee.s; let t = (sys::now() - from) as f64 / 1e9; eprintln!("[stat] pc={:08x} ra={:08x} sp={:08x} cycles={} ({:.1} M/s)", s.pc, s.r[31].w[0], s.r[29].w[0], k.ee.time(), k.ee.time() as f64 / t / 1e6);
    k.report(); if let Some(j) = &k.jit { j.report(); } let v = Vsync::of(&k.ee); if let Err(e) = guard(|| graphics.borrow_mut().report(&v)) { eprintln!("[stop] graphics: {e}"); code = 1; }
    if let Some(d) = env("PS2RT_DUMP_RAM") { let mut b = k.ee.mem.ram().to_vec(); b.extend_from_slice(k.ee.mem.bytes(0x70000000, 0x4000).unwrap()); let _ = std::fs::write(d, b); } // diagnosis only: guest memory, then the scratchpad
    code
}
fn main() {
    if !sys::may_start() { std::process::exit(1); } let mut args: Vec<String> = std::env::args().collect(); if let Some(code) = ps2rt::installer::started(&args) { std::process::exit(code); } sys::setup::terminal(); if args.len() < 2 && let Some(p) = sys::beside("JAKX.iso") { args.push(p.to_string_lossy().into_owned()); } if args.len() < 2 { eprintln!("usage: ps2rt game.iso            play\n       ps2rt game.iso cycles     run that far as fast as possible, without a window\n       ps2rt game.iso icon folder the picture of the game's saves, in every size a desktop asks for\n       ps2rt game.iso films [name…] make the films again in high definition, once and for all (needs ffmpeg)\n       ps2rt installer           install the game from the player's own disc"); std::process::exit(2); }
    if args.len() == 4 && args[2] == "icon" { let code = guard(|| { let iso = Iso::open(&args[1]); for s in icon::SIZES { let Some(p) = iso.find(icon::FILE).and_then(|d| icon::picture(&d, s)) else { stop!("no picture of the saves on this disc") }; let f = format!("{}/{s}.png", args[3]); if let Err(e) = std::fs::write(&f, icon::png(&p, s)) { stop!("{f}: {e}"); } } 0 }).unwrap_or_else(|e| { eprintln!("error: {e}"); 1 }); std::process::exit(code); }
    if args.len() >= 3 && args[2] == "films" { ps2rt::sys::patient(); let code = guard(|| ps2rt::films::convert::run(&Iso::open(&args[1]), &args[3..])).unwrap_or_else(|e| { eprintln!("error: {e}"); 1 }); std::process::exit(code); }
    sys::flush_tiny(); // console floats have no denormals: flush them everywhere
    let code = guard(|| run(&args[1], args.get(2).map(|a| number(a)))).unwrap_or_else(|e| { eprintln!("error: {e}"); if args.len() == 2 { sys::alert(&e); } 1 }); std::process::exit(code);
}
