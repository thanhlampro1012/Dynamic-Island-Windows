//! Hai bảng phụ ở giữa mép trên: Cài đặt (có xem trước) và Lịch sử thông báo.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Settings,
    History,
}

#[derive(Clone, Copy, Debug)]
pub struct SidePanel {
    pub kind: PanelKind,
    /// Dòng đang chọn bằng bàn phím.
    pub row: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum PanelAction {
    Close,
    Step(usize, i32),
    Choose(usize, usize),
    OpenHistory(usize),
    ClearHistory,
}

#[derive(Clone, Copy, PartialEq)]
enum Setting {
    Theme,
    Accent,
    FontScale,
    Glass,
    PopupTime,
    DoNotDisturb,
    ReduceMotion,
    HideBanners,
    Language,
}

const SETTINGS: [Setting; 9] = [
    Setting::Theme,
    Setting::Accent,
    Setting::FontScale,
    Setting::Glass,
    Setting::PopupTime,
    Setting::DoNotDisturb,
    Setting::ReduceMotion,
    Setting::HideBanners,
    Setting::Language,
];
const THEMES: [&str; 3] = ["auto", "dark", "light"];
const ROW: f32 = 29.0;
const HISTORY_ROW: f32 = 46.0;

/// Cộng một nấc rồi làm tròn về bội số của nấc, để không tích sai số thập phân.
fn stepped(value: f32, step: f32, delta: i32, min: f32, max: f32) -> f32 {
    let n = (value / step).round() + delta as f32;
    ((n * step).clamp(min, max) * 100.0).round() / 100.0
}

impl UiState {
    pub fn open_panel(&mut self, kind: PanelKind) {
        self.close_notify_reply();
        self.close_quick_note();
        self.documents = None;
        self.focused_field = None;
        self.panel = Some(SidePanel { kind, row: 0 });
        self.widgets.clear();
        self.dirty = true;
    }

    pub fn close_panel(&mut self) -> bool {
        let was = self.panel.take().is_some();
        if was {
            self.widgets.clear();
            self.dirty = true;
        }
        was
    }

    /// Bảng Cài đặt giữ cỡ chữ cố định để luôn vừa khung. Chỉ phần xem trước đổi theo `fontScale`.
    fn settings_scale(&self) -> f32 {
        self.config.scale.clamp(0.85, 1.05)
    }

    fn preview_metrics(&self) -> NotifyMetrics {
        let s = self.settings_scale();
        NotifyMetrics::new(s, s * self.config.font_scale.clamp(0.85, 1.35))
    }

    fn history_rows(&self) -> usize {
        let s = self.config.scale.clamp(0.85, 1.25);
        (((CANVAS_H - 16.0) / s - 66.0) / HISTORY_ROW)
            .floor()
            .min(7.0) as usize
    }

    pub(super) fn panel_size(&self, panel: SidePanel) -> (f32, f32, f32) {
        match panel.kind {
            PanelKind::Settings => {
                let s = self.settings_scale();
                let h = 72.0 * s
                    + ROW * s * SETTINGS.len() as f32
                    + self.preview_metrics().popup_height(1, false, s);
                (456.0 * s, h.min(CANVAS_H - 16.0), 22.0 * s)
            }
            PanelKind::History => {
                let s = self.config.scale.clamp(0.85, 1.25);
                let rows = self.notify.history.len().clamp(2, self.history_rows());
                (456.0 * s, (66.0 + HISTORY_ROW * rows as f32) * s, 22.0 * s)
            }
        }
    }

    pub fn move_panel_row(&mut self, delta: i32) {
        let history = self.notify.history.len();
        if let Some(p) = self.panel.as_mut() {
            let n = match p.kind {
                PanelKind::Settings => SETTINGS.len(),
                PanelKind::History => history,
            };
            p.row = (p.row as i32 + delta).clamp(0, n.max(1) as i32 - 1) as usize;
            self.dirty = true;
        }
    }

