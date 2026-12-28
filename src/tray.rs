use crate::i18n::{self, Lang};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, GetSystemMetrics,
    GetWindowLongW, LoadIconW, LoadImageW, PostMessageW, SetForegroundWindow, SetWindowLongW,
    TrackPopupMenu, GWL_EXSTYLE, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, MF_CHECKED,
    MF_SEPARATOR, MF_STRING, SM_CXSMICON, SM_CYSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL, WS_EX_NOACTIVATE,
};

pub const CMD_DOCUMENT_SEARCH: u32 = 1001;
pub const CMD_QUICK_CAPTURE: u32 = 1002;
pub const CMD_OPEN_NOTES: u32 = 1003;
pub const CMD_TOGGLE_STARTUP: u32 = 1004;
pub const CMD_QUIT: u32 = 1005;
pub const CMD_TOGGLE_HIDE_TASKBAR: u32 = 1006;
pub const CMD_CLEAR_NOTIFS: u32 = 1007;
pub const CMD_SETTINGS: u32 = 1008;
pub const CMD_HISTORY: u32 = 1009;
pub const CMD_TOGGLE_DND: u32 = 1010;

static MENU_OPEN: AtomicBool = AtomicBool::new(false);

pub fn show_context_menu(
    hwnd: HWND,
    lang: Lang,
    start_with_windows: bool,
    hide_with_taskbar: bool,
    has_unread: bool,
    do_not_disturb: bool,
    anchor: Option<POINT>,
) -> u32 {
    if MENU_OPEN.swap(true, Ordering::AcqRel) {
        return 0;
    }
    let s = i18n::tr(lang);
    let to_w = |txt: &str| -> Vec<u16> { txt.encode_utf16().chain(std::iter::once(0)).collect() };
    let w_search = to_w(s.tray_find_docs);
    let w_note = to_w(s.tray_quick_note);
    let w_open_notes = to_w(s.tray_open_notes);
    let w_hide_tb = to_w(s.tray_hide_with_taskbar);
    let w_clear_notifs = to_w(s.tray_clear_notifs);
    let w_startup = to_w(s.tray_startup);
    let w_quit = to_w(s.tray_quit);
    let w_settings = to_w(s.tray_settings);
    let w_history = to_w(s.tray_history);
    let w_dnd = to_w(s.tray_dnd);
    let mut selected_cmd: u32 = 0;
    unsafe {
        if let Ok(menu) = CreatePopupMenu() {
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_DOCUMENT_SEARCH as usize,
                PCWSTR(w_search.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_QUICK_CAPTURE as usize,
                PCWSTR(w_note.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_OPEN_NOTES as usize,
                PCWSTR(w_open_notes.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_HISTORY as usize,
                PCWSTR(w_history.as_ptr()),
            );
            let dnd_flags = if do_not_disturb {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let _ = AppendMenuW(
                menu,
                dnd_flags,
                CMD_TOGGLE_DND as usize,
                PCWSTR(w_dnd.as_ptr()),
            );
            let hide_tb_flags = if hide_with_taskbar {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let _ = AppendMenuW(
                menu,
                hide_tb_flags,
                CMD_TOGGLE_HIDE_TASKBAR as usize,
                PCWSTR(w_hide_tb.as_ptr()),
            );
            if has_unread {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_CLEAR_NOTIFS as usize,
                    PCWSTR(w_clear_notifs.as_ptr()),
                );
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_SETTINGS as usize,
                PCWSTR(w_settings.as_ptr()),
            );
            let startup_flags = if start_with_windows {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING
            };
            let _ = AppendMenuW(
                menu,
                startup_flags,
                CMD_TOGGLE_STARTUP as usize,
                PCWSTR(w_startup.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT as usize, PCWSTR(w_quit.as_ptr()));

            let pt = anchor.unwrap_or_else(|| {
                let mut cur = POINT::default();
                let _ = GetCursorPos(&mut cur);
                cur
            });

            let prev_ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let stripped_noactivate = (prev_ex & (WS_EX_NOACTIVATE.0 as i32)) != 0;
            if stripped_noactivate {
                let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, prev_ex & !(WS_EX_NOACTIVATE.0 as i32));
            }

            let _ = SetForegroundWindow(hwnd);
            let res = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            if res.0 > 0 {
                selected_cmd = res.0 as u32;
            }

            if stripped_noactivate {
                let cur_ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, cur_ex | (WS_EX_NOACTIVATE.0 as i32));
            }
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
        }
    }
    MENU_OPEN.store(false, Ordering::Release);
    selected_cmd
}

pub struct TrayIcon {
    hwnd: HWND,
    callback_msg: u32,
    hicon: HICON,
    owns_icon: bool,
    added: bool,
}

fn load_resource_icon() -> (HICON, bool) {
    unsafe {
        if let Ok(hinst) = GetModuleHandleW(None) {
            let cx = GetSystemMetrics(SM_CXSMICON).max(16);
            let cy = GetSystemMetrics(SM_CYSMICON).max(16);
            #[allow(clippy::manual_dangling_ptr)]
            if let Ok(handle) = LoadImageW(
                hinst,
                PCWSTR(1usize as *const u16),
                IMAGE_ICON,
                cx,
                cy,
                LR_DEFAULTCOLOR,
            ) {
                let hicon = HICON(handle.0);
                if !hicon.is_invalid() {
                    return (hicon, true);
                }
            }
        }
        let fallback = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        (fallback, false)
    }
}

impl TrayIcon {
    pub fn new(hwnd: HWND, callback_msg: u32) -> Self {
        let (hicon, owns_icon) = load_resource_icon();
        let mut tray = Self {
            hwnd,
            callback_msg,
            hicon,
            owns_icon,
            added: false,
        };
        tray.re_add();
        tray
    }

    pub fn re_add(&mut self) {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: self.callback_msg,
            hIcon: self.hicon,
            ..Default::default()
        };
        let tip = "Dynamic Island (PieWheel)";
        for (i, ch) in tip.encode_utf16().take(127).enumerate() {
            nid.szTip[i] = ch;
        }
        self.added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            if self.added {
                let nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: self.hwnd,
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            if self.owns_icon && !self.hicon.is_invalid() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}
