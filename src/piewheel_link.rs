//! Liên kết 2 chiều với **PieWheel** (radial menu cùng hệ sinh thái) qua `WM_COPYDATA`.
//!
//! Chia việc giữa 2 app để không trùng tính năng:
//! - PieWheel → Island: thông báo kết quả (nộp bài, OCR, ghim ảnh…) hiện trên HUD của Island
//!   thay cho balloon ở khay; và yêu cầu "tạm bỏ qua clipboard" khi PieWheel dùng clipboard
//!   tạm (Text Tools, copy link…) để lịch sử Clip / Mini Preview không bị rác.
//!   Vòng phụ của PieWheel cũng mở *Ghi chú nhanh* và *Tắt mic* của Island, thay cho phím tắt
//!   toàn máy (Island không đăng ký `RegisterHotKey` nào để khỏi cướp phím của app khác).
//! - Island → PieWheel: nút *Chụp vùng* gọi SnapLens của PieWheel (có OCR / QR / ghim ảnh /
//!   bóc bảng); PieWheel không chạy thì mới mở Snipping Tool (`ms-screenclip:`).
//! - Theme / font: PieWheel tự đọc `%APPDATA%\DynamicRust\config.json` của Island.
//!
//! Gói tin: `COPYDATASTRUCT.dwData` = [`MAGIC`] (`"PWHE"`), `lpData` = JSON UTF-8:
//! `{"v":1,"app":"PieWheel","kind":"info"|"error"|"clip_quiet"|"quick_capture"|"mic_mute"|"snaplens","title":"…","body":"…","ms":1500}`.
//! Bên nhận trả `1` nếu đã xử lý, `0` để bên gửi tự xử lý theo cách cũ.

use serde::{Deserialize, Serialize};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, SendMessageTimeoutW, SMTO_ABORTIFHUNG, SMTO_BLOCK, WM_COPYDATA,
};

pub const MAGIC: usize = 0x5057_4845; // "PWHE"
/// Gói tin lớn hơn mức này bị bỏ qua (chống dữ liệu rác).
pub const MAX_BYTES: usize = 16 * 1024;
/// Thời gian tối đa được phép "tạm bỏ qua clipboard" cho 1 yêu cầu.
pub const MAX_QUIET_MS: u64 = 5_000;
const MAX_TITLE: usize = 60;
const MAX_BODY: usize = 160;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Wire {
    v: u8,
    app: String,
    kind: String,
    title: String,
    body: String,
    ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// Hiện thông báo của PieWheel trên HUD.
    Notify {
        title: String,
        body: String,
        error: bool,
    },
    /// Bỏ qua thay đổi clipboard trong `ms` mili-giây tới.
    ClipQuiet { ms: u64 },
    /// Mở ô Ghi chú nhanh & Hẹn giờ (thay cho phím tắt toàn máy Ctrl+Shift+N cũ).
    QuickCapture,
    DocumentSearch(String),
    /// Tắt / bật micro toàn máy (thay cho Ctrl+Shift+M cũ).
    MicMute,
}

/// Gộp nhiều dòng thành 1 dòng ngắn gọn cho HUD.
fn one_line(s: &str, max: usize) -> String {
    let joined = s
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let clean: String = joined.chars().filter(|c| !c.is_control()).collect();
    if clean.chars().count() > max {
        let mut t: String = clean.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    } else {
        clean
    }
}

pub fn parse(bytes: &[u8]) -> Option<Msg> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return None;
    }
    let w: Wire = serde_json::from_slice(bytes).ok()?;
    if w.v != 1 {
        return None;
    }
    match w.kind.as_str() {
        "info" | "error" => {
            let title = one_line(&w.title, MAX_TITLE);
            let body = one_line(&w.body, MAX_BODY);
            if title.is_empty() && body.is_empty() {
                return None;
            }
            Some(Msg::Notify {
                title,
                body,
                error: w.kind == "error",
            })
        }
        "clip_quiet" => Some(Msg::ClipQuiet {
            ms: w.ms.clamp(1, MAX_QUIET_MS),
        }),
        "quick_capture" => Some(Msg::QuickCapture),
        "document_search" if w.app == "PieWheel" => Some(Msg::DocumentSearch(
            w.body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(160)
                .collect(),
        )),
        "mic_mute" => Some(Msg::MicMute),
        _ => None,
    }
}

