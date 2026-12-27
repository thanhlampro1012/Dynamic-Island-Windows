/// Thu gọn bộ nhớ working-set của tiến trình khi ẩn hoàn toàn.
pub fn trim_process_working_set() {
    use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

/// Lấy tần số quét của màn hình đang chứa cửa sổ (đa màn hình).
pub fn detect_monitor_refresh_hz_for_window(hwnd: windows::Win32::Foundation::HWND) -> u32 {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromWindow, DEVMODEW, ENUM_CURRENT_SETTINGS,
        MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    };

    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut _).as_bool() {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if EnumDisplaySettingsW(
                PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
            )
            .as_bool()
                && (30..=1000).contains(&dm.dmDisplayFrequency)
            {
                return dm.dmDisplayFrequency;
            }
        }
    }
    60
}

/// Waitable timer độ phân giải cao (Windows 10 1803+) giúp ngủ sâu 0% CPU khi chờ frame hoặc deadline.
pub struct HighResTimer {
    handle: Option<windows::Win32::Foundation::HANDLE>,
}

impl HighResTimer {
    pub fn new() -> Self {
        use windows::Win32::System::Threading::{
            CreateWaitableTimerExW, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
        };
        const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
        let handle = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
            .ok()
            .filter(|h| !h.is_invalid())
            .or_else(|| {
                CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS)
                    .ok()
                    .filter(|h| !h.is_invalid())
            })
        };
        Self { handle }
    }

    pub fn raw_handle(&self) -> Option<windows::Win32::Foundation::HANDLE> {
        self.handle
    }

    pub fn arm_us(&self, us: u64) -> bool {
        use windows::Win32::System::Threading::SetWaitableTimer;
        if let Some(h) = self.handle {
            let due_time: i64 = -((us.max(500) as i64) * 10);
            unsafe {
                return SetWaitableTimer(h, &due_time, 0, None, None, false).is_ok();
            }
        }
        false
    }
}

impl Drop for HighResTimer {
    fn drop(&mut self) {
        if let Some(h) = self.handle.take() {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(h);
            }
        }
    }
}

/// Log thời gian mở/tìm tài liệu (chỉ ghi khi đặt biến môi trường `ISLAND_DOCUMENT_PERF_LOG`).
pub fn document_timing(event: &str, started: std::time::Instant) {
    if let Some(path) = std::env::var_os("ISLAND_DOCUMENT_PERF_LOG") {
        use std::io::Write;
        if let Ok(mut log) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(
                log,
                "{event}={:.2}ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
    }
}
