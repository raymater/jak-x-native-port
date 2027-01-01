//! What Windows offers as objects: a pointer to a table of functions, called by their place in it.
use super::wide;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);
#[link(name = "ole32")]
unsafe extern "system" { fn CoInitializeEx(r: *const c_void, how: u32) -> i32; fn CoCreateInstance(class: *const Guid, outer: *const c_void, how: u32, kind: *const Guid, to: *mut *mut c_void) -> i32; pub fn CoTaskMemFree(p: *const c_void); }
#[link(name = "shell32")]
unsafe extern "system" { fn SHCreateItemFromParsingName(p: *const u16, c: *const c_void, kind: *const Guid, to: *mut *mut c_void) -> i32; }
/// One of them, given back when no longer used.
pub struct Object(pub *mut c_void);
unsafe impl Send for Object {}
impl Object { pub fn method(&self, i: usize) -> *const c_void { unsafe { *(*self.0.cast::<*const *const c_void>()).add(i) } } }
impl Drop for Object { fn drop(&mut self) { if !self.0.is_null() { unsafe { std::mem::transmute::<*const c_void, unsafe extern "system" fn(*mut c_void) -> u32>(self.method(2))(self.0); } } } }
/// call!(object, place, (types), values…): what it answers; below zero, it failed.
#[macro_export]
macro_rules! call { ($o:expr, $i:literal, ($($t:ty),*) $(, $a:expr)*) => { std::mem::transmute::<*const std::ffi::c_void, unsafe extern "system" fn(*mut std::ffi::c_void $(, $t)*) -> i32>($o.method($i))($o.0 $(, $a)*) }; }
pub fn begin(windows: bool) { unsafe { CoInitializeEx(null(), if windows { 2 } else { 0 }); } }
pub fn make(class: &Guid, kind: &Guid) -> Option<Object> { let mut p = null_mut(); (unsafe { CoCreateInstance(class, null(), 1, kind, &mut p) } >= 0 && !p.is_null()).then_some(Object(p)) }
/// Text that the system made for us.
pub fn text(p: *const u16) -> String { if p.is_null() { return String::new(); } unsafe { let n = (0..).find(|i| *p.add(*i) == 0).unwrap(); let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); CoTaskMemFree(p.cast()); t } }
const END: [u8; 8] = [0xc0, 0, 0, 0, 0, 0, 0, 0x46];
pub fn choose_folder(title: &str, from: &Path) -> Result<Option<PathBuf>, ()> {
    const ITEM: Guid = Guid(0x43826d1e, 0xe718, 0x42ee, [0xbc, 0x55, 0xa1, 0xe2, 0x61, 0xc3, 0x7b, 0xfe]); begin(true);
    let d = make(&Guid(0xdc1c5a9c, 0xe88a, 0x4dde, [0xa5, 0xa1, 0x60, 0xf8, 0x2a, 0x20, 0xae, 0xf7]), &Guid(0xd57c7288, 0xd4ad, 0x4768, [0xbe, 2, 0x9d, 0x96, 0x95, 0x32, 0xd9, 0x60])); #[cfg(target_arch = "x86")] if d.is_none() { return Ok(choose_older(title, from)); } let d = d.ok_or(())?;
    unsafe {
        let mut o = 0u32; call!(d, 10, (*mut u32), &mut o); call!(d, 9, (u32), o | 0x20 | 0x40); call!(d, 17, (*const u16), wide(title).as_ptr()); let mut p = null_mut(); if SHCreateItemFromParsingName(wide(from).as_ptr(), null(), &ITEM, &mut p) >= 0 { let i = Object(p); call!(d, 12, (*mut c_void), i.0); } // folders only, real ones
        let r = call!(d, 3, (*mut c_void), null_mut()); if r == 0x800704c7u32 as i32 { return Ok(None); } if r < 0 { return Err(()); }
        let mut i = null_mut(); if call!(d, 20, (*mut *mut c_void), &mut i) < 0 { return Err(()); } let i = Object(i); let mut t = null_mut::<u16>(); if call!(i, 5, (u32, *mut *mut u16), 0x80058000, &mut t) < 0 { return Err(()); } Ok(Some(text(t).into()))
    }
}
/// The same with the dialog that Windows had before its version 6.
#[cfg(target_arch = "x86")]
fn choose_older(title: &str, from: &Path) -> Option<PathBuf> {
    #[repr(C)] struct Ask { owner: usize, root: usize, name: *mut u16, title: *const u16, flags: u32, f: unsafe extern "system" fn(usize, u32, usize, usize) -> i32, from: *const u16, image: i32 }
    #[link(name = "shell32")] unsafe extern "system" { fn SHBrowseForFolderW(a: *const Ask) -> *mut c_void; fn SHGetPathFromIDListW(p: *const c_void, to: *mut u16) -> i32; } #[link(name = "user32")] unsafe extern "system" { fn SendMessageW(w: super::Handle, m: u32, a: usize, b: isize) -> isize; }
    unsafe extern "system" fn begins(w: usize, m: u32, _: usize, from: usize) -> i32 { if m == 1 { unsafe { SendMessageW(w as super::Handle, 0x467, 1, from as isize); } } 0 }
    unsafe { let (mut name, mut to, title, from) = ([0u16; 260], [0u16; 260], wide(title), wide(from)); let p = SHBrowseForFolderW(&Ask { owner: 0, root: 0, name: name.as_mut_ptr(), title: title.as_ptr(), flags: 0x51, f: begins, from: from.as_ptr(), image: 0 }); if p.is_null() { return None; } let ok = SHGetPathFromIDListW(p, to.as_mut_ptr()) != 0; CoTaskMemFree(p); ok.then(|| String::from_utf16_lossy(to.split(|c| *c == 0).next().unwrap_or(&[])).into()) }
}
/// A shortcut file: what it starts, with what, its picture.
pub fn write_shortcut(to: &Path, program: &Path, args: &str, icon: &Path, comment: &str) -> bool {
    begin(true); let Some(l) = make(&Guid(0x21401, 0, 0, END), &Guid(0x214f9, 0, 0, END)) else { return false };
    unsafe {
        call!(l, 20, (*const u16), wide(program).as_ptr()); call!(l, 11, (*const u16), wide(args).as_ptr()); if let Some(d) = program.parent() { call!(l, 9, (*const u16), wide(d).as_ptr()); } call!(l, 17, (*const u16, i32), wide(icon).as_ptr(), 0); call!(l, 7, (*const u16), wide(comment).as_ptr());
        let mut f = null_mut(); if call!(l, 0, (*const Guid, *mut *mut c_void), &Guid(0x10b, 0, 0, END), &mut f) < 0 { return false; } let f = Object(f); call!(f, 6, (*const u16, i32), wide(to).as_ptr(), 1) >= 0
    }
}