    /// Phím bấm khi bảng đang mở. `None` nghĩa là phím không dùng tới.
    pub fn on_panel_key(&mut self, vk: u32) -> Option<Vec<UiEffect>> {
        let p = self.panel?;
        match (vk, p.kind) {
            (0x1B, _) => Some(vec![UiEffect::ClosePanel]),
            (0x26, _) => {
                self.move_panel_row(-1);
                Some(vec![])
            }
            (0x28, _) => {
                self.move_panel_row(1);
                Some(vec![])
            }
            (0x25, PanelKind::Settings) => Some(self.step_setting(p.row, -1)),
            (0x27 | 0x20 | 0x0D, PanelKind::Settings) => Some(self.step_setting(p.row, 1)),
            (0x0D, PanelKind::History) => Some(self.open_history(p.row)),
            _ => None,
        }
    }

    pub(super) fn on_panel_action(&mut self, action: PanelAction) -> Vec<UiEffect> {
        match action {
            PanelAction::Close => vec![UiEffect::ClosePanel],
            PanelAction::Step(row, delta) => {
                self.select_panel_row(row);
                self.step_setting(row, delta)
            }
            PanelAction::Choose(row, index) => {
                self.select_panel_row(row);
                self.choose_setting(row, index)
            }
            PanelAction::OpenHistory(row) => self.open_history(row),
            PanelAction::ClearHistory => {
                self.notify.history.clear();
                self.select_panel_row(0);
                vec![]
            }
        }
    }

    fn select_panel_row(&mut self, row: usize) {
        if let Some(p) = self.panel.as_mut() {
            p.row = row;
        }
        self.dirty = true;
    }

    fn open_history(&mut self, row: usize) -> Vec<UiEffect> {
        let Some(item) = self.notify.history.get(row).map(|h| h.item.clone()) else {
            return vec![];
        };
        // Mở từ lịch sử cũng tính là đã đọc tin đó.
        self.notify.remove_item(item.id);
        vec![
            UiEffect::ClosePanel,
            UiEffect::FocusAndDismissWinNotif {
                app_id: item.app_id,
                target_hint: item.target_hint,
                title_hint: item.title,
                win_id: item.win_notif_id,
            },
        ]
    }

    /// Lựa chọn hiện tại và số lựa chọn, với các dòng có danh sách cố định.
    fn setting_choice(&self, setting: Setting) -> Option<(Option<usize>, usize)> {
        let c = &self.config;
        match setting {
            Setting::Theme => Some((
                THEMES.iter().position(|t| *t == c.theme).or(Some(0)),
                THEMES.len(),
            )),
            Setting::Accent => Some((
                theme::ACCENTS
                    .iter()
                    .position(|a| a.eq_ignore_ascii_case(&c.accent_color)),
                theme::ACCENTS.len(),
            )),
            Setting::Language => Some((Some((c.language == "en") as usize), 2)),
            _ => None,
        }
    }

    fn choose_setting(&mut self, row: usize, index: usize) -> Vec<UiEffect> {
        match SETTINGS[row] {
            Setting::Theme => self.config.theme = THEMES[index].into(),
            Setting::Accent => self.config.accent_color = theme::ACCENTS[index].into(),
            Setting::Language => self.config.language = ["vi", "en"][index].into(),
            _ => return vec![],
        }
        self.settings_changed()
    }

    fn step_setting(&mut self, row: usize, delta: i32) -> Vec<UiEffect> {
        let setting = SETTINGS[row];
        if let Some((current, n)) = self.setting_choice(setting) {
            let next = match current {
                Some(i) => (i as i32 + delta).rem_euclid(n as i32) as usize,
                None => 0,
            };
            return self.choose_setting(row, next);
        }
        let c = &mut self.config;
        match setting {
            Setting::FontScale => c.font_scale = stepped(c.font_scale, 0.05, delta, 0.85, 1.35),
            Setting::Glass => c.glass_opacity = stepped(c.glass_opacity, 0.05, delta, 0.85, 1.0),
            Setting::PopupTime => {
                let next = c.notify_popup_ms as i64 / 500 + delta as i64;
                c.notify_popup_ms = (next * 500).clamp(2_000, 15_000) as u64;
            }
            Setting::DoNotDisturb => c.do_not_disturb = !c.do_not_disturb,
            Setting::ReduceMotion => c.reduce_motion = !c.reduce_motion,
            Setting::HideBanners => c.notify_hide_windows_banners = !c.notify_hide_windows_banners,
            Setting::Theme | Setting::Accent | Setting::Language => {}
        }
        self.settings_changed()
    }

