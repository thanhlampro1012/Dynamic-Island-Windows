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
//! `{"v":1,"app":"PieWheel","kind":"info"|"error"|"clip_quiet"|"quick_capture"|"mic_mute"|"snaplens"|"document_search"|"prewarm","title":"…","body":"…","ms":1500}`.
//! Bên nhận trả `1` nếu đã xử lý, `0` để bên gửi tự xử lý theo cách cũ.

pub use crate::protocol::{parse, Msg, MAGIC, MAX_BYTES};
use crate::protocol::snaplens_request;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, SendMessageTimeoutW, SMTO_ABORTIFHUNG, SMTO_BLOCK, WM_COPYDATA,
};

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
