use crate::config::AppConfig;
use crate::notifications::NotificationWatcher;
use crate::notify_store::{ActivePopup, NotifyInput};
use crate::perf::HighResTimer;
use crate::renderer::NativeRenderer;
use crate::tray::{
    TrayIcon, CMD_CLEAR_NOTIFS, CMD_DOCUMENT_SEARCH, CMD_HISTORY, CMD_OPEN_NOTES,
    CMD_QUICK_CAPTURE, CMD_QUIT, CMD_SETTINGS, CMD_TOGGLE_DND, CMD_TOGGLE_HIDE_TASKBAR,
    CMD_TOGGLE_STARTUP,
};
use crate::ui::{PanelKind, ToastKind, UiEffect, UiState, WindowMode, CANVAS_H, CANVAS_W};
use crate::{clipboard, config, i18n, perf, piewheel_link, system, tray};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT,
    WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    AttachThreadInput, CreateMutexW, GetCurrentThreadId, INFINITE,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetActiveWindow, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, ChangeWindowMessageFilterEx, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
    GetForegroundWindow, GetSystemMetrics, GetWindowLongW, GetWindowThreadProcessId, IsWindow,
    KillTimer, LoadCursorW, LoadIconW, MsgWaitForMultipleObjectsEx, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowLongW, SetWindowPos, ShowWindow,
    SwitchToThisWindow, SystemParametersInfoW, TranslateMessage, ASFW_ANY, CS_HREDRAW, CS_VREDRAW,
    GWL_EXSTYLE, HWND_TOPMOST, IDC_ARROW, MSG, MSGFLT_ALLOW, MWMO_INPUTAVAILABLE,
    PBT_APMRESUMEAUTOMATIC, PM_REMOVE, QS_ALLINPUT, SM_CXSCREEN, SPI_GETCLIENTAREAANIMATION,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
    SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WINDOW_LONG_PTR_INDEX, WM_APP, WM_CHAR, WM_CLOSE, WM_COMMAND,
    WM_COPYDATA, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_KEYDOWN,
    WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_POWERBROADCAST, WM_QUIT, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WM_TIMER,
    WNDCLASSEXW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_UNICHAR: u32 = 0x0109;
const UNICODE_NOCHAR: usize = 0xFFFF;
const MA_ACTIVATE_VAL: isize = 1;
const MA_NOACTIVATE_VAL: isize = 3;

const EVENT_OBJECT_LOCATIONCHANGE: u32 = 0x800B;
const GWLP_HWNDPARENT_IDX: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(-8);

type WinEventProc = unsafe extern "system" fn(
    h_win_event_hook: isize,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    id_event_thread: u32,
    dwms_event_time: u32,
);

#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(
        event_min: u32,
        event_max: u32,
        hmod_win_event_proc: isize,
        pfn_win_event_proc: WinEventProc,
        id_process: u32,
        id_thread: u32,
        dw_flags: u32,
    ) -> isize;
    fn UnhookWinEvent(h_win_event_hook: isize) -> i32;
}

struct TaskbarWinEventHook {
    hook: isize,
    tray: HWND,
}

impl TaskbarWinEventHook {
    fn new() -> Self {
        Self {
            hook: 0,
            tray: HWND::default(),
        }
    }

    fn ensure_attached(&mut self, tray: HWND) {
        if tray.0.is_null() || !unsafe { IsWindow(tray).as_bool() } {
            return;
        }
        if self.hook != 0 && self.tray == tray {
            return;
        }
        self.detach();
        let mut pid = 0u32;
        let tid = unsafe { GetWindowThreadProcessId(tray, Some(&mut pid)) };
        if pid != 0 && tid != 0 {
            let h = unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    0,
                    taskbar_location_event_proc,
                    pid,
                    tid,
                    0, // WINEVENT_OUTOFCONTEXT
                )
            };
            if h != 0 {
                self.hook = h;
                self.tray = tray;
            }
        }
    }

    fn detach(&mut self) {
        if self.hook != 0 {
            unsafe {
                let _ = UnhookWinEvent(self.hook);
            }
            self.hook = 0;
            self.tray = HWND::default();
        }
    }
}

impl Drop for TaskbarWinEventHook {
    fn drop(&mut self) {
        self.detach();
    }
}

unsafe extern "system" fn taskbar_location_event_proc(
    _hook: isize,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _tid: u32,
    _time: u32,
) {
    if id_object != 0 {
        return;
    }
    with_ctx(|ctx| {
        if hwnd == ctx.taskbar_cache.tray_hwnd() {
            let _ = sync_taskbar_live(ctx);
            sync_taskbar_poll_timer(ctx);
        }
    });
}

const WM_APP_TRAY: u32 = WM_APP + 5;
const WM_APP_TRAY_MENU: u32 = WM_APP + 10;
const WM_APP_DOCUMENTS: u32 = WM_APP + 14;
const WM_OPEN_DOCUMENTS: u32 = WM_APP + 15;
const WM_APP_NOTIF: u32 = WM_APP + 16;
const WM_REPLY_RESULT: u32 = WM_APP + 17;
/// Khoảng cách khung hình dài hơn mức này là chuyển động chậm (thanh đếm ngược), hẹn bằng đồng hồ.
const SLOW_FRAME_US: u64 = 20_000;
const WM_APP_ICON_READY: u32 = WM_APP + 18;
const WM_CONTEXTMENU: u32 = 0x007B;
const WM_MOUSELEAVE: u32 = 0x02A3;

const TIMER_DOCUMENTS: usize = 0x4453;
const TIMER_DOCUMENT_DROP: usize = 0x4454;
const TIMER_DOCUMENT_OPEN: usize = 0x4455;
const TIMER_DOCUMENT_IDLE: usize = 0x4456;
const TIMER_GPU_RELEASE: usize = 0x4457;
const TIMER_STARTUP_TRIM: usize = 0x4458;
const TIMER_TASKBAR_POLL: usize = 0x4459;

const SINGLE_INSTANCE_MUTEX_NAME: PCWSTR = w!("Local\\Rustamic_SingleInstance_Mutex_v1");

struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    fn acquire_named(name: PCWSTR) -> Option<Self> {
        unsafe {
            let handle = CreateMutexW(None, false, name).ok()?;
            if handle.is_invalid() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(Self(handle))
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct DocumentSession {
    worker: crate::documents::Worker,
    generation: u64,
    preview_path: Option<std::path::PathBuf>,
    previous: HWND,
    point: POINT,
}

struct PendingReply {
    item_id: u64,
    win_id: Option<u32>,
    text: String,
    result: std::sync::mpsc::Receiver<system::ReplyOutcome>,
}

struct AppContext {
    pending_reply: Option<PendingReply>,
    hwnd: HWND,
    dpi: f32,
    monitor_hz: u32,
    win_rect: RECT,
    ui: UiState,
    tray: TrayIcon,
    wm_taskbar_created: u32,
    last_tray_menu_at: Instant,
    pending_tray_pt: Option<POINT>,
    window_shown: bool,
    window_mode: WindowMode,
    click_through: bool,
    renderer_alive: bool,
    gpu_release_timer_ms: u32,
    pending_gpu_release: bool,
    pending_focus_input: bool,
    focus_granted_at: Option<Instant>,
    suppress_next_char: Option<char>,
    mouse_tracked: bool,
    taskbar_poll_ms: u32,
    taskbar_cache: system::TaskbarCache,
    taskbar_hook: TaskbarWinEventHook,
    attached_owner: HWND,
    pending_drag_out_path: Option<String>,
    document_session: Option<DocumentSession>,
    warm_documents: Option<(crate::documents::Worker, u64)>,
    pending_query: Option<(String, Option<String>, Instant)>,
    prev_foreground: Option<HWND>,
    notif_watcher: NotificationWatcher,
}

thread_local! {
    static APP_CTX: RefCell<Option<AppContext>> = const { RefCell::new(None) };
}

fn with_ctx<R>(f: impl FnOnce(&mut AppContext) -> R) -> Option<R> {
    APP_CTX.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut g| g.as_mut().map(f))
    })
}

fn get_monitor_info_from_handle(hmon: HMONITOR, fallback_dpi: f32) -> (RECT, f32) {
    unsafe {
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let mut dx = 96u32;
            let mut dy = 96u32;
            let dpi = if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok()
                && dx >= 72
            {
                dx as f32
            } else {
                fallback_dpi.max(96.0)
            };
            return (mi.rcMonitor, dpi);
        }
        let w = GetSystemMetrics(SM_CXSCREEN).max(1280);
        (
            RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: 1080,
            },
            fallback_dpi.max(96.0),
        )
    }
}

fn clamp_window_to_monitor(x: i32, y: i32, phys_w: i32, phys_h: i32, mon: RECT) -> (i32, i32) {
    let max_x = mon.right - phys_w;
    let max_y = mon.bottom - phys_h;
    let cx = if max_x >= mon.left {
        x.clamp(mon.left, max_x)
    } else {
        mon.left + ((mon.right - mon.left) - phys_w) / 2
    };
    let cy = if max_y >= mon.top {
        y.clamp(mon.top, max_y)
    } else {
        mon.top
    };
    (cx, cy)
}

/// Đặt cửa sổ ở giữa-trên (`TopCenter`) hoặc sát góc dưới-phải (`BottomRight` cho khay thông báo).
fn position_window_for_mode(
    hwnd: HWND,
    anchor_pt: Option<POINT>,
    fallback_dpi: f32,
    mode: WindowMode,
) -> (RECT, f32) {
    let hmon = unsafe {
        match anchor_pt {
            Some(pt) => MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST),
            None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
        }
    };
    let (mon, dpi) = get_monitor_info_from_handle(hmon, fallback_dpi);
    let scale = (dpi / 96.0).max(1.0);
    let phys_w = (CANVAS_W * scale).round() as i32;
    let phys_h = (CANVAS_H * scale).round() as i32;
    let mon_w = mon.right - mon.left;
    let (raw_x, raw_y) = match mode {
        WindowMode::BottomRight => (mon.right - phys_w, mon.bottom - phys_h),
        WindowMode::TopCenter | WindowMode::Hidden => (mon.left + (mon_w - phys_w) / 2, mon.top),
    };
    let (fx, fy) = clamp_window_to_monitor(raw_x, raw_y, phys_w, phys_h, mon);

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            fx,
            fy,
            phys_w,
            phys_h,
            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOOWNERZORDER,
        );
    }
    let rect = RECT {
        left: fx,
        top: fy,
        right: fx + phys_w,
        bottom: fy + phys_h,
    };
    (rect, dpi)
}

