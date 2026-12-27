use crate::config::AppConfig;
use crate::i18n::{self, Lang};
use crate::notify_store::{NotifyInput, NotifyStore, MAX_TASKBAR_DOCK_SLOTS};
use crate::renderer::{NativeRenderer, Rgba, TextAlign};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CANVAS_W: f32 = 620.0;
pub const CANVAS_H: f32 = 440.0;
const TOP_PAD: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    Hidden,
    TopCenter,
    BottomRight,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldId {
    DocumentQuery,
    QuickCapture,
    NotifyReply,
}

#[derive(Clone, Debug)]
pub enum ToastKind {
    NoteSaved,
    PathCopied,
}

#[derive(Clone, Debug)]
enum WidgetAction {
    DocumentFilter(usize),
    DocumentFolder(usize),
    DocumentCopy(usize),
    DocumentHelp(bool),
    OpenDocument(usize),
    CloseDocuments,
    SubmitQuickNote,
    OpenNotesFile,
    CloseQuickNote,
    NotifyIcon(String),
    NotifyOpenItem(u64),
    NotifyDismissItem(u64),
    NotifyClearApp(String),
    NotifyDismissPopup,
    NotifyStartReply(u64, bool),
    NotifyReplyInputBox,
    NotifySubmitReply(bool),
}

#[derive(Clone, Debug)]
struct HitItem {
    rect: RectF,
    action: WidgetAction,
}

#[derive(Debug, PartialEq)]
pub enum UiEffect {
    SaveConfig,
    OpenDocument(PathBuf),
    RevealDocument(PathBuf),
    DocumentHelp(bool),
    CloseDocuments(bool),
    CopyText(String),
    StartFileDragOut(String),
    SaveQuickNote(String),
    OpenNotesFile,
    CloseQuickNote,
    PasteIntoFocusedField,
    FocusAndDismissWinNotif {
        app_id: String,
        target_hint: String,
        title_hint: String,
        win_id: Option<u32>,
    },
    StartNotifyReply,
    EndNotifyReply,
    SendNotifyReply {
        item_id: u64,
        app_id: String,
        target_hint: String,
        title_hint: String,
        text: String,
        auto_enter: bool,
        win_id: Option<u32>,
    },
    DismissWinNotifs(Vec<u32>),
}

struct Palette {
    control_bg: Rgba,
    control_hover: Rgba,
    card_border: Rgba,
    text_primary: Rgba,
    text_secondary: Rgba,
}

const MESSAGE_SIZE: f32 = 13.5;
const SENDER_WEIGHT: u16 = 600;
const META_SIZE: f32 = 11.0;
const DOCK_ZOOM_TIME: Duration = Duration::from_millis(150);

// Thu phóng riêng phần vẽ. Vùng bấm và thời gian chờ mở popover giữ nguyên.
#[derive(Clone, Copy, Default)]
struct DockZoom {
    hovered: bool,
    from: f32,
    started: Option<Instant>,
}

impl DockZoom {
    fn scale(self, now: Instant) -> f32 {
        let target = if self.hovered { 1.08 } else { 1.0 };
        let Some(started) = self.started else {
            return target;
        };
        let t = (now.saturating_duration_since(started).as_secs_f32()
            / DOCK_ZOOM_TIME.as_secs_f32())
        .min(1.0);
        self.from + (target - self.from) * t * t * (3.0 - 2.0 * t)
    }

    fn update(&mut self, hovered: bool, now: Instant) {
        if self.hovered != hovered {
            self.from = self.scale(now);
            self.hovered = hovered;
            self.started = Some(now);
        } else if self
            .started
            .is_some_and(|t| now.saturating_duration_since(t) >= DOCK_ZOOM_TIME)
        {
            self.started = None;
        }
    }
}

// Cùng một hệ số cho cỡ dòng, ô thời gian và vùng bấm khi tăng fontScale.
#[derive(Clone, Copy)]
struct NotifyMetrics {
    title: f32,
    line: f32,
    header: f32,
    popup: f32,
    popup_line: f32,
    reply: f32,
    unit: f32,
}

impl NotifyMetrics {
    fn new(s: f32, fs: f32) -> Self {
        let unit = fs.max(s);
        Self {
            title: 19.0 * unit,
            line: 19.0 * unit,
            header: 24.0 * unit,
            // Popup gọn có chiều cao riêng, không dùng khoảng dòng của danh sách.
            popup: 46.0 * s,
            popup_line: 17.5 * s,
            reply: 18.0 * s + 12.0 * unit,
            unit,
        }
    }

    fn popup_height(self, lines: usize, replying: bool, s: f32) -> f32 {
        if replying {
            self.popup + 40.0 * s
        } else {
            self.popup + lines.clamp(1, 3).saturating_sub(1) as f32 * self.popup_line
        }
    }
}

// Giữ số đo DirectWrite qua các lượt hit-test và thay đổi vị trí taskbar.
#[derive(Clone, Copy, PartialEq)]
struct NotifyLayoutKey {
    first_id: u64,
    rows: usize,
    replying: Option<u64>,
    expanded: bool,
    scale: f32,
    font_scale: f32,
}

pub struct UiState {
    pub config: AppConfig,
    pub documents: Option<crate::documents::Panel>,
    pub quick_note_open: bool,
    pub quick_note_error: Option<String>,
    pub focused_field: Option<FieldId>,
    pub edit_buffer: String,
    pub edit_cursor: usize,
    pub edit_select_all: bool,
    pub toast: Option<(ToastKind, Instant)>,

    pub cur_w: f32,
    pub cur_h: f32,
    pub cur_r: f32,
    pub cur_x: f32,
    pub capsule_rect: RectF,

    pub mouse_x: f32,
    pub mouse_y: f32,
    pub dock_bottom: bool,
    pub dirty: bool,
    pub notify: NotifyStore,
    pub taskbar_full_h_dip: f32,
    pub taskbar_exposed_dip: f32,
    pub taskbar_right_inset_dip: f32,
    taskbar_last_move_at: Option<Instant>,
    pub mouse_in_notify_ui: bool,
    pub popup_hovered: bool,
    pub popover_scroll: usize,
    notify_dock_rect: Option<RectF>,
    notify_popup_rect: Option<RectF>,
    notify_popover_rect: Option<RectF>,
    notify_icon_rects: Vec<(String, RectF)>,
    dock_zoom: [DockZoom; MAX_TASKBAR_DOCK_SLOTS],
    measured_height: Option<(NotifyLayoutKey, f32)>,
    pub reply_item_id: Option<u64>,
    pub reply_in_popup: bool,
    reply_app_id: String,
    reply_tag: Option<String>,
    reply_recipient_label: String,
    retry_drafts: std::collections::HashMap<u64, String>,
    widgets: Vec<HitItem>,
}

impl UiState {
    pub fn new(config: AppConfig) -> Self {
        let mut s = Self {
            config,
            documents: None,
            quick_note_open: false,
            quick_note_error: None,
            focused_field: None,
            edit_buffer: String::new(),
            edit_cursor: 0,
            edit_select_all: false,
            toast: None,
            cur_w: 456.0,
            cur_h: 166.0,
            cur_r: 23.0,
            cur_x: (CANVAS_W - 456.0) * 0.5,
            capsule_rect: RectF::default(),
            mouse_x: -1000.0,
            mouse_y: -1000.0,
            dock_bottom: false,
            dirty: true,
            notify: NotifyStore::new(),
            taskbar_full_h_dip: 48.0,
            taskbar_exposed_dip: 0.0,
            taskbar_right_inset_dip: 325.0,
            taskbar_last_move_at: None,
            mouse_in_notify_ui: false,
            popup_hovered: false,
            popover_scroll: 0,
            notify_dock_rect: None,
            notify_popup_rect: None,
            notify_popover_rect: None,
            notify_icon_rects: Vec::with_capacity(8),
            dock_zoom: [DockZoom::default(); MAX_TASKBAR_DOCK_SLOTS],
            measured_height: None,
            reply_item_id: None,
            reply_in_popup: false,
            reply_app_id: String::new(),
            reply_tag: None,
            reply_recipient_label: String::new(),
            retry_drafts: Default::default(),
            widgets: Vec::with_capacity(32),
        };
        s.snap_to_target();
        s
    }

    pub fn taskbar_revealed(&self) -> bool {
        self.taskbar_exposed_dip > 3.0
    }