    fn settings_changed(&mut self) -> Vec<UiEffect> {
        self.refresh_theme();
        self.recompute_notify_layout();
        self.dirty = true;
        vec![UiEffect::ApplySettings]
    }

    pub(super) fn draw_panel(&mut self, r: &mut NativeRenderer, rect: RectF, ty: Type) {
        match self.panel.map(|p| p.kind) {
            Some(PanelKind::Settings) => self.draw_settings(r, rect, ty),
            Some(PanelKind::History) => self.draw_history(r, rect, ty),
            None => {}
        }
    }

    fn push_panel_hit(&mut self, rect: RectF, action: PanelAction) {
        self.widgets.push(HitItem {
            rect,
            action: WidgetAction::Panel(action),
        });
    }

    fn draw_settings(&mut self, r: &mut NativeRenderer, rect: RectF, ty: Type) {
        let th = self.theme;
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let s = self.settings_scale();
        let selected = self.panel.map_or(0, |p| p.row);
        let ui = Type { fs: s, ..ty };
        let x = rect.x + 14.0 * s;
        let w = rect.w - 28.0 * s;
        self.draw_panel_header(
            r,
            tr.settings_title,
            RectF {
                x,
                y: rect.y + 10.0 * s,
                w,
                h: 19.0 * s,
            },
            s,
            ui,
            1.0,
            WidgetAction::Panel(PanelAction::Close),
        );

        let m = self.preview_metrics();
        let preview = RectF {
            x: rect.x + (rect.w - 380.0 * s) * 0.5,
            y: rect.y + 36.0 * s,
            w: 380.0 * s,
            h: m.popup_height(1, false, s),
        };
        self.draw_popup_preview(r, preview, m, s, ty);

        let mut y = preview.y + preview.h + 8.0 * s;
        for (i, setting) in SETTINGS.into_iter().enumerate() {
            let row = RectF {
                x,
                y,
                w,
                h: ROW * s,
            };
            let hot = row.contains(self.mouse_x, self.mouse_y);
            if i == selected || hot {
                let fill = if i == selected {
                    th.selected()
                } else {
                    th.hover()
                };
                r.fill_rounded_rect(row.x, row.y + 1.0, row.w, row.h - 2.0, 7.0 * s, fill);
                if th.contrast && i == selected {
                    r.draw_rounded_rect(
                        row.x,
                        row.y + 1.0,
                        row.w,
                        row.h - 2.0,
                        7.0 * s,
                        1.5,
                        th.accent,
                    );
                }
            }
            let label = match setting {
                Setting::Theme => tr.set_theme,
                Setting::Accent => tr.set_accent,
                Setting::FontScale => tr.set_font,
                Setting::Glass => tr.set_glass,
                Setting::PopupTime => tr.set_popup,
                Setting::DoNotDisturb => tr.tray_dnd,
                Setting::ReduceMotion => tr.set_motion,
                Setting::HideBanners => tr.set_banners,
                Setting::Language => tr.set_language,
            };
            ui.draw(
                r,
                label,
                RectF {
                    x: x + 10.0 * s,
                    w: 200.0 * s,
                    ..row
                },
                theme::TEXT,
                theme::REGULAR,
                th.text,
                TextAlign::Left,
            );
            self.draw_setting_control(r, row, i, setting, s, ui);
            y += ROW * s;
        }
        ui.draw(
            r,
            tr.settings_hint,
            RectF {
                x,
                y: y + 4.0 * s,
                w,
                h: 16.0 * s,
            },
            theme::META,
            theme::REGULAR,
            th.faint,
            TextAlign::Center,
        );
    }

