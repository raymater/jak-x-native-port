//! Compiles the shaders of src/video/shaders to SPIR-V, and for macOS writes them in Metal's language as well.
#[path = "src/os/mac/translate.rs"]
mod translate;
use std::{env, path::Path, process::Command};
fn main() {
    let (from, to) = (Path::new("src/video/shaders"), env::var("OUT_DIR").unwrap()); println!("cargo:rerun-if-changed=src/video/shaders\ncargo:rerun-if-changed=src/os/mac/translate.rs\ncargo:rerun-if-env-changed=PS2RT_METAL"); let mut metal = translate::HEAD.to_string();
    for f in std::fs::read_dir(from).unwrap().map(|f| f.unwrap().path()) {
        println!("cargo:rerun-if-changed={}", f.display()); let name = f.file_name().unwrap().to_str().unwrap().to_string();
        let mut forms = vec![(name.clone(), None)]; if name == "gs.frag" { forms.push(("gs_solid.frag".into(), Some("-DSOLID"))); forms.push(("gs_motion.frag".into(), Some("-DMOTION"))); }
        for (name, option) in forms {
            let out = Path::new(&to).join(name.clone() + ".spv"); let r = Command::new("glslangValidator").args(["-V", "--target-env", "vulkan1.3", "--quiet"]).args(option).arg("-o").arg(&out).arg(&f).output().expect("glslangValidator is needed to compile the shaders");
            if !r.status.success() { panic!("{}: {}", f.display(), String::from_utf8_lossy(&r.stdout)); }
            if name.starts_with("gather") || name.starts_with("pack") { continue; } // not for Metal, which has its own
            let plain = Command::new("glslangValidator").arg("-E").args(option).arg(&f).output().unwrap(); metal += &translate::shader(&out.file_stem().unwrap().to_str().unwrap().replace('.', "_"), &String::from_utf8_lossy(&plain.stdout));
        }
    }
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" || env::var("PS2RT_METAL").is_ok() { std::fs::write(Path::new(&to).join("shaders.metal"), metal + translate::TAIL).unwrap(); }
}
