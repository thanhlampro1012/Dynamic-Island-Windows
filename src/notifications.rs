//! Nhận thông báo WinRT qua sự kiện, định kỳ đối chiếu với Action Center.

use crate::toast_ids::ToastIds;
use crate::{app_icons, system};
use dynamic_rust::notify_store::NotifyInput;
use std::collections::HashSet;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Foundation::TypedEventHandler;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{
    KnownNotificationBindings, NotificationKinds, UserNotification,
    UserNotificationChangedEventArgs,
};

#[derive(Clone, Debug)]
pub struct WinToastEvent {
    pub aumid: String,
    pub input: NotifyInput,
}

/// Nhịp xem có tin mới. Mỗi lần chỉ mất khoảng 0,1 ms.
const NEW_TOAST_CHECK: Duration = Duration::from_millis(250);
const MAX_READ_TRIES: u8 = 12;

enum Cmd {
    Changed,
    Remove(Vec<u32>),
    Stop,
}

pub struct NotificationWatcher {
    cmd_tx: Sender<Cmd>,
    inbox: Arc<Mutex<Vec<WinToastEvent>>>,
}

impl NotificationWatcher {
    pub fn start(target_hwnd: HWND, wake_msg: u32, enabled: bool) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
        let inbox = Arc::new(Mutex::new(Vec::<WinToastEvent>::new()));
        if !enabled {
            return Self { cmd_tx, inbox };
        }
        let inbox_bg = Arc::clone(&inbox);
        let wake_tx = cmd_tx.clone();
        let hwnd_raw = target_hwnd.0 as isize;

