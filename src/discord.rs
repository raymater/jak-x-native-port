//! Tells the Discord program of this computer, if it runs, which game is being played: "Jak X: Combat Racing", known to Discord
//! under this name, with its picture. Only that and the time since the start; nothing goes through any other way than Discord itself.
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
const GAME: &str = "1442714591430967429"; // the game's own number in Discord's public list of games
static WANTED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
#[cfg(unix)] type Line = std::os::unix::net::UnixStream;
#[cfg(windows)] type Line = std::fs::File;
/// Where Discord may listen: as an ordinary program, a flatpak or a snap.
fn places() -> Vec<String> {
    if let Some(p) = crate::core::stop::env("PS2RT_DISCORD") { return vec![p]; } // tests
    #[cfg(windows)] { (0..10).map(|i| format!(r"\\.\pipe\discord-ipc-{i}")).collect() }
    #[cfg(unix)] {
        let mut v = vec![]; for k in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] { if let Some(d) = crate::core::stop::env(k).filter(|d| !d.is_empty()) { let d = d.trim_end_matches('/').to_string(); if !v.contains(&d) { v.push(d); } } } v.push("/tmp".into());
        let inside = ["", "/app/com.discordapp.Discord", "/app/com.discordapp.DiscordCanary", "/.flatpak/com.discordapp.Discord/xdg-run", "/.flatpak/dev.vencord.Vesktop/xdg-run", "/snap.discord"];
        v.iter().flat_map(|d| inside.iter().flat_map(move |i| (0..10).map(move |n| format!("{d}{i}/discord-ipc-{n}")))).collect()
    }
}
fn open() -> Option<Line> {
    for p in places() {
        #[cfg(unix)] { if let Ok(s) = Line::connect(&p) { let t = Some(Duration::from_secs(5)); let _ = (s.set_read_timeout(t), s.set_write_timeout(t)); return Some(s); } }
        #[cfg(windows)] { if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&p) { return Some(f); } }
    }
    None
}
fn say(l: &mut Line, kind: u32, text: &str) -> std::io::Result<()> { let mut b = [kind.to_le_bytes(), (text.len() as u32).to_le_bytes()].concat(); b.extend_from_slice(text.as_bytes()); l.write_all(&b) }
/// One answer: its kind and its text.
fn hear(l: &mut Line) -> std::io::Result<(u32, String)> {
    let mut h = [0; 8]; l.read_exact(&mut h)?; let n = u32::from_le_bytes(h[4..].try_into().unwrap()) as usize; if n > 1 << 20 { return Err(std::io::ErrorKind::InvalidData.into()); }
    let mut t = vec![0; n]; l.read_exact(&mut t)?; Ok((u32::from_le_bytes(h[..4].try_into().unwrap()), String::from_utf8_lossy(&t).into_owned()))
}
fn greet() -> Option<Line> { let mut l = open()?; say(&mut l, 0, &format!("{{\"v\":1,\"client_id\":\"{GAME}\"}}")).ok()?; match hear(&mut l) { Ok((1, t)) if t.contains("READY") => Some(l), Ok((k, t)) => { eprintln!("[discord] refused ({k}): {t}"); None } Err(_) => None } }
/// The words of the request; `since`: when the game started, `None` to take the game away.
fn request(since: Option<u64>, turn: u32) -> String {
    let what = since.map_or("null".into(), |s| format!("{{\"type\":0,\"timestamps\":{{\"start\":{s}}},\"instance\":false}}")); format!("{{\"cmd\":\"SET_ACTIVITY\",\"args\":{{\"pid\":{},\"activity\":{what}}},\"nonce\":\"{turn}\"}}", std::process::id())
}
fn work() {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()); let mut line: Option<Line> = None; let mut turn = 0; let mut again = Instant::now(); let mut told = false;
    loop {
        let want = WANTED.load(Acquire);
        if want && Instant::now() >= again { // said again from time to time: Discord may have been started or closed meanwhile
            if line.is_none() { line = greet(); } turn += 1; let ok = line.as_mut().is_some_and(|l| say(l, 1, &request(Some(since), turn)).is_ok() && hear(l).is_ok_and(|(k, t)| { if t.contains("\"evt\":\"ERROR\"") && !told { eprintln!("[discord] {t}"); } k == 1 }));
            if ok { if !told { eprintln!("[discord] the game is shown"); told = true; } } else { line = None; told = false; } again = Instant::now() + Duration::from_secs(if ok { 60 } else { 20 });
        } else if !want && let Some(mut l) = line.take() { turn += 1; let _ = say(&mut l, 1, &request(None, turn)).and_then(|_| hear(&mut l)); told = false; again = Instant::now(); }
        std::thread::park_timeout(Duration::from_secs(1));
    }
}
/// Shows the game to the player's friends, or no longer.
pub fn show(on: bool) {
    WANTED.store(on, Release); if on && !RUNNING.swap(true, AcqRel) { let _ = std::thread::Builder::new().name("discord".into()).spawn(work); } // ends with the game, which takes the game away from Discord
}
