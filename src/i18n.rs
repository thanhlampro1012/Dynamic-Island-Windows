#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Vi,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("en") {
            Self::En
        } else {
            Self::Vi
        }
    }
}

pub struct Strings {
    pub tray_find_docs: &'static str,
    pub tray_quick_note: &'static str,
    pub tray_open_notes: &'static str,
    pub tray_hide_with_taskbar: &'static str,
    pub tray_clear_notifs: &'static str,
    pub tray_startup: &'static str,
    pub tray_quit: &'static str,
    pub quick_note_title: &'static str,
    pub quick_note_placeholder: &'static str,
    pub quick_save_btn: &'static str,
    pub quick_open_btn: &'static str,
    pub note_saved_hud: &'static str,
    pub path_copied_hud: &'static str,
    pub notify_mark_all_read: &'static str,
}

const VI: Strings = Strings {
    tray_find_docs: "Tìm tài liệu",
    tray_quick_note: "Ghi chú nhanh",
    tray_open_notes: "Mở tệp ghi chú",
    tray_hide_with_taskbar: "Ẩn khay thông báo theo Taskbar",
    tray_clear_notifs: "Xóa hết thông báo",
    tray_startup: "Khởi động cùng Windows",
    tray_quit: "Thoát",
    quick_note_title: "Ghi chú nhanh",
    quick_note_placeholder: "Nhập ghi chú rồi nhấn Enter…",
    quick_save_btn: "Lưu",
    quick_open_btn: "Mở tệp",
    note_saved_hud: "Đã lưu ghi chú",
    path_copied_hud: "Đã chép đường dẫn",
    notify_mark_all_read: "Đọc hết",
};

const EN: Strings = Strings {
    tray_find_docs: "Find documents",
    tray_quick_note: "Quick note",
    tray_open_notes: "Open notes file",
    tray_hide_with_taskbar: "Hide notification dock with Taskbar",
    tray_clear_notifs: "Clear all notifications",
    tray_startup: "Start with Windows",
    tray_quit: "Quit",
    quick_note_title: "Quick note",
    quick_note_placeholder: "Type a note and press Enter…",
    quick_save_btn: "Save",
    quick_open_btn: "Notes",
    note_saved_hud: "Note saved",
    path_copied_hud: "Path copied",
    notify_mark_all_read: "Mark read",
};

pub fn tr(lang: Lang) -> &'static Strings {
    match lang {
        Lang::Vi => &VI,
        Lang::En => &EN,
    }
}
