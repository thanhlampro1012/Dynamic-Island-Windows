use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::{implement, w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND,
    LPARAM, RECT, S_OK,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, GetSysColor, MonitorFromWindow, COLOR_HOTLIGHT, COLOR_WINDOW,
    COLOR_WINDOWTEXT, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize, DROPEFFECT,
    DROPEFFECT_COPY, DROPEFFECT_LINK,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_DWORD,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN,
    VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    BHID_DataObject, IShellItem, SHCreateItemFromParsingName, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, FindWindowExW, FindWindowW,
    GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, ShowWindow,
    SwitchToThisWindow, SystemParametersInfoW, ASFW_ANY, GWL_STYLE, SPI_GETHIGHCONTRAST,
    SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WS_CAPTION,
    WS_THICKFRAME,
};

fn wide_eq_ascii(wide: &[u16], ascii: &str) -> bool {
    let b = ascii.as_bytes();
    wide.len() == b.len() && wide.iter().zip(b.iter()).all(|(&w, &c)| w == c as u16)
}

/// Kiểm tra có ứng dụng toàn màn hình (game / video) đang phủ màn hình chứa cửa sổ không.
pub fn is_fullscreen_app_active(self_hwnd: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == self_hwnd {
            return false;
        }
        if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }

        let mut cls_buf = [0u16; 64];
        let cls_len = GetClassNameW(fg, &mut cls_buf);
        if cls_len > 0 {
            let cls = &cls_buf[..cls_len as usize];
            if wide_eq_ascii(cls, "Progman")
                || wide_eq_ascii(cls, "WorkerW")
                || wide_eq_ascii(cls, "Shell_TrayWnd")
                || wide_eq_ascii(cls, "Shell_SecondaryTrayWnd")
                || wide_eq_ascii(cls, "NotifyIconOverflowWindow")
                || wide_eq_ascii(cls, "TaskListThumbnailWnd")
                || wide_eq_ascii(cls, "Windows.UI.Core.CoreWindow")
            {
                return false;
            }
        }

        let mut cloaked: i32 = 0;
        if DwmGetWindowAttribute(
            fg,
            DWMWA_CLOAKED,
            &mut cloaked as *mut i32 as *mut c_void,
            std::mem::size_of::<i32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return false;
        }

        let self_mon = MonitorFromWindow(self_hwnd, MONITOR_DEFAULTTONEAREST);
        let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        if self_mon != fg_mon {
            return false;
        }

        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(fg_mon, &mut mi).as_bool() {
            return false;
        }

        let mut rc = RECT::default();
        if DwmGetWindowAttribute(
            fg,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rc as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
            && GetWindowRect(fg, &mut rc).is_err()
        {
            return false;
        }

        let mon = mi.rcMonitor;
        let covers_mon = rc.left <= mon.left + 2
            && rc.top <= mon.top + 2
            && rc.right >= mon.right - 2
            && rc.bottom >= mon.bottom - 2;
        if !covers_mon {
            return false;
        }

        let work = mi.rcWork;
        let has_visible_taskbar = work.left != mon.left
            || work.top != mon.top
            || work.right != mon.right
            || work.bottom != mon.bottom;
        if has_visible_taskbar {
            return true;
        }

        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        (style & WS_CAPTION.0) == 0 || (style & WS_THICKFRAME.0) == 0
    }
}

const RUN_KEY_PATH: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: PCWSTR = w!("Rustamic");

/// Windows đang để ứng dụng ở chế độ sáng hay không. Không đọc được thì coi là tối.
pub fn apps_use_light_theme() -> bool {
    personalize_dword(w!("AppsUseLightTheme")) == Some(1)
}

/// Mục "Transparency effects" của Windows. Không đọc được thì coi như đang bật.
pub fn transparency_effects() -> bool {
    personalize_dword(w!("EnableTransparency")) != Some(0)
}

fn personalize_dword(name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut c_void),
            Some(&mut size),
        )
        .is_ok()
        .then_some(value)
    }
}

pub struct HighContrastColors {
    pub window: crate::renderer::Rgba,
    pub text: crate::renderer::Rgba,
    pub link: crate::renderer::Rgba,
}

