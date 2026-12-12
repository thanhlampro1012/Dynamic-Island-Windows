use crate::lyrics::WinHttpClient;
use std::{
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::{
    Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    },
    System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ},
    UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION},
};

const APPS: [(&str, &str); 3] = [
    ("Dynamic Island", "thanhlampro1012/Dynamic-Island-Windows"),
    ("PieWheel", "thanhlampro1012/PieWheel-Windows"),
    ("Kensaku", "yjid/kensaku"),
];

fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse().ok();
    let value = [next()?, next()?, next()?];
    parts.next().is_none().then_some(value)
}

fn wheel_version() -> Option<String> {
    let mut buf = [0u16; 64];
    let mut bytes = std::mem::size_of_val(&buf) as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PieWheel"),
            w!("DisplayVersion"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
        .ok()
        .ok()?;
    }
    String::from_utf16(&buf[..buf.iter().position(|&c| c == 0)?]).ok()
}

fn product_version(path: &Path) -> Option<String> {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let name = PCWSTR(wide.as_ptr());
    unsafe {
        let size = GetFileVersionInfoSizeW(name, None);
        if !(1..=1024 * 1024).contains(&size) {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(name, 0, size, buf.as_mut_ptr().cast()).ok()?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0;
        if !VerQueryValueW(buf.as_ptr().cast(), w!("\\"), &mut ptr, &mut len).as_bool()
            || ptr.is_null()
            || len < std::mem::size_of::<VS_FIXEDFILEINFO>() as u32
        {
            return None;
        }
        let info = ptr.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        let (hi, lo) = (info.dwProductVersionMS, info.dwProductVersionLS);
        Some(format!("{}.{}.{}", hi >> 16, hi & 65535, lo >> 16))
    }
}

fn latest(http: &mut WinHttpClient, repo: &str) -> Option<String> {
    let (status, body) = http
        .get(
            "api.github.com",
            &format!("/repos/{repo}/releases/latest"),
            "Accept: application/vnd.github+json\r\nUser-Agent: Dynamic-Island-Windows\r\n",
        )
        .ok()?;
    if status != 200 {
        return None;
    }
    let json = serde_json::from_str::<serde_json::Value>(&body).ok()?;
    let tag = json["tag_name"].as_str()?;
    version(tag)?;
    Some(tag.to_string())
}

fn status(vi: bool, local: Option<&str>, remote: Option<&str>) -> &'static str {
    let Some(new) = remote.and_then(version) else {
        return if vi {
            "Không lấy được bản mới"
        } else {
            "Check failed"
        };
    };
    let Some(current) = local.and_then(version) else {
        return if vi {
            "Chưa rõ bản cài"
        } else {
            "Unknown installation"
        };
    };
    match (vi, new > current) {
        (true, true) => "Có bản mới",
        (false, true) => "Update available",
        (true, false) => "Đã cập nhật",
        (false, false) => "Up to date",
    }
}

pub fn check(vi: bool, cli: Option<PathBuf>) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let installed = [
            Some(env!("CARGO_PKG_VERSION").to_owned()),
            wheel_version(),
            crate::documents::kensaku_paths(cli.as_deref())
                .find(|p| p.is_file())
                .and_then(|path| product_version(&path)),
        ];
        let mut http = WinHttpClient::new_with_timeouts(2000, 2500);
        let mut msg = if vi {
            "Bản cài → GitHub".to_owned()
        } else {
            "Installed → GitHub".to_owned()
        };
        for ((name, repo), local) in APPS.into_iter().zip(installed) {
            let tag = latest(&mut http, repo);
            let state = status(vi, local.as_deref(), tag.as_deref());
            msg.push_str(&format!(
                "\n\n{name}    {} → {}    ({state})",
                local.as_deref().unwrap_or("?"),
                tag.as_deref().unwrap_or("?")
            ));
        }
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(msg),
                w!("Dynamic Island"),
                MB_ICONINFORMATION,
            );
        }
        BUSY.store(false, Ordering::Relaxed);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_releases() {
        assert_eq!(
            status(false, Some("1.9.9"), Some("v1.10.0")),
            "Update available"
        );
        assert_eq!(status(false, Some("1.10.0"), Some("v1.10.0")), "Up to date");
        assert_eq!(status(false, None, Some("v1.10.0")), "Unknown installation");
        assert_eq!(
            status(false, Some("1.0.0"), Some("v2.0.0-beta")),
            "Check failed"
        );
        assert_eq!(status(false, Some("1.0.0"), None), "Check failed");
    }
    #[test]
    #[ignore = "requires live GitHub releases"]
    fn live_releases() {
        let mut http = WinHttpClient::new_with_timeouts(3000, 5000);
        for (name, repo) in APPS {
            let tag = latest(&mut http, repo);
            println!("{name} {tag:?}");
            assert!(tag.is_some(), "{name}");
        }
    }
}