    fn draw_setting_control(
        &mut self,
        r: &mut NativeRenderer,
        row: RectF,
        index: usize,
        setting: Setting,
        s: f32,
        ui: Type,
    ) {
        let th = self.theme;
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let right = row.x + row.w - 8.0 * s;
        let h = 21.0 * s;
        let y = row.y + (row.h - h) * 0.5;
        let c = &self.config;
        let toggle = match setting {
            Setting::DoNotDisturb => Some(c.do_not_disturb),
            Setting::ReduceMotion => Some(c.reduce_motion),
            Setting::HideBanners => Some(c.notify_hide_windows_banners),
            _ => None,
        };
        if let Some(on) = toggle {
            let sw = RectF {
                x: right - 36.0 * s,
                y: row.y + (row.h - 20.0 * s) * 0.5,
                w: 36.0 * s,
                h: 20.0 * s,
            };
            let fill = if on { th.accent } else { th.field };
            r.fill_rounded_rect(sw.x, sw.y, sw.w, sw.h, sw.h * 0.5, fill);
            r.draw_rounded_rect(
                sw.x,
                sw.y,
                sw.w,
                sw.h,
                sw.h * 0.5,
                1.0,
                if on { th.accent } else { th.faint },
            );
            let knob = if on {
                sw.x + sw.w - sw.h * 0.5
            } else {
                sw.x + sw.h * 0.5
            };
            let dot = if on { theme::on_color(fill) } else { th.muted };
            r.fill_circle(knob, sw.y + sw.h * 0.5, 6.5 * s, dot);
            self.push_panel_hit(row, PanelAction::Step(index, 1));
            return;
        }

        if setting == Setting::Accent {
            let current = self.setting_choice(setting).and_then(|(i, _)| i);
            let n = theme::ACCENTS.len();
            for (i, hex) in theme::ACCENTS.iter().enumerate() {
                let cx = right - 10.0 * s - (n - 1 - i) as f32 * 27.0 * s;
                let cy = row.y + row.h * 0.5;
                r.fill_circle(cx, cy, 7.5 * s, Rgba::from_hex(hex, 1.0));
                r.draw_circle(cx, cy, 7.5 * s, 1.0, th.border);
                if current == Some(i) {
                    r.draw_circle(cx, cy, 10.5 * s, 1.8, th.text);
                }
                self.push_panel_hit(
                    RectF {
                        x: cx - 13.0 * s,
                        y: row.y,
                        w: 26.0 * s,
                        h: row.h,
                    },
                    PanelAction::Choose(index, i),
                );
            }
            return;
        }

        if let Some((current, n)) = self.setting_choice(setting) {
            let labels: [&str; 3] = match setting {
                Setting::Theme => [tr.theme_auto, tr.theme_dark, tr.theme_light],
                _ => ["Tiếng Việt", "English", ""],
            };
            let cell = 74.0 * s;
            let track = RectF {
                x: right - cell * n as f32,
                y,
                w: cell * n as f32,
                h,
            };
            r.fill_rounded_rect(track.x, y, track.w, h, 7.0 * s, th.field);
            for (i, label) in labels.iter().take(n).enumerate() {
                let b = RectF {
                    x: track.x + cell * i as f32,
                    y,
                    w: cell,
                    h,
                };
                let on = current == Some(i);
                if on {
                    r.fill_rounded_rect(b.x, b.y, b.w, b.h, 7.0 * s, th.accent);
                }
                ui.draw(
                    r,
                    label,
                    b,
                    theme::META,
                    theme::STRONG,
                    if on {
                        theme::on_color(th.accent)
                    } else {
                        th.muted
                    },
                    TextAlign::Center,
                );
                self.push_panel_hit(
                    RectF {
                        y: row.y,
                        h: row.h,
                        ..b
                    },
                    PanelAction::Choose(index, i),
                );
            }
            return;
        }

        // Nền luôn đặc khi Windows tắt hiệu ứng trong suốt, nên nút chỉnh sẽ không có tác dụng.
        if setting == Setting::Glass && th.solid {
            let w = ui.width(r, tr.set_glass_off, theme::SMALL, theme::REGULAR) + 2.0;
            ui.draw(
                r,
                tr.set_glass_off,
                RectF {
                    x: right - w,
                    w,
                    ..row
                },
                theme::SMALL,
                theme::REGULAR,
                th.muted,
                TextAlign::Left,
            );
            return;
        }

        let value = match setting {
            Setting::FontScale => format!("{:.0}%", self.config.font_scale * 100.0),
            Setting::Glass => format!("{:.0}%", self.config.glass_opacity * 100.0),
            _ => {
                let secs = format!("{:.1}", self.config.notify_popup_ms as f32 / 1000.0);
                let secs = secs.trim_end_matches(".0");
                if self.config.language == "en" {
                    format!("{secs} s")
                } else {
                    format!("{} giây", secs.replace('.', ","))
                }
            }
        };
        let b = 26.0 * s;
        for (label, bx, delta) in [("−", right - 112.0 * s, -1), ("+", right - b, 1)] {
            let rect = RectF { x: bx, y, w: b, h };
            self.draw_button(r, rect, s, ui, label, false);
            self.push_panel_hit(
                RectF {
                    y: row.y,
                    h: row.h,
                    ..rect
                },
                PanelAction::Step(index, delta),
            );
        }
        ui.draw(
            r,
            &value,
            RectF {
                x: right - 86.0 * s,
                y: row.y,
                w: 60.0 * s,
                h: row.h,
            },
            theme::SMALL,
            theme::STRONG,
            th.text,
            TextAlign::Center,
        );
    }

