//! Windows 10 and 11.
use super::{ENDING, Tray, told};
use crate::core::storage::Storage;
use std::ffi::{CStr, CString, c_void};
use std::fs::File;
use std::os::windows::{ffi::OsStrExt, fs::{FileExt, OpenOptionsExt}, io::AsRawHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering::Relaxed;
#[path = "windows/com.rs"] pub mod com;
#[path = "windows/pads.rs"] pub mod pads;
#[path = "windows/rate.rs"] pub mod rate;
#[path = "windows/setup.rs"] pub mod setup;
#[cfg_attr(not(target_arch = "x86"), path = "windows/sound.rs")] #[cfg_attr(target_arch = "x86", path = "windows/wave.rs")]
pub mod sound;
#[path = "windows/window.rs"] pub mod window;
#[cfg(target_arch = "x86")] #[path = "windows/ancient.rs"] pub mod ancient;
pub type Handle = *mut c_void;
pub const INVALID: Handle = !0usize as Handle;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualAlloc(at: *mut c_void, n: usize, how: u32, protect: u32) -> *mut c_void;
    fn VirtualFree(at: *mut c_void, n: usize, how: u32) -> i32;
    fn CreateFileMappingW(f: Handle, a: *const c_void, protect: u32, high: u32, low: u32, name: *const u16) -> Handle;
    fn MapViewOfFileEx(m: Handle, access: u32, high: u32, low: u32, n: usize, at: *mut c_void) -> *mut c_void;
    fn UnmapViewOfFile(at: *const c_void) -> i32;
    pub fn CloseHandle(h: Handle) -> i32;
    fn LoadLibraryA(n: *const i8) -> Handle;
    fn GetProcAddress(l: Handle, n: *const i8) -> *mut c_void;
    fn GetCurrentThread() -> Handle;
    fn GetCurrentProcess() -> Handle;
    fn SetPriorityClass(p: Handle, to: u32) -> i32;
    fn SetThreadPriority(t: Handle, to: i32) -> i32;
    #[cfg(target_arch = "x86_64")]
    fn RtlAddFunctionTable(t: *const [u32; 3], n: u32, base: u64) -> u8;
    #[cfg(target_arch = "x86_64")]
    fn RtlDeleteFunctionTable(t: *const [u32; 3]) -> u8;
    fn QueryPerformanceCounter(v: *mut i64) -> i32;
    fn QueryPerformanceFrequency(v: *mut i64) -> i32;
    fn CreateWaitableTimerExW(a: *const c_void, name: *const u16, flags: u32, access: u32) -> Handle;
    fn SetWaitableTimer(t: Handle, due: *const i64, period: i32, f: *const c_void, arg: *const c_void, resume: i32) -> i32;
    pub fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn GetDiskFreeSpaceExW(p: *const u16, free: *mut u64, all: *mut u64, whole: *mut u64) -> i32;
    fn GetVolumePathNameW(p: *const u16, to: *mut u16, n: u32) -> i32;
    fn SetConsoleCtrlHandler(f: extern "system" fn(u32) -> i32, add: i32) -> i32;
    fn GetLogicalDrives() -> u32; fn SetErrorMode(m: u32) -> u32;
    fn GetDriveTypeW(p: *const u16) -> u32;
    pub fn DeviceIoControl(h: Handle, code: u32, from: *const c_void, n: u32, to: *mut c_void, m: u32, got: *mut u32, o: *mut c_void) -> i32;
}
unsafe extern "system" { fn GlobalMemoryStatusEx(m: *mut [u64; 8]) -> i32; }
#[link(name = "synchronization")]
unsafe extern "system" { fn WaitOnAddress(at: *const c_void, old: *const c_void, n: usize, ms: u32) -> i32; fn WakeByAddressAll(at: *const c_void); }
#[link(name = "user32")]
unsafe extern "system" { fn MessageBoxW(w: Handle, t: *const u16, title: *const u16, kind: u32) -> i32; }
#[link(name = "shell32")]
unsafe extern "system" { fn ShellExecuteW(w: Handle, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> isize; }
#[link(name = "iphlpapi")]
unsafe extern "system" { fn GetBestRoute(to: u32, from: u32, row: *mut [u32; 14]) -> u32; }
/// Text as Windows wants it.
pub fn wide(t: impl AsRef<std::ffi::OsStr>) -> Vec<u16> { t.as_ref().encode_wide().chain([0]).collect() }
/// This program, and those it starts, let the others go first.
pub fn patient() { unsafe { SetPriorityClass(GetCurrentProcess(), 0x4000); } }
/// This thread must never be kept waiting.
pub fn hurry() { unsafe { SetThreadPriority(GetCurrentThread(), 15); } }
pub fn name_thread(name: &str) {
    static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new(); let f = *F.get_or_init(|| open_library(&[c"kernel32.dll"]).and_then(|l| library_symbol(l, "SetThreadDescription")).map_or(0, |p| p as usize));
    if f != 0 { unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(Handle, *const u16) -> i32>(f)(GetCurrentThread(), wide(name).as_ptr()); } }
}
/// Zeroed memory that costs nothing until it is touched; null when the system refuses.
pub fn reserve(bytes: usize, exec: bool) -> *mut u8 { unsafe { VirtualAlloc(null_mut(), bytes, 0x3000, if exec { 0x40 } else { 4 }).cast() } }
pub fn release(p: *mut u8, _: usize) { unsafe { VirtualFree(p.cast(), 0, 0x8000); } }
/// The same memory seen twice in a row; null when the system refuses.
pub fn reserve_twice(bytes: usize) -> *mut u8 {
    unsafe {
        let m = CreateFileMappingW(INVALID, null(), 4, (bytes as u64 >> 32) as u32, bytes as u32, null()); if m.is_null() { return null_mut(); } let mut found = null_mut();
        for _ in 0..64 { // a free place is looked for, given back, then taken: another thread may be quicker
            let at = VirtualAlloc(null_mut(), bytes * 2, 0x2000, 1); if at.is_null() { break; } VirtualFree(at, 0, 0x8000); let a = MapViewOfFileEx(m, 0xf001f, 0, 0, bytes, at); if a.is_null() { continue; }
            if !MapViewOfFileEx(m, 0xf001f, 0, 0, bytes, at.byte_add(bytes)).is_null() { found = a; break; } UnmapViewOfFile(a);
        } CloseHandle(m); found.cast()
    }
}
pub fn release_twice(p: *mut u8, bytes: usize) { unsafe { UnmapViewOfFile(p.cast()); UnmapViewOfFile(p.add(bytes).cast()); } }
/// The kind of drive a file is on, from what its driver says: the way it is joined, and whether it has to turn.
/// Memory that programs may still ask for, in bytes.
pub fn free_memory() -> u64 { let mut m = [0u64; 8]; m[0] = 64; if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { m[2] } else { 0 } }
/// Asks for the whole room of a file before it is written, so that the drive keeps it in one piece. Drives that cannot do without it.
pub fn whole_room(f: &std::fs::File, size: u64) { unsafe extern "system" { fn SetFileInformationByHandle(f: Handle, what: i32, p: *const c_void, n: u32) -> i32; } let n = size as i64; unsafe { SetFileInformationByHandle(std::os::windows::io::AsRawHandle::as_raw_handle(f) as Handle, 5, (&raw const n).cast(), 8); } } // FileAllocationInfo
pub fn storage(p: &Path) -> Storage {
    let mut root = [0u16; 300]; if unsafe { GetVolumePathNameW(wide(p).as_ptr(), root.as_mut_ptr(), 300) } == 0 { return Storage::Unknown; } let n = root.iter().position(|&c| c == 0).unwrap_or(0); let root = String::from_utf16_lossy(&root[..n]); let root = root.trim_start_matches(r"\\?\").trim_end_matches('\\');
    let Ok(f) = std::fs::OpenOptions::new().access_mode(0).share_mode(3).open(format!(r"\\.\{root}")) else { return Storage::Unknown }; // it is only asked, not read
    let ask = |what: u32, to: &mut [u32]| { let q = [what, 0, 0]; let mut got = 0; unsafe { DeviceIoControl(f.as_raw_handle().cast(), 0x2d1400, q.as_ptr().cast(), 12, to.as_mut_ptr().cast(), size_of_val(to) as u32, &mut got, null_mut()) != 0 } };
    let (mut about, mut seek) = ([0u32; 256], [0u32; 3]); let joined = if ask(0, &mut about) { about[7] } else { 0 }; let turns = ask(7, &mut seek).then_some(seek[2] & 0xff != 0);
    match (joined, turns) { (17, _) => Storage::Nvme, (12, _) => Storage::Card, (7, t) if t != Some(true) => Storage::Usb, (_, Some(true)) => Storage::Hard, (11 | 3, Some(false)) => Storage::Sata, (_, Some(false)) => Storage::Ssd, _ => Storage::Unknown }
}
pub fn usb_link(_: &Path) -> Option<crate::core::storage::Link> { None }
pub fn forget(_: &File, _: u64, _: usize) {}
/// A file as memory, to be read only.
pub fn view(f: &File, bytes: usize) -> *const u8 { unsafe { let m = CreateFileMappingW(f.as_raw_handle().cast(), null(), 2, 0, 0, null()); if m.is_null() { return null(); } let p = MapViewOfFileEx(m, 4, 0, 0, bytes, null_mut()); CloseHandle(m); p.cast() } }
pub fn close_view(p: *const u8, _: usize) { unsafe { UnmapViewOfFile(p.cast()); } }
pub fn read_at(f: &File, b: &mut [u8], at: u64) -> std::io::Result<()> {
    let mut n = 0; while n < b.len() {
        match f.seek_read(&mut b[n..], at + n as u64) {
            Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()), Ok(k) => n += k,
            Err(e) if e.raw_os_error() == Some(87) && b.len() % 2048 != 0 => { let mut whole = vec![0; b.len().next_multiple_of(2048)]; read_at(f, &mut whole, at)?; b.copy_from_slice(&whole[..b.len()]); return Ok(()); } // a drive gives whole sectors only
            Err(e) => return Err(e),
        }
    } Ok(())
}
pub fn write_at(f: &File, mut b: &[u8], mut at: u64) -> std::io::Result<()> { while !b.is_empty() { let n = f.seek_write(b, at)?; if n == 0 { return Err(std::io::ErrorKind::WriteZero.into()); } b = &b[n..]; at += n as u64; } Ok(()) }
/// Windows keeps large pages for administrators.
pub fn wide_pages(_: *mut u8, _: usize) {}
/// This system takes back what is freed by itself.
pub fn give_back() {}
/// Sleeps while this number is `old`; woken by `wake`, sometimes for nothing.
pub fn wait_while(p: *mut u32, old: u32) { unsafe { WaitOnAddress(p.cast(), (&raw const old).cast(), 4, !0); } }
pub fn wake(p: *mut u32) { unsafe { WakeByAddressAll(p.cast()); } }
/// How the system finds its way out of generated code when an error passes through it.
#[cfg(target_arch = "x86_64")]
pub struct Unwind(Box<[u32; 3]>);
#[cfg(target_arch = "x86_64")]
impl Unwind {
    /// The whole area runs with one frame: `locals` bytes, the six saved registers, the return address. Its description must be near the code: it is written just after it, in room kept for that.
    pub fn new(code: *mut u8, size: usize, locals: i32) -> Unwind {
        let mut u = vec![1u8, 0, 7, 0, 0, ((locals / 8 - 1) as u8) << 4 | 2]; for r in [15u8, 14, 13, 12, 3, 5] { u.extend([0, r << 4]); } u.extend([0, 0]); // version 1, no beginning to speak of, seven steps: the room, then the registers, last saved first
        assert!(locals % 8 == 0 && locals <= 128); let at = size.next_multiple_of(4); unsafe { code.add(at).copy_from_nonoverlapping(u.as_ptr(), u.len()); } let t = Box::new([0, size as u32, at as u32]); unsafe { RtlAddFunctionTable(&*t, 1, code as u64); } Unwind(t)
    }
}
#[cfg(target_arch = "x86_64")]
impl Drop for Unwind { fn drop(&mut self) { unsafe { RtlDeleteFunctionTable(&*self.0); } } }
/// Opens a shared library of the system; `None` when it is not installed.
pub fn open_library(names: &[&CStr]) -> Option<*mut c_void> { names.iter().map(|n| unsafe { LoadLibraryA(n.as_ptr().cast()) }).find(|l| !l.is_null()) }
/// A function known by its place alone.
pub fn by_place(lib: *mut c_void, i: usize) -> *mut c_void { unsafe { GetProcAddress(lib, i as *const i8) } }
pub fn library_symbol(lib: *mut c_void, name: &str) -> Option<*mut c_void> { let n = CString::new(name).ok()?; let p = unsafe { GetProcAddress(lib, n.as_ptr().cast()) }; (!p.is_null()).then_some(p) }
pub const VULKAN: &[&CStr] = &[c"vulkan-1.dll"];
/// How Vulkan draws in a window here: its extension, its function, the number of its order.
pub fn surface(_: Option<crate::video::window::Place>) -> (&'static CStr, &'static CStr, i32) { (c"VK_KHR_win32_surface", c"vkCreateWin32SurfaceKHR", 1000009000) }
fn frequency() -> i64 { static F: std::sync::OnceLock<i64> = std::sync::OnceLock::new(); *F.get_or_init(|| { let mut f = 0; unsafe { QueryPerformanceFrequency(&mut f); } f.max(1) }) }
/// Nanoseconds of the steady clock.
pub fn now() -> i64 { let mut t = 0; unsafe { QueryPerformanceCounter(&mut t); } (t as i128 * 1_000_000_000 / frequency() as i128) as i64 }
thread_local! { static TIMER: Handle = unsafe { let t = CreateWaitableTimerExW(null(), null(), 2, 0x1f0003); if t.is_null() { CreateWaitableTimerExW(null(), null(), 0, 0x1f0003) } else { t } }; } // the precise kind, since Windows 10 1803
/// Sleeps until that moment of the steady clock. The system wakes up a little late: the last moments are waited for awake.
pub fn sleep_until(at: i64) {
    const LATE: i64 = 600_000; let left = at - now() - LATE; if left > 0 { TIMER.with(|t| unsafe { if !t.is_null() && SetWaitableTimer(*t, &-(left / 100), 0, null(), null(), 0) != 0 { WaitForSingleObject(*t, !0); } else { std::thread::sleep(std::time::Duration::from_nanos(left as u64)); } }); }
    while now() < at { std::hint::spin_loop(); }
}
pub fn config() -> PathBuf { told("APPDATA").unwrap_or_else(super::home).join("ps2rt") }
pub fn data() -> PathBuf { cache().join("ps2rt") }
pub fn cache() -> PathBuf { told("LOCALAPPDATA").or_else(before_vista).unwrap_or_else(std::env::temp_dir) }
/// Windows 2000 and XP have that folder too, but no variable tells it.
#[cfg(target_arch = "x86")] fn before_vista() -> Option<PathBuf> { ancient::folder(28) }
#[cfg(not(target_arch = "x86"))] fn before_vista() -> Option<PathBuf> { None }
fn volume(p: &Path) -> Vec<u16> { let mut v = vec![0u16; 300]; if unsafe { GetVolumePathNameW(wide(p).as_ptr(), v.as_mut_ptr(), 300) } == 0 { return vec![]; } v.truncate(v.iter().position(|c| *c == 0).unwrap_or(0)); v }
/// Are two folders on the same drive, so that a file passes from one to the other without being written again?
pub fn same_drive(a: &Path, b: &Path) -> bool { let v = volume(a); !v.is_empty() && v == volume(b) }
/// Bytes free where this folder is.
pub fn room(p: &Path) -> u64 { let (mut free, mut all, mut whole) = (0, 0, 0); unsafe { GetDiskFreeSpaceExW(wide(p).as_ptr(), &mut free, &mut all, &mut whole); } free }
/// May files be made in this folder? Only trying tells.
/// The drives that have a letter and are neither for discs nor on the network. Nothing is written on them to find out.
pub fn volumes() -> Vec<crate::installer::disks::Volume> {
    unsafe extern "system" { fn GetVolumeInformationW(v: *const u16, name: *mut u16, n: u32, serial: *mut u32, longest: *mut u32, flags: *mut u32, kind: *mut u16, k: u32) -> i32; }
    roots().into_iter().filter(|p| matches!(unsafe { GetDriveTypeW(wide(p).as_ptr()) }, 2 | 3)).filter_map(|p| {
        let (mut n, mut k, mut flags) = ([0u16; 262], [0u16; 32], 0u32); if unsafe { GetVolumeInformationW(wide(&p).as_ptr(), n.as_mut_ptr(), 262, null_mut(), null_mut(), &mut flags, k.as_mut_ptr(), 32) } == 0 { return None; } let text = |t: &[u16]| String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]);
        let (mut free, mut all, mut whole) = (0, 0, 0); unsafe { GetDiskFreeSpaceExW(wide(&p).as_ptr(), &mut free, &mut all, &mut whole); } let letter = p.to_string_lossy().trim_end_matches('\\').to_string(); let name = text(&n); let name = if name.is_empty() { crate::installer::words::DISK_LOCAL.now().into() } else { name };
        Some(crate::installer::disks::Volume { key: volume_key(&p), name: format!("{name} ({letter})"), format: text(&k).to_lowercase(), total: all, locked: flags & 0x80000 != 0, at: p })
    }).collect()
}
pub fn volume_key(p: &Path) -> String { String::from_utf16_lossy(&volume(p)).to_uppercase() }
/// Can this drive hold files of more than four gigabytes? FAT and FAT32 cannot.
pub fn large_files(p: &Path) -> bool { unsafe extern "system" { fn GetVolumeInformationW(v: *const u16, name: *mut u16, n: u32, serial: *mut u32, longest: *mut u32, flags: *mut u32, kind: *mut u16, k: u32) -> i32; } let v = volume(p); let mut k = [0u16; 32]; v.is_empty() || unsafe { GetVolumeInformationW([v.as_slice(), &[0]].concat().as_ptr(), null_mut(), 0, null_mut(), null_mut(), null_mut(), k.as_mut_ptr(), 32) } == 0 || !String::from_utf16_lossy(&k).starts_with("FAT") }
pub fn writable(p: &Path) -> bool { let t = p.join(format!("jakx-{}.tmp", std::process::id())); let ok = File::create(&t).is_ok(); let _ = std::fs::remove_file(&t); ok }
pub fn may_run(_: &Path, _: bool) -> std::io::Result<()> { Ok(()) }
/// Starts a program that lives on without this one.
pub fn apart(c: &mut std::process::Command) -> &mut std::process::Command { std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000 | 0x200) }
pub fn stop_all(p: &mut std::process::Child) { let _ = p.kill(); } // its helpers end with the pipes it held
/// A program without a window of its own.
pub fn quiet(c: &mut std::process::Command) -> &mut std::process::Command { std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000) }
extern "system" fn end(_: u32) -> i32 { ENDING.store(true, Relaxed); std::thread::sleep(std::time::Duration::from_secs(4)); 1 } // the program ends when this returns
/// From now on a request to stop (Ctrl+C, end of the session) is only noted, so that the program tidies up first.
pub fn heed_the_end() { unsafe { SetConsoleCtrlHandler(end, 1); } }
/// The desktop's own window to choose a folder: Ok(None) when the player gives up, Err when there is no such window.
pub fn choose_folder(title: &str, from: &Path) -> Result<Option<PathBuf>, ()> { com::choose_folder(title, from) }
/// Where the drives begin: all but the first two letters, floppy disks, and disc drives; an empty reader of cards is passed over without a word from Windows.
pub fn roots() -> Vec<PathBuf> { let all = unsafe { SetErrorMode(1); GetLogicalDrives() }; (2..26u8).filter(|i| all >> i & 1 != 0).map(|i| format!("{}:\\", (b'A' + i) as char)).filter(|p| unsafe { GetDriveTypeW(wide(p).as_ptr()) } != 5).map(PathBuf::from).filter(|p| p.is_dir()).collect() }
pub fn open_page(address: &str) { unsafe { ShellExecuteW(null_mut(), null(), wide(address).as_ptr(), null(), null(), 1); } }
/// What went wrong, where the player sees it.
pub fn alert(t: &str) { unsafe { MessageBoxW(null_mut(), wide(t).as_ptr(), wide("Jak X").as_ptr(), 0x10010); } }
const DRIVE: &str = r"\\.\";
crate::library!(Firmware [c"kernel32.dll"] { fn GetSystemFirmwareTable(u32, u32, *mut u8, u32) -> u32; });
/// What the maker wrote in the firmware (`body`); the old Windows that do not tell it leave it empty.
pub fn plate() -> crate::body::Plate {
    let of = |n: &str| setup::text(false, r"HARDWARE\DESCRIPTION\System\BIOS", n).unwrap_or_default(); let chassis = Firmware::open().map_or(0, |f| unsafe { const RAW: u32 = 0x52534d42; let n = (f.GetSystemFirmwareTable)(RAW, 0, std::ptr::null_mut(), 0); let mut b = vec![0u8; (n as usize).min(1 << 20)]; let n = (f.GetSystemFirmwareTable)(RAW, 0, b.as_mut_ptr(), b.len() as u32) as usize; crate::body::chassis(&b[..n.min(b.len())]) });
    #[link(name = "kernel32")] unsafe extern "system" { fn GetSystemPowerStatus(s: *mut [u8; 12]) -> i32; } let mut s = [0u8; 12]; let battery = unsafe { GetSystemPowerStatus(&mut s) } != 0 && s[1] & 128 == 0 && s[1] != 255;
    crate::body::Plate { vendor: of("SystemManufacturer"), product: of("SystemProductName"), family: format!("{} {}", of("SystemFamily"), of("SystemVersion")), board_vendor: of("BaseBoardManufacturer"), board: of("BaseBoardProduct"), chassis, battery }
}
pub fn drives() -> Vec<PathBuf> { let all = unsafe { GetLogicalDrives() }; (0..26u8).filter(|i| all >> i & 1 != 0).map(|i| (b'A' + i) as char).filter(|c| unsafe { GetDriveTypeW(wide(format!("{c}:\\")).as_ptr()) } == 5).map(|c| format!("{DRIVE}{c}:").into()).collect() }
/// A drive, not a file: `\\.\D:`, or `D:` as people write it.
pub fn is_drive(p: &Path) -> bool { let t = p.to_string_lossy(); let t = t.strip_prefix(DRIVE).unwrap_or(&t); let t = t.trim_end_matches('\\').as_bytes(); t.len() == 2 && t[1] == b':' }
fn device(p: &Path) -> PathBuf { let t = p.to_string_lossy(); format!("{DRIVE}{}", t.strip_prefix(DRIVE).unwrap_or(&t).trim_end_matches('\\')).into() }
fn ask(f: &File, code: u32, from: &[u8], to: &mut [u8]) -> Result<usize, i32> { let mut n = 0; if unsafe { DeviceIoControl(f.as_raw_handle().cast(), code, from.as_ptr().cast(), from.len() as u32, to.as_mut_ptr().cast(), to.len() as u32, &mut n, null_mut()) } == 0 { Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0)) } else { Ok(n as usize) } }
/// Without waiting for a disc: no more than its state is asked for.
fn about(p: &Path) -> std::io::Result<File> { File::options().access_mode(0x80).share_mode(7).open(device(p)) }
pub fn drive_name(p: &Path) -> String {
    let letter = device(p).to_string_lossy()[DRIVE.len()..].to_string(); let mut b = [0u8; 1024]; let n = about(p).ok().and_then(|f| ask(&f, 0x2d1400, &[0; 12], &mut b).ok()); if n.is_none() { return letter; }
    let of = |at: usize| { let o = u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize; if o == 0 || o >= b.len() { String::new() } else { String::from_utf8_lossy(b[o..].split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string() } }; format!("{} {} ({letter})", of(12), of(16)).trim().into() // maker, model
}
/// Is the tray out, is there a disc? Asked to the drive itself, which answers without moving (GET EVENT STATUS NOTIFICATION).
fn door(p: &Path) -> Option<(bool, bool)> {
    #[repr(C)] #[derive(Default)] struct Order { length: u16, status: u8, path: u8, target: u8, lun: u8, order_length: u8, sense_length: u8, way: u8, bytes: u32, seconds: u32, data: usize, sense: u32, order: [u8; 16], pad: [u8; 4], room: [u8; 8] }
    let f = File::options().access_mode(0xc000_0000).share_mode(7).open(device(p)).ok()?; let head = std::mem::offset_of!(Order, room); let mut o = Order { length: head as u16, order_length: 10, way: 1, bytes: 8, seconds: 3, data: head, ..Default::default() }; o.order[..10].copy_from_slice(&[0x4a, 1, 0, 0, 0x10, 0, 0, 0, 8, 0]);
    let n = std::mem::size_of::<Order>() as u32; let mut got = 0; let at = (&raw mut o).cast::<c_void>(); if unsafe { DeviceIoControl(f.as_raw_handle().cast(), 0x4d004, at, n, at, n, &mut got, null_mut()) } == 0 || o.status != 0 || o.room[2] & 0x87 != 4 { return None; } Some((o.room[5] & 1 != 0, o.room[5] & 2 != 0))
}
pub fn tray(p: &Path) -> std::io::Result<Tray> {
    let f = about(p)?; match ask(&f, 0x2d0800, &[], &mut []) { Ok(_) => return Ok(Tray::Disc), Err(1110) => { let _ = ask(&f, 0x2d0800, &[], &mut []); return Ok(Tray::Busy); } Err(_) => {} } // changed a moment ago
    Ok(match door(p) { Some((true, _)) => Tray::Open, Some((_, true)) => Tray::Busy, _ => Tray::Empty })
}
pub fn open_disc(p: &Path) -> std::io::Result<File> { let f = File::options().read(true).share_mode(7).open(device(p))?; let _ = ask(&f, 0x90083, &[], &mut []); Ok(f) } // to its very last sector
pub fn open_tray(p: &Path) { if let Ok(f) = File::options().read(true).share_mode(7).open(device(p)) { let _ = ask(&f, 0x2d4808, &[], &mut []); } }
/// On file systems that can, a file is taken over without being written a second time.
pub fn share(_: &File, _: &File) -> bool { false }
pub fn disc_gone(e: &std::io::Error) -> bool { matches!(e.raw_os_error(), Some(21 | 55 | 1110 | 1112 | 1167)) }
pub fn drive_full(e: &std::io::Error) -> bool { matches!(e.raw_os_error(), Some(112 | 39)) }
/// Windows marks nothing for a program without its administrator's word.
pub fn hurry_messages(_: &std::net::UdpSocket) {}
/// The router's address on the house's network.
pub fn gateway() -> Option<std::net::Ipv4Addr> { let mut r = [0; 14]; (unsafe { GetBestRoute(0, 0, &mut r) } == 0 && r[3] != 0).then(|| std::net::Ipv4Addr::from(r[3].to_ne_bytes())) }
/// Asked for by the compiler, and missing from the library of the tools used here. (The values are hidden from it, or it would call this very function.)
#[unsafe(no_mangle)]
unsafe extern "C" fn sincos(x: f64, s: *mut f64, c: *mut f64) { unsafe { *s = std::hint::black_box(x).sin(); *c = std::hint::black_box(x).cos(); } }
#[unsafe(no_mangle)]
unsafe extern "C" fn sincosf(x: f32, s: *mut f32, c: *mut f32) { unsafe { *s = std::hint::black_box(x).sin(); *c = std::hint::black_box(x).cos(); } }
/// Two more it wants to see there, for a kind of number nothing here uses.
#[unsafe(no_mangle)]
extern "C" fn truncl() -> ! { std::process::abort() }
#[unsafe(no_mangle)]
extern "C" fn roundl() -> ! { std::process::abort() }
