use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    // Never autosave fallback settings over a file we could not load.
    #[serde(skip)]
    pub(crate) load_failed: bool,
    pub glass_preset: String, // "github-dark-dimmed" | "liquid" | "frosted" | "smoked" | "crystal"
    pub glass_opacity: f32,   // 0.20..0.88
    pub specular_intensity: f32, // 0.0..1.0
    pub shadow_intensity: f32, // 0.0..1.0 (0.0 = Off)
    pub accent_color: String, // hex color
    pub dock_position: String, // "taskbar-left" | "top-center" | "top-left" | "top-right" | "custom"
    pub top_offset: i32,       // 0..60
    pub horizontal_offset: i32, // -300..300
    pub custom_x: i32,         // legacy primary-monitor DIP anchor X (-1 = unset)
    pub custom_y: i32,         // legacy primary-monitor DIP anchor Y (-1 = unset)
    pub custom_screen_x: Option<i32>, // multi-monitor virtual-screen physical anchor X (supports negative coords)
    pub custom_screen_y: Option<i32>, // multi-monitor virtual-screen physical anchor Y (supports negative coords)
    pub monitor_anchor_x: Option<i32>, // virtual-screen physical X identifying the target monitor for presets
    pub monitor_anchor_y: Option<i32>, // virtual-screen physical Y identifying the target monitor for presets
    pub scale: f32,                    // 0.85..1.25
    pub hover_to_open: bool,           // auto-expand on hover
    pub hover_open_delay_ms: u32,      // 0..1000
    pub instant_collapse: bool,        // collapse immediately when cursor leaves border
    pub auto_collapse_ms: u32,         // 0..12000 (used when instant_collapse is false)
    pub clock_24h: bool,
    pub show_clock: bool,
    pub show_battery: bool,
    pub show_sys_stats: bool,
    pub show_media_in_idle: bool,
    pub web_browsing_mode: bool, // auto-ignore short social/feed video sounds (TikTok, Reels, Threads, Shorts)
    pub show_lyrics: bool, // show live synced lyrics in collapsed pill (hides EQ & right widgets)
    pub lyrics_show_icon: bool, // show album art circle on left of lyric pill (false = pure centered lyrics)
    pub lyrics_idle_lines: u8,  // 1..=3 lines visible in collapsed lyric pill
    pub lyrics_dynamic_width: bool, // true = spring-stretch pill width to each sentence; false = fixed per-song width
    pub lyrics_align: String,       // "left" | "center" | "right"
    pub lyrics_transition: String, // "fade" | "slide" | "wipe" | "karaoke" | "none" (1-line compact mode)
    pub lyrics_transition_speed: f32, // 0.3..2.5 (1.0 = normal ~320ms, <1 slower, >1 snappier)
    pub lyrics_offset_secs: f32, // -60.0..60.0s wired/default sync offset (+delays lyrics, -advances)
    pub lyrics_bt_offset_secs: f32, // -60.0..60.0s automatic Bluetooth output sync offset
    pub auto_bt_lyrics_offset: bool, // switch offset automatically when default output is Bluetooth
    pub song_lyrics_offsets: BTreeMap<String, f32>, // per-track saved fine-tune offset ("yt:<videoId>" or "title|artist")
    pub visualizer_style: String, // "bars" (WASAPI FFT) | "pulse" (beat orb) | "classic" (lightweight sine)
    pub progress_style: String,   // "wavy" | "slim"
    pub island_shape: String,     // "pill" | "notch" (flush top bezel)
    pub ctrl_click_through: bool, // hold Ctrl while hovering to pass clicks through Island
    pub show_system_huds: bool,   // CapsLock/NumLock, laptop brightness, USB/Bluetooth device HUDs
    pub lock_position: bool,      // lock Island position in place (prevent accidental drag-move)
    pub auto_hide_edge: bool,     // auto-tuck pill into top screen edge when idle, reveal on hover
    pub magnetic_snap: bool, // magnetically snap pill to top-center/corners/edges while dragging
    pub document_timeout_ms: u64,
    pub document_cli: Option<PathBuf>,
    pub document_compact: bool,
    pub document_filter: String,
    pub recent_documents: Vec<std::path::PathBuf>,
    pub document_opens: std::collections::HashMap<PathBuf, u32>,
    pub pinned_files: Vec<String>, // persisted File Drop Shelf references (never copied/moved)
    pub pinned_clips: Vec<String>, // persisted pinned clipboard snippets
    pub notes_path: String,        // optional custom path for Quick Capture markdown notes
    pub show_clipboard_preview: bool,
    pub online_clip_translation: bool,
    pub show_live_activities: bool, // show active downloads and quick countdown timers in collapsed pill
    pub dnd_mode: bool,             // silence notification popups
    pub show_volume_hud: bool,
    pub ambient_glow: bool,
    pub enable_island: bool,
    // Performance & Typography (auto-matched to display Hz; simplified from technical toggles)
    pub target_fps: u32,            // 0 = Auto (monitor native Hz)
    pub hit_test_hz: u32,           // 0 = Auto (monitor native Hz up to 360)
    pub uncap_fps: bool,            // always false unless manually edited in JSON
    pub animation_speed: f32,       // 0.3..2.0 (1.0 = normal, >1 = snappier)
    pub reduce_motion: bool,        // disable spring animations
    pub memory_mode: String,        // "ultra-low"
    pub font_family: String,        // "Segoe UI Variable Text" | "Inter" | custom
    pub font_scale: f32,            // 0.85..1.35
    pub font_weight: u16,           // 400..700
    pub font_sharpness: String,     // "crisp" | "smooth" | "native"
    pub show_fps_overlay: bool,     // kept for test compatibility, defaults false
    pub fullscreen_auto_hide: bool, // auto-hide when a fullscreen game or video is active
    pub ghost_mode: bool,           // exclude Island from screenshots / screen capture
    pub show_privacy_dots: bool,    // show green (camera) / orange (mic) privacy dots
    pub show_notifications: bool,   // show Dynamic Island popups for IG/FB/Messenger/Windows toasts
    pub notif_duration_ms: u32,     // 2000..15000ms auto-dismiss delay for notifications
    pub start_with_windows: bool,   // launch automatically on Windows login
    pub language: String,           // "vi" | "en"
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            load_failed: false,
            glass_preset: "github-dark-dimmed".to_string(),
            glass_opacity: 0.78,
            specular_intensity: 0.35,
            shadow_intensity: 0.45,
            accent_color: "#539bf5".to_string(),
            dock_position: "top-center".to_string(),
            top_offset: 10,
            horizontal_offset: 0,
            custom_x: -1,
            custom_y: -1,
            custom_screen_x: None,
            custom_screen_y: None,
            monitor_anchor_x: None,
            monitor_anchor_y: None,
            scale: 1.0,
            hover_to_open: true,
            hover_open_delay_ms: 90,
            instant_collapse: true,
            auto_collapse_ms: 120,
            clock_24h: true,
            show_clock: true,
            show_battery: true,
            show_sys_stats: false,
            show_media_in_idle: true,
            web_browsing_mode: true,
            show_lyrics: true,
            lyrics_show_icon: false,
            lyrics_idle_lines: 1,
            lyrics_dynamic_width: true,
            lyrics_align: "center".to_string(),
            lyrics_transition: "fade".to_string(),
            lyrics_transition_speed: 1.0,
            lyrics_offset_secs: 0.0,
            lyrics_bt_offset_secs: 0.22,
            auto_bt_lyrics_offset: true,
            song_lyrics_offsets: BTreeMap::new(),
            visualizer_style: "bars".to_string(),
            progress_style: "wavy".to_string(),
            island_shape: "pill".to_string(),
            ctrl_click_through: true,
            show_system_huds: true,
            lock_position: false,
            auto_hide_edge: false,
            magnetic_snap: true,
            document_timeout_ms: 8000,
            document_cli: None,
            document_compact: false,
            document_filter: "all".into(),
            recent_documents: Vec::new(),
            document_opens: Default::default(),
            pinned_files: Vec::new(),
            pinned_clips: Vec::new(),
            notes_path: String::new(),
            show_clipboard_preview: true,
            online_clip_translation: false,
            show_live_activities: true,
            dnd_mode: false,
            show_volume_hud: true,
            ambient_glow: true,
            enable_island: true,
            target_fps: 0,
            hit_test_hz: 0,
            uncap_fps: false,
            animation_speed: 1.0,
            reduce_motion: false,
            memory_mode: "ultra-low".to_string(),
            font_family: "Segoe UI Variable Text".to_string(),
            font_scale: 1.0,
            font_weight: 500,
            font_sharpness: "crisp".to_string(),
            show_fps_overlay: false,
            fullscreen_auto_hide: true,
            ghost_mode: false,
            show_privacy_dots: true,
            show_notifications: true,
            notif_duration_ms: 5000,
            start_with_windows: false,
            language: "vi".to_string(),
        }
    }
}

