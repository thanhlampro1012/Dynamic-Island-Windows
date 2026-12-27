//! Trích xuất icon 64×64 ARGB thật trực tiếp từ file `.exe` của ứng dụng Windows
//! (hỗ trợ 20+ đường dẫn chuẩn + tự động dò `.exe` từ cửa sổ ứng dụng đang chạy) — 0 crate ngoài, 0 WIC.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

#[link(name = "user32")]
extern "system" {
    fn PrivateExtractIconsW(
        sz_file_name: *const u16,
        n_icon_index: i32,
        cx_icon: i32,
        cy_icon: i32,
        phicon: *mut HICON,
        piconid: *mut u32,
        n_icons: u32,
        flags: u32,
    ) -> u32;
}

/// Những app dùng logo vector thương hiệu riêng đẹp hơn (tránh lấy nhầm icon trình duyệt/IDE chung).
fn prefers_vector_brand_logo(app_id: &str) -> bool {
    matches!(
        app_id,
        "claude" | "codex" | "gemini" | "messenger" | "facebook" | "gmail" | "youtube" | "github"
    )
}

fn find_newest_sub_exe(parent: &Path, prefix: &str, exe_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(parent).ok()?;
    let mut best: Option<PathBuf> = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with(prefix) {
            let cand = entry.path().join(exe_name);
            if cand.is_file() {
                best = Some(cand);
            }
        }
    }
    best
}

fn candidate_exe_paths(app_id: &str) -> Vec<PathBuf> {
    let local = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let roaming = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let pf = std::env::var("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Program Files"));
    let pf86 = std::env::var("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Program Files (x86)"));

    let mut out = Vec::with_capacity(4);
    match app_id {
        "antigravity" => {
            out.push(local.join(r"Programs\Antigravity\Antigravity.exe"));
            out.push(pf.join(r"Antigravity\Antigravity.exe"));
        }
        "vscode" => {
            out.push(local.join(r"Programs\Microsoft VS Code\Code.exe"));
            out.push(pf.join(r"Microsoft VS Code\Code.exe"));
        }
        "cursor" => {
            out.push(local.join(r"Programs\cursor\Cursor.exe"));
            out.push(local.join(r"Programs\Cursor\Cursor.exe"));
        }
        "zalo" => {
            out.push(local.join(r"Programs\Zalo\Zalo.exe"));
            out.push(pf.join(r"Zalo\Zalo.exe"));
        }
        "chrome" => {
            out.push(pf.join(r"Google\Chrome\Application\chrome.exe"));
            out.push(pf86.join(r"Google\Chrome\Application\chrome.exe"));
            out.push(local.join(r"Google\Chrome\Application\chrome.exe"));
        }
        "edge" => {
            out.push(pf86.join(r"Microsoft\Edge\Application\msedge.exe"));
            out.push(pf.join(r"Microsoft\Edge\Application\msedge.exe"));
        }
        "firefox" => {
            out.push(pf.join(r"Mozilla Firefox\firefox.exe"));
            out.push(pf86.join(r"Mozilla Firefox\firefox.exe"));
        }
        "brave" => {
            out.push(pf.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
            out.push(local.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
        }
        "coccoc" => {
            out.push(local.join(r"CocCoc\Browser\Application\browser.exe"));
            out.push(pf.join(r"CocCoc\Browser\Application\browser.exe"));
        }
        "piewheel" => {
            out.push(local.join(r"Programs\PieWheel\PieWheel.exe"));
        }
        "mubar" => {
            out.push(local.join(r"Programs\MuBar\MuBar.exe"));
        }
        "telegram" => {
            out.push(roaming.join(r"Telegram Desktop\Telegram.exe"));
            out.push(local.join(r"Telegram Desktop\Telegram.exe"));
        }
        "discord" => {
            if let Some(p) = find_newest_sub_exe(&local.join("Discord"), "app-", "Discord.exe") {
                out.push(p);
            }
            out.push(local.join(r"Discord\Update.exe"));
        }
        "slack" => {
            if let Some(p) = find_newest_sub_exe(&local.join("slack"), "app-", "slack.exe") {
                out.push(p);
            }
        }
        "notion" => {
            out.push(local.join(r"Programs\Notion\Notion.exe"));
        }
        "obsidian" => {
            out.push(local.join(r"Programs\Obsidian\Obsidian.exe"));
            out.push(local.join(r"Obsidian\Obsidian.exe"));
        }
        "figma" => {
            out.push(local.join(r"Figma\Figma.exe"));
        }
        "spotify" => {
            out.push(roaming.join(r"Spotify\Spotify.exe"));
        }
        "steam" => {
            out.push(pf86.join(r"Steam\steam.exe"));
            out.push(pf.join(r"Steam\steam.exe"));
        }
        "onedrive" => {
            out.push(local.join(r"Microsoft\OneDrive\OneDrive.exe"));
            out.push(pf.join(r"Microsoft OneDrive\OneDrive.exe"));
        }
        "outlook" => {
            out.push(pf.join(r"Microsoft Office\root\Office16\OUTLOOK.EXE"));
            out.push(pf86.join(r"Microsoft Office\root\Office16\OUTLOOK.EXE"));
        }
        "viber" => {
            out.push(local.join(r"Viber\Viber.exe"));
        }
        _ => {}
    }
    out
}

fn premultiply_bgra_inplace(buf: &mut [u8]) {
    for px in buf.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a < 255 {
            px[0] = ((px[0] as u16 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u16 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u16 * a + 127) / 255) as u8;
        }
    }
}

