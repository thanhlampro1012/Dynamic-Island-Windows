//! Icon gốc của từng app, lấy qua Shell của Windows như Start Menu và Taskbar.
//! Thứ tự: mã app của thông báo → file `.exe` quen thuộc → tên trong Start Menu → cửa sổ đang chạy.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED,
};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, IShellItemImageFactory,
    SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF,
    SIIGBF_ICONONLY, SIIGBF_THUMBNAILONLY,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const ICON_SIZE: i32 = 64;
/// App chưa có icon được dò lại sau khoảng này, phòng khi vừa cài hoặc cập nhật.
const RETRY_MISSING: Duration = Duration::from_secs(600);
const SETTINGS_APP: &str =
    "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

/// Ảnh BGRA32 premultiplied.
pub struct AppIcon {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    /// Vùng `[x, y, w, h]` của icon dạng ô kín (vuông, bo góc hoặc tròn): phủ kín đĩa thay vì
    /// đặt lọt bên trong. `None` với hình rời như bánh răng hay chữ M của Gmail.
    pub tile: Option<[f32; 4]>,
    /// Hình tối trên nền trong suốt, cần đĩa sáng để nhìn rõ.
    pub dark_glyph: bool,
}

#[derive(Clone, Default, PartialEq)]
struct Source {
    aumid: String,
    name: String,
}

#[derive(Default)]
struct Cache {
    sources: HashMap<String, Source>,
    icons: HashMap<String, (Instant, Option<Arc<AppIcon>>)>,
    loading: HashSet<String>,
    /// Tên và mã của các app trong Start Menu. Quét mất vài trăm ms nên giữ lại dùng chung.
    start_menu: Option<(Instant, Arc<StartMenu>)>,
}

type StartMenu = Vec<(String, String)>;

/// Cửa sổ và thông điệp để báo vẽ lại khi icon nạp xong.
static REPAINT: OnceLock<(isize, u32)> = OnceLock::new();

pub fn notify_when_loaded(hwnd: HWND, msg: u32) {
    let _ = REPAINT.set((hwnd.0 as isize, msg));
}

fn cache() -> MutexGuard<'static, Option<Cache>> {
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ghi nhớ app nào gửi tin để tìm đúng icon của nó. `aumid` là mã app trong Windows, có thể rỗng.
pub fn remember_source(app_id: &str, aumid: &str, name: &str) {
    let mut guard = cache();
    let c = guard.get_or_insert_with(Cache::default);
    let source = Source {
        aumid: aumid.to_string(),
        name: name.to_string(),
    };
    if c.sources.get(app_id) == Some(&source) {
        return;
    }
    if c.sources.len() >= 64 {
        c.sources.clear();
    }
    c.sources.insert(app_id.to_string(), source);
    // Chỉ dò lại khi trước đó chưa có icon.
    if matches!(c.icons.get(app_id), Some((_, None))) {
        c.icons.remove(app_id);
    }
}

/// Icon đã nạp sẵn. Chưa có thì nạp ở luồng nền rồi báo vẽ lại, để popup không khựng.
pub fn ready_icon(app_id: &str, target_hint: &str) -> Option<Arc<AppIcon>> {
    {
        let mut guard = cache();
        let c = guard.get_or_insert_with(Cache::default);
        match c.icons.get(app_id) {
            Some((_, Some(icon))) => return Some(icon.clone()),
            Some((at, None)) if at.elapsed() < RETRY_MISSING => return None,
            _ => {}
        }
        if !c.loading.insert(app_id.to_string()) {
            return None;
        }
    }
    let (id, hint) = (app_id.to_string(), target_hint.to_string());
    let spawned = std::thread::Builder::new()
        .name("dynamicrust-icon".into())
        .spawn(move || unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let found = app_icon(&id, &hint).is_some();
            if com_ok {
                CoUninitialize();
            }
            if let Some(c) = cache().as_mut() {
                c.loading.remove(&id);
            }
            if let (true, Some((hwnd, msg))) = (found, REPAINT.get()) {
                let _ = PostMessageW(HWND(*hwnd as *mut _), *msg, WPARAM(0), LPARAM(0));
            }
        });
    if spawned.is_err() {
        if let Some(c) = cache().as_mut() {
            c.loading.remove(app_id);
        }
    }
    None
}

