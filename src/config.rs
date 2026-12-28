use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Cấu hình cho PieWheel Companion + Trung tâm Thông báo góc dưới-phải.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    /// Chỉ đọc để nhận ra bộ màu mặc định cũ. Giao diện hiện dùng `theme`.
    #[serde(skip_serializing)]
    pub glass_preset: String,
    /// "auto" (theo Windows), "dark" hoặc "light".
    pub theme: String,
    pub glass_opacity: f32,
    pub accent_color: String,
    pub scale: f32,
    pub font_family: String,
    pub font_scale: f32,
    pub font_weight: u16,
    pub font_sharpness: String,
    pub reduce_motion: bool,
    pub document_timeout_ms: u64,
    pub document_filter: String,
    pub recent_documents: Vec<PathBuf>,
    pub notes_path: String,
    pub fullscreen_auto_hide: bool,
    pub ghost_mode: bool,
    pub start_with_windows: bool,
    pub language: String,
    // --- Cài đặt Thông báo sát mép phải ---
    pub notify_enabled: bool,
    /// Không làm phiền: tin vẫn vào khay và lịch sử, chỉ không bật popup.
    pub do_not_disturb: bool,
    pub notify_popup_ms: u64,
    pub notify_hover_delay_ms: u64,
    pub notify_hide_with_taskbar: bool,
    pub notify_hide_windows_banners: bool,
    pub banner_backup: HashMap<String, i32>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            glass_preset: "midnight".to_string(),
            theme: "auto".to_string(),
            glass_opacity: 0.90,
            accent_color: "#81CFFF".to_string(),
            scale: 1.0,
            font_family: "Segoe UI Variable Text".to_string(),
            font_scale: 1.0,
            font_weight: 400,
            font_sharpness: "crisp".to_string(),
            reduce_motion: false,
            document_timeout_ms: 8000,
            document_filter: "all".to_string(),
            recent_documents: Vec::new(),
            notes_path: String::new(),
            fullscreen_auto_hide: true,
            ghost_mode: false,
            start_with_windows: false,
            language: "vi".to_string(),
            notify_enabled: true,
            do_not_disturb: false,
            notify_popup_ms: 4500,
            notify_hover_delay_ms: 650,
            notify_hide_with_taskbar: true,
            notify_hide_windows_banners: true,
            banner_backup: HashMap::new(),
        }
    }
}

fn config_file_path() -> &'static Path {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let base = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        base.join("DynamicRust").join("config.json")
    })
}

pub fn load_config() -> AppConfig {
    load_config_from(config_file_path())
}

fn load_config_from(path: &Path) -> AppConfig {
    match fs::metadata(path) {
        Ok(meta) => {
            if meta.len() <= 262_144 {
                if let Ok(content) = fs::read_to_string(path) {
                    if let Ok(mut parsed) = serde_json::from_str::<AppConfig>(&content) {
                        migrate_default_theme(&mut parsed);
                        return parsed;
                    }
                }
            }
            // File cấu hình tồn tại nhưng bị hỏng JSON / không đọc được:
            // TUYỆT ĐỐI không ghi đè file gốc -> tạo bản sao lưu .corrupt.bak để khôi phục notesPath & bannerBackup!
            let bak = path.with_extension("json.corrupt.bak");
            let _ = fs::copy(path, &bak);
            AppConfig::default()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let default = AppConfig::default();
            let _ = save_config_to(path, &default);
            default
        }
        Err(_) => AppConfig::default(),
    }
}

// Chỉ chuyển bộ màu và độ đậm mặc định cũ. Giữ tùy chỉnh của người dùng.
fn migrate_default_theme(cfg: &mut AppConfig) {
    if cfg.glass_preset == "github-dark-dimmed"
        && cfg.accent_color.eq_ignore_ascii_case("#38bdf8")
        && cfg.font_weight == 500
        && cfg.font_family == "Segoe UI Variable Text"
    {
        let theme = AppConfig::default();
        cfg.glass_preset = theme.glass_preset;
        cfg.accent_color = theme.accent_color;
        cfg.font_weight = theme.font_weight;
    }
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    save_config_to(config_file_path(), cfg)
}

fn save_config_to(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    // Nếu đích đang bị khóa, giữ nguyên file gốc thay vì xóa trước khi ghi lại.
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_migrate_the_original_theme_defaults() {
        let mut old = AppConfig {
            glass_preset: "github-dark-dimmed".into(),
            font_weight: 500,
            accent_color: "#38bdf8".into(),
            font_scale: 1.25,
            ..Default::default()
        };
        let mut custom = old.clone();
        custom.accent_color = "#CC7733".into();
        migrate_default_theme(&mut old);
        assert_eq!(old.font_weight, 400);
        assert_eq!(old.accent_color, "#81CFFF");
        assert_eq!(old.font_scale, 1.25);
        migrate_default_theme(&mut custom);
        assert_eq!(custom.font_weight, 500);
        assert_eq!(custom.accent_color, "#CC7733");
    }

    #[test]
    fn corrupt_config_is_backed_up_and_not_overwritten_with_defaults() {
        let dir = std::env::temp_dir().join(format!("dynamicrust_cfg_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("config.json");
        let raw = r#"{ "notesPath": "D:\\MyNotes.md", broken_json "#;
        fs::write(&path, raw).expect("write corrupt config");

        let cfg = load_config_from(&path);
        assert!(cfg.notes_path.is_empty());
        // File gốc phải còn nguyên vẹn, kèm bản sao .corrupt.bak
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        let bak = path.with_extension("json.corrupt.bak");
        assert_eq!(fs::read_to_string(&bak).unwrap(), raw);

        let _ = fs::remove_dir_all(&dir);
    }
}