    /// Popup mẫu dùng đúng màu, cỡ chữ và chiều cao dòng của popup thật.
    fn draw_popup_preview(
        &self,
        r: &mut NativeRenderer,
        rect: RectF,
        m: NotifyMetrics,
        s: f32,
        ty: Type,
    ) {
        let th = self.theme;
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let ty = Type {
            fs: s * self.config.font_scale.clamp(0.85, 1.35),
            ..ty
        };
        let zalo = Rgba::from_hex("#0068FF", 1.0);
        let fill = if th.contrast {
            th.surface
        } else {
            theme::mix(th.surface, zalo, 0.16)
        };
        r.fill_rounded_rect(rect.x, rect.y, rect.w, rect.h, 11.0 * s, fill);
        r.draw_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            11.0 * s,
            1.0,
            th.border.fade(if th.contrast { 1.0 } else { 0.6 }),
        );
        r.draw_app_logo(
            "zalo",
            "zalo",
            "Z",
            "#0068FF",
            rect.x + 21.5 * s,
            rect.y + rect.h * 0.5,
            14.5 * s,
            0.74,
            ty.family,
            1.0,
        );
        let tx = rect.x + 45.0 * s;
        let title = RectF {
            x: tx,
            y: rect.y + 3.0 * s,
            w: rect.w * 0.6,
            h: m.popup_title,
        };
        let name = "Nguyễn Diễm Quỳnh";
        ty.draw(
            r,
            name,
            title,
            theme::TEXT,
            theme::STRONG,
            th.text,
            TextAlign::Left,
        );
        let nw = ty.width(r, name, theme::TEXT, theme::STRONG);
        ty.draw(
            r,
            "Zalo",
            RectF {
                x: tx + nw + 8.0 * s,
                y: title.y + ty.drop(theme::META),
                w: 60.0 * s,
                ..title
            },
            theme::META,
            theme::REGULAR,
            th.muted,
            TextAlign::Left,
        );
        ty.draw(
            r,
            tr.sample_body,
            RectF {
                x: tx,
                y: title.y + title.h,
                w: rect.w - 57.0 * s,
                h: m.popup_line,
            },
            theme::TEXT,
            self.body_weight(),
            th.text,
            TextAlign::Left,
        );
    }