/// Bộ màu của chế độ tương phản cao, `None` khi chế độ này đang tắt.
pub fn high_contrast_colors() -> Option<HighContrastColors> {
    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let color = |index| {
        let c = unsafe { GetSysColor(index) };
        crate::renderer::Rgba::u8(c as u8, (c >> 8) as u8, (c >> 16) as u8, 1.0)
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some(&mut hc as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    hc.dwFlags
        .contains(HCF_HIGHCONTRASTON)
        .then(|| HighContrastColors {
            window: color(COLOR_WINDOW),
            text: color(COLOR_WINDOWTEXT),
            link: color(COLOR_HOTLIGHT),
        })
}

pub fn is_start_with_windows() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let exists = RegQueryValueExW(hkey, RUN_VALUE_NAME, None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_start_with_windows(enable: bool) -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY_PATH, 0, KEY_SET_VALUE, &mut hkey).is_err() {
            return false;
        }
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let raw_path = exe.to_string_lossy();
                if raw_path.is_empty() || raw_path.contains('"') || raw_path.contains('\0') {
                    false
                } else {
                    let cmd = format!("\"{raw_path}\"");
                    let mut wide: Vec<u16> = cmd.encode_utf16().collect();
                    wide.push(0);
                    let bytes = std::slice::from_raw_parts(
                        wide.as_ptr() as *const u8,
                        wide.len() * std::mem::size_of::<u16>(),
                    );
                    RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(bytes)).is_ok()
                }
            } else {
                false
            }
        } else {
            let _ = RegDeleteValueW(hkey, RUN_VALUE_NAME);
            true
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

pub fn open_file_path(path: &str) -> bool {
    if path.trim().is_empty() {
        return false;
    }
    let mut wide: Vec<u16> = path.encode_utf16().collect();
    wide.push(0);
    unsafe {
        let opened = ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        opened.0 as isize > 32
    }
}

/// Giờ hiện tại dạng `HH:MM` theo giờ địa phương.
pub fn local_time_hm() -> String {
    let st = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", st.wHour, st.wMinute)
}

/// Thông tin hình học thời gian thực của Taskbar cạnh dưới (bám từng pixel khi trượt Auto-Hide).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskbarGeometry {
    /// Chiều cao toàn phần của thanh Taskbar (physical px, vd 60px ở 125% DPI).
    pub full_height_px: i32,
    /// Chiều cao phần Taskbar đang lộ thực tế trên màn hình (`0..=full_height_px`).
    /// Khi Auto-Hide ẩn hẳn thường bằng `0..=2 px`; lúc trượt lên/xuống đổi mượt từng pixel.
    pub exposed_px: i32,
    /// Khoảng cách từ mép phải màn hình sang bên trái vùng khay hệ thống (`TrayNotifyWnd` + nút MuBar nếu có), physical px.
    pub right_inset_px: i32,
}

/// Cache handle & kích thước màn hình để mỗi lần poll Taskbar chỉ chạy đúng 1 lệnh `GetWindowRect`
/// (< 1.5 µs, ~0.00% CPU) thay vì gọi lặp 6–8 Win32 API mỗi tick.
pub struct TaskbarCache {
    tray: HWND,
    notify_wnd: HWND,
    mubar_wnd: HWND,
    mon: RECT,
    work_bottom: i32,
    right_inset_px: i32,
    last_refresh: Option<std::time::Instant>,
}

impl Default for TaskbarCache {
    fn default() -> Self {
        Self {
            tray: HWND::default(),
            notify_wnd: HWND::default(),
            mubar_wnd: HWND::default(),
            mon: RECT::default(),
            work_bottom: 0,
            right_inset_px: 266,
            last_refresh: None,
        }
    }
}

impl TaskbarCache {
    pub fn tray_hwnd(&self) -> HWND {
        self.tray
    }

    pub fn monitor_bottom(&self) -> i32 {
        self.mon.bottom
    }

    pub fn invalidate(&mut self) {
        self.last_refresh = None;
        self.tray = HWND::default();
        self.notify_wnd = HWND::default();
        self.mubar_wnd = HWND::default();
    }

