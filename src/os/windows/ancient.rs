//! What came to Windows after Windows 2000, for the 32-bit program: each function here takes the place of the system's own, in our code and in
//! Rust's library alike, so that nothing the oldest one lacks is ever asked for. The linker is only given what Windows 2000 has (tools/cross/old_libs.py).
#![allow(non_snake_case, clippy::missing_safety_doc, clashing_extern_declarations)]
use super::Handle;
use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
type P = *const c_void;
type M = *mut c_void;
unsafe extern "system" {
    fn SetLastError(e: u32); fn GetLastError() -> u32; fn ExitProcess(c: u32) -> !; fn SwitchToThread() -> i32; fn CreateEventW(a: P, manual: i32, on: i32, name: *const u16) -> Handle; fn SetEvent(h: Handle) -> i32; fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn TlsAlloc() -> u32; fn TlsGetValue(i: u32) -> M; fn TlsSetValue(i: u32, v: P) -> i32; fn LoadLibraryA(n: *const i8) -> Handle; fn GetProcAddress(l: Handle, n: *const i8) -> M; fn GetModuleHandleW(n: *const u16) -> Handle; fn GetVersionExW(v: *mut [u32; 71]) -> i32;
    fn CreateWaitableTimerW(a: P, manual: i32, name: *const u16) -> Handle; fn GetSystemTimeAsFileTime(t: *mut u64); fn FindFirstFileW(n: *const u16, to: M) -> Handle; fn GetSystemInfo(i: *mut [u32; 9]);
    fn CharUpperBuffW(t: *mut u16, n: u32) -> u32; fn SetWindowLongW(w: Handle, i: i32, v: i32) -> i32; fn AdjustWindowRectEx(r: *mut [i32; 4], style: u32, menu: i32, ex: u32) -> i32; fn SHGetSpecialFolderPathW(w: Handle, to: *mut u16, which: i32, make: i32) -> i32;
    fn NtSetInformationFile(h: Handle, s: *mut [usize; 2], p: P, n: u32, class: u32) -> i32; fn NtQueryInformationFile(h: Handle, s: *mut [usize; 2], p: M, n: u32, class: u32) -> i32; fn RtlNtStatusToDosError(s: i32) -> u32;
    fn CryptAcquireContextW(p: *mut usize, c: *const u16, n: *const u16, kind: u32, flags: u32) -> i32; fn CryptGenRandom(p: usize, n: u32, b: *mut u8) -> i32;
    fn RegOpenKeyExW(k: Handle, sub: *const u16, o: u32, access: u32, to: *mut Handle) -> i32; fn RegCreateKeyExW(k: Handle, sub: *const u16, z: u32, class: *const u16, o: u32, access: u32, a: P, to: *mut Handle, was: *mut u32) -> i32; fn RegQueryValueExW(k: Handle, name: *const u16, r: *const u32, kind: *mut u32, to: M, n: *mut u32) -> i32;
    fn RegSetValueExW(k: Handle, name: *const u16, z: u32, kind: u32, v: P, n: u32) -> i32; fn RegEnumKeyExW(k: Handle, i: u32, to: *mut u16, n: *mut u32, r: *const u32, class: *mut u16, m: *mut u32, t: *mut u64) -> i32; fn RegDeleteKeyW(k: Handle, sub: *const u16) -> i32; fn RegCloseKey(k: Handle) -> i32;
    fn gethostbyname(n: *const i8) -> *const Host; fn WSASetLastError(e: i32);
}
unsafe extern "C" { fn main(n: i32, a: *const *const i8) -> i32; fn malloc(n: usize) -> M; fn free(p: M); fn sin(x: f64) -> f64; fn cos(x: f64) -> f64; fn tan(x: f64) -> f64; fn asin(x: f64) -> f64; fn acos(x: f64) -> f64; fn atan(x: f64) -> f64; fn atan2(y: f64, x: f64) -> f64; fn exp(x: f64) -> f64; fn log(x: f64) -> f64; fn pow(x: f64, y: f64) -> f64; fn fmod(x: f64, y: f64) -> f64; fn _hypot(x: f64, y: f64) -> f64; }
/// A function that newer systems have.
fn newer(l: &CStr, n: &CStr) -> Option<M> { unsafe { let l = LoadLibraryA(l.as_ptr()); if l.is_null() { return None; } let p = GetProcAddress(l, n.as_ptr()); (!p.is_null()).then_some(p) } }
macro_rules! ours { ($($(#[$m:meta])* fn $n:ident($($a:ident: $t:ty),*) $(-> $r:ty)? $b:block)*) => { $($(#[$m])* #[unsafe(no_mangle)] pub unsafe extern "system" fn $n($($a: $t),*) $(-> $r)? $b)* } }
macro_rules! plain { ($($n:ident($($a:ident),*) = $b:expr;)*) => { $(#[unsafe(no_mangle)] pub unsafe extern "C" fn $n($($a: f32),*) -> f32 { $b })* } }
/// Where the program begins: no C library stands before it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _start_old() -> ! { let c = main(0, null()); ExitProcess(c as u32) }
plain! { sinf(x) = sin(x as f64) as f32; cosf(x) = cos(x as f64) as f32; tanf(x) = tan(x as f64) as f32; asinf(x) = asin(x as f64) as f32; acosf(x) = acos(x as f64) as f32; atanf(x) = atan(x as f64) as f32; atan2f(y, x) = atan2(y as f64, x as f64) as f32; expf(x) = exp(x as f64) as f32; logf(x) = log(x as f64) as f32; powf(x, y) = pow(x as f64, y as f64) as f32; fmodf(x, y) = fmod(x as f64, y as f64) as f32; hypotf(x, y) = _hypot(x as f64, y as f64) as f32;
    log2f(x) = (log(x as f64) * std::f64::consts::LOG2_E) as f32; log10f(x) = (log(x as f64) * std::f64::consts::LOG10_E) as f32; exp2f(x) = pow(2.0, x as f64) as f32; cbrtf(x) = if x == 0.0 { x } else { (pow((x as f64).abs(), 1.0 / 3.0) as f32).copysign(x) };
    truncf(x) = if x.abs() < 8388608.0 { (x as i32 as f32).copysign(x) } else { x };
    floorf(x) = if x.abs() < 8388608.0 { let t = x as i32 as f32; (if t > x { t - 1.0 } else { t }).copysign(x) } else { x };
    ceilf(x) = if x.abs() < 8388608.0 { let t = x as i32 as f32; (if t < x { t + 1.0 } else { t }).copysign(x) } else { x };
    roundf(x) = if x.abs() < 8388608.0 { ((x.abs() + 0.49999997) as i32 as f32).copysign(x) } else { x }; }
/// What the C library would do at the beginning and at the end, and where the library of errors would write what it thinks: nowhere.
#[unsafe(no_mangle)] pub extern "C" fn __main() {}
#[unsafe(no_mangle)] pub extern "C" fn atexit(_f: usize) -> i32 { 0 }
#[unsafe(no_mangle)] pub extern "C" fn fprintf(_f: usize, _t: usize) -> i32 { 0 }
#[unsafe(no_mangle)] pub extern "C" fn fflush(_f: usize) -> i32 { 0 }
#[unsafe(no_mangle)] pub extern "C" fn fwrite(_p: usize, _n: usize, m: usize, _f: usize) -> usize { m }
extern "C" fn files(_i: u32) -> usize { 0 }
#[used] #[unsafe(export_name = "\x01__imp____acrt_iob_func")] static FILES: extern "C" fn(u32) -> usize = files;
#[unsafe(no_mangle)] pub unsafe extern "C" fn trunc(x: f64) -> f64 { if x.abs() < 4503599627370496.0 { (x as i64 as f64).copysign(x) } else { x } }
#[unsafe(no_mangle)] pub unsafe extern "C" fn round(x: f64) -> f64 { if x.abs() < 4503599627370496.0 { ((x.abs() + 0.49999999999999994) as i64 as f64).copysign(x) } else { x } }
#[unsafe(no_mangle)] pub unsafe extern "C" fn log2(x: f64) -> f64 { log(x) * std::f64::consts::LOG2_E }
#[unsafe(no_mangle)] pub unsafe extern "C" fn exp2(x: f64) -> f64 { pow(2.0, x) }
#[unsafe(no_mangle)] pub unsafe extern "C" fn hypot(x: f64, y: f64) -> f64 { _hypot(x, y) }
// ---- sleeping until a number changes (Windows 8): each sleeper stands in a list with a bell of its own
#[repr(C)] struct Sleeper { at: usize, bell: Handle, next: *mut Sleeper }
struct List { lock: AtomicU32, count: AtomicU32, first: AtomicUsize }
static LISTS: [List; 64] = [const { List { lock: AtomicU32::new(0), count: AtomicU32::new(0), first: AtomicUsize::new(0) } }; 64];
impl List {
    fn of(at: usize) -> &'static List { &LISTS[(at >> 2 ^ at >> 9) & 63] }
    unsafe fn shut(&self) { while self.lock.swap(1, Acquire) != 0 { SwitchToThread(); } }
    fn open(&self) { self.lock.store(0, Release); }
    /// Takes one of them out of the list.
    unsafe fn out(&self, want: impl Fn(*mut Sleeper) -> bool) -> Option<*mut Sleeper> {
        let mut before: *mut Sleeper = null_mut(); let mut s = self.first.load(Relaxed) as *mut Sleeper;
        while !s.is_null() { if want(s) { if before.is_null() { self.first.store((*s).next as usize, Relaxed); } else { (*before).next = (*s).next; } self.count.fetch_sub(1, SeqCst); return Some(s); } before = s; s = (*s).next; } None
    }
}
/// A number of this thread's own, kept by the system.
unsafe fn slot(which: &AtomicU32) -> u32 { let i = which.load(Acquire); if i != 0 { return i - 1; } let new = TlsAlloc(); match which.compare_exchange(0, new + 1, AcqRel, Acquire) { Ok(_) => new, Err(i) => i - 1 } }
unsafe fn bell() -> Handle { static SLOT: AtomicU32 = AtomicU32::new(0); let e = GetLastError(); let i = slot(&SLOT); let mut b = TlsGetValue(i); if b.is_null() { b = CreateEventW(null(), 0, 0, null()); TlsSetValue(i, b); } SetLastError(e); b }
unsafe fn same(a: P, b: P, n: usize) -> bool { match n { 1 => (*a.cast::<std::sync::atomic::AtomicU8>()).load(SeqCst) == *b.cast::<u8>(), 2 => (*a.cast::<std::sync::atomic::AtomicU16>()).load(SeqCst) == *b.cast::<u16>(), _ => (*a.cast::<AtomicU32>()).load(SeqCst) == *b.cast::<u32>() } }
unsafe fn ring(at: usize, all: bool) { std::sync::atomic::fence(SeqCst); let l = List::of(at); if l.count.load(SeqCst) == 0 { return; } l.shut(); while let Some(s) = l.out(|s| (*s).at == at) { SetEvent((*s).bell); if !all { break; } } l.open(); }
ours! {
    fn WaitOnAddress(at: P, old: P, n: usize, ms: u32) -> i32 {
        let l = List::of(at as usize); let mut me = Sleeper { at: at as usize, bell: bell(), next: null_mut() }; let me = &raw mut me; l.count.fetch_add(1, SeqCst); if !same(at, old, n) { l.count.fetch_sub(1, SeqCst); return 1; }
        l.shut(); if !same(at, old, n) { l.count.fetch_sub(1, SeqCst); l.open(); return 1; } (*me).next = l.first.load(Relaxed) as *mut Sleeper; l.first.store(me as usize, Relaxed); l.open();
        if WaitForSingleObject((*me).bell, ms) == 0 { return 1; } l.shut(); let still = l.out(|s| s == me).is_some(); l.open(); if still { SetLastError(1460); return 0; } WaitForSingleObject((*me).bell, !0); 1 // rung meanwhile
    }
    fn WakeByAddressSingle(at: P) { ring(at as usize, false); }
    fn WakeByAddressAll(at: P) { ring(at as usize, true); }
}
// ---- values of a thread that are given back when it ends
static LEAVE: [AtomicUsize; 64] = [const { AtomicUsize::new(0) }; 64];
unsafe extern "system" fn thread_ends(_: M, why: u32, _: M) { if why != 3 { return; } for (i, f) in LEAVE.iter().enumerate() { let f = f.load(Acquire); if f == 0 { continue; } let v = TlsGetValue(i as u32); if !v.is_null() { TlsSetValue(i as u32, null()); std::mem::transmute::<usize, extern "system" fn(P)>(f)(v); } } }
/// What the system reads to give each thread its own variables, and to call us when one ends.
#[repr(C)] pub struct Own { from: *const usize, to: *const usize, index: *const u32, calls: *const Option<unsafe extern "system" fn(M, u32, M)>, more: [u32; 2] }
unsafe impl Sync for Own {}
static CALLS: [Option<unsafe extern "system" fn(M, u32, M)>; 2] = [Some(thread_ends), None];
#[unsafe(no_mangle)] pub static mut _tls_index: u32 = 0;
#[unsafe(link_section = ".tls")] static mut OWN_FROM: usize = 0;
#[unsafe(link_section = ".tls$ZZZ")] static mut OWN_TO: usize = 0;
#[used] #[unsafe(no_mangle)] pub static _tls_used: Own = Own { from: &raw const OWN_FROM, to: &raw const OWN_TO, index: &raw const _tls_index, calls: CALLS.as_ptr(), more: [0; 2] };
/// The library asks for this one through its address.
#[used] #[unsafe(export_name = "\x01__imp__ProcessPrng@8")] static PRNG: unsafe extern "system" fn(*mut u8, usize) -> i32 = ProcessPrng;
ours! {
    fn FlsAlloc(f: usize) -> u32 { let i = TlsAlloc(); if i < 64 { LEAVE[i as usize].store(f, Release); } i }
    fn FlsFree(i: u32) -> i32 { if i < 64 { LEAVE[i as usize].store(0, Release); } 1 }
    fn FlsGetValue(i: u32) -> M { TlsGetValue(i) }
    fn FlsSetValue(i: u32, v: P) -> i32 { TlsSetValue(i, v) }
    fn RtlCaptureContext(c: *mut [u32; 179]) { *c = [0; 179]; }
    fn IsThreadAFiber() -> i32 { 0 }
    fn InitOnceBeginInitialize(o: *mut AtomicU32, _f: u32, pending: *mut i32, _c: M) -> i32 { loop { match (*o).compare_exchange(0, 1, AcqRel, Acquire) { Ok(_) => { *pending = 1; return 1; } Err(2) => { *pending = 0; return 1; } _ => { SwitchToThread(); } } } }
    fn InitOnceComplete(o: *mut AtomicU32, _f: u32, _c: M) -> i32 { (*o).store(2, Release); 1 }
    // ---- locks of the library that finds the way out of an error
    fn AcquireSRWLockExclusive(l: *mut AtomicU32) { while (*l).compare_exchange(0, 1, Acquire, Relaxed).is_err() { SwitchToThread(); } }
    fn ReleaseSRWLockExclusive(l: *mut AtomicU32) { (*l).store(0, Release); }
    fn AcquireSRWLockShared(l: *mut AtomicU32) { AcquireSRWLockExclusive(l); }
    fn ReleaseSRWLockShared(l: *mut AtomicU32) { ReleaseSRWLockExclusive(l); }
    fn TryAcquireSRWLockExclusive(l: *mut AtomicU32) -> u8 { (*l).compare_exchange(0, 1, Acquire, Relaxed).is_ok() as u8 }
    fn AddVectoredExceptionHandler(_first: u32, _f: P) -> M { 1 as M }
    fn SetThreadStackGuarantee(_n: *mut u32) -> i32 { 1 }
    fn GetModuleHandleExW(_f: u32, _n: *const u16, to: *mut Handle) -> i32 { *to = GetModuleHandleW(null()); 1 } // there is only the program itself
    fn EnumProcessModules(_p: Handle, to: *mut Handle, _n: u32, need: *mut u32) -> i32 { *to = GetModuleHandleW(null()); *need = 4; 1 }
    fn K32EnumProcessModules(p: Handle, to: *mut Handle, n: u32, need: *mut u32) -> i32 { EnumProcessModules(p, to, n, need) }
    // ---- time, chance, words
    fn CreateWaitableTimerExW(a: P, name: *const u16, flags: u32, _access: u32) -> Handle { if flags & 2 != 0 { SetLastError(87); return null_mut(); } CreateWaitableTimerW(a, (flags & 1) as i32, name) }
    fn GetSystemTimePreciseAsFileTime(t: *mut u64) { GetSystemTimeAsFileTime(t); }
    fn ProcessPrng(b: *mut u8, n: usize) -> i32 { static BY: AtomicUsize = AtomicUsize::new(0); let mut p = BY.load(Acquire); if p == 0 { if CryptAcquireContextW(&mut p, null(), null(), 1, 0xf000_0040) == 0 { p = 0; } BY.store(p, Release); } if p != 0 && CryptGenRandom(p, n as u32, b) != 0 { return 1; } for i in 0..n { *b.add(i) = (std::arch::x86::_rdtsc().wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56) as u8; } 1 }
    fn CompareStringOrdinal(a: *const u16, n: i32, b: *const u16, m: i32, fold: i32) -> i32 {
        let take = |p: *const u16, n: i32| { let n = if n < 0 { (0..).find(|i| *p.add(*i) == 0).unwrap() } else { n as usize }; let mut v = std::slice::from_raw_parts(p, n).to_vec(); if fold != 0 { CharUpperBuffW(v.as_mut_ptr(), n as u32); } v }; match take(a, n).cmp(&take(b, m)) { std::cmp::Ordering::Less => 1, std::cmp::Ordering::Equal => 2, _ => 3 }
    }
    fn GetActiveProcessorCount(_g: u16) -> u32 { let mut i = [0; 9]; GetSystemInfo(&mut i); i[5] }
    fn GetProcessId(_h: Handle) -> u32 { 0 }
    // ---- files
    fn FindFirstFileExW(n: *const u16, _level: i32, to: M, _op: i32, _f: P, _more: u32) -> Handle { FindFirstFileW(n, to) }
    fn CreateSymbolicLinkW(_a: *const u16, _b: *const u16, _f: u32) -> u8 { SetLastError(50); 0 }
    fn SetFileInformationByHandle(h: Handle, what: i32, p: P, n: u32) -> i32 { let class = match what { 0 => 4, 4 => 13, 5 => 19, 6 => 20, _ => { SetLastError(87); return 0; } }; let r = NtSetInformationFile(h, &mut [0; 2], p, n, class); if r < 0 { SetLastError(RtlNtStatusToDosError(r)); } (r >= 0) as i32 }
    fn GetFileInformationByHandleEx(h: Handle, what: i32, p: M, n: u32) -> i32 { let class = match what { 0 => 4, 1 => 5, 2 => 9, 9 => 35, _ => { SetLastError(87); return 0; } }; let r = NtQueryInformationFile(h, &mut [0; 2], p, n, class); if r < 0 { SetLastError(RtlNtStatusToDosError(r)); } (r >= 0) as i32 }
    fn GetFinalPathNameByHandleW(h: Handle, to: *mut u16, n: u32, flags: u32) -> u32 { // the name without its drive is all that can be known: enough to compare two of them, not to open one
        if let Some(f) = newer(c"kernel32.dll", c"GetFinalPathNameByHandleW").filter(|f| *f as usize != GetFinalPathNameByHandleW as *const () as usize) { return std::mem::transmute::<M, unsafe extern "system" fn(Handle, *mut u16, u32, u32) -> u32>(f)(h, to, n, flags); } SetLastError(50); 0
    }
    fn InitializeProcThreadAttributeList(_l: M, _n: u32, _f: u32, _s: *mut usize) -> i32 { SetLastError(50); 0 }
    fn UpdateProcThreadAttribute(_l: M, _f: u32, _a: usize, _v: P, _n: usize, _o: M, _r: M) -> i32 { SetLastError(50); 0 }
    fn DeleteProcThreadAttributeList(_l: M) {}
    // ---- the desktop
    fn SetWindowLongPtrW(w: Handle, i: i32, v: isize) -> isize { SetWindowLongW(w, i, v as i32) as isize }
    fn AdjustWindowRectExForDpi(r: *mut [i32; 4], style: u32, menu: i32, ex: u32, _dpi: u32) -> i32 { AdjustWindowRectEx(r, style, menu, ex) }
    fn GetDpiForWindow(_w: Handle) -> u32 { 96 }
    fn SetProcessDpiAwarenessContext(_c: isize) -> i32 { newer(c"user32.dll", c"SetProcessDPIAware").map_or(0, |f| std::mem::transmute::<M, unsafe extern "system" fn() -> i32>(f)()) }
    fn SetCurrentProcessExplicitAppUserModelID(n: *const u16) -> i32 { newer(c"shell32.dll", c"SetCurrentProcessExplicitAppUserModelID").map_or(-1, |f| std::mem::transmute::<M, unsafe extern "system" fn(*const u16) -> i32>(f)(n)) }
    fn SHCreateItemFromParsingName(p: *const u16, c: P, kind: *const super::com::Guid, to: *mut M) -> i32 { newer(c"shell32.dll", c"SHCreateItemFromParsingName").map_or(-1, |f| std::mem::transmute::<M, unsafe extern "system" fn(*const u16, P, *const super::com::Guid, *mut M) -> i32>(f)(p, c, kind, to)) }
    fn AttachConsole(p: u32) -> i32 { newer(c"kernel32.dll", c"AttachConsole").map_or(0, |f| std::mem::transmute::<M, unsafe extern "system" fn(u32) -> i32>(f)(p)) }
    fn RtlGetVersion(v: *mut [u32; 71]) -> i32 { match newer(c"ntdll.dll", c"RtlGetVersion") { Some(f) => std::mem::transmute::<M, unsafe extern "system" fn(*mut [u32; 71]) -> i32>(f)(v), None => { (*v)[0] = 284; GetVersionExW(v); 0 } } }
    // ---- the registry
    fn RegGetValueW(k: Handle, sub: *const u16, name: *const u16, _flags: u32, kind: *mut u32, to: M, n: *mut u32) -> i32 { let mut h = null_mut(); let r = RegOpenKeyExW(k, sub, 0, 0x20019, &mut h); if r != 0 { return r; } let r = RegQueryValueExW(h, name, null(), kind, to, n); RegCloseKey(h); r }
    fn RegSetKeyValueW(k: Handle, sub: *const u16, name: *const u16, kind: u32, v: P, n: u32) -> i32 { let mut h = null_mut(); let r = RegCreateKeyExW(k, sub, 0, null(), 0, 0x20006, null(), &mut h, null_mut()); if r != 0 { return r; } let r = RegSetValueExW(h, name, 0, kind, v, n); RegCloseKey(h); r }
    fn RegDeleteTreeW(k: Handle, sub: *const u16) -> i32 { // keys below it first
        let mut h = null_mut(); let r = RegOpenKeyExW(k, sub, 0, 0xf003f, &mut h); if r != 0 { return r; } loop { let mut b = [0u16; 256]; let mut n = 256; if RegEnumKeyExW(h, 0, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) != 0 || RegDeleteTreeW(h, b.as_ptr()) != 0 { break; } } RegCloseKey(h); RegDeleteKeyW(k, sub)
    }
    // ---- names of computers (Windows XP)
    fn getaddrinfo(node: *const i8, _service: *const i8, hints: *const Found, to: *mut *mut Found) -> i32 {
        if node.is_null() { return 11001; } let h = gethostbyname(node); if h.is_null() { return 11001; } let mut last = null_mut(); let mut i = 0;
        while !(*(*h).list.add(i)).is_null() { i += 1; } for k in (0..i).rev() { let f: *mut Found = malloc(size_of::<Found>() + 16).cast(); if f.is_null() { break; } let a = f.add(1).cast::<[u8; 16]>(); let mut s = [0u8; 16]; s[0] = 2; std::ptr::copy_nonoverlapping(*(*h).list.add(k), s[4..].as_mut_ptr(), 4); a.write(s); f.write(Found { flags: 0, family: 2, kind: if hints.is_null() { 1 } else { (*hints).kind }, protocol: 0, length: 16, name: null(), at: a.cast(), next: last }); last = f; }
        if last.is_null() { WSASetLastError(11001); return 11001; } *to = last; 0
    }
    fn freeaddrinfo(f: *mut Found) { let mut f = f; while !f.is_null() { let n = (*f).next; free(f.cast()); f = n; } }
}
#[repr(C)] pub struct Host { name: P, more: P, family: i16, length: i16, list: *const *const u8 }
#[repr(C)] pub struct Found { flags: i32, family: i32, kind: i32, protocol: i32, length: usize, name: P, at: P, next: *mut Found }
/// A folder of the player's, by the number old systems know it by.
pub fn folder(which: i32) -> Option<std::path::PathBuf> { let mut b = [0u16; 300]; (unsafe { SHGetSpecialFolderPathW(null_mut(), b.as_mut_ptr(), which, 1) } != 0).then(|| String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or(&[])).into()) }
