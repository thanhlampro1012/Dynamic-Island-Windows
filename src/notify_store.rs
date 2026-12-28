//! Bộ lưu trữ & state machine thông báo phân nhóm theo app/agent (thuần Rust, dễ test).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const MAX_PER_APP: usize = 12;
pub const MAX_TOTAL_ITEMS: usize = 48;
/// Tổng hợp đủ toàn bộ số app tồn tại trong store (`MAX_TOTAL_ITEMS = 48`) để nút `+N` KHÔNG BAO GIỜ đếm thiếu từ app thứ 13!
pub const MAX_DOCK_APPS: usize = MAX_TOTAL_ITEMS;
/// Giới hạn tối đa 3 nút tròn trên thanh Taskbar (tối đa 2 app mới nhất + 1 nút gom `+N`)
/// để khay thông báo KHÔNG BAO GIỜ tràn sang che các icon app ở giữa thanh Taskbar Windows 11!
pub const MAX_TASKBAR_DOCK_SLOTS: usize = 3;
pub const OVERFLOW_APP_ID: &str = "__overflow__";
pub const MAX_POPOVER_ITEMS: usize = 5;
pub const POPUP_ENTER_MS: u64 = 300;
pub const POPUP_EXIT_MS: u64 = 240;
/// Thời gian chữ mới hiện dần khi thay tin ngay trên popup đang mở.
pub const POPUP_SWAP_MS: u64 = 160;
const POPOVER_GRACE_MS: u64 = 280;
/// Số tin giữ lại để xem sau khi đã đọc. Chỉ nằm trong RAM.
pub const MAX_HISTORY: usize = 50;

/// App nhắn tin: trong nút gom `+N` luôn đứng trước thông báo của app khác.
fn is_chat_app(app_id: &str) -> bool {
    matches!(
        app_id,
        "zalo"
            | "messenger"
            | "facebook"
            | "whatsapp"
            | "telegram"
            | "discord"
            | "slack"
            | "teams"
            | "viber"
    )
}

