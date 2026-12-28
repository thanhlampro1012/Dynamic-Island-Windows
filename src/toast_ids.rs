//! Biết ngay khi Windows có thông báo mới mà không phải hỏi lại cả danh sách.
//!
//! App không đóng gói MSIX không nhận được sự kiện `NotificationChanged`, còn
//! `GetNotificationsAsync` mất khoảng 70 ms cho mỗi tin đang nằm trong Action Center.
//! Vì vậy chỉ đọc **số thứ tự** của tin mới từ dữ liệu thông báo của Windows (khoảng 0,1 ms),
//! nội dung vẫn lấy qua `UserNotificationListener` theo quyền người dùng đã cấp.

use std::ffi::{c_char, c_int, c_void, CString};
use std::ptr::null_mut;
use windows::core::{s, w, PCSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

type Handle = *mut c_void;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READONLY: c_int = 1;

struct Api {
    open: unsafe extern "system" fn(*const c_char, *mut Handle, c_int, *const c_char) -> c_int,
    close: unsafe extern "system" fn(Handle) -> c_int,
    busy_timeout: unsafe extern "system" fn(Handle, c_int) -> c_int,
    prepare: unsafe extern "system" fn(
        Handle,
        *const c_char,
        c_int,
        *mut Handle,
        *mut *const c_char,
    ) -> c_int,
    bind_int64: unsafe extern "system" fn(Handle, c_int, i64) -> c_int,
    step: unsafe extern "system" fn(Handle) -> c_int,
    column_int64: unsafe extern "system" fn(Handle, c_int) -> i64,
    reset: unsafe extern "system" fn(Handle) -> c_int,
    finalize: unsafe extern "system" fn(Handle) -> c_int,
}

impl Api {
    unsafe fn load(lib: HMODULE) -> Option<Self> {
        unsafe fn get<T: Copy>(lib: HMODULE, name: PCSTR) -> Option<T> {
            let f = GetProcAddress(lib, name)?;
            debug_assert_eq!(std::mem::size_of::<T>(), std::mem::size_of_val(&f));
            Some(std::mem::transmute_copy(&f))
        }
        Some(Self {
            open: get(lib, s!("sqlite3_open_v2"))?,
            close: get(lib, s!("sqlite3_close"))?,
            busy_timeout: get(lib, s!("sqlite3_busy_timeout"))?,
            prepare: get(lib, s!("sqlite3_prepare_v2"))?,
            bind_int64: get(lib, s!("sqlite3_bind_int64"))?,
            step: get(lib, s!("sqlite3_step"))?,
            column_int64: get(lib, s!("sqlite3_column_int64"))?,
            reset: get(lib, s!("sqlite3_reset"))?,
            finalize: get(lib, s!("sqlite3_finalize"))?,
        })
    }
}

/// Kết nối chỉ đọc, dùng trên đúng một luồng.
pub struct ToastIds {
    lib: HMODULE,
    api: Api,
    db: Handle,
    query: Handle,
    last: i64,
}

impl ToastIds {
    /// `None` khi máy không có thư viện hoặc cấu trúc dữ liệu đã đổi. Tin cũ được bỏ qua.
    pub fn open() -> Option<Self> {
        let base = std::env::var("LOCALAPPDATA").ok()?;
        Self::open_at(&format!(
            "{base}\\Microsoft\\Windows\\Notifications\\wpndatabase.db"
        ))
    }

    fn open_at(path: &str) -> Option<Self> {
        let path = CString::new(path).ok()?;
        unsafe {
            let lib =
                LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let Some(api) = Api::load(lib) else {
                let _ = FreeLibrary(lib);
                return None;
            };
            // Từ đây `Drop` lo phần dọn dẹp khi có bước nào hỏng.
            let mut this = Self {
                lib,
                api,
                db: null_mut(),
                query: null_mut(),
                last: 0,
            };
            let opened = (this.api.open)(
                path.as_ptr(),
                &mut this.db,
                SQLITE_OPEN_READONLY,
                std::ptr::null(),
            );
            if opened != SQLITE_OK {
                return None;
            }
            (this.api.busy_timeout)(this.db, 50);
            let mut newest =
                this.prepare(c"SELECT max(Id) FROM Notification WHERE Type='toast'")?;
            let found = (this.api.step)(newest) == SQLITE_ROW;
            this.last = (this.api.column_int64)(newest, 0);
            (this.api.finalize)(std::mem::replace(&mut newest, null_mut()));
            this.query = this.prepare(
                c"SELECT Id FROM Notification WHERE Type='toast' AND Id>?1 ORDER BY Id LIMIT 32",
            )?;
            found.then_some(this)
        }
    }

    unsafe fn prepare(&self, sql: &std::ffi::CStr) -> Option<Handle> {
        let mut stmt = null_mut();
        let rc = (self.api.prepare)(self.db, sql.as_ptr(), -1, &mut stmt, null_mut());
        (rc == SQLITE_OK && !stmt.is_null()).then_some(stmt)
    }

    /// Các tin xuất hiện từ lần gọi trước. `None` khi không đọc được, ví dụ dữ liệu đang bận.
    pub fn take_new(&mut self) -> Option<Vec<u32>> {
        unsafe {
            if (self.api.bind_int64)(self.query, 1, self.last) != SQLITE_OK {
                return None;
            }
            let mut out = Vec::new();
            let end = loop {
                match (self.api.step)(self.query) {
                    SQLITE_ROW => out.push((self.api.column_int64)(self.query, 0)),
                    rc => break rc,
                }
            };
            (self.api.reset)(self.query);
            if end != SQLITE_DONE {
                return None;
            }
            if let Some(newest) = out.last() {
                self.last = *newest;
            }
            Some(
                out.into_iter()
                    .filter_map(|id| id.try_into().ok())
                    .collect(),
            )
        }
    }
}

impl Drop for ToastIds {
    fn drop(&mut self) {
        unsafe {
            if !self.query.is_null() {
                (self.api.finalize)(self.query);
            }
            if !self.db.is_null() {
                (self.api.close)(self.db);
            }
            let _ = FreeLibrary(self.lib);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_database_falls_back() {
        assert!(ToastIds::open_at("Z:\\khong\\co\\wpndatabase.db").is_none());
    }

    /// Cần dữ liệu thông báo thật của máy: `cargo test reads_real_ids -- --ignored`.
    #[test]
    #[ignore]
    fn reads_real_ids() {
        let mut ids = ToastIds::open().expect("wpndatabase.db");
        assert!(ids.last > 0);
        let t = std::time::Instant::now();
        assert_eq!(ids.take_new(), Some(vec![]));
        assert!(t.elapsed().as_millis() < 50);
        ids.last = 0;
        assert!(!ids.take_new().unwrap().is_empty());
    }
}