    fn refresh_static(&mut self, hwnd: HWND) -> bool {
        unsafe {
            let mon_h = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(mon_h, &mut mi).as_bool() {
                return false;
            }
            self.mon = mi.rcMonitor;
            self.work_bottom = mi.rcWork.bottom;

            if self.tray.0.is_null() || !IsWindow(self.tray).as_bool() {
                self.tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or_default();
                self.notify_wnd = HWND::default();
            }
            if !self.tray.0.is_null()
                && (self.notify_wnd.0.is_null() || !IsWindow(self.notify_wnd).as_bool())
            {
                self.notify_wnd = FindWindowExW(
                    self.tray,
                    HWND::default(),
                    w!("TrayNotifyWnd"),
                    PCWSTR::null(),
                )
                .unwrap_or_default();
            }
            if self.mubar_wnd.0.is_null() || !IsWindow(self.mubar_wnd).as_bool() {
                self.mubar_wnd = FindWindowW(w!("MuBar.Bar"), PCWSTR::null()).unwrap_or_default();
            }

            let mut inset = 266i32;
            if !self.notify_wnd.0.is_null() {
                let mut nrc = RECT::default();
                if GetWindowRect(self.notify_wnd, &mut nrc).is_ok() && nrc.left > self.mon.left {
                    inset = (self.mon.right - nrc.left).clamp(140, 420);
                }
            }
            if !self.mubar_wnd.0.is_null() && IsWindowVisible(self.mubar_wnd).as_bool() {
                let mut trc = RECT::default();
                let full_h = if !self.tray.0.is_null() && GetWindowRect(self.tray, &mut trc).is_ok()
                {
                    (trc.bottom - trc.top).clamp(32, 120)
                } else {
                    48
                };
                let scale_est = (full_h as f32 / 48.0).clamp(1.0, 2.5);
                // Chừa đúng 80 DIP (~100 px ở 125% DPI) cho cụm nút MuBar (cả 1 đĩa lẫn 2 nút),
                // bỏ khoảng trống thừa để khay thông báo không bao giờ lấn sang icon app giữa Taskbar!
                let mubar_pad = (80.0 * scale_est).round() as i32;
                inset = (inset + mubar_pad).min(520);
            }
            self.right_inset_px = inset;
            self.last_refresh = Some(std::time::Instant::now());
            true
        }
    }

    /// Đọc nhanh tọa độ thực tế của `Shell_TrayWnd` (refresh cache mỗi 2.5s hoặc khi handle đổi).
    pub fn query(&mut self, hwnd: HWND) -> Option<TaskbarGeometry> {
        let stale = self
            .last_refresh
            .is_none_or(|t| t.elapsed().as_millis() >= 2500)
            || self.tray.0.is_null()
            || !unsafe { IsWindow(self.tray).as_bool() };
        if stale && !self.refresh_static(hwnd) {
            return None;
        }
        unsafe {
            let (full_height_px, exposed_px) = if self.work_bottom < self.mon.bottom - 4 {
                let h = (self.mon.bottom - self.work_bottom).clamp(32, 120);
                (h, h)
            } else if !self.tray.0.is_null() && IsWindowVisible(self.tray).as_bool() {
                let mut rc = RECT::default();
                if GetWindowRect(self.tray, &mut rc).is_ok()
                    && rc.right > self.mon.left
                    && rc.left < self.mon.right
                {
                    let full_h = (rc.bottom - rc.top).clamp(32, 120);
                    let exp = (self.mon.bottom - rc.top).clamp(0, full_h);
                    (full_h, exp)
                } else {
                    return None;
                }
            } else {
                return None;
            };
            Some(TaskbarGeometry {
                full_height_px,
                exposed_px,
                right_inset_px: self.right_inset_px,
            })
        }
    }
}

/// Truy vấn một lần không cần giữ cache ngoài (dùng khi khởi tạo hoặc nhận tin đột xuất).
pub fn taskbar_geometry(hwnd: HWND) -> Option<TaskbarGeometry> {
    let mut cache = TaskbarCache::default();
    cache.query(hwnd)
}

fn window_exe_path(hwnd: HWND) -> Option<PathBuf> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 320];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        Some(PathBuf::from(String::from_utf16_lossy(
            &buf[..len as usize],
        )))
    }
}

fn window_exe_lowercase(hwnd: HWND) -> Option<String> {
    let path = window_exe_path(hwnd)?;
    let exe = path.file_name()?.to_string_lossy();
    Some(exe.to_ascii_lowercase())
}

/// Dò đường dẫn `.exe` thật của ứng dụng đang chạy khớp `hint` (dùng để trích icon 64×64 cho mọi app Windows).
pub fn find_running_exe_path(hint: &str) -> Option<PathBuf> {
    let needle = hint.trim().to_ascii_lowercase();
    if needle.len() < 3 {
        return None;
    }
    struct Search {
        needle: String,
        found: Option<PathBuf>,
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let st = &mut *(lparam.0 as *mut Search);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        if let Some(path) = window_exe_path(hwnd) {
            let exe = path
                .file_name()
                .map(|s| s.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if exe.contains(&st.needle) {
                st.found = Some(path);
                return BOOL(0);
            }
        }
        BOOL(1)
    }
    let mut search = Search {
        needle,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut search as *mut Search as isize));
    }
    search.found
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenOutcome {
    FocusedExisting(HWND),
    WokeOrLaunched,
    NotFound,
}

fn is_helper_window_class(cls: &str) -> bool {
    matches!(
        cls,
        "IME"
            | "MSCTFIME UI"
            | "OleDdeWndClass"
            | "Base_PowerMessageWindow"
            | "Electron_NotifyIconHostWindow"
            | "Electron_SystemPreferencesHostWindow"
            | "Chrome_WidgetWin_0"
    )
}