/// Gắn/gỡ chủ sở hữu `Shell_TrayWnd` (`GWLP_HWNDPARENT`, y hệt `MuBar.Bar`) để cửa sổ
/// thông báo LUÔN nằm trên Taskbar 100%, không bao giờ bị Explorer đè mất icon!
fn sync_window_owner(ctx: &mut AppContext, want_mode: WindowMode) {
    let want_owner = if want_mode == WindowMode::BottomRight {
        let t = ctx.taskbar_cache.tray_hwnd();
        if !t.0.is_null() && unsafe { IsWindow(t).as_bool() } {
            t
        } else {
            HWND::default()
        }
    } else {
        HWND::default()
    };
    if want_owner != ctx.attached_owner {
        unsafe {
            SetWindowLongPtrW(ctx.hwnd, GWLP_HWNDPARENT_IDX, want_owner.0 as isize);
        }
        ctx.attached_owner = want_owner;
    }
}

/// Bật/tắt `WS_EX_TRANSPARENT` tức thì theo tọa độ chuột thực (`rgnType = 0` giống `MuBar.Bar`):
/// vùng trong suốt xuyên chuột 100%, KHÔNG dùng `SetWindowRgn` cắt bóng đổ hay cắt đỉnh Popover!
fn sync_notify_click_through(ctx: &mut AppContext) {
    if !ctx.window_shown || ctx.window_mode != WindowMode::BottomRight {
        return;
    }
    if ctx.ui.is_replying() {
        if ctx.click_through {
            set_click_through(ctx.hwnd, false);
            ctx.click_through = false;
        }
        return;
    }
    let mut pt = POINT::default();
    let (over, lx, ly) = if unsafe { GetCursorPos(&mut pt).is_ok() } {
        let scale = (ctx.dpi / 96.0).max(1.0);
        let lx = (pt.x - ctx.win_rect.left) as f32 / scale;
        let ly = (pt.y - ctx.win_rect.top) as f32 / scale;
        (ctx.ui.cursor_in_active_notify_area(lx, ly), lx, ly)
    } else {
        (false, -1000.0, -1000.0)
    };

    if over {
        if ctx.click_through {
            set_click_through(ctx.hwnd, false);
            ctx.click_through = false;
            let eff = ctx.ui.on_mouse_move(lx, ly);
            apply_effects(ctx, eff);
        }
    } else {
        if !ctx.click_through {
            set_click_through(ctx.hwnd, true);
            ctx.click_through = true;
            ctx.mouse_tracked = false;
        }
        if ctx.ui.mouse_in_notify_ui
            || ctx.ui.popup_hovered
            || ctx.ui.notify.hovering_app.is_some()
            || (ctx.ui.notify.open_app.is_some() && ctx.ui.notify.close_popover_at.is_none())
        {
            ctx.ui.on_mouse_leave();
        }
    }
}

/// Đọc tọa độ thực tế `Shell_TrayWnd` + vị trí chuột hiện tại để đồng bộ trượt mượt 1:1.
fn sync_taskbar_live(ctx: &mut AppContext) -> bool {
    let mut pt = POINT::default();
    let in_popover = if unsafe { GetCursorPos(&mut pt).is_ok() } {
        let scale = (ctx.dpi / 96.0).max(1.0);
        let lx = (pt.x - ctx.win_rect.left) as f32 / scale;
        let ly = (pt.y - ctx.win_rect.top) as f32 / scale;
        ctx.ui.cursor_in_notify_popover(lx, ly)
    } else {
        false
    };
    let tb = ctx.taskbar_cache.query(ctx.hwnd);
    ctx.taskbar_hook
        .ensure_attached(ctx.taskbar_cache.tray_hwnd());
    let (changed, just_revealed) = ctx.ui.set_taskbar_geometry(tb, ctx.dpi, in_popover);
    if just_revealed && ctx.window_shown && ctx.window_mode == WindowMode::BottomRight {
        sync_window_owner(ctx, WindowMode::BottomRight);
        raise_above_taskbar(ctx.hwnd);
    }
    sync_notify_click_through(ctx);
    changed
}

fn taskbar_poll_ms(visible: bool, sliding: bool, near_edge: bool) -> u32 {
    if sliding || near_edge {
        16
    } else if visible {
        64
    } else {
        200
    }
}

fn sync_taskbar_poll_timer(ctx: &mut AppContext) {
    let active = ctx.ui.config.notify_enabled
        && (ctx.ui.notify.has_unread() || ctx.ui.notify.has_popup(Instant::now()));
    let want_ms: u32 = if !active {
        0
    } else {
        // WinEventHook báo khi taskbar di chuyển. Chỉ thăm dò nhanh khi chuột ở gần.
        let visible = ctx.window_shown && ctx.window_mode == WindowMode::BottomRight;
        let mut pt = POINT::default();
        let mon_b = ctx.taskbar_cache.monitor_bottom();
        let near = unsafe { GetCursorPos(&mut pt).is_ok() }
            && if visible {
                let pad = (64.0 * ctx.dpi / 96.0) as i32;
                pt.x >= ctx.win_rect.left - pad
                    && pt.x <= ctx.win_rect.right + pad
                    && pt.y >= ctx.win_rect.top - pad
                    && pt.y <= ctx.win_rect.bottom + pad
            } else {
                mon_b > 0 && (mon_b - 110..=mon_b).contains(&pt.y)
            };
        taskbar_poll_ms(visible, ctx.ui.taskbar_is_sliding(Instant::now()), near)
    };
    if want_ms == ctx.taskbar_poll_ms {
        return;
    }
    unsafe {
        if want_ms == 0 {
            let _ = KillTimer(ctx.hwnd, TIMER_TASKBAR_POLL);
        } else {
            let _ = SetTimer(ctx.hwnd, TIMER_TASKBAR_POLL, want_ms, None);
        }
    }
    ctx.taskbar_poll_ms = want_ms;
}

/// Đưa cửa sổ nổi lên trên cùng (trên cả `Shell_TrayWnd`) khi Taskbar vừa trồi lên.
fn raise_above_taskbar(hwnd: HWND) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
        );
    }
}

fn extend_dwm_frame(hwnd: HWND) {
    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let enable: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            &enable as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn set_click_through(hwnd: HWND, ignore: bool) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let base = (ex & !(WS_EX_APPWINDOW.0 as i32))
            | (WS_EX_TOOLWINDOW.0 as i32)
            | (WS_EX_TOPMOST.0 as i32)
            | (WS_EX_NOREDIRECTIONBITMAP.0 as i32);
        let next = if ignore {
            base | (WS_EX_TRANSPARENT.0 as i32) | (WS_EX_LAYERED.0 as i32)
        } else {
            base & !((WS_EX_TRANSPARENT.0 as i32) | (WS_EX_LAYERED.0 as i32))
        };
        if next != ex {
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
        }
    }
}

fn set_window_focusable(hwnd: HWND, focusable: bool) {
    unsafe {
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let cleaned = (ex & !(WS_EX_APPWINDOW.0 as i32))
            | (WS_EX_TOOLWINDOW.0 as i32)
            | (WS_EX_TOPMOST.0 as i32)
            | (WS_EX_NOREDIRECTIONBITMAP.0 as i32);
        let next = if focusable {
            cleaned
                & !((WS_EX_NOACTIVATE.0 as i32)
                    | (WS_EX_TRANSPARENT.0 as i32)
                    | (WS_EX_LAYERED.0 as i32))
        } else {
            cleaned | (WS_EX_NOACTIVATE.0 as i32)
        };
        if next != ex {
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        if focusable {
            // Chuyển quyền foreground chuẩn Windows 11 (vượt ForegroundLockTimeout khi mở từ PieWheel / click Reply!)
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let fg = GetForegroundWindow();
            let cur_tid = GetCurrentThreadId();
            let fg_tid = if !fg.0.is_null() && fg != hwnd {
                GetWindowThreadProcessId(fg, None)
            } else {
                0
            };
            let attached = fg_tid != 0
                && fg_tid != cur_tid
                && AttachThreadInput(cur_tid, fg_tid, true).as_bool();
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetActiveWindow(hwnd);
            let _ = SetFocus(hwnd);
            if GetForegroundWindow() != hwnd {
                SwitchToThisWindow(hwnd, true);
                let _ = SetForegroundWindow(hwnd);
                let _ = SetFocus(hwnd);
            }
            if attached {
                let _ = AttachThreadInput(cur_tid, fg_tid, false);
            }
        }
    }
}

fn show_reply_outcome(ctx: &mut AppContext, item_id: u64, outcome: system::ReplyOutcome) {
    use system::ReplyOutcome::*;
    let tr = crate::i18n::tr(crate::i18n::Lang::from_code(&ctx.ui.config.language));
    let text = match outcome {
        Typed => return,
        Copied => tr.reply_copied,
        CopiedOnly => tr.reply_copied_only,
        Interrupted => tr.reply_interrupted,
        Failed => tr.reply_failed,
    };
    ctx.ui.show_reply_notice(item_id, text);
}

fn focus_input_now(ctx: &mut AppContext) {
    ctx.click_through = false;
    ctx.focus_granted_at = Some(Instant::now());
    set_window_focusable(ctx.hwnd, true);
}

fn apply_ghost_mode(hwnd: HWND, ghost: bool) {
    unsafe {
        let affinity = if ghost {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        let _ = SetWindowDisplayAffinity(hwnd, affinity);
    }
}

fn retry_wait_us(now: Instant, retry: Instant, deadline: Option<u64>) -> u64 {
    let remaining = retry.saturating_duration_since(now).as_micros() as u64;
    deadline.unwrap_or(u64::MAX).min(remaining).max(1_000)
}

fn ensure_renderer<'a>(
    ctx: &mut AppContext,
    renderer_opt: &'a mut Option<NativeRenderer>,
    retry_at: &mut Option<Instant>,
) -> Option<&'a mut NativeRenderer> {
    let scale = (ctx.dpi / 96.0).max(1.0);
    let target_pw = (CANVAS_W * scale).round() as u32;
    let target_ph = (CANVAS_H * scale).round() as u32;
    let needs_rebuild = renderer_opt.as_ref().is_none_or(|r| r.device_lost);

    if needs_rebuild {
        if retry_at.is_some_and(|t| Instant::now() < t) {
            return None;
        }
        drop(renderer_opt.take());
        ctx.renderer_alive = false;
        match NativeRenderer::new(ctx.hwnd, target_pw, target_ph, ctx.dpi) {
            Ok(r) => {
                *renderer_opt = Some(r);
                *retry_at = None;
                ctx.renderer_alive = true;
                ctx.ui.dirty = true;
            }
            Err(_) => {
                *retry_at = Some(Instant::now() + Duration::from_millis(500));
                return None;
            }
        }
    }

    if let Some(renderer) = renderer_opt.as_mut() {
        renderer.resize(target_pw, target_ph, ctx.dpi);
        Some(renderer)
    } else {
        None
    }
}

