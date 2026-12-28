use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

const CF_UNICODETEXT_ID: u32 = 13;
const MAX_CLIP_BYTES: usize = 8192;

struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

/// Đọc chuỗi UTF-16 từ clipboard Windows (tối đa 8 KB) để dán vào ô tìm tài liệu / ghi chú nhanh.
pub fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return None;
        }
        let _guard = ClipboardGuard;
        let handle = GetClipboardData(CF_UNICODETEXT_ID).ok()?;
        if handle.is_invalid() {
            return None;
        }
        let hglobal = HGLOBAL(handle.0);
        let ptr = GlobalLock(hglobal) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let max_units = MAX_CLIP_BYTES / 2;
        let mut len = 0usize;
        while len < max_units && *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let text = String::from_utf16_lossy(slice);
        let _ = GlobalUnlock(hglobal);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }
}

/// Ghi chuỗi UTF-16 vào clipboard Windows (chép đường dẫn tài liệu, hoặc câu trả lời chưa gõ hộ được).
pub fn write_clipboard_text(text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);

        // App khác có thể đang giữ clipboard trong chốc lát.
        let mut tries = 0;
        while OpenClipboard(HWND::default()).is_err() {
            tries += 1;
            if tries >= 5 {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let _guard = ClipboardGuard;
        if EmptyClipboard().is_err() {
            return false;
        }
        SetClipboardData(CF_UNICODETEXT_ID, HANDLE(hmem.0)).is_ok()
    }
}