fn extract_context_needle(app_id: &str, title_hint: &str) -> String {
    let trimmed = title_hint.trim();
    if let Some((_, right)) = trimmed.rsplit_once(" · ") {
        let r = right.trim();
        if r.chars().count() >= 2 {
            return r.to_lowercase();
        }
    }
    match app_id {
        "messenger" => "messenger".to_string(),
        "facebook" => "facebook".to_string(),
        "gmail" => "gmail".to_string(),
        "youtube" => "youtube".to_string(),
        "github" => "github".to_string(),
        _ => {
            if trimmed.chars().count() >= 3 {
                trimmed.to_lowercase()
            } else {
                String::new()
            }
        }
    }
}

fn web_app_fallback_url(app_id: &str) -> Option<&'static str> {
    match app_id {
        "messenger" => Some("https://www.facebook.com/messages/"),
        "facebook" => Some("https://www.facebook.com/"),
        "gmail" => Some("https://mail.google.com/"),
        "youtube" => Some("https://www.youtube.com/"),
        "github" => Some("https://github.com/notifications"),
        _ => None,
    }
}

fn activate_hwnd(target: HWND, was_hidden: bool) -> bool {
    unsafe {
        if target.0.is_null() || !IsWindow(target).as_bool() {
            return false;
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        if was_hidden {
            let _ = ShowWindow(target, SW_SHOW);
        }
        if IsIconic(target).as_bool() {
            let _ = ShowWindow(target, SW_RESTORE);
        }
        let fg = GetForegroundWindow();
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let attached =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
        let _ = BringWindowToTop(target);
        let ok = SetForegroundWindow(target).as_bool();
        SwitchToThisWindow(target, true);
        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
        ok || GetForegroundWindow() == target
    }
}

/// Mở & đưa đúng cửa sổ của thông báo lên trước (khớp đúng workspace Antigravity/VS Code,
/// đúng tab Messenger/Chrome, hoặc đánh thức Zalo/Telegram đang ẩn trong khay hệ thống).
pub fn open_notification_target(app_id: &str, target_hint: &str, title_hint: &str) -> OpenOutcome {
    let exe_needle = target_hint.trim().to_ascii_lowercase();
    let ctx_needle = extract_context_needle(app_id, title_hint);
    if exe_needle.is_empty() && ctx_needle.is_empty() {
        return OpenOutcome::NotFound;
    }

    struct Search {
        exe_needle: String,
        ctx_needle: String,
        alt_needle: &'static str,
        best_exact: HWND,
        best_alt: HWND,
        best_vis_exe: HWND,
        best_vis_title: HWND,
        best_hidden_exe: HWND,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let st = &mut *(lparam.0 as *mut Search);
        let mut cls_buf = [0u16; 96];
        let clen = GetClassNameW(hwnd, &mut cls_buf);
        if clen > 0 {
            let cls = String::from_utf16_lossy(&cls_buf[..clen as usize]);
            if is_helper_window_class(&cls) {
                return BOOL(1);
            }
        }

        let mut title_buf = [0u16; 256];
        let tlen = GetWindowTextW(hwnd, &mut title_buf);
        if tlen <= 0 {
            return BOOL(1);
        }
        let title_low = String::from_utf16_lossy(&title_buf[..tlen as usize]).to_lowercase();
        let vis = IsWindowVisible(hwnd).as_bool();

        let mut cloaked: i32 = 0;
        let is_cloaked = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut i32 as *mut c_void,
            std::mem::size_of::<i32>() as u32,
        )
        .is_ok()
            && cloaked != 0;

        let exe_matches = !st.exe_needle.is_empty()
            && window_exe_lowercase(hwnd).is_some_and(|e| e.contains(&st.exe_needle));
        let ctx_matches = !st.ctx_needle.is_empty() && title_low.contains(&st.ctx_needle);

        if vis && !is_cloaked {
            if exe_matches && ctx_matches {
                st.best_exact = hwnd;
                return BOOL(0);
            }
            if exe_matches
                && st.best_alt.0.is_null()
                && !st.alt_needle.is_empty()
                && title_low.contains(st.alt_needle)
            {
                st.best_alt = hwnd;
            }
            if exe_matches && st.best_vis_exe.0.is_null() {
                st.best_vis_exe = hwnd;
            }
            if st.best_vis_title.0.is_null()
                && (ctx_matches
                    || (!st.exe_needle.is_empty() && title_low.contains(&st.exe_needle)))
            {
                st.best_vis_title = hwnd;
            }
        } else if exe_matches && st.best_hidden_exe.0.is_null() {
            st.best_hidden_exe = hwnd;
        }
        BOOL(1)
    }

    let mut search = Search {
        exe_needle: exe_needle.clone(),
        ctx_needle,
        // Khung chat Messenger nằm ngay trong tab Facebook, tab đó chỉ ghi tên "Facebook".
        alt_needle: if app_id == "messenger" {
            "facebook"
        } else {
            ""
        },
        best_exact: HWND::default(),
        best_alt: HWND::default(),
        best_vis_exe: HWND::default(),
        best_vis_title: HWND::default(),
        best_hidden_exe: HWND::default(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut search as *mut Search as isize));
    }

    let visible_target = if !search.best_exact.0.is_null() {
        search.best_exact
    } else if !search.best_alt.0.is_null() {
        search.best_alt
    } else if !search.best_vis_exe.0.is_null() {
        search.best_vis_exe
    } else {
        search.best_vis_title
    };

    if !visible_target.0.is_null() && activate_hwnd(visible_target, false) {
        return OpenOutcome::FocusedExisting(visible_target);
    }

    // App đang thu nhỏ vào khay hệ thống (vd Zalo, Telegram, Discord) hoặc chưa mở:
    // Gọi chạy .exe để kích hoạt chuẩn single-instance của app -> bung thẳng UI lên màn hình!
    if let Some(exe) = crate::app_icons::find_app_exe_for_launch(app_id, target_hint) {
        if open_file_path(&exe.to_string_lossy()) {
            return OpenOutcome::WokeOrLaunched;
        }
    }

    if !search.best_hidden_exe.0.is_null() && activate_hwnd(search.best_hidden_exe, true) {
        return OpenOutcome::WokeOrLaunched;
    }

    if let Some(url) = web_app_fallback_url(app_id) {
        if open_file_path(url) {
            return OpenOutcome::WokeOrLaunched;
        }
    }

    OpenOutcome::NotFound
}