/// Tìm đường dẫn `.exe` để mở/đánh thức ứng dụng (không bỏ qua app dùng logo vector như Chrome/Antigravity).
pub(crate) fn find_app_exe_for_launch(app_id: &str, target_hint: &str) -> Option<PathBuf> {
    if let Some(p) = candidate_exe_paths(app_id)
        .into_iter()
        .find(|p| p.is_file())
    {
        return Some(p);
    }
    let hint = target_hint.trim().to_ascii_lowercase();
    if !hint.is_empty() && hint != app_id {
        if let Some(p) = candidate_exe_paths(&hint).into_iter().find(|p| p.is_file()) {
            return Some(p);
        }
    }
    None
}

/// Tìm đường dẫn `.exe` tốt nhất: ưu tiên danh sách đường dẫn chuẩn, sau đó dò trực tiếp
/// từ các cửa sổ đang chạy trên hệ thống để nhận diện tự động MỌI ứng dụng desktop Windows!
fn resolve_exe_path(app_id: &str, target_hint: &str) -> Option<PathBuf> {
    if prefers_vector_brand_logo(app_id) {
        return None;
    }
    if let Some(p) = candidate_exe_paths(app_id)
        .into_iter()
        .find(|p| p.is_file())
    {
        return Some(p);
    }
    let hint = if !target_hint.trim().is_empty() {
        target_hint
    } else {
        app_id
    };
    if hint.len() >= 3 && !matches!(hint, "win" | "windows" | "system" | "security") {
        if let Some(live) = crate::system::find_running_exe_path(hint) {
            if live.is_file() {
                return Some(live);
            }
        }
    }
    None
}

/// Trích icon `size×size` dạng BGRA32 premultiplied từ file `.exe` tương ứng với `(app_id, target_hint)`.
pub fn extract_app_icon_bgra(
    app_id: &str,
    target_hint: &str,
    size: u32,
) -> Option<(u32, u32, Vec<u8>)> {
    let exe = resolve_exe_path(app_id, target_hint)?;
    let wide: Vec<u16> = OsStr::new(exe.as_os_str())
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let mut hicon = HICON::default();
        let mut icon_id = 0u32;
        let extracted = PrivateExtractIconsW(
            wide.as_ptr(),
            0,
            size as i32,
            size as i32,
            &mut hicon,
            &mut icon_id,
            1,
            0,
        );
        if extracted == 0 || hicon.is_invalid() {
            return None;
        }

        let mut ii = ICONINFO::default();
        let got_info = GetIconInfo(hicon, &mut ii).is_ok();
        let _ = DestroyIcon(hicon);
        if !got_info {
            return None;
        }

        let res = if !ii.hbmColor.is_invalid() {
            let hdc = GetDC(HWND::default());
            if hdc.is_invalid() {
                None
            } else {
                let mut bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: size as i32,
                        biHeight: -(size as i32), // top-down
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut pixels = vec![0u8; (size * size * 4) as usize];
                let rows = GetDIBits(
                    hdc,
                    ii.hbmColor,
                    0,
                    size,
                    Some(pixels.as_mut_ptr() as *mut _),
                    &mut bmi,
                    DIB_RGB_COLORS,
                );
                if rows > 0 {
                    // Dự phòng cho icon cũ không có kênh alpha: đọc từ hbmMask
                    let has_any_alpha = pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
                    if !has_any_alpha && !ii.hbmMask.is_invalid() {
                        let mut mask = vec![0u8; (size * size * 4) as usize];
                        let mut mbmi = bmi;
                        let mrows = GetDIBits(
                            hdc,
                            ii.hbmMask,
                            0,
                            size,
                            Some(mask.as_mut_ptr() as *mut _),
                            &mut mbmi,
                            DIB_RGB_COLORS,
                        );
                        if mrows > 0 {
                            for (px, mp) in pixels
                                .as_chunks_mut::<4>()
                                .0
                                .iter_mut()
                                .zip(mask.as_chunks::<4>().0.iter())
                            {
                                px[3] = if mp[0] == 0 { 255 } else { 0 };
                            }
                        } else {
                            for px in pixels.as_chunks_mut::<4>().0 {
                                px[3] = 255;
                            }
                        }
                    }
                    premultiply_bgra_inplace(&mut pixels);
                    let _ = ReleaseDC(HWND::default(), hdc);
                    Some((size, size, pixels))
                } else {
                    let _ = ReleaseDC(HWND::default(), hdc);
                    None
                }
            }
        } else {
            None
        };

        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(ii.hbmColor);
        }
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(ii.hbmMask);
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiply_scales_rgb_and_clears_transparent_pixels() {
        let mut px = [200u8, 100, 50, 128, 255, 255, 255, 0, 10, 20, 30, 255];
        premultiply_bgra_inplace(&mut px);
        assert_eq!(&px[0..4], &[100, 50, 25, 128]);
        assert_eq!(&px[4..8], &[0, 0, 0, 0]);
        assert_eq!(&px[8..12], &[10, 20, 30, 255]);
    }

    #[test]
    fn vector_brand_apps_skip_exe_fallback_and_unknown_returns_none() {
        assert!(prefers_vector_brand_logo("claude"));
        assert!(prefers_vector_brand_logo("codex"));
        assert!(prefers_vector_brand_logo("messenger"));
        assert!(extract_app_icon_bgra("nonexistent_app_xyz", "nonexistent_app_xyz", 64).is_none());
    }
}
