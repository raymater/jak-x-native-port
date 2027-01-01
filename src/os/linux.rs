//! Linux.
#[path = "linux/pads.rs"] pub mod pads;
#[path = "linux/rate.rs"] pub mod rate;
#[path = "linux/setup.rs"] pub mod setup;
#[path = "linux/sony.rs"] mod sony;
#[path = "linux/sound.rs"] pub mod sound;
#[path = "linux/vrr.rs"] pub mod vrr;
#[path = "linux/wayland.rs"] pub mod wayland;
#[path = "linux/window.rs"] pub mod window;
use super::{ENDING, told};
use crate::core::storage::Storage;
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_void};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
unsafe extern "C" {
    fn madvise(a: *mut c_void, n: usize, advice: c_int) -> c_int;
    fn mmap(a: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(a: *mut c_void, n: usize) -> c_int;
    fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
    fn ftruncate(fd: c_int, n: i64) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn syscall(n: c_long, ...) -> c_long;
    fn pthread_self() -> usize;
    fn pthread_setname_np(t: usize, name: *const c_char) -> c_int;
    fn sched_setscheduler(pid: c_int, kind: c_int, level: *const c_int) -> c_int;
    fn setpriority(which: c_int, who: c_uint, to: c_int) -> c_int;
}
const FAILED: *mut c_void = !0usize as *mut c_void;
/// This program, and those it starts, let the others go first.
pub fn patient() { unsafe { setpriority(0, 0, 10); } }
/// This thread must never be kept waiting: the system says no to most programs, and then nothing changes.
pub fn hurry() { unsafe { let level = 5i32; if sched_setscheduler(0, 0x4000_0002, &level) != 0 { setpriority(0, 0, -11); } } }
pub fn name_thread(name: &str) { let n = CString::new(name).unwrap_or_default(); unsafe { pthread_setname_np(pthread_self(), n.as_ptr()); } }
/// Zeroed memory that costs nothing until it is touched; null when the system refuses.
pub fn reserve(bytes: usize, exec: bool) -> *mut u8 { let m = unsafe { mmap(std::ptr::null_mut(), bytes, 3 | if exec { 4 } else { 0 }, 2 | 32 | 0x4000, -1, 0) }; if m == FAILED { std::ptr::null_mut() } else { m.cast() } } // private, anonymous, no reserve
pub fn release(p: *mut u8, bytes: usize) { unsafe { munmap(p.cast(), bytes); } }
/// The same memory seen twice in a row; null when the system refuses.
pub fn reserve_twice(bytes: usize) -> *mut u8 {
    unsafe {
        let fd = memfd_create(c"ps2rt-queue".as_ptr(), 1); if fd < 0 { return std::ptr::null_mut(); } let mut p = std::ptr::null_mut();
        if ftruncate(fd, bytes as i64) == 0 { let m = mmap(p, bytes * 2, 0, 2 | 32, -1, 0); if m != FAILED && (0..2).all(|i| mmap(m.byte_add(bytes * i), bytes, 3, 1 | 16, fd, 0) != FAILED) { p = m; } } close(fd); p.cast()
    }
}
pub fn release_twice(p: *mut u8, bytes: usize) { release(p, bytes * 2); }
/// A file as memory, to be read only.
pub fn view(f: &File, bytes: usize) -> *const u8 { use std::os::fd::AsRawFd; let m = unsafe { mmap(std::ptr::null_mut(), bytes, 1, 2, f.as_raw_fd(), 0) }; if m == FAILED { std::ptr::null() } else { m.cast() } }
pub fn close_view(p: *const u8, bytes: usize) { release(p.cast_mut(), bytes); }
pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<()> { std::os::unix::fs::FileExt::read_exact_at(f, b, at) }
pub fn write_at(f: &File, b: &[u8], at: u64) -> std::io::Result<()> { std::os::unix::fs::FileExt::write_all_at(f, b, at) }
/// Asks the system to back this memory with large pages, which the processor finds faster. Done at once; only a hint.
pub fn wide_pages(p: *mut u8, bytes: usize) { let from = (p as usize).next_multiple_of(4096); let n = (p as usize + bytes).saturating_sub(from) & !4095; if n >= 1 << 21 { unsafe { madvise(from as *mut c_void, n, 14); madvise(from as *mut c_void, n, 23); } } }
/// Gives the system back what was freed and is still kept in reserve: a quarter of a gigabyte once the card's programs are made.
pub fn give_back() { #[cfg(target_env = "gnu")] unsafe { unsafe extern "C" { fn malloc_trim(keep: usize) -> c_int; } malloc_trim(1 << 20); } }
/// Sleeps while this number is `old`; woken by `wake`, sometimes for nothing. (futex, private)
const FUTEX: c_long = if cfg!(target_arch = "x86") { 240 } else { 202 };
pub fn wait_while(p: *mut u32, old: u32) { unsafe { syscall(FUTEX, p, 128, old, 0usize, 0usize, 0usize); } }
pub fn wake(p: *mut u32) { unsafe { syscall(FUTEX, p, 129, i32::MAX, 0usize, 0usize, 0usize); } }
unsafe extern "C" { fn __register_frame(p: *const c_void); fn __deregister_frame(p: *const c_void); }
/// How the system finds its way out of generated code when an error passes through it.
pub struct Unwind(Box<[u8]>);
impl Unwind {
    /// The whole area runs with one frame: `locals` bytes, the six saved registers, the return address. DWARF call frame information.
    pub fn new(code: *mut u8, size: usize, locals: i32) -> Unwind {
        let mut u: Vec<u8> = vec![]; let frame = locals + 48 + 8;
        let close = |u: &mut Vec<u8>, at: usize| { while (u.len() - at - 4) % 8 != 4 { u.push(0); } let n = (u.len() - at - 4) as u32; u[at..at + 4].copy_from_slice(&n.to_le_bytes()); };
        u.extend([0u8; 8]); u.extend([1, 0, 1, 0x78, 16]); // version, no augmentation, factors 1 and -8, return address 16
        u.extend([0x0c, 7, (frame & 0x7f) as u8 | 0x80, (frame >> 7) as u8, 0x80 | 16, 1]); // frame address = rsp + frame; return address just below
        for (i, r) in [6u8, 3, 12, 13, 14, 15].into_iter().enumerate() { u.extend([0x80 | r, i as u8 + 2]); }
        close(&mut u, 0);
        let fde = u.len(); u.extend([0; 4]); u.extend((fde as u32 + 4).to_le_bytes()); u.extend((code as u64).to_le_bytes()); u.extend((size as u64).to_le_bytes()); close(&mut u, fde);
        u.extend([0; 4]); let u = u.into_boxed_slice(); unsafe { __register_frame(u.as_ptr().cast()); } Unwind(u)
    }
}
impl Drop for Unwind { fn drop(&mut self) { unsafe { __deregister_frame(self.0.as_ptr().cast()); } } }
#[link(name = "dl")]
unsafe extern "C" { fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void; fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void; }
/// Opens a shared library of the system; `None` when it is not installed.
pub fn open_library(names: &[&CStr]) -> Option<*mut c_void> { names.iter().map(|n| unsafe { dlopen(n.as_ptr(), 2) }).find(|l| !l.is_null()) } // RTLD_NOW
pub fn library_symbol(lib: *mut c_void, name: &str) -> Option<*mut c_void> { let n = CString::new(name).ok()?; let p = unsafe { dlsym(lib, n.as_ptr()) }; (!p.is_null()).then_some(p) }
pub const VULKAN: &[&CStr] = &[c"libvulkan.so.1", c"libvulkan.so"];
/// How Vulkan draws in a window here: its extension, its function, the number of its order.
pub fn surface(_: Option<crate::video::window::Place>) -> (&'static CStr, &'static CStr, i32) { if wayland::here() { (c"VK_KHR_wayland_surface", c"vkCreateWaylandSurfaceKHR", 1000006000) } else { (c"VK_KHR_xcb_surface", c"vkCreateXcbSurfaceKHR", 1000005000) } }
#[repr(C)]
#[derive(Default)]
struct Timespec { s: i64, ns: i64 }
unsafe extern "C" { fn clock_gettime(clock: c_int, t: *mut Timespec) -> c_int; fn clock_nanosleep(clock: c_int, flags: c_int, t: *const Timespec, left: *mut Timespec) -> c_int; }
/// Nanoseconds of the steady clock.
pub fn now() -> i64 { let mut t = Timespec::default(); unsafe { clock_gettime(1, &mut t); } t.s * 1_000_000_000 + t.ns }
/// Sleeps until that moment of the steady clock.
pub fn sleep_until(at: i64) { let t = Timespec { s: at / 1_000_000_000, ns: at % 1_000_000_000 }; while unsafe { clock_nanosleep(1, 1, &t, std::ptr::null_mut()) } == 4 {} } // EINTR
fn own(variable: &str, usual: &str) -> PathBuf { told(variable).unwrap_or_else(|| super::home().join(usual)) }
pub fn config() -> PathBuf { own("XDG_CONFIG_HOME", ".config").join("ps2rt") }
pub fn data() -> PathBuf { own("XDG_DATA_HOME", ".local/share").join("ps2rt") }
pub fn cache() -> PathBuf { if told("XDG_CACHE_HOME").is_none() && told("HOME").is_none() { std::env::temp_dir() } else { own("XDG_CACHE_HOME", ".cache") } }
/// Are two folders on the same drive, so that a file passes from one to the other without being written again?
pub fn same_drive(a: &Path, b: &Path) -> bool { use std::os::unix::fs::MetadataExt; let of = |p: &Path| std::fs::metadata(p).ok().map(|m| m.dev()); of(a).is_some_and(|a| of(b) == Some(a)) }
#[repr(C)]
#[derive(Default)]
struct Room { sizes: [u64; 2], counts: [u64; 3], rest: [u64; 9] }
unsafe extern "C" { fn statvfs(path: *const c_char, to: *mut Room) -> i32; fn access(path: *const c_char, how: i32) -> i32; fn kill(p: i32, signal: i32) -> i32; fn signal(n: c_int, f: extern "C" fn(c_int)) -> usize; }
fn c_path(p: &Path) -> CString { CString::new(p.as_os_str().as_encoded_bytes()).unwrap_or_default() }
/// Bytes free where this folder is.
pub fn room(p: &Path) -> u64 { let mut r = Room::default(); if unsafe { statvfs(c_path(p).as_ptr(), &mut r) } != 0 { return 0; } r.sizes[1] * r.counts[2] }
/// May files be made in this folder?
/// Can this drive hold files of more than four gigabytes? FAT32, the usual format of small USB sticks and cards, cannot.
/// The drives that are ready to be used, each of them once, by the shortest of the places where it may be written to.
pub fn volumes() -> Vec<crate::installer::disks::Volume> { let t = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default(); let mut v = mounted(&t); for v in &mut v { let mut r = Room::default(); if unsafe { statvfs(c_path(&v.at).as_ptr(), &mut r) } == 0 { v.total = r.sizes[1] * r.counts[0]; } if let Some(n) = label(&v.key) { v.name = n; } } v }
pub fn volume_key(p: &Path) -> String { let p = p.canonicalize().unwrap_or(p.into()); device(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default(), &p).map_or(String::new(), |d| d.to_string_lossy().into_owned()) }
/// The name the player gave to it.
fn label(device: &str) -> Option<String> {
    let d = Path::new(device).canonicalize().ok()?; std::fs::read_dir("/dev/disk/by-label").ok()?.flatten().find(|e| e.path().canonicalize().is_ok_and(|p| p == d)).map(|e| unescape(&e.file_name().to_string_lossy()))
}
/// "Mes\x20jeux" -> "Mes jeux".
fn unescape(t: &str) -> String { let b = t.as_bytes(); let mut o = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'\\' && b.get(i + 1) == Some(&b'x') && let Some(c) = t.get(i + 2..i + 4).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(c); i += 4; } else { o.push(b[i]); i += 1; } } String::from_utf8_lossy(&o).into_owned() }
fn mounted(t: &str) -> Vec<crate::installer::disks::Volume> {
    let plain = |t: &str| t.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\"); let mut v: Vec<crate::installer::disks::Volume> = vec![];
    for l in t.lines() {
        let Some((a, b)) = l.split_once(" - ") else { continue }; let (a, b): (Vec<&str>, Vec<&str>) = (a.split(' ').collect(), b.split(' ').collect()); if a.len() < 6 || b.len() < 3 { continue; } let (at, format, key) = (PathBuf::from(plain(a[4])), b[0], plain(b[1])); if !key.starts_with("/dev/") && format != "zfs" { continue; }
        let text = at.to_string_lossy(); if ["/run/host", "/proc", "/sys", "/dev", "/boot", "/efi", "/snap", "/tmp", "/var/lib", "/var/log", "/var/snap", "/etc", "/usr", "/sysroot"].iter().any(|p| at.starts_with(p)) || text.starts_with("/run/") && !text.starts_with("/run/media/") { continue; }
        let locked = [a[5], b[2]].iter().any(|o| o.split(',').any(|o| o == "ro" || o == "noexec")); let name = at.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()); let new = crate::installer::disks::Volume { key, name, format: format.into(), total: 0, locked, at };
        match v.iter_mut().find(|o| o.key == new.key) { Some(o) => { let rank = |v: &crate::installer::disks::Volume| (v.locked, v.at.components().count()); if rank(&new) < rank(o) { *o = new; } } None => v.push(new) }
    } v
}
pub fn large_files(p: &Path) -> bool { unsafe extern "C" { fn statfs(path: *const c_char, to: *mut [i64; 64]) -> i32; } let mut r = [0i64; 64]; unsafe { statfs(c_path(p).as_ptr(), &mut r) != 0 || r[0] as u32 != 0x4d44 } }
pub fn writable(p: &Path) -> bool { unsafe { access(c_path(p).as_ptr(), 3) == 0 } }
/// Starts a program that lives on without this one, and whose own helpers stop with it.
pub fn apart(c: &mut std::process::Command) -> &mut std::process::Command { std::os::unix::process::CommandExt::process_group(c, 0) }
pub fn stop_all(p: &mut std::process::Child) { unsafe { kill(-(p.id() as i32), 15); } }
/// A program without a window of its own.
pub fn quiet(c: &mut std::process::Command) -> &mut std::process::Command { c }
extern "C" fn end(_: c_int) { ENDING.store(true, Relaxed); }
/// From now on a request to stop (Ctrl+C, end of the session) is only noted, so that the program tidies up first.
pub fn heed_the_end() { for n in [1, 2, 15] { unsafe { signal(n, end); } } }
/// The desktop's own window to choose a folder: Ok(None) when the player gives up, Err when there is no such window.
pub fn choose_folder(title: &str, from: &Path) -> Result<Option<PathBuf>, ()> {
    let f = from.to_string_lossy(); let t = format!("--title={title}"); for (p, a) in [("kdialog", vec!["--title", title, "--getexistingdirectory", &f]), ("zenity", vec!["--file-selection", &t, "--directory"])] { let Ok(o) = crate::installer::host(p).args(a).output() else { continue }; if matches!(o.status.code(), Some(126 | 127) | None) { continue; } let t = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string(); return Ok((o.status.success() && !t.is_empty()).then(|| t.into())); } Err(())
}
/// Where the drives begin: those the desktop or the player attached, each once (a container sees them twice), then the whole computer.
pub fn roots() -> Vec<PathBuf> { let t = std::fs::read_to_string("/proc/mounts").unwrap_or_default(); let mut seen = vec![]; let mut v: Vec<PathBuf> = t.lines().filter_map(|l| { let mut w = l.split(' '); let from = w.next()?; let p: PathBuf = w.next()?.replace("\\040", " ").into(); if !["/run/media/", "/media/", "/mnt/", "/run/host/run/media/"].iter().any(|r| p.to_string_lossy().starts_with(r)) { return None; } let same = (from.to_string(), p.file_name().map(|n| n.to_owned())); if seen.contains(&same) { return None; } seen.push(same); Some(p) }).collect(); v.sort(); v.dedup(); v.push("/".into()); v }
pub fn open_page(address: &str) { let _ = crate::installer::host("xdg-open").arg(address).status(); }
/// What went wrong, where the player sees it: started from an icon, the game has no terminal to say it in. The first of these programs
/// that is there and shows it will do; nothing is asked of a computer without a screen.
pub fn alert(t: &str) {
    if ["DISPLAY", "WAYLAND_DISPLAY"].iter().all(|n| std::env::var_os(n).is_none()) { return; } let t = t.replace('\0', " ");
    for (p, a) in [("kdialog", ["--title", "Jak X", "--error", &t]), ("zenity", ["--error", "--no-markup", "--title=Jak X", &format!("--text={t}")]), ("xmessage", ["-center", "-title", "Jak X", &t]), ("notify-send", ["-u", "critical", "Jak X", &t])] {
        let none = std::process::Stdio::null; let mut c = crate::installer::host(p); if c.args(a).stdin(none()).stdout(none()).stderr(none()).status().is_ok_and(|s| !matches!(s.code(), Some(126 | 127 | 255) | None)) { return; }
    }
}
unsafe extern "C" { fn ioctl(fd: c_int, request: u64, ...) -> c_int; }
fn drive(p: &Path) -> std::io::Result<File> { std::os::unix::fs::OpenOptionsExt::custom_flags(File::options().read(true), 0x800).open(p) } // without waiting for a disc
/// What the maker wrote in the firmware (`body`).
pub fn plate() -> crate::body::Plate {
    let of = |n: &str| std::fs::read_to_string(format!("/sys/class/dmi/id/{n}")).unwrap_or_default().trim().to_string(); let battery = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().any(|e| { let of = |n: &str| std::fs::read_to_string(e.path().join(n)).unwrap_or_default(); of("type").trim() == "Battery" && of("scope").trim() != "Device" }); // that of a mouse is not the computer's
    crate::body::Plate { vendor: of("sys_vendor"), product: of("product_name"), family: format!("{} {}", of("product_family"), of("product_version")), board_vendor: of("board_vendor"), board: of("board_name"), chassis: of("chassis_type").parse().unwrap_or(0), battery }
}
pub fn drives() -> Vec<PathBuf> { let mut v: Vec<_> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("sr")).map(|n| PathBuf::from("/dev").join(n)).filter(|p| p.exists()).collect(); v.sort(); v }
pub fn drive_name(p: &Path) -> String {
    let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); let of = |f: &str| std::fs::read_to_string(format!("/sys/block/{n}/device/{f}")).unwrap_or_default().trim().to_string(); let t = format!("{} {}", of("vendor"), of("model")).trim().to_string(); if t.is_empty() { p.display().to_string() } else { t }
}
/// A drive, not a file.
pub fn is_drive(p: &Path) -> bool { p.starts_with("/dev") }
pub fn tray(p: &Path) -> std::io::Result<super::Tray> { use std::os::fd::AsRawFd; let f = drive(p)?; Ok(match unsafe { ioctl(f.as_raw_fd(), 0x5326, 0) } { 1 => super::Tray::Empty, 2 => super::Tray::Open, 3 => super::Tray::Busy, _ => super::Tray::Disc }) }
pub fn open_disc(p: &Path) -> std::io::Result<File> { File::open(p) }
pub fn open_tray(p: &Path) { use std::os::fd::AsRawFd; if let Ok(f) = drive(p) { unsafe { ioctl(f.as_raw_fd(), 0x5309, 0); } } }
/// On file systems that can, a file is taken over without being written a second time.
pub fn share(from: &File, to: &File) -> bool { use std::os::fd::AsRawFd; unsafe { ioctl(to.as_raw_fd(), 0x40049409, from.as_raw_fd()) == 0 } }
pub fn disc_gone(e: &std::io::Error) -> bool { matches!(e.raw_os_error(), Some(123 | 19 | 6)) }
pub fn drive_full(e: &std::io::Error) -> bool { e.raw_os_error() == Some(28) }
/// What this socket sends goes before the downloads of the house: Wi-Fi cards and many routers look at that mark.
pub fn hurry_messages(s: &std::net::UdpSocket) { unsafe extern "C" { fn setsockopt(s: c_int, level: c_int, what: c_int, v: *const c_int, n: u32) -> c_int; } let v = 0xb8; unsafe { setsockopt(std::os::fd::AsRawFd::as_raw_fd(s), 0, 1, &v, 4); } }
/// The router's address on the house's network.
pub fn gateway() -> Option<std::net::Ipv4Addr> { read_gateway(&std::fs::read_to_string("/proc/net/route").ok()?) }
fn read_gateway(t: &str) -> Option<std::net::Ipv4Addr> { t.lines().skip(1).filter_map(|l| { let w: Vec<&str> = l.split_whitespace().collect(); if w.len() < 8 || w[1] != "00000000" || w[7] != "00000000" { return None; } let g = u32::from_str_radix(w[2], 16).ok()?; (g != 0).then(|| (w[6].parse::<u32>().unwrap_or(0), std::net::Ipv4Addr::from(g.to_le_bytes()))) }).min_by_key(|r| r.0).map(|r| r.1) }
pub fn may_run(p: &Path, run: bool) -> std::io::Result<()> { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(p, std::fs::Permissions::from_mode(if run { 0o755 } else { 0o644 })).or_else(|e| if !run || std::fs::metadata(p)?.permissions().mode() & 0o100 != 0 { Ok(()) } else { Err(e) }) } // exFAT and NTFS have one answer for all their files
/// The kind of drive a file is on, from what the kernel says of it.
/// Memory that programs may still ask for, in bytes.
pub fn free_memory() -> u64 { std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.trim().split(' ').next()?.parse::<u64>().ok())).unwrap_or(0) << 10 }
pub fn storage(p: &Path) -> Storage { let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default(); device(&read("/proc/self/mountinfo"), p).map_or(Storage::Unknown, |d| kind(&d)) }
/// The connection of the USB drive that holds this file. A drive made for USB 3 says version 2.10 when it finds itself on a USB 2 socket.
pub fn usb_link(p: &Path) -> Option<crate::core::storage::Link> {
    let d = device(&std::fs::read_to_string("/proc/self/mountinfo").ok()?, p)?; let at = Path::new("/sys/class/block").join(d.canonicalize().ok()?.file_name()?).canonicalize().ok()?; link(&at)
}
fn link(at: &Path) -> Option<crate::core::storage::Link> {
    if !at.to_string_lossy().contains("/usb") { return None; } let d = at.ancestors().find(|a| a.join("speed").exists() && a.join("bcdDevice").exists())?; let read = |n: &str| std::fs::read_to_string(d.join(n)).unwrap_or_default().trim().to_string();
    let megabits = read("speed").parse::<f32>().ok()? as u32; Some(crate::core::storage::Link { megabits, held_back: megabits <= 480 && read("version").parse::<f32>().unwrap_or(0.0) > 2.05 })
}
/// Leaves to others the memory that the system fills with this part of a file.
pub fn forget(f: &File, at: u64, n: usize) { unsafe extern "C" { fn posix_fadvise(fd: c_int, at: i64, n: i64, how: c_int) -> c_int; } unsafe { posix_fadvise(std::os::fd::AsRawFd::as_raw_fd(f), at as i64, n as i64, 4); } }
/// Asks for the whole room of a file before it is written, so that the drive keeps it in one piece. Drives that cannot do without it.
pub fn whole_room(f: &File, size: u64) { unsafe extern "C" { fn fallocate(fd: c_int, mode: c_int, at: i64, n: i64) -> c_int; } unsafe { fallocate(std::os::fd::AsRawFd::as_raw_fd(f), 1, 0, size as i64); } } // 1: the file keeps its length
/// The device that holds this file: the last mounted of the longest places above it. (The number of the file itself does not say it with btrfs.)
fn device(mounts: &str, p: &Path) -> Option<PathBuf> {
    let plain = |t: &str| t.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\"); let mut best: Option<(usize, String)> = None;
    for l in mounts.lines() { let Some((a, b)) = l.split_once(" - ") else { continue }; let (Some(at), Some(from)) = (a.split(' ').nth(4), b.split(' ').nth(1)) else { continue }; let at = plain(at); let n = Path::new(&at).components().count(); if p.starts_with(&at) && best.as_ref().is_none_or(|b| n >= b.0) { best = Some((n, plain(from))); } }
    best.map(|b| b.1).filter(|d| d.starts_with("/dev/")).map(PathBuf::from)
}
fn kind(d: &Path) -> Storage {
    let mut name = d.canonicalize().unwrap_or(d.into()).file_name().unwrap_or_default().to_string_lossy().into_owned(); // /dev/mapper/… is a link to dm-…
    for _ in 0..8 { let Ok(mut under) = std::fs::read_dir(format!("/sys/class/block/{name}/slaves")) else { break }; let Some(Ok(u)) = under.next() else { break }; name = u.file_name().to_string_lossy().into_owned(); } // encrypted or gathered: what is under
    let Ok(at) = Path::new("/sys/class/block").join(&name).canonicalize() else { return Storage::Unknown }; let turns = [at.as_path(), at.parent().unwrap_or(&at)].iter().find_map(|a| std::fs::read_to_string(a.join("queue/rotational")).ok()); let way = at.to_string_lossy();
    if name.starts_with("mmcblk") { return if std::fs::read_to_string(at.join("device/type")).or_else(|_| std::fs::read_to_string(at.join("../device/type"))).is_ok_and(|t| t.trim() == "SD") { Storage::Card } else { Storage::Ssd }; } // the others are soldered inside
    match turns.as_deref().map(str::trim) { _ if way.contains("/nvme/") || name.starts_with("nvme") => Storage::Nvme, Some("1") => Storage::Hard, _ if way.contains("/usb") => Storage::Usb, Some("0") if way.contains("/ata") => Storage::Sata, Some("0") => Storage::Ssd, _ => Storage::Unknown }
}