/// JSON yêu cầu PieWheel mở SnapLens.
pub fn snaplens_request() -> String {
    serde_json::to_string(&Wire {
        v: 1,
        app: "DynamicIsland".into(),
        kind: "snaplens".into(),
        ..Default::default()
    })
    .unwrap_or_default()
}

/// Nhờ PieWheel mở SnapLens. `true` = PieWheel đang chạy và đã nhận.
pub fn request_snaplens(from: HWND) -> bool {
    unsafe {
        let Ok(pw) = FindWindowW(w!("PieWheelOverlay"), PCWSTR::null()) else {
            return false;
        };
        if pw.0.is_null() {
            return false;
        }
        // Island đang giữ foreground (người dùng vừa bấm nút) → nhường cho PieWheel để
        // lớp khoanh vùng nhận phím Esc / Enter.
        let mut pid = 0u32;
        GetWindowThreadProcessId(pw, Some(&mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        let json = snaplens_request();
        let cds = COPYDATASTRUCT {
            dwData: MAGIC,
            cbData: json.len() as u32,
            lpData: json.as_ptr() as *mut _,
        };
        let mut result = 0usize;
        let ok = SendMessageTimeoutW(
            pw,
            WM_COPYDATA,
            WPARAM(from.0 as usize),
            LPARAM(&cds as *const _ as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            500,
            Some(&mut result),
        );
        ok.0 != 0 && result == 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_spells_pwhe() {
        assert_eq!(&(MAGIC as u32).to_be_bytes(), b"PWHE");
    }

    #[test]
    fn parses_notify() {
        let m = parse(
            r#"{"v":1,"app":"PieWheel","kind":"info","title":"Nộp bài","body":"Đã nộp Lab3\nBài cũ đã cất vào _DaNop/"}"#
                .as_bytes(),
        );
        assert_eq!(
            m,
            Some(Msg::Notify {
                title: "Nộp bài".into(),
                body: "Đã nộp Lab3 · Bài cũ đã cất vào _DaNop/".into(),
                error: false,
            })
        );
        let m = parse(r#"{"v":1,"kind":"error","title":"Lỗi"}"#.as_bytes()).unwrap();
        assert!(matches!(m, Msg::Notify { error: true, .. }));
    }

    #[test]
    fn parses_quiet_and_clamps() {
        assert_eq!(
            parse(br#"{"v":1,"kind":"clip_quiet","ms":1500}"#),
            Some(Msg::ClipQuiet { ms: 1500 })
        );
        assert_eq!(
            parse(br#"{"v":1,"kind":"clip_quiet","ms":999999}"#),
            Some(Msg::ClipQuiet { ms: MAX_QUIET_MS })
        );
    }

    #[test]
    fn parses_island_commands() {
        assert_eq!(
            parse(br#"{"v":1,"app":"PieWheel","kind":"quick_capture"}"#),
            Some(Msg::QuickCapture)
        );
        assert_eq!(parse(br#"{"v":1,"kind":"mic_mute"}"#), Some(Msg::MicMute));
    }

    #[test]
    fn rejects_junk() {
        assert_eq!(parse(b""), None);
        assert_eq!(parse(b"not json"), None);
        assert_eq!(parse(br#"{"v":2,"kind":"info","title":"x"}"#), None);
        assert_eq!(parse(br#"{"v":1,"kind":"rm -rf","title":"x"}"#), None);
        assert_eq!(parse(br#"{"v":1,"kind":"info"}"#), None);
        assert_eq!(parse(&vec![b' '; MAX_BYTES + 1]), None);
    }

    #[test]
    fn long_text_is_trimmed() {
        let body = "a".repeat(500);
        let json = format!(r#"{{"v":1,"kind":"info","title":"t","body":"{body}"}}"#);
        let Some(Msg::Notify { body, .. }) = parse(json.as_bytes()) else {
            panic!()
        };
        assert_eq!(body.chars().count(), MAX_BODY);
        assert!(body.ends_with('…'));
    }

    #[test]
    fn snaplens_request_is_v1() {
        let v: serde_json::Value = serde_json::from_str(&snaplens_request()).unwrap();
        assert_eq!(v["v"], 1);
        assert_eq!(v["kind"], "snaplens");
    }
}
