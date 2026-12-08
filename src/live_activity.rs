use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Storage::FileSystem::{
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_SIZE,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveActivity {
    pub title: String,
    pub subtitle: String,
}

#[derive(Debug, Clone, Default)]
pub struct LiveActivityUpdate {
    pub active: Option<LiveActivity>,
    pub completed_title: Option<String>,
}

pub struct LiveActivityController {
    pub latest: Arc<Mutex<LiveActivityUpdate>>,
    stop_flag: Arc<AtomicBool>,
}

impl Drop for LiveActivityController {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
    }
}

/// Parses quick timer inputs such as `/t 10m Uống nước`, `10m Nghỉ mắt`, `90s`, or `1h Họp`.
pub fn parse_quick_timer(raw: &str) -> Option<(u32, String)> {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("/t") {
        if rest.is_empty() || rest.starts_with(char::is_whitespace) {
            s = rest.trim();
        }
    }
    if s.is_empty() {
        return None;
    }
    let mut parts = s.splitn(2, char::is_whitespace);
    let dur_tok = parts.next()?.trim();
    let label = parts.next().unwrap_or("").trim().to_string();

    let (num_str, mult) = if let Some(n) = dur_tok.strip_suffix(['s', 'S']) {
        (n, 1u32)
    } else if let Some(n) = dur_tok.strip_suffix(['m', 'M']) {
        (n, 60u32)
    } else {
        (dur_tok.strip_suffix(['h', 'H'])?, 3600u32)
    };
    if num_str.is_empty() || !num_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let val: u32 = num_str.parse().ok()?;
    let secs = val.saturating_mul(mult).clamp(1, 12 * 3600);
    if val == 0 {
        return None;
    }
    Some((secs, label))
}

pub fn default_notes_path() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    let docs = home.join("Documents");
    if docs.is_dir() {
        docs.join("DynamicIsland_Notes.md")
    } else {
        home.join("DynamicIsland_Notes.md")
    }
}

pub fn resolve_notes_path(custom_path: &str) -> PathBuf {
    let trimmed = custom_path.trim();
    if trimmed.is_empty() {
        default_notes_path()
    } else {
        PathBuf::from(trimmed)
    }
}

pub fn append_quick_note(custom_path: &str, text: &str) -> Result<PathBuf, String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Err("Empty note".to_string());
    }
    let path = resolve_notes_path(custom_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let st = unsafe { GetLocalTime() };
    let line = format!(
        "- [{:04}-{:02}-{:02} {:02}:{:02}] {}\n",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, clean
    );
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    file.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

fn downloads_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")?;
    let dir = PathBuf::from(home).join("Downloads");
    dir.is_dir().then_some(dir)
}

fn is_download_temp_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "crdownload" | "part" | "opdownload" | "tmp"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadSnapshot {
    pub file_name: String,
    pub display_name: String,
    pub bytes: u64,
}