fn config_file_path() -> &'static Path {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(build_config_file_path)
}

fn build_config_file_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("DynamicRust").join("config.json")
}

const MAX_CONFIG_BYTES: u64 = 262_144;

fn read_config(path: &Path) -> Result<Option<AppConfig>, String> {
    match fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(meta) if meta.len() > MAX_CONFIG_BYTES => return Err("Config too large".into()),
        Ok(_) => {}
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut parsed: AppConfig = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    parsed.retain_document_history();
    Ok(Some(parsed))
}

pub fn load_config() -> AppConfig {
    load_from(config_file_path())
}

fn load_from(path: &Path) -> AppConfig {
    match read_config(path) {
        Ok(Some(cfg)) => cfg,
        Ok(None) => {
            let cfg = AppConfig::default();
            let _ = save_to(path, &cfg);
            cfg
        }
        Err(_) => AppConfig {
            load_failed: true,
            ..AppConfig::default()
        },
    }
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    save_to(config_file_path(), cfg)
}

fn save_to(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    if cfg.load_failed {
        return Err("Reload config before saving".into());
    }
    // A reset or import may supply a fresh config while the original is unreadable.
    read_config(path)?;
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    if json.len() as u64 > MAX_CONFIG_BYTES {
        return Err("Config too large".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

#[cfg(test)]
mod persistence_tests {
    #[test]
    fn translation_requires_explicit_opt_in_even_after_upgrade() {
        assert!(!AppConfig::default().can_translate_clip());
        let mut cfg: AppConfig = serde_json::from_str(r#"{"showClipboardPreview":true}"#).unwrap();
        assert!(cfg.show_clipboard_preview);
        assert!(!cfg.can_translate_clip());
        cfg.online_clip_translation = true;
        let saved = serde_json::to_string(&cfg).unwrap();
        assert!(serde_json::from_str::<AppConfig>(&saved)
            .unwrap()
            .can_translate_clip());
        cfg.show_clipboard_preview = false;
        assert!(!cfg.can_translate_clip());
    }

    use super::*;

    #[test]
    fn preserve_bad_config_even_on_autosave_and_recover_after_reload() {
        let path = std::env::temp_dir().join(format!(
            "island-config-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let fresh = load_from(&path);
        assert!(!fresh.load_failed);
        let good = fs::read(&path).unwrap();
        for bad in [
            b"{".to_vec(),
            vec![0xff],
            vec![b' '; MAX_CONFIG_BYTES as usize + 1],
        ] {
            fs::write(&path, &bad).unwrap();
            let fallback = load_from(&path);
            assert!(save_to(&path, &fallback).is_err());
            assert!(save_to(&path, &fresh).is_err());
            assert_eq!(fs::read(&path).unwrap(), bad);
            fs::write(&path, &good).unwrap();
            assert!(save_to(&path, &fallback).is_err());
            save_to(&path, &load_from(&path)).unwrap();
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let _lock = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&path)
                .unwrap();
            assert!(save_to(&path, &fresh).is_err());
            assert_eq!(fs::read(&path).unwrap(), good);
        }
        fs::remove_file(path).unwrap();
    }
}

impl AppConfig {
    pub fn can_translate_clip(&self) -> bool {
        self.show_clipboard_preview && self.online_clip_translation
    }

    pub fn retain_document_history(&mut self) {
        self.document_opens
            .retain(|path, _| self.recent_documents.contains(path));
    }

    pub fn record_document_open(&mut self, path: PathBuf) {
        self.recent_documents.retain(|p| p != &path);
        let count = self.document_opens.entry(path.clone()).or_default();
        *count = count.saturating_add(1);
        self.recent_documents.insert(0, path);
        self.recent_documents.truncate(5);
        self.retain_document_history();
    }
}

#[cfg(test)]
mod document_history_tests {
    use super::*;

    #[test]
    fn persisted_counts_never_outlive_recent_documents() {
        let mut cfg = AppConfig::default();
        let file = PathBuf::from("doc.pdf");
        cfg.record_document_open(file.clone());
        cfg.record_document_open(file.clone());
        let mut restored: AppConfig =
            serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
        assert_eq!(restored.document_opens[&file], 2);
        for i in 0..5 {
            restored.record_document_open(format!("file{i}.pdf").into());
        }
        assert!(!restored.document_opens.contains_key(&file));
        restored.recent_documents.clear();
        restored.retain_document_history();
        assert!(restored.document_opens.is_empty());
    }
}