    fn draw_history(&mut self, r: &mut NativeRenderer, rect: RectF, ty: Type) {
        let th = self.theme;
        let vi = Lang::from_code(&self.config.language) == Lang::Vi;
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let s = self.config.scale.clamp(0.85, 1.25);
        let selected = self.panel.map_or(0, |p| p.row);
        let x = rect.x + 14.0 * s;
        let w = rect.w - 28.0 * s;
        let head = RectF {
            x,
            y: rect.y + 10.0 * s,
            w,
            h: 19.0 * s,
        };
        self.draw_panel_header(
            r,
            tr.tray_history,
            head,
            s,
            ty,
            1.0,
            WidgetAction::Panel(PanelAction::Close),
        );
        let total = self.notify.history.len();
        if total == 0 {
            ty.draw(
                r,
                tr.history_empty,
                RectF {
                    y: rect.y + 34.0 * s,
                    h: rect.h - 50.0 * s,
                    ..head
                },
                theme::TEXT,
                theme::REGULAR,
                th.muted,
                TextAlign::Center,
            );
            return;
        }
        let clear = RectF {
            x: x + w - 128.0 * s,
            y: head.y,
            w: 86.0 * s,
            h: head.h,
        };
        self.draw_button(r, clear, s, ty, tr.history_clear, false);
        self.push_panel_hit(clear, PanelAction::ClearHistory);

        let rows = self.history_rows().min(total);
        let first = selected.saturating_sub(rows - 1);
        let entries: Vec<_> = self
            .notify
            .history
            .iter()
            .enumerate()
            .skip(first)
            .take(rows)
            .map(|(i, h)| (i, h.clone()))
            .collect();
        let mut y = rect.y + 38.0 * s;
        for (i, entry) in entries {
            let it = &entry.item;
            let row = RectF {
                x,
                y,
                w,
                h: (HISTORY_ROW - 2.0) * s,
            };
            if i == selected || row.contains(self.mouse_x, self.mouse_y) {
                let fill = if i == selected {
                    th.selected()
                } else {
                    th.hover()
                };
                r.fill_rounded_rect(row.x, row.y, row.w, row.h, 8.0 * s, fill);
                if th.contrast && i == selected {
                    r.draw_rounded_rect(row.x, row.y, row.w, row.h, 8.0 * s, 1.5, th.accent);
                }
            }
            r.draw_app_logo(
                &it.app_id,
                &it.target_hint,
                &it.badge,
                &it.accent_hex,
                x + 21.0 * s,
                y + row.h * 0.5,
                13.0 * s,
                0.74,
                ty.family,
                1.0,
            );
            let right = x + w - 8.0 * s;
            let secs = entry.at.elapsed().as_secs();
            let when = if secs < 43_200 {
                it.time_hm.clone()
            } else {
                age_text(vi, secs)
            };
            let when = format!("{}  ·  {when}", it.app_name);
            let mw = ty.width(r, &when, theme::META, theme::REGULAR).min(w * 0.4);
            let line = RectF {
                x: right - mw,
                y: y + 3.0 * s + ty.drop(theme::META),
                w: mw + 1.0,
                h: 20.0 * s,
            };
            ty.draw(
                r,
                &when,
                line,
                theme::META,
                theme::REGULAR,
                th.muted,
                TextAlign::Left,
            );
            let mut tx = x + 42.0 * s;
            let title_y = y + 3.0 * s;
            if it.is_error {
                r.draw_alert_icon(tx + 6.0 * s, title_y + 10.0 * s, 6.0 * s, th.error);
                tx += 17.0 * s;
            }
            let title = if it.title.is_empty() {
                &it.app_name
            } else {
                &it.title
            };
            ty.draw(
                r,
                title,
                RectF {
                    x: tx,
                    y: title_y,
                    w: line.x - tx - 10.0 * s,
                    h: 20.0 * s,
                },
                theme::TEXT,
                theme::STRONG,
                if it.is_error { th.error } else { th.text },
                TextAlign::Left,
            );
            ty.draw(
                r,
                &it.body,
                RectF {
                    x: x + 42.0 * s,
                    y: y + 23.0 * s,
                    w: right - x - 42.0 * s,
                    h: 18.0 * s,
                },
                theme::SMALL,
                theme::REGULAR,
                th.muted,
                TextAlign::Left,
            );
            self.push_panel_hit(row, PanelAction::OpenHistory(i));
            y += HISTORY_ROW * s;
        }
        let hint = if total > rows {
            format!(
                "{}  ·  {}–{}/{total}",
                tr.history_hint,
                first + 1,
                first + rows
            )
        } else {
            tr.history_hint.to_string()
        };
        ty.draw(
            r,
            &hint,
            RectF {
                x,
                y: rect.y + rect.h - 23.0 * s,
                w,
                h: 16.0 * s,
            },
            theme::META,
            theme::REGULAR,
            th.faint,
            TextAlign::Center,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_change_with_the_keyboard_and_stay_in_range() {
        let mut ui = UiState::new(AppConfig::default());
        ui.open_panel(PanelKind::Settings);
        assert_eq!(ui.window_mode(), WindowMode::TopCenter);
        assert!(ui.is_interactive());
        // Giao diện: auto -> dark -> light -> auto
        for want in ["dark", "light", "auto"] {
            assert_eq!(ui.on_panel_key(0x27), Some(vec![UiEffect::ApplySettings]));
            assert_eq!(ui.config.theme, want);
        }
        ui.move_panel_row(2);
        for _ in 0..20 {
            ui.on_panel_key(0x27);
        }
        assert_eq!(ui.config.font_scale, 1.35);
        for _ in 0..20 {
            ui.on_panel_key(0x25);
        }
        assert_eq!(ui.config.font_scale, 0.85);
        ui.move_panel_row(100);
        ui.on_panel_key(0x20);
        assert_eq!(ui.config.language, "en");
        assert_eq!(ui.on_panel_key(0x1B), Some(vec![UiEffect::ClosePanel]));
    }

    #[test]
    fn panels_fit_the_canvas_at_every_scale() {
        for scale in [0.85, 1.0, 1.25] {
            for font_scale in [0.85, 1.0, 1.35] {
                let mut ui = UiState::new(AppConfig {
                    scale,
                    font_scale,
                    ..Default::default()
                });
                for _ in 0..40 {
                    ui.push_notification(NotifyInput {
                        app_id: "zalo".into(),
                        app_name: "Zalo".into(),
                        badge: "Z".into(),
                        accent_hex: "#0068FF".into(),
                        title: "Minh Anh".into(),
                        body: format!("tin {}", ui.notify.history.len()),
                        time_hm: "14:30".into(),
                        tag: None,
                        target_hint: "zalo".into(),
                        win_notif_id: None,
                        is_error: false,
                    });
                }
                for kind in [PanelKind::Settings, PanelKind::History] {
                    let (w, h, _) = ui.panel_size(SidePanel { kind, row: 0 });
                    assert!(w <= CANVAS_W - 16.0, "{kind:?} {scale} {w}");
                    // Khi bị cắt bớt chiều cao, dòng cuối sẽ tràn khỏi khung.
                    let s = ui.settings_scale();
                    let natural = match kind {
                        PanelKind::Settings => {
                            72.0 * s
                                + ROW * s * SETTINGS.len() as f32
                                + ui.preview_metrics().popup_height(1, false, s)
                        }
                        PanelKind::History => h,
                    };
                    assert!(natural <= CANVAS_H - 16.0, "{kind:?} {scale} {natural}");
                }
            }
        }
    }

    #[test]
    fn history_opens_the_app_and_marks_the_message_read() {
        let mut ui = UiState::new(AppConfig::default());
        ui.push_notification(NotifyInput {
            app_id: "zalo".into(),
            app_name: "Zalo".into(),
            badge: "Z".into(),
            accent_hex: "#0068FF".into(),
            title: "Minh Anh".into(),
            body: "Chào".into(),
            time_hm: "14:30".into(),
            tag: None,
            target_hint: "zalo".into(),
            win_notif_id: Some(9),
            is_error: false,
        });
        ui.open_panel(PanelKind::History);
        let eff = ui.on_panel_key(0x0D).unwrap();
        assert_eq!(eff[0], UiEffect::ClosePanel);
        assert!(matches!(
            eff[1],
            UiEffect::FocusAndDismissWinNotif {
                win_id: Some(9),
                ..
            }
        ));
        assert!(!ui.notify.has_unread());
        assert_eq!(ui.notify.history.len(), 1);
    }
}