/// Scans `dir` for the newest active browser download temporary file modified within `max_age_secs`.
pub fn detect_active_download_in_dir(dir: &Path, max_age_secs: u64) -> Option<DownloadSnapshot> {
    let entries = fs::read_dir(dir).ok()?;
    let now = std::time::SystemTime::now();
    let mut best: Option<(std::time::SystemTime, DownloadSnapshot)> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !is_download_temp_ext(ext) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let Ok(modified) = meta.modified() else {
            continue;
        };
        if let Ok(age) = now.duration_since(modified) {
            if age.as_secs() > max_age_secs {
                continue;
            }
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        let display_name = file_name
            .rsplit_once('.')
            .map(|(stem, _)| stem.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| file_name.clone());
        let snap = DownloadSnapshot {
            file_name,
            display_name,
            bytes: meta.len(),
        };
        if best.as_ref().is_none_or(|(t, _)| modified > *t) {
            best = Some((modified, snap));
        }
    }
    best.map(|(_, s)| s)
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

pub fn start_live_activity_service(hwnd_raw: isize, msg_id: u32) -> LiveActivityController {
    let latest = Arc::new(Mutex::new(LiveActivityUpdate::default()));
    let stop_flag = Arc::new(AtomicBool::new(false));

    let latest_bg = latest.clone();
    let stop_bg = stop_flag.clone();

    let _ = std::thread::Builder::new()
        .name("live-activity".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let Some(dir) = downloads_dir() else {
                return;
            };
            let wide: Vec<u16> = dir
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let change_handle = unsafe {
                FindFirstChangeNotificationW(
                    PCWSTR(wide.as_ptr()),
                    false,
                    FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE,
                )
            };
            let Ok(notify_h) = change_handle else {
                return;
            };
            if notify_h.is_invalid() {
                return;
            }

            let mut prev_active: Option<(String, String, u64, Instant)> = None;
            let mut last_posted: Option<LiveActivity> = None;

            while !stop_bg.load(Ordering::Relaxed) {
                let wait_ms = if prev_active.is_some() { 800 } else { 30_000 };
                let waited = unsafe { WaitForSingleObject(notify_h, wait_ms) };
                if stop_bg.load(Ordering::Relaxed) {
                    break;
                }
                if waited == WAIT_OBJECT_0 {
                    unsafe {
                        let _ = FindNextChangeNotification(notify_h);
                    }
                }

                let snap = detect_active_download_in_dir(&dir, 45);
                let mut completed_title = None;
                let next_activity = match snap {
                    Some(s) => {
                        let now = Instant::now();
                        let speed_txt = match prev_active {
                            Some((ref prev_file, _, prev_bytes, prev_at))
                                if prev_file == &s.file_name =>
                            {
                                let dt = now.duration_since(prev_at).as_secs_f64();
                                if dt > 0.2 && s.bytes > prev_bytes {
                                    let bps = ((s.bytes - prev_bytes) as f64 / dt) as u64;
                                    format!(" · {}/s", format_bytes(bps))
                                } else {
                                    String::new()
                                }
                            }
                            _ => String::new(),
                        };
                        prev_active = Some((s.file_name, s.display_name.clone(), s.bytes, now));
                        Some(LiveActivity {
                            title: s.display_name,
                            subtitle: format!("{}{}", format_bytes(s.bytes), speed_txt),
                        })
                    }
                    None => {
                        if let Some((_, disp, bytes, _)) = prev_active.take() {
                            if bytes > 0 {
                                completed_title = Some(disp);
                            }
                        }
                        None
                    }
                };

                if next_activity != last_posted || completed_title.is_some() {
                    last_posted = next_activity.clone();
                    if let Ok(mut g) = latest_bg.lock() {
                        g.active = next_activity;
                        if completed_title.is_some() {
                            g.completed_title = completed_title;
                        }
                    }
                    unsafe {
                        let _ = PostMessageW(
                            HWND(hwnd_raw as *mut _),
                            msg_id,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            }

            unsafe {
                let _ = FindCloseChangeNotification(notify_h);
            }
        });

    LiveActivityController { latest, stop_flag }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quick_timer_formats() {
        assert_eq!(
            parse_quick_timer("/t 10m Uống nước"),
            Some((600, "Uống nước".to_string()))
        );
        assert_eq!(
            parse_quick_timer("90s Luộc trứng"),
            Some((90, "Luộc trứng".to_string()))
        );
        assert_eq!(parse_quick_timer("1h Họp"), Some((3600, "Họp".to_string())));
        assert_eq!(parse_quick_timer("5m"), Some((300, String::new())));
        assert_eq!(parse_quick_timer("Ghi chú bình thường"), None);
        assert_eq!(parse_quick_timer("0m Test"), None);
    }

    #[test]
    fn detects_active_download_temp_files() {
        let dir = std::env::temp_dir().join(format!("di-dl-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("normal.txt"), b"hello").unwrap();
        assert_eq!(detect_active_download_in_dir(&dir, 60), None);

        fs::write(dir.join("archive.zip.crdownload"), vec![0u8; 4096]).unwrap();
        let snap = detect_active_download_in_dir(&dir, 60).expect("should detect .crdownload");
        assert_eq!(snap.file_name, "archive.zip.crdownload");
        assert_eq!(snap.display_name, "archive.zip");
        assert_eq!(snap.bytes, 4096);
        let _ = fs::remove_dir_all(&dir);
    }
}