fn sync_gpu_release_timer(ctx: &mut AppContext) {
    // Giữ renderer lâu hơn khi còn tin để tránh khởi tạo lại mỗi lần mở taskbar.
    let want_ms: u32 = if !ctx.window_shown && ctx.renderer_alive {
        if ctx.ui.notify.has_unread() {
            120_000
        } else {
            20_000
        }
    } else {
        0
    };
    if want_ms == ctx.gpu_release_timer_ms {
        return;
    }
    unsafe {
        if want_ms == 0 {
            let _ = KillTimer(ctx.hwnd, TIMER_GPU_RELEASE);
        } else {
            let _ = SetTimer(ctx.hwnd, TIMER_GPU_RELEASE, want_ms, None);
        }
    }
    ctx.gpu_release_timer_ms = want_ms;
}

fn sync_window_visibility(
    ctx: &mut AppContext,
    renderer_opt: &mut Option<NativeRenderer>,
    retry_at: &mut Option<Instant>,
) {
    let want_mode = ctx.ui.window_mode();
    let want_shown = want_mode != WindowMode::Hidden;
    let want_interactive = ctx.ui.is_interactive();

    if !want_shown {
        if ctx.window_shown {
            ctx.window_shown = false;
            ctx.window_mode = WindowMode::Hidden;
            ctx.pending_focus_input = false;
            ctx.mouse_tracked = false;
            if let Some(renderer) = renderer_opt.as_mut() {
                renderer.hide_backdrop();
            }
            // Không trả độ mờ về 1 ở đây, nếu không nội dung cũ sẽ nháy lên trước khi cửa sổ ẩn.
            unsafe {
                let _ = ShowWindow(ctx.hwnd, SW_HIDE);
            }
            if let Some(renderer) = renderer_opt.as_mut() {
                renderer.trim_gpu_soft();
            }
            set_click_through(ctx.hwnd, true);
            ctx.click_through = true;
            set_window_focusable(ctx.hwnd, false);
            sync_window_owner(ctx, WindowMode::Hidden);
            sync_gpu_release_timer(ctx);
            sync_taskbar_poll_timer(ctx);
        }
        return;
    }

    let mode_changed = want_mode != ctx.window_mode;
    if mode_changed {
        let anchor = if want_mode == WindowMode::TopCenter {
            ctx.document_session.as_ref().map(|s| s.point)
        } else {
            None
        };
        let (rect, dpi) = position_window_for_mode(ctx.hwnd, anchor, ctx.dpi, want_mode);
        ctx.win_rect = rect;
        ctx.dpi = dpi;
        ctx.ui.dock_bottom = false;
        ctx.monitor_hz = perf::detect_monitor_refresh_hz_for_window(ctx.hwnd).clamp(60, 240);
        if want_mode == WindowMode::BottomRight {
            let tb = ctx.taskbar_cache.query(ctx.hwnd);
            ctx.taskbar_hook
                .ensure_attached(ctx.taskbar_cache.tray_hwnd());
            let _ = ctx.ui.set_taskbar_geometry(tb, ctx.dpi, false);
            ctx.ui.recompute_notify_layout();
        }
        sync_window_owner(ctx, want_mode);
        ctx.ui.dirty = true;
    }

    if !ctx.window_shown {
        ctx.pending_gpu_release = false;
        let Some(renderer) = ensure_renderer(ctx, renderer_opt, retry_at) else {
            return;
        };
        // Nạp chữ, icon và GPU xong mới tính giờ, để popup trượt đủ từ đầu.
        let now = Instant::now();
        let entering = |p: &ActivePopup| p.paused_remaining_ms.is_none() && !p.is_leaving(now);
        if want_mode == WindowMode::BottomRight
            && ctx.ui.notify.popup.as_ref().is_some_and(entering)
        {
            renderer.prerendering = true;
            ctx.ui.render(renderer);
            renderer.prerendering = false;
            if let Some(p) = ctx.ui.notify.popup.as_mut() {
                p.reanchor_start(Instant::now());
            }
        }
        ctx.window_shown = true;
        ctx.window_mode = want_mode;
        let focus_input =
            want_mode == WindowMode::TopCenter && (ctx.pending_focus_input || want_interactive);
        ctx.pending_focus_input = false;
        ctx.ui.snap_to_target();
        ctx.ui.render(renderer);

        if want_mode == WindowMode::BottomRight {
            if !ctx.ui.is_replying() {
                set_window_focusable(ctx.hwnd, false);
            }
            sync_window_owner(ctx, WindowMode::BottomRight);
            set_click_through(ctx.hwnd, !ctx.ui.is_replying());
            ctx.click_through = !ctx.ui.is_replying();
            sync_notify_click_through(ctx);
        } else {
            let want_click_through = !want_interactive;
            set_click_through(ctx.hwnd, want_click_through);
            ctx.click_through = want_click_through;
        }
        unsafe {
            let _ = ShowWindow(
                ctx.hwnd,
                if focus_input {
                    SW_SHOW
                } else {
                    SW_SHOWNOACTIVATE
                },
            );
        }
        if want_mode == WindowMode::BottomRight {
            raise_above_taskbar(ctx.hwnd);
        }
        if focus_input {
            focus_input_now(ctx);
        }
        sync_gpu_release_timer(ctx);
        sync_taskbar_poll_timer(ctx);
    } else {
        ctx.window_mode = want_mode;
        if want_mode == WindowMode::BottomRight {
            sync_window_owner(ctx, WindowMode::BottomRight);
            sync_notify_click_through(ctx);
        } else {
            let want_click_through = !want_interactive;
            if ctx.pending_focus_input {
                ctx.pending_focus_input = false;
                focus_input_now(ctx);
            } else if ctx.click_through != want_click_through {
                set_click_through(ctx.hwnd, want_click_through);
                ctx.click_through = want_click_through;
            }
        }
    }
}

fn document_worker(ctx: &AppContext) -> crate::documents::Worker {
    let hwnd = ctx.hwnd.0 as isize;
    crate::documents::Worker::start(
        Duration::from_millis(ctx.ui.config.document_timeout_ms.clamp(100, 60000)),
        move || unsafe {
            let _ = PostMessageW(HWND(hwnd as *mut _), WM_APP_DOCUMENTS, WPARAM(0), LPARAM(0));
        },
    )
}

fn prewarm_documents(ctx: &mut AppContext) {
    if ctx.document_session.is_some() {
        return;
    }
    if ctx.warm_documents.is_none() {
        let worker = document_worker(ctx);
        worker.request(0, crate::documents::Task::Warm);
        ctx.warm_documents = Some((worker, 0));
    }
    unsafe {
        SetTimer(ctx.hwnd, TIMER_DOCUMENT_IDLE, 60_000, None);
    }
}

fn open_documents(ctx: &mut AppContext, query: String) {
    let previous = ctx
        .document_session
        .as_ref()
        .map(|s| s.previous)
        .unwrap_or_else(|| unsafe { GetForegroundWindow() });
    let mut point = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
        let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENT_IDLE);
    }
    let (worker, generation, needs_warm) = ctx
        .document_session
        .take()
        .map(|s| (s.worker, s.generation, false))
        .or_else(|| ctx.warm_documents.take().map(|(w, g)| (w, g, false)))
        .unwrap_or_else(|| (document_worker(ctx), 0, true));
    let generation = generation + 1;
    worker.invalidate(generation);
    if needs_warm && query.trim().is_empty() {
        // Làm ấm Kensaku MCP ngay lập tức lúc mở khung để chữ đầu tiên trả kết quả trong ~15ms!
        worker.request(generation, crate::documents::Task::Warm);
    }
    ctx.document_session = Some(DocumentSession {
        worker,
        generation,
        preview_path: None,
        previous,
        point,
    });
    let (rect, dpi) =
        position_window_for_mode(ctx.hwnd, Some(point), ctx.dpi, WindowMode::TopCenter);
    ctx.win_rect = rect;
    ctx.dpi = dpi;
    ctx.ui.dock_bottom = false;
    ctx.monitor_hz = perf::detect_monitor_refresh_hz_for_window(ctx.hwnd).clamp(60, 240);

    ctx.ui.refresh_theme();
    ctx.ui.open_documents(query);
    unsafe {
        let mut enabled = windows::Win32::Foundation::BOOL(1);
        if SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut _ as *mut std::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && !enabled.as_bool()
        {
            if let Some(p) = ctx.ui.documents.as_mut() {
                p.reduced = true;
            }
        }
    }
    ctx.pending_focus_input = true;
    sync_documents(ctx);
}