/// Icon gốc của app, `None` khi Windows không có. Cần COM đã khởi tạo trên luồng gọi.
pub fn app_icon(app_id: &str, target_hint: &str) -> Option<Arc<AppIcon>> {
    let source = {
        let mut guard = cache();
        let c = guard.get_or_insert_with(Cache::default);
        match c.icons.get(app_id) {
            Some((_, Some(icon))) => return Some(icon.clone()),
            Some((at, None)) if at.elapsed() < RETRY_MISSING => return None,
            _ => c.sources.get(app_id).cloned().unwrap_or_default(),
        }
    };
    let icon = load_icon(app_id, target_hint, &source).map(Arc::new);
    let mut guard = cache();
    let c = guard.get_or_insert_with(Cache::default);
    if c.icons.len() >= 48 {
        c.icons.clear();
    }
    c.icons
        .insert(app_id.to_string(), (Instant::now(), icon.clone()));
    icon
}

/// Dịch vụ thường chạy trong trình duyệt hoặc terminal: `target_hint` trỏ tới app chủ,
/// nên không lấy icon của app chủ mà dùng logo vẽ sẵn khi Windows không có icon riêng.
fn hosted_service(app_id: &str) -> bool {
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

/// Tên trong Start Menu khi khác với tên hiện trên popup.
fn start_menu_aliases(app_id: &str) -> &'static [&'static str] {
    match app_id {
        "claude" => &["Claude"],
        "codex" => &["Codex", "ChatGPT"],
        "vscode" => &["Visual Studio Code"],
        "chrome" => &["Google Chrome"],
        "edge" => &["Microsoft Edge"],
        "teams" => &["Microsoft Teams"],
        "outlook" => &["Outlook", "Outlook (classic)"],
        _ => &[],
    }
}

fn load_icon(app_id: &str, target_hint: &str, source: &Source) -> Option<AppIcon> {
    let aumid = source.aumid.as_str();
    if !aumid.is_empty() {
        if let Some(icon) = icon_for_aumid(aumid) {
            return Some(icon);
        }
    }
    if let Some(exe) = candidate_exe_paths(app_id)
        .into_iter()
        .find(|p| p.is_file())
    {
        if let Some(icon) = file_icon(&exe) {
            return Some(icon);
        }
    }
    if let Some(icon) = start_menu_icon(&source.name, start_menu_aliases(app_id)) {
        return Some(icon);
    }
    let hint = if target_hint.trim().is_empty() {
        app_id
    } else {
        target_hint
    };
    if !hosted_service(app_id)
        && hint.len() >= 3
        && !matches!(hint, "win" | "windows" | "system" | "security")
    {
        if let Some(icon) = crate::system::find_running_exe_path(hint).and_then(|p| file_icon(&p)) {
            return Some(icon);
        }
    }
    // Thông báo của chính Windows mà không kèm icon riêng.
    if aumid.starts_with("Windows.") {
        return icon_for_aumid(SETTINGS_APP);
    }
    None
}

fn icon_for_aumid(aumid: &str) -> Option<AppIcon> {
    shell_icon(&format!("shell:AppsFolder\\{aumid}"), SIIGBF_ICONONLY)
        .or_else(|| registered_icon_path(aumid).and_then(|p| file_icon(&p)))
        // Một số app dùng luôn đường dẫn `.exe` làm mã.
        .or_else(|| file_icon(&local_path(aumid)?))
}

/// Chỉ nhận đường dẫn trên ổ đĩa của máy, không chạm tới địa chỉ mạng.
fn local_path(raw: &str) -> Option<PathBuf> {
    let clean = raw.trim().replace('/', "\\");
    let b = clean.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\").then(|| clean.into())
}

/// Icon mà app đăng ký kèm mã thông báo (`IconUri`).
fn registered_icon_path(aumid: &str) -> Option<PathBuf> {
    let key = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{aumid}"));
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|root| {
            let mut buf = [0u16; 520];
            let mut size = std::mem::size_of_val(&buf) as u32;
            unsafe {
                RegGetValueW(
                    root,
                    &key,
                    w!("IconUri"),
                    RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                    None,
                    Some(buf.as_mut_ptr() as *mut c_void),
                    Some(&mut size),
                )
                .ok()
                .ok()?;
            }
            let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            local_path(&String::from_utf16_lossy(&buf[..len]))
        })
}