fn send_key_event(vk: VIRTUAL_KEY, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if key_up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_unicode_event(code_unit: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: code_unit,
                dwFlags: if key_up {
                    KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                } else {
                    KEYEVENTF_UNICODE
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

// Khóa đúng cửa sổ, tiến trình, ô focus và tiêu đề. Không coi mọi tab trình duyệt là cùng đích.
#[derive(PartialEq, Debug)]
struct ReplyFocus {
    window: isize,
    control: isize,
    process: u32,
    title: String,
}

fn reply_focus() -> Option<ReplyFocus> {
    use windows::Win32::UI::WindowsAndMessaging::{GetGUIThreadInfo, GUITHREADINFO};
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        let tid = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if tid == 0 || pid == 0 || pid == std::process::id() {
            return None;
        }
        let mut gui = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        GetGUIThreadInfo(tid, &mut gui).ok()?;
        if gui.hwndActive != hwnd || gui.hwndFocus.0.is_null() {
            return None;
        }
        let mut title = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut title);
        if len <= 0 || len as usize == title.len() - 1 {
            return None;
        }
        Some(ReplyFocus {
            window: hwnd.0 as isize,
            control: gui.hwndFocus.0 as isize,
            process: pid,
            title: strip_unread_count(&String::from_utf16_lossy(&title[..len as usize]))
                .to_lowercase(),
        })
    }
}

/// Bỏ số tin chưa đọc ở đầu tiêu đề, như `(1) ` hay `(20+) `. Số này đổi ngay khi cửa sổ được xem.
fn strip_unread_count(title: &str) -> &str {
    title
        .trim_start()
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .filter(|(n, _)| {
            let n = n.strip_suffix('+').unwrap_or(n);
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
        })
        .map_or(title, |(_, rest)| rest.trim_start())
}

fn is_reply_app(exe: &str, app: &str, hint: &str) -> bool {
    let process = exe.trim_end_matches(".exe");
    let hint = hint.trim().trim_end_matches(".exe");
    process.eq_ignore_ascii_case(hint) || process.eq_ignore_ascii_case(app)
}

/// Chỉ đúng khi tiêu đề cửa sổ có tên người nhận. App chỉ hiện tên app (vd Zalo) thì không gõ hộ,
/// vì không biết đang mở cuộc trò chuyện nào.
fn reply_destination_matches(
    exe: &str,
    title: &str,
    app: &str,
    hint: &str,
    recipient: &str,
) -> bool {
    let process = exe.trim_end_matches(".exe");
    let browser = matches!(
        process,
        "chrome" | "msedge" | "firefox" | "brave" | "coccoc" | "opera"
    );
    if !is_reply_app(exe, app, hint) {
        return false;
    }
    let who = recipient.trim().to_lowercase();
    let mut parts = title
        .split(" - ")
        .flat_map(|s| s.split(" — "))
        .flat_map(|s| s.split(['|', '·']))
        .map(str::trim);
    // Tên app hoặc trình duyệt tự nó không xác nhận người nhận.
    let named = !who.is_empty()
        && !who.eq_ignore_ascii_case(app)
        && !who.eq_ignore_ascii_case(process)
        && parts.clone().any(|part| part == who);
    if browser {
        return named
            && !app.is_empty()
            && !process.eq_ignore_ascii_case(app)
            && parts.any(|part| {
                part.strip_suffix(" web")
                    .unwrap_or(part)
                    .eq_ignore_ascii_case(app)
            });
    }
    named
}

/// Phím đang giữ sẽ biến chữ gõ hộ thành phím tắt (Ctrl), hoặc gửi sớm (Enter tự lặp).
fn reply_keys_released() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_RETURN]
        .iter()
        .all(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } >= 0)
}

