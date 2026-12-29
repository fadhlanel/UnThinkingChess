use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(kits) {
        for e in entries.flatten() {
            let p = e.path().join("x64").join("rc.exe");
            if p.exists() {
                candidates.push(p);
            }
        }
    }
    candidates.sort();
    candidates.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=res/unthinkingchess.rc");
    println!("cargo:rerun-if-changed=../assets/unthinkingchess.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico_path = manifest_dir.parent().unwrap().join("assets").join("unthinkingchess.ico");
    if !ico_path.exists() {
        panic!("Missing icon file: {}", ico_path.display());
    }
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_file = out_dir.join("unthinkingchess.rc");
    let res_file = out_dir.join("unthinkingchess.res");
    std::fs::write(&rc_file, format!("1 ICON \"{ico_escaped}\"\r\n"))
        .expect("Failed to write generated resource script");

    let rc_bin = find_rc_exe().unwrap_or_else(|| PathBuf::from("rc.exe"));
    let output = Command::new(&rc_bin)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .output()
        .unwrap_or_else(|e| panic!("Failed to invoke rc.exe ({}): {e}", rc_bin.display()));
    if !output.status.success() || !res_file.exists() {
        panic!(
            "rc.exe failed ({}): stdout={} stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    println!("cargo:warning=Embedded Windows icon from {}", ico_path.display());
    println!("cargo:rustc-link-arg-bins={}", res_file.display());
}
