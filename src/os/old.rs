//! A processor without AVX2 cannot run this program at all: it is told so before anything else runs, with instructions every
//! x86-64 processor has.
use std::arch::naked_asm;
#[cfg(target_os = "linux")]
mod end {
    use std::ffi::{c_char, c_int};
    unsafe extern "C" { pub fn execve(p: *const c_char, a: *const [*const c_char; 4], e: *const *const c_char) -> c_int; }
    #[repr(transparent)] pub struct Args(pub [*const c_char; 4]);
    unsafe impl Sync for Args {}
    pub static SHELL: [u8; 8] = *b"/bin/sh\0";
    pub static ARGS: Args = Args([c"sh".as_ptr(), c"-c".as_ptr(), c"T='This computer is too old for Jak X: its processor lacks AVX2 (Intel since 2013, AMD since 2015).\n\nCet ordinateur est trop ancien pour Jak X : son processeur n’a pas AVX2 (Intel depuis 2013, AMD depuis 2015).'; echo \"$T\" >&2; kdialog --title 'Jak X' --error \"$T\" 2>/dev/null || zenity --error --title 'Jak X' --text \"$T\" 2>/dev/null; exit 1".as_ptr(), std::ptr::null()]);
}
#[cfg(windows)]
mod end {
    use std::ffi::c_void;
    #[link(name = "user32")] unsafe extern "system" { pub fn MessageBoxA(w: *const c_void, t: *const u8, n: *const u8, k: u32) -> i32; }
    unsafe extern "system" { pub fn ExitProcess(c: u32) -> !; }
    pub static NAME: [u8; 6] = *b"Jak X\0";
    pub static TEXT: [u8; 97] = *b"This computer is too old for Jak X: its processor lacks AVX2 (Intel since 2013, AMD since 2015).\0";
}
/// AVX, FMA and the system's agreement; AVX2, BMI1 and BMI2.
#[unsafe(naked)]
unsafe extern "C" fn look() {
    #[cfg(target_os = "linux")]
    naked_asm!("push rbx", "mov r8, rdx", "xor eax, eax", "cpuid", "cmp eax, 7", "jb 2f", "mov eax, 1", "cpuid", "and ecx, 0x18001000", "cmp ecx, 0x18001000", "jne 2f", "mov eax, 7", "xor ecx, ecx", "cpuid", "and ebx, 0x128", "cmp ebx, 0x128", "jne 2f", "pop rbx", "ret",
        "2:", "mov rdx, r8", "lea rdi, [rip + {shell}]", "lea rsi, [rip + {args}]", "call {run}", "ud2", shell = sym end::SHELL, args = sym end::ARGS, run = sym end::execve);
    #[cfg(windows)]
    naked_asm!("push rbx", "xor eax, eax", "cpuid", "cmp eax, 7", "jb 2f", "mov eax, 1", "cpuid", "and ecx, 0x18001000", "cmp ecx, 0x18001000", "jne 2f", "mov eax, 7", "xor ecx, ecx", "cpuid", "and ebx, 0x128", "cmp ebx, 0x128", "jne 2f", "pop rbx", "ret",
        "2:", "sub rsp, 32", "xor ecx, ecx", "lea rdx, [rip + {text}]", "lea r8, [rip + {name}]", "mov r9d, 16", "call {say}", "mov ecx, 1", "call {end}", "ud2", text = sym end::TEXT, name = sym end::NAME, say = sym end::MessageBoxA, end = sym end::ExitProcess);
}
#[used]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array.00001"))]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCB"))]
static FIRST: unsafe extern "C" fn() = look;