fn file_icon(path: &Path) -> Option<AppIcon> {
    if !path.is_file() {
        return None;
    }
    let is_image = path.extension().is_some_and(|e| {
        ["png", "jpg", "jpeg", "bmp"]
            .iter()
            .any(|x| e.eq_ignore_ascii_case(x))
    });
    let flags = if is_image {
        SIIGBF_THUMBNAILONLY
    } else {
        SIIGBF_ICONONLY
    };
    shell_icon(&path.to_string_lossy(), flags)
}

fn shell_icon(parsing_name: &str, flags: SIIGBF) -> Option<AppIcon> {
    unsafe {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(parsing_name), None).ok()?;
        item_icon(&item, flags)
    }
}

/// Tìm app theo đúng tên trong Start Menu, gồm cả app web đã cài như Gmail.
fn start_menu_icon(name: &str, aliases: &[&str]) -> Option<AppIcon> {
    let wanted: Vec<String> = aliases
        .iter()
        .copied()
        .chain([name])
        .map(|n| n.trim().to_lowercase())
        .filter(|n| n.chars().count() >= 2)
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let menu = start_menu();
    let id = wanted
        .iter()
        .find_map(|w| menu.iter().find(|(shown, _)| shown == w))
        .map(|(_, id)| id)?;
    shell_icon(&format!("shell:AppsFolder\\{id}"), SIIGBF_ICONONLY)
}

fn start_menu() -> Arc<StartMenu> {
    if let Some((at, menu)) = cache().as_ref().and_then(|c| c.start_menu.as_ref()) {
        if at.elapsed() < RETRY_MISSING {
            return menu.clone();
        }
    }
    let menu = Arc::new(unsafe { read_start_menu() }.unwrap_or_default());
    cache().get_or_insert_with(Cache::default).start_menu = Some((Instant::now(), menu.clone()));
    menu
}

unsafe fn read_start_menu() -> Option<StartMenu> {
    let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None).ok()?;
    let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).ok()?;
    let text = |item: &IShellItem, kind| {
        let raw = item.GetDisplayName(kind).ok()?;
        let value = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const c_void));
        value
    };
    let mut out = Vec::new();
    loop {
        let mut next = [None];
        let mut fetched = 0u32;
        if items.Next(&mut next, Some(&mut fetched)).is_err() || fetched == 0 {
            return Some(out);
        }
        let Some(item) = next[0].take() else {
            return Some(out);
        };
        if let (Some(name), Some(id)) = (
            text(&item, SIGDN_NORMALDISPLAY),
            text(&item, SIGDN_PARENTRELATIVEPARSING),
        ) {
            out.push((name.to_lowercase(), id));
        }
    }
}

unsafe fn item_icon(item: &IShellItemImageFactory, flags: SIIGBF) -> Option<AppIcon> {
    let size = SIZE {
        cx: ICON_SIZE,
        cy: ICON_SIZE,
    };
    let bmp = item.GetImage(size, flags).ok()?;
    let icon = read_bitmap(bmp);
    let _ = DeleteObject(bmp);
    icon
}