fn wait_reply_keys_released() -> bool {
    let deadline = Instant::now() + Duration::from_millis(2000);
    while !reply_keys_released() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// Chờ cửa sổ đích đứng yên ở phía trước. `check` trả `None` nếu là app khác, `Some(false)` nếu
/// đúng app nhưng không xác nhận được người nhận: khi đó dừng sớm để kịp chép chữ.
fn wait_reply_destination(
    timeout: Duration,
    check: impl Fn(&ReplyFocus) -> Option<bool>,
) -> Option<ReplyFocus> {
    let deadline = Instant::now() + timeout;
    let mut last: Option<ReplyFocus> = None;
    let mut unnamed = 0;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(75));
        let focus = reply_focus();
        if focus.is_none() || focus != last {
            unnamed = 0;
            last = focus;
            continue;
        }
        match focus.as_ref().and_then(&check) {
            Some(true) => return focus,
            Some(false) => unnamed += 1,
            None => unnamed = 0,
        }
        if unnamed >= 2 {
            return None;
        }
    }
    None
}

fn send_unicode_text(
    text: &str,
    auto_enter: bool,
    still_focused: impl Fn() -> bool,
    mut send: impl FnMut(&[INPUT]) -> usize,
) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    let mut batch = Vec::with_capacity(64);
    for ch in text.chars() {
        // Không tách cặp UTF-16 của emoji giữa hai lần kiểm tra focus.
        if batch.len() + ch.len_utf16() * 2 > 64 {
            if !still_focused() || send(&batch) != batch.len() {
                return false;
            }
            batch.clear();
        }
        for &cu in ch.encode_utf16(&mut [0; 2]).iter() {
            batch.push(send_unicode_event(cu, false));
            batch.push(send_unicode_event(cu, true));
        }
    }
    if !still_focused() || send(&batch) != batch.len() {
        return false;
    }
    if auto_enter {
        std::thread::sleep(std::time::Duration::from_millis(65));
        let enter = [
            send_key_event(VK_RETURN, false),
            send_key_event(VK_RETURN, true),
        ];
        return still_focused() && send(&enter) == enter.len();
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyOutcome {
    /// Đã gõ đủ chữ vào đúng cuộc trò chuyện.
    Typed,
    /// Không chắc đúng người nên không gõ. Chữ nằm trong clipboard, app đã mở.
    Copied,
    /// Như `Copied` nhưng không mở được app.
    CopiedOnly,
    /// Đang gõ thì cửa sổ đổi focus. Ô chat có thể đã nhận một phần chữ.
    Interrupted,
    /// Không gõ và cũng không chép được.
    Failed,
}

/// Mở app rồi gõ câu trả lời nếu chắc chắn đúng người, nếu không thì chép vào clipboard.
/// `true` chỉ xác nhận đã tạo worker. Kết quả thực tế trả qua `done`.
pub fn send_quick_reply(
    app_id: &str,
    target_hint: &str,
    title_hint: &str,
    text: String,
    auto_enter: bool,
    done: impl FnOnce(ReplyOutcome) + Send + 'static,
) -> bool {
    if text.trim().is_empty() {
        return false;
    }
    let opened = open_notification_target(app_id, target_hint, title_hint);
    let window = match opened {
        OpenOutcome::FocusedExisting(hwnd) => Some(hwnd.0 as isize),
        _ => None,
    };
    let found = opened != OpenOutcome::NotFound;
    let app = app_id.to_owned();
    let hint = target_hint.to_owned();
    let recipient = title_hint.to_owned();
    std::thread::Builder::new()
        .name("dynamicrust-quick-reply".into())
        .spawn(move || {
            let copy = |outcome| {
                if crate::clipboard::write_clipboard_text(&text) {
                    outcome
                } else {
                    ReplyOutcome::Failed
                }
            };
            if !found {
                return done(copy(ReplyOutcome::CopiedOnly));
            }
            // App vừa được gọi dậy từ khay cần thêm thời gian để hiện cửa sổ.
            let timeout = Duration::from_millis(if window.is_some() { 800 } else { 1500 });
            let destination = wait_reply_destination(timeout, |focus| {
                let exe = window_exe_lowercase(HWND(focus.window as *mut _))?;
                if window.is_some_and(|w| w != focus.window) || !is_reply_app(&exe, &app, &hint) {
                    return None;
                }
                Some(reply_destination_matches(
                    &exe,
                    &focus.title,
                    &app,
                    &hint,
                    &recipient,
                ))
            })
            .filter(|_| wait_reply_keys_released());
            let still_there =
                |focus: &ReplyFocus| reply_keys_released() && reply_focus().as_ref() == Some(focus);
            let Some(focus) = destination.filter(still_there) else {
                return done(copy(ReplyOutcome::Copied));
            };
            let typed = send_unicode_text(
                &text,
                auto_enter,
                || still_there(&focus),
                |batch| unsafe { SendInput(batch, std::mem::size_of::<INPUT>() as i32) as usize },
            );
            done(if typed {
                ReplyOutcome::Typed
            } else {
                copy(ReplyOutcome::Interrupted)
            });
        })
        .is_ok()
}

#[cfg(test)]
mod reply_input_tests {
    use super::*;

    #[test]
    fn rejects_wrong_chat_tab_and_unconfirmed_auto_enter() {
        assert!(!reply_destination_matches(
            "zalo.exe", "zalo", "zalo", "zalo", "Minh Anh"
        ));
        assert!(!reply_destination_matches(
            "chrome.exe",
            "mail - google chrome",
            "messenger",
            "chrome",
            "Minh Anh"
        ));
        assert!(!reply_destination_matches(
            "chrome.exe",
            "minh anh thư | messenger - chrome",
            "messenger",
            "chrome",
            "Minh Anh"
        ));
        assert!(reply_destination_matches(
            "chrome.exe",
            "minh anh | messenger - chrome",
            "messenger",
            "chrome",
            "Minh Anh"
        ));
    }

    #[test]
    fn reply_rejects_ambiguous_app_and_recipient() {
        assert!(!reply_destination_matches(
            "zalo.exe", "zalo", "zalo", "zalo", "Zalo"
        ));
        assert!(!reply_destination_matches(
            "chrome.exe",
            "minh | messenger help - chrome",
            "messenger",
            "chrome",
            "Minh"
        ));
        assert!(!reply_destination_matches(
            "chrome.exe",
            "minh - chrome",
            "chrome",
            "chrome",
            "Minh"
        ));
        assert!(reply_destination_matches(
            "chrome.exe",
            "minh | whatsapp web - chrome",
            "whatsapp",
            "chrome",
            "Minh"
        ));
    }

    #[test]
    fn unread_count_is_not_part_of_the_name() {
        assert_eq!(
            strip_unread_count("(1) Minh | Messenger"),
            "Minh | Messenger"
        );
        assert_eq!(strip_unread_count("(20+) Minh"), "Minh");
        assert_eq!(strip_unread_count("(Lớp A) Minh"), "(Lớp A) Minh");
        assert_eq!(strip_unread_count("() Minh"), "() Minh");
        assert_eq!(strip_unread_count("Minh (2)"), "Minh (2)");
    }

    #[test]
    fn unicode_batches_keep_surrogates_together() {
        let mut lengths = Vec::new();
        assert!(send_unicode_text(
            &format!("{}🙂", "a".repeat(31)),
            false,
            || true,
            |batch| {
                lengths.push(batch.len());
                batch.len()
            }
        ));
        assert_eq!(lengths, [62, 4]);
    }

    #[test]
    fn partial_input_or_focus_change_prevents_enter() {
        use std::cell::Cell;
        let n = Cell::new(0);
        assert!(!send_unicode_text(
            "Xin chào",
            true,
            || true,
            |batch| {
                n.set(n.get() + 1);
                batch.len() - 1
            }
        ));
        assert_eq!(n.get(), 1);
        n.set(0);
        assert!(!send_unicode_text(
            "Chào",
            true,
            || n.get() == 0,
            |batch| {
                n.set(n.get() + 1);
                batch.len()
            }
        ));
        assert_eq!(n.get(), 1);
    }
}

/// Tắt banner góc phải mặc định của Windows (`ShowBanner = 0`) cho `aumid` để tránh hiện đúp,
/// đồng thời sao lưu giá trị cũ vào `backup` (`-1` nếu trước đó chưa có giá trị).
pub fn suppress_windows_banner(aumid: &str, backup: &mut HashMap<String, i32>) -> bool {
    let clean = aumid.trim();
    if clean.is_empty() || clean.contains('\0') {
        return false;
    }
    let sub_path =
        format!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\{clean}");
    let wide_sub: Vec<u16> = sub_path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(wide_sub.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_READ | KEY_SET_VALUE,
            None,
            &mut hkey,
            None,
        )
        .is_err()
        {
            return false;
        }
        let mut changed = false;
        let mut cur_val: u32 = 0;
        let mut cur_sz = std::mem::size_of::<u32>() as u32;
        let has_val = RegQueryValueExW(
            hkey,
            w!("ShowBanner"),
            None,
            None,
            Some(&mut cur_val as *mut u32 as *mut u8),
            Some(&mut cur_sz),
        )
        .is_ok();

        if !backup.contains_key(clean) {
            backup.insert(clean.to_string(), if has_val { cur_val as i32 } else { -1 });
            changed = true;
        }
        if !has_val || cur_val != 0 {
            let zero: u32 = 0;
            let bytes = std::slice::from_raw_parts(
                &zero as *const u32 as *const u8,
                std::mem::size_of::<u32>(),
            );
            let _ = RegSetValueExW(hkey, w!("ShowBanner"), 0, REG_DWORD, Some(bytes));
        }
        let _ = RegCloseKey(hkey);
        changed
    }
}

