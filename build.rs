use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            let candidate = dir.join("x64").join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon_path = manifest_dir.join("icons").join("icon.ico");
    if !icon_path.is_file() {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_file = out_dir.join("app_icon.rc");

    let escaped = icon_path.to_string_lossy().replace('\\', "\\\\");
    let rc_content = format!("1 ICON \"{escaped}\"\n");
    if fs::write(&rc_file, rc_content).is_err() {
        return;
    }

    let (status, res_file) = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        let file = out_dir.join("app_icon.o");
        let status = Command::new("windres.exe")
            .args(["-O", "coff", "-i"])
            .arg(&rc_file)
            .arg("-o")
            .arg(&file)
            .status();
        (status, file)
    } else if let Some(rc) = find_rc_exe() {
        let file = out_dir.join("app_icon.res");
        let status = Command::new(rc)
            .args(["/nologo", "/fo"])
            .arg(&file)
            .arg(&rc_file)
            .status();
        (status, file)
    } else {
        println!("cargo:warning=rc.exe not found; skipping .exe icon resource embed");
        return;
    };

    if matches!(status, Ok(s) if s.success()) && res_file.is_file() {
        println!("cargo:rustc-link-arg-bins={}", res_file.display());
    } else {
        println!("cargo:warning=Failed to compile the Windows icon resource");
    }
}
