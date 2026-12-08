use crate::lyrics::{url_encode_component, WinHttpClient};
use serde_json::Value;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW};

const CF_UNICODETEXT_ID: u32 = 13;
const MAX_CLIP_RECENT: usize = 8;
const MAX_CLIP_BYTES: usize = 8192;

struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

pub fn install_clipboard_listener(hwnd: HWND) {
    unsafe {
        let _ = AddClipboardFormatListener(hwnd);
    }
}

pub fn remove_clipboard_listener(hwnd: HWND) {
    unsafe {
        let _ = RemoveClipboardFormatListener(hwnd);
    }
}

/// Reads plain UTF-16 text from the Windows clipboard (capped at 8 KB).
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

/// Writes UTF-16 text to the Windows clipboard cleanly.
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

        if OpenClipboard(HWND::default()).is_err() {
            return false;
        }
        let _guard = ClipboardGuard;
        if EmptyClipboard().is_err() {
            return false;
        }
        SetClipboardData(CF_UNICODETEXT_ID, HANDLE(hmem.0)).is_ok()
    }
}

/// Collapses the Island first, waits briefly, then sends Ctrl+V to the active foreground window.
pub fn send_ctrl_v_async(island_hwnd_raw: isize) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(55));
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0 as isize == 0 || fg.0 as isize == island_hwnd_raw {
                return;
            }
            let make_key = |vk: u16, flags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk),
                        wScan: 0,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            let inputs = [
                make_key(VK_CONTROL.0, Default::default()),
                make_key(VK_V.0, Default::default()),
                make_key(VK_V.0, KEYEVENTF_KEYUP),
                make_key(VK_CONTROL.0, KEYEVENTF_KEYUP),
            ];
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    });
}

#[derive(Debug, Clone, Default)]
pub struct ClipboardHistory {
    pub recent: Vec<String>,
    pub pinned: Vec<String>,
    pub ignore_next: Option<String>,
}

impl ClipboardHistory {
    pub fn with_pinned(pinned: Vec<String>) -> Self {
        Self {
            recent: Vec::new(),
            pinned,
            ignore_next: None,
        }
    }

    /// Records a newly copied clip, deduplicating recent entries and respecting `ignore_next`.
    pub fn push_copied(&mut self, text: String) -> bool {
        let normalized = text.trim().to_string();
        if normalized.is_empty() {
            return false;
        }
        if self.ignore_next.as_deref() == Some(normalized.as_str()) {
            self.ignore_next = None;
            return false;
        }
        if self.pinned.iter().any(|p| p == &normalized) {
            return false;
        }
        self.recent.retain(|item| item != &normalized);
        self.recent.insert(0, normalized);
        if self.recent.len() > MAX_CLIP_RECENT {
            self.recent.truncate(MAX_CLIP_RECENT);
        }
        true
    }

    pub fn toggle_pin(&mut self, text: &str) -> bool {
        if let Some(pos) = self.pinned.iter().position(|p| p == text) {
            let item = self.pinned.remove(pos);
            self.recent.retain(|r| r != &item);
            self.recent.insert(0, item);
            if self.recent.len() > MAX_CLIP_RECENT {
                self.recent.truncate(MAX_CLIP_RECENT);
            }
            false
        } else {
            self.recent.retain(|r| r != text);
            self.pinned.insert(0, text.to_string());
            if self.pinned.len() > MAX_CLIP_RECENT {
                self.pinned.truncate(MAX_CLIP_RECENT);
            }
            true
        }
    }

    pub fn clear_recent(&mut self) {
        self.recent.clear();
    }

