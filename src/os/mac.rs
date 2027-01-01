//! macOS. The program is made for Intel processors; an Apple one runs it through Rosetta 2.
use crate::core::locks::Hold;
#[path = "mac/film.rs"] pub mod film;
#[path = "mac/metal.rs"] pub mod metal;
#[path = "mac/objc.rs"] pub mod objc;
#[path = "mac/old.rs"] pub mod old;
#[path = "mac/pads.rs"] pub mod pads;
#[path = "mac/rate.rs"] pub mod rate;
#[path = "mac/scaler.rs"] pub mod scaler;
#[path = "mac/setup.rs"] pub mod setup;
#[path = "mac/sound.rs"] pub mod sound;
#[path = "mac/window.rs"] pub mod window;
use super::{ENDING, Tray, told};
use crate::core::storage::Storage;
use crate::{class, msg};
use objc::{Id, NIL, Pool, constant, drop_it, each, framework, keep, read};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::null_mut;
use std::sync::{Mutex, OnceLock, atomic::Ordering::Relaxed};
unsafe extern "C" {
    fn mmap(a: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn munmap(a: *mut c_void, n: usize) -> c_int;
    fn shm_open(name: *const c_char, flags: c_int, ...) -> c_int;
    fn shm_unlink(name: *const c_char) -> c_int;
    fn ftruncate(fd: c_int, n: i64) -> c_int;
    fn close(fd: c_int) -> c_int;
    fn setpriority(which: c_int, who: u32, to: c_int) -> c_int;
    fn pthread_setname_np(name: *const c_char) -> c_int;
    fn pthread_set_qos_class_self_np(class: u32, below: c_int) -> c_int;
    fn sysctlbyname(n: *const c_char, to: *mut c_void, size: *mut usize, new: *const c_void, ns: usize) -> c_int;
}
const FAILED: *mut c_void = !0usize as *mut c_void;
/// Also asks for the fast cores: the slow ones of an Apple processor cannot follow.
/// This program, and those it starts, let the others go first.
pub fn patient() { unsafe { setpriority(0, 0, 10); } }
/// `name_thread` already asks for the best there is.
pub fn hurry() {}
pub fn name_thread(name: &str) { let n = CString::new(name).unwrap_or_default(); unsafe { pthread_setname_np(n.as_ptr()); pthread_set_qos_class_self_np(0x21, 0); } }
/// Zeroed memory that costs nothing until it is touched; null when the system refuses.
pub fn reserve(bytes: usize, exec: bool) -> *mut u8 { let m = unsafe { mmap(null_mut(), bytes, 3 | if exec { 4 } else { 0 }, 2 | 0x1000 | 0x40, -1, 0) }; if m == FAILED { null_mut() } else { m.cast() } } // private, anonymous, no reserve
pub fn release(p: *mut u8, bytes: usize) { unsafe { munmap(p.cast(), bytes); } }
/// The same memory seen twice in a row; null when the system refuses.
pub fn reserve_twice(bytes: usize) -> *mut u8 {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let name = CString::new(format!("/ps2rt-{}-{}", std::process::id(), N.fetch_add(1, Relaxed))).unwrap();
    unsafe {
        let fd = shm_open(name.as_ptr(), 0x0a02, 0o600 as c_int); if fd < 0 { return null_mut(); } shm_unlink(name.as_ptr()); let mut p = null_mut(); // read and write, new
        if ftruncate(fd, bytes as i64) == 0 { let m = mmap(p, bytes * 2, 0, 2 | 0x1000, -1, 0); if m != FAILED && (0..2).all(|i| mmap(m.byte_add(bytes * i), bytes, 3, 1 | 16, fd, 0) != FAILED) { p = m; } } close(fd); p.cast()
    }
}
pub fn release_twice(p: *mut u8, bytes: usize) { release(p, bytes * 2); }
/// The kind of drive a file is on, as the system's own tool describes it.
/// Memory that programs may still ask for, in bytes: the system does not say it simply, half of the whole is a prudent answer.
pub fn free_memory() -> u64 { told_by(c"hw.memsize").and_then(|b| Some(u64::from_ne_bytes(b.get(..8)?.try_into().ok()?))).unwrap_or(0) / 2 }
/// Asks for the whole room of a file before it is written, so that the drive keeps it in one piece. Drives that cannot do without it.
pub fn whole_room(f: &std::fs::File, size: u64) {
    #[repr(C)] struct Store { flags: u32, from: c_int, at: i64, n: i64, got: i64 } unsafe extern "C" { fn fcntl(fd: c_int, what: c_int, ...) -> c_int; } let fd = std::os::fd::AsRawFd::as_raw_fd(f);
    for flags in [2 | 4, 4] { let mut s = Store { flags, from: 3, at: 0, n: size as i64, got: 0 }; if unsafe { fcntl(fd, 42, &raw mut s) } != -1 { return; } } // F_PREALLOCATE: in one piece, or else as it can; all or nothing
}
pub fn storage(p: &Path) -> Storage {
    let said = |c: &str, a: &[&std::ffi::OsStr]| Command::new(c).args(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let d = said("/bin/df", &["-P".as_ref(), p.as_os_str()]); let Some(d) = d.lines().nth(1).and_then(|l| l.split(' ').next()).filter(|d| d.starts_with("/dev/")) else { return Storage::Unknown }; drive(&said("/usr/sbin/diskutil", &["info".as_ref(), d.as_ref()]))
}
fn drive(t: &str) -> Storage {
    let of = |n: &str| t.lines().find_map(|l| { let (a, b) = l.split_once(':')?; (a.trim() == n).then(|| b.trim()) }).unwrap_or(""); let way = of("Protocol");
    if way.contains("Secure Digital") { return Storage::Card; } if way == "USB" && of("Solid State") != "No" { return Storage::Usb; } match of("Solid State") { "Yes" if way.contains("PCI") || way.contains("Apple Fabric") || way.contains("NVMe") => Storage::Nvme, "Yes" if way == "SATA" => Storage::Sata, "Yes" => Storage::Ssd, "No" => Storage::Hard, _ => Storage::Unknown }
}
pub fn usb_link(_: &Path) -> Option<crate::core::storage::Link> { None }
pub fn forget(_: &File, _: u64, _: usize) {}
/// A file as memory, to be read only.
pub fn view(f: &File, bytes: usize) -> *const u8 { use std::os::fd::AsRawFd; let m = unsafe { mmap(null_mut(), bytes, 1, 2, f.as_raw_fd(), 0) }; if m == FAILED { std::ptr::null() } else { m.cast() } }
pub fn close_view(p: *const u8, bytes: usize) { release(p.cast_mut(), bytes); }
/// A disc is read in whole sectors only.
pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt; const S: u64 = 2048; let e = match f.read_exact_at(b, at) { Err(e) if e.raw_os_error() == Some(22) && (at % S != 0 || !(b.len() as u64).is_multiple_of(S)) => e, r => return r };
    let from = at / S * S; let n = (at + b.len() as u64).next_multiple_of(S) - from; if n > 32 << 20 { return Err(e); } let mut all = vec![0; n as usize]; f.read_exact_at(&mut all, from)?; let skip = (at - from) as usize; b.copy_from_slice(&all[skip..skip + b.len()]); Ok(())
}
pub fn write_at(f: &File, b: &[u8], at: u64) -> std::io::Result<()> { std::os::unix::fs::FileExt::write_all_at(f, b, at) }
/// The system sees to it by itself.
pub fn wide_pages(_: *mut u8, _: usize) {}
/// Gives the system back what was freed and is still kept in reserve.
pub fn give_back() { unsafe extern "C" { fn malloc_zone_pressure_relief(zone: *mut c_void, goal: usize) -> usize; } unsafe { malloc_zone_pressure_relief(null_mut(), 0); } }
unsafe extern "C" { fn __ulock_wait(how: u32, p: *mut c_void, old: u64, us: u32) -> c_int; fn __ulock_wake(how: u32, p: *mut c_void, v: u64) -> c_int; }
/// Sleeps while this number is `old`; woken by `wake`, sometimes for nothing.
pub fn wait_while(p: *mut u32, old: u32) { unsafe { __ulock_wait(0x0100_0001, p.cast(), old as u64, 0); } } // compare and wait, errors returned
pub fn wake(p: *mut u32) { unsafe { __ulock_wake(0x0100_0101, p.cast(), 0); } } // all of them
unsafe extern "C" { fn __register_frame(p: *const c_void); fn __deregister_frame(p: *const c_void); }
/// How the system finds its way out of generated code when an error passes through it.
pub struct Unwind(Box<[u8]>, usize);
impl Unwind {
    /// The whole area runs with one frame: `locals` bytes, the six saved registers, the return address. DWARF call frame information; the
    /// library here wants the description of the function itself, which points back to the common part.
    pub fn new(code: *mut u8, size: usize, locals: i32) -> Unwind {
        let mut u: Vec<u8> = vec![]; let frame = locals + 48 + 8;
        let close = |u: &mut Vec<u8>, at: usize| { while (u.len() - at - 4) % 8 != 4 { u.push(0); } let n = (u.len() - at - 4) as u32; u[at..at + 4].copy_from_slice(&n.to_le_bytes()); };
        u.extend([0u8; 8]); u.extend([1, 0, 1, 0x78, 16]); // version, no augmentation, factors 1 and -8, return address 16
        u.extend([0x0c, 7, (frame & 0x7f) as u8 | 0x80, (frame >> 7) as u8, 0x80 | 16, 1]); // frame address = rsp + frame; return address just below
        for (i, r) in [6u8, 3, 12, 13, 14, 15].into_iter().enumerate() { u.extend([0x80 | r, i as u8 + 2]); }
        close(&mut u, 0);
        let fde = u.len(); u.extend([0; 4]); u.extend((fde as u32 + 4).to_le_bytes()); u.extend((code as u64).to_le_bytes()); u.extend((size as u64).to_le_bytes()); close(&mut u, fde);
        u.extend([0; 4]); let u = u.into_boxed_slice(); unsafe { __register_frame(u.as_ptr().add(fde).cast()); } Unwind(u, fde)
    }
}
impl Drop for Unwind { fn drop(&mut self) { unsafe { __deregister_frame(self.0.as_ptr().add(self.1).cast()); } } }
unsafe extern "C" { fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void; fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void; }
/// What stands for Vulkan's library: ours (metal.rs).
const OURS: usize = 1;
/// Opens a shared library of the system; `None` when it is not installed.
pub fn open_library(names: &[&CStr]) -> Option<*mut c_void> { if names == VULKAN { return Some(OURS as *mut c_void); } names.iter().map(|n| unsafe { dlopen(n.as_ptr(), 2) }).find(|l| !l.is_null()) } // RTLD_NOW
pub fn library_symbol(lib: *mut c_void, name: &str) -> Option<*mut c_void> { if lib as usize == OURS { return metal::function(name); } let n = CString::new(name).ok()?; let p = unsafe { dlsym(lib, n.as_ptr()) }; (!p.is_null()).then_some(p) }
pub const VULKAN: &[&CStr] = &[c"Metal"];
/// How Vulkan draws in a window here: its extension, its function, the number of its order.
pub fn surface(_: Option<crate::video::window::Place>) -> (&'static CStr, &'static CStr, i32) { (c"VK_EXT_metal_surface", c"vkCreateMetalSurface", 0) }
unsafe extern "C" { fn clock_gettime_nsec_np(clock: c_int) -> u64; fn mach_wait_until(at: u64) -> c_int; fn mach_absolute_time() -> u64; fn mach_timebase_info(t: *mut [u32; 2]) -> c_int; }
/// Nanoseconds of the steady clock.
pub fn now() -> i64 { unsafe { clock_gettime_nsec_np(8) as i64 } }
/// Sleeps until that moment of the steady clock. The system wakes us a little late: the last moment is waited for awake.
pub fn sleep_until(at: i64) {
    const EARLY: i64 = 150_000; static BASE: OnceLock<[u32; 2]> = OnceLock::new(); let [n, d] = *BASE.get_or_init(|| { let mut t = [1, 1]; unsafe { mach_timebase_info(&mut t); } t });
    let left = at - now() - EARLY; if left > 0 { unsafe { mach_wait_until(mach_absolute_time() + (left as u128 * d as u128 / n.max(1) as u128) as u64); } } while now() < at { std::hint::spin_loop(); }
}
fn own(variable: &str, usual: &str) -> PathBuf { told(variable).unwrap_or_else(|| super::home().join(usual)) }
pub fn config() -> PathBuf { own("XDG_CONFIG_HOME", "Library/Application Support").join("ps2rt") }
pub fn data() -> PathBuf { own("XDG_DATA_HOME", "Library/Application Support").join("ps2rt") }
pub fn cache() -> PathBuf { own("XDG_CACHE_HOME", "Library/Caches") }
/// Are two folders on the same drive, so that a file passes from one to the other without being written again?
pub fn same_drive(a: &Path, b: &Path) -> bool { use std::os::unix::fs::MetadataExt; let of = |p: &Path| std::fs::metadata(p).ok().map(|m| m.dev()); of(a).is_some_and(|a| of(b) == Some(a)) }
unsafe extern "C" { #[link_name = "statfs$INODE64"] fn statfs(path: *const c_char, to: *mut [u64; 512]) -> c_int; fn access(path: *const c_char, how: c_int) -> c_int; fn kill(p: c_int, signal: c_int) -> c_int; fn signal(n: c_int, f: extern "C" fn(c_int)) -> usize; }
fn c_path(p: &Path) -> CString { CString::new(p.as_os_str().as_encoded_bytes()).unwrap_or_default() }
/// Bytes free where this folder is.
pub fn room(p: &Path) -> u64 { let mut r = [0u64; 512]; if unsafe { statfs(c_path(p).as_ptr(), &mut r) } != 0 { return 0; } (r[0] & 0xffff_ffff) * r[3] } // block size (32 bits), all, free, free for us
/// May files be made in this folder?
/// The player's own drive, then those that are plugged in.
pub fn volumes() -> Vec<crate::installer::disks::Volume> {
    let mut v: Vec<crate::installer::disks::Volume> = vec![]; for p in std::iter::once(super::home()).chain(roots()) {
        let mut r = [0u64; 512]; if unsafe { statfs(c_path(&p).as_ptr(), &mut r) } != 0 { continue; } let flags = r[8] as u32; let format = text_at(&r, 72, 16); let key = text_at(&r, 1112, 1024); if flags & 0x1000 == 0 || v.iter().any(|v| v.key == key) || p != super::home() && p.canonicalize().is_ok_and(|c| c == Path::new("/")) { continue; } // only those of this computer; the system's own is a link there
        let name = if v.is_empty() { roots().into_iter().find(|p| p.canonicalize().is_ok_and(|c| c == Path::new("/"))).unwrap_or_default() } else { p.clone() }; v.push(crate::installer::disks::Volume { key, name: name.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()), format, total: (r[0] & 0xffff_ffff) * r[1], locked: flags & 1 != 0, at: p });
    } v
}
fn text_at(r: &[u64; 512], from: usize, n: usize) -> String { let b: Vec<u8> = r.iter().flat_map(|v| v.to_le_bytes()).skip(from).take(n).take_while(|c| *c != 0).collect(); String::from_utf8_lossy(&b).into_owned() }
pub fn volume_key(p: &Path) -> String { let mut r = [0u64; 512]; if unsafe { statfs(c_path(p).as_ptr(), &mut r) } != 0 { return String::new(); } text_at(&r, 1112, 1024) }
/// Can this drive hold files of more than four gigabytes? FAT32 cannot. (The name of its kind is at byte 72.)
pub fn large_files(p: &Path) -> bool { let mut r = [0u64; 512]; unsafe { statfs(c_path(p).as_ptr(), &mut r) != 0 || &r[9].to_le_bytes()[..6] != b"msdos\0" } }
pub fn writable(p: &Path) -> bool { unsafe { access(c_path(p).as_ptr(), 3) == 0 } }
/// Starts a program that lives on without this one, and whose own helpers stop with it.
pub fn apart(c: &mut Command) -> &mut Command { std::os::unix::process::CommandExt::process_group(c, 0) }
pub fn stop_all(p: &mut std::process::Child) { unsafe { kill(-(p.id() as i32), 15); } }
/// A program without a window of its own.
pub fn quiet(c: &mut Command) -> &mut Command { c }
extern "C" fn end(_: c_int) { ENDING.store(true, Relaxed); }
/// From now on a request to stop (Ctrl+C, end of the session) is only noted, so that the program tidies up first.
pub fn heed_the_end() { for n in [1, 2, 15] { unsafe { signal(n, end); } } }
fn script(lines: &[&str], args: &[&str]) -> Command { let mut c = Command::new("/usr/bin/osascript"); for l in lines { c.args(["-e", l]); } c.args(args).stdin(Stdio::null()); c }
/// The desktop's own window to choose a folder: Ok(None) when the player gives up, Err when there is no such window.
pub fn choose_folder(title: &str, from: &Path) -> Result<Option<PathBuf>, ()> {
    let near = from.ancestors().find(|p| p.is_dir()).unwrap_or(Path::new("/")).to_string_lossy().into_owned();
    let o = script(&["on run a", "activate", "return POSIX path of (choose folder with prompt (item 1 of a) default location (POSIX file (item 2 of a)))", "end run"], &[title, &near]).output().map_err(|_| ())?;
    if o.status.success() { let t = String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string(); return Ok((!t.is_empty()).then(|| t.into())); } if String::from_utf8_lossy(&o.stderr).contains("-128") { Ok(None) } else { Err(()) }
}
/// Where the drives begin.
pub fn roots() -> Vec<PathBuf> { let mut v: Vec<PathBuf> = std::fs::read_dir("/Volumes").into_iter().flatten().flatten().map(|e| e.path()).collect(); v.sort(); v }
pub fn open_page(address: &str) { let _ = Command::new("/usr/bin/open").arg(address).status(); }
/// What went wrong, where the player sees it.
pub fn alert(t: &str) { let _ = script(&["on run a", "activate", "display alert \"Jak X\" message (item 1 of a) as critical", "end run"], &[t]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
/// A text the system keeps under this name.
fn told_by(n: &CStr) -> Option<Vec<u8>> { let mut b = vec![0u8; 256]; let mut s = b.len(); (unsafe { sysctlbyname(n.as_ptr(), b.as_mut_ptr().cast(), &mut s, std::ptr::null(), 0) } == 0).then(|| { b.truncate(s); b }) }
fn words_of(n: &CStr) -> String { told_by(n).map(|b| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string()).unwrap_or_default() }
/// Is this an Apple processor, which runs the program through Rosetta?
pub fn translated() -> bool { told_by(c"sysctl.proc_translated").is_some_and(|b| b.first() == Some(&1)) }
/// The processor's name. Under Rosetta it pretends to be another; the graphics processor, on the same chip, says the real one.
pub fn chip() -> String { let n = words_of(c"machdep.cpu.brand_string"); if translated() && !n.starts_with("Apple") { metal::metal().map_or(n, |m| m.name()) } else { n } }
/// Rosetta knows the instructions the console's translated programs use (AVX) from macOS 15 on. True: the program can run here.
pub fn able() -> bool { !translated() || words_of(c"kern.osrelease").split('.').next().and_then(|v| v.parse::<u32>().ok()).is_none_or(|v| v >= 24) }
// --- the disc drives, through the system's service for burners (DiscRecording), which also tells of plain readers
crate::library!(Discs [c"/System/Library/Frameworks/DiscRecording.framework/DiscRecording"] { fn DRCopyDeviceArray() -> Id; fn DRDeviceCopyInfo(Id) -> Id; fn DRDeviceCopyStatus(Id) -> Id; fn DRDeviceOpenTray(Id) -> c_int; });
fn discs() -> Option<(&'static Discs, Id)> { static D: OnceLock<Option<(Discs, usize)>> = OnceLock::new(); D.get_or_init(|| { let l = framework("DiscRecording"); framework("Foundation"); if l.is_null() { return None; } Some((Discs::of(l)?, l as usize)) }).as_ref().map(|d| (&d.0, d.1 as Id)) }
const NAME: &str = "/dev/drive-";
/// What the service says of a drive: None, it is gone.
fn device<T>(p: &Path, f: impl FnOnce(&Discs, Id, Id) -> T) -> Option<T> { let i: usize = p.to_str()?.strip_prefix(NAME)?.parse().ok()?; let (d, lib) = discs()?; let _p = Pool::new(); let l = unsafe { (d.DRCopyDeviceArray)() }; let r = each(l).get(i).map(|o| f(d, lib, *o)); drop_it(l); r }
fn of(d: Id, lib: Id, key: &str) -> Id { let k = constant(lib, key); if d.is_null() || k.is_null() { NIL } else { msg!(d, "objectForKey:", Id = k => Id) } }
fn yes(v: Id) -> bool { !v.is_null() && msg!(v, "boolValue" => i8) != 0 }
/// The drives have no lasting name in /dev here, only the disc inside has: they are numbered.
/// What kind of Mac this is (`body`): the recent ones no longer say it in their name, but only laptops have a battery.
pub fn plate() -> crate::body::Plate { let model = words_of(c"hw.model"); let battery = model.starts_with("MacBook") || std::process::Command::new("/usr/sbin/ioreg").args(["-rc", "AppleSmartBattery"]).output().is_ok_and(|o| !o.stdout.is_empty()); crate::body::Plate { product: if battery { "MacBook" } else { "Mac" }.into(), chassis: if battery { 9 } else { 3 }, battery, ..Default::default() } }
pub fn drives() -> Vec<PathBuf> { let Some((d, _)) = discs() else { return vec![] }; let _p = Pool::new(); let l = unsafe { (d.DRCopyDeviceArray)() }; let n = each(l).len(); drop_it(l); (0..n).map(|i| format!("{NAME}{i}").into()).collect() }
pub fn drive_name(p: &Path) -> String {
    device(p, |d, lib, o| { let i = unsafe { (d.DRDeviceCopyInfo)(o) }; let t = format!("{} {}", read(of(i, lib, "kDRDeviceVendorNameKey")).trim(), read(of(i, lib, "kDRDeviceProductNameKey")).trim()); drop_it(i); t.trim().to_string() }).filter(|t| !t.is_empty()).unwrap_or_else(|| p.display().to_string())
}
/// A drive, not a file.
pub fn is_drive(p: &Path) -> bool { p.starts_with("/dev") }
/// The state of a drive, and the name of its disc in /dev.
fn state(p: &Path) -> Option<(Tray, String)> {
    device(p, |d, lib, o| {
        let s = unsafe { (d.DRDeviceCopyStatus)(o) }; let is = |v: Id, k: &str| { let k = constant(lib, k); !v.is_null() && !k.is_null() && msg!(v, "isEqualToString:", Id = k => i8) != 0 }; let media = of(s, lib, "kDRDeviceMediaStateKey"); let name = read(of(of(s, lib, "kDRDeviceMediaInfoKey"), lib, "kDRDeviceMediaBSDNameKey"));
        let t = if yes(of(s, lib, "kDRDeviceIsTrayOpenKey")) { Tray::Open } else if is(media, "kDRDeviceMediaStateMediaPresent") && !name.is_empty() { Tray::Disc } else if is(media, "kDRDeviceMediaStateNone") { Tray::Empty } else { Tray::Busy }; drop_it(s); (t, name)
    })
}
fn gone() -> std::io::Error { std::io::Error::from_raw_os_error(6) }
pub fn tray(p: &Path) -> std::io::Result<Tray> { if p.starts_with("/dev") && !p.to_string_lossy().starts_with(NAME) { return if p.exists() { Ok(Tray::Disc) } else { Err(gone()) }; } state(p).map(|s| s.0).ok_or_else(gone) }
/// The disc last opened with the player's leave, and whether the leave was refused: asked once per disc.
static OPENED: Mutex<Option<(String, Option<File>)>> = Mutex::new(None);
pub fn open_disc(p: &Path) -> std::io::Result<File> {
    let name = if p.to_string_lossy().starts_with(NAME) { state(p).filter(|s| s.0 == Tray::Disc).map(|s| s.1).ok_or_else(gone)? } else { p.file_name().unwrap_or_default().to_string_lossy().trim_start_matches("rdisk").trim_start_matches("disk").to_string() }; let number = name.trim_start_matches("/dev/").trim_start_matches("disk");
    let raw = format!("/dev/rdisk{number}"); let e = match File::open(&raw) { Err(e) if e.raw_os_error() == Some(16) => { let _ = Command::new("/usr/sbin/diskutil").args(["unmountDisk", &format!("/dev/disk{number}")]).stdout(Stdio::null()).stderr(Stdio::null()).status(); match File::open(&raw) { Err(e) => e, f => return f } } Err(e) => e, f => return f };
    if e.kind() != std::io::ErrorKind::PermissionDenied { return Err(e); } let mut last = OPENED.hold(); if last.as_ref().is_none_or(|l| l.0 != raw || l.1.as_ref().is_some_and(|f| read_at(f, &mut [0; 2048], 16 * 2048).is_err())) { *last = Some((raw.clone(), with_leave(&raw))); }
    match &last.as_ref().unwrap().1 { Some(f) => f.try_clone(), None => Err(e) }
}
/// The system's own window asks for the player's password, opens the file and hands it over; the password stays there.
fn with_leave(path: &str) -> Option<File> {
    use std::os::{fd::{AsRawFd, FromRawFd, OwnedFd}, unix::net::UnixStream}; #[repr(C)] struct Part { p: *mut u8, n: usize } #[repr(C)] struct Head { name: *mut c_void, names: u32, parts: *mut Part, count: c_int, more: *mut u32, bytes: u32, flags: c_int } unsafe extern "C" { fn recvmsg(fd: c_int, h: *mut Head, flags: c_int) -> isize; }
    let (mine, its) = UnixStream::pair().ok()?; let mut c = Command::new("/usr/libexec/authopen").args(["-stdoutpipe", path]).stdin(Stdio::null()).stdout(OwnedFd::from(its)).stderr(Stdio::null()).spawn().ok()?;
    let mut b = [0u8; 64]; let mut part = Part { p: b.as_mut_ptr(), n: b.len() }; let mut more = [0u32; 16]; let mut h = Head { name: null_mut(), names: 0, parts: &mut part, count: 1, more: more.as_mut_ptr(), bytes: 64, flags: 0 };
    let n = unsafe { recvmsg(mine.as_raw_fd(), &mut h, 0) }; let ok = c.wait().is_ok_and(|s| s.success()); if n < 0 || h.bytes < 16 || more[1] != 0xffff || more[2] != 1 { return None; } let f = unsafe { File::from_raw_fd(more[3] as c_int) }; ok.then_some(f)
}
/// A disc that the system shows on the desktop is put away first.
pub fn open_tray(p: &Path) { let disc = state(p).map(|s| s.1).filter(|n| !n.is_empty()); if let Some(n) = disc && Command::new("/usr/sbin/diskutil").args(["eject", n.trim_start_matches("/dev/")]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) { return; } device(p, |d, _, o| unsafe { (d.DRDeviceOpenTray)(o); }); }
pub fn share(_: &File, _: &File) -> bool { false }
pub fn disc_gone(e: &std::io::Error) -> bool { matches!(e.raw_os_error(), Some(6 | 19)) }
pub fn drive_full(e: &std::io::Error) -> bool { e.raw_os_error() == Some(28) }
/// What this socket sends goes before the downloads of the house: Wi-Fi cards and many routers look at that mark.
pub fn hurry_messages(s: &std::net::UdpSocket) { unsafe extern "C" { fn setsockopt(s: c_int, level: c_int, what: c_int, v: *const c_int, n: u32) -> c_int; } let v = 0xb8; unsafe { setsockopt(std::os::fd::AsRawFd::as_raw_fd(s), 0, 3, &v, 4); } }
/// The router's address on the house's network.
pub fn gateway() -> Option<std::net::Ipv4Addr> { read_gateway(&String::from_utf8_lossy(&Command::new("/sbin/route").args(["-n", "get", "default"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?.stdout)) }
fn read_gateway(t: &str) -> Option<std::net::Ipv4Addr> { t.lines().find_map(|l| l.trim().strip_prefix("gateway:"))?.trim().parse().ok() }
pub fn may_run(p: &Path, run: bool) -> std::io::Result<()> { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(p, std::fs::Permissions::from_mode(if run { 0o755 } else { 0o644 })).or_else(|e| if !run || std::fs::metadata(p)?.permissions().mode() & 0o100 != 0 { Ok(()) } else { Err(e) }) } // exFAT and NTFS have one answer for all their files
/// While the game runs the system neither slows it down nor puts the screen to sleep.
pub fn stay_awake() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { framework("Foundation"); let _p = Pool::new(); let i = msg!(class!("NSProcessInfo"), "processInfo" => Id); keep(msg!(i, "beginActivityWithOptions:reason:", u64 = 0xff_00ff_ffff | 1 << 40, Id = objc::text("game") => Id)); }); }
