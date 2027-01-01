/// Functions that generated code calls.
macro_rules! called { ($(fn $n:ident($($a:ident: $t:ty),*) $(-> $r:ty)? $b:block)*) => { $(
    #[cfg(target_arch = "x86_64")] extern "sysv64-unwind" fn $n($($a: $t),*) $(-> $r)? $b
    #[cfg(target_arch = "x86")] extern "C" fn $n($($a: $t),*) $(-> $r)? { match $crate::core::stop::guard(move || $b) { Ok(r) => r, Err(e) => $crate::core::stop::leave(&e) } } // an error cannot travel through generated code here
)* } }
pub mod arena;
pub mod ee_jit;
pub mod vu_emit;
pub mod vu_jit;
#[cfg(target_arch = "x86_64")]
pub mod x64;
#[cfg(target_arch = "x86")]
#[path = "x86.rs"]
pub mod x64;