    /// `true` chỉ khi `Shell_TrayWnd.top` vừa thực sự dịch chuyển trong 140ms gần nhất
    /// (không bao giờ bị kẹt `true` vĩnh viễn khi `rc.bottom > mon.bottom` gây đốt CPU!).
    pub fn taskbar_is_sliding(&self, now: Instant) -> bool {
        self.taskbar_last_move_at
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(140))
    }

    pub fn cursor_in_notify_popover(&self, x: f32, y: f32) -> bool {
        if let Some(p) = self.notify_popover_rect {
            if x >= p.x - 6.0 && x <= p.x + p.w + 6.0 && y >= p.y - 6.0 && y <= p.y + p.h + 10.0 {
                return true;
            }
            if let Some(d) = self.notify_dock_rect {
                let bx = d.x.min(p.x) - 4.0;
                let br = (d.x + d.w).max(p.x + p.w) + 4.0;
                if x >= bx && x <= br && y >= p.y + p.h - 4.0 && y <= d.y + 8.0 {
                    return true;
                }
            }
        }
        false
    }

    /// Kiểm tra chuột có nằm trong vùng tương tác thực của bất kỳ phần tử thông báo nào không
    /// (dock / popover / cầu nối / popup + đệm 5 DIP) để bật/tắt `WS_EX_TRANSPARENT` động giống MuBar.
    pub fn cursor_in_active_notify_area(&self, x: f32, y: f32) -> bool {
        let hit_pad = |r: RectF, pad: f32| {
            x >= r.x - pad && x <= r.x + r.w + pad && y >= r.y - pad && y <= r.y + r.h + pad
        };
        if self.notify_dock_rect.is_some_and(|r| hit_pad(r, 5.0)) {
            return true;
        }
        if self.notify_popover_rect.is_some_and(|r| hit_pad(r, 5.0)) {
            return true;
        }
        if self.notify_popup_rect.is_some_and(|r| hit_pad(r, 4.0)) {
            return true;
        }
        if let (Some(p), Some(d)) = (self.notify_popover_rect, self.notify_dock_rect) {
            let bx = d.x.min(p.x) - 4.0;
            let br = (d.x + d.w).max(p.x + p.w) + 4.0;
            if x >= bx && x <= br && y >= p.y + p.h - 4.0 && y <= d.y + 6.0 {
                return true;
            }
        }
        false
    }

    pub fn is_replying(&self) -> bool {
        self.reply_item_id.is_some()
    }

    /// Xác nhận ô Reply vẫn thực sự hiển thị đúng với thông báo đích (chặn gửi mù nếu ô vừa bị ẩn/thay thế).
    pub fn reply_box_visible(&self) -> bool {
        let Some(id) = self.reply_item_id else {
            return false;
        };
        if self.reply_in_popup {
            self.notify.popup.as_ref().is_some_and(|p| p.item.id == id)
        } else {
            self.notify
                .open_app_items_from(self.popover_scroll, 1)
                .first()
                .is_some_and(|it| it.id == id)
        }
    }

    pub fn start_notify_reply(&mut self, item_id: u64, in_popup: bool) {
        if let Some(it) = self.notify.items.iter().find(|it| it.id == item_id) {
            self.reply_app_id = it.app_id.clone();
            self.reply_tag = it.tag.clone();
            self.reply_recipient_label = if !it.title.is_empty() && it.title.chars().count() <= 24 {
                format!("{} · {}", it.app_name, it.title)
            } else {
                it.app_name.clone()
            };
        } else {
            return;
        }
        self.reply_item_id = Some(item_id);
        self.reply_in_popup = in_popup;
        self.focused_field = Some(FieldId::NotifyReply);
        self.edit_buffer = self.retry_drafts.remove(&item_id).unwrap_or_default();
        self.edit_cursor = self.edit_buffer.chars().count();
        self.edit_select_all = false;
        self.notify.cancel_close_popover();
        self.notify.cancel_hover();
        if in_popup {
            let _ = self.notify.set_popup_paused(true, Instant::now());
        }
        self.recompute_notify_layout();
        self.dirty = true;
    }

    // Chỉ dọn đúng tin đã điền xong. Tin thay thế có ID khác, kể cả khi dùng cùng tag.
    pub fn finish_notify_reply(&mut self, id: u64, text: String, ok: bool) -> bool {
        if !self.notify.items.iter().any(|it| it.id == id) {
            return false;
        }
        if ok {
            self.retry_drafts.remove(&id);
            self.notify.remove_item(id);
            self.recompute_notify_layout();
        } else {
            self.retry_drafts.insert(id, text);
        }
        self.dirty = true;
        ok
    }

    pub fn close_notify_reply(&mut self) -> bool {
        let was_in_popup = self.reply_in_popup;
        let was = self.reply_item_id.take().is_some();
        self.reply_in_popup = false;
        self.reply_app_id.clear();
        self.reply_tag = None;
        self.reply_recipient_label.clear();
        if self.focused_field == Some(FieldId::NotifyReply) {
            self.focused_field = None;
            self.edit_buffer.clear();
            self.edit_cursor = 0;
            self.edit_select_all = false;
        }
        if was {
            if was_in_popup && !self.popup_hovered {
                let _ = self.notify.set_popup_paused(false, Instant::now());
            }
            self.recompute_notify_layout();
            self.dirty = true;
        }
        was
    }

    /// Kiểm tra tọa độ cục bộ (DIP) có rơi vào nút mở Reply `↩` hoặc ô nhập liệu đang hoạt động không
    /// (dùng cho `WM_MOUSEACTIVATE` để Windows cấp focus ngay trên cú click đầu tiên!).
    pub fn hits_interactive_input_at(&self, x: f32, y: f32) -> bool {
        if self.is_interactive() {
            return true;
        }
        self.widgets
            .iter()
            .rev()
            .find(|w| w.rect.contains(x, y))
            .is_some_and(|w| {
                matches!(
                    w.action,
                    WidgetAction::NotifyStartReply(_, _) | WidgetAction::NotifyReplyInputBox
                )
            })
    }

    fn submit_notify_reply(&mut self, auto_enter: bool) -> Vec<UiEffect> {
        let text = self.edit_buffer.trim().to_string();
        let Some(item_id) = self.reply_item_id else {
            return Vec::new();
        };
        if !self.reply_box_visible() {
            // Từ chối gửi nếu ô nhập vừa bị ẩn hoặc đích không còn khớp trên màn hình
            self.finish_notify_reply(item_id, text, false);
            self.close_notify_reply();
            return vec![UiEffect::EndNotifyReply];
        }
        if text.is_empty() {
            self.close_notify_reply();
            return vec![UiEffect::EndNotifyReply];
        }
        // Kết quả nhập được trả về luồng UI qua WM_REPLY_RESULT.
        let item = self
            .notify
            .items
            .iter()
            .find(|it| it.id == item_id)
            .cloned();
        self.close_notify_reply();
        if let Some(it) = item {
            vec![
                UiEffect::EndNotifyReply,
                UiEffect::SendNotifyReply {
                    item_id: it.id,
                    app_id: it.app_id,
                    target_hint: it.target_hint,
                    title_hint: it.title,
                    text,
                    auto_enter,
                    win_id: it.win_notif_id,
                },
            ]
        } else {
            vec![UiEffect::EndNotifyReply]
        }
    }

    pub fn notify_dock_visible(&self) -> bool {
        if !self.config.notify_enabled || !self.notify.has_unread() {
            return false;
        }
        if !self.config.notify_hide_with_taskbar {
            return true;
        }
        self.taskbar_revealed()
            || self.notify.open_app.is_some()
            || (self.reply_item_id.is_some() && !self.reply_in_popup)
    }

    pub fn window_mode(&self) -> WindowMode {
        if self.documents.is_some() || self.quick_note_open || self.show_toast() {
            return WindowMode::TopCenter;
        }
        let now = Instant::now();
        if self.config.notify_enabled
            && (self.notify.has_popup(now)
                || self.notify_dock_visible()
                || self.notify.open_app.is_some()
                || self.reply_item_id.is_some())
        {
            return WindowMode::BottomRight;
        }
        WindowMode::Hidden
    }

    /// Cập nhật tọa độ thời gian thực của `Shell_TrayWnd` để khay logo trượt mượt 1:1 cùng Taskbar.
    /// Trả về `(layout_changed, just_revealed)`.
    pub fn set_taskbar_geometry(
        &mut self,
        geom: Option<crate::system::TaskbarGeometry>,
        dpi: f32,
        cursor_in_popover: bool,
    ) -> (bool, bool) {
        let scale = (dpi / 96.0).max(1.0);
        let prev_exp = self.taskbar_exposed_dip;
        let prev_rev = self.taskbar_revealed();

        let (next_full, next_exp, next_inset) = match geom {
            Some(g) => {
                let full = (g.full_height_px as f32 / scale).clamp(32.0, 96.0);
                let exp = (g.exposed_px as f32 / scale).clamp(0.0, full);
                // Hỗ trợ đủ tới 540 DIP (khớp giới hạn 520 px ở 96 DPI trong system.rs) để không lấn tray!
                let inset = (g.right_inset_px as f32 / scale).clamp(110.0, 540.0);
                (full, exp, inset)
            }
            None => (self.taskbar_full_h_dip, 0.0, self.taskbar_right_inset_dip),
        };

        let exp_changed = (next_exp - prev_exp).abs() > 0.15;
        let changed = exp_changed
            || (next_full - self.taskbar_full_h_dip).abs() > 0.5
            || (next_inset - self.taskbar_right_inset_dip).abs() > 0.5;

        self.taskbar_full_h_dip = next_full;
        self.taskbar_exposed_dip = next_exp;
        self.taskbar_right_inset_dip = next_inset;

        let now = Instant::now();
        if exp_changed {
            self.taskbar_last_move_at = Some(now);
        }

        // Ngay khi Taskbar bắt đầu thu xuống (di chuột ra khỏi Taskbar) và chuột không còn trên popover:
        // hủy hover/popover ngay để khay icon trượt chìm 1:1 theo Taskbar (trừ khi đang gõ Reply!).
        if next_exp < prev_exp - 0.25 && !cursor_in_popover && self.reply_item_id.is_none() {
            self.mouse_in_notify_ui = false;
            self.notify.cancel_hover();
            if self.notify.open_app.is_some() {
                self.notify.open_app = None;
                self.notify.popover_opened_at = None;
                self.notify.close_popover_at = None;
            }
        }

        let next_rev = self.taskbar_revealed();
        let just_revealed = !prev_rev && next_rev;
        if changed {
            self.recompute_notify_layout();
            self.dirty = true;
        }
        (changed, just_revealed)
    }

    fn dock_fade(&self) -> f32 {
        if !self.config.notify_hide_with_taskbar || !self.taskbar_revealed() {
            return if self.config.notify_hide_with_taskbar && self.notify.open_app.is_none() {
                0.0
            } else {
                1.0
            };
        }
        if self.config.reduce_motion {
            return 1.0;
        }
        // Làm mờ cực mượt trong 14 DIP cuối sát cạnh đáy màn hình khi Taskbar thu ẩn / trồi lên
        ((self.taskbar_exposed_dip - 3.0) / 14.0).clamp(0.0, 1.0)
    }

    pub fn push_notification(&mut self, input: NotifyInput) {
        if !self.config.notify_enabled {
            return;
        }
        let now = Instant::now();
        let active_reply = self
            .reply_item_id
            .map(|id| (id, self.reply_app_id.clone(), self.reply_tag.clone()));
        let guard = active_reply
            .as_ref()
            .map(|(id, app, tag)| (*id, app.as_str(), tag.as_deref()));
        let (_, rebound_id) =
            self.notify
                .push_with_reply_guard(input, now, self.config.notify_popup_ms, guard);
        if let Some(new_id) = rebound_id {
            self.reply_item_id = Some(new_id);
        }
        self.retry_drafts
            .retain(|id, _| self.notify.items.iter().any(|it| it.id == *id));
        if self.reply_item_id.is_none() {
            self.popup_hovered = false;
            self.popover_scroll = 0;
        }
        self.recompute_notify_layout();
        self.dirty = true;
    }

    fn update_dock_zoom(&mut self, now: Instant) {
        let enabled = !self.config.reduce_motion
            && (self.taskbar_revealed() || self.config.notify_hide_with_taskbar);
        for (i, zoom) in self.dock_zoom.iter_mut().enumerate() {
            let was_moving = zoom.started.is_some();
            if let Some((_, rect)) = self.notify_icon_rects.get(i).filter(|_| enabled) {
                zoom.update(rect.contains(self.mouse_x, self.mouse_y), now);
            } else {
                *zoom = DockZoom::default();
            }
            self.dirty |= was_moving || zoom.started.is_some();
        }
    }

    pub fn recompute_notify_layout(&mut self) {
        self.notify_icon_rects.clear();
        self.notify_dock_rect = None;
        self.notify_popup_rect = None;
        self.notify_popover_rect = None;

        if !self.config.notify_enabled {
            return;
        }
        let s = self.config.scale.clamp(0.85, 1.25);
        let fs = s * self.config.font_scale.clamp(0.85, 1.35);
        let metrics = NotifyMetrics::new(s, fs);
        // Sát mép phải & mép dưới tối đa (1–1.5 DIP) để tận dụng tối đa không gian đọc chữ
        let right_margin = 1.5 * s;
        let now = Instant::now();
        let on_taskbar = self.taskbar_revealed() || self.config.notify_hide_with_taskbar;

        // 1. Hàng logo chưa đọc trên Taskbar: tối đa 3 nút tròn gọn (tự thu còn 2 nút nếu vùng trống hẹp),
        // kẹp chặt trong chiều cao Taskbar và tránh vùng tray (0 lỗi vượt đáy / lấn tray trên mọi DPI & scale!)
        if self.notify_dock_visible() {
            let avail_w = if on_taskbar {
                (CANVAS_W - self.taskbar_right_inset_dip - 6.0).max(36.0)
            } else {
                CANVAS_W - 16.0
            };
            let max_slots = if on_taskbar {
                if avail_w < 68.0 {
                    1
                } else if avail_w < 104.0 {
                    2
                } else {
                    MAX_TASKBAR_DOCK_SLOTS
                }
            } else {
                MAX_TASKBAR_DOCK_SLOTS
            };
            self.notify.active_dock_slots = max_slots;
            let slots = self.notify.dock_slots(max_slots);
            let n = slots.len();
            if n > 0 {
                let dock_h = if on_taskbar {
                    (36.0 * s).min(self.taskbar_full_h_dip.max(24.0))
                } else {
                    42.0 * s
                };
                let max_icon_v = (dock_h - 4.0).max(20.0);
                let base_icon = if on_taskbar { 30.0 * s } else { 34.0 * s }.min(max_icon_v);
                let gap = if on_taskbar { 6.0 * s } else { 6.5 * s }.min(6.0);
                let pad_x = if on_taskbar { 3.0 * s } else { 6.0 * s }.min(4.0);
                let max_icon_h = if n > 0 {
                    ((avail_w - pad_x * 2.0 - gap * (n.saturating_sub(1) as f32)) / n as f32)
                        .max(18.0)
                } else {
                    base_icon
                };
                let icon_sz = base_icon.min(max_icon_h);
                let dock_w =
                    (n as f32 * icon_sz + (n.saturating_sub(1) as f32) * gap + pad_x * 2.0)
                        .min(avail_w);
                let (dock_x, dock_y) = if on_taskbar {
                    let rx = (CANVAS_W - self.taskbar_right_inset_dip - dock_w).max(6.0);
                    // Bám giữa thanh Shell_TrayWnd khi trượt xuống; khi đầy đủ đảm bảo dock nằm trọn trong [0, CANVAS_H]!
                    let tray_top = CANVAS_H - self.taskbar_exposed_dip;
                    let ry = tray_top + ((self.taskbar_full_h_dip - dock_h) * 0.5).max(0.0);
                    (rx, ry)
                } else {
                    (
                        (CANVAS_W - right_margin - dock_w).max(6.0),
                        (CANVAS_H - 1.5 * s - dock_h).max(12.0),
                    )
                };
                self.notify_dock_rect = Some(RectF {
                    x: dock_x,
                    y: dock_y,
                    w: dock_w,
                    h: dock_h,
                });
                let iy = dock_y + (dock_h - icon_sz) * 0.5;
                for (idx, g) in slots.iter().enumerate() {
                    let ix = dock_x + pad_x + idx as f32 * (icon_sz + gap);
                    self.notify_icon_rects.push((
                        g.app_id.clone(),
                        RectF {
                            x: ix,
                            y: iy,
                            w: icon_sz,
                            h: icon_sz,
                        },
                    ));
                }
            }
        }

        self.update_dock_zoom(now);

        // 2. Popover đọc nội dung tối đa theo từng app/agent (rộng 452 DIP, áp sát đỉnh Taskbar 1 DIP, hỗ trợ cuộn)
        if self.notify.open_app.is_some() {
            // Đưa hàng đang trả lời lên đầu để ô nhập không bị cắt khi có tin mới.
            if let Some(id) = self.reply_item_id.filter(|_| !self.reply_in_popup) {
                if let Some(index) = self
                    .notify
                    .open_app_items_from(0, dynamic_rust::notify_store::MAX_TOTAL_ITEMS)
                    .iter()
                    .position(|it| it.id == id)
                {
                    self.popover_scroll = index;
                }
            }
            let total_open = self.notify.open_app_total();
            if total_open == 0 {
                self.popover_scroll = 0;
            } else if self.popover_scroll >= total_open {
                self.popover_scroll = total_open.saturating_sub(1);
            }
            let open_items = self.notify.open_app_items_from(
                self.popover_scroll,
                dynamic_rust::notify_store::MAX_POPOVER_ITEMS,
            );
            let rows = open_items.len();
            if rows > 0 {
                let pop_w = (452.0 * s).min(CANVAS_W - 6.0);
                let max_lines = if rows <= 2 { 3 } else { 2 };
                let est_cpl = ((pop_w - 30.0 * s) / (6.8 * fs)).floor().max(16.0) as usize;
                let mut content_h = metrics.header + 5.0 * s;
                for it in &open_items {
                    let body = if it.body.is_empty() {
                        it.title.as_str()
                    } else {
                        it.body.as_str()
                    };
                    let nlines = if it.body.is_empty() {
                        0
                    } else {
                        let chars = body.chars().count();
                        chars.div_ceil(est_cpl).clamp(1, max_lines)
                    };
                    let reply_extra = if self.reply_item_id == Some(it.id) {
                        metrics.reply + 6.0 * s
                    } else {
                        0.0
                    };
                    content_h += 14.0 * s
                        + metrics.title
                        + nlines as f32 * metrics.line
                        + if nlines > 0 { 1.8 * s } else { 0.0 }
                        + reply_extra;
                }
                let cap_h = if self.reply_item_id.is_some() {
                    (312.0 * s).min(CANVAS_H - 54.0)
                } else {
                    (278.0 * s).min(CANVAS_H - 58.0)
                };
                let key = self.notify_layout_key(open_items[0].id, rows);
                let pop_h = self
                    .measured_height
                    .filter(|(k, _)| *k == key)
                    .map_or(content_h, |(_, h)| h)
                    .min(cap_h);
                let pop_x = if let Some(d) = self.notify_dock_rect {
                    (d.x + d.w - pop_w).clamp(4.0, CANVAS_W - pop_w - 1.5 * s)
                } else {
                    (CANVAS_W - right_margin - pop_w).max(4.0)
                };
                // Neo áp sát đỉnh thanh Taskbar đầy đủ (chỉ cách 1 DIP) để Popover sát mép dưới tối đa
                // mà vẫn KHÔNG bị tụt mất khỏi con trỏ khi Windows Auto-Hide thu Taskbar lúc đang đọc!
                let pop_y = if on_taskbar {
                    (CANVAS_H - self.taskbar_full_h_dip - 1.0 * s - pop_h).max(6.0)
                } else if let Some(d) = self.notify_dock_rect {
                    (d.y - 2.0 * s - pop_h).max(6.0)
                } else {
                    (CANVAS_H - 1.0 * s - pop_h).max(6.0)
                };
                self.notify_popover_rect = Some(RectF {
                    x: pop_x,
                    y: pop_y,
                    w: pop_w,
                    h: pop_h,
                });
            }
        } else if self.notify.has_popup(now) {
            // Khi mở rộng chỉ thay đổi cạnh trên.
            let pw = (380.0 * s).min(CANVAS_W - 6.0);
            let replying_here = self.reply_in_popup
                && self
                    .notify
                    .popup
                    .as_ref()
                    .is_some_and(|p| Some(p.item.id) == self.reply_item_id);
            let Some(popup) = &self.notify.popup else {
                return;
            };
            let key = self.notify_layout_key(popup.item.id, 0);
            let ph = self
                .measured_height
                .filter(|(k, _)| *k == key)
                .map(|(_, h)| h)
                .unwrap_or_else(|| {
                    let sub = if popup.item.body.is_empty() {
                        &popup.item.title
                    } else {
                        &popup.item.body
                    };
                    let est_cpl = ((pw - 57.0 * s) / (6.7 * fs)).floor().max(16.0) as usize;
                    let lines = if self.popup_hovered {
                        sub.chars().count().div_ceil(est_cpl).clamp(1, 3)
                    } else {
                        1
                    };
                    metrics.popup_height(lines, replying_here, s)
                });
            let px = (CANVAS_W - 1.0 * s - pw).max(2.0);
            let py = if self.taskbar_exposed_dip > 3.0 {
                (CANVAS_H - self.taskbar_exposed_dip - 1.0 * s - ph).max(6.0)
            } else if let Some(d) = self.notify_dock_rect {
                (d.y - 2.0 * s - ph).max(6.0)
            } else {
                (CANVAS_H - 0.5 * s - ph).max(6.0)
            };
            self.notify_popup_rect = Some(RectF {
                x: px,
                y: py,
                w: pw,
                h: ph,
            });
        }
    }

    #[cfg(test)]
    pub fn active_notify_rects(&self) -> Vec<RectF> {
        let mut out = Vec::with_capacity(4);
        let pad = 12.0;
        let expand = |r: RectF, extend_bottom: bool| -> Option<RectF> {
            let x = (r.x - pad).max(0.0);
            let y = (r.y - pad).max(0.0);
            let right = (r.x + r.w + pad).min(CANVAS_W);
            let bottom = if extend_bottom {
                CANVAS_H
            } else {
                (r.y + r.h + pad).min(CANVAS_H)
            };
            if right > x + 1.0 && bottom > y + 1.0 {
                Some(RectF {
                    x,
                    y,
                    w: right - x,
                    h: bottom - y,
                })
            } else {
                None
            }
        };
        if let Some(d) = self.notify_dock_rect {
            if let Some(r) = expand(d, true) {
                out.push(r);
            }
        }
        if let Some(p) = self.notify_popover_rect {
            if let Some(r) = expand(p, false) {
                out.push(r);
            }
            if let Some(d) = self.notify_dock_rect {
                let bx = d.x.min(p.x).max(0.0);
                let br = (d.x + d.w).max(p.x + p.w).min(CANVAS_W);
                let by = (p.y + p.h - 2.0).max(0.0);
                let bh = (d.y - by + 4.0).clamp(4.0, (CANVAS_H - by).max(1.0));
                if br > bx + 1.0 && bh > 1.0 {
                    out.push(RectF {
                        x: bx,
                        y: by,
                        w: br - bx,
                        h: bh,
                    });
                }
            }
        }
        if let Some(t) = self.notify_popup_rect {
            if let Some(r) = expand(t, false) {
                out.push(r);
            }
        }
        out
    }

    #[cfg(test)]
    pub fn is_idle_hidden(&self) -> bool {
        self.window_mode() == WindowMode::Hidden
    }

    pub fn show_toast(&self) -> bool {
        self.documents.is_none()
            && !self.quick_note_open
            && self
                .toast
                .as_ref()
                .is_some_and(|(_, until)| Instant::now() < *until)
    }

    pub fn is_interactive(&self) -> bool {
        self.documents.is_some() || self.quick_note_open || self.reply_item_id.is_some()
    }

    pub fn show_toast_hud(&mut self, kind: ToastKind) {
        self.toast = Some((kind, Instant::now() + Duration::from_millis(1800)));
        self.dirty = true;
    }

    pub fn open_documents(&mut self, query: String) {
        self.close_notify_reply();
        self.quick_note_open = false;
        self.focused_field = Some(FieldId::DocumentQuery);
        self.edit_select_all = !query.is_empty();
        self.edit_cursor = query.chars().count();
        self.edit_buffer = query;
        self.documents = Some(crate::documents::Panel {
            opened: Some(Instant::now()),
            reduced: self.config.reduce_motion,
            ..Default::default()
        });
        self.widgets.clear();
        self.dirty = true;
    }

    pub fn open_quick_note(&mut self) {
        self.close_notify_reply();
        self.documents = None;
        self.quick_note_open = true;
        self.quick_note_error = None;
        self.focused_field = Some(FieldId::QuickCapture);
        self.edit_buffer.clear();
        self.edit_cursor = 0;
        self.edit_select_all = false;
        self.widgets.clear();
        self.dirty = true;
    }

    pub fn close_quick_note(&mut self) {
        self.quick_note_open = false;
        self.quick_note_error = None;
        if self.focused_field == Some(FieldId::QuickCapture) {
            self.focused_field = None;
            self.edit_buffer.clear();
            self.edit_cursor = 0;
            self.edit_select_all = false;
        }
        self.widgets.clear();
        self.dirty = true;
    }

    pub fn on_quick_note_saved(&mut self) {
        self.close_quick_note();
        self.show_toast_hud(ToastKind::NoteSaved);
    }

    pub fn on_quick_note_save_error(&mut self, err: String) {
        // Giữ nguyên khung Quick Note + nội dung đang gõ để người dùng thử lại hoặc sao chép!
        self.quick_note_open = true;
        self.focused_field = Some(FieldId::QuickCapture);
        self.quick_note_error = Some(err);
        self.dirty = true;
    }

    pub fn scroll_popover(&mut self, delta: i32) {
        if self.notify.open_app.is_none() || delta == 0 || self.is_replying() {
            return;
        }
        let total = self.notify.open_app_total();
        if total <= 1 {
            self.popover_scroll = 0;
            return;
        }
        let next = (self.popover_scroll as i32 + delta).clamp(0, (total - 1) as i32) as usize;
        if next != self.popover_scroll {
            self.popover_scroll = next;
            self.recompute_notify_layout();
            self.dirty = true;
        }
    }

    fn notify_layout_key(&self, first_id: u64, rows: usize) -> NotifyLayoutKey {
        NotifyLayoutKey {
            first_id,
            rows,
            replying: self.reply_item_id,
            expanded: rows == 0 && self.popup_hovered,
            scale: self.config.scale,
            font_scale: self.config.font_scale,
        }
    }

    fn body_weight(&self) -> u16 {
        self.config.font_weight.clamp(350, 700)
    }

    pub fn move_document(&mut self, delta: i32) {
        if let Some(p) = self.documents.as_mut() {
            if p.hits.is_empty() {
                return;
            }
            if p.browsing {
                p.selected = (p.selected as i32 + delta).clamp(0, p.hits.len() as i32 - 1) as usize;
            }
            p.browsing = true;
            p.preview = None;
            self.dirty = true;
        }
    }

    fn document_aux(&self, index: usize, folder: bool) -> Vec<UiEffect> {
        let Some(hit) = self
            .documents
            .as_ref()
            .filter(|p| !p.stale)
            .and_then(|p| p.hits.get(index))
        else {
            return vec![];
        };
        if folder {
            vec![UiEffect::RevealDocument(hit.path.clone())]
        } else {
            vec![UiEffect::CopyText(hit.path.to_string_lossy().into_owned())]
        }
    }

    fn open_document(&self, index: usize) -> Vec<UiEffect> {
        self.documents
            .as_ref()
            .filter(|p| !p.stale && p.query == self.edit_buffer.trim())
            .and_then(|p| p.hits.get(index))
            .map(|hit| vec![UiEffect::OpenDocument(hit.path.clone())])
            .unwrap_or_default()
    }

    pub fn target_size(&self) -> (f32, f32, f32) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let fs = self.config.font_scale.clamp(0.85, 1.35);
        if let Some(panel) = &self.documents {
            let w = (456.0 * s).min(CANVAS_W - 16.0);
            let has_extra = panel.preview.is_some() || !panel.error.is_empty();
            let max_hits: usize = if has_extra && s * fs > 1.25 { 3 } else { 4 };
            let preview_h = if has_extra {
                (16.0 * fs.max(s) * 3.0) + 12.0 * s
            } else {
                0.0
            };
            let h = if has_extra {
                114.0 * s + 50.0 * s * panel.hits.len().min(max_hits) as f32 + preview_h
            } else {
                (116.0 + 50.0 * panel.hits.len().clamp(1, 4) as f32) * s
            };
            (w, h.min(CANVAS_H - 16.0), 22.0 * s)
        } else if self.quick_note_open {
            let w = (456.0 * s).min(CANVAS_W - 16.0);
            let h = if self.quick_note_error.is_some() {
                118.0 * s
            } else {
                96.0 * s
            };
            (w, h.min(CANVAS_H - 24.0), 22.0 * s)
        } else if self.toast.is_some() {
            (
                (256.0 * s).min(CANVAS_W - 16.0),
                (44.0 * s).min(CANVAS_H - 24.0),
                22.0 * s,
            )
        } else {
            (256.0 * s, 44.0 * s, 22.0 * s)
        }
    }

    fn capsule_y(&self, h: f32) -> f32 {
        if self.dock_bottom && self.documents.is_none() && !self.quick_note_open {
            (CANVAS_H - h - TOP_PAD).max(TOP_PAD)
        } else {
            TOP_PAD
        }
    }

    pub fn snap_to_target(&mut self) {
        let (tw, th, tr) = self.target_size();
        let tx = (CANVAS_W - tw) * 0.5;
        self.cur_w = tw;
        self.cur_h = th;
        self.cur_r = tr;
        self.cur_x = tx;
        self.capsule_rect = RectF {
            x: tx,
            y: self.capsule_y(th),
            w: tw,
            h: th,
        };
    }

    fn is_spring_moving(&self) -> bool {
        let (tw, th, tr) = self.target_size();
        let tx = (CANVAS_W - tw) * 0.5;
        (self.cur_w - tw).abs() > 0.35
            || (self.cur_h - th).abs() > 0.35
            || (self.cur_r - tr).abs() > 0.25
            || (self.cur_x - tx).abs() > 0.35
    }

    fn documents_animating(&self) -> bool {
        self.documents.as_ref().is_some_and(|p| {
            p.opened.is_some_and(|t| t.elapsed().as_millis() < 180)
                || (!p.reduced
                    && (p.arrived.is_some_and(|t| t.elapsed().as_millis() < 260)
                        || p.opening.is_some()))
        })
    }

    /// Chu kỳ ngủ chính xác (microseconds) giữa các khung hình hoạt ảnh để đạt mượt đúng Hz
    /// mà tuyệt đối không spin-loop đốt CPU.
    pub fn frame_interval_us(&self, monitor_hz: u32) -> Option<u64> {
        let now = Instant::now();
        let full_hz_us = 1_000_000 / monitor_hz.clamp(60, 144) as u64;
        match self.window_mode() {
            WindowMode::Hidden => None,
            WindowMode::TopCenter => {
                if self.documents_animating() || self.is_spring_moving() {
                    Some(full_hz_us)
                } else {
                    None
                }
            }
            WindowMode::BottomRight => {
                if self.notify.is_fast_animating(now)
                    || self.taskbar_is_sliding(now)
                    || self.dock_zoom.iter().any(|zoom| zoom.started.is_some())
                {
                    Some(full_hz_us)
                } else if self.notify.is_animating(now) {
                    // Popup đang chạy thanh tiến độ: cập nhật ở 30Hz (giảm 4× tải GPU/CPU); khi pause đạt 0Hz!
                    Some(33_333)
                } else {
                    None
                }
            }
        }
    }

    pub fn is_animating(&self) -> bool {
        self.frame_interval_us(60).is_some()
    }

    /// Thời gian ngủ chính xác (microseconds) tới sự kiện kế tiếp (hết popup, hết hover delay, đóng popover hoặc nháy caret).
    pub fn next_deadline_us(&self) -> Option<u64> {
        let now = Instant::now();
        match self.window_mode() {
            WindowMode::Hidden => self
                .notify
                .next_deadline_us(now, self.config.notify_hover_delay_ms),
            WindowMode::TopCenter => {
                if self.focused_field.is_some() {
                    let ms_in_half = (SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis()
                        % 500) as u64;
                    let rem_ms = 500u64.saturating_sub(ms_in_half).max(16);
                    return Some(rem_ms * 1000);
                }
                if let Some((_, until)) = self.toast {
                    return Some(if until <= now {
                        0
                    } else {
                        until.duration_since(now).as_micros() as u64
                    });
                }
                None
            }
            WindowMode::BottomRight => {
                if self.focused_field == Some(FieldId::NotifyReply) {
                    let ms_in_half = (SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis()
                        % 500) as u64;
                    let rem_ms = 500u64.saturating_sub(ms_in_half).max(16);
                    let caret_us = rem_ms * 1000;
                    return match self
                        .notify
                        .next_deadline_us(now, self.config.notify_hover_delay_ms)
                    {
                        Some(n) => Some(n.min(caret_us)),
                        None => Some(caret_us),
                    };
                }
                self.notify
                    .next_deadline_us(now, self.config.notify_hover_delay_ms)
            }
        }
    }

    pub fn tick(&mut self, dt: f32) {
        let now = Instant::now();
        if let Some((_, until)) = self.toast {
            if now >= until {
                self.toast = None;
                self.dirty = true;
            }
        }
        // Đóng băng thanh đếm ngược popup khi rê chuột đọc hoặc đang gõ Reply trực tiếp
        let want_pause =
            self.popup_hovered || (self.reply_in_popup && self.reply_item_id.is_some());
        if self.notify.set_popup_paused(want_pause, now) {
            self.dirty = true;
        }
        if self.notify.tick(now, self.config.notify_hover_delay_ms) {
            if self.notify.popup.is_none() {
                self.popup_hovered = false;
            }
            self.recompute_notify_layout();
            self.dirty = true;
        }
        match self.window_mode() {
            WindowMode::Hidden => return,
            WindowMode::BottomRight => {
                self.recompute_notify_layout();
                if self.notify.is_animating(now)
                    || self.taskbar_is_sliding(now)
                    || self.focused_field == Some(FieldId::NotifyReply)
                {
                    self.dirty = true;
                }
                return;
            }
            WindowMode::TopCenter => {}
        }
        if self.focused_field.is_some() {
            self.dirty = true;
        }

        let (tw, th, tr) = self.target_size();
        let tx = (CANVAS_W - tw) * 0.5;
        if self.config.reduce_motion || self.documents.as_ref().is_some_and(|p| p.reduced) {
            self.cur_w = tw;
            self.cur_h = th;
            self.cur_r = tr;
            self.cur_x = tx;
        } else {
            let alpha = 1.0 - (-18.0 * dt.clamp(0.001, 0.05)).exp();
            self.cur_w += (tw - self.cur_w) * alpha;
            self.cur_h += (th - self.cur_h) * alpha;
            self.cur_r += (tr - self.cur_r) * alpha;
            self.cur_x += (tx - self.cur_x) * alpha;
            if (self.cur_w - tw).abs() < 0.35 {
                self.cur_w = tw;
            }
            if (self.cur_h - th).abs() < 0.35 {
                self.cur_h = th;
            }
            if (self.cur_r - tr).abs() < 0.25 {
                self.cur_r = tr;
            }
            if (self.cur_x - tx).abs() < 0.35 {
                self.cur_x = tx;
            }
        }
        self.capsule_rect = RectF {
            x: self.cur_x,
            y: self.capsule_y(self.cur_h),
            w: self.cur_w,
            h: self.cur_h,
        };
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) -> Vec<UiEffect> {
        if let Some(p) = self.documents.as_mut() {
            if p.pressed
                .as_ref()
                .is_some_and(|(_, sx, sy)| (x - sx).hypot(y - sy) > 6.0)
            {
                let (path, _, _) = p.pressed.take().unwrap();
                p.dragging = true;
                return vec![UiEffect::StartFileDragOut(
                    path.to_string_lossy().into_owned(),
                )];
            }
        }
        let prev_hov = self
            .widgets
            .iter()
            .rposition(|w| w.rect.contains(self.mouse_x, self.mouse_y));
        self.mouse_x = x;
        self.mouse_y = y;

        if self.window_mode() == WindowMode::BottomRight {
            let now = Instant::now();
            self.update_dock_zoom(now);
            let in_popup = self.notify_popup_rect.is_some_and(|r| r.contains(x, y));
            if in_popup != self.popup_hovered {
                self.popup_hovered = in_popup;
                let want_pause = in_popup || (self.reply_in_popup && self.reply_item_id.is_some());
                self.notify.set_popup_paused(want_pause, now);
                self.recompute_notify_layout();
                self.dirty = true;
            }
            if let Some((app_id, _)) = self
                .notify_icon_rects
                .iter()
                .find(|(_, r)| r.contains(x, y))
                .cloned()
            {
                self.mouse_in_notify_ui = true;
                self.notify.cancel_close_popover();
                if self.notify.begin_hover(&app_id, now) {
                    self.dirty = true;
                }
            } else {
                let in_popover = self.notify_popover_rect.is_some_and(|r| r.contains(x, y));
                let in_bridge = match (self.notify_popover_rect, self.notify_dock_rect) {
                    (Some(p), Some(d)) => {
                        let bx = d.x.min(p.x);
                        let br = (d.x + d.w).max(p.x + p.w);
                        x >= bx && x <= br && y >= p.y + p.h - 2.0 && y <= d.y + 2.0
                    }
                    _ => false,
                };
                let in_dock = self.notify_dock_rect.is_some_and(|r| r.contains(x, y));
                if in_popover || in_bridge {
                    self.mouse_in_notify_ui = true;
                    if self.notify.cancel_hover() {
                        self.dirty = true;
                    }
                    self.notify.cancel_close_popover();
                } else if in_dock || in_popup {
                    self.mouse_in_notify_ui = true;
                    if self.notify.cancel_hover() {
                        self.dirty = true;
                    }
                } else {
                    self.mouse_in_notify_ui = false;
                    if self.notify.cancel_hover() {
                        self.dirty = true;
                    }
                    self.notify.schedule_close_popover(now);
                }
            }
        }

        let next_hov = self.widgets.iter().rposition(|w| w.rect.contains(x, y));
        if next_hov != prev_hov {
            self.dirty = true;
        }
        Vec::new()
    }

    pub fn on_mouse_leave(&mut self) {
        self.mouse_x = -1000.0;
        self.mouse_y = -1000.0;
        self.mouse_in_notify_ui = false;
        let now = Instant::now();
        self.update_dock_zoom(now);
        let unhovered_popup = self.popup_hovered;
        if self.popup_hovered {
            self.popup_hovered = false;
            if !(self.reply_in_popup && self.reply_item_id.is_some()) {
                let _ = self.notify.set_popup_paused(false, now);
            }
        }
        let changed = self.notify.cancel_hover();
        if self.reply_item_id.is_none() {
            self.notify.schedule_close_popover(now);
        }
        if changed || unhovered_popup || self.window_mode() == WindowMode::BottomRight {
            self.recompute_notify_layout();
            self.dirty = true;
        }
    }

    pub fn on_right_click(&mut self, x: f32, y: f32) -> bool {
        if self.window_mode() == WindowMode::BottomRight
            && self.notify_popup_rect.is_some_and(|r| r.contains(x, y))
            && self.notify.fade_out_popup(Instant::now())
        {
            self.recompute_notify_layout();
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn on_mouse_down(&mut self, x: f32, y: f32) -> Vec<UiEffect> {
        self.mouse_x = x;
        self.mouse_y = y;
        let clicked = self
            .widgets
            .iter()
            .rev()
            .find(|w| w.rect.contains(x, y))
            .map(|w| w.action.clone());

        if let Some(p) = self.documents.as_mut() {
            let mut effects = Vec::new();
            match clicked {
                Some(WidgetAction::DocumentHelp(install)) => {
                    effects.push(UiEffect::DocumentHelp(install));
                }
                Some(WidgetAction::DocumentFilter(i)) => {
                    self.config.document_filter = crate::documents::FILTERS[i].0.into();
                    effects.push(UiEffect::SaveConfig);
                    self.dirty = true;
                }
                Some(WidgetAction::OpenDocument(i)) => {
                    if !p.stale {
                        if let Some(h) = p.hits.get(i) {
                            p.selected = i;
                            p.browsing = true;
                            p.pressed = Some((h.path.clone(), x, y));
                        }
                    }
                }
                Some(WidgetAction::DocumentFolder(i)) => {
                    effects.extend(self.document_aux(i, true));
                }
                Some(WidgetAction::DocumentCopy(i)) => {
                    effects.extend(self.document_aux(i, false));
                }
                Some(WidgetAction::CloseDocuments) => {
                    effects.push(UiEffect::CloseDocuments(true));
                }
                _ => {
                    p.browsing = false;
                    p.preview = None;
                    self.dirty = true;
                }
            }
            return effects;
        }

        if self.quick_note_open {
            return match clicked {
                Some(WidgetAction::SubmitQuickNote) => self.submit_quick_note(),
                Some(WidgetAction::OpenNotesFile) => vec![UiEffect::OpenNotesFile],
                Some(WidgetAction::CloseQuickNote) => vec![UiEffect::CloseQuickNote],
                _ => Vec::new(),
            };
        }

        if self.window_mode() == WindowMode::BottomRight {
            match clicked {
                Some(WidgetAction::NotifyIcon(app_id)) => {
                    let closed_reply = self.close_notify_reply();
                    self.popover_scroll = 0;
                    self.notify.toggle_open_app(&app_id);
                    self.recompute_notify_layout();
                    self.dirty = true;
                    return if closed_reply {
                        vec![UiEffect::EndNotifyReply]
                    } else {
                        Vec::new()
                    };
                }
                Some(WidgetAction::NotifyStartReply(id, in_popup)) => {
                    if self.reply_item_id == Some(id) {
                        self.close_notify_reply();
                        return vec![UiEffect::EndNotifyReply];
                    }
                    self.start_notify_reply(id, in_popup);
                    return vec![UiEffect::StartNotifyReply];
                }
                Some(WidgetAction::NotifyReplyInputBox) => {
                    return Vec::new();
                }
                Some(WidgetAction::NotifySubmitReply(auto_enter)) => {
                    return self.submit_notify_reply(auto_enter);
                }
                Some(WidgetAction::NotifyDismissPopup) => {
                    let closed_reply = self.close_notify_reply();
                    self.popup_hovered = false;
                    self.notify.fade_out_popup(Instant::now());
                    self.recompute_notify_layout();
                    self.dirty = true;
                    return if closed_reply {
                        vec![UiEffect::EndNotifyReply]
                    } else {
                        Vec::new()
                    };
                }
                Some(WidgetAction::NotifyOpenItem(id)) => {
                    let closed_reply = self.close_notify_reply();
                    if let Some(removed) = self.notify.remove_item(id) {
                        self.recompute_notify_layout();
                        self.dirty = true;
                        let mut eff = Vec::with_capacity(2);
                        if closed_reply {
                            eff.push(UiEffect::EndNotifyReply);
                        }
                        eff.push(UiEffect::FocusAndDismissWinNotif {
                            app_id: removed.app_id,
                            target_hint: removed.target_hint,
                            title_hint: removed.title,
                            win_id: removed.win_notif_id,
                        });
                        return eff;
                    }
                }
                Some(WidgetAction::NotifyDismissItem(id)) => {
                    let closed_reply = if self.reply_item_id == Some(id) {
                        self.close_notify_reply()
                    } else {
                        false
                    };
                    if let Some(removed) = self.notify.remove_item(id) {
                        self.recompute_notify_layout();
                        self.dirty = true;
                        let mut eff = Vec::with_capacity(2);
                        if closed_reply {
                            eff.push(UiEffect::EndNotifyReply);
                        }
                        if let Some(wid) = removed.win_notif_id {
                            eff.push(UiEffect::DismissWinNotifs(vec![wid]));
                        }
                        return eff;
                    }
                }
                Some(WidgetAction::NotifyClearApp(app_id)) => {
                    let closed_reply = self.close_notify_reply();
                    let wids = self.notify.clear_app(&app_id);
                    self.recompute_notify_layout();
                    self.dirty = true;
                    let mut eff = Vec::with_capacity(2);
                    if closed_reply {
                        eff.push(UiEffect::EndNotifyReply);
                    }
                    if !wids.is_empty() {
                        eff.push(UiEffect::DismissWinNotifs(wids));
                    }
                    return eff;
                }
                _ => {}
            }
        }

        Vec::new()
    }

    pub fn on_mouse_up(&mut self) -> Vec<UiEffect> {
        if let Some(p) = self.documents.as_mut() {
            if let Some((path, _, _)) = p.pressed.take() {
                if !p.stale && p.hits.get(p.selected).is_some_and(|h| h.path == path) {
                    return vec![UiEffect::OpenDocument(path)];
                }
            }
        }
        Vec::new()
    }

    pub fn on_wheel(&mut self, delta: i32) {
        if delta == 0 {
            return;
        }
        if self.documents.is_some() {
            self.move_document(if delta < 0 { 1 } else { -1 });
        } else if self.window_mode() == WindowMode::BottomRight && self.notify.open_app.is_some() {
            self.scroll_popover(if delta < 0 { 1 } else { -1 });
        }
    }

    fn submit_quick_note(&mut self) -> Vec<UiEffect> {
        let raw = self.edit_buffer.trim().to_string();
        if raw.is_empty() {
            self.close_quick_note();
            vec![UiEffect::CloseQuickNote]
        } else {
            // CHỈ đóng panel & bật NoteSaved sau khi win_app ghi file thành công (chống mất ghi chú khi lỗi ổ đĩa/đường dẫn!)
            self.quick_note_error = None;
            vec![UiEffect::SaveQuickNote(raw)]
        }
    }

    fn edit_byte_offset(&self, char_idx: usize) -> usize {
        self.edit_buffer
            .char_indices()
            .nth(char_idx)
            .map_or(self.edit_buffer.len(), |(b, _)| b)
    }

    /// Di chuyển con trỏ hoặc xóa ký tự phía trước/sau trong ô nhập liệu (`Left`, `Right`, `Home`, `End`, `Delete`).
    pub fn on_edit_nav(&mut self, vk: u32, ctrl: bool) -> bool {
        if self.focused_field.is_none() {
            return false;
        }
        let len = self.edit_buffer.chars().count();
        self.edit_cursor = self.edit_cursor.min(len);
        match vk {
            0x25 => {
                // VK_LEFT
                if self.edit_select_all {
                    self.edit_select_all = false;
                    self.edit_cursor = 0;
                } else if ctrl {
                    let chars: Vec<char> = self.edit_buffer.chars().collect();
                    let mut c = self.edit_cursor;
                    while c > 0 && chars[c - 1].is_whitespace() {
                        c -= 1;
                    }
                    while c > 0 && !chars[c - 1].is_whitespace() {
                        c -= 1;
                    }
                    self.edit_cursor = c;
                } else {
                    self.edit_cursor = self.edit_cursor.saturating_sub(1);
                }
            }
            0x27 => {
                // VK_RIGHT
                if self.edit_select_all {
                    self.edit_select_all = false;
                    self.edit_cursor = len;
                } else if ctrl {
                    let chars: Vec<char> = self.edit_buffer.chars().collect();
                    let mut c = self.edit_cursor;
                    while c < len && !chars[c].is_whitespace() {
                        c += 1;
                    }
                    while c < len && chars[c].is_whitespace() {
                        c += 1;
                    }
                    self.edit_cursor = c;
                } else {
                    self.edit_cursor = (self.edit_cursor + 1).min(len);
                }
            }
            0x24 => {
                // VK_HOME
                self.edit_select_all = false;
                self.edit_cursor = 0;
            }
            0x23 => {
                // VK_END
                self.edit_select_all = false;
                self.edit_cursor = len;
            }
            0x2E => {
                // VK_DELETE
                if self.edit_select_all {
                    self.edit_buffer.clear();
                    self.edit_cursor = 0;
                    self.edit_select_all = false;
                } else if self.edit_cursor < len {
                    let b0 = self.edit_byte_offset(self.edit_cursor);
                    let b1 = self.edit_byte_offset(self.edit_cursor + 1);
                    self.edit_buffer.replace_range(b0..b1, "");
                }
            }
            _ => return false,
        }
        if let Some(p) = self.documents.as_mut() {
            p.browsing = false;
            p.preview = None;
        }
        self.dirty = true;
        true
    }

    pub fn on_char(&mut self, ch: char) -> Vec<UiEffect> {
        let Some(field) = self.focused_field else {
            return Vec::new();
        };
        if field == FieldId::DocumentQuery {
            let p = self.documents.as_mut().unwrap();
            match ch {
                '\x1b' => return vec![UiEffect::CloseDocuments(true)],
                '\x03' | '\n' => {
                    let i = p.selected;
                    return self.document_aux(i, ch == '\n');
                }
                '\r' => {
                    let i = p.selected;
                    return self.open_document(i);
                }
                '\t' => {
                    p.browsing = !p.browsing && !p.hits.is_empty();
                    p.preview = None;
                    self.dirty = true;
                    return Vec::new();
                }
                ' ' if p.browsing => {
                    p.preview = if p.preview.is_some() {
                        None
                    } else {
                        Some(String::new())
                    };
                    self.dirty = true;
                    return Vec::new();
                }
                _ => {
                    p.browsing = false;
                    p.preview = None;
                }
            }
        } else if field == FieldId::NotifyReply {
            // Mặc định an toàn: Enter (\r) = mở cửa sổ + điền tin (KHÔNG tự gửi); Ctrl+Enter (\n) = điền + gửi ngay; Esc = hủy
            if ch == '\r' {
                return self.submit_notify_reply(false);
            }
            if ch == '\n' {
                return self.submit_notify_reply(true);
            }
            if ch == '\x1b' {
                self.close_notify_reply();
                return vec![UiEffect::EndNotifyReply];
            }
        } else {
            // QuickCapture
            if ch == '\r' || ch == '\n' {
                return self.submit_quick_note();
            }
            if ch == '\x1b' {
                self.close_quick_note();
                return vec![UiEffect::CloseQuickNote];
            }
        }

        if ch == '\x01' {
            self.edit_select_all = !self.edit_buffer.is_empty();
            self.edit_cursor = self.edit_buffer.chars().count();
            self.dirty = true;
            return Vec::new();
        }
        if ch == '\x03' {
            // Ctrl+C trong QuickCapture / NotifyReply (DocumentQuery đã xử lý chép đường dẫn ở trên)
            if !self.edit_buffer.is_empty() {
                return vec![UiEffect::CopyText(self.edit_buffer.clone())];
            }
            return Vec::new();
        }
        if ch == '\x18' {
            // Ctrl+X: cắt toàn bộ chuỗi khi đang chọn tất cả (hoặc cả ô)
            if !self.edit_buffer.is_empty() {
                let cut = std::mem::take(&mut self.edit_buffer);
                self.edit_cursor = 0;
                self.edit_select_all = false;
                self.dirty = true;
                return vec![UiEffect::CopyText(cut)];
            }
            return Vec::new();
        }
        if ch == '\x16' {
            return vec![UiEffect::PasteIntoFocusedField];
        }
        if ch == '\x08' {
            if self.edit_select_all {
                self.edit_buffer.clear();
                self.edit_cursor = 0;
                self.edit_select_all = false;
            } else {
                let len = self.edit_buffer.chars().count();
                let cur = self.edit_cursor.min(len);
                if cur > 0 {
                    let b0 = self.edit_byte_offset(cur - 1);
                    let b1 = self.edit_byte_offset(cur);
                    self.edit_buffer.replace_range(b0..b1, "");
                    self.edit_cursor = cur - 1;
                }
            }
            self.dirty = true;
            return Vec::new();
        }
        if ch == '\x7f' {
            if self.edit_select_all {
                self.edit_buffer.clear();
                self.edit_cursor = 0;
                self.edit_select_all = false;
            } else {
                let chars: Vec<char> = self.edit_buffer.chars().collect();
                let cur = self.edit_cursor.min(chars.len());
                let mut prev = cur;
                while prev > 0 && chars[prev - 1].is_whitespace() {
                    prev -= 1;
                }
                while prev > 0 && !chars[prev - 1].is_whitespace() {
                    prev -= 1;
                }
                if prev < cur {
                    let b0 = self.edit_byte_offset(prev);
                    let b1 = self.edit_byte_offset(cur);
                    self.edit_buffer.replace_range(b0..b1, "");
                    self.edit_cursor = prev;
                }
            }
            self.dirty = true;
            return Vec::new();
        }
        if ch.is_control() {
            return Vec::new();
        }
        let cur_chars = if self.edit_select_all {
            0
        } else {
            self.edit_buffer.chars().count()
        };
        if cur_chars < 160 {
            if self.edit_select_all {
                self.edit_buffer.clear();
                self.edit_cursor = 0;
                self.edit_select_all = false;
            }
            let len = self.edit_buffer.chars().count();
            let cur = self.edit_cursor.min(len);
            let b = self.edit_byte_offset(cur);
            self.edit_buffer.insert(b, ch);
            self.edit_cursor = cur + 1;
            self.quick_note_error = None;
            self.dirty = true;
        }
        Vec::new()
    }

    pub fn paste_into_focused_field(&mut self, text: &str) {
        if self.focused_field.is_none() {
            return;
        }
        if self.edit_select_all {
            self.edit_buffer.clear();
            self.edit_cursor = 0;
            self.edit_select_all = false;
        }
        let cleaned = text.replace(['\r', '\n'], " ");
        let mut len = self.edit_buffer.chars().count();
        let mut cur = self.edit_cursor.min(len);
        for ch in cleaned.chars() {
            if ch.is_control() {
                continue;
            }
            if len >= 160 {
                break;
            }
            let b = self.edit_byte_offset(cur);
            self.edit_buffer.insert(b, ch);
            cur += 1;
            len += 1;
        }
        self.edit_cursor = cur;
        self.dirty = true;
    }

    fn palette() -> Palette {
        Palette {
            control_bg: Rgba::u8(13, 21, 34, 0.96),
            control_hover: Rgba::u8(48, 57, 72, 0.94),
            card_border: Rgba::u8(86, 100, 118, 0.64),
            text_primary: Rgba::u8(244, 247, 251, 1.0),
            text_secondary: Rgba::u8(183, 199, 218, 1.0),
        }
    }

    pub fn render(&mut self, r: &mut NativeRenderer) {
        self.widgets.clear();
        let accent = Rgba::from_hex(&self.config.accent_color, 1.0);
        let crisp = self.config.font_sharpness == "crisp";
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35) * self.config.scale.clamp(0.85, 1.25);

        r.begin_frame(&self.config.font_sharpness);

        if self.window_mode() == WindowMode::BottomRight {
            self.recompute_notify_layout();
            if self.notify_popover_rect.is_none() && self.notify_popup_rect.is_none() {
                r.hide_backdrop();
            }
            self.draw_notify_layer(r, &family, fscale, crisp);
            r.end_frame();
            self.dirty = false;
            return;
        }

        r.set_root_transform(0.0, 0.0, 1.0);
        let rect = self.capsule_rect;
        r.draw_capsule(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            self.cur_r,
            self.config.glass_opacity,
        );
        r.push_rect_clip(
            rect.x + 2.0,
            rect.y + 2.0,
            (rect.w - 4.0).max(1.0),
            (rect.h - 4.0).max(1.0),
        );

        if self.documents.is_some() {
            self.draw_documents(r, rect, accent, &family, fscale, crisp);
        } else if self.quick_note_open {
            self.draw_quick_note(r, rect, accent, &family, fscale, crisp);
        } else if self.show_toast() {
            self.draw_toast(r, rect, accent, &family, fscale, crisp);
        }

        r.pop_rect_clip();
        r.end_frame();
        self.dirty = false;
    }

    fn draw_documents(
        &mut self,
        r: &mut NativeRenderer,
        rect: RectF,
        accent: Rgba,
        family: &str,
        fs: f32,
        crisp: bool,
    ) {
        let pal = Self::palette();
        let vi = Lang::from_code(&self.config.language) == Lang::Vi;
        let s = self.config.scale.clamp(0.85, 1.25);
        let x = rect.x + 14.0 * s;
        let w = (rect.w - 28.0 * s).max(0.0);
        let y = rect.y + 9.0 * s;
        let p = self.documents.as_mut().unwrap();
        let elapsed = p.opened.map_or(1.0, |t| t.elapsed().as_secs_f32());
        // Hiện ô nhập liệu NGAY khung hình đầu tiên (không chờ 60ms đen trống gây cảm giác trễ!)
        let fade = if p.reduced {
            1.0
        } else {
            (0.35 + elapsed / 0.08).min(1.0)
        };
        if rect.w >= 300.0 * s {
            if let Some(start) = p.input_paint_started.take() {
                crate::perf::document_timing("ipc_to_input_paint", start);
            }
        }
        let title = match (vi, p.query.is_empty() && !p.hits.is_empty()) {
            (true, true) => "Tài liệu mở gần đây",
            (false, true) => "Recently opened documents",
            (true, false) => "Tìm tài liệu",
            (false, false) => "Find documents",
        };
        r.draw_text(
            title,
            x,
            y,
            w - 42.0 * s,
            20.0 * s,
            family,
            13.5 * fs,
            700,
            pal.text_primary.with_alpha(fade),
            TextAlign::Left,
            crisp,
        );
        let close = RectF {
            x: x + w - 40.0 * s,
            y,
            w: 40.0 * s,
            h: 20.0 * s,
        };
        r.draw_text(
            "Esc ×",
            close.x,
            y,
            close.w,
            close.h,
            family,
            11.0 * fs,
            500,
            pal.text_secondary.with_alpha(fade),
            TextAlign::Center,
            crisp,
        );
        self.widgets.push(HitItem {
            rect: close,
            action: WidgetAction::CloseDocuments,
        });

        let iy = y + 24.0 * s;
        r.fill_rounded_rect(x, iy, w, 29.0 * s, 8.0 * s, pal.control_bg.with_alpha(fade));
        r.draw_rounded_rect(x, iy, w, 29.0 * s, 8.0 * s, 1.0, accent.with_alpha(fade));
        let caret = !p.browsing
            && !self.edit_select_all
            && SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .div_euclid(500)
                .is_multiple_of(2);
        let placeholder = if vi {
            "Nhập tên hoặc nội dung tài liệu…"
        } else {
            "Search names or contents…"
        };
        let input = format_visible_edit_text(
            &self.edit_buffer,
            self.edit_cursor,
            r,
            placeholder,
            caret,
            (w - 16.0).max(40.0),
            family,
            13.5 * fs,
            500,
        );
        if self.edit_select_all {
            let width = (r.measure_text_width(&input, family, 13.5 * fs, 500) + 8.0)
                .min(w - 8.0)
                .max(0.0);
            r.fill_rounded_rect(
                x + 4.0,
                iy + 3.0,
                width,
                23.0 * s,
                4.0,
                accent.with_alpha(0.25),
            );
        }
        r.draw_text(
            &input,
            x + 8.0,
            iy,
            w - 16.0,
            29.0 * s,
            family,
            13.5 * fs,
            500,
            pal.text_primary.with_alpha(fade),
            TextAlign::Left,
            crisp,
        );

        let fy = iy + 32.0 * s;
        for (i, label) in [
            if vi { "Tất cả" } else { "All" },
            "PDF",
            "Word",
            "Excel",
            if vi { "Slide" } else { "Slides" },
            if vi { "Ảnh" } else { "Images" },
        ]
        .iter()
        .enumerate()
        {
            let chip = RectF {
                x: x + i as f32 * w / 6.0,
                y: fy,
                w: w / 6.0 - 3.0,
                h: 19.0 * s,
            };
            r.fill_rounded_rect(
                chip.x,
                fy,
                chip.w,
                chip.h,
                5.0 * s,
                if p.filter == crate::documents::FILTERS[i].0 {
                    accent.with_alpha(0.32)
                } else {
                    pal.control_bg
                },
            );
            r.draw_text(
                label,
                chip.x,
                fy,
                chip.w,
                chip.h,
                family,
                11.0 * fs,
                600,
                pal.text_primary.with_alpha(fade),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: chip,
                action: WidgetAction::DocumentFilter(i),
            });
        }

        let has_extra = p.preview.is_some() || !p.error.is_empty();
        let max_hits: usize = if has_extra && s * fs > 1.25 { 3 } else { 4 };
        let mut base_y = fy + 22.0 * s;
        for (i, hit) in p
            .hits
            .iter()
            .enumerate()
            .skip(p.selected.saturating_sub(max_hits.saturating_sub(1)))
            .take(max_hits)
        {
            let age = p.arrived.map_or(1.0, |t| t.elapsed().as_secs_f32());
            let alpha = if p.reduced {
                1.0
            } else {
                ((age - i as f32 * 0.025) / 0.1).clamp(0.0, 1.0)
            } * fade;
            let ry = if p.reduced {
                base_y
            } else {
                base_y + (1.0 - alpha) * 6.0 * s
            };
            let row = RectF {
                x,
                y: ry,
                w,
                h: 48.0 * s,
            };
            if i == p.selected || row.contains(self.mouse_x, self.mouse_y) {
                let row_bg = if p.opening.as_ref() == Some(&hit.path) {
                    accent.with_alpha(alpha * 0.45)
                } else if i == p.selected {
                    // Nền chọn #203B51 rõ nét, đảm bảo tương phản >= 6.19:1 với nhãn PDF #FFA5A5
                    Rgba::u8(32, 59, 81, 0.92 * alpha)
                } else {
                    accent.with_alpha(alpha * 0.09)
                };
                r.fill_rounded_rect(x, ry, w, row.h, 7.0 * s, row_bg);
            }
            let name = hit.path.file_name().unwrap_or_default().to_string_lossy();
            let parent = hit
                .path
                .parent()
                .and_then(|p| p.file_name())
                .unwrap_or_default()
                .to_string_lossy();
            let days = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                .saturating_sub(hit.modified)
                / 86400;
            let age_txt = if hit.modified == 0 {
                String::new()
            } else if vi {
                format!("{days} ngày trước")
            } else {
                format!("{days}d ago")
            };
            let ext = hit
                .path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_uppercase();
            let badge = match ext.as_str() {
                "PDF" => Rgba::u8(255, 165, 165, 0.96),
                "XLSX" | "XLS" => Rgba::u8(110, 214, 152, 0.94),
                "PPTX" | "PPT" => Rgba::u8(248, 178, 118, 0.94),
                _ => accent,
            };
            r.draw_text(
                &ext,
                x,
                ry,
                38.0 * s,
                row.h,
                family,
                11.0 * fs,
                700,
                badge,
                TextAlign::Center,
                crisp,
            );
            let tx = x + 40.0 * s;
            let tw = w - 48.0 * s;
            let (a, b) = crate::documents::highlight(&name, &p.query).unwrap_or((0, 0));
            let details = format!("   ·   {parent}   {age_txt}");
            let mut left = tx;
            for (part, color, weight) in [
                (&name[..a], pal.text_primary, 600),
                (&name[a..b], accent, 700),
                (&name[b..], pal.text_primary, 600),
                (details.as_str(), pal.text_secondary, 400),
            ] {
                if left >= tx + tw {
                    break;
                }
                r.draw_text(
                    part,
                    left,
                    ry,
                    tx + tw - left,
                    23.0 * s,
                    family,
                    13.5 * fs,
                    weight,
                    color.with_alpha(alpha * if p.stale { 0.5 } else { 1.0 }),
                    TextAlign::Left,
                    crisp,
                );
                left += r.measure_text_width(part, family, 13.5 * fs, weight);
            }
            let line = hit
                .snippet
                .as_deref()
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_else(|| hit.path.display().to_string());
            let (start, end) = crate::documents::highlight(&line, &p.query).unwrap_or((0, 0));
            let prefix_at = line[..start]
                .char_indices()
                .rev()
                .nth(24)
                .map_or(0, |(i, _)| i);
            let mut left = tx;
            for (text, color, weight) in [
                (&line[prefix_at..start], pal.text_secondary, 400),
                (&line[start..end], accent, 650),
                (&line[end..], pal.text_secondary, 400),
            ] {
                if left >= tx + tw {
                    break;
                }
                r.draw_text(
                    text,
                    left,
                    ry + 22.0 * s,
                    tx + tw - left,
                    21.0 * s,
                    family,
                    12.0 * fs,
                    weight,
                    color.with_alpha(alpha * if p.stale { 0.5 } else { 1.0 }),
                    TextAlign::Left,
                    crisp,
                );
                left += r.measure_text_width(text, family, 12.0 * fs, weight);
            }
            self.widgets.push(HitItem {
                rect: row,
                action: WidgetAction::OpenDocument(i),
            });
            if !p.stale && row.contains(self.mouse_x, self.mouse_y) {
                for (n, (label, action)) in [
                    (
                        if vi { "Mở" } else { "Open" },
                        WidgetAction::OpenDocument(i),
                    ),
                    (
                        if vi { "Thư mục" } else { "Folder" },
                        WidgetAction::DocumentFolder(i),
                    ),
                    (
                        if vi { "Chép" } else { "Copy" },
                        WidgetAction::DocumentCopy(i),
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let b = RectF {
                        x: x + w - (3 - n) as f32 * 47.0 * s,
                        y: ry,
                        w: 46.0 * s,
                        h: 22.0 * s,
                    };
                    r.fill_rounded_rect(b.x, b.y, b.w, b.h, 4.0 * s, pal.control_bg);
                    r.draw_text(
                        label,
                        b.x,
                        b.y,
                        b.w,
                        b.h,
                        family,
                        10.0 * fs,
                        600,
                        pal.text_primary,
                        TextAlign::Center,
                        crisp,
                    );
                    self.widgets.push(HitItem { rect: b, action });
                }
            }
            base_y += 50.0 * s;
        }

        let mut ry = base_y;
        let status = if !p.error.is_empty() {
            p.error.as_str()
        } else if p.pending {
            if vi {
                "Đang tìm…"
            } else {
                "Searching…"
            }
        } else if !p.query.is_empty() && p.hits.is_empty() {
            if vi {
                "Không tìm thấy tài liệu"
            } else {
                "No documents found"
            }
        } else {
            ""
        };
        let hint_y = rect.y + rect.h - 24.0 * s;
        let preview_line_h = (16.0 * fs.max(s)).max(16.0 * s);
        let max_preview_bottom = if p.hits.is_empty() {
            rect.y + rect.h - 8.0 * s
        } else {
            hint_y - 4.0 * s
        };
        let preview = p.preview.as_deref().unwrap_or("");
        let body = if !status.is_empty() { status } else { preview };
        if !body.is_empty() {
            for line in wrap_lines(r, body, w - 12.0 * s, family, 12.0 * fs, 400, 3) {
                if ry + preview_line_h > max_preview_bottom {
                    break;
                }
                r.draw_text(
                    &line,
                    x + 6.0 * s,
                    ry,
                    w - 12.0 * s,
                    preview_line_h,
                    family,
                    12.0 * fs,
                    400,
                    pal.text_secondary,
                    TextAlign::Left,
                    crisp,
                );
                ry += preview_line_h;
            }
        }
        if let Some(install) = p.help {
            let label = match (install, vi) {
                (true, true) => "Cách cài",
                (true, false) => "Install guide",
                (false, true) => "Mở Kensaku",
                (false, false) => "Open Kensaku",
            };
            let b = RectF {
                x,
                y: ry,
                w: 110.0 * s,
                h: 22.0 * s,
            };
            r.fill_rounded_rect(b.x, b.y, b.w, b.h, 5.0 * s, pal.control_bg);
            r.draw_text(
                label,
                b.x,
                b.y,
                b.w,
                b.h,
                family,
                11.0 * fs,
                650,
                accent,
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: b,
                action: WidgetAction::DocumentHelp(install),
            });
        }
        if !p.hits.is_empty() {
            let hint = if vi {
                "↑↓ Chọn    Enter Mở    Space Xem khi đã chọn"
            } else {
                "↑↓ Select    Enter Open    Space Preview selection"
            };
            r.draw_text(
                hint,
                x,
                rect.y + rect.h - 25.0 * s,
                w,
                18.0 * s,
                family,
                11.0 * fs,
                500,
                pal.text_secondary,
                TextAlign::Center,
                crisp,
            );
        }
    }

    fn draw_quick_note(
        &mut self,
        r: &mut NativeRenderer,
        rect: RectF,
        accent: Rgba,
        family: &str,
        fs: f32,
        crisp: bool,
    ) {
        let pal = Self::palette();
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let s = self.config.scale.clamp(0.85, 1.25);
        let x = rect.x + 14.0 * s;
        let w = (rect.w - 28.0 * s).max(0.0);
        let y = rect.y + 10.0 * s;

        r.draw_text(
            tr.quick_note_title,
            x,
            y,
            w - 42.0 * s,
            20.0 * s,
            family,
            13.5 * fs,
            700,
            pal.text_primary,
            TextAlign::Left,
            crisp,
        );
        let close = RectF {
            x: x + w - 40.0 * s,
            y,
            w: 40.0 * s,
            h: 20.0 * s,
        };
        r.draw_text(
            "Esc ×",
            close.x,
            y,
            close.w,
            close.h,
            family,
            11.0 * fs,
            500,
            pal.text_secondary,
            TextAlign::Center,
            crisp,
        );
        self.widgets.push(HitItem {
            rect: close,
            action: WidgetAction::CloseQuickNote,
        });

        let iy = y + 28.0 * s;
        let save_w = 52.0 * s;
        let open_w = 60.0 * s;
        let gap = 6.0 * s;
        let inp_w = (w - save_w - open_w - gap * 2.0).max(80.0);
        let inp_h = 34.0 * s;

        r.fill_rounded_rect(x, iy, inp_w, inp_h, 9.0 * s, pal.control_bg);
        r.draw_rounded_rect(x, iy, inp_w, inp_h, 9.0 * s, 1.2, accent);

        let caret = !self.edit_select_all
            && SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .div_euclid(500)
                .is_multiple_of(2);
        let show_txt = format_visible_edit_text(
            &self.edit_buffer,
            self.edit_cursor,
            r,
            tr.quick_note_placeholder,
            caret,
            (inp_w - 16.0).max(40.0),
            family,
            13.5 * fs,
            500,
        );
        if self.edit_select_all && !self.edit_buffer.is_empty() {
            let tw = (r.measure_text_width(&self.edit_buffer, family, 13.5 * fs, 500) + 8.0)
                .min(inp_w - 8.0)
                .max(0.0);
            r.fill_rounded_rect(
                x + 6.0,
                iy + 4.0,
                tw,
                inp_h - 8.0,
                4.0,
                accent.with_alpha(0.28),
            );
        }
        r.draw_text(
            &show_txt,
            x + 10.0,
            iy,
            inp_w - 16.0,
            inp_h,
            family,
            13.5 * fs,
            500,
            if self.edit_buffer.is_empty() {
                pal.text_secondary
            } else {
                pal.text_primary
            },
            TextAlign::Left,
            crisp,
        );

        let save_rect = RectF {
            x: x + inp_w + gap,
            y: iy,
            w: save_w,
            h: inp_h,
        };
        let save_hov = save_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_rounded_rect(
            save_rect.x,
            save_rect.y,
            save_rect.w,
            save_rect.h,
            9.0 * s,
            accent.with_alpha(if save_hov { 0.34 } else { 0.22 }),
        );
        r.draw_rounded_rect(
            save_rect.x,
            save_rect.y,
            save_rect.w,
            save_rect.h,
            9.0 * s,
            1.0,
            accent.with_alpha(0.65),
        );
        r.draw_text(
            tr.quick_save_btn,
            save_rect.x,
            save_rect.y,
            save_rect.w,
            save_rect.h,
            family,
            11.2 * fs,
            700,
            accent,
            TextAlign::Center,
            crisp,
        );
        self.widgets.push(HitItem {
            rect: save_rect,
            action: WidgetAction::SubmitQuickNote,
        });

        let open_rect = RectF {
            x: save_rect.x + save_w + gap,
            y: iy,
            w: open_w,
            h: inp_h,
        };
        let open_hov = open_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_rounded_rect(
            open_rect.x,
            open_rect.y,
            open_rect.w,
            open_rect.h,
            9.0 * s,
            if open_hov {
                pal.control_hover
            } else {
                pal.control_bg
            },
        );
        r.draw_rounded_rect(
            open_rect.x,
            open_rect.y,
            open_rect.w,
            open_rect.h,
            9.0 * s,
            1.0,
            pal.card_border,
        );
        r.draw_text(
            tr.quick_open_btn,
            open_rect.x,
            open_rect.y,
            open_rect.w,
            open_rect.h,
            family,
            11.0 * fs,
            600,
            pal.text_primary,
            TextAlign::Center,
            crisp,
        );
        self.widgets.push(HitItem {
            rect: open_rect,
            action: WidgetAction::OpenNotesFile,
        });

        if let Some(ref err) = self.quick_note_error {
            let vi = Lang::from_code(&self.config.language) == Lang::Vi;
            let msg = if vi {
                format!("Không lưu được ghi chú ({err}) — chữ vẫn được giữ nguyên")
            } else {
                format!("Failed to save note ({err}) — draft kept")
            };
            r.draw_text(
                &msg,
                x,
                iy + inp_h + 6.0 * s,
                w,
                16.0 * s,
                family,
                11.0 * fs,
                500,
                Rgba::u8(244, 152, 152, 0.96),
                TextAlign::Left,
                crisp,
            );
        }
    }

    fn draw_toast(
        &self,
        r: &mut NativeRenderer,
        rect: RectF,
        _accent: Rgba,
        family: &str,
        fs: f32,
        crisp: bool,
    ) {
        let Some((kind, _)) = &self.toast else {
            return;
        };
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let mid_y = rect.y + rect.h * 0.5;
        let icon_x = rect.x + 22.0;

        let (col, msg) = match kind {
            ToastKind::NoteSaved => (Rgba::u8(87, 171, 90, 0.98), tr.note_saved_hud.to_string()),
            ToastKind::PathCopied => (Rgba::u8(87, 171, 90, 0.98), tr.path_copied_hud.to_string()),
        };

        r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
        r.draw_line(
            icon_x - 3.6,
            mid_y + 0.2,
            icon_x - 0.8,
            mid_y + 3.0,
            1.7,
            col,
        );
        r.draw_line(
            icon_x - 0.8,
            mid_y + 3.0,
            icon_x + 4.0,
            mid_y - 2.6,
            1.7,
            col,
        );

        r.draw_text(
            &msg,
            rect.x + 38.0,
            rect.y,
            (rect.w - 52.0).max(80.0),
            rect.h,
            family,
            11.8 * fs,
            700,
            Rgba::u8(205, 217, 229, 0.98),
            TextAlign::Left,
            crisp,
        );
    }

    fn draw_notify_layer(&mut self, r: &mut NativeRenderer, family: &str, fs: f32, crisp: bool) {
        let pal = Self::palette();
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let s = self.config.scale.clamp(0.85, 1.25);
        let metrics = NotifyMetrics::new(s, fs);
        let unit = metrics.unit;
        let now = Instant::now();
        let on_taskbar = self.taskbar_revealed() || self.config.notify_hide_with_taskbar;

        // Khóa cứng kính mờ + chữ trên cùng ContainerVisual gốc của DWM khi chỉ có 1 khối trượt
        // (Dock trượt 1:1 theo Taskbar hoặc Popup trượt vào/ra) -> 0% lệch pha, mượt 120Hz như MuBar!
        let use_comp_dock_slide = r.has_composition_root()
            && on_taskbar
            && self.notify_dock_rect.is_some()
            && self.notify_popover_rect.is_none()
            && self.notify_popup_rect.is_none();
        let use_comp_popup_slide = r.has_composition_root()
            && self.notify_dock_rect.is_none()
            && self.notify_popover_rect.is_none()
            && self.notify_popup_rect.is_some()
            && !self.reply_in_popup
            && !self.popup_hovered;
        if !use_comp_dock_slide && !use_comp_popup_slide {
            r.set_root_transform(0.0, 0.0, 1.0);
        }

        // 1. Hàng logo chưa đọc dưới Taskbar: đĩa tròn BỰ 36 DIP có logo thật, trượt 1:1 cùng Taskbar
        if let Some(dock) = self.notify_dock_rect {
            let df_raw = self.dock_fade();
            let (df, draw_y_shift) = if use_comp_dock_slide {
                let slide_dy = (self.taskbar_full_h_dip - self.taskbar_exposed_dip).max(0.0);
                r.set_root_transform(0.0, slide_dy, df_raw);
                // Vẽ tĩnh ở vị trí Taskbar đầy đủ, để GPU DWM tự dịch chuyển theo slide_dy!
                (1.0, -slide_dy)
            } else {
                (df_raw, 0.0)
            };
            if df_raw > 0.005 {
                if !on_taskbar {
                    r.draw_capsule_faded(
                        dock.x,
                        dock.y + draw_y_shift,
                        dock.w,
                        dock.h,
                        dock.h * 0.5,
                        self.config.glass_opacity,
                        df,
                    );
                }

                let slots = self.notify.dock_slots(self.notify.effective_dock_slots());
                let icons = self.notify_icon_rects.clone();
                for (idx, (slot, (_, ir))) in slots.into_iter().zip(icons).enumerate() {
                    let col = Rgba::from_hex(&slot.accent_hex, 0.98 * df);
                    let cx = ir.x + ir.w * 0.5;
                    let cy = ir.y + draw_y_shift + ir.h * 0.5;
                    let zoom = self.dock_zoom[idx].scale(now);
                    let logo_r = (ir.w * 0.465 * zoom).min(dock.h / 2.2);
                    let ring_r = (logo_r + 1.8 * s).min(dock.h * 0.5 - 1.1 * s);
                    let is_open = self.notify.open_app.as_deref() == Some(slot.app_id.as_str());
                    let prog = self.notify.hover_progress(
                        &slot.app_id,
                        now,
                        self.config.notify_hover_delay_ms,
                    );

                    if is_open {
                        r.draw_circle(cx, cy, ring_r, 2.0 * s, col);
                    } else if prog > 0.005 {
                        r.draw_circle(cx, cy, ring_r, 2.0 * s, col.with_alpha(0.28 * df));
                        r.draw_arc_progress(cx, cy, ring_r, 2.2 * s, prog, col);
                    } else if ir.contains(self.mouse_x, self.mouse_y) {
                        r.draw_circle(cx, cy, ring_r, 1.4 * s, Rgba::u8(240, 246, 255, 0.42 * df));
                    }

                    if slot.is_overflow {
                        // Nút tròn gom `+N` kính xám đá gọn đẹp, không lấn icon desktop app trên Taskbar
                        r.fill_circle(cx, cy, logo_r, Rgba::u8(34, 41, 56, 0.94 * df));
                        r.draw_circle(
                            cx,
                            cy,
                            logo_r - 0.5,
                            1.1,
                            Rgba::u8(216, 226, 242, 0.32 * df),
                        );
                        r.draw_text(
                            &slot.badge,
                            cx - logo_r,
                            cy - logo_r,
                            logo_r * 2.0,
                            logo_r * 2.0,
                            family,
                            11.0 * fs * zoom,
                            700,
                            Rgba::u8(232, 238, 248, 0.96 * df),
                            TextAlign::Center,
                            false,
                        );
                    } else {
                        r.draw_app_logo(
                            &slot.app_id,
                            &slot.target_hint,
                            &slot.badge,
                            &slot.accent_hex,
                            cx,
                            cy,
                            logo_r,
                            if on_taskbar { 0.80 } else { 0.74 },
                            family,
                            df,
                        );
                    }

                    // Badge đếm số màu đỏ san hô gọn sắc nét, nằm lọt lòng thanh Taskbar
                    let cnt_txt = if slot.count > 9 {
                        "9+".to_string()
                    } else {
                        slot.count.to_string()
                    };
                    let bh = if on_taskbar { 13.0 } else { 14.0 } * s;
                    let bw = if slot.count > 9 { bh + 3.5 * s } else { bh };
                    let bx = ir.x + ir.w - bw + 2.0 * s;
                    let by = (ir.y - 2.0 * s).max(dock.y + 0.6) + draw_y_shift;
                    r.fill_rounded_rect(bx, by, bw, bh, bh * 0.5, Rgba::u8(239, 68, 68, 0.96 * df));
                    r.draw_rounded_rect(
                        bx,
                        by,
                        bw,
                        bh,
                        bh * 0.5,
                        1.2,
                        Rgba::u8(16, 20, 28, 0.96 * df),
                    );
                    r.draw_text(
                        &cnt_txt,
                        bx,
                        by,
                        bw,
                        bh,
                        family,
                        (8.8 * fs).min(bh * 0.78),
                        700,
                        Rgba::u8(255, 255, 255, 0.98 * df),
                        TextAlign::Center,
                        false,
                    );

                    self.widgets.push(HitItem {
                        rect: ir,
                        action: WidgetAction::NotifyIcon(slot.app_id),
                    });
                }
            }
        }

        // 2. Popover đọc thông tin tối đa (hỗ trợ cuộn qua toàn bộ tin, ghi rõ số lượng trên nút Đọc hết)
        if let Some(pop_raw) = self.notify_popover_rect {
            let (pf, pdy) = self
                .notify
                .popover_visual_state(now, self.config.reduce_motion);
            let total = self.notify.open_app_total();
            if total == 0 {
                self.popover_scroll = 0;
            } else if self.popover_scroll >= total {
                self.popover_scroll = total.saturating_sub(1);
            }
            let items: Vec<_> = self
                .notify
                .open_app_items_from(
                    self.popover_scroll,
                    dynamic_rust::notify_store::MAX_POPOVER_ITEMS,
                )
                .into_iter()
                .cloned()
                .collect();
            let body_w_cfg = self.body_weight();
            if let Some(first) = items.first() {
                let is_overflow = self.notify.open_app.as_deref()
                    == Some(dynamic_rust::notify_store::OVERFLOW_APP_ID);
                let app_id = if is_overflow {
                    dynamic_rust::notify_store::OVERFLOW_APP_ID.to_string()
                } else {
                    first.app_id.clone()
                };
                let app_name = if is_overflow {
                    if Lang::from_code(&self.config.language) == Lang::Vi {
                        "Ứng dụng khác".to_string()
                    } else {
                        "Other apps".to_string()
                    }
                } else {
                    first.app_name.clone()
                };
                let hex = if is_overflow {
                    self.config.accent_color.clone()
                } else {
                    first.accent_hex.clone()
                };
                let acc_col = Rgba::from_hex(&hex, 1.0);

                // Căn chiều cao từng hàng theo cùng cỡ chữ dùng để vẽ.
                let card_pad_x = 6.0 * s;
                let text_pad_x = 9.0 * s;
                let body_max_w = (pop_raw.w - (card_pad_x + text_pad_x) * 2.0).max(160.0);
                let max_lines = if items.len() <= 2 { 3 } else { 2 };
                let title_h = metrics.title;
                let line_h = metrics.line;
                let row_pad_v = 5.5 * s;
                let row_gap = 3.0 * s;
                let header_h = metrics.header;
                let reply_box_h = metrics.reply;
                let max_pop_h = if self.reply_item_id.is_some() {
                    (312.0 * s).clamp(136.0, CANVAS_H - 54.0)
                } else {
                    (278.0 * s).clamp(114.0, CANVAS_H - 58.0)
                };

                let mut measured: Vec<(usize, Vec<String>, f32)> = Vec::with_capacity(items.len());
                let mut used_h = header_h + 5.0 * s;
                for (idx, it) in items.iter().enumerate() {
                    let lines = if it.body.is_empty() {
                        Vec::new()
                    } else {
                        wrap_lines_ellipsis(
                            r,
                            &it.body,
                            body_max_w,
                            family,
                            MESSAGE_SIZE * fs,
                            body_w_cfg,
                            max_lines,
                        )
                    };
                    let has_title = is_overflow || !it.title.is_empty();
                    let has_reply = self.reply_item_id == Some(it.id);
                    let rh = row_pad_v * 2.0
                        + if has_title { title_h } else { 0.0 }
                        + if has_title && !lines.is_empty() {
                            1.8 * s
                        } else {
                            0.0
                        }
                        + lines.len() as f32 * line_h
                        + if has_reply {
                            reply_box_h + 6.0 * s
                        } else {
                            0.0
                        };
                    let extra = rh + if idx + 1 < items.len() { row_gap } else { 0.0 };
                    if idx > 0 && used_h + extra > max_pop_h {
                        break;
                    }
                    used_h += extra;
                    measured.push((idx, lines, rh));
                }

                let exact_h = used_h.min(max_pop_h);
                self.measured_height =
                    Some((self.notify_layout_key(first.id, items.len()), exact_h));
                let anchor_bottom = pop_raw.y + pop_raw.h;
                let exact_y = (anchor_bottom - exact_h).max(6.0);
                let exact_raw = RectF {
                    x: pop_raw.x,
                    y: exact_y,
                    w: pop_raw.w,
                    h: exact_h,
                };
                self.notify_popover_rect = Some(exact_raw);
                let pop = RectF {
                    y: exact_raw.y + pdy * s,
                    ..exact_raw
                };

                r.draw_capsule_tinted(
                    pop.x,
                    pop.y,
                    pop.w,
                    pop.h,
                    12.0 * s,
                    self.config.glass_opacity,
                    pf,
                    Some(acc_col),
                );
                r.push_rect_clip(pop.x + 2.0, pop.y + 2.0, pop.w - 4.0, pop.h - 4.0);

                let hy = pop.y + 4.0 * unit;
                let count_drawn = measured.len();
                r.fill_circle(
                    pop.x + 12.0 * s,
                    hy + 8.5 * unit,
                    3.0 * s,
                    acc_col.with_alpha(0.95 * pf),
                );
                let clear_label = if total > 1 {
                    format!("{} ({total})", tr.notify_mark_all_read)
                } else {
                    tr.notify_mark_all_read.to_string()
                };
                let clear_w = (r.measure_text_width(&clear_label, family, META_SIZE * fs, 600)
                    + 12.0 * s)
                    .clamp(54.0 * s, 118.0 * s);
                let micro_label = if total > count_drawn {
                    let from_n = self.popover_scroll + 1;
                    let to_n = (self.popover_scroll + count_drawn).min(total);
                    format!("{app_name} · {from_n}–{to_n}/{total}")
                } else if total > 1 {
                    format!("{app_name} · {total}")
                } else {
                    app_name
                };
                r.draw_text(
                    &micro_label,
                    pop.x + 19.0 * s,
                    hy,
                    (pop.w - clear_w - 30.0 * s).max(80.0),
                    17.0 * unit,
                    family,
                    META_SIZE * fs,
                    600,
                    Rgba::u8(180, 197, 216, pf),
                    TextAlign::Left,
                    crisp,
                );
                let clear_rect = RectF {
                    x: pop.x + pop.w - clear_w - 8.0 * s,
                    y: hy + 0.5 * s,
                    w: clear_w,
                    h: 16.5 * unit,
                };
                let clear_hov = clear_rect.contains(self.mouse_x, self.mouse_y);
                if clear_hov {
                    r.fill_rounded_rect(
                        clear_rect.x,
                        clear_rect.y,
                        clear_rect.w,
                        clear_rect.h,
                        5.0 * s,
                        Rgba::u8(255, 255, 255, 0.12 * pf),
                    );
                }
                r.draw_text(
                    &clear_label,
                    clear_rect.x,
                    clear_rect.y,
                    clear_rect.w,
                    clear_rect.h,
                    family,
                    META_SIZE * fs,
                    600,
                    if clear_hov {
                        pal.text_primary.with_alpha(pf)
                    } else {
                        Rgba::from_hex(&self.config.accent_color, pf)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: clear_rect,
                    action: WidgetAction::NotifyClearApp(app_id),
                });

                // Thanh chỉ báo cuộn mảnh bên mép phải khi có nhiều tin hơn khung hiện tại
                if total > count_drawn {
                    let track_y = pop.y + header_h + 4.0 * s;
                    let track_h = (pop.h - header_h - 10.0 * s).max(16.0);
                    let thumb_h =
                        (track_h * (count_drawn as f32 / total as f32)).clamp(14.0 * s, track_h);
                    let max_off = total.saturating_sub(count_drawn).max(1) as f32;
                    let frac = (self.popover_scroll as f32 / max_off).clamp(0.0, 1.0);
                    let thumb_y = track_y + (track_h - thumb_h) * frac;
                    r.fill_rounded_rect(
                        pop.x + pop.w - 4.0 * s,
                        thumb_y,
                        2.2 * s,
                        thumb_h,
                        1.1 * s,
                        Rgba::u8(190, 206, 228, 0.42 * pf),
                    );
                }

                // Danh sách nội dung thông báo full-width, tự xuống dòng đọc trọn vẹn + phân cấp màu trạng thái + Project Pill
                let mut ry = pop.y + header_h + 2.0 * s;
                for (pos, (idx, lines, rh)) in measured.into_iter().enumerate() {
                    let it = &items[idx];
                    let row = RectF {
                        x: pop.x + card_pad_x,
                        y: ry,
                        w: pop.w - card_pad_x * 2.0,
                        h: rh,
                    };
                    let row_hov = row.contains(self.mouse_x, self.mouse_y);
                    let is_replying_row = self.reply_item_id == Some(it.id);
                    let reply_rect = RectF {
                        x: row.x + row.w - 60.0 * unit,
                        y: row.y + row_pad_v - 1.5 * s,
                        w: 20.0 * s,
                        h: 19.0 * s,
                    };
                    let del_rect = RectF {
                        x: row.x + row.w - 24.0 * s,
                        y: row.y + row_pad_v - 1.5 * s,
                        w: 19.0 * s,
                        h: 19.0 * s,
                    };
                    if row_hov || is_replying_row {
                        r.fill_rounded_rect(
                            row.x,
                            row.y,
                            row.w,
                            row.h,
                            8.0 * s,
                            Rgba::u8(
                                255,
                                255,
                                255,
                                if is_replying_row {
                                    0.08 * pf
                                } else {
                                    0.075 * pf
                                },
                            ),
                        );
                        // Thanh điểm nhấn mỏng 2.5px bên mép trái khi rê chuột hoặc đang mở ô trả lời
                        r.fill_rounded_rect(
                            row.x + 1.5 * s,
                            row.y + 6.0 * s,
                            2.4 * s,
                            (row.h - 12.0 * s).max(8.0),
                            1.2 * s,
                            acc_col.with_alpha(0.88 * pf),
                        );
                    }

                    let mut cur_y = row.y + row_pad_v;
                    let row_title = if is_overflow {
                        if it.title.is_empty() {
                            it.app_name.clone()
                        } else {
                            format!("{} · {}", it.title, it.app_name)
                        }
                    } else {
                        it.title.clone()
                    };
                    let row_acc = if is_overflow {
                        Rgba::from_hex(&it.accent_hex, 1.0)
                    } else {
                        acc_col
                    };
                    if !row_title.is_empty() {
                        let is_attention = row_title.contains("Cần ")
                            || row_title.contains("chờ")
                            || row_title.contains('?');
                        let title_col = if it.is_error {
                            Rgba::u8(238, 160, 160, 0.94 * pf)
                        } else if is_attention {
                            Rgba::u8(235, 212, 152, 0.94 * pf)
                        } else {
                            Rgba::u8(244, 247, 251, pf)
                        };
                        let avail_w = (row.w - text_pad_x * 2.0 - 64.0 * unit).max(80.0);

                        // Nếu tiêu đề có dạng "Trạng thái · TênProject" (hoặc nhóm +N: "Tiêu đề · TênApp") -> tách thành pill màu mảnh siêu gọn!
                        if let Some((head, proj)) = row_title.rsplit_once(" · ") {
                            let head_trim = head.trim();
                            let proj_trim = proj.trim();
                            if !head_trim.is_empty()
                                && !proj_trim.is_empty()
                                && proj_trim.chars().count() <= 20
                            {
                                let head_w = r
                                    .measure_text_width(
                                        head_trim,
                                        family,
                                        MESSAGE_SIZE * fs,
                                        SENDER_WEIGHT,
                                    )
                                    .min(avail_w * 0.66);
                                r.draw_text(
                                    head_trim,
                                    row.x + text_pad_x,
                                    cur_y,
                                    head_w + 2.0,
                                    title_h,
                                    family,
                                    MESSAGE_SIZE * fs,
                                    SENDER_WEIGHT,
                                    title_col,
                                    TextAlign::Left,
                                    crisp,
                                );
                                let pill_x = row.x + text_pad_x + head_w + 6.0 * s;
                                let pill_max_w = (row.x + text_pad_x + avail_w - pill_x).max(0.0);
                                if pill_max_w >= 26.0 * s {
                                    let pw = (r.measure_text_width(
                                        proj_trim,
                                        family,
                                        META_SIZE * fs,
                                        600,
                                    ) + 10.0 * s)
                                        .min(pill_max_w);
                                    let ph = 15.5 * s;
                                    let py = cur_y + (title_h - ph) * 0.5;
                                    r.fill_rounded_rect(
                                        pill_x,
                                        py,
                                        pw,
                                        ph,
                                        ph * 0.5,
                                        row_acc.with_alpha(0.18 * pf),
                                    );
                                    r.draw_rounded_rect(
                                        pill_x,
                                        py,
                                        pw,
                                        ph,
                                        ph * 0.5,
                                        0.8,
                                        row_acc.with_alpha(0.34 * pf),
                                    );
                                    r.draw_text(
                                        proj_trim,
                                        pill_x + 4.0 * s,
                                        py,
                                        (pw - 8.0 * s).max(10.0),
                                        ph,
                                        family,
                                        META_SIZE * fs,
                                        600,
                                        Rgba::u8(214, 222, 234, 0.90 * pf),
                                        TextAlign::Center,
                                        false,
                                    );
                                }
                            } else {
                                r.draw_text(
                                    &row_title,
                                    row.x + text_pad_x,
                                    cur_y,
                                    avail_w,
                                    title_h,
                                    family,
                                    MESSAGE_SIZE * fs,
                                    SENDER_WEIGHT,
                                    title_col,
                                    TextAlign::Left,
                                    crisp,
                                );
                            }
                        } else {
                            r.draw_text(
                                &row_title,
                                row.x + text_pad_x,
                                cur_y,
                                avail_w,
                                title_h,
                                family,
                                MESSAGE_SIZE * fs,
                                SENDER_WEIGHT,
                                title_col,
                                TextAlign::Left,
                                crisp,
                            );
                        }

                        // Nút mũi tên Reply (↩) gọn ngay bên trong mỗi dòng thông báo
                        let rep_hov = reply_rect.contains(self.mouse_x, self.mouse_y);
                        if rep_hov || is_replying_row {
                            r.fill_circle(
                                reply_rect.x + reply_rect.w * 0.5,
                                reply_rect.y + reply_rect.h * 0.5,
                                9.0 * s,
                                if is_replying_row {
                                    acc_col.with_alpha(0.32 * pf)
                                } else {
                                    Rgba::u8(255, 255, 255, 0.16 * pf)
                                },
                            );
                        }
                        let rep_col = if is_replying_row || rep_hov {
                            Rgba::u8(255, 255, 255, 0.98 * pf)
                        } else if row_hov {
                            Rgba::u8(226, 236, 250, 0.88 * pf)
                        } else {
                            Rgba::u8(176, 192, 212, 0.56 * pf)
                        };
                        r.draw_reply_icon(
                            reply_rect.x + reply_rect.w * 0.5,
                            reply_rect.y + reply_rect.h * 0.5,
                            10.8 * s,
                            rep_col,
                        );

                        if row_hov {
                            if del_rect.contains(self.mouse_x, self.mouse_y) {
                                r.fill_circle(
                                    del_rect.x + del_rect.w * 0.5,
                                    del_rect.y + del_rect.h * 0.5,
                                    8.5 * s,
                                    Rgba::u8(255, 255, 255, 0.16 * pf),
                                );
                            }
                            r.draw_text(
                                "×",
                                del_rect.x,
                                del_rect.y,
                                del_rect.w,
                                del_rect.h,
                                family,
                                11.5 * fs,
                                600,
                                pal.text_primary.with_alpha(0.95 * pf),
                                TextAlign::Center,
                                crisp,
                            );
                        } else {
                            r.draw_text(
                                &it.time_hm,
                                row.x + row.w - 39.0 * unit,
                                cur_y,
                                34.0 * unit,
                                title_h,
                                family,
                                META_SIZE * fs,
                                500,
                                Rgba::u8(169, 187, 209, pf),
                                TextAlign::Center,
                                crisp,
                            );
                        }
                        cur_y += title_h + 1.8 * s;
                    }

                    for line in &lines {
                        r.draw_text(
                            line,
                            row.x + text_pad_x,
                            cur_y,
                            body_max_w,
                            line_h,
                            family,
                            MESSAGE_SIZE * fs,
                            body_w_cfg,
                            Rgba::u8(233, 241, 251, pf),
                            TextAlign::Left,
                            crisp,
                        );
                        cur_y += line_h;
                    }

                    self.widgets.push(HitItem {
                        rect: row,
                        action: WidgetAction::NotifyOpenItem(it.id),
                    });
                    self.widgets.push(HitItem {
                        rect: reply_rect,
                        action: WidgetAction::NotifyStartReply(it.id, false),
                    });
                    if row_hov {
                        self.widgets.push(HitItem {
                            rect: del_rect,
                            action: WidgetAction::NotifyDismissItem(it.id),
                        });
                    }

                    if is_replying_row {
                        let bar_y = cur_y + 4.0 * s;
                        let bar_x = row.x + text_pad_x;
                        let bar_w = (row.w - text_pad_x * 2.0).max(120.0);
                        self.draw_inline_reply_bar(
                            r,
                            RectF {
                                x: bar_x,
                                y: bar_y,
                                w: bar_w,
                                h: reply_box_h,
                            },
                            acc_col,
                            family,
                            fs,
                            s,
                            pf,
                            crisp,
                        );
                    }

                    ry += rh;
                    if pos + 1 < count_drawn {
                        r.draw_line(
                            pop.x + 12.0 * s,
                            ry + row_gap * 0.5,
                            pop.x + pop.w - 12.0 * s,
                            ry + row_gap * 0.5,
                            1.0,
                            Rgba::u8(255, 255, 255, 0.085 * pf),
                        );
                        ry += row_gap;
                    }
                }

                r.pop_rect_clip();
            }
        }

        // Popup mới nhất, mở rộng tối đa ba dòng khi rê chuột.
        if let Some(pr_raw_est) = self.notify_popup_rect {
            if let Some(active) = self.notify.popup.clone() {
                let (vis_alpha, dx, dy) = active.visual_state(now, self.config.reduce_motion);
                if vis_alpha <= 0.005 {
                    r.hide_backdrop();
                    r.set_root_transform(0.0, 0.0, 0.0);
                    return;
                }
                let it = &active.item;
                let replying_popup = self.reply_in_popup && self.reply_item_id == Some(it.id);
                let sub = if !it.body.is_empty() {
                    it.body.as_str()
                } else {
                    it.title.as_str()
                };
                let body_w = (pr_raw_est.w - 57.0 * s).max(120.0);
                let popup_line_h = metrics.popup_line;
                let body_w_cfg = self.body_weight();
                let expanded_lines: Vec<String> = if self.popup_hovered && !replying_popup {
                    wrap_lines_ellipsis(r, sub, body_w, family, MESSAGE_SIZE * fs, body_w_cfg, 3)
                } else {
                    Vec::new()
                };
                let exact_h = metrics.popup_height(expanded_lines.len(), replying_popup, s);
                self.measured_height = Some((self.notify_layout_key(it.id, 0), exact_h));
                // Neo cố định mép dưới sát đáy màn hình -> khi bung 2–3 dòng chỉ mở lên phía trên!
                let anchor_bottom = pr_raw_est.y + pr_raw_est.h;
                let pr_raw = RectF {
                    x: pr_raw_est.x,
                    y: (anchor_bottom - exact_h).max(6.0),
                    w: pr_raw_est.w,
                    h: exact_h,
                };
                self.notify_popup_rect = Some(pr_raw);

                let (pr, alpha) = if use_comp_popup_slide {
                    // Trượt nguyên khối (kính + chữ dính chặt trên GPU DWM) -> 0% rung/lệch viền!
                    r.set_root_transform(dx * s, dy * s, vis_alpha);
                    (pr_raw, 1.0)
                } else {
                    (
                        RectF {
                            x: pr_raw.x + dx * s,
                            y: pr_raw.y + dy * s,
                            ..pr_raw
                        },
                        vis_alpha,
                    )
                };
                let col = if it.is_error {
                    Rgba::u8(248, 113, 113, 1.0 * alpha)
                } else {
                    Rgba::from_hex(&it.accent_hex, 0.98 * alpha)
                };

                let pop_radius = if replying_popup || expanded_lines.len() > 1 {
                    13.0 * s
                } else {
                    11.0 * s
                };

                r.draw_capsule_tinted(
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    pop_radius,
                    self.config.glass_opacity,
                    alpha,
                    Some(col),
                );
                r.push_rect_clip(pr.x + 2.0, pr.y + 2.0, pr.w - 4.0, pr.h - 4.0);

                let logo_r = 14.5 * s;
                let logo_cx = pr.x + 21.5 * s;
                let logo_cy = pr.y + metrics.popup * 0.5;
                r.draw_app_logo(
                    &it.app_id,
                    &it.target_hint,
                    &it.badge,
                    &it.accent_hex,
                    logo_cx,
                    logo_cy,
                    logo_r,
                    0.74,
                    family,
                    alpha,
                );

                let tx = pr.x + 45.0 * s;
                let hovered = self.popup_hovered || pr_raw.contains(self.mouse_x, self.mouse_y);
                let tw = (pr.w - (tx - pr.x) - 62.0 * unit).max(110.0);
                let title_y = pr.y + 3.0 * s;
                let title_h = 19.0 * s;
                let body_y = title_y + title_h;
                // Khi tin không có nội dung riêng, giữ tiêu đề ở dòng dưới để tránh lặp.
                let is_attention =
                    it.title.contains("Cần ") || it.title.contains("chờ") || it.title.contains('?');
                let app_col = if it.is_error {
                    Rgba::u8(238, 160, 160, 0.94 * alpha)
                } else if is_attention {
                    Rgba::u8(235, 212, 152, 0.94 * alpha)
                } else {
                    Rgba::u8(244, 247, 251, alpha)
                };
                let (sender, source) = if it.title.trim().is_empty()
                    || it.body.trim().is_empty()
                    || it.title.eq_ignore_ascii_case(&it.app_name)
                {
                    (&it.app_name, None)
                } else {
                    (&it.title, Some(&it.app_name))
                };
                let sender_w = if source.is_some() {
                    r.measure_text_width(sender, family, MESSAGE_SIZE * fs, SENDER_WEIGHT)
                        .min(tw * 0.70)
                } else {
                    tw
                };
                r.draw_text(
                    sender,
                    tx,
                    title_y,
                    sender_w + 2.0,
                    title_h,
                    family,
                    MESSAGE_SIZE * fs,
                    SENDER_WEIGHT,
                    app_col,
                    TextAlign::Left,
                    crisp,
                );
                if let Some(app) = source {
                    let left = sender_w + 2.0;
                    r.draw_text(
                        &format!("  ·  {app}"),
                        tx + left,
                        title_y,
                        tw - left,
                        title_h,
                        family,
                        11.5 * fs,
                        500,
                        Rgba::u8(169, 187, 209, alpha),
                        TextAlign::Left,
                        crisp,
                    );
                }

                let body_col = Rgba::u8(233, 241, 251, alpha);
                if expanded_lines.len() > 1 {
                    let mut ly = body_y;
                    for line in &expanded_lines {
                        r.draw_text(
                            line,
                            tx,
                            ly,
                            body_w,
                            popup_line_h,
                            family,
                            MESSAGE_SIZE * fs,
                            body_w_cfg,
                            body_col,
                            TextAlign::Left,
                            crisp,
                        );
                        ly += popup_line_h;
                    }
                } else {
                    r.draw_text(
                        sub,
                        tx,
                        body_y,
                        body_w,
                        popup_line_h,
                        family,
                        MESSAGE_SIZE * fs,
                        body_w_cfg,
                        body_col,
                        TextAlign::Left,
                        crisp,
                    );
                }

                // Nút mũi tên Reply (↩) cố định gọn bên trong thanh Popup
                let pop_reply_rect = RectF {
                    x: pr.x + pr.w - 39.0 * unit - 19.0 * s,
                    y: title_y,
                    w: 19.0 * s,
                    h: 19.0 * s,
                };
                let pop_rep_hov = pop_reply_rect.contains(self.mouse_x, self.mouse_y);
                if pop_rep_hov || replying_popup {
                    r.fill_circle(
                        pop_reply_rect.x + pop_reply_rect.w * 0.5,
                        pop_reply_rect.y + pop_reply_rect.h * 0.5,
                        9.0 * s,
                        if replying_popup {
                            col.with_alpha(0.32 * alpha)
                        } else {
                            Rgba::u8(255, 255, 255, 0.16 * alpha)
                        },
                    );
                }
                r.draw_reply_icon(
                    pop_reply_rect.x + pop_reply_rect.w * 0.5,
                    pop_reply_rect.y + pop_reply_rect.h * 0.5,
                    10.8 * s,
                    if replying_popup || pop_rep_hov {
                        Rgba::u8(255, 255, 255, 0.98 * alpha)
                    } else if hovered {
                        Rgba::u8(226, 236, 250, 0.90 * alpha)
                    } else {
                        Rgba::u8(180, 196, 216, 0.64 * alpha)
                    },
                );

                let close_rect = RectF {
                    x: pr.x + pr.w - 25.0 * s,
                    y: pop_reply_rect.y,
                    w: 19.0 * s,
                    h: 19.0 * s,
                };
                if hovered || replying_popup {
                    if close_rect.contains(self.mouse_x, self.mouse_y) {
                        r.fill_circle(
                            close_rect.x + close_rect.w * 0.5,
                            close_rect.y + close_rect.h * 0.5,
                            8.5 * s,
                            Rgba::u8(255, 255, 255, 0.16 * alpha),
                        );
                    }
                    r.draw_text(
                        "×",
                        close_rect.x,
                        close_rect.y,
                        close_rect.w,
                        close_rect.h,
                        family,
                        12.0 * fs,
                        600,
                        pal.text_primary.with_alpha(alpha),
                        TextAlign::Center,
                        crisp,
                    );
                } else {
                    r.draw_text(
                        &it.time_hm,
                        pr.x + pr.w - 39.0 * unit,
                        title_y,
                        33.0 * unit,
                        title_h,
                        family,
                        META_SIZE * fs,
                        500,
                        Rgba::u8(169, 187, 209, alpha),
                        TextAlign::Center,
                        crisp,
                    );
                }

                self.widgets.push(HitItem {
                    rect: RectF {
                        h: if replying_popup {
                            metrics.popup
                        } else {
                            pr_raw.h
                        },
                        ..pr_raw
                    },
                    action: WidgetAction::NotifyOpenItem(it.id),
                });
                self.widgets.push(HitItem {
                    rect: pop_reply_rect,
                    action: WidgetAction::NotifyStartReply(it.id, true),
                });
                self.widgets.push(HitItem {
                    rect: close_rect,
                    action: WidgetAction::NotifyDismissPopup,
                });

                if replying_popup {
                    self.draw_inline_reply_bar(
                        r,
                        RectF {
                            x: pr.x + 10.0 * s,
                            y: pr.y + metrics.popup + 2.0 * s,
                            w: (pr.w - 20.0 * s).max(120.0),
                            h: 30.0 * s,
                        },
                        col,
                        family,
                        fs,
                        s,
                        alpha,
                        crisp,
                    );
                } else {
                    // Đường tiến độ mảnh tinh tế (1.5px) dịu nhẹ ôm sát đáy thẻ
                    let prog = active.progress_remaining(now);
                    let bar_w = (pr.w - 24.0 * s).max(10.0);
                    let bar_y = pr.y + pr.h - 2.0 * s;
                    let bar_a = if active.paused_remaining_ms.is_some() {
                        0.52
                    } else {
                        0.68
                    };
                    r.fill_rounded_rect(
                        pr.x + 12.0 * s,
                        bar_y,
                        bar_w * prog,
                        1.5 * s,
                        0.8 * s,
                        col.with_alpha(bar_a * alpha),
                    );
                }

                r.pop_rect_clip();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_inline_reply_bar(
        &mut self,
        r: &mut NativeRenderer,
        rect: RectF,
        accent: Rgba,
        family: &str,
        fs: f32,
        s: f32,
        alpha: f32,
        crisp: bool,
    ) {
        let send_w = 46.0 * fs.max(s);
        let gap = 5.0 * s;
        let inp_w = (rect.w - send_w - gap).max(80.0);
        let inp_rect = RectF {
            x: rect.x,
            y: rect.y,
            w: inp_w,
            h: rect.h,
        };
        let send_rect = RectF {
            x: rect.x + inp_w + gap,
            y: rect.y + 1.0 * s,
            w: send_w,
            h: (rect.h - 2.0 * s).max(18.0),
        };

        // Khung nhập liệu Kính xám đá êm mắt, viền accent dịu nhẹ
        r.fill_rounded_rect(
            inp_rect.x,
            inp_rect.y,
            inp_rect.w,
            inp_rect.h,
            9.0 * s,
            Rgba::u8(14, 18, 27, 0.84 * alpha),
        );
        r.draw_rounded_rect(
            inp_rect.x + 0.5,
            inp_rect.y + 0.5,
            (inp_rect.w - 1.0).max(1.0),
            (inp_rect.h - 1.0).max(1.0),
            8.5 * s,
            1.0,
            accent.with_alpha(0.56 * alpha),
        );

        let caret = !self.edit_select_all
            && SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .div_euclid(500)
                .is_multiple_of(2);
        let vi = Lang::from_code(&self.config.language) == Lang::Vi;
        let placeholder = if !self.reply_recipient_label.is_empty() {
            if vi {
                format!(
                    "→ {}: Enter điền · Ctrl+Enter gửi",
                    self.reply_recipient_label
                )
            } else {
                format!(
                    "→ {}: Enter fill · Ctrl+Enter send",
                    self.reply_recipient_label
                )
            }
        } else if vi {
            "Trả lời… (Enter điền · Ctrl+Enter gửi ngay)".to_string()
        } else {
            "Reply… (Enter fill · Ctrl+Enter send)".to_string()
        };
        let show_txt = format_visible_edit_text(
            &self.edit_buffer,
            self.edit_cursor,
            r,
            &placeholder,
            caret,
            (inp_rect.w - 14.0 * s).max(20.0),
            family,
            13.0 * fs,
            500,
        );
        if self.edit_select_all && !self.edit_buffer.is_empty() {
            let tw = (r.measure_text_width(&self.edit_buffer, family, 13.0 * fs, 500) + 6.0)
                .min(inp_rect.w - 12.0)
                .max(0.0);
            r.fill_rounded_rect(
                inp_rect.x + 6.0 * s,
                inp_rect.y + 4.0 * s,
                tw,
                inp_rect.h - 8.0 * s,
                4.0,
                accent.with_alpha(0.28 * alpha),
            );
        }
        r.draw_text(
            &show_txt,
            inp_rect.x + 8.0 * s,
            inp_rect.y,
            (inp_rect.w - 14.0 * s).max(20.0),
            inp_rect.h,
            family,
            13.0 * fs,
            500,
            if self.edit_buffer.is_empty() {
                Rgba::u8(169, 187, 209, alpha)
            } else {
                Rgba::u8(244, 247, 251, alpha)
            },
            TextAlign::Left,
            crisp,
        );

        // Nút nhãn rõ "Điền" / "Fill" (mặc định an toàn không tự Enter)
        let send_hov = send_rect.contains(self.mouse_x, self.mouse_y);
        let has_txt = !self.edit_buffer.trim().is_empty();
        let btn_a = if has_txt {
            if send_hov {
                0.88
            } else {
                0.74
            }
        } else if send_hov {
            0.34
        } else {
            0.22
        };
        r.fill_rounded_rect(
            send_rect.x,
            send_rect.y,
            send_rect.w,
            send_rect.h,
            8.0 * s,
            accent.with_alpha(btn_a * alpha),
        );
        r.draw_text(
            if vi { "Điền" } else { "Fill" },
            send_rect.x,
            send_rect.y,
            send_rect.w,
            send_rect.h,
            family,
            META_SIZE * fs,
            650,
            Rgba::u8(244, 248, 255, if has_txt { 0.97 } else { 0.68 } * alpha),
            TextAlign::Center,
            false,
        );

        self.widgets.push(HitItem {
            rect: inp_rect,
            action: WidgetAction::NotifyReplyInputBox,
        });
        self.widgets.push(HitItem {
            rect: send_rect,
            action: WidgetAction::NotifySubmitReply(false),
        });
    }
}

/// Tìm chỉ số bắt đầu nhỏ nhất `start` trong `[0..caret_pos)` sao cho đoạn `[start..caret_pos]`
/// vừa khít độ rộng khả dụng bằng tìm kiếm nhị phân `O(log N)` (nhanh gấp >12× so với duyệt tuyến tính).
fn visible_edit_slice_start(caret_pos: usize, mut fits: impl FnMut(usize) -> bool) -> usize {
    if caret_pos <= 1 || fits(0) {
        return 0;
    }
    let mut lo = 0usize;
    let mut hi = caret_pos - 1;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if fits(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// Chuỗi hiển thị trong ô nhập liệu kèm con trỏ `│` ở đúng vị trí `edit_cursor`,
/// tự cuộn ngang giữ con trỏ luôn nhìn thấy bằng tìm kiếm nhị phân `O(log N)`!
#[allow(clippy::too_many_arguments)]
fn format_visible_edit_text(
    buf: &str,
    cursor: usize,
    r: &mut NativeRenderer,
    placeholder: &str,
    caret: bool,
    max_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> String {
    if buf.is_empty() {
        return format!("{}{}", if caret { "│" } else { " " }, placeholder);
    }
    let len = buf.chars().count();
    let cur = cursor.min(len);
    let b = buf
        .char_indices()
        .nth(cur)
        .map_or(buf.len(), |(idx, _)| idx);
    let mut full = String::with_capacity(buf.len() + 4);
    full.push_str(&buf[..b]);
    if caret {
        full.push('│');
    }
    full.push_str(&buf[b..]);

    if max_w <= 24.0 || r.measure_text_width(&full, family, size, weight) <= max_w {
        return full;
    }
    // Bảng ánh xạ chỉ số ký tự -> vị trí byte UTF-8 để cắt slice O(1) không cần cấp phát Vec<char>
    let mut boundaries: Vec<usize> = full.char_indices().map(|(i, _)| i).collect();
    boundaries.push(full.len());
    let caret_pos = (if caret { cur + 1 } else { cur }).min(boundaries.len() - 1);
    let limit = max_w - 6.0;
    let start = visible_edit_slice_start(caret_pos, |s_idx| {
        let slice = &full[boundaries[s_idx]..boundaries[caret_pos]];
        r.measure_text_width(slice, family, size, weight) <= limit
    });
    full[boundaries[start]..].to_string()
}

/// Xuống dòng theo độ rộng thực của DirectWrite; ở dòng cuối (`max_lines`) giữ nguyên phần chữ dư
/// để DirectWrite tự rút gọn bằng dấu `…` sát mép phải, tối đa hóa lượng thông tin đọc được.
fn wrap_lines_ellipsis(
    r: &mut NativeRenderer,
    text: &str,
    max_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    max_lines: usize,
) -> Vec<String> {
    if max_lines == 0 {
        return Vec::new();
    }
    let mut lines = Vec::with_capacity(max_lines);
    let mut cur = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        let cand = if cur.is_empty() {
            (*word).to_string()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty() && r.measure_text_width(&cand, family, size, weight) > max_w {
            if lines.len() + 1 >= max_lines {
                let tail = words[i..].join(" ");
                lines.push(format!("{cur} {tail}"));
                return lines;
            }
            lines.push(std::mem::take(&mut cur));
            cur = (*word).to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn wrap_lines(
    r: &mut NativeRenderer,
    text: &str,
    max_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    max_lines: usize,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty() && r.measure_text_width(&cand, family, size, weight) > max_w {
            lines.push(std::mem::take(&mut cur));
            if lines.len() >= max_lines {
                return lines;
            }
            cur = word.to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() && lines.len() < max_lines {
        lines.push(cur);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_zoom_reverses_smoothly_and_stops_at_150_ms() {
        let mut zoom = DockZoom::default();
        let t = Instant::now();
        let mid = t + Duration::from_millis(75);
        zoom.update(true, t);
        assert_eq!(zoom.scale(t), 1.0);
        assert!((zoom.scale(mid) - 1.04).abs() < 0.001);
        assert_eq!(zoom.scale(t + DOCK_ZOOM_TIME), 1.08);
        zoom.update(false, mid);
        assert!((zoom.scale(mid) - 1.04).abs() < 0.001);
        zoom.update(false, mid + DOCK_ZOOM_TIME);
        assert_eq!(zoom.scale(mid + DOCK_ZOOM_TIME), 1.0);
        assert!(zoom.started.is_none());
    }

    #[test]
    fn notification_typography_scales_and_keeps_the_measured_height() {
        let normal = NotifyMetrics::new(1.0, 1.0);
        assert_eq!(normal.popup_height(1, false, 1.0), 46.0);
        assert_eq!(normal.popup_height(2, false, 1.0), 63.5);
        assert_eq!(normal.popup_height(3, false, 1.0), 81.0);
        assert_eq!(normal.popup_height(1, true, 1.0), 86.0);
        let large = NotifyMetrics::new(1.0, 1.35);
        assert!(large.line >= 25.0);
        assert_eq!(large.popup_height(0, false, 1.0), 46.0);
        assert_eq!(large.popup_height(4, false, 1.0), 81.0);
        let mut ui = UiState::new(AppConfig::default());
        ui.push_notification(sample_message());
        ui.popup_hovered = true;
        let id = ui.notify.popup.as_ref().unwrap().item.id;
        ui.measured_height = Some((ui.notify_layout_key(id, 0), 63.5));
        ui.recompute_notify_layout();
        assert_eq!(ui.notify_popup_rect.unwrap().h, 63.5);
        ui.popup_hovered = false;
        ui.recompute_notify_layout();
        assert_eq!(ui.notify_popup_rect.unwrap().h, 46.0);
    }

    fn sample_message() -> NotifyInput {
        NotifyInput {
            app_id: "zalo".into(),
            app_name: "Zalo".into(),
            badge: "Z".into(),
            accent_hex: "#0068FF".into(),
            title: "Minh Anh".into(),
            body: "Hẹn lúc 15 giờ nhé!".into(),
            time_hm: "14:30".into(),
            tag: None,
            target_hint: "zalo".into(),
            win_notif_id: None,
            is_error: false,
        }
    }

    #[test]
    fn unsuccessful_input_keeps_the_notification_and_unicode_draft() {
        let mut ui = UiState::new(AppConfig::default());
        ui.push_notification(sample_message());
        let id = ui.notify.items[0].id;
        assert!(!ui.finish_notify_reply(id, "Hẹn gặp nhé 👋".into(), false));
        assert!(ui.notify.has_unread());
        ui.start_notify_reply(id, true);
        assert_eq!(ui.edit_buffer, "Hẹn gặp nhé 👋");
        assert_eq!(ui.edit_cursor, ui.edit_buffer.chars().count());
        ui.close_notify_reply();
        assert!(ui.finish_notify_reply(id, "Hẹn gặp nhé 👋".into(), true));
        assert!(!ui.notify.has_unread());
        assert!(!ui.finish_notify_reply(id, String::new(), true));
    }

    #[test]
    fn scroll_does_not_hide_a_reply_on_the_last_row() {
        let mut ui = UiState::new(AppConfig::default());
        for _ in 0..8 {
            ui.push_notification(sample_message());
        }
        ui.notify.toggle_open_app("zalo");
        let id = ui.notify.items[4].id;
        ui.start_notify_reply(id, false);
        ui.scroll_popover(1);
        assert_eq!(ui.popover_scroll, 4);
        assert!(ui.reply_box_visible());
        ui.push_notification(sample_message());
        assert!(ui.reply_box_visible());
        assert_eq!(ui.popover_scroll, 5);
    }

    #[test]
    fn idle_hidden_by_default_and_wakes_only_for_docs_notes_or_toast() {
        let mut ui = UiState::new(AppConfig::default());
        assert!(ui.is_idle_hidden());
        assert!(!ui.is_animating());
        assert!(ui.next_deadline_us().is_none());

        ui.show_toast_hud(ToastKind::PathCopied);
        assert!(!ui.is_idle_hidden());
        assert!(!ui.is_interactive());
        assert!(ui.next_deadline_us().is_some());

        ui.toast = Some((
            ToastKind::NoteSaved,
            Instant::now() - Duration::from_millis(10),
        ));
        ui.tick(0.016);
        assert!(ui.is_idle_hidden());
    }

    #[test]
    fn document_search_keyboard_shortcuts() {
        let mut ui = UiState::new(AppConfig::default());
        ui.open_documents("old".into());
        assert!(!ui.is_idle_hidden());
        assert!(ui.is_interactive());
        assert!(ui.edit_select_all);

        let _ = ui.on_char('a');
        assert_eq!(ui.edit_buffer, "a");
        assert!(!ui.edit_select_all);

        let hit = crate::documents::Hit {
            path: PathBuf::from(r"C:\docs\a.pdf"),
            snippet: None,
            modified: 0,
        };
        {
            let p = ui.documents.as_mut().unwrap();
            p.query = "a".into();
            p.hits = vec![hit.clone()];
        }
        assert_eq!(
            ui.on_char('\r'),
            vec![UiEffect::OpenDocument(hit.path.clone())]
        );
        assert_eq!(
            ui.on_char('\x03'),
            vec![UiEffect::CopyText(hit.path.to_string_lossy().into_owned())]
        );
        assert_eq!(ui.on_char('\n'), vec![UiEffect::RevealDocument(hit.path)]);
        assert_eq!(ui.on_char('\x1b'), vec![UiEffect::CloseDocuments(true)]);
    }

    #[test]
    fn quick_capture_typing_paste_save_and_esc() {
        let mut ui = UiState::new(AppConfig::default());
        ui.open_quick_note();
        assert!(!ui.is_idle_hidden());
        assert!(ui.is_interactive());

        for c in "Mua sua".chars() {
            let _ = ui.on_char(c);
        }
        let _ = ui.on_char('\x01');
        assert!(ui.edit_select_all);
        ui.paste_into_focused_field("Nop bai 10h");
        assert_eq!(ui.edit_buffer, "Nop bai 10h");

        let eff = ui.on_char('\r');
        assert_eq!(eff, vec![UiEffect::SaveQuickNote("Nop bai 10h".into())]);
        assert!(ui.quick_note_open);
        ui.on_quick_note_saved();
        assert!(!ui.quick_note_open);
        assert!(ui.show_toast());

        ui.open_quick_note();
        assert_eq!(ui.on_char('\x1b'), vec![UiEffect::CloseQuickNote]);
        assert!(!ui.quick_note_open);
    }

    #[test]
    fn bottom_right_notify_hides_dock_when_taskbar_hidden_and_wakes_on_reveal() {
        let cfg = AppConfig {
            notify_hide_with_taskbar: true,
            ..Default::default()
        };
        let mut ui = UiState::new(cfg);
        assert_eq!(ui.window_mode(), WindowMode::Hidden);

        ui.push_notification(NotifyInput {
            app_id: "codex".into(),
            app_name: "Codex".into(),
            badge: "CX".into(),
            accent_hex: "#10A37F".into(),
            title: "Đã xong · PieWheel".into(),
            body: "Refactor xong".into(),
            time_hm: "13:30".into(),
            tag: Some("t1".into()),
            target_hint: "antigravity".into(),
            win_notif_id: None,
            is_error: false,
        });
        assert_eq!(ui.window_mode(), WindowMode::BottomRight);
        assert!(!ui.active_notify_rects().is_empty());
        let popup = ui.notify_popup_rect.expect("flush bottom-right popup");
        assert!(
            popup.y + popup.h >= CANVAS_H - 1.0 && popup.x + popup.w >= CANVAS_W - 1.5,
            "popup must sit flush at bottom-right edge, got {:?}",
            popup
        );
        // Khi taskbar ẩn, popup vẫn giữ trọn hai dòng chữ và neo sát đáy.
        assert_eq!((popup.w, popup.h), (380.0, 46.0));
        assert!((popup.y - (CANVAS_H - 46.5)).abs() < 0.1);

        // Khi popup hết và Taskbar vẫn ẩn -> ẩn sạch 0 px
        ui.notify.dismiss_popup();
        ui.recompute_notify_layout();
        assert_eq!(ui.window_mode(), WindowMode::Hidden);

        // Rê chuột mở Taskbar -> khay logo hiện nằm THẲNG BÊN TRONG dải Taskbar dưới đáy (y >= CANVAS_H - 48)
        let (changed, just_rev) = ui.set_taskbar_geometry(
            Some(crate::system::TaskbarGeometry {
                full_height_px: 60,
                exposed_px: 60,
                right_inset_px: 406,
            }),
            120.0,
            false,
        );
        assert!(changed && just_rev);
        assert_eq!(ui.window_mode(), WindowMode::BottomRight);
        let dock_full = ui.notify_dock_rect.expect("dock rect on taskbar");
        assert!(
            dock_full.y >= CANVAS_H - 48.0,
            "dock must sit inside the bottom Taskbar band, got y={}",
            dock_full.y
        );
        assert!(
            dock_full.x + dock_full.w <= CANVAS_W - 320.0,
            "dock must sit cleanly left of TrayNotifyWnd + MuBar buttons"
        );
        assert!(!ui.active_notify_rects().is_empty());

        // Khi Taskbar bắt đầu trượt xuống nửa chừng (exposed = 30px) -> dock trượt theo 1:1 xuống thấp hơn!
        let (changed_mid, _) = ui.set_taskbar_geometry(
            Some(crate::system::TaskbarGeometry {
                full_height_px: 60,
                exposed_px: 30,
                right_inset_px: 406,
            }),
            120.0,
            false,
        );
        assert!(changed_mid);
        let dock_mid = ui.notify_dock_rect.expect("dock slides with taskbar");
        assert!(
            dock_mid.y > dock_full.y + 20.0,
            "dock must slide down 1:1 with Shell_TrayWnd (full={}, mid={})",
            dock_full.y,
            dock_mid.y
        );

        // Khi Taskbar thu ẩn hoàn toàn (exposed = 2px) -> ẩn sạch 0 px không kẹt khựng!
        let _ = ui.set_taskbar_geometry(
            Some(crate::system::TaskbarGeometry {
                full_height_px: 60,
                exposed_px: 2,
                right_inset_px: 406,
            }),
            120.0,
            false,
        );
        assert_eq!(ui.window_mode(), WindowMode::Hidden);
    }

    #[test]
    fn inline_notify_reply_types_submits_and_cleans_up() {
        let mut ui = UiState::new(AppConfig::default());
        ui.push_notification(NotifyInput {
            app_id: "zalo".into(),
            app_name: "Zalo".into(),
            badge: "Z".into(),
            accent_hex: "#0068FF".into(),
            title: "Minh Anh".into(),
            body: "Chiều 3h họp nhé".into(),
            time_hm: "15:00".into(),
            tag: None,
            target_hint: "zalo".into(),
            win_notif_id: Some(77),
            is_error: false,
        });
        let id = ui.notify.items[0].id;
        ui.start_notify_reply(id, true);
        assert!(ui.is_interactive());
        assert_eq!(ui.focused_field, Some(FieldId::NotifyReply));
        for ch in "Ok ban".chars() {
            let _ = ui.on_char(ch);
        }
        // Enter mặc định = điền an toàn (auto_enter = false), không xóa item trước khi win_app mở thành công
        let eff = ui.on_char('\r');
        assert_eq!(
            eff,
            vec![
                UiEffect::EndNotifyReply,
                UiEffect::SendNotifyReply {
                    item_id: id,
                    app_id: "zalo".into(),
                    target_hint: "zalo".into(),
                    title_hint: "Minh Anh".into(),
                    text: "Ok ban".into(),
                    auto_enter: false,
                    win_id: Some(77),
                }
            ]
        );
        assert!(!ui.is_replying());
        assert!(ui.notify.has_unread());

        // Ctrl+Enter (\n) gửi auto_enter = true
        ui.start_notify_reply(id, true);
        for ch in "Chot".chars() {
            let _ = ui.on_char(ch);
        }
        let eff2 = ui.on_char('\n');
        assert_eq!(
            eff2,
            vec![
                UiEffect::EndNotifyReply,
                UiEffect::SendNotifyReply {
                    item_id: id,
                    app_id: "zalo".into(),
                    target_hint: "zalo".into(),
                    title_hint: "Minh Anh".into(),
                    text: "Chot".into(),
                    auto_enter: true,
                    win_id: Some(77),
                }
            ]
        );
    }

    #[test]
    fn popup_hover_pauses_and_expands_multiline_anchored_at_bottom() {
        let mut ui = UiState::new(AppConfig::default());
        ui.push_notification(NotifyInput {
            app_id: "antigravity".into(),
            app_name: "Antigravity".into(),
            badge: "AG".into(),
            accent_hex: "#0EA5E9".into(),
            title: "Hoàn tất · PieWheel".into(),
            body: "Đây là một thông báo rất dài có nhiều chi tiết quan trọng để kiểm tra bung nhiều dòng khi người dùng rê chuột vào popup.".into(),
            time_hm: "15:40".into(),
            tag: Some("t_long".into()),
            target_hint: "antigravity".into(),
            win_notif_id: None,
            is_error: false,
        });
        let p0 = ui.notify_popup_rect.expect("initial compact popup");
        let bottom0 = p0.y + p0.h;
        assert!((p0.h - 46.0).abs() < 0.5);

        // Rê chuột vào giữa Popup -> tạm dừng thanh tiến độ & bung chiều cao, cạnh đáy giữ nguyên!
        let _ = ui.on_mouse_move(p0.x + 40.0, p0.y + 16.0);
        assert!(ui.popup_hovered);
        assert!(ui
            .notify
            .popup
            .as_ref()
            .unwrap()
            .paused_remaining_ms
            .is_some());
        let p1 = ui.notify_popup_rect.expect("expanded popup");
        assert!(
            p1.h == 63.5 || p1.h == 81.0,
            "expected multiline expansion, got {}",
            p1.h
        );
        assert!(
            (p1.y + p1.h - bottom0).abs() < 0.5,
            "bottom edge must stay anchored"
        );

        // Rời chuột -> thu gọn về 46 DIP và chạy tiếp đếm ngược
        ui.on_mouse_leave();
        assert!(!ui.popup_hovered);
        assert!(ui
            .notify
            .popup
            .as_ref()
            .unwrap()
            .paused_remaining_ms
            .is_none());
        let p2 = ui.notify_popup_rect.expect("collapsed popup");
        assert!((p2.h - 46.0).abs() < 0.5);
    }

    #[test]
    fn taskbar_dock_caps_to_three_slots_with_overflow_to_never_overlap_taskbar_apps() {
        let mut ui = UiState::new(AppConfig {
            notify_hide_with_taskbar: true,
            ..Default::default()
        });
        for (app, name) in [
            ("antigravity", "Antigravity"),
            ("gmail", "Gmail"),
            ("zalo", "Zalo"),
            ("codex", "Codex"),
            ("security", "Security"),
            ("discord", "Discord"),
        ] {
            ui.push_notification(NotifyInput {
                app_id: app.into(),
                app_name: name.into(),
                badge: "A".into(),
                accent_hex: "#38BDF8".into(),
                title: format!("Tin từ {name}"),
                body: "Nội dung".into(),
                time_hm: "18:00".into(),
                tag: None,
                target_hint: app.into(),
                win_notif_id: None,
                is_error: false,
            });
        }
        ui.notify.dismiss_popup();
        let _ = ui.set_taskbar_geometry(
            Some(crate::system::TaskbarGeometry {
                full_height_px: 60,
                exposed_px: 60,
                right_inset_px: 406,
            }),
            120.0,
            false,
        );
        // Dù 6 app có tin chưa đọc -> chỉ hiển thị tối đa 3 nút tròn (2 app mới nhất + nút gom `+4`), tổng bề rộng <= 112 DIP!
        assert_eq!(ui.notify_icon_rects.len(), 3);
        assert_eq!(
            ui.notify_icon_rects[2].0,
            dynamic_rust::notify_store::OVERFLOW_APP_ID
        );
        let dock = ui.notify_dock_rect.expect("compact dock");
        assert_eq!(dock.w, 108.0);
        let first = ui.notify_icon_rects[0].1;
        assert_eq!(first.w, 30.0);
        assert_eq!(ui.notify_icon_rects[1].1.x - first.x - first.w, 6.0);
        ui.on_mouse_move(first.x + 15.0, first.y + 15.0);
        assert!(ui.dock_zoom[0].hovered);
        assert!(!ui.dock_zoom[1].hovered);
        ui.config.reduce_motion = true;
        ui.recompute_notify_layout();
        assert_eq!(ui.dock_zoom[0].scale(Instant::now()), 1.0);
        assert_eq!(ui.notify_icon_rects[0].1.w, first.w);
        ui.on_mouse_leave();

        // Mở nhóm gom `+4` -> thấy đủ 4 app còn lại, cuộn được, và Đọc hết chỉ xóa 4 app đó (giữ nguyên 2 app ngoài)
        ui.notify
            .toggle_open_app(dynamic_rust::notify_store::OVERFLOW_APP_ID);
        assert_eq!(ui.notify.open_app_total(), 4);
        ui.on_wheel(-120);
        assert_eq!(ui.popover_scroll, 1);
        let _ = ui
            .notify
            .clear_app(dynamic_rust::notify_store::OVERFLOW_APP_ID);
        assert_eq!(ui.notify.app_summaries().len(), 2);
    }

    #[test]
    fn quick_note_preserves_draft_on_save_error_and_only_closes_on_success() {
        let mut ui = UiState::new(AppConfig::default());
        ui.open_quick_note();
        for ch in "Ghi chú quan trọng".chars() {
            let _ = ui.on_char(ch);
        }
        let eff = ui.on_char('\r');
        assert_eq!(
            eff,
            vec![UiEffect::SaveQuickNote("Ghi chú quan trọng".into())]
        );
        // Chưa tự đóng hay hiện NoteSaved trước khi ghi file thành công!
        assert!(ui.quick_note_open);
        assert!(ui.toast.is_none());
        assert_eq!(ui.edit_buffer, "Ghi chú quan trọng");

        // Khi lỗi ghi file -> giữ nguyên bản nháp + hiển thị lỗi
        ui.on_quick_note_save_error("Access denied".into());
        assert!(ui.quick_note_open);
        assert_eq!(ui.edit_buffer, "Ghi chú quan trọng");
        assert!(ui.quick_note_error.is_some());

        // Khi ghi thành công -> mới đóng & bật NoteSaved
        ui.on_quick_note_saved();
        assert!(!ui.quick_note_open);
        assert!(ui.toast.is_some());
    }

    #[test]
    fn reply_draft_survives_same_tag_and_other_app_popup_without_hijack() {
        let mut ui = UiState::new(AppConfig::default());
        ui.push_notification(NotifyInput {
            app_id: "zalo".into(),
            app_name: "Zalo".into(),
            badge: "Z".into(),
            accent_hex: "#0068FF".into(),
            title: "Minh Anh".into(),
            body: "Đi ăn không?".into(),
            time_hm: "18:00".into(),
            tag: Some("chat_ma".into()),
            target_hint: "zalo".into(),
            win_notif_id: None,
            is_error: false,
        });
        let id1 = ui.notify.items[0].id;
        ui.start_notify_reply(id1, true);
        for ch in "Đi luôn".chars() {
            let _ = ui.on_char(ch);
        }

        // Tin mới từ Messenger tới khi đang gõ Reply Zalo -> giữ nguyên popup Zalo & bản nháp!
        ui.push_notification(NotifyInput {
            app_id: "messenger".into(),
            app_name: "Messenger".into(),
            badge: "M".into(),
            accent_hex: "#0084FF".into(),
            title: "Huy".into(),
            body: "Ping".into(),
            time_hm: "18:01".into(),
            tag: None,
            target_hint: "chrome".into(),
            win_notif_id: None,
            is_error: false,
        });
        assert!(ui.reply_box_visible());
        assert_eq!(ui.notify.popup.as_ref().unwrap().item.app_id, "zalo");
        assert_eq!(ui.edit_buffer, "Đi luôn");

        // Tin mới cùng (zalo, chat_ma) -> rebind mượt sang ID mới, giữ nguyên bản nháp!
        ui.push_notification(NotifyInput {
            app_id: "zalo".into(),
            app_name: "Zalo".into(),
            badge: "Z".into(),
            accent_hex: "#0068FF".into(),
            title: "Minh Anh".into(),
            body: "Nhanh nhé".into(),
            time_hm: "18:02".into(),
            tag: Some("chat_ma".into()),
            target_hint: "zalo".into(),
            win_notif_id: None,
            is_error: false,
        });
        assert!(ui.reply_box_visible());
        assert_eq!(ui.edit_buffer, "Đi luôn");
        let eff = ui.on_char('\r');
        assert!(eff.iter().any(|e| matches!(
            e,
            UiEffect::SendNotifyReply { app_id, text, auto_enter: false, .. }
            if app_id == "zalo" && text == "Đi luôn"
        )));
    }

    #[test]
    fn moving_directly_from_popup_to_icon_resumes_countdown() {
        let mut ui = UiState::new(AppConfig::default());
        ui.set_taskbar_geometry(
            Some(crate::system::TaskbarGeometry {
                full_height_px: 60,
                exposed_px: 60,
                right_inset_px: 405,
            }),
            120.0,
            false,
        );
        ui.push_notification(sample_message());
        let popup = ui.notify_popup_rect.unwrap();
        ui.on_mouse_move(popup.x + 10.0, popup.y + 15.0);
        assert!(ui.popup_hovered);
        let icon = ui.notify_icon_rects[0].1;
        ui.on_mouse_move(icon.x + 10.0, icon.y + 10.0);
        assert!(!ui.popup_hovered);
        assert!(ui
            .notify
            .popup
            .as_ref()
            .unwrap()
            .paused_remaining_ms
            .is_none());
        assert!(ui.notify.hovering_app.is_some());
    }

    #[test]
    fn paused_popup_has_zero_frame_interval_wakeups_after_enter() {
        let mut ui = UiState::new(AppConfig {
            reduce_motion: true,
            ..Default::default()
        });
        ui.push_notification(NotifyInput {
            app_id: "antigravity".into(),
            app_name: "Antigravity".into(),
            badge: "AG".into(),
            accent_hex: "#0EA5E9".into(),
            title: "Xong".into(),
            body: "Chi tiết".into(),
            time_hm: "18:00".into(),
            tag: None,
            target_hint: "antigravity".into(),
            win_notif_id: None,
            is_error: false,
        });
        let p0 = ui.notify_popup_rect.unwrap();
        // Di chuyển shown_at về quá khứ >300ms để qua pha trượt vào
        if let Some(p) = ui.notify.popup.as_mut() {
            p.shown_at = Instant::now() - Duration::from_secs(1);
        }
        let _ = ui.on_mouse_move(p0.x + 20.0, p0.y + 15.0);
        assert!(
            ui.frame_interval_us(60).is_none(),
            "paused popup must not wake at 30Hz"
        );
    }

    #[test]
    fn dock_geometry_never_overflows_bottom_or_tray_in_extreme_edge_cases() {
        let mut ui = UiState::new(AppConfig {
            scale: 1.25,
            notify_hide_with_taskbar: true,
            ..Default::default()
        });
        for i in 0..6 {
            ui.push_notification(NotifyInput {
                app_id: format!("app_{i}"),
                app_name: format!("App {i}"),
                badge: "A".into(),
                accent_hex: "#38BDF8".into(),
                title: "T".into(),
                body: "B".into(),
                time_hm: "18:00".into(),
                tag: None,
                target_hint: "a".into(),
                win_notif_id: None,
                is_error: false,
            });
        }
        ui.notify.dismiss_popup();
        // Ca biên cực đoan từ báo cáo: Taskbar thấp 32 DIP + scale 1.25 + khoảng chừa tray 520 DIP ở 96 DPI
        let _ = ui.set_taskbar_geometry(
            Some(crate::system::TaskbarGeometry {
                full_height_px: 32,
                exposed_px: 32,
                right_inset_px: 520,
            }),
            96.0,
            false,
        );
        let dock = ui.notify_dock_rect.expect("dock in extreme case");
        assert!(
            dock.y + dock.h <= CANVAS_H + 0.01,
            "dock bottom overflow: {:?}",
            dock
        );
        assert!(
            dock.x + dock.w <= CANVAS_W - 520.0 + 0.01,
            "dock tray overlap: {:?}",
            dock
        );
        for (_, ir) in &ui.notify_icon_rects {
            assert!(
                ir.y + ir.h <= CANVAS_H + 0.01,
                "icon bottom overflow: {:?}",
                ir
            );
            assert!(
                ir.x + ir.w <= CANVAS_W - 520.0 + 0.01,
                "icon tray overlap: {:?}",
                ir
            );
        }
    }

    #[test]
    fn binary_search_edit_slice_matches_linear_scan_across_vietnamese_and_emoji() {
        let sample = "Ghi chú tiếng Việt rất dài 🚀🔥 với nhiều dấu tổ hợp và biểu tượng cảm xúc 1234567890 WWWWWWWWWW";
        let chars: Vec<char> = sample.chars().collect();
        let char_w = |c: char| -> f32 {
            if c == 'W' || c as u32 > 0x1F000 {
                14.0
            } else if c.is_ascii() {
                7.5
            } else {
                8.5
            }
        };
        for max_w in [60.0f32, 120.0, 220.0] {
            for caret in 0..=chars.len() {
                let mut lin = 0usize;
                while lin + 1 < caret {
                    let w: f32 = chars[lin..caret].iter().map(|&c| char_w(c)).sum();
                    if w <= max_w {
                        break;
                    }
                    lin += 1;
                }
                let bin = visible_edit_slice_start(caret, |s| {
                    let w: f32 = chars[s..caret].iter().map(|&c| char_w(c)).sum();
                    w <= max_w
                });
                assert_eq!(bin, lin, "mismatch at max_w={max_w}, caret={caret}");
            }
        }
    }

    #[test]
    fn edit_cursor_supports_navigation_mid_insert_delete_and_word_backspace() {
        let mut ui = UiState::new(AppConfig::default());
        ui.open_documents(String::new());
        for ch in "xin chao".chars() {
            let _ = ui.on_char(ch);
        }
        assert_eq!(ui.edit_buffer, "xin chao");
        assert_eq!(ui.edit_cursor, 8);

        // Di chuyển sang trái 4 ký tự -> đứng ngay trước "chao", chèn "bạn " vào giữa
        for _ in 0..4 {
            assert!(ui.on_edit_nav(0x25, false));
        }
        assert_eq!(ui.edit_cursor, 4);
        for ch in "bạn ".chars() {
            let _ = ui.on_char(ch);
        }
        assert_eq!(ui.edit_buffer, "xin bạn chao");

        // VK_DELETE xóa chữ 'c' ngay sau con trỏ
        assert!(ui.on_edit_nav(0x2E, false));
        assert_eq!(ui.edit_buffer, "xin bạn hao");

        // VK_HOME + VK_DELETE xóa 'x', VK_END + Ctrl+Backspace xóa từ cuối "hao"
        assert!(ui.on_edit_nav(0x24, false));
        assert!(ui.on_edit_nav(0x2E, false));
        assert_eq!(ui.edit_buffer, "in bạn hao");
        assert!(ui.on_edit_nav(0x23, false));
        let _ = ui.on_char('\x7f');
        assert_eq!(ui.edit_buffer, "in bạn ");
    }
}