    /// Returns `(text, is_pinned)` ordered with pinned entries first, then recent entries.
    pub fn all_items(&self) -> Vec<(String, bool)> {
        let mut out = Vec::with_capacity(self.pinned.len() + self.recent.len());
        for p in &self.pinned {
            out.push((p.clone(), true));
        }
        for r in &self.recent {
            if !self.pinned.iter().any(|p| p == r) {
                out.push((r.clone(), false));
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipPreview {
    Color { hex: String, r: u8, g: u8, b: u8 },
    Math { expr: String, result: String },
    Translate { source: String, translated: String },
}

/// Detects a pure HEX color (`#RGB` or `#RRGGBB`) or math expression locally in <1ms.
pub fn analyze_local_clip(raw: &str) -> Option<ClipPreview> {
    let t = raw.trim();
    if let Some((hex, r, g, b)) = parse_hex_color(t) {
        return Some(ClipPreview::Color { hex, r, g, b });
    }
    if let Some((expr, result)) = eval_math_expression(t) {
        return Some(ClipPreview::Math { expr, result });
    }
    None
}

pub fn parse_hex_color(raw: &str) -> Option<(String, u8, u8, u8)> {
    let s = raw.trim().strip_prefix('#')?;
    if !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let (r, g, b) = match s.len() {
        3 => {
            let bytes = s.as_bytes();
            let r = u8::from_str_radix(&format!("{0}{0}", bytes[0] as char), 16).ok()?;
            let g = u8::from_str_radix(&format!("{0}{0}", bytes[1] as char), 16).ok()?;
            let b = u8::from_str_radix(&format!("{0}{0}", bytes[2] as char), 16).ok()?;
            (r, g, b)
        }
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            (r, g, b)
        }
        _ => return None,
    };
    Some((format!("#{0:02x}{1:02x}{2:02x}", r, g, b), r, g, b))
}

/// Evaluates simple arithmetic (`+`, `-`, `*`, `/`, `%`, `^`, parentheses) safely in pure Rust.
/// Rejects dates (`2026-12-08`) and bare numbers without any operator.
pub fn eval_math_expression(raw: &str) -> Option<(String, String)> {
    let s = raw.trim();
    if s.len() < 3 || s.len() > 64 || s.contains('\n') {
        return None;
    }
    // Reject ISO-like dates (e.g. 2026-12-08 or 12/08/2026) and negative single numbers
    if is_date_like(s) {
        return None;
    }
    let expr_src: String = s
        .chars()
        .map(|c| match c {
            '×' | 'x' | 'X' => '*',
            '÷' => '/',
            _ => c,
        })
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    let bytes = expr_src.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    // Must contain at least one binary operator to avoid triggering on bare numbers
    let has_op = bytes
        .iter()
        .enumerate()
        .any(|(i, &b)| matches!(b, b'+' | b'*' | b'/' | b'%' | b'^') || (b == b'-' && i > 0));
    if !has_op {
        return None;
    }

    let mut parser = MathParser { s: bytes, pos: 0 };
    let val = parser.parse_expr()?;
    if parser.pos != bytes.len() || !val.is_finite() {
        return None;
    }
    let formatted = if (val - val.round()).abs() < 1e-9 && val.abs() < 1e13 {
        format!("{}", val.round() as i64)
    } else {
        let mut f = format!("{val:.6}");
        while f.contains('.') && f.ends_with('0') {
            f.pop();
        }
        if f.ends_with('.') {
            f.pop();
        }
        f
    };
    Some((s.to_string(), formatted))
}

fn is_date_like(s: &str) -> bool {
    let parts_dash: Vec<&str> = s.split('-').collect();
    if parts_dash.len() == 3
        && parts_dash[0].len() == 4
        && parts_dash.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        return true;
    }
    let parts_slash: Vec<&str> = s.split('/').collect();
    parts_slash.len() == 3
        && parts_slash
            .iter()
            .all(|p| (1..=4).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit()))
}

struct MathParser<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> MathParser<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.pos).copied()
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut lhs = self.parse_term()?;
        while let Some(op) = self.peek() {
            if op == b'+' || op == b'-' {
                self.pos += 1;
                let rhs = self.parse_term()?;
                lhs = if op == b'+' { lhs + rhs } else { lhs - rhs };
            } else {
                break;
            }
        }
        Some(lhs)
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut lhs = self.parse_power()?;
        while let Some(op) = self.peek() {
            if matches!(op, b'*' | b'/' | b'%') {
                self.pos += 1;
                let rhs = self.parse_power()?;
                lhs = match op {
                    b'*' => lhs * rhs,
                    b'/' => {
                        if rhs.abs() < 1e-12 {
                            return None;
                        }
                        lhs / rhs
                    }
                    b'%' => {
                        if rhs.abs() < 1e-12 {
                            return None;
                        }
                        lhs % rhs
                    }
                    _ => unreachable!(),
                };
            } else {
                break;
            }
        }
        Some(lhs)
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if self.peek() == Some(b'^') {
            self.pos += 1;
            let exp = self.parse_power()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        if self.peek() == Some(b'-') {
            self.pos += 1;
            return Some(-self.parse_unary()?);
        }
        if self.peek() == Some(b'+') {
            self.pos += 1;
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Option<f64> {
        if self.peek() == Some(b'(') {
            self.pos += 1;
            let val = self.parse_expr()?;
            if self.peek() != Some(b')') {
                return None;
            }
            self.pos += 1;
            return Some(val);
        }
        let start = self.pos;
        let mut seen_dot = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(&self.s[start..self.pos])
            .ok()?
            .parse::<f64>()
            .ok()
    }
}

/// Returns `true` when `raw` looks like a short English word or phrase worth translating EN -> VI.
pub fn is_short_english_phrase(raw: &str) -> bool {
    let s = raw.trim();
    if s.len() < 2 || s.len() > 140 || s.contains('\n') {
        return false;
    }
    let low = s.to_ascii_lowercase();
    if low.starts_with("http://")
        || low.starts_with("https://")
        || low.starts_with("c:\\")
        || low.starts_with("d:\\")
        || s.contains(":\\")
        || s.contains('@')
        || s.starts_with('#')
    {
        return false;
    }
    // Must be pure ASCII letters/punctuation/spaces (reject Vietnamese diacritics or CJK)
    if !s.is_ascii() {
        return false;
    }
    // Reject obvious code tokens with underscores, brackets, or semicolons
    if s.contains('{') || s.contains('}') || s.contains(';') || s.contains("::") || s.contains('_') {
        return false;
    }
    let alpha_count = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let word_count = s.split_whitespace().count();
    alpha_count >= 2 && (1..=12).contains(&word_count)
}

/// Spawns a lightweight background WinHTTP translation lookup (EN -> VI) and posts `msg_id` on success.
pub fn spawn_translate_preview(
    raw: String,
    hwnd_raw: isize,
    msg_id: u32,
    out_slot: std::sync::Arc<std::sync::Mutex<Option<ClipPreview>>>,
) {
    if !is_short_english_phrase(&raw) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("clip-translate".to_string())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut http = WinHttpClient::new_with_timeouts(2000, 2500);
            let path = format!(
                "/translate_a/single?client=gtx&sl=en&tl=vi&dt=t&q={}",
                url_encode_component(raw.trim())
            );
            let Ok((200, body)) = http.get("translate.googleapis.com", &path, "Accept: application/json\r\n")
            else {
                return;
            };
            let Ok(json) = serde_json::from_str::<Value>(&body) else {
                return;
            };
            let mut translated = String::new();
            if let Some(segs) = json.get(0).and_then(Value::as_array) {
                for seg in segs {
                    if let Some(part) = seg.get(0).and_then(Value::as_str) {
                        translated.push_str(part);
                    }
                }
            }
            let cleaned = translated.trim().to_string();
            if cleaned.is_empty() || cleaned.eq_ignore_ascii_case(raw.trim()) {
                return;
            }
            if let Ok(mut g) = out_slot.lock() {
                *g = Some(ClipPreview::Translate {
                    source: raw.trim().to_string(),
                    translated: cleaned,
                });
            }
            unsafe {
                let _ = PostMessageW(HWND(hwnd_raw as *mut _), msg_id, WPARAM(0), LPARAM(0));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colors_3_and_6_digits() {
        assert_eq!(
            parse_hex_color("#539bf5"),
            Some(("#539bf5".to_string(), 0x53, 0x9b, 0xf5))
        );
        assert_eq!(
            parse_hex_color(" #abc "),
            Some(("#aabbcc".to_string(), 0xaa, 0xbb, 0xcc))
        );
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("539bf5"), None);
    }

    #[test]
    fn evaluates_math_and_rejects_dates_or_bare_numbers() {
        assert_eq!(
            eval_math_expression("(12 + 8) * 3 / 4"),
            Some(("(12 + 8) * 3 / 4".to_string(), "15".to_string()))
        );
        assert_eq!(
            eval_math_expression("15%2 + 2^3"),
            Some(("15%2 + 2^3".to_string(), "9".to_string()))
        );
        assert_eq!(eval_math_expression("2026-12-08"), None);
        assert_eq!(eval_math_expression("12/08/2026"), None);
        assert_eq!(eval_math_expression("42"), None);
        assert_eq!(eval_math_expression("10 / 0"), None);
    }

    #[test]
    fn detects_short_english_phrases_safely() {
        assert!(is_short_english_phrase("serendipity"));
        assert!(is_short_english_phrase("How are you doing today?"));
        assert!(!is_short_english_phrase("Xin chào bạn"));
        assert!(!is_short_english_phrase("https://github.com/thanhlampro1012"));
        assert!(!is_short_english_phrase("C:\\Users\\thanh\\Downloads"));
        assert!(!is_short_english_phrase("my_snake_case_var"));
        assert!(!is_short_english_phrase("12345"));
    }

    #[test]
    fn clipboard_history_dedups_caps_and_pins() {
        let mut hist = ClipboardHistory::default();
        for i in 0..10 {
            assert!(hist.push_copied(format!("item {i}")));
        }
        assert_eq!(hist.recent.len(), 8);
        assert_eq!(hist.recent[0], "item 9");

        // Self-copy suppression
        hist.ignore_next = Some("item 5".to_string());
        assert!(!hist.push_copied("item 5".to_string()));
        assert!(hist.ignore_next.is_none());

        // Pin moves item out of recent into pinned
        assert!(hist.toggle_pin("item 9"));
        assert_eq!(hist.pinned, vec!["item 9"]);
        assert!(!hist.recent.contains(&"item 9".to_string()));
        assert_eq!(hist.all_items()[0], ("item 9".to_string(), true));
    }
}
