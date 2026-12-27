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

    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=rc.exe not found; skipping .exe icon resource embed");
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_file = out_dir.join("app_icon.rc");
    let res_file = out_dir.join("app_icon.res");

    let escaped = icon_path.to_string_lossy().replace('\\', "\\\\");
    let rc_content = format!("1 ICON \"{escaped}\"\n");
    if fs::write(&rc_file, rc_content).is_err() {
        return;
    }

    let status = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status();

    if matches!(status, Ok(s) if s.success()) && res_file.is_file() {
        // link.exe reads .res directly. MinGW needs a COFF object.
        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            let obj = out_dir.join("app_icon.o");
            let machine = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
                Ok("x86") => "X86",
                Ok("aarch64") => "ARM64",
                _ => "X64",
            };
            let cvtres = PathBuf::from(env::var_os("SystemRoot").unwrap_or_default())
                .join(r"Microsoft.NET\Framework64\v4.0.30319\cvtres.exe");
            let converted = Command::new(cvtres)
                .arg("/NOLOGO")
                .arg(format!("/MACHINE:{machine}"))
                .arg(format!("/OUT:{}", obj.display()))
                .arg(&res_file)
                .status()
                .is_ok_and(|s| s.success())
                || Command::new("windres")
                    .args(["-J", "res", "-O", "coff", "-i"])
                    .arg(&res_file)
                    .arg("-o")
                    .arg(&obj)
                    .status()
                    .is_ok_and(|s| s.success());
            if converted && obj.is_file() {
                println!("cargo:rustc-link-arg-bins={}", obj.display());
            } else {
                println!("cargo:warning=Cannot convert icon to COFF, skipping GNU icon resource");
            }
        } else {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
    }
}