fn ease_out_quint(t: f32) -> f32 {
    let u = (1.0 - t.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    1.0 - u * u * u * u * u
}

fn ease_in_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * x
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotifyInput {
    pub app_id: String,
    pub app_name: String,
    pub badge: String,
    pub accent_hex: String,
    pub title: String,
    pub body: String,
    pub time_hm: String,
    pub tag: Option<String>,
    pub target_hint: String,
    pub win_notif_id: Option<u32>,
    pub is_error: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotifyItem {
    pub id: u64,
    pub app_id: String,
    pub app_name: String,
    pub badge: String,
    pub accent_hex: String,
    pub title: String,
    pub body: String,
    pub time_hm: String,
    pub tag: Option<String>,
    pub target_hint: String,
    pub win_notif_id: Option<u32>,
    pub is_error: bool,
}

#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub item: NotifyItem,
    pub at: Instant,
}

#[derive(Clone, Debug)]
pub struct AppSummary<'a> {
    pub app_id: &'a str,
    pub app_name: &'a str,
    pub badge: &'a str,
    pub accent_hex: &'a str,
    pub target_hint: &'a str,
    pub count: usize,
    pub has_error: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DockSlot {
    pub app_id: String,
    pub target_hint: String,
    pub badge: String,
    pub accent_hex: String,
    pub count: usize,
    pub is_overflow: bool,
}

#[derive(Clone, Debug)]
pub struct ActivePopup {
    pub item: NotifyItem,
    pub shown_at: Instant,
    pub expires_at: Instant,
    pub duration_ms: u64,
    /// Khi người dùng rê chuột vào Popup hoặc đang gõ Reply: đóng băng thanh đếm ngược tại số ms còn lại.
    pub paused_remaining_ms: Option<u64>,
    /// Lúc popup bắt đầu trượt vào. Tách khỏi `shown_at` vì tạm dừng đếm ngược làm mốc kia dời đi.
    pub enter_at: Instant,
    /// Lúc tin mới thay chỗ tin cũ mà không trượt lại từ đầu.
    pub swapped_at: Option<Instant>,
}

impl ActivePopup {
    pub fn set_paused(&mut self, paused: bool, now: Instant) -> bool {
        if paused {
            if self.paused_remaining_ms.is_some() || now >= self.expires_at {
                return false;
            }
            let rem = self
                .expires_at
                .saturating_duration_since(now)
                .as_millis()
                .clamp(600, self.duration_ms.max(600) as u128) as u64;
            self.paused_remaining_ms = Some(rem);
            true
        } else if let Some(rem) = self.paused_remaining_ms.take() {
            // Luôn chừa tối thiểu 1.2s đệm sau khi rời chuột để Popup không tắt đột ngột
            let resume_ms = rem.max(1200).min(self.duration_ms.max(1200));
            self.expires_at = now + Duration::from_millis(resume_ms);
            self.shown_at = self
                .expires_at
                .checked_sub(Duration::from_millis(self.duration_ms))
                .unwrap_or(now);
            true
        } else {
            false
        }
    }

    pub fn progress_remaining(&self, now: Instant) -> f32 {
        if self.duration_ms == 0 {
            return 0.0;
        }
        if let Some(rem) = self.paused_remaining_ms {
            return (rem as f32 / self.duration_ms as f32).clamp(0.0, 1.0);
        }
        if now >= self.expires_at {
            return 0.0;
        }
        let elapsed = now.saturating_duration_since(self.shown_at).as_secs_f32() * 1000.0;
        (1.0 - elapsed / self.duration_ms as f32).clamp(0.0, 1.0)
    }

    pub fn fully_expired_at(&self) -> Instant {
        self.expires_at + Duration::from_millis(POPUP_EXIT_MS)
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        self.paused_remaining_ms.is_none() && now >= self.fully_expired_at()
    }

    /// Trả về `(alpha, dx_dip, dy_dip)` trượt mượt từ mép phải (quintic ease-out vào / cubic ease-in ra).
    pub fn visual_state(&self, now: Instant, reduce_motion: bool) -> (f32, f32, f32) {
        if reduce_motion {
            return if self.paused_remaining_ms.is_some() || now < self.expires_at {
                (1.0, 0.0, 0.0)
            } else {
                (0.0, 0.0, 0.0)
            };
        }
        if self.paused_remaining_ms.is_none() && now >= self.expires_at {
            let exit_ms = now.saturating_duration_since(self.expires_at).as_secs_f32() * 1000.0;
            let k = ease_in_cubic(exit_ms / POPUP_EXIT_MS as f32);
            return ((1.0 - k).clamp(0.0, 1.0), 16.0 * k, 3.0 * k);
        }
        let enter_ms = now.saturating_duration_since(self.enter_at).as_secs_f32() * 1000.0;
        if enter_ms < POPUP_ENTER_MS as f32 {
            let k = ease_out_quint(enter_ms / POPUP_ENTER_MS as f32);
            return (k, 22.0 * (1.0 - k), 4.0 * (1.0 - k));
        }
        (1.0, 0.0, 0.0)
    }

    /// Đang trượt ra, hoặc đã trượt ra xong.
    pub fn is_leaving(&self, now: Instant) -> bool {
        self.paused_remaining_ms.is_none() && now >= self.expires_at
    }

    /// Độ rõ của chữ khi tin mới vừa thay chỗ tin cũ.
    pub fn content_alpha(&self, now: Instant, reduce_motion: bool) -> f32 {
        match self.swapped_at {
            Some(t) if !reduce_motion => {
                let ms = now.saturating_duration_since(t).as_secs_f32() * 1000.0;
                0.25 + 0.75 * ease_out_quint((ms / POPUP_SWAP_MS as f32).min(1.0))
            }
            _ => 1.0,
        }
    }

    /// `true` trong lúc popup đang trượt vào (300ms) hoặc trượt ra (240ms) cần full Hz màn hình.
    pub fn is_transitioning(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.enter_at) < Duration::from_millis(POPUP_ENTER_MS)
            || self.swapped_at.is_some_and(|t| {
                now.saturating_duration_since(t) < Duration::from_millis(POPUP_SWAP_MS)
            })
            || (self.paused_remaining_ms.is_none() && now >= self.expires_at)
    }

    /// Neo lại mốc `shown_at` ngay khung hình đầu tiên sau khi khởi tạo GPU xong để không bao giờ bị mất hiệu ứng trượt vào!
    pub fn reanchor_start(&mut self, now: Instant) {
        self.shown_at = now;
        self.enter_at = now;
        self.expires_at = now + Duration::from_millis(self.duration_ms);
        self.paused_remaining_ms = None;
    }
}

#[derive(Default)]
pub struct NotifyStore {
    next_id: u64,
    /// Danh sách thông báo chưa đọc, mới nhất ở đầu (`items[0]`).
    pub items: Vec<NotifyItem>,
    /// Mọi tin đã tới trong phiên này, mới nhất ở đầu, gồm cả tin đã đọc.
    pub history: VecDeque<HistoryEntry>,
    /// Không bật popup cho tin mới (toàn màn hình hoặc Không làm phiền).
    pub quiet: bool,
    pub popup: Option<ActivePopup>,
    pub hovering_app: Option<(String, Instant)>,
    pub open_app: Option<String>,
    pub popover_opened_at: Option<Instant>,
    pub close_popover_at: Option<Instant>,
    /// Số slot tối đa hiện đang dùng trên thanh Taskbar (3 mặc định, tự hạ còn 2 khi khoảng trống quá hẹp).
    pub active_dock_slots: usize,
}