/// Khôi phục lại `ShowBanner` gốc cho toàn bộ các app đã lưu trong `backup`.
pub fn restore_windows_banners(backup: &mut HashMap<String, i32>) {
    // Giữ bản sao nếu Windows từ chối ghi để thử lại ở lần khởi động sau.
    backup.retain(|aumid, prev| {
        let sub_path = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\{aumid}"
        );
        let wide_sub: Vec<u16> = sub_path.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_sub.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
            .is_ok()
            {
                let status = if *prev < 0 {
                    RegDeleteValueW(hkey, w!("ShowBanner"))
                } else {
                    let val = *prev as u32;
                    let bytes = std::slice::from_raw_parts(
                        &val as *const u32 as *const u8,
                        std::mem::size_of::<u32>(),
                    );
                    RegSetValueExW(hkey, w!("ShowBanner"), 0, REG_DWORD, Some(bytes))
                };
                let _ = RegCloseKey(hkey);
                return status.is_err()
                    && status != windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
            }
        }
        true
    });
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

#[implement(IDropSource)]
struct ShelfDropSource;

impl IDropSource_Impl for ShelfDropSource_Impl {
    fn QueryContinueDrag(
        &self,
        fescape_pressed: BOOL,
        grf_key_state: MODIFIERKEYS_FLAGS,
    ) -> windows::core::HRESULT {
        if fescape_pressed.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if (grf_key_state.0 & MK_LBUTTON.0) == 0 {
            return DRAGDROP_S_DROP;
        }
        S_OK
    }