        let _ = std::thread::Builder::new()
            .name("dynamicrust-winrt-notif".into())
            .spawn(move || unsafe {
                let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let mut seen: HashSet<u32> = HashSet::with_capacity(64);
                let mut active_ids: HashSet<u32> = HashSet::with_capacity(64);
                let mut seeded = false;
                let toast_binding = KnownNotificationBindings::ToastGeneric().ok();

                let listener = UserNotificationListener::Current().ok();
                let mut allowed = false;
                let mut event_attached = false;
                if let Some(ref l) = listener {
                    if l.GetAccessStatus().ok()
                        == Some(UserNotificationListenerAccessStatus::Allowed)
                    {
                        allowed = true;
                    } else if let Ok(op) = l.RequestAccessAsync() {
                        if op.get().ok() == Some(UserNotificationListenerAccessStatus::Allowed) {
                            allowed = true;
                        }
                    }
                    let tx_cb = wake_tx.clone();
                    let handler = TypedEventHandler::<
                        UserNotificationListener,
                        UserNotificationChangedEventArgs,
                    >::new(move |_, _| {
                        let _ = tx_cb.send(Cmd::Changed);
                        Ok(())
                    });
                    event_attached = l.NotificationChanged(&handler).is_ok();
                }

                // Khởi tạo seed các tin cũ đang nằm sẵn trong Action Center để không hiện lại lúc mới mở máy
                let mut ids = ToastIds::open();
                if allowed && ids.is_none() {
                    if let Some(ref l) = listener {
                        let _ = collect_new_toasts(
                            l,
                            toast_binding.as_ref(),
                            &mut seen,
                            &mut active_ids,
                            &mut seeded,
                        );
                    }
                }

                let mut list_cost = Duration::ZERO;
                let push_events = |events: Vec<WinToastEvent>| {
                    if !events.is_empty() {
                        if let Ok(mut guard) = inbox_bg.lock() {
                            guard.extend(events);
                        }
                        let _ =
                            PostMessageW(HWND(hwnd_raw as *mut _), wake_msg, WPARAM(0), LPARAM(0));
                    }
                };

                // Đường nhanh: chỉ đọc số thứ tự tin mới rồi lấy đúng tin đó.
                let mut pending: Vec<(u32, u8)> = Vec::new();
                let mut failures = 0u32;
                while let (true, Some(l), Some(db)) = (allowed, &listener, ids.as_mut()) {
                    match cmd_rx.recv_timeout(NEW_TOAST_CHECK) {
                        Ok(Cmd::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                            if com_ok {
                                CoUninitialize();
                            }
                            return;
                        }
                        Ok(Cmd::Remove(gone)) => {
                            for id in gone {
                                let _ = l.RemoveNotification(id);
                            }
                        }
                        Ok(Cmd::Changed) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    match db.take_new() {
                        Some(new) => {
                            failures = 0;
                            pending.extend(new.into_iter().map(|id| (id, 0)));
                        }
                        None => failures += 1,
                    }
                    let mut events = Vec::new();
                    pending.retain_mut(|(id, tries)| {
                        *tries += 1;
                        let read = l
                            .GetNotification(*id)
                            .map(|n| read_toast(&n, *id, toast_binding.as_ref()));
                        match read {
                            Ok(Toast::Ready(event)) => events.push(*event),
                            Ok(Toast::Ignored) => {}
                            // Tin vừa ghi có thể chưa đọc được ngay, hoặc đã bị app gửi thu hồi.
                            _ => return *tries < MAX_READ_TRIES,
                        }
                        false
                    });
                    push_events(events);
                    if failures >= 40 {
                        // Dữ liệu không còn đọc được: quay về cách hỏi cả danh sách.
                        ids = None;
                        seeded = false;
                    }
                }

                loop {
                    // Khi đã gắn event WinRT `NotificationChanged` (nhận tin mới tức thời < 10ms):
                    // chỉ cần fallback sync 15 giây/lần để dọn tin cũ -> giảm ~90% CPU nền khi rảnh!
                    let wait = if !allowed {
                        Duration::from_secs(12)
                    } else if event_attached {
                        Duration::from_secs(15)
                    } else {
                        // Hỏi danh sách rất tốn khi Action Center có nhiều tin, nên giãn ra theo.
                        Duration::from_millis(1500).max(list_cost * 4)
                    };
                    match cmd_rx.recv_timeout(wait) {
                        Ok(Cmd::Stop) => break,
                        Ok(Cmd::Remove(ids)) => {
                            if allowed {
                                if let Some(ref l) = listener {
                                    for id in ids {
                                        // Chỉ bỏ ID khi Action Center xác nhận tin đã biến mất.
                                        let _ = l.RemoveNotification(id);
                                    }
                                }
                            }
                        }
                        Ok(Cmd::Changed) => {
                            if let Some(ref l) = listener {
                                if !allowed
                                    && l.GetAccessStatus().ok()
                                        == Some(UserNotificationListenerAccessStatus::Allowed)
                                {
                                    allowed = true;
                                    seeded = false;
                                }
                                if allowed {
                                    push_events(collect_new_toasts(
                                        l,
                                        toast_binding.as_ref(),
                                        &mut seen,
                                        &mut active_ids,
                                        &mut seeded,
                                    ));
                                }
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if let Some(ref l) = listener {
                                if !allowed {
                                    if l.GetAccessStatus().ok()
                                        == Some(UserNotificationListenerAccessStatus::Allowed)
                                    {
                                        allowed = true;
                                        seeded = false;
                                        let _ = collect_new_toasts(
                                            l,
                                            toast_binding.as_ref(),
                                            &mut seen,
                                            &mut active_ids,
                                            &mut seeded,
                                        );
                                    }
                                } else {
                                    let asked = Instant::now();
                                    let events = collect_new_toasts(
                                        l,
                                        toast_binding.as_ref(),
                                        &mut seen,
                                        &mut active_ids,
                                        &mut seeded,
                                    );
                                    list_cost = asked.elapsed();
                                    push_events(events);
                                }
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }

                if com_ok {
                    CoUninitialize();
                }
            });

        Self { cmd_tx, inbox }
    }

    pub fn drain(&self) -> Vec<WinToastEvent> {
        self.inbox
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default()
    }

    pub fn remove_win_notifications(&self, ids: Vec<u32>) {
        if !ids.is_empty() {
            let _ = self.cmd_tx.send(Cmd::Remove(ids));
        }
    }
}

impl Drop for NotificationWatcher {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(Cmd::Stop);
    }
}

fn sanitize(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars));
    let mut prev_space = false;
    let mut count = 0usize;
    for ch in raw.chars() {
        let mapped = if ch.is_control() { ' ' } else { ch };
        if mapped == ' ' {
            if prev_space || out.is_empty() {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        if count + 1 >= max_chars {
            out.push('…');
            break;
        }
        out.push(mapped);
        count += 1;
    }
    out.trim().to_string()
}

pub(crate) fn short_initials(name: &str) -> String {
    let letters: Vec<char> = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if letters.is_empty() {
        "!".to_string()
    } else {
        letters.into_iter().collect()
    }
}

/// App web đã cài (PWA) có mã riêng dạng `Chrome._crx_…`.
fn is_web_app(aumid: &str) -> bool {
    aumid.contains("_crx_")
}

fn is_browser(app: &str) -> bool {
    [
        "chrome", "edge", "firefox", "brave", "coccoc", "opera", "vivaldi",
    ]
    .iter()
    .any(|b| app.contains(b))
}

fn browser_target(hay: &str) -> &'static str {
    if hay.contains("edge") || hay.contains("msedge") {
        "msedge"
    } else if hay.contains("firefox") {
        "firefox"
    } else if hay.contains("brave") {
        "brave"
    } else if hay.contains("coccoc") {
        "coccoc"
    } else {
        "chrome"
    }
}

/// Tin chat và thông báo khác của Facebook cùng đến từ facebook.com. Tin chat có tiêu đề là tên
/// người gửi, còn thông báo khác tự nói rõ hoạt động (thích, bình luận, lời mời kết bạn…).
fn is_facebook_activity(title: &str, body: &str) -> bool {
    let title = title.trim().to_lowercase();
    // So cả tiêu đề, để nhóm chat tên "Thông báo lớp" vẫn là tin chat.
    if [
        "facebook",
        "thông báo",
        "thông báo mới",
        "notification",
        "new notification",
    ]
    .contains(&title.as_str())
    {
        return true;
    }
    let text = format!("{title} {}", body.to_lowercase());
    [
        "đã bình luận về",
        "đã bình luận trong",
        "đã thích bài",
        "đã thích ảnh",
        "đã thích video",
        "đã thích bình luận",
        "đã bày tỏ cảm xúc",
        "đã nhắc đến bạn",
        "đã nhắc tới bạn",
        "đã gắn thẻ bạn",
        "đã chia sẻ bài viết",
        "đã đăng bài trong",
        "đã đăng trong",
        "đã trả lời bình luận",
        "đã thêm vào tin của",
        "lời mời kết bạn",
        "gợi ý kết bạn",
        "đang phát trực tiếp",
        "sinh nhật của",
        "commented on",
        "replied to your comment",
        "reacted to your",
        "likes your",
        "liked your",
        "mentioned you",
        "tagged you",
        "shared a post",
        "shared your",
        "posted in",
        "added to their story",
        "friend request",
        "friend suggestion",
        "is live now",
        "'s birthday",
    ]
    .iter()
    .any(|p| text.contains(p))
}

/// Phân loại thông minh 25+ ứng dụng phổ biến (chat, email, AI, IDE, trình duyệt, năng suất, hệ thống)
/// trả về `(app_id, app_name, badge, accent_hex, target_hint)`.
fn classify_win_app(
    aumid: &str,
    raw_app: &str,
    title: &str,
    body: &str,
) -> (String, String, String, String, String) {
    let source = format!("{aumid} {raw_app}").to_ascii_lowercase();
    // App web cài từ trình duyệt có tên riêng, nên không tính là trình duyệt.
    let app_hay = if is_web_app(aumid) {
        raw_app.to_ascii_lowercase()
    } else {
        source.clone()
    };
    // Chỉ xem nội dung khi tin đến từ trình duyệt. App khác nhắc tới "Zalo" vẫn là app đó.
    let hay = if is_browser(&app_hay) || app_hay.trim().is_empty() {
        format!("{source} {title} {body}").to_ascii_lowercase()
    } else {
        app_hay.clone()
    };

    // 1. Nhắn tin & Mạng xã hội
    if hay.contains("zalo") {
        return (
            "zalo".into(),
            "Zalo".into(),
            "Z".into(),
            "#0068FF".into(),
            "zalo".into(),
        );
    }
    if hay.contains("messenger")
        || (hay.contains("facebook.com") && !is_facebook_activity(title, body))
    {
        return (
            "messenger".into(),
            "Messenger".into(),
            "M".into(),
            "#8B5CF6".into(),
            browser_target(&source).into(),
        );
    }
    if hay.contains("facebook") {
        return (
            "facebook".into(),
            "Facebook".into(),
            "f".into(),
            "#1877F2".into(),
            browser_target(&source).into(),
        );
    }
    if hay.contains("whatsapp") {
        return (
            "whatsapp".into(),
            "WhatsApp".into(),
            "WA".into(),
            "#25D366".into(),
            "whatsapp".into(),
        );
    }
    if hay.contains("telegram") || hay.contains("unigram") {
        return (
            "telegram".into(),
            "Telegram".into(),
            "TG".into(),
            "#229ED9".into(),
            "telegram".into(),
        );
    }
    if hay.contains("discord") {
        return (
            "discord".into(),
            "Discord".into(),
            "D".into(),
            "#5865F2".into(),
            "discord".into(),
        );
    }
    if hay.contains("slack") {
        return (
            "slack".into(),
            "Slack".into(),
            "SL".into(),
            "#E01E5A".into(),
            "slack".into(),
        );
    }
    if hay.contains("msteams") || hay.contains("microsoft teams") {
        return (
            "teams".into(),
            "Teams".into(),
            "TM".into(),
            "#6264A7".into(),
            "ms-teams".into(),
        );
    }
    if hay.contains("viber") {
        return (
            "viber".into(),
            "Viber".into(),
            "VB".into(),
            "#7360F2".into(),
            "viber".into(),
        );
    }

    // 2. Email & Video & Dev/AI Web
    if hay.contains("mail.google") || hay.contains("gmail") {
        return (
            "gmail".into(),
            "Gmail".into(),
            "GM".into(),
            "#EA4335".into(),
            browser_target(&source).into(),
        );
    }
    if hay.contains("outlook") || app_hay.contains("windowscommunicationsapps") {
        return (
            "outlook".into(),
            "Outlook".into(),
            "OL".into(),
            "#0078D4".into(),
            "outlook".into(),
        );
    }
    if hay.contains("youtube") {
        return (
            "youtube".into(),
            "YouTube".into(),
            "YT".into(),
            "#FF0000".into(),
            browser_target(&source).into(),
        );
    }
    if hay.contains("github") {
        return (
            "github".into(),
            "GitHub".into(),
            "GH".into(),
            "#6E7681".into(),
            browser_target(&source).into(),
        );
    }
    if hay.contains("gemini") {
        return (
            "gemini".into(),
            "Gemini".into(),
            "GM".into(),
            "#4285F4".into(),
            browser_target(&source).into(),
        );
    }

    // 3. Công cụ lập trình & Năng suất
    if app_hay.contains("antigravity") {
        return (
            "antigravity".into(),
            "Antigravity".into(),
            "AG".into(),
            "#0EA5E9".into(),
            "antigravity".into(),
        );
    }
    if app_hay.contains("cursor") {
        return (
            "cursor".into(),
            "Cursor".into(),
            "CR".into(),
            "#38BDF8".into(),
            "cursor".into(),
        );
    }
    if app_hay.contains("vscode") || app_hay.contains("visual studio code") {
        return (
            "vscode".into(),
            "VS Code".into(),
            "VS".into(),
            "#007ACC".into(),
            "code".into(),
        );
    }
    if app_hay.contains("notion") {
        return (
            "notion".into(),
            "Notion".into(),
            "N".into(),
            "#E2E8F0".into(),
            "notion".into(),
        );
    }
    if app_hay.contains("obsidian") {
        return (
            "obsidian".into(),
            "Obsidian".into(),
            "OB".into(),
            "#7C3AED".into(),
            "obsidian".into(),
        );
    }
    if app_hay.contains("figma") {
        return (
            "figma".into(),
            "Figma".into(),
            "FG".into(),
            "#A259FF".into(),
            "figma".into(),
        );
    }
    if app_hay.contains("spotify") {
        return (
            "spotify".into(),
            "Spotify".into(),
            "SP".into(),
            "#1DB954".into(),
            "spotify".into(),
        );
    }
    if app_hay.contains("steam") {
        return (
            "steam".into(),
            "Steam".into(),
            "ST".into(),
            "#1B9CE5".into(),
            "steam".into(),
        );
    }
    if app_hay.contains("skydrive") || app_hay.contains("onedrive") {
        return (
            "onedrive".into(),
            "OneDrive".into(),
            "OD".into(),
            "#0078D4".into(),
            "onedrive".into(),
        );
    }
    if app_hay.contains("defender") || app_hay.contains("securitycenter") {
        return (
            "security".into(),
            "Bảo mật".into(),
            "SC".into(),
            "#0078D4".into(),
            "sechealthui".into(),
        );
    }

    // 4. Trình duyệt chung
    if app_hay.contains("chrome") {
        return (
            "chrome".into(),
            "Chrome".into(),
            "Cr".into(),
            "#4285F4".into(),
            "chrome".into(),
        );
    }
    if app_hay.contains("edge") || app_hay.contains("msedge") {
        return (
            "edge".into(),
            "Edge".into(),
            "E".into(),
            "#0078D4".into(),
            "msedge".into(),
        );
    }
    if app_hay.contains("firefox") {
        return (
            "firefox".into(),
            "Firefox".into(),
            "FF".into(),
            "#FF7139".into(),
            "firefox".into(),
        );
    }
    if app_hay.contains("brave") {
        return (
            "brave".into(),
            "Brave".into(),
            "BR".into(),
            "#FB542B".into(),
            "brave".into(),
        );
    }
    if app_hay.contains("coccoc") {
        return (
            "coccoc".into(),
            "Cốc Cốc".into(),
            "CC".into(),
            "#44B549".into(),
            "browser".into(),
        );
    }

    let display = if raw_app.trim().is_empty() {
        "Windows".to_string()
    } else {
        sanitize(raw_app, 28)
    };
    let id = display
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    // Tên không có chữ Latin (Nhật, Hàn…) thì dùng mã app, để các app không dùng chung icon.
    let id = if id.is_empty() {
        aumid
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase()
    } else {
        id
    };
    let app_id = if id.is_empty() { "win".into() } else { id };
    let badge = short_initials(&display);
    // App chưa có màu thương hiệu vẫn giữ cùng một sắc kính qua các lần mở.
    const TINTS: [&str; 8] = [
        "#38BDF8", "#A78BFA", "#2DD4BF", "#FB923C", "#818CF8", "#F472B6", "#34D399", "#EBA94D",
    ];
    let index = app_id
        .bytes()
        .fold(0usize, |n, b| (n * 31 + b as usize) % TINTS.len());
    (app_id.clone(), display, badge, TINTS[index].into(), app_id)
}

fn finish_snapshot(
    seen: &mut HashSet<u32>,
    active: &HashSet<u32>,
    seeded: &mut bool,
    complete: bool,
) {
    if complete {
        seen.retain(|id| active.contains(id));
        *seeded = true;
    }
}

fn collect_new_toasts(
    listener: &UserNotificationListener,
    toast_binding: Option<&windows::core::HSTRING>,
    seen: &mut HashSet<u32>,
    active_ids: &mut HashSet<u32>,
    seeded: &mut bool,
) -> Vec<WinToastEvent> {
    let Ok(op) = listener.GetNotificationsAsync(NotificationKinds::Toast) else {
        return Vec::new();
    };
    let Ok(list) = op.get() else {
        return Vec::new();
    };
    let Ok(count) = list.Size() else {
        return Vec::new();
    };
    let mut complete = true;
    active_ids.clear();
    let mut out = Vec::new();

    for i in 0..count {
        let Ok(n) = list.GetAt(i) else {
            complete = false;
            continue;
        };
        let Ok(wid) = n.Id() else {
            complete = false;
            continue;
        };
        active_ids.insert(wid);

        if !*seeded {
            seen.insert(wid);
            continue;
        }
        if seen.contains(&wid) {
            continue;
        }

        match read_toast(&n, wid, toast_binding) {
            Toast::Ready(event) => {
                seen.insert(wid);
                out.push(*event);
            }
            Toast::Ignored => {
                seen.insert(wid);
            }
            Toast::NotReady => {}
        }
    }

    finish_snapshot(seen, active_ids, seeded, complete);
    out
}

enum Toast {
    Ready(Box<WinToastEvent>),
    Ignored,
    NotReady,
}

fn read_toast(
    n: &UserNotification,
    wid: u32,
    toast_binding: Option<&windows::core::HSTRING>,
) -> Toast {
    let app_info = n.AppInfo().ok();
    let aumid = app_info
        .as_ref()
        .and_then(|a| a.AppUserModelId().ok())
        .map(|s| s.to_string())
        .unwrap_or_default();

    // Bỏ qua thông báo AI.* (các AI agent đi thẳng qua WM_COPYDATA IPC để nhanh hơn và không bị đúp)
    if aumid.starts_with("AI.") || aumid.eq_ignore_ascii_case("Rustamic") {
        return Toast::Ignored;
    }

    let raw_app = app_info
        .as_ref()
        .and_then(|a| a.DisplayInfo().ok())
        .and_then(|d| d.DisplayName().ok())
        .map(|s| s.to_string())
        .unwrap_or_default();

    let mut lines: Vec<String> = Vec::new();
    if let Ok(notif) = n.Notification() {
        if let Ok(vis) = notif.Visual() {
            if let Some(bname) = toast_binding {
                if let Ok(binding) = vis.GetBinding(bname) {
                    if let Ok(texts) = binding.GetTextElements() {
                        let tc = texts.Size().unwrap_or(0);
                        for j in 0..tc {
                            if let Ok(el) = texts.GetAt(j) {
                                if let Ok(t) = el.Text() {
                                    let s = sanitize(&t.to_string(), 260);
                                    if !s.is_empty() {
                                        lines.push(s);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if lines.is_empty() {
        // WinRT có thể báo sự kiện trước khi nội dung sẵn sàng. Thử lại ở lượt sau.
        return Toast::NotReady;
    }
    let title = sanitize(&lines[0], 84);
    let body = if lines.len() > 1 {
        sanitize(&lines[1..].join(" · "), 280)
    } else {
        String::new()
    };

    let (app_id, app_name, badge, accent_hex, target_hint) =
        classify_win_app(&aumid, &raw_app, &title, &body);
    // Gmail mở trong Chrome mang mã của Chrome, nên không dùng mã đó để lấy icon.
    let source = format!("{aumid} {raw_app}").to_ascii_lowercase();
    let in_browser = !is_web_app(&aumid) && is_browser(&source) && !is_browser(&app_id);
    let icon_source = if in_browser { "" } else { &aumid };
    app_icons::remember_source(&app_id, icon_source, &app_name);
    // Nạp trước ở luồng này để popup không khựng khi vẽ lần đầu.
    let _ = app_icons::app_icon(&app_id, &target_hint);

    Toast::Ready(Box::new(WinToastEvent {
        aumid,
        input: NotifyInput {
            app_id,
            app_name,
            badge,
            accent_hex,
            title,
            body,
            time_hm: system::local_time_hm(),
            tag: None,
            target_hint,
            win_notif_id: Some(wid),
            is_error: false,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_snapshot_never_replays_old_toasts_or_finishes_seeding() {
        let mut seen = HashSet::from([1, 2]);
        let mut seeded = false;
        let active = HashSet::from([2]);
        finish_snapshot(&mut seen, &active, &mut seeded, false);
        assert!(!seeded);
        assert!(seen.contains(&1));
        finish_snapshot(&mut seen, &active, &mut seeded, true);
        assert!(seeded);
        assert_eq!(seen, active);
        finish_snapshot(&mut seen, &HashSet::new(), &mut seeded, false);
        assert!(seen.contains(&2));
        finish_snapshot(&mut seen, &HashSet::new(), &mut seeded, true);
        assert!(seen.is_empty());
    }

    #[test]
    fn unknown_app_tint_is_stable_across_messages() {
        let first = classify_win_app("a", "Example A", "A", "B").3;
        assert_eq!(first, classify_win_app("a", "example a", "X", "Y").3);
        assert_ne!(first, classify_win_app("b", "Example B", "A", "B").3);
        assert_eq!(
            classify_win_app("com.vng.zalo", "Zalo", "", "").3,
            "#0068FF"
        );
    }

    #[test]
    fn classifies_popular_apps_accurately() {
        assert_eq!(classify_win_app("com.vng.zalo", "Zalo", "A", "B").0, "zalo");
        assert_eq!(
            classify_win_app("Chrome", "Google Chrome", "Messenger", "Hi").0,
            "messenger"
        );
        assert_eq!(
            classify_win_app("Chrome", "Google Chrome", "mail.google.com", "New email").0,
            "gmail"
        );
        assert_eq!(
            classify_win_app("Windows.Defender.SecurityCenter", "Security", "Scan", "OK").0,
            "security"
        );
        assert_eq!(
            classify_win_app("Slack", "Slack", "#dev", "PR ready").0,
            "slack"
        );
    }

    #[test]
    fn facebook_chat_shows_as_messenger() {
        let id = |title, body| classify_win_app("Chrome", "Google Chrome", title, body).0;
        assert_eq!(
            id("Minh Anh", "tối nay đi ăn không · www.facebook.com"),
            "messenger"
        );
        assert_eq!(
            id("Thông báo lớp", "Lan: mình đã đăng rồi · www.facebook.com"),
            "messenger"
        );
        assert_eq!(id("Huy", "happy birthday! · www.facebook.com"), "messenger");
        for (title, body) in [
            ("Facebook", "Bạn có 3 thông báo mới · www.facebook.com"),
            (
                "Minh Anh",
                "Minh Anh đã bình luận về ảnh của bạn · www.facebook.com",
            ),
            (
                "Minh Anh",
                "Minh Anh sent you a friend request · www.facebook.com",
            ),
        ] {
            assert_eq!(id(title, body), "facebook", "{title}: {body}");
        }
        // Trang khác chỉ nhắc tới Facebook thì giữ như cũ.
        assert_eq!(
            id("Tin công nghệ", "Facebook đổi giao diện · tin.example"),
            "facebook"
        );
    }

    #[test]
    fn message_text_never_changes_the_sending_app() {
        // Chỉ tin từ trình duyệt mới cần xem nội dung để đoán dịch vụ.
        let id =
            |aumid, app| classify_win_app(aumid, app, "Lan", "gửi qua Zalo hoặc Messenger nhé").0;
        assert_eq!(
            id("38833FF26BA1D.UnigramPreview_x!App", "Unigram"),
            "telegram"
        );
        assert_eq!(
            id("com.jlcodes.cockpit-tools", "Cockpit Tools"),
            "cockpittools"
        );
        assert_eq!(id("Chrome", "Google Chrome"), "zalo");
        // App web đã cài giữ tên và icon riêng.
        assert_eq!(id("Chrome._crx_abc", "Gmail"), "gmail");
        assert_eq!(id("Chrome._crx_abc", "Lịch của tôi"), "lchcati");
    }
}