impl NotifyStore {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            active_dock_slots: MAX_TASKBAR_DOCK_SLOTS,
            ..Default::default()
        }
    }

    pub fn effective_dock_slots(&self) -> usize {
        if self.active_dock_slots == 0 {
            MAX_TASKBAR_DOCK_SLOTS
        } else {
            self.active_dock_slots.clamp(1, MAX_TASKBAR_DOCK_SLOTS)
        }
    }

    /// Thêm thông báo mới. Nếu cùng `(app_id, tag)` đã tồn tại thì thay thế tin cũ (chống rác AI).
    /// Trả về ID mới được tạo.
    pub fn push(&mut self, input: NotifyInput, now: Instant, popup_ms: u64) -> u64 {
        self.push_with_reply_guard(input, now, popup_ms, None).0
    }

    /// Thêm thông báo mới có bảo vệ bản nháp đang gõ (`active_reply = Some((reply_id, app_id, tag))`):
    /// - Nếu tin mới đến từ app/hội thoại KHÁC khi người dùng đang gõ Reply: chỉ lưu vào hàng đợi chưa đọc,
    ///   KHÔNG ghi đè popup hay đóng popover đang mở ô Reply!
    /// - Nếu tin mới cùng `(app_id, tag)` thay thế đúng tin đang trả lời: trả về `Some(new_id)` để giữ nguyên bản nháp!
    pub fn push_with_reply_guard(
        &mut self,
        input: NotifyInput,
        now: Instant,
        popup_ms: u64,
        active_reply: Option<(u64, &str, Option<&str>)>,
    ) -> (u64, Option<u64>) {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);

        let mut replaced_reply_item = false;
        fn conversation(title: &str) -> &str {
            // Nhãn trạng thái có thể thay đổi khi có tin chưa đọc.
            let title = title.trim();
            title
                .strip_suffix(" (mới)")
                .or_else(|| title.strip_suffix(" (new)"))
                .unwrap_or(title)
        }
        // Cùng tag không đủ để chuyển bản nháp sang người khác. Giữ tin gốc
        // nếu dịch vụ tái sử dụng tag hoặc ID cho cuộc trò chuyện khác.
        let keep_original = |it: &NotifyItem| {
            active_reply.is_some_and(|(rid, _, _)| rid == it.id)
                && (it.app_id != input.app_id
                    || conversation(&it.title) != conversation(&input.title)
                    || it.target_hint != input.target_hint)
        };
        if let Some(ref tag) = input.tag {
            if !tag.is_empty() {
                self.items.retain(|it| {
                    let drop_it =
                        it.app_id == input.app_id && it.tag.as_deref() == Some(tag.as_str());
                    if drop_it && keep_original(it) {
                        return true;
                    }
                    if drop_it && active_reply.is_some_and(|(rid, _, _)| rid == it.id) {
                        replaced_reply_item = true;
                    }
                    !drop_it
                });
            }
        }
        if let Some(wid) = input.win_notif_id {
            self.items.retain_mut(|it| {
                let drop_it = it.win_notif_id == Some(wid);
                if drop_it && keep_original(it) {
                    it.win_notif_id = None;
                    return true;
                }
                if drop_it && active_reply.is_some_and(|(rid, _, _)| rid == it.id) {
                    replaced_reply_item = true;
                }
                !drop_it
            });
        }

        let item = NotifyItem {
            id,
            app_id: input.app_id,
            app_name: input.app_name,
            badge: input.badge,
            accent_hex: input.accent_hex,
            title: input.title,
            body: input.body,
            time_hm: input.time_hm,
            tag: input.tag.filter(|t| !t.is_empty()),
            target_hint: input.target_hint,
            win_notif_id: input.win_notif_id,
            is_error: input.is_error,
        };

        self.items.insert(0, item.clone());
        // Agent hay gửi lại đúng một trạng thái: chỉ giữ lần mới nhất.
        if self.history.front().is_some_and(|h| {
            h.item.app_id == item.app_id && h.item.title == item.title && h.item.body == item.body
        }) {
            self.history.pop_front();
        }
        self.history.push_front(HistoryEntry {
            item: item.clone(),
            at: now,
        });
        self.history.truncate(MAX_HISTORY);

        // Giới hạn số tin trên mỗi app và tổng số tin (không bao giờ đẩy mất tin đang gõ Reply!)
        let keep_id = if replaced_reply_item {
            Some(id)
        } else {
            active_reply.map(|(rid, _, _)| rid)
        };
        let mut count_for_app = 0usize;
        let app_key = item.app_id.clone();
        self.items.retain(|it| {
            if Some(it.id) == keep_id {
                if it.app_id == app_key {
                    count_for_app += 1;
                }
                return true;
            }
            if it.app_id == app_key {
                count_for_app += 1;
                count_for_app <= MAX_PER_APP
            } else {
                true
            }
        });
        if self.items.len() > MAX_TOTAL_ITEMS {
            let mut kept_reply = None;
            if let Some(kid) = keep_id {
                if let Some(pos) = self.items.iter().position(|it| it.id == kid) {
                    if pos >= MAX_TOTAL_ITEMS {
                        kept_reply = Some(self.items.remove(pos));
                    }
                }
            }
            self.items.truncate(MAX_TOTAL_ITEMS);
            if let Some(r_item) = kept_reply {
                if let Some(last) = self.items.last_mut() {
                    *last = r_item;
                }
            }
        }

        let dur = popup_ms.clamp(1200, 15_000);
        if let Some((reply_id, _, _)) = active_reply {
            if replaced_reply_item {
                // Cập nhật nội dung popup nếu đang trả lời ngay trên popup, giữ nguyên trạng thái tạm dừng!
                if self.popup.as_ref().is_some_and(|p| p.item.id == reply_id) {
                    if let Some(p) = self.popup.as_mut() {
                        p.item = item;
                    }
                }
                return (id, Some(id));
            }
            // Đang gõ Reply cho hội thoại khác -> xếp hàng tin mới vào store, KHÔNG che mất ô Reply hiện tại!
            return (id, None);
        }
        if self.quiet {
            return (id, None);
        }

        // Nhiều tin tới liền nhau: popup đứng yên, chỉ đổi nội dung.
        let open = self.popup.as_ref().filter(|p| !p.is_leaving(now));
        let (enter_at, swapped_at) = open.map_or((now, None), |p| (p.enter_at, Some(now)));
        self.open_app = None;
        self.popover_opened_at = None;
        self.close_popover_at = None;
        self.hovering_app = None;
        self.popup = Some(ActivePopup {
            item,
            shown_at: now,
            expires_at: now + Duration::from_millis(dur),
            duration_ms: dur,
            paused_remaining_ms: None,
            enter_at,
            swapped_at,
        });
        (id, None)
    }

    pub fn has_unread(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn has_popup(&self, now: Instant) -> bool {
        self.popup.as_ref().is_some_and(|p| !p.is_expired(now))
    }

    pub fn set_popup_paused(&mut self, paused: bool, now: Instant) -> bool {
        self.popup
            .as_mut()
            .is_some_and(|p| p.set_paused(paused, now))
    }

    pub fn dismiss_popup(&mut self) -> bool {
        self.popup.take().is_some()
    }

    /// Bắt đầu hiệu ứng thu mượt popup ngay lập tức (khi bấm nút × hoặc chuột phải).
    pub fn fade_out_popup(&mut self, now: Instant) -> bool {
        if let Some(p) = self.popup.as_mut() {
            p.paused_remaining_ms = None;
            if now < p.expires_at {
                p.expires_at = now;
                return true;
            }
        }
        false
    }

    /// Hiện `text` thay cho nội dung tin `id` trên popup. Tin gốc trong khay không đổi.
    pub fn show_notice(&mut self, id: u64, text: &str, now: Instant, popup_ms: u64) -> bool {
        let Some(mut item) = self.items.iter().find(|it| it.id == id).cloned() else {
            return false;
        };
        item.body = text.to_string();
        let open = self.popup.as_ref().filter(|p| !p.is_leaving(now));
        let (enter_at, swapped_at) = open.map_or((now, None), |p| (p.enter_at, Some(now)));
        self.open_app = None;
        self.popover_opened_at = None;
        self.close_popover_at = None;
        self.hovering_app = None;
        self.popup = Some(ActivePopup {
            item,
            shown_at: now,
            expires_at: now + Duration::from_millis(popup_ms),
            duration_ms: popup_ms,
            paused_remaining_ms: None,
            enter_at,
            swapped_at,
        });
        true
    }

    /// Xóa 1 tin theo ID (khi bấm mở hoặc bấm `×`), trả về bản sao tin đã xóa.
    pub fn remove_item(&mut self, id: u64) -> Option<NotifyItem> {
        let pos = self.items.iter().position(|it| it.id == id)?;
        let removed = self.items.remove(pos);
        if self.popup.as_ref().is_some_and(|p| p.item.id == id) {
            self.popup = None;
        }
        if let Some(ref open) = self.open_app {
            if !self.has_items_for_slot(open) {
                self.open_app = None;
                self.popover_opened_at = None;
                self.close_popover_at = None;
            }
        }
        if let Some((ref hov, _)) = self.hovering_app {
            if !self.has_items_for_slot(hov) {
                self.hovering_app = None;
            }
        }
        Some(removed)
    }

    /// Đánh dấu đọc hết toàn bộ tin của 1 app/agent (hoặc toàn bộ nhóm gom `+N`), trả về `win_notif_id` cần dọn.
    pub fn clear_app(&mut self, app_id: &str) -> Vec<u32> {
        let mut win_ids = Vec::new();
        if app_id == OVERFLOW_APP_ID {
            let hidden = self.overflow_app_ids(self.effective_dock_slots());
            self.items.retain(|it| {
                if hidden.iter().any(|h| h == &it.app_id) {
                    if let Some(wid) = it.win_notif_id {
                        win_ids.push(wid);
                    }
                    false
                } else {
                    true
                }
            });
            if self
                .popup
                .as_ref()
                .is_some_and(|p| hidden.iter().any(|h| h == &p.item.app_id))
            {
                self.popup = None;
            }
        } else {
            self.items.retain(|it| {
                if it.app_id == app_id {
                    if let Some(wid) = it.win_notif_id {
                        win_ids.push(wid);
                    }
                    false
                } else {
                    true
                }
            });
            if self.popup.as_ref().is_some_and(|p| p.item.app_id == app_id) {
                self.popup = None;
            }
        }
        if self.open_app.as_deref() == Some(app_id)
            || self
                .open_app
                .as_deref()
                .is_some_and(|o| !self.has_items_for_slot(o))
        {
            self.open_app = None;
            self.popover_opened_at = None;
            self.close_popover_at = None;
        }
        if self
            .hovering_app
            .as_ref()
            .is_some_and(|(a, _)| a == app_id || !self.has_items_for_slot(a))
        {
            self.hovering_app = None;
        }
        win_ids
    }

    pub fn clear_all(&mut self) -> Vec<u32> {
        let win_ids: Vec<u32> = self.items.iter().filter_map(|it| it.win_notif_id).collect();
        self.items.clear();
        self.popup = None;
        self.hovering_app = None;
        self.open_app = None;
        self.popover_opened_at = None;
        self.close_popover_at = None;
        win_ids
    }

    /// Bắt đầu đếm giữ chuột (hover intent) trên logo 1 app.
    pub fn begin_hover(&mut self, app_id: &str, now: Instant) -> bool {
        self.close_popover_at = None;
        if self.open_app.as_deref() == Some(app_id) {
            self.hovering_app = None;
            return false;
        }
        if self.hovering_app.as_ref().is_some_and(|(a, _)| a == app_id) {
            return false;
        }
        self.hovering_app = Some((app_id.to_string(), now));
        true
    }

    pub fn cancel_hover(&mut self) -> bool {
        self.hovering_app.take().is_some()
    }

    /// Click trực tiếp vào logo (hoặc nút gom `+N`): mở ngay hoặc đóng nếu đang mở cùng nhóm.
    pub fn toggle_open_app(&mut self, app_id: &str) {
        self.hovering_app = None;
        self.close_popover_at = None;
        self.popup = None;
        if self.open_app.as_deref() == Some(app_id) {
            self.open_app = None;
            self.popover_opened_at = None;
        } else if self.has_items_for_slot(app_id) {
            self.open_app = Some(app_id.to_string());
            self.popover_opened_at = Some(Instant::now());
        }
    }

    pub fn popover_visual_state(&self, now: Instant, reduce_motion: bool) -> (f32, f32) {
        if reduce_motion {
            return (1.0, 0.0);
        }
        let Some(opened) = self.popover_opened_at else {
            return (1.0, 0.0);
        };
        let ms = now.saturating_duration_since(opened).as_secs_f32() * 1000.0;
        if ms >= 220.0 {
            return (1.0, 0.0);
        }
        let k = ease_out_quint(ms / 220.0);
        (k, 10.0 * (1.0 - k))
    }

    pub fn schedule_close_popover(&mut self, now: Instant) {
        if self.open_app.is_some() && self.close_popover_at.is_none() {
            self.close_popover_at = Some(now + Duration::from_millis(POPOVER_GRACE_MS));
        }
    }

    pub fn cancel_close_popover(&mut self) {
        self.close_popover_at = None;
    }

    /// Tiến độ vòng tròn hover (`0.0..=1.0`) của `app_id`, nếu đang giữ chuột lên đúng logo đó.
    pub fn hover_progress(&self, app_id: &str, now: Instant, hover_delay_ms: u64) -> f32 {
        let Some((ref hov, started)) = self.hovering_app else {
            return 0.0;
        };
        if hov != app_id {
            return 0.0;
        }
        let delay = hover_delay_ms.clamp(250, 3000) as f32;
        ((now.saturating_duration_since(started).as_secs_f32() * 1000.0) / delay).clamp(0.0, 1.0)
    }

    /// Danh sách các nhóm app chưa đọc (tối đa `MAX_DOCK_APPS`), sắp theo tin mới nhất.
    pub fn app_summaries(&self) -> Vec<AppSummary<'_>> {
        let mut out: Vec<AppSummary<'_>> = Vec::new();
        for it in &self.items {
            if let Some(existing) = out.iter_mut().find(|g| g.app_id == it.app_id) {
                existing.count += 1;
                existing.has_error |= it.is_error;
            } else if out.len() < MAX_DOCK_APPS {
                out.push(AppSummary {
                    app_id: &it.app_id,
                    app_name: &it.app_name,
                    badge: &it.badge,
                    accent_hex: &it.accent_hex,
                    target_hint: &it.target_hint,
                    count: 1,
                    has_error: it.is_error,
                });
            }
        }
        out
    }

    /// Danh sách nút hiển thị trên thanh Taskbar (tối đa `max_slots` nút, mặc định 3):
    /// nếu có nhiều hơn `max_slots` app chưa đọc -> giữ `max_slots - 1` app mới nhất + 1 nút gom `+N`.
    pub fn dock_slots(&self, max_slots: usize) -> Vec<DockSlot> {
        let summaries = self.app_summaries();
        let cap = max_slots.max(1);
        if summaries.len() <= cap {
            return summaries
                .into_iter()
                .map(|g| DockSlot {
                    app_id: g.app_id.to_string(),
                    target_hint: g.target_hint.to_string(),
                    badge: g.badge.to_string(),
                    accent_hex: g.accent_hex.to_string(),
                    count: g.count,
                    is_overflow: false,
                })
                .collect();
        }
        let direct = cap - 1;
        let mut out: Vec<DockSlot> = summaries[..direct]
            .iter()
            .map(|g| DockSlot {
                app_id: g.app_id.to_string(),
                target_hint: g.target_hint.to_string(),
                badge: g.badge.to_string(),
                accent_hex: g.accent_hex.to_string(),
                count: g.count,
                is_overflow: false,
            })
            .collect();
        let rest = &summaries[direct..];
        let extra_apps = rest.len();
        let extra_count: usize = rest.iter().map(|g| g.count).sum();
        out.push(DockSlot {
            app_id: OVERFLOW_APP_ID.to_string(),
            target_hint: String::new(),
            badge: format!("+{extra_apps}"),
            accent_hex: "#38BDF8".to_string(),
            count: extra_count,
            is_overflow: true,
        });
        out
    }

    fn overflow_app_ids(&self, max_slots: usize) -> Vec<String> {
        let summaries = self.app_summaries();
        let cap = max_slots.max(1);
        if summaries.len() <= cap {
            return Vec::new();
        }
        let mut hidden: Vec<String> = summaries[cap - 1..]
            .iter()
            .map(|g| g.app_id.to_string())
            .collect();
        hidden.sort_by_key(|id| !is_chat_app(id));
        hidden
    }

    fn has_items_for_slot(&self, slot_id: &str) -> bool {
        if slot_id == OVERFLOW_APP_ID {
            !self
                .overflow_app_ids(self.effective_dock_slots())
                .is_empty()
        } else {
            self.items.iter().any(|it| it.app_id == slot_id)
        }
    }

    /// Lấy tối đa `MAX_POPOVER_ITEMS` tin chưa đọc từ đầu của app (hoặc nhóm gom `+N`).
    pub fn open_app_items(&self) -> Vec<&NotifyItem> {
        self.open_app_items_from(0, MAX_POPOVER_ITEMS)
    }

    /// Lấy các tin chưa đọc của app (hoặc nhóm gom `+N`) bắt đầu từ vị trí cuộn `offset`.
    /// Nút gom trả về từng app một, tin cùng app luôn đứng liền nhau.
    pub fn open_app_items_from(&self, offset: usize, limit: usize) -> Vec<&NotifyItem> {
        let Some(ref open) = self.open_app else {
            return Vec::new();
        };
        if open == OVERFLOW_APP_ID {
            let hidden = self.overflow_app_ids(self.effective_dock_slots());
            return hidden
                .iter()
                .flat_map(|h| self.items.iter().filter(move |it| it.app_id == *h))
                .skip(offset)
                .take(limit)
                .collect();
        }
        self.items
            .iter()
            .filter(|it| it.app_id == *open)
            .skip(offset)
            .take(limit)
            .collect()
    }

    pub fn open_app_total(&self) -> usize {
        let Some(ref open) = self.open_app else {
            return 0;
        };
        if open == OVERFLOW_APP_ID {
            let hidden = self.overflow_app_ids(self.effective_dock_slots());
            return self
                .items
                .iter()
                .filter(|it| hidden.iter().any(|h| h == &it.app_id))
                .count();
        }
        self.items.iter().filter(|it| it.app_id == *open).count()
    }

    /// Cập nhật các timer (popup hết hạn, hover đủ thời gian, grace close popover).
    /// Trả về `true` nếu trạng thái UI thay đổi và cần vẽ lại.
    pub fn tick(&mut self, now: Instant, hover_delay_ms: u64) -> bool {
        let mut changed = false;

        if self.popup.as_ref().is_some_and(|p| p.is_expired(now)) {
            self.popup = None;
            changed = true;
        }

        let delay = Duration::from_millis(hover_delay_ms.clamp(250, 3000));
        if let Some((app_id, started)) = self.hovering_app.clone() {
            if now.saturating_duration_since(started) >= delay {
                self.hovering_app = None;
                if self.has_items_for_slot(&app_id) {
                    self.popup = None;
                    self.open_app = Some(app_id);
                    self.popover_opened_at = Some(now);
                    self.close_popover_at = None;
                    changed = true;
                }
            }
        }

        if let Some(close_at) = self.close_popover_at {
            if now >= close_at {
                self.close_popover_at = None;
                self.popover_opened_at = None;
                if self.open_app.take().is_some() {
                    changed = true;
                }
            }
        }

        changed
    }

    /// `true` khi cần tốc độ khung hình đầy đủ theo Hz màn hình (trượt vào/ra, hover progress, mở popover).
    pub fn is_fast_animating(&self, now: Instant) -> bool {
        let pop_anim = self
            .popover_opened_at
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(230));
        let popup_trans = self
            .popup
            .as_ref()
            .is_some_and(|p| !p.is_expired(now) && p.is_transitioning(now));
        popup_trans || self.hovering_app.is_some() || pop_anim
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        let popup_ticking = self
            .popup
            .as_ref()
            .is_some_and(|p| p.paused_remaining_ms.is_none() && !p.is_expired(now));
        popup_ticking || self.is_fast_animating(now)
    }

    pub fn next_deadline_us(&self, now: Instant, hover_delay_ms: u64) -> Option<u64> {
        let mut best: Option<u64> = None;
        let mut consider = |target: Instant| {
            let us = target.saturating_duration_since(now).as_micros() as u64;
            best = Some(match best {
                Some(b) => b.min(us),
                None => us,
            });
        };

        if let Some(ref p) = self.popup {
            if p.paused_remaining_ms.is_none() {
                consider(p.fully_expired_at());
            }
        }
        if let Some((_, started)) = self.hovering_app {
            let delay = Duration::from_millis(hover_delay_ms.clamp(250, 3000));
            consider(started + delay);
        }
        if let Some(close_at) = self.close_popover_at {
            consider(close_at);
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(app_id: &str, title: &str, tag: Option<&str>) -> NotifyInput {
        NotifyInput {
            app_id: app_id.into(),
            app_name: app_id.into(),
            badge: "AG".into(),
            accent_hex: "#0EA5E9".into(),
            title: title.into(),
            body: "Nội dung thử nghiệm".into(),
            time_hm: "13:25".into(),
            tag: tag.map(str::to_string),
            target_hint: "antigravity".into(),
            win_notif_id: None,
            is_error: false,
        }
    }

    #[test]
    fn quiet_mode_keeps_the_message_without_a_popup() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        st.quiet = true;
        st.push(mk("zalo", "Minh Anh", None), t0, 4500);
        assert!(st.popup.is_none());
        assert_eq!(st.items.len(), 1);
        st.quiet = false;
        st.push(mk("zalo", "Huy", None), t0, 4500);
        assert!(st.has_popup(t0));
    }

    #[test]
    fn history_outlives_reading_and_skips_repeats() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        st.push(mk("codex", "Xong", Some("a")), t0, 4500);
        st.push(mk("codex", "Xong", Some("a")), t0, 4500);
        st.push(mk("zalo", "Huy", None), t0, 4500);
        st.clear_all();
        assert!(st.items.is_empty());
        let titles: Vec<_> = st.history.iter().map(|h| h.item.title.as_str()).collect();
        assert_eq!(titles, ["Huy", "Xong"]);
        for i in 0..MAX_HISTORY + 5 {
            st.push(mk("zalo", &i.to_string(), None), t0, 4500);
        }
        assert_eq!(st.history.len(), MAX_HISTORY);
    }

    #[test]
    fn dedup_replaces_same_app_and_tag_but_keeps_distinct_apps_or_chats() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        st.push(mk("antigravity", "Lượt 1", Some("piewheel")), t0, 4500);
        st.push(mk("antigravity", "Lượt 2", Some("piewheel")), t0, 4500);
        st.push(mk("codex", "Codex xong", Some("piewheel")), t0, 4500);
        st.push(mk("zalo", "Minh Anh", None), t0, 4500);
        st.push(mk("zalo", "Huy", None), t0, 4500);

        assert_eq!(st.items.len(), 4);
        let ag: Vec<_> = st
            .items
            .iter()
            .filter(|i| i.app_id == "antigravity")
            .collect();
        assert_eq!(ag.len(), 1);
        assert_eq!(ag[0].title, "Lượt 2");

        let groups = st.app_summaries();
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].app_id, "zalo");
        assert_eq!(groups[0].count, 2);
    }

    #[test]
    fn hover_intent_cancels_on_pass_through_and_opens_after_delay() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        st.push(mk("claude", "Cần cấp quyền", Some("p1")), t0, 4500);
        st.dismiss_popup();

        st.begin_hover("claude", t0);
        assert!(!st.tick(t0 + Duration::from_millis(300), 650));
        assert!(st.open_app.is_none());

        // Lướt chuột ra ngoài trước 650ms -> hủy sạch
        assert!(st.cancel_hover());
        assert!(!st.tick(t0 + Duration::from_millis(900), 650));
        assert!(st.open_app.is_none());

        // Giữ chuột đủ 650ms -> mở danh sách riêng của claude
        st.begin_hover("claude", t0 + Duration::from_millis(1000));
        assert!(st.tick(t0 + Duration::from_millis(1660), 650));
        assert_eq!(st.open_app.as_deref(), Some("claude"));
        assert_eq!(st.open_app_items().len(), 1);
    }

    #[test]
    fn clear_app_and_remove_item_clean_up_popover_and_popup() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        let id1 = st.push(mk("zalo", "Tin 1", None), t0, 4500);
        let _id2 = st.push(mk("zalo", "Tin 2", None), t0, 4500);
        st.toggle_open_app("zalo");
        assert_eq!(st.open_app.as_deref(), Some("zalo"));

        let removed = st.remove_item(id1);
        assert!(removed.is_some());
        assert_eq!(st.open_app.as_deref(), Some("zalo"));

        st.clear_app("zalo");
        assert!(!st.has_unread());
        assert!(st.open_app.is_none());
        assert!(st.popup.is_none());
    }

    #[test]
    fn popup_expires_after_timeout_while_unread_remains() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        st.push(mk("codex", "Xong", Some("c1")), t0, 4500);
        assert!(st.has_popup(t0 + Duration::from_millis(1000)));
        // Trong pha fade-out (4550ms) vẫn còn popup mượt đang trượt ra + mờ dần
        let (a_exit, dx_exit, dy_exit) = st
            .popup
            .as_ref()
            .unwrap()
            .visual_state(t0 + Duration::from_millis(4600), false);
        assert!(a_exit < 1.0 && dx_exit > 0.0 && dy_exit > 0.0);
        // Sau 4500 + POPUP_EXIT_MS -> kết thúc hẳn
        assert!(st.tick(t0 + Duration::from_millis(4500 + POPUP_EXIT_MS + 10), 650));
        assert!(!st.has_popup(t0 + Duration::from_millis(4500 + POPUP_EXIT_MS + 10)));
        assert!(st.has_unread());
    }

    #[test]
    fn burst_updates_the_open_popup_without_sliding_again() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        st.push(mk("messenger", "A", None), t0, 4500);
        st.push(mk("messenger", "B", None), at(700), 4500);
        let p = st.popup.as_ref().unwrap();
        assert_eq!(p.item.title, "B");
        assert_eq!(p.visual_state(at(700), false), (1.0, 0.0, 0.0));
        assert!(p.content_alpha(at(700), false) < 0.5);
        assert_eq!(p.content_alpha(at(900), false), 1.0);
        assert!(p.is_transitioning(at(750)) && !p.is_transitioning(at(900)));
        // Popup đang trượt ra thì tin mới vào lại từ đầu.
        st.push(mk("messenger", "C", None), at(5300), 4500);
        let p = st.popup.as_ref().unwrap();
        assert!(p.swapped_at.is_none() && p.visual_state(at(5300), false).0 < 0.1);
    }

    #[test]
    fn popup_pause_freezes_progress_and_resumes_cleanly() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        st.push(mk("antigravity", "Chi tiết", Some("p_pause")), t0, 4500);

        let t1 = t0 + Duration::from_millis(2000);
        assert!(st.set_popup_paused(true, t1));
        let p_mid = st.popup.as_ref().unwrap().progress_remaining(t1);
        // Dù trôi qua 10 giây khi đang hover đọc, popup không hết hạn và thanh tiến độ đứng yên (0% CPU!)
        let t_later = t1 + Duration::from_secs(10);
        assert!(st.has_popup(t_later));
        assert!(!st.is_animating(t_later));
        assert!((st.popup.as_ref().unwrap().progress_remaining(t_later) - p_mid).abs() < 0.001);
        assert!(!st.tick(t_later, 650));

        // Rời chuột -> tiếp tục chạy đếm ngược mượt rồi đóng hẳn sau khi hết thời gian còn lại
        assert!(st.set_popup_paused(false, t_later));
        assert!(st.is_animating(t_later));
        let t_done = t_later + Duration::from_millis(3000 + POPUP_EXIT_MS);
        assert!(st.tick(t_done, 650));
        assert!(!st.has_popup(t_done));
    }

    #[test]
    fn dock_slots_counts_all_48_apps_without_omitting_from_app_13() {
        let t0 = Instant::now();
        for n_apps in [6usize, 12, 13, 24, 48] {
            let mut st = NotifyStore::new();
            for i in 0..n_apps {
                st.push(mk(&format!("app_{i}"), "T", None), t0, 4500);
            }
            let slots = st.dock_slots(MAX_TASKBAR_DOCK_SLOTS);
            assert_eq!(slots.len(), 3);
            assert_eq!(slots[2].badge, format!("+{}", n_apps - 2));
            let total_counted: usize = slots.iter().map(|s| s.count).sum();
            assert_eq!(
                total_counted, n_apps,
                "must not omit any app for n={n_apps}"
            );
        }
    }

    #[test]
    fn overflow_keeps_each_app_together_with_chats_first() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        for (app, title) in [
            ("messenger", "Quỳnh"),
            ("gmail", "Thư 1"),
            ("zalo", "Minh Anh"),
            ("gmail", "Thư 2"),
            ("messenger", "Huy"),
            ("codex", "Xong"),
            ("claude", "Xong"),
        ] {
            st.push(mk(app, title, None), t0, 4500);
        }
        st.toggle_open_app(OVERFLOW_APP_ID);
        let seen = |st: &NotifyStore| -> Vec<String> {
            st.open_app_items()
                .iter()
                .map(|it| it.title.clone())
                .collect()
        };
        assert_eq!(seen(&st), ["Huy", "Quỳnh", "Minh Anh", "Thư 2", "Thư 1"]);
        // Đọc hết một app không đụng tới app khác.
        st.clear_app("messenger");
        assert_eq!(seen(&st), ["Minh Anh", "Thư 2", "Thư 1"]);
        assert_eq!(st.open_app.as_deref(), Some(OVERFLOW_APP_ID));
    }

    #[test]
    fn same_tag_with_another_sender_never_redirects_the_reply() {
        let mut st = NotifyStore::new();
        let now = Instant::now();
        let mut first = mk("zalo", "Minh Anh", Some("shared"));
        first.win_notif_id = Some(23);
        let original = st.push(first, now, 4500);
        let mut next = mk("zalo", "Hoàng", Some("shared"));
        next.win_notif_id = Some(23);
        let (_, rebound) =
            st.push_with_reply_guard(next, now, 4500, Some((original, "zalo", Some("shared"))));
        assert!(rebound.is_none());
        assert_eq!(st.popup.as_ref().unwrap().item.id, original);
        assert!(st
            .items
            .iter()
            .any(|it| it.id == original && it.win_notif_id.is_none()));
        assert_eq!(st.items.len(), 2);
    }

    #[test]
    fn push_with_reply_guard_rebinds_same_tag_and_preserves_draft_on_other_app() {
        let mut st = NotifyStore::new();
        let t0 = Instant::now();
        let id1 = st.push(mk("zalo", "Minh Anh", Some("chat_ma")), t0, 4500);

        // Tin mới từ Messenger đến khi đang trả lời Zalo -> lưu vào store nhưng KHÔNG đè popup Zalo!
        let (id_msg, rebind_other) = st.push_with_reply_guard(
            mk("messenger", "Huy", None),
            t0 + Duration::from_millis(500),
            4500,
            Some((id1, "zalo", Some("chat_ma"))),
        );
        assert!(rebind_other.is_none());
        assert_eq!(st.popup.as_ref().unwrap().item.id, id1);
        assert!(st.items.iter().any(|it| it.id == id_msg));

        // Tin mới cùng (zalo, chat_ma) -> thay thế nội dung và rebind mượt sang ID mới!
        let (id2, rebind_same) = st.push_with_reply_guard(
            mk("zalo", "Minh Anh (mới)", Some("chat_ma")),
            t0 + Duration::from_millis(900),
            4500,
            Some((id1, "zalo", Some("chat_ma"))),
        );
        assert_eq!(rebind_same, Some(id2));
        assert_eq!(st.popup.as_ref().unwrap().item.id, id2);
    }
}