    fn GiveFeedback(&self, _dw_effect: DROPEFFECT) -> windows::core::HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

fn file_drag_object(path: &str) -> windows::core::Result<IDataObject> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None)?;
        item.BindToHandler(None, &BHID_DataObject)
    }
}

/// Kéo-thả tệp trực tiếp từ khung Tìm tài liệu sang Zalo, Chrome, Discord hoặc Explorer.
pub fn start_file_drag_out(path: &str) -> bool {
    if path.trim().is_empty() || !std::path::Path::new(path).exists() {
        return false;
    }
    unsafe {
        let ole_ok = OleInitialize(None).is_ok();
        let res = if let Ok(obj) = file_drag_object(path) {
            let src: IDropSource = ShelfDropSource.into();
            let mut effect = DROPEFFECT(0);
            let hr = DoDragDrop(&obj, &src, DROPEFFECT_COPY | DROPEFFECT_LINK, &mut effect);
            hr == DRAGDROP_S_DROP || hr == S_OK
        } else {
            false
        };
        if ole_ok {
            OleUninitialize();
        }
        res
    }
}

#[cfg(test)]
mod document_drag_tests {
    use super::*;
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize, CF_HDROP};

    #[test]
    fn file_drag_offers_a_shell_file_drop() {
        let path = std::env::current_exe().unwrap();
        unsafe {
            OleInitialize(None).unwrap();
            let result = file_drag_object(&path.to_string_lossy()).and_then(|object| {
                object
                    .QueryGetData(&FORMATETC {
                        cfFormat: CF_HDROP.0,
                        dwAspect: DVASPECT_CONTENT.0,
                        lindex: -1,
                        tymed: TYMED_HGLOBAL.0 as u32,
                        ..Default::default()
                    })
                    .ok()
            });
            OleUninitialize();
            result.unwrap();
        }
    }
}