fn launch_document(ctx: &mut AppContext, path: std::path::PathBuf) {
    if system::open_file_path(&path.to_string_lossy()) {
        ctx.ui.config.recent_documents.retain(|p| p != &path);
        ctx.ui.config.recent_documents.insert(0, path);
        ctx.ui.config.recent_documents.truncate(5);
        let _ = config::save_config(&ctx.ui.config);
        close_documents(ctx, false);
    } else if let Some(p) = ctx.ui.documents.as_mut() {
        p.error = if ctx.ui.config.language == "en" {
            "Could not open this file. It may have moved."
        } else {
            "Không mở được tệp. Có thể tệp đã đổi vị trí."
        }
        .into();
        ctx.ui.dirty = true;
    }
}

fn close_documents(ctx: &mut AppContext, restore: bool) {
    let Some(session) = ctx.document_session.take() else {
        return;
    };
    unsafe {
        let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENTS);
        let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENT_DROP);
        let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENT_OPEN);
    }
    session.worker.invalidate(session.generation + 1);
    ctx.warm_documents = Some((session.worker, session.generation + 1));
    unsafe {
        SetTimer(ctx.hwnd, TIMER_DOCUMENT_IDLE, 60_000, None);
    }
    ctx.ui.documents = None;
    ctx.ui.focused_field = None;
    ctx.ui.edit_buffer.clear();
    ctx.ui.edit_cursor = 0;
    ctx.ui.edit_select_all = false;
    ctx.ui.dirty = true;
    set_window_focusable(ctx.hwnd, false);
    if restore {
        unsafe {
            if GetForegroundWindow() == ctx.hwnd && IsWindow(session.previous).as_bool() {
                let _ = SetForegroundWindow(session.previous);
            }
        }
    }
}

/// Ghi nhận ứng dụng toàn màn hình. Tin tới lúc này vào khay và lịch sử, không bật popup.
fn sync_fullscreen(ctx: &mut AppContext) {
    let on = ctx.ui.config.fullscreen_auto_hide && system::is_fullscreen_app_active(ctx.hwnd);
    if ctx.ui.fullscreen != on {
        ctx.ui.fullscreen = on;
        ctx.ui.dirty = true;
    }
}

fn open_quick_note(ctx: &mut AppContext) {
    place_top_window(ctx);
    ctx.ui.open_quick_note();
    ctx.pending_focus_input = true;
}

fn open_panel(ctx: &mut AppContext, kind: PanelKind) {
    place_top_window(ctx);
    ctx.ui.open_panel(kind);
    ctx.pending_focus_input = true;
}

fn close_panel(ctx: &mut AppContext, restore: bool) {
    if ctx.ui.close_panel() {
        set_window_focusable(ctx.hwnd, false);
        restore_foreground(ctx, restore);
    }
}

/// Đặt cửa sổ ở giữa mép trên màn hình có con trỏ và nhớ cửa sổ đang dùng để trả lại focus.
fn place_top_window(ctx: &mut AppContext) {
    close_documents(ctx, false);
    ctx.prev_foreground = Some(unsafe { GetForegroundWindow() });
    let mut point = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
    }
    let (rect, dpi) =
        position_window_for_mode(ctx.hwnd, Some(point), ctx.dpi, WindowMode::TopCenter);
    ctx.win_rect = rect;
    ctx.dpi = dpi;
    ctx.ui.dock_bottom = false;
    ctx.monitor_hz = perf::detect_monitor_refresh_hz_for_window(ctx.hwnd).clamp(60, 240);
    ctx.ui.refresh_theme();
}

fn close_quick_note(ctx: &mut AppContext, restore: bool) {
    if !ctx.ui.quick_note_open {
        return;
    }
    ctx.ui.close_quick_note();
    set_window_focusable(ctx.hwnd, false);
    restore_foreground(ctx, restore);
}

fn restore_foreground(ctx: &mut AppContext, restore: bool) {
    if restore {
        if let Some(prev) = ctx.prev_foreground.take() {
            unsafe {
                if GetForegroundWindow() == ctx.hwnd && IsWindow(prev).as_bool() {
                    let _ = SetForegroundWindow(prev);
                }
            }
        }
    } else {
        ctx.prev_foreground = None;
    }
}

fn open_notes_file(ctx: &AppContext) {
    let path = system::resolve_notes_path(&ctx.ui.config.notes_path);
    if !path.exists() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, "# Dynamic Island Notes\n\n");
    }
    system::open_file_path(&path.to_string_lossy());
}

fn sync_documents(ctx: &mut AppContext) {
    use crate::documents::{Output, Task};
    let (Some(s), Some(p)) = (&mut ctx.document_session, &mut ctx.ui.documents) else {
        return;
    };
    let query = ctx.ui.edit_buffer.trim();
    if query != p.query || p.filter != ctx.ui.config.document_filter {
        s.generation += 1;
        s.worker.invalidate(s.generation);
        p.query = query.to_owned();
        p.pressed = None;
        p.filter = ctx.ui.config.document_filter.clone();
        p.stale = !query.is_empty();
        if query.is_empty() {
            p.hits = ctx
                .ui
                .config
                .recent_documents
                .iter()
                .filter(|path| {
                    let ext = path
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    match p.filter.as_str() {
                        "pdf" | "docx" => ext == p.filter,
                        "xlsx" => matches!(ext.as_str(), "xls" | "xlsx" | "ods" | "csv"),
                        "pptx" => matches!(ext.as_str(), "ppt" | "pptx" | "odp"),
                        "image" => {
                            matches!(
                                ext.as_str(),
                                "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp"
                            )
                        }
                        _ => true,
                    }
                })
                .take(5)
                .map(|path| crate::documents::Hit {
                    path: path.clone(),
                    snippet: None,
                    modified: 0,
                })
                .collect();
        }
        p.preview = None;
        p.selected = 0;
        p.browsing = false;
        p.help = None;
        p.search_started = Some(Instant::now());
        p.error.clear();
        p.pending = !query.is_empty();
        unsafe {
            let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENTS);
            if p.pending {
                // Giảm debounce từ 100ms xuống 35ms (Kensaku MCP phản hồi chỉ ~15ms!) -> gõ tới đâu hiện tới đó!
                SetTimer(ctx.hwnd, TIMER_DOCUMENTS, 35, None);
            }
        }
        ctx.ui.dirty = true;
    }

    let path = p
        .preview
        .as_ref()
        .and_then(|_| p.hits.get(p.selected))
        .map(|h| h.path.clone());
    if path != s.preview_path {
        s.preview_path = path.clone();
        s.generation += 1;
        if let Some(path) = path {
            p.error.clear();
            p.pending = true;
            let query = p
                .hits
                .get(p.selected)
                .and_then(|h| h.snippet.as_deref())
                .and_then(|text| {
                    crate::documents::highlight(text, &p.query).map(|(a, b)| text[a..b].to_owned())
                })
                .unwrap_or_else(|| p.query.clone());
            s.worker
                .request(s.generation, Task::Preview { path, query });
        } else if !p.hits.is_empty() {
            p.pending = false;
            p.error.clear();
        }
    }

    while let Ok((id, result)) = s.worker.replies.try_recv() {
        if id != s.generation {
            continue;
        }
        p.pending = false;
        match result {
            Ok(Output::Hits(hits)) => {
                if !hits.is_empty() {
                    if let Some(t) = p.search_started.take() {
                        perf::document_timing("edit_to_first_hits", t);
                    }
                }
                p.selected = p.selected.min(hits.len().saturating_sub(1));
                if p.stale
                    || !p
                        .hits
                        .iter()
                        .map(|h| &h.path)
                        .eq(hits.iter().map(|h| &h.path))
                {
                    p.arrived = Some(Instant::now());
                }
                p.hits = hits;
                p.stale = false;
            }
            Ok(Output::Preview(text)) => p.preview = Some(text),
            Err(error) => {
                let vi = ctx.ui.config.language != "en";
                p.help = if error.contains("No Kensaku index") {
                    Some(false)
                } else if error.contains("kensaku-cli.exe") {
                    Some(true)
                } else {
                    None
                };
                p.error = match p.help {
                    Some(true) => if vi {
                        "Không tìm thấy Kensaku CLI."
                    } else {
                        "Kensaku CLI is unavailable."
                    }
                    .into(),
                    Some(false) => if vi {
                        "Chọn thư mục tài liệu trong Kensaku để tạo chỉ mục."
                    } else {
                        "Choose a folder in Kensaku to build your index."
                    }
                    .into(),
                    None => error,
                };
            }
        }
        ctx.ui.dirty = true;
    }
}

