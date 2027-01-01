//! Fatal errors of the emulated machine. They unwind from wherever they are raised, generated code included, up to the
//! thread's outermost loop, which reports them: a missing feature must never be hidden.
use std::any::Any;
pub struct Stop(pub String);
#[cold]
pub fn raise(message: String) -> ! {
    std::panic::resume_unwind(Box::new(Stop(message)))
}
#[macro_export]
macro_rules! stop {
    ($($t:tt)*) => { $crate::core::stop::raise(format!($($t)*)) };
}
/// Text of whatever ended a `catch_unwind`.
pub fn message(e: &(dyn Any + Send)) -> String {
    if let Some(s) = e.downcast_ref::<Stop>() { s.0.clone() }
    else if let Some(s) = e.downcast_ref::<String>() { format!("internal error: {s}") }
    else if let Some(s) = e.downcast_ref::<&str>() { format!("internal error: {s}") }
    else { "unknown error".into() }
}
/// Runs `f` and turns a stop into its message.
pub fn guard<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| message(&*e))
}
/// Ends the program at once, and says why.
pub fn leave(e: &str) -> ! { eprintln!("error: {e}"); if std::env::args().count() == 2 { crate::sys::alert(e); } std::process::exit(1) }
/// An environment variable, for settings and diagnosis.
pub fn env(name: &str) -> Option<String> { std::env::var(name).ok() }
pub fn env_on(name: &str) -> bool { std::env::var_os(name).is_some() }
pub fn number(t: &str) -> u64 {
    let t = t.trim(); let (t, base) = match t.strip_prefix("0x") { Some(h) => (h, 16), None => (t, 10) };
    let end = t.find(|c: char| !c.is_digit(base)).unwrap_or(t.len()); u64::from_str_radix(&t[..end], base).unwrap_or(0)
}
pub fn env_number(name: &str) -> Option<u64> { env(name).map(|v| number(&v)) }
