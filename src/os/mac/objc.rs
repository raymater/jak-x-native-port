//! Speaks to the system's own objects, in their language's manner (Objective-C): a message is a name and what goes with it.
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;
pub type Id = *mut c_void;
pub const NIL: Id = null_mut();
crate::library!(Runtime [c"/usr/lib/libobjc.A.dylib"] {
    fn objc_getClass(*const c_char) -> Id;
    fn sel_registerName(*const c_char) -> Id;
    fn objc_msgSend();
    fn objc_msgSend_stret();
    fn objc_retain(Id) -> Id;
    fn objc_release(Id);
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(*mut c_void);
    fn objc_allocateClassPair(Id, *const c_char, usize) -> Id;
    fn objc_registerClassPair(Id);
    fn class_addMethod(Id, Id, *const c_void, *const c_char) -> i8;
});
unsafe impl Send for Runtime {}
unsafe impl Sync for Runtime {}
pub fn runtime() -> &'static Runtime { static R: OnceLock<Runtime> = OnceLock::new(); R.get_or_init(|| Runtime::open().expect("the Objective-C runtime is part of macOS")) }
/// A part of the system; its classes exist once it is open.
pub fn framework(name: &str) -> Id { let p = std::ffi::CString::new(format!("/System/Library/Frameworks/{name}.framework/{name}")).unwrap(); super::open_library(&[&p]).unwrap_or(NIL) }
/// A value the system keeps under a name, such as a constant text.
pub fn constant(lib: Id, name: &str) -> Id { if lib.is_null() { return NIL; } super::library_symbol(lib, name).map_or(NIL, |p| unsafe { *p.cast::<Id>() }) }
/// The address of a class, or of the name of a message, once found.
pub struct Known(pub std::sync::atomic::AtomicUsize);
impl Known {
    pub const fn new() -> Known { Known(std::sync::atomic::AtomicUsize::new(0)) }
    pub fn get(&self, n: &CStr, class: bool) -> Id { use std::sync::atomic::Ordering::Relaxed; let v = self.0.load(Relaxed); if v != 0 { return v as Id; } let r = runtime(); let v = unsafe { if class { (r.objc_getClass)(n.as_ptr()) } else { (r.sel_registerName)(n.as_ptr()) } }; self.0.store(v as usize, Relaxed); v }
}
#[macro_export]
macro_rules! class { ($n:literal) => {{ static K: $crate::sys::objc::Known = $crate::sys::objc::Known::new(); K.get(const { match std::ffi::CStr::from_bytes_with_nul(concat!($n, "\0").as_bytes()) { Ok(c) => c, Err(_) => panic!() } }, true) }}; }
#[macro_export]
macro_rules! name { ($n:literal) => {{ static K: $crate::sys::objc::Known = $crate::sys::objc::Known::new(); K.get(const { match std::ffi::CStr::from_bytes_with_nul(concat!($n, "\0").as_bytes()) { Ok(c) => c, Err(_) => panic!() } }, false) }}; }
/// msg!(object, "name:with:", Type = value, Type = value => Answer)
#[macro_export]
macro_rules! msg {
    ($o:expr, $n:literal $(, $t:ty = $v:expr)*) => { $crate::msg!($o, $n $(, $t = $v)* => ()) };
    ($o:expr, $n:literal $(, $t:ty = $v:expr)* => $r:ty) => {{
        const { let (b, mut i, mut n) = ($n.as_bytes(), 0, 0); while i < b.len() { if b[i] == b':' { n += 1; } i += 1; } assert!(n == <[&str]>::len(&[$(stringify!($t)),*]), "as many values as the name has colons"); }
        #[allow(unused_unsafe)] unsafe { std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn($crate::sys::objc::Id, $crate::sys::objc::Id $(, $t)*) -> $r>($crate::sys::objc::runtime().objc_msgSend)($o, $crate::name!($n) $(, $v)*) }
    }};
}
/// The same for an answer of more than sixteen bytes: a rectangle.
#[macro_export]
macro_rules! msg_rect {
    ($o:expr, $n:literal $(, $t:ty = $v:expr)*) => {{ #[allow(unused_unsafe)] unsafe { std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn($crate::sys::objc::Id, $crate::sys::objc::Id $(, $t)*) -> $crate::sys::objc::Rect>($crate::sys::objc::runtime().objc_msgSend_stret)($o, $crate::name!($n) $(, $v)*) } }};
}
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct Pair { pub x: f64, pub y: f64 }
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct Rect { pub at: Pair, pub size: Pair }
/// What is lent while it lives is given back at its end.
pub struct Pool(*mut c_void);
impl Pool { #[allow(clippy::new_without_default)] pub fn new() -> Pool { Pool(unsafe { (runtime().objc_autoreleasePoolPush)() }) } }
impl Drop for Pool { fn drop(&mut self) { unsafe { (runtime().objc_autoreleasePoolPop)(self.0); } } }
pub fn keep(o: Id) -> Id { if o.is_null() { o } else { unsafe { (runtime().objc_retain)(o) } } }
pub fn drop_it(o: Id) { if !o.is_null() { unsafe { (runtime().objc_release)(o); } } }
/// Lent until the end of the pool.
pub fn text(t: &str) -> Id { let c = std::ffi::CString::new(t.replace('\0', "")).unwrap(); msg!(class!("NSString"), "stringWithUTF8String:", *const c_char = c.as_ptr() => Id) }
pub fn read(t: Id) -> String { if t.is_null() { return String::new(); } let p = msg!(t, "UTF8String" => *const c_char); if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() } }
/// What an error says.
pub fn said(e: Id) -> String { if e.is_null() { return "?".into(); } read(msg!(e, "localizedDescription" => Id)) }
pub fn list(v: &[Id]) -> Id { msg!(class!("NSArray"), "arrayWithObjects:count:", *const Id = v.as_ptr(), usize = v.len() => Id) }
pub fn each(l: Id) -> Vec<Id> { if l.is_null() { return vec![]; } let n = msg!(l, "count" => usize); (0..n).map(|i| msg!(l, "objectAtIndex:", usize = i => Id)).collect() }
/// A class of ours, made from one of the system's: the messages it answers. The types: "v@:@" nothing for an object, "c@:@" yes or no.
pub fn make_class(from: Id, name: &CStr, answers: &[(&CStr, *const c_void, &CStr)]) -> Id {
    let r = runtime(); unsafe { let c = (r.objc_allocateClassPair)(from, name.as_ptr(), 0); if c.is_null() { return (r.objc_getClass)(name.as_ptr()); } for (n, f, t) in answers { (r.class_addMethod)(c, (r.sel_registerName)(n.as_ptr()), *f, t.as_ptr()); } (r.objc_registerClassPair)(c); c }
}