fn apply_effects(ctx: &mut AppContext, effects: Vec<UiEffect>) {
    for eff in effects {
        match eff {
            UiEffect::SaveConfig => {
                let _ = config::save_config(&ctx.ui.config);
            }
            UiEffect::ApplySettings => {
                if !ctx.ui.config.notify_hide_windows_banners
                    && !ctx.ui.config.banner_backup.is_empty()
                {
                    system::restore_windows_banners(&mut ctx.ui.config.banner_backup);
                }
                let _ = config::save_config(&ctx.ui.config);
            }
            UiEffect::ClosePanel => close_panel(ctx, true),
            UiEffect::RevealDocument(path) => {
                if std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{}", path.display()))
                    .spawn()
                    .is_ok()
                {
                    close_documents(ctx, false);
                }
            }
            UiEffect::OpenDocument(path) => {
                if let Some(p) = ctx.ui.documents.as_mut() {
                    if p.reduced {
                        launch_document(ctx, path);
                    } else {
                        p.opening = Some(path);
                        ctx.ui.dirty = true;
                        unsafe {
                            SetTimer(ctx.hwnd, TIMER_DOCUMENT_OPEN, 150, None);
                        }
                    }
                }
            }
            UiEffect::DocumentHelp(install) => {
                if install || !crate::documents::open_kensaku() {
                    system::open_file_path("https://github.com/yjid/kensaku#installation");
                }
            }
            UiEffect::CloseDocuments(restore) => close_documents(ctx, restore),
            UiEffect::CopyText(text) => {
                if clipboard::write_clipboard_text(&text) && ctx.ui.documents.is_some() {
                    close_documents(ctx, false);
                    ctx.ui.show_toast_hud(ToastKind::PathCopied);
                }
            }
            UiEffect::StartFileDragOut(path) => {
                ctx.pending_drag_out_path = Some(path);
            }
            UiEffect::SaveQuickNote(text) => {
                match system::append_quick_note(&ctx.ui.config.notes_path, &text) {
                    Ok(_) => {
                        ctx.ui.on_quick_note_saved();
                        close_quick_note(ctx, true);
                    }
                    Err(err) => {
                        ctx.ui.on_quick_note_save_error(err);
                    }
                }
            }
            UiEffect::OpenNotesFile => {
                close_quick_note(ctx, false);
                open_notes_file(ctx);
            }
            UiEffect::CloseQuickNote => {
                close_quick_note(ctx, true);
            }
            UiEffect::PasteIntoFocusedField => {
                if let Some(txt) = clipboard::read_clipboard_text() {
                    ctx.ui.paste_into_focused_field(&txt);
                }
            }
            UiEffect::FocusAndDismissWinNotif {
                app_id,
                target_hint,
                title_hint,
                win_id,
            } => {
                if let Some(wid) = win_id {
                    ctx.notif_watcher.remove_win_notifications(vec![wid]);
                }
                let _ = system::open_notification_target(&app_id, &target_hint, &title_hint);
                sync_taskbar_poll_timer(ctx);
                sync_gpu_release_timer(ctx);
            }
            UiEffect::StartNotifyReply => {
                focus_input_now(ctx);
                ctx.ui.dirty = true;
            }
            UiEffect::EndNotifyReply => {
                ctx.focus_granted_at = None;
                set_window_focusable(ctx.hwnd, false);
                sync_notify_click_through(ctx);
                ctx.ui.dirty = true;
            }
            UiEffect::SendNotifyReply {
                item_id,
                app_id,
                target_hint,
                title_hint,
                text,
                auto_enter,
                win_id,
            } => {
                let (tx, result) = std::sync::mpsc::channel();
                let hwnd = ctx.hwnd.0 as isize;
                let started = ctx.pending_reply.is_none()
                    && system::send_quick_reply(
                        &app_id,
                        &target_hint,
                        &title_hint,
                        text.clone(),
                        auto_enter,
                        move |outcome| {
                            if tx.send(outcome).is_ok() {
                                unsafe {
                                    let _ = PostMessageW(
                                        HWND(hwnd as *mut _),
                                        WM_REPLY_RESULT,
                                        WPARAM(0),
                                        LPARAM(0),
                                    );
                                }
                            }
                        },
                    );
                set_window_focusable(ctx.hwnd, false);
                if started {
                    ctx.pending_reply = Some(PendingReply {
                        item_id,
                        win_id,
                        text,
                        result,
                    });
                } else {
                    ctx.ui.finish_notify_reply(item_id, text, false);
                    show_reply_outcome(ctx, item_id, system::ReplyOutcome::Failed);
                }
                sync_taskbar_poll_timer(ctx);
                sync_gpu_release_timer(ctx);
            }
            UiEffect::DismissWinNotifs(ids) => {
                ctx.notif_watcher.remove_win_notifications(ids);
                sync_taskbar_poll_timer(ctx);
                sync_gpu_release_timer(ctx);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_ipc_notify_input(
    app: String,
    group: String,
    tag: String,
    color: String,
    badge: String,
    target: String,
    title: String,
    body: String,
    error: bool,
    fallback_accent: &str,
) -> NotifyInput {
    let key = if !group.is_empty() {
        group.to_ascii_lowercase()
    } else if !app.is_empty() {
        app.to_ascii_lowercase()
    } else {
        "piewheel".to_string()
    };

    let initials;
    let (def_id, def_name, def_badge, def_color, def_target) = if key.contains("antigravity") {
        ("antigravity", "Antigravity", "AG", "#0EA5E9", "antigravity")
    } else if key.contains("claude") {
        ("claude", "Claude Code", "CC", "#D97757", "antigravity")
    } else if key.contains("codex") {
        ("codex", "Codex", "CX", "#10A37F", "antigravity")
    } else if key.contains("gemini") {
        ("gemini", "Gemini", "GM", "#4285F4", "chrome")
    } else if key.contains("vscode") || key == "code" {
        ("vscode", "VS Code", "VS", "#007ACC", "code")
    } else if key.contains("cursor") {
        ("cursor", "Cursor", "CR", "#38BDF8", "cursor")
    } else if key.contains("piewheel") {
        ("piewheel", "PieWheel", "PW", fallback_accent, "piewheel")
    } else if key.contains("zalo") {
        ("zalo", "Zalo", "Z", "#0068FF", "zalo")
    } else if key.contains("messenger") {
        ("messenger", "Messenger", "M", "#8B5CF6", "chrome")
    } else if key.contains("facebook") {
        ("facebook", "Facebook", "f", "#1877F2", "chrome")
    } else if key.contains("whatsapp") {
        ("whatsapp", "WhatsApp", "WA", "#25D366", "whatsapp")
    } else if key.contains("telegram") {
        ("telegram", "Telegram", "TG", "#229ED9", "telegram")
    } else if key.contains("discord") {
        ("discord", "Discord", "D", "#5865F2", "discord")
    } else if key.contains("slack") {
        ("slack", "Slack", "SL", "#E01E5A", "slack")
    } else if key.contains("gmail") {
        ("gmail", "Gmail", "GM", "#EA4335", "chrome")
    } else if key.contains("github") {
        ("github", "GitHub", "GH", "#6E7681", "chrome")
    } else if key.contains("youtube") {
        ("youtube", "YouTube", "YT", "#FF0000", "chrome")
    } else {
        initials = crate::notifications::short_initials(if app.is_empty() { &key } else { &app });
        (
            key.as_str(),
            app.as_str(),
            initials.as_str(),
            fallback_accent,
            key.as_str(),
        )
    };

    let app_name = if !app.is_empty() {
        app
    } else if !def_name.is_empty() {
        def_name.to_string()
    } else {
        "Thông báo".to_string()
    };
    let badge_final = if !badge.is_empty() {
        badge
    } else {
        def_badge.to_string()
    };
    let accent_hex = if color.starts_with('#') && color.len() == 7 {
        color
    } else {
        def_color.to_string()
    };
    let target_hint = if !target.is_empty() {
        target
    } else {
        def_target.to_string()
    };

    NotifyInput {
        app_id: def_id.to_string(),
        app_name,
        badge: badge_final,
        accent_hex,
        title,
        body,
        time_hm: system::local_time_hm(),
        tag: if tag.is_empty() { None } else { Some(tag) },
        target_hint,
        win_notif_id: None,
        is_error: error,
    }
}

fn mouse_xy(lparam: LPARAM, dpi: f32) -> (f32, f32) {
    let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = (dpi / 96.0).max(1.0);
    (x_px / scale, y_px / scale)
}

// Dùng chung sau khi đổi màn hình, DPI, đánh thức máy và Explorer khởi động lại.
fn refresh_display(ctx: &mut AppContext, fallback_dpi: f32) {
    extend_dwm_frame(ctx.hwnd);
    ctx.taskbar_cache.invalidate();
    let mode = ctx.ui.window_mode();
    let anchor = if mode == WindowMode::TopCenter {
        ctx.document_session.as_ref().map(|s| s.point)
    } else {
        None
    };
    let (rect, dpi) = position_window_for_mode(ctx.hwnd, anchor, fallback_dpi, mode);
    ctx.win_rect = rect;
    ctx.dpi = dpi;
    ctx.monitor_hz = perf::detect_monitor_refresh_hz_for_window(ctx.hwnd).clamp(60, 240);
    let tb = ctx.taskbar_cache.query(ctx.hwnd);
    ctx.taskbar_hook
        .ensure_attached(ctx.taskbar_cache.tray_hwnd());
    if mode != WindowMode::TopCenter {
        ctx.ui.set_taskbar_geometry(tb, dpi, false);
    }
    sync_window_owner(ctx, ctx.window_mode);
    ctx.ui.recompute_notify_layout();
    sync_taskbar_poll_timer(ctx);
    ctx.ui.dirty = true;
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            with_ctx(|ctx| {
                if !ctx.mouse_tracked {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: ctx.hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        ctx.mouse_tracked = true;
                    }
                }
                let (x, y) = mouse_xy(lparam, ctx.dpi);
                let eff = ctx.ui.on_mouse_move(x, y);
                apply_effects(ctx, eff);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_ctx(|ctx| {
                ctx.mouse_tracked = false;
                ctx.ui.on_mouse_leave();
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            with_ctx(|ctx| {
                let (x, y) = mouse_xy(lparam, ctx.dpi);
                let _ = ctx.ui.on_right_click(x, y);
            });
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => {
            let activate = with_ctx(|ctx| {
                if ctx.ui.is_interactive() {
                    return true;
                }
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() {
                    let scale = (ctx.dpi / 96.0).max(1.0);
                    let lx = (pt.x - ctx.win_rect.left) as f32 / scale;
                    let ly = (pt.y - ctx.win_rect.top) as f32 / scale;
                    if ctx.ui.hits_interactive_input_at(lx, ly) {
                        focus_input_now(ctx);
                        return true;
                    }
                }
                false
            })
            .unwrap_or(false);
            LRESULT(if activate {
                MA_ACTIVATE_VAL
            } else {
                MA_NOACTIVATE_VAL
            })
        }
        WM_LBUTTONDOWN => {
            with_ctx(|ctx| {
                let (x, y) = mouse_xy(lparam, ctx.dpi);
                let eff = ctx.ui.on_mouse_down(x, y);
                if ctx.ui.is_interactive() && GetForegroundWindow() != ctx.hwnd {
                    focus_input_now(ctx);
                }
                apply_effects(ctx, eff);
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_ctx(|ctx| {
                let eff = ctx.ui.on_mouse_up();
                apply_effects(ctx, eff);
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            with_ctx(|ctx| ctx.ui.on_wheel(delta));
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = (wparam.0 & 0xFFFF) as u32;
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0
                && (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) == 0;
            let handled = with_ctx(|ctx| {
                if ctx.ui.panel.is_some() {
                    let Some(eff) = ctx.ui.on_panel_key(vk) else {
                        return false;
                    };
                    apply_effects(ctx, eff);
                    return true;
                }
                if ctx.ui.focused_field.is_none() {
                    if ctx.ui.window_mode() == WindowMode::BottomRight
                        && ctx.ui.notify.open_app.is_some()
                    {
                        match vk {
                            0x26 | 0x28 => {
                                ctx.ui.scroll_popover(if vk == 0x28 { 1 } else { -1 });
                                return true;
                            }
                            0x1B => {
                                ctx.ui.notify.open_app = None;
                                ctx.ui.notify.popover_opened_at = None;
                                ctx.ui.notify.close_popover_at = None;
                                ctx.ui.popover_scroll = 0;
                                ctx.ui.recompute_notify_layout();
                                ctx.ui.dirty = true;
                                return true;
                            }
                            _ => {}
                        }
                    }
                    return false;
                }
                match vk {
                    0x26 | 0x28 if ctx.ui.documents.is_some() => {
                        ctx.ui.move_document(if vk == 0x28 { 1 } else { -1 });
                        true
                    }
                    0x23..=0x25 | 0x27 | 0x2E => ctx.ui.on_edit_nav(vk, ctrl),
                    0x1B => {
                        ctx.suppress_next_char = Some('\x1b');
                        let eff = ctx.ui.on_char('\x1b');
                        apply_effects(ctx, eff);
                        true
                    }
                    0x0D if ctrl => {
                        ctx.suppress_next_char = Some('\n');
                        let eff = ctx.ui.on_char('\n');
                        apply_effects(ctx, eff);
                        true
                    }
                    0x41 if ctrl => {
                        ctx.suppress_next_char = Some('\x01');
                        let eff = ctx.ui.on_char('\x01');
                        apply_effects(ctx, eff);
                        true
                    }
                    0x56 if ctrl => {
                        ctx.suppress_next_char = Some('\x16');
                        let eff = ctx.ui.on_char('\x16');
                        apply_effects(ctx, eff);
                        true
                    }
                    0x43 if ctrl => {
                        ctx.suppress_next_char = Some('\x03');
                        let eff = ctx.ui.on_char('\x03');
                        apply_effects(ctx, eff);
                        true
                    }
                    0x58 if ctrl => {
                        ctx.suppress_next_char = Some('\x18');
                        let eff = ctx.ui.on_char('\x18');
                        apply_effects(ctx, eff);
                        true
                    }
                    _ => false,
                }
            })
            .unwrap_or(false);
            if handled {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                with_ctx(|ctx| {
                    if ctx.suppress_next_char == Some(ch) {
                        ctx.suppress_next_char = None;
                        return;
                    }
                    ctx.suppress_next_char = None;
                    let eff = ctx.ui.on_char(ch);
                    apply_effects(ctx, eff);
                });
            }
            LRESULT(0)
        }
        WM_UNICHAR => {
            if wparam.0 == UNICODE_NOCHAR {
                return LRESULT(1);
            }
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                with_ctx(|ctx| {
                    let eff = ctx.ui.on_char(ch);
                    apply_effects(ctx, eff);
                });
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            with_ctx(|ctx| {
                // Khi PieWheel hoặc click Reply vừa bàn giao focus (180ms đầu), giữ lại focus tránh đóng nhầm!
                if ctx
                    .focus_granted_at
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(180))
                {
                    return;
                }
                ctx.focus_granted_at = None;
                if !ctx.ui.documents.as_ref().is_some_and(|p| p.dragging) {
                    close_documents(ctx, false);
                }
                close_quick_note(ctx, false);
                close_panel(ctx, false);
                if ctx.ui.close_notify_reply() {
                    set_window_focusable(ctx.hwnd, false);
                }
            });
            LRESULT(0)
        }
        WM_COPYDATA => {
            let cds = lparam.0 as *const COPYDATASTRUCT;
            if cds.is_null() {
                return LRESULT(0);
            }
            let cds = &*cds;
            if cds.dwData != piewheel_link::MAGIC
                || cds.lpData.is_null()
                || cds.cbData as usize > piewheel_link::MAX_BYTES
            {
                return LRESULT(0);
            }
            let bytes = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
            let Some(msg) = piewheel_link::parse(bytes) else {
                return LRESULT(0);
            };
            let handled = with_ctx(|ctx| match msg {
                piewheel_link::Msg::Notify {
                    app,
                    group,
                    tag,
                    color,
                    badge,
                    target,
                    title,
                    body,
                    error,
                } => {
                    sync_fullscreen(ctx);
                    let input = build_ipc_notify_input(
                        app,
                        group,
                        tag,
                        color,
                        badge,
                        target,
                        title,
                        body,
                        error,
                        &ctx.ui.config.accent_color,
                    );
                    crate::app_icons::remember_source(&input.app_id, "", &input.app_name);
                    let tb = ctx.taskbar_cache.query(ctx.hwnd);
                    ctx.taskbar_hook
                        .ensure_attached(ctx.taskbar_cache.tray_hwnd());
                    let _ = ctx.ui.set_taskbar_geometry(tb, ctx.dpi, false);
                    ctx.ui.push_notification(input);
                    sync_taskbar_poll_timer(ctx);
                    sync_gpu_release_timer(ctx);
                    true
                }
                piewheel_link::Msg::ClipQuiet { .. } => true,
                piewheel_link::Msg::Prewarm => {
                    prewarm_documents(ctx);
                    true
                }
                piewheel_link::Msg::DocumentSearch(query, filter) => {
                    ctx.pending_query = Some((query, filter, Instant::now()));
                    PostMessageW(ctx.hwnd, WM_OPEN_DOCUMENTS, WPARAM(0), LPARAM(0)).is_ok()
                }
                piewheel_link::Msg::QuickCapture => PostMessageW(
                    ctx.hwnd,
                    WM_COMMAND,
                    WPARAM(CMD_QUICK_CAPTURE as usize),
                    LPARAM(0),
                )
                .is_ok(),
                // Quản lý mic đã giao cho MuBar.
                piewheel_link::Msg::MicMute => false,
            })
            .unwrap_or(false);
            LRESULT(handled as isize)
        }
        WM_REPLY_RESULT => {
            with_ctx(|ctx| {
                let Some(pending) = ctx.pending_reply.as_ref() else {
                    return;
                };
                let Ok(outcome) = pending.result.try_recv() else {
                    return;
                };
                if let Some(pending) = ctx.pending_reply.take() {
                    let ok = outcome == system::ReplyOutcome::Typed;
                    if ctx
                        .ui
                        .finish_notify_reply(pending.item_id, pending.text, ok)
                    {
                        if let Some(wid) = pending.win_id {
                            ctx.notif_watcher.remove_win_notifications(vec![wid]);
                        }
                    }
                    show_reply_outcome(ctx, pending.item_id, outcome);
                    sync_taskbar_poll_timer(ctx);
                    sync_gpu_release_timer(ctx);
                }
            });
            LRESULT(0)
        }
        WM_APP_ICON_READY => {
            with_ctx(|ctx| ctx.ui.dirty = true);
            LRESULT(0)
        }
        WM_APP_NOTIF => {
            with_ctx(|ctx| {
                let events = ctx.notif_watcher.drain();
                if events.is_empty() || !ctx.ui.config.notify_enabled {
                    return;
                }
                sync_fullscreen(ctx);
                let mut config_dirty = false;
                let tb = ctx.taskbar_cache.query(ctx.hwnd);
                ctx.taskbar_hook
                    .ensure_attached(ctx.taskbar_cache.tray_hwnd());
                let _ = ctx.ui.set_taskbar_geometry(tb, ctx.dpi, false);
                for ev in events {
                    if ctx.ui.config.notify_hide_windows_banners
                        && !ev.aumid.is_empty()
                        && system::suppress_windows_banner(
                            &ev.aumid,
                            &mut ctx.ui.config.banner_backup,
                        )
                    {
                        config_dirty = true;
                    }
                    ctx.ui.push_notification(ev.input);
                }
                if config_dirty && config::save_config(&ctx.ui.config).is_err() {
                    system::restore_windows_banners(&mut ctx.ui.config.banner_backup);
                }
                sync_taskbar_poll_timer(ctx);
                sync_gpu_release_timer(ctx);
            });
            LRESULT(0)
        }
        WM_OPEN_DOCUMENTS => {
            with_ctx(|ctx| {
                if let Some((q, filter, received)) = ctx.pending_query.take() {
                    if let Some(f) = filter {
                        ctx.ui.config.document_filter = f;
                        let _ = config::save_config(&ctx.ui.config);
                    }
                    open_documents(ctx, q);
                    if let Some(p) = ctx.ui.documents.as_mut() {
                        p.input_paint_started = Some(received);
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_DOCUMENTS => {
            with_ctx(sync_documents);
            LRESULT(0)
        }
        WM_TIMER => {
            with_ctx(|ctx| match wparam.0 {
                TIMER_DOCUMENT_IDLE => {
                    let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENT_IDLE);
                    ctx.warm_documents.take();
                }
                TIMER_DOCUMENT_OPEN => {
                    let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENT_OPEN);
                    if let Some(path) = ctx.ui.documents.as_mut().and_then(|p| p.opening.take()) {
                        launch_document(ctx, path);
                    }
                }
                TIMER_DOCUMENT_DROP => {
                    let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENT_DROP);
                    let mut pt = POINT::default();
                    let inside = GetCursorPos(&mut pt).is_ok()
                        && pt.x >= ctx.win_rect.left
                        && pt.x <= ctx.win_rect.right
                        && pt.y >= ctx.win_rect.top
                        && pt.y <= ctx.win_rect.bottom;
                    if !inside {
                        close_documents(ctx, false);
                    }
                }
                TIMER_DOCUMENTS => {
                    let _ = KillTimer(ctx.hwnd, TIMER_DOCUMENTS);
                    if let (Some(s), Some(p)) = (&ctx.document_session, &ctx.ui.documents) {
                        if !p.query.is_empty() {
                            s.worker.request(
                                s.generation,
                                crate::documents::Task::Find(
                                    p.query.clone(),
                                    crate::documents::FILTERS
                                        .iter()
                                        .find(|(f, _)| *f == p.filter)
                                        .map_or("", |(_, scope)| *scope)
                                        .into(),
                                ),
                            );
                        }
                    }
                }
                TIMER_GPU_RELEASE => {
                    let _ = KillTimer(ctx.hwnd, TIMER_GPU_RELEASE);
                    ctx.gpu_release_timer_ms = 0;
                    if !ctx.window_shown {
                        ctx.pending_gpu_release = true;
                    }
                }
                TIMER_STARTUP_TRIM => {
                    let _ = KillTimer(ctx.hwnd, TIMER_STARTUP_TRIM);
                    if !ctx.window_shown {
                        perf::trim_process_working_set();
                    }
                }
                TIMER_TASKBAR_POLL => {
                    // Khay luôn hiện thì phải nhường chỗ khi có ứng dụng toàn màn hình.
                    if !ctx.ui.config.notify_hide_with_taskbar {
                        sync_fullscreen(ctx);
                    }
                    let _ = sync_taskbar_live(ctx);
                    sync_taskbar_poll_timer(ctx);
                }
                _ => {}
            });
            LRESULT(0)
        }
        WM_APP_TRAY => {
            let event = (lparam.0 & 0xFFFF) as u32;
            if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let should_post = with_ctx(|ctx| {
                    if ctx.last_tray_menu_at.elapsed().as_millis() < 220 {
                        return false;
                    }
                    ctx.last_tray_menu_at = Instant::now();
                    ctx.pending_tray_pt = Some(pt);
                    true
                })
                .unwrap_or(true);
                if should_post {
                    let _ = PostMessageW(hwnd, WM_APP_TRAY_MENU, WPARAM(0), LPARAM(0));
                }
            } else if event == WM_LBUTTONUP {
                let _ = PostMessageW(
                    hwnd,
                    WM_COMMAND,
                    WPARAM(CMD_DOCUMENT_SEARCH as usize),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        WM_APP_TRAY_MENU => {
            let (lang, startup, hide_tb, has_unread, dnd, anchor_pt) = with_ctx(|ctx| {
                (
                    i18n::Lang::from_code(&ctx.ui.config.language),
                    ctx.ui.config.start_with_windows,
                    ctx.ui.config.notify_hide_with_taskbar,
                    ctx.ui.notify.has_unread(),
                    ctx.ui.config.do_not_disturb,
                    ctx.pending_tray_pt.take(),
                )
            })
            .unwrap_or((i18n::Lang::Vi, false, true, false, false, None));
            let cmd =
                tray::show_context_menu(hwnd, lang, startup, hide_tb, has_unread, dnd, anchor_pt);
            if cmd != 0 {
                let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(cmd as usize), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as u32;
            match cmd {
                CMD_DOCUMENT_SEARCH => with_ctx(|ctx| open_documents(ctx, String::new())),
                CMD_QUICK_CAPTURE => with_ctx(open_quick_note),
                CMD_OPEN_NOTES => with_ctx(|ctx| open_notes_file(ctx)),
                CMD_TOGGLE_HIDE_TASKBAR => with_ctx(|ctx| {
                    ctx.ui.config.notify_hide_with_taskbar =
                        !ctx.ui.config.notify_hide_with_taskbar;
                    let _ = config::save_config(&ctx.ui.config);
                    let tb = system::taskbar_geometry(ctx.hwnd);
                    let _ = ctx.ui.set_taskbar_geometry(tb, ctx.dpi, false);
                    ctx.ui.recompute_notify_layout();
                    ctx.ui.dirty = true;
                    sync_taskbar_poll_timer(ctx);
                }),
                CMD_SETTINGS => with_ctx(|ctx| open_panel(ctx, PanelKind::Settings)),
                CMD_HISTORY => with_ctx(|ctx| open_panel(ctx, PanelKind::History)),
                CMD_TOGGLE_DND => with_ctx(|ctx| {
                    ctx.ui.config.do_not_disturb = !ctx.ui.config.do_not_disturb;
                    let _ = config::save_config(&ctx.ui.config);
                }),
                CMD_CLEAR_NOTIFS => with_ctx(|ctx| {
                    let wids = ctx.ui.notify.clear_all();
                    ctx.notif_watcher.remove_win_notifications(wids);
                    ctx.ui.recompute_notify_layout();
                    ctx.ui.dirty = true;
                    sync_taskbar_poll_timer(ctx);
                    sync_gpu_release_timer(ctx);
                }),
                CMD_TOGGLE_STARTUP => with_ctx(|ctx| {
                    let next = !ctx.ui.config.start_with_windows;
                    let _ = system::set_start_with_windows(next);
                    ctx.ui.config.start_with_windows = system::is_start_with_windows();
                    let _ = config::save_config(&ctx.ui.config);
                }),
                CMD_QUIT => {
                    with_ctx(|ctx| {
                        if !ctx.ui.config.banner_backup.is_empty() {
                            system::restore_windows_banners(&mut ctx.ui.config.banner_backup);
                            let _ = config::save_config(&ctx.ui.config);
                        }
                    });
                    let _ = DestroyWindow(hwnd);
                    None
                }
                _ => None,
            };
            LRESULT(0)
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            // Đổi sáng/tối hoặc tương phản cao trong Windows.
            with_ctx(|ctx| ctx.ui.refresh_theme());
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DISPLAYCHANGE => {
            with_ctx(|ctx| refresh_display(ctx, ctx.dpi));
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as f32;
            if dpi >= 72.0 {
                with_ctx(|ctx| refresh_display(ctx, dpi));
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize => {
            with_ctx(|ctx| {
                ctx.mouse_tracked = false;
                ctx.ui.on_mouse_leave();
                ctx.taskbar_hook.detach();
                refresh_display(ctx, ctx.dpi);
            });
            LRESULT(1)
        }
        WM_CLOSE => {
            with_ctx(|ctx| {
                if !ctx.ui.config.banner_backup.is_empty() {
                    system::restore_windows_banners(&mut ctx.ui.config.banner_backup);
                    let _ = config::save_config(&ctx.ui.config);
                }
            });
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                with_ctx(|ctx| {
                    if !ctx.ui.config.banner_backup.is_empty() {
                        system::restore_windows_banners(&mut ctx.ui.config.banner_backup);
                        let _ = config::save_config(&ctx.ui.config);
                    }
                });
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => {
            let is_taskbar_created = with_ctx(|ctx| {
                if ctx.wm_taskbar_created != 0 && msg == ctx.wm_taskbar_created {
                    ctx.taskbar_hook.detach();
                    ctx.attached_owner = HWND::default();
                    refresh_display(ctx, ctx.dpi);
                    ctx.tray.re_add();
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
            if is_taskbar_created {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
    }
}

pub fn run() {
    let class_name = w!("DynamicRustNativeIsland");

    let Some(_single_instance) = SingleInstanceGuard::acquire_named(SINGLE_INSTANCE_MUTEX_NAME)
    else {
        unsafe {
            if let Ok(existing) = FindWindowW(class_name, PCWSTR::null()) {
                if !existing.is_invalid() {
                    let _ = PostMessageW(
                        existing,
                        WM_COMMAND,
                        WPARAM(CMD_DOCUMENT_SEARCH as usize),
                        LPARAM(0),
                    );
                }
            }
        }
        return;
    };

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let mut initial_cfg: AppConfig = config::load_config();
    // Dọn bản sao lưu còn lại sau lần thoát bất thường trước khi nhận thông báo mới.
    if !initial_cfg.banner_backup.is_empty() {
        system::restore_windows_banners(&mut initial_cfg.banner_backup);
        let _ = config::save_config(&initial_cfg);
    }
    initial_cfg.start_with_windows = system::is_start_with_windows();

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    unsafe {
        #[allow(clippy::manual_dangling_ptr)]
        let app_icon = LoadIconW(hinstance, PCWSTR(1usize as *const u16)).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hIconSm: app_icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }

    let ex_style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            PCWSTR(w!("Rustamic").as_ptr()),
            WS_POPUP,
            0,
            0,
            CANVAS_W as i32,
            CANVAS_H as i32,
            None,
            None,
            hinstance,
            None,
        )
        .expect("Failed to create PieWheel Companion window")
    };

    let dpi = unsafe {
        let d = GetDpiForWindow(hwnd);
        if d > 0 {
            d as f32
        } else {
            96.0
        }
    };

    apply_ghost_mode(hwnd, initial_cfg.ghost_mode);
    extend_dwm_frame(hwnd);
    set_click_through(hwnd, true);
    let (init_rect, actual_dpi) = position_window_for_mode(hwnd, None, dpi, WindowMode::TopCenter);
    let monitor_hz = perf::detect_monitor_refresh_hz_for_window(hwnd).clamp(60, 240);

    unsafe {
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
        let _ = SetTimer(hwnd, TIMER_STARTUP_TRIM, 2_000, None);
    }

    let wm_taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let tray_icon = TrayIcon::new(hwnd, WM_APP_TRAY);
    crate::app_icons::notify_when_loaded(hwnd, WM_APP_ICON_READY);
    let notif_watcher = NotificationWatcher::start(hwnd, WM_APP_NOTIF, initial_cfg.notify_enabled);

    APP_CTX.with(|cell| {
        *cell.borrow_mut() = Some(AppContext {
            hwnd,
            dpi: actual_dpi,
            monitor_hz,
            win_rect: init_rect,
            ui: UiState::new(initial_cfg),
            tray: tray_icon,
            wm_taskbar_created,
            last_tray_menu_at: Instant::now() - Duration::from_secs(5),
            pending_tray_pt: None,
            window_shown: false,
            window_mode: WindowMode::Hidden,
            click_through: true,
            renderer_alive: false,
            gpu_release_timer_ms: 0,
            pending_gpu_release: false,
            pending_focus_input: false,
            focus_granted_at: None,
            suppress_next_char: None,
            mouse_tracked: false,
            taskbar_poll_ms: 0,
            taskbar_cache: system::TaskbarCache::default(),
            taskbar_hook: TaskbarWinEventHook::new(),
            attached_owner: HWND::default(),
            pending_drag_out_path: None,
            document_session: None,
            warm_documents: None,
            pending_query: None,
            prev_foreground: None,
            notif_watcher,
            pending_reply: None,
        });
    });

    // Chỉ tạo renderer khi giao diện cần hiển thị.
    let mut renderer_opt: Option<NativeRenderer> = None;
    let mut device_lost_retry_at: Option<Instant> = None;
    let frame_timer = HighResTimer::new();
    let mut last_frame = Instant::now();
    let mut msg = MSG::default();

    'main_loop: loop {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'main_loop;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                with_ctx(sync_documents);
            }
        }

        let mut wait_us: Option<u64> = None;
        let mut wait_for_screen = false;
        let mut drag_out_path: Option<String> = None;

        APP_CTX.with(|cell| {
            if let Some(ctx) = cell.borrow_mut().as_mut() {
                if let Some(p) = ctx.pending_drag_out_path.take() {
                    drag_out_path = Some(p);
                }

                if ctx.pending_gpu_release {
                    ctx.pending_gpu_release = false;
                    if !ctx.window_shown {
                        if let Some(mut r) = renderer_opt.take() {
                            r.trim_gpu_memory();
                            drop(r);
                        }
                        ctx.renderer_alive = false;
                        perf::trim_process_working_set();
                        sync_gpu_release_timer(ctx);
                    }
                }

                let frame_interval = ctx.ui.frame_interval_us(ctx.monitor_hz);
                let animating = frame_interval.is_some();
                let deadline_due = ctx.ui.next_deadline_us().is_some_and(|us| us <= 1_500);
                // Tin nhắn Win32 hay đánh thức vòng lặp giữa chừng: chỉ vẽ khi đã tới nhịp.
                let since_last = last_frame.elapsed().as_micros() as u64;
                let next_frame_us = frame_interval.map(|us| match us {
                    // Chuyển động nhanh đi theo nhịp màn hình.
                    ..=SLOW_FRAME_US => 0,
                    _ => us.saturating_sub(since_last + 1_000),
                });
                let wanted = ctx.ui.dirty || deadline_due || next_frame_us == Some(0);
                let screen_busy = wanted
                    && ctx.window_shown
                    && renderer_opt.as_mut().is_some_and(|r| !r.frame_ready());

                if screen_busy {
                    wait_for_screen = true;
                    wait_us = Some(40_000);
                } else if wanted {
                    if animating && ctx.ui.window_mode() == WindowMode::BottomRight {
                        let _ = sync_taskbar_live(ctx);
                    }
                    let frame_start = Instant::now();
                    let dt = if animating {
                        frame_start
                            .duration_since(last_frame)
                            .as_secs_f32()
                            .clamp(0.001, 0.033)
                    } else {
                        1.0 / 120.0
                    };
                    last_frame = frame_start;

                    ctx.ui.tick(dt);
                    sync_window_visibility(ctx, &mut renderer_opt, &mut device_lost_retry_at);

                    if ctx.window_shown && (animating || ctx.ui.dirty) {
                        if let Some(renderer) =
                            ensure_renderer(ctx, &mut renderer_opt, &mut device_lost_retry_at)
                        {
                            ctx.ui.render(renderer);
                            if ctx.window_mode == WindowMode::BottomRight {
                                sync_notify_click_through(ctx);
                            }
                        }
                    } else if !ctx.window_shown {
                        ctx.ui.dirty = false;
                    }

                    if let Some(interval_us) = ctx.ui.frame_interval_us(ctx.monitor_hz) {
                        let spent_us = frame_start.elapsed().as_micros() as u64;
                        wait_for_screen = ctx.window_shown && interval_us <= SLOW_FRAME_US;
                        wait_us = Some(if wait_for_screen {
                            40_000
                        } else {
                            interval_us.saturating_sub(spent_us).max(1_000)
                        });
                    } else if let Some(deadline_sleep) = ctx.ui.next_deadline_us() {
                        wait_us = Some(deadline_sleep);
                    }
                } else {
                    sync_window_visibility(ctx, &mut renderer_opt, &mut device_lost_retry_at);
                    wait_us = match (next_frame_us, ctx.ui.next_deadline_us()) {
                        (Some(a), Some(b)) => Some(a.min(b).max(500)),
                        (a, b) => a.or(b),
                    };
                }

                // Một frame tĩnh cũng có thể mất thiết bị. Hẹn vẽ lại ngay cả khi
                // không còn animation, timer hay tin nhắn nào đánh thức vòng lặp.
                if ctx.ui.window_mode() != WindowMode::Hidden {
                    if renderer_opt.as_ref().is_some_and(|r| r.device_lost) {
                        device_lost_retry_at
                            .get_or_insert_with(|| Instant::now() + Duration::from_millis(500));
                    }
                    if let Some(retry) = device_lost_retry_at {
                        ctx.ui.dirty = true;
                        wait_us = Some(retry_wait_us(
                            Instant::now(),
                            retry,
                            ctx.ui.next_deadline_us(),
                        ));
                    }
                }
            }
        });

        if let Some(path) = drag_out_path {
            let _ = system::start_file_drag_out(&path);
            with_ctx(|ctx| {
                if let Some(p) = ctx.ui.documents.as_mut() {
                    p.dragging = false;
                    unsafe {
                        SetTimer(ctx.hwnd, TIMER_DOCUMENT_DROP, 600, None);
                    }
                }
            });
        }

        unsafe {
            match wait_us {
                None => {
                    let _ = MsgWaitForMultipleObjectsEx(
                        Some(&[]),
                        INFINITE,
                        QS_ALLINPUT,
                        MWMO_INPUTAVAILABLE,
                    );
                    last_frame = Instant::now();
                }
                Some(us) if us >= 500 => {
                    let waited = if let Some(h) = frame_timer.raw_handle() {
                        if frame_timer.arm_us(us) {
                            let screen = renderer_opt.as_mut().filter(|_| wait_for_screen);
                            let mut handles = [h, HANDLE::default()];
                            let count = 1 + screen.is_some() as usize;
                            if let Some(r) = &screen {
                                handles[1] = r.frame_latency_handle();
                            }
                            let woke = MsgWaitForMultipleObjectsEx(
                                Some(&handles[..count]),
                                INFINITE,
                                QS_ALLINPUT,
                                MWMO_INPUTAVAILABLE,
                            );
                            if let (Some(r), 1) = (screen, woke.0.wrapping_sub(WAIT_OBJECT_0.0)) {
                                r.mark_frame_ready();
                            }
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if !waited {
                        let ms = (us / 1000).clamp(1, u32::MAX as u64) as u32;
                        let _ = MsgWaitForMultipleObjectsEx(
                            Some(&[]),
                            ms,
                            QS_ALLINPUT,
                            MWMO_INPUTAVAILABLE,
                        );
                    }
                    if us > 50_000 {
                        last_frame = Instant::now();
                    }
                }
                _ => {}
            }
        }
    }

    APP_CTX.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_retry_respects_popup_deadline_and_does_not_spin() {
        let now = Instant::now();
        let retry = now + Duration::from_millis(500);
        assert_eq!(retry_wait_us(now, retry, None), 500_000);
        assert_eq!(retry_wait_us(now, retry, Some(75_000)), 75_000);
        assert_eq!(retry_wait_us(retry, retry, None), 1_000);
    }

    #[test]
    fn taskbar_uses_fast_polling_only_for_motion_or_nearby_pointer() {
        for visible in [true, false] {
            assert_eq!(taskbar_poll_ms(visible, true, false), 16);
            assert_eq!(taskbar_poll_ms(visible, false, true), 16);
        }
        assert_eq!(taskbar_poll_ms(true, false, false), 64);
        assert_eq!(taskbar_poll_ms(false, false, false), 200);
    }

    #[test]
    fn clamp_window_keeps_canvas_inside_target_monitor() {
        let primary = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            clamp_window_to_monitor(690, -4, 540, 440, primary),
            (690, 0)
        );
        assert_eq!(clamp_window_to_monitor(-20, 10, 540, 440, primary), (0, 10));
        assert_eq!(
            clamp_window_to_monitor(1800, 10, 540, 440, primary),
            (1380, 10)
        );
    }

    #[test]
    fn single_instance_mutex_blocks_second_acquire_until_dropped() {
        let name = w!("Local\\Rustamic_Test_Minimal_SingleInstance");
        let first = SingleInstanceGuard::acquire_named(name);
        assert!(first.is_some());
        assert!(SingleInstanceGuard::acquire_named(name).is_none());
        drop(first);
        assert!(SingleInstanceGuard::acquire_named(name).is_some());
    }
}