unsafe fn read_bitmap(bmp: HBITMAP) -> Option<AppIcon> {
    let mut info = BITMAP::default();
    let bytes = std::mem::size_of::<BITMAP>() as i32;
    if GetObjectW(bmp, bytes, Some(&mut info as *mut BITMAP as *mut c_void)) == 0 {
        return None;
    }
    let (w, h) = (info.bmWidth, info.bmHeight.abs());
    if !(1..=512).contains(&w) || !(1..=512).contains(&h) {
        return None;
    }
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let hdc = GetDC(HWND::default());
    let rows = GetDIBits(
        hdc,
        bmp,
        0,
        h as u32,
        Some(pixels.as_mut_ptr() as *mut c_void),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    ReleaseDC(HWND::default(), hdc);
    if rows == 0 || !normalize_alpha(&mut pixels) {
        return None;
    }
    let (tile, dark_glyph) = describe(&pixels, w as usize, h as usize);
    Some(AppIcon {
        width: w as u32,
        height: h as u32,
        pixels,
        tile,
        dark_glyph,
    })
}

/// `(vùng ô kín, hình tối trên nền trong)`. Xét điểm ảnh premultiplied.
fn describe(pixels: &[u8], w: usize, h: usize) -> (Option<[f32; 4]>, bool) {
    let px = pixels.as_chunks::<4>().0;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    let (mut solid, mut light) = (0u64, 0u64);
    for (i, p) in px.iter().enumerate().filter(|(_, p)| p[3] > 200) {
        let (x, y) = (i % w, i / w);
        (x0, y0) = (x0.min(x), y0.min(y));
        (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
        solid += 1;
        light += (p[0] as u64 * 7 + p[1] as u64 * 72 + p[2] as u64 * 21) / 100;
    }
    if solid == 0 {
        return (None, false);
    }
    let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
    // Ô kín khi hình tròn nội tiếp gần như đặc và khung gần vuông.
    let (mut inside, mut filled) = (0u32, 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = (x as f32 + 0.5 - x0 as f32) / bw * 2.0 - 1.0;
            let dy = (y as f32 + 0.5 - y0 as f32) / bh * 2.0 - 1.0;
            if dx * dx + dy * dy <= 0.94 {
                inside += 1;
                filled += (px[y * w + x][3] > 200) as u32;
            }
        }
    }
    let is_tile = (0.93..=1.07).contains(&(bw / bh)) && filled as f32 >= inside as f32 * 0.985;
    let tile = is_tile.then_some([x0 as f32, y0 as f32, bw, bh]);
    (tile, tile.is_none() && light / solid < 48)
}

/// Đưa mọi kiểu alpha về premultiplied. `false` khi ảnh trống.
fn normalize_alpha(pixels: &mut [u8]) -> bool {
    let px = pixels.as_chunks_mut::<4>().0;
    if px.iter().all(|p| p[3] == 0) {
        // Bitmap không có kênh alpha.
        px.iter_mut().for_each(|p| p[3] = 255);
        return px.iter().any(|p| p[..3] != [0, 0, 0]);
    }
    if px.iter().any(|p| p[..3].iter().any(|c| *c > p[3])) {
        premultiply_bgra_inplace(pixels);
    }
    true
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
    fn alpha_is_normalised_once() {
        let mut straight = [200u8, 100, 50, 128];
        assert!(normalize_alpha(&mut straight));
        assert_eq!(straight, [100, 50, 25, 128]);
        assert!(normalize_alpha(&mut straight));
        assert_eq!(straight, [100, 50, 25, 128]);
        assert!(!normalize_alpha(&mut [0u8; 8]));
    }

    #[test]
    fn square_tiles_and_dark_glyphs_are_recognised() {
        let tile = [30u8, 30, 30, 255].repeat(16);
        assert_eq!(describe(&tile, 4, 4), (Some([0.0, 0.0, 4.0, 4.0]), false));
        // Dấu chéo hai điểm: không phải ô kín.
        let mut glyph = [0u8; 64];
        for (color, dark) in [([10, 10, 10, 255], true), ([255; 4], false)] {
            glyph[0..4].copy_from_slice(&color);
            glyph[60..64].copy_from_slice(&color);
            assert_eq!(describe(&glyph, 4, 4), (None, dark));
        }
    }

    #[test]
    fn only_local_drive_paths_are_opened() {
        assert_eq!(
            local_path("C:/Apps/a.exe"),
            Some(PathBuf::from("C:\\Apps\\a.exe"))
        );
        for bad in [
            "\\\\server\\x.png",
            "https://a/b.png",
            "ms-resource://a",
            "Chrome",
            "",
        ] {
            assert_eq!(local_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn unknown_app_has_no_icon_and_windows_app_has_one() {
        unsafe {
            let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        assert!(app_icon("nonexistent_app_xyz", "nonexistent_app_xyz").is_none());
        let explorer = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("explorer.exe");
        let icon = file_icon(&explorer).expect("explorer icon");
        assert_eq!(icon.pixels.len(), (icon.width * icon.height * 4) as usize);
    }

    /// Xem icon thật trên máy này: `ICON_DUMP=<thư mục> cargo test dump_icons -- --ignored`.
    #[test]
    #[ignore]
    fn dump_icons() {
        let dir = PathBuf::from(std::env::var("ICON_DUMP").expect("ICON_DUMP"));
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let list = std::fs::read_to_string(dir.join("apps.txt")).unwrap();
        for (i, line) in list.lines().enumerate() {
            let f: Vec<&str> = line.split('|').collect();
            remember_source(f[0], f[1], f[2]);
            let t = Instant::now();
            let icon = app_icon(f[0], f[3]);
            let size = icon.as_ref().map(|a| (a.width, a.height));
            println!("{:3} ms {size:?} {line}", t.elapsed().as_millis());
            if let Some(a) = icon {
                let name = format!("{i:02}_{}_{}x{}.bgra", f[0], a.width, a.height);
                std::fs::write(dir.join(name), &a.pixels).unwrap();
            }
        }
    }
}
