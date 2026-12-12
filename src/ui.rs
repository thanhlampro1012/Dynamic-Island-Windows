use crate::audio::{AudioDevice, VolumeState};
use crate::clipboard::{ClipPreview, ClipboardHistory};
use crate::config::AppConfig;
use crate::i18n::{self, Lang};
use crate::live_activity::{parse_quick_timer, LiveActivity};
use crate::lyrics::{LyricStatus, TrackLyrics};
use crate::media::{MediaCommand, MediaInfo};
use crate::notifications::NotifBanner;
use crate::perf::HardwareProfile;
use crate::renderer::{DecodedArt, NativeRenderer, Rgba, TextAlign};
use crate::system::SystemStats;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const CANVAS_W: f32 = 640.0;
pub const CANVAS_H: f32 = 460.0;
pub const BOTTOM_PAD: f32 = 5.0;

#[derive(Clone, Copy, Debug)]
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StudioTab {
    Engine,
    Glass,
    Island,
}

#[derive(Clone, Debug)]
pub enum SystemHudKind {
    CapsLock(bool),
    NumLock(bool),
    Brightness(u8),
    DeviceConnected(String),
    DeviceDisconnected(String),
    FocusComplete,
    MicMute(bool),
    QuickNoteSaved,
    QuickTimerStarted(String),
    ClipCopied,
    ClipPasted,
    ClipColor { hex: String, r: u8, g: u8, b: u8 },
    ClipMath { expr: String, result: String },
    ClipTranslate { translated: String },
    DownloadDone(String),
    /// Thông báo từ PieWheel (nộp bài, OCR, ghim ảnh…) — xem `piewheel_link`.
    PieWheel {
        title: String,
        body: String,
        error: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExpandedPanel {
    Media,
    Clipboard,
    Quick,
    Focus,
    Shelf,
    Perf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldId {
    AnimSpeed,
    LyricsTransSpeed,
    LyricsOffset,
    LyricsBtOffset,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    NotifDuration,
    IslandScale,
    QuickCapture,
    DocumentQuery,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SliderId {
    Seek,
    Volume,
    AnimSpeed,
    LyricsTransSpeed,
    LyricsOffset,
    LyricsBtOffset,
    FontScale,
    FontWeight,
    GlassOpacity,
    Specular,
    Shadow,
    HoverDelay,
    AutoCollapse,
    NotifDuration,
    IslandScale,
}

#[derive(Clone, Debug)]
pub enum WidgetAction {
    MediaPrev,
    MediaToggle,
    MediaNext,
    MediaSwitch,
    ActivateMediaSource,
    ToggleMute,
    ToggleAudioPicker,
    SelectAudioDevice(String),
    OpenStudio,
    CloseStudio,
    CollapseAll,
    SelectTab(StudioTab),
    ResetConfig,
    ToggleReduceMotion,
    SetFontSharpness(&'static str),
    SetFontFamily(&'static str),
    SetGlassPreset(&'static str),
    ToggleAmbientGlow,
    SetAccent(&'static str),
    SetDockPosition(&'static str),
    ToggleHoverOpen,
    ToggleInstantCollapse,
    ToggleLyrics,
    ToggleLyricsIcon,
    ToggleWebBrowsingMode,
    SetLyricsIdleLines(u8),
    ToggleLyricsDynamicWidth,
    SetLyricsAlign(&'static str),
    SetLyricsTransition(&'static str),
    ToggleAutoBtLyricsOffset,
    NudgeSongLyricOffset(f32),
    ResetSongLyricOffset,
    SetVisualizerStyle(&'static str),
    SetProgressStyle(&'static str),
    SetIslandShape(&'static str),
    ToggleCtrlClickThrough,
    ToggleAutoHideEdge,
    ToggleMagneticSnap,
    ToggleSystemHuds,
    ToggleLockPosition,
    SelectExpandedPanel(ExpandedPanel),
    FocusToggleRun,
    FocusReset,
    FocusSetMinutes(u32),
    ShelfOpenFile(usize),
    ShelfDragFile(usize),
    ShelfRemoveFile(usize),
    ShelfClearAll,
    ToggleClock,
    ToggleClock24h,
    ToggleSysStats,
    ToggleBattery,
    TogglePrivacyDots,
    ToggleNotifications,
    OpenNotif,
    DismissNotif,
    ToggleFullscreenHide,
    DocumentHelp(bool),
    DocumentLauncher,
    DocumentSetup,
    DocumentIndexGuide,
    ToggleGhostMode,
    ToggleStartWithWindows,
    SetLanguage(&'static str),
    ToggleMicMute,
    PasteClipText(String),
    TogglePinClip(String),
    ClearClipRecent,
    ToggleDnd,
    TriggerScreenshot,
    OpenBluetooth,
    SubmitQuickCapture,
    DocumentFolder(usize),
    DocumentCopy(usize),
    DocumentPin(usize),
    DocumentFilter(usize),
    DocumentMenu,
    ForgetDocument(usize),
    ClearRecentDocuments,
    OpenDocument(usize),
    CloseDocuments,
    OpenNotesFile,
    ToggleClipPreview,
    ToggleOnlineClipTranslation,
    ToggleLiveActivities,
    CopyHudText(String),
    FocusField(FieldId),
    DragSlider {
        id: SliderId,
        min: f32,
        max: f32,
    },
}

struct HitItem {
    rect: RectF,
    action: WidgetAction,
}

pub enum UiEffect {
    DocumentHelp(bool),
    DocumentLauncher,
    DocumentSetup,
    RefreshIndex,
    PrewarmDocuments,
    SaveConfig,
    RepositionWindow,
    SetFocusable(bool),
    CloseDocuments(bool),
    OpenDocument(std::path::PathBuf),
    DocumentMenu,
    ToggleDocumentPin(std::path::PathBuf),
    PreviewDocument(std::path::PathBuf),
    ForgetRecent(std::path::PathBuf),
    ClearRecent,
    ResetDocumentFilter,
    ToggleDocumentCompact,
    EditDocumentQuery,
    CopyDocument(std::path::PathBuf),
    RevealDocument(std::path::PathBuf),
    MediaCmd(MediaCommand),
    SetVolume(u32),
    AdjustVolume(i32),
    ToggleMute,
    RefreshAudioDevices,
    SetAudioOutputDevice(String),
    #[allow(dead_code)]
    ApplyGhostMode(bool),
    ApplyStartWithWindows(bool),
    ActivateNotification {
        target_hwnd: isize,
        app_match_hint: String,
    },
    ActivateMediaSource,
    OpenFilePath(String),
    StartFileDragOut(String),
    TrimRam,
    ResetConfig,
    ToggleMicMute,
    CopyClipText(String),
    PasteClipText(String),
    PasteIntoFocusedField,
    TriggerScreenshot,
    OpenBluetooth,
    SaveQuickNote(String),
    OpenNotesFile,
}

#[derive(Default)]
struct IdleTextMetrics {
    live_str: Option<String>,
    live_w: f32,
    focus_str: Option<String>,
    focus_w: f32,
    clk_str: Option<String>,
    clk_w: f32,
    bat_str: Option<String>,
    bat_txt_w: f32,
    bat_w: f32,
    sys_str: Option<String>,
    sys_w: f32,
    fps_str: Option<String>,
    fps_w: f32,
    priv_w: f32,
    right_total: f32,
}

#[derive(Clone, Default)]
struct WrappedBlock {
    lines: Vec<String>,
    widths: Vec<f32>,
    fit_sz: f32,
}

pub struct UiState {
    pub config: AppConfig,
    pub hardware: HardwareProfile,
    pub media: MediaInfo,
    pub lyrics: TrackLyrics,
    pub volume: VolumeState,
    pub audio_devices: Vec<AudioDevice>,
    pub stats: SystemStats,

    pub expanded: bool,
    pub settings_open: bool,
    pub audio_picker_open: bool,
    pub picker_scroll_y: f32,
    pub picker_max_scroll: f32,
    pub studio_tab: StudioTab,
    pub hovered: bool,
    pub hover_open_at: Option<Instant>,
    pub collapse_at: Option<Instant>,
    pub volume_hud_until: Option<Instant>,
    pub active_notif: Option<NotifBanner>,
    pub notif_until: Option<Instant>,
    pub idle_trim_at: Option<Instant>,

    // Animated spring values (logical px)
    pub cur_w: f32,
    pub cur_h: f32,
    pub cur_r: f32,
    pub cur_x: f32,
    pub expand_up: bool,
    pub anchor_align: u8, // 0 = left, 1 = center, 2 = right
    pub eq_phase: f32,
    pub wavy_phase: f32,
    pub spectrum_bands: [f32; 5],
    pub spectrum_beat: f32,
    viz_smooth: [f32; 4],
    viz_live_seen: f32,
    pub ctrl_passthrough: bool,
    pub system_hud: Option<(SystemHudKind, Instant)>,
    pub expanded_panel: ExpandedPanel,
    tab_position: f32,
    pub mic_muted: bool,
    pub clipboard_history: ClipboardHistory,
    pub live_download: Option<LiveActivity>,
    pub quick_timer_total: u32,
    pub quick_timer_rem: u32,
    pub quick_timer_running: bool,
    pub quick_timer_label: String,
    pub quick_timer_last_tick: Instant,
    pub focus_total_secs: u32,
    pub focus_rem_secs: u32,
    pub focus_running: bool,
    pub focus_last_tick: Instant,
    pub idle_measured_w: f32,
    idle_width_sig: u64,
    idle_metrics: IdleTextMetrics,

    // Playback position smooth monotonic clock
    pub display_pos_secs: f64,
    pub last_pos_tick: Instant,
    smtc_anchor: Option<(f64, Instant)>,
    pub seek_hold_until: Option<Instant>,

    // Live synced lyric pill animation & marquee state
    lyric_line_idx: Option<usize>,
    lyric_cur_text: String,
    lyric_prev_text: String,
    lyric_is_real: bool,
    lyric_anim: f32,
    lyric_line_started_at: Instant,
    lyric_cur_w: f32,
    lyric_prev_w: f32,
    lyric_prev_scroll_px: f32,
    lyric_overflow_px: f32,
    lyric_scroll_px: f32,
    lyric_pill_measured_w: f32,
    lyric_pill_w_sig: u64,
    lyric_prev_sublines: u8,
    lyric_active_sublines: u8,
    lyric_next_sublines: u8,
    lyric_cache_prev2: WrappedBlock,
    lyric_cache_prev: WrappedBlock,
    lyric_cache_cur: WrappedBlock,
    lyric_cache_next: WrappedBlock,
    lyric_cache_prev_anim: WrappedBlock,
    lyric_fixed_col_w: f32,
    lyric_fixed_h: f32,
    lyric_fixed_song_key: String,
    title_marquee_secs: f32,
    title_has_overflow: bool,
    np_badge_w_sig: u64,
    np_badge_w: f32,
    np_title_w_sig: u64,
    np_title_w: f32,
    np_artist_w_sig: u64,
    np_artist_w: f32,
    fb_lyr_w_sig: u64,
    fb_lyr_w: f32,
    exp_lyr_sig: u64,
    exp_lyr_prev2: WrappedBlock,
    exp_lyr_prev: WrappedBlock,
    exp_lyr_cur: WrappedBlock,
    exp_lyr_next: WrappedBlock,
    exp_lyr_intro: WrappedBlock,

    // Interaction state
    pressed_quick_action: Option<(RectF, WidgetAction)>,
    show_index_guide: bool,
    index_refresh_at: Option<Instant>,
    pub index_status: Option<String>,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub active_slider: Option<(SliderId, RectF, f32, f32)>,
    pub focused_field: Option<FieldId>,
    caret_on: bool,
    next_blink: Option<Instant>,
    pub edit_buffer: String,
    pub documents: Option<crate::documents::Panel>,
    pub edit_select_all: bool,
    pub scroll_y: f32,
    pub max_scroll: f32,
    pub clip_scroll_y: f32,
    pub clip_max_scroll: f32,
    clip_list_rect: RectF,
    edge_reveal_until: Option<Instant>,

    // Live FPS measurement
    pub live_fps: u32,
    fps_frames: u32,
    fps_last_sample: Instant,

    // Decoded GPU album artwork cache
    pub art_id: u64,
    pub art: Option<DecodedArt>,

    // Per-frame interactive hit widgets
    widgets: Vec<HitItem>,
    lyrics_stage_rect: Option<RectF>,
    pub capsule_rect: RectF,
    pub dirty: bool,
}

#[derive(Clone, Copy)]
struct StudioPalette {
    is_gh: bool,
    tab_bar_bg: Rgba,
    card_bg: Rgba,
    card_border: Rgba,
    control_bg: Rgba,
    control_hover: Rgba,
    text_primary: Rgba,
    text_secondary: Rgba,
    toggle_off: Rgba,
}

const ACCENT_PALETTE: [&str; 8] = [
    "#539bf5", "#38bdf8", "#a78bfa", "#f472b6", "#34d399", "#fb923c", "#facc15", "#cdd9e5",
];

impl UiState {
    pub fn new(config: AppConfig, hardware: HardwareProfile) -> Self {
        let pinned_clips = config.pinned_clips.clone();
        let mut s = Self {
            config,
            hardware,
            media: MediaInfo::default(),
            lyrics: TrackLyrics::default(),
            volume: VolumeState::default(),
            audio_devices: Vec::new(),
            stats: SystemStats::default(),
            expanded: false,
            settings_open: false,
            audio_picker_open: false,
            picker_scroll_y: 0.0,
            picker_max_scroll: 0.0,
            studio_tab: StudioTab::Engine,
            hovered: false,
            hover_open_at: None,
            collapse_at: None,
            volume_hud_until: None,
            active_notif: None,
            notif_until: None,
            idle_trim_at: None,
            cur_w: 170.0,
            cur_h: 38.0,
            cur_r: 19.0,
            cur_x: (CANVAS_W - 170.0) * 0.5,
            expand_up: false,
            anchor_align: 1,
            eq_phase: 0.0,
            wavy_phase: 0.0,
            spectrum_bands: [0.0; 5],
            spectrum_beat: 0.0,
            viz_smooth: [0.28; 4],
            viz_live_seen: 0.0,
            ctrl_passthrough: false,
            system_hud: None,
            expanded_panel: ExpandedPanel::Media,
            tab_position: 0.0,
            mic_muted: false,
            clipboard_history: ClipboardHistory::with_pinned(pinned_clips),
            live_download: None,
            quick_timer_total: 0,
            quick_timer_rem: 0,
            quick_timer_running: false,
            quick_timer_label: String::new(),
            quick_timer_last_tick: Instant::now(),
            focus_total_secs: 25 * 60,
            focus_rem_secs: 25 * 60,
            focus_running: false,
            focus_last_tick: Instant::now(),
            idle_measured_w: 170.0,
            idle_width_sig: 0,
            idle_metrics: IdleTextMetrics::default(),
            display_pos_secs: 0.0,
            last_pos_tick: Instant::now(),
            smtc_anchor: None,
            seek_hold_until: None,
            lyric_line_idx: None,
            lyric_cur_text: String::new(),
            lyric_prev_text: String::new(),
            lyric_is_real: false,
            lyric_anim: 1.0,
            lyric_line_started_at: Instant::now(),
            lyric_cur_w: 0.0,
            lyric_prev_w: 0.0,
            lyric_prev_scroll_px: 0.0,
            lyric_overflow_px: 0.0,
            lyric_scroll_px: 0.0,
            lyric_pill_measured_w: 280.0,
            lyric_pill_w_sig: 0,
            lyric_prev_sublines: 1,
            lyric_active_sublines: 1,
            lyric_next_sublines: 1,
            lyric_cache_prev2: WrappedBlock::default(),
            lyric_cache_prev: WrappedBlock::default(),
            lyric_cache_cur: WrappedBlock::default(),
            lyric_cache_next: WrappedBlock::default(),
            lyric_cache_prev_anim: WrappedBlock::default(),
            lyric_fixed_col_w: 0.0,
            lyric_fixed_h: 0.0,
            lyric_fixed_song_key: String::new(),
            title_marquee_secs: 0.0,
            title_has_overflow: false,
            np_badge_w_sig: 0,
            np_badge_w: 0.0,
            np_title_w_sig: 0,
            np_title_w: 0.0,
            np_artist_w_sig: 0,
            np_artist_w: 0.0,
            fb_lyr_w_sig: 0,
            fb_lyr_w: 0.0,
            exp_lyr_sig: 0,
            exp_lyr_prev2: WrappedBlock::default(),
            exp_lyr_prev: WrappedBlock::default(),
            exp_lyr_cur: WrappedBlock::default(),
            exp_lyr_next: WrappedBlock::default(),
            exp_lyr_intro: WrappedBlock::default(),
            pressed_quick_action: None,
            show_index_guide: false,
            index_refresh_at: None,
            index_status: None,
            mouse_x: -100.0,
            mouse_y: -100.0,
            active_slider: None,
            focused_field: None,
            caret_on: true,
            next_blink: None,
            edit_buffer: String::new(),
            documents: None,
            edit_select_all: false,
            scroll_y: 0.0,
            max_scroll: 0.0,
            clip_scroll_y: 0.0,
            clip_max_scroll: 0.0,
            clip_list_rect: RectF {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            },
            edge_reveal_until: None,
            live_fps: 0,
            fps_frames: 0,
            fps_last_sample: Instant::now(),
            art_id: 0,
            art: None,
            widgets: Vec::with_capacity(64),
            lyrics_stage_rect: None,
            capsule_rect: RectF {
                x: (CANVAS_W - 170.0) * 0.5,
                y: 12.0,
                w: 170.0,
                h: 38.0,
            },
            dirty: true,
        };
        s.cur_x = s.target_x(s.cur_w);
        s.capsule_rect.x = s.cur_x;
        s.capsule_rect.y = s.capsule_y(s.cur_h);
        s
    }

    pub fn is_notch_mode(&self) -> bool {
        self.config.island_shape == "notch" && !self.expand_up
    }

    /// True when "Auto-Hide at Top Edge" is active and the Island should tuck into a slim edge lip
    /// until hovered, expanded, or woken by a HUD/notification.
    pub fn is_edge_tucked(&self) -> bool {
        self.config.auto_hide_edge
            && !self.expand_up
            && !self.hovered
            && !self.expanded
            && !self.settings_open
            && !self.show_vol_hud()
            && !self.show_system_hud()
            && !self.show_notif_banner()
            && self
                .edge_reveal_until
                .is_none_or(|until| Instant::now() >= until)
    }

    /// Interactive hover hit-box: widens along the top monitor edge while tucked AND bridges the
    /// `0..cap.y` top bezel gap while revealed so holding the cursor at the top edge never falls
    /// into a dead zone and oscillates open/closed!
    pub fn hover_hit_rect(&self) -> RectF {
        if self.config.auto_hide_edge && !self.expand_up {
            let s = self.config.scale.clamp(0.85, 1.25);
            let edge_min_w = (160.0 * s).min(CANVAS_W);
            let cap = self.capsule_rect;
            let cx = cap.x + cap.w * 0.5;
            if cap.h < 18.0 {
                let w = edge_min_w.max(cap.w + 48.0).min(CANVAS_W);
                let x = (cx - w * 0.5).clamp(0.0, (CANVAS_W - w).max(0.0));
                RectF {
                    x,
                    y: 0.0,
                    w,
                    h: 16.0,
                }
            } else {
                let w = cap.w.max(edge_min_w).min(CANVAS_W);
                let x = (cx - w * 0.5).clamp(0.0, (CANVAS_W - w).max(0.0));
                RectF {
                    x,
                    y: 0.0,
                    w,
                    h: (cap.y + cap.h).max(16.0),
                }
            }
        } else {
            self.capsule_rect
        }
    }

    pub fn capsule_y(&self, h: f32) -> f32 {
        if self.expand_up {
            (CANVAS_H - BOTTOM_PAD - h).max(12.0)
        } else {
            let base_y = if self.is_notch_mode() { 0.0 } else { 12.0 };
            if self.config.auto_hide_edge && h < 22.0 {
                let tuck_t = ((22.0 - h) / 17.5).clamp(0.0, 1.0);
                base_y + (2.0 - base_y) * tuck_t
            } else {
                base_y
            }
        }
    }

    pub fn is_bluetooth_output_active(&self) -> bool {
        self.audio_devices
            .iter()
            .any(|d| d.is_default && d.is_bluetooth)
    }

    pub fn active_song_offset_key(&self) -> Option<String> {
        if let Some(vid) = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref())
            .filter(|v| v.len() == 11)
        {
            return Some(format!("yt:{vid}"));
        }
        let title = self.media.title.trim();
        if title.is_empty() {
            return None;
        }
        Some(format!(
            "{}|{}",
            title.to_lowercase(),
            self.media.artist.trim().to_lowercase()
        ))
    }

    pub fn current_song_offset(&self) -> f32 {
        if self.config.song_lyrics_offsets.is_empty() {
            return 0.0;
        }
        if let Some(vid) = self
            .media
            .browser_tab_hint
            .as_ref()
            .and_then(|h| h.video_id.as_deref())
            .filter(|v| v.len() == 11)
        {
            let mut buf = [0u8; 14];
            buf[..3].copy_from_slice(b"yt:");
            buf[3..14].copy_from_slice(vid.as_bytes());
            if let Ok(key) = std::str::from_utf8(&buf) {
                return self
                    .config
                    .song_lyrics_offsets
                    .get(key)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(-60.0, 60.0);
            }
        }
        let title = self.media.title.trim();
        if title.is_empty() {
            return 0.0;
        }
        let artist = self.media.artist.trim();
        if title.is_ascii() && artist.is_ascii() && title.len() + 1 + artist.len() <= 256 {
            let mut buf = [0u8; 256];
            let mut n = 0usize;
            for &b in title.as_bytes() {
                buf[n] = b.to_ascii_lowercase();
                n += 1;
            }
            buf[n] = b'|';
            n += 1;
            for &b in artist.as_bytes() {
                buf[n] = b.to_ascii_lowercase();
                n += 1;
            }
            if let Ok(key) = std::str::from_utf8(&buf[..n]) {
                return self
                    .config
                    .song_lyrics_offsets
                    .get(key)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(-60.0, 60.0);
            }
        }
        self.active_song_offset_key()
            .and_then(|k| self.config.song_lyrics_offsets.get(&k).copied())
            .unwrap_or(0.0)
            .clamp(-60.0, 60.0)
    }

    pub fn effective_lyrics_offset(&self) -> f64 {
        let base = if self.config.auto_bt_lyrics_offset && self.is_bluetooth_output_active() {
            self.config.lyrics_bt_offset_secs as f64
        } else {
            self.config.lyrics_offset_secs as f64
        };
        base + self.current_song_offset() as f64
    }

    pub fn show_system_hud(&self) -> bool {
        !self.expanded
            && !self.show_vol_hud()
            && self
                .system_hud
                .as_ref()
                .map(|(_, until)| Instant::now() < *until)
                .unwrap_or(false)
    }

    pub fn on_system_hud(&mut self, kind: SystemHudKind) {
        let is_optional_sys_hud = matches!(
            kind,
            SystemHudKind::CapsLock(_)
                | SystemHudKind::NumLock(_)
                | SystemHudKind::Brightness(_)
                | SystemHudKind::DeviceConnected(_)
                | SystemHudKind::DeviceDisconnected(_)
        );
        if !self.config.show_system_huds && is_optional_sys_hud {
            return;
        }
        let dur_ms = match kind {
            SystemHudKind::ClipColor { .. }
            | SystemHudKind::ClipMath { .. }
            | SystemHudKind::ClipTranslate { .. } => 3800,
            SystemHudKind::PieWheel { error: true, .. } => 4200,
            SystemHudKind::PieWheel { .. } => 3000,
            SystemHudKind::FocusComplete
            | SystemHudKind::DeviceConnected(_)
            | SystemHudKind::DeviceDisconnected(_)
            | SystemHudKind::DownloadDone(_)
            | SystemHudKind::QuickTimerStarted(_) => 2400,
            SystemHudKind::CapsLock(_)
            | SystemHudKind::NumLock(_)
            | SystemHudKind::Brightness(_)
            | SystemHudKind::MicMute(_)
            | SystemHudKind::QuickNoteSaved
            | SystemHudKind::ClipCopied
            | SystemHudKind::ClipPasted => 1600,
        };
        self.system_hud = Some((
            kind,
            Instant::now() + std::time::Duration::from_millis(dur_ms),
        ));
        self.dirty = true;
    }

    pub fn open_quick_capture(&mut self) {
        self.begin_input(FieldId::QuickCapture);
        self.expanded_panel = ExpandedPanel::Quick;
    }

    fn begin_input(&mut self, field: FieldId) {
        self.expanded = true;
        self.settings_open = false;
        self.audio_picker_open = false;
        self.focused_field = Some(field);
        self.edit_buffer.clear();
        self.edit_select_all = false;
        self.collapse_at = None;
        self.dirty = true;
    }

    pub fn open_documents(&mut self, query: String) {
        self.begin_input(FieldId::DocumentQuery);
        self.edit_select_all = !query.is_empty();
        self.edit_buffer = query;
        self.documents = Some(crate::documents::Panel {
            opened: Some(Instant::now()),
            reduced: self.config.reduce_motion,
            ..Default::default()
        });
        self.widgets.clear();
    }

    pub fn move_document(&mut self, delta: i32) {
        if let Some(p) = self.documents.as_mut() {
            if !p.results_current(&self.edit_buffer, &self.config.document_filter) || p.hits.is_empty() {
                return;
            }
            p.hover = None;
            // First arrow enters the list on its first item.
            if p.browsing {
                p.selected = (p.selected as i32 + delta).clamp(0, p.hits.len() as i32 - 1) as usize;
            }
            p.browsing = true;
            p.preview = None;
            self.dirty = true;
        }
    }

    pub fn document_menu_items(&self) -> Vec<(String, UiEffect)> {
        let Some(p) = self.documents.as_ref() else {
            return vec![];
        };
        let vi = self.config.language != "en";
        let tr = |v, e| if vi { v } else { e };
        let mut items = vec![(
            format!("{}: {}", tr("Sửa truy vấn", "Edit query"), self.edit_buffer),
            UiEffect::EditDocumentQuery,
        )];
        if p.results_current(&self.edit_buffer, &self.config.document_filter) {
            for h in &p.hits {
                let mut label = format!("{} {}", tr("Mở", "Open"), h.path.display());
                if p.unavailable.contains(&h.path) {
                    label.push_str(tr(" (không truy cập được)", " (unavailable)"));
                }
                items.push((label, UiEffect::OpenDocument(h.path.clone())));
            }
            if let Some(h) = p.hits.get(p.selected) {
                let file = h.path.file_name().unwrap_or_default().to_string_lossy();
                items.push((
                    format!("{} · {file}", tr("Mở thư mục", "Reveal file")),
                    UiEffect::RevealDocument(h.path.clone()),
                ));
                items.push((
                    format!("{} · {file}", tr("Chép đường dẫn", "Copy path")),
                    UiEffect::CopyDocument(h.path.clone()),
                ));
                let pinned = Self::shelf_index(&self.config.pinned_files, &h.path.to_string_lossy()).is_some();
                let pin = if pinned {
                    tr("Bỏ ghim", "Unpin from Shelf")
                } else {
                    tr("Ghim vào tab File", "Pin to Shelf")
                };
                items.push((format!("{pin} · {file}"), UiEffect::ToggleDocumentPin(h.path.clone())));
                let preview = if p.preview.is_some() {
                    tr("Đóng xem nhanh", "Close preview")
                } else {
                    tr("Xem nhanh", "Quick Look")
                };
                items.push((format!("{preview} · {file}"), UiEffect::PreviewDocument(h.path.clone())));
                if p.preview.is_some() {
                    for copy in &p.copies {
                        items.push((
                            format!(
                                "{} · {}",
                                tr("Mở bản trùng", "Open duplicate"),
                                copy.display()
                            ),
                            UiEffect::OpenDocument(copy.clone()),
                        ));
                    }
                }
                if p.query.is_empty() {
                    items.push((
                        format!("{} · {file}", tr("Bỏ khỏi lịch sử", "Forget recent file")),
                        UiEffect::ForgetRecent(h.path.clone()),
                    ));
                }
            }
        }
        if p.query.is_empty() && !self.config.recent_documents.is_empty() {
            items.push((
                (if p.confirm_clear {
                    tr("Xác nhận xóa lịch sử", "Confirm clearing recent files")
                } else {
                    tr("Xóa lịch sử…", "Clear recent files…")
                })
                .into(),
                UiEffect::ClearRecent,
            ));
        }
        if p.filter != "all" {
            items.push((
                tr("Tìm trong tất cả loại tệp", "Search all file types").into(),
                UiEffect::ResetDocumentFilter,
            ));
        }
        let label = if self.config.document_compact {
            tr("Hiện trích đoạn", "Show excerpts")
        } else {
            tr("Danh sách gọn", "Compact list")
        };
        items.push((label.into(), UiEffect::ToggleDocumentCompact));
        items.push((tr("Kiểm tra chỉ mục", "Check index").into(), UiEffect::DocumentSetup));
        items
    }

    fn document_aux(&self, index: usize, folder: bool) -> Vec<UiEffect> {
        let Some(hit) = self
            .documents
            .as_ref()
            .filter(|p| p.results_current(&self.edit_buffer, &self.config.document_filter))
            .and_then(|p| p.hits.get(index))
        else {
            return vec![];
        };
        if folder {
            vec![UiEffect::RevealDocument(hit.path.clone())]
        } else {
            vec![UiEffect::CopyDocument(hit.path.clone())]
        }
    }
    fn open_document(&self, index: usize) -> Vec<UiEffect> {
        self.documents
            .as_ref()
            .filter(|p| p.results_current(&self.edit_buffer, &self.config.document_filter))
            .and_then(|p| p.hits.get(index))
            .map(|hit| vec![UiEffect::OpenDocument(hit.path.clone())])
            .unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_documents(
        &mut self,
        r: &mut NativeRenderer,
        rect: RectF,
        accent: Rgba,
        family: &str,
        fs: f32,
        crisp: bool,
    ) {
        let pal = self.studio_palette();
        let vi = Lang::from_code(&self.config.language) == Lang::Vi;
        let s = self.config.scale.clamp(0.85, 1.25);
        let x = rect.x + 14.0 * s;
        let w = (rect.w - 28.0 * s).max(0.0);
        let y = rect.y + 9.0 * s;
        let p = self.documents.as_mut().unwrap();
        let elapsed = p.opened.map_or(1.0, |t| t.elapsed().as_secs_f32());
        let fade = if p.reduced {
            (elapsed / 0.08).min(1.0)
        } else {
            ((elapsed - 0.06) / 0.1).clamp(0.0, 1.0)
        };
        if fade == 0.0 {
            return;
        }
        if fade >= 0.5 && rect.w >= 300.0 * s {
            if let Some(start) = p.input_paint_started.take() {
                crate::perf::document_timing("ipc_to_input_paint", start);
            }
        }
        let quick_look = p.preview.is_some();
        let secondary = if pal.is_gh { pal.text_secondary } else { pal.text_primary.with_alpha(0.83) };
        let title = if quick_look {
            if vi { "Xem nhanh" } else { "Quick Look" }
        } else if p.source_truncated {
            if vi {
                "Tìm theo 160 ký tự đầu · có thể sửa"
            } else {
                "First 160 characters · edit query"
            }
        } else {
            match (vi, p.query.is_empty() && !p.hits.is_empty()) {
                (true, true) => "Tài liệu mở gần đây",
                (false, true) => "Recently opened documents",
                (true, false) => "Tìm tài liệu",
                (false, false) => "Find documents",
            }
        };
        r.draw_text(
            title,
            x,
            y,
            w - 42.0 * s,
            20.0 * s,
            family,
            13.0 * fs,
            700,
            pal.text_primary.with_alpha(fade),
            TextAlign::Left,
            crisp,
        );
        if !quick_look && p.query.is_empty() && !self.config.recent_documents.is_empty() {
            let b = RectF {
                x: x + w - 150.0 * s,
                y,
                w: 103.0 * s,
                h: 20.0 * s,
            };
            let label = match (vi, p.confirm_clear) {
                (true, true) => "Xóa tất cả?",
                (true, false) => "Xóa lịch sử",
                (false, true) => "Confirm clear?",
                (false, false) => "Clear recent",
            };
            r.draw_text(
                label,
                b.x,
                b.y,
                b.w,
                b.h,
                family,
                10.5 * fs,
                600,
                pal.text_primary,
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: b,
                action: WidgetAction::ClearRecentDocuments,
            });
        }
        let close_w = if quick_look { 94.0 } else { 44.0 } * s;
        let close = RectF {
            x: x + w - close_w,
            y,
            w: close_w,
            h: 20.0 * s,
        };
        r.draw_text(
            match (quick_look, vi) {
                (true, true) => "Quay lại  Esc",
                (true, false) => "Back  Esc",
                _ => "Esc ×",
            },
            close.x,
            y,
            close.w,
            close.h,
            family,
            11.0 * fs,
            500,
            secondary.with_alpha(fade),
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
        let caret = !p.browsing && !self.edit_select_all && self.caret_on;
        let input = if self.edit_buffer.is_empty() {
            format!(
                "{}{}",
                if caret { "│" } else { " " },
                if vi {
                    "Nhập tên hoặc nội dung…"
                } else {
                    "Search names or contents…"
                }
            )
        } else if caret {
            format!("{}│", self.edit_buffer)
        } else {
            self.edit_buffer.clone()
        };
        let mut display_input = input.as_str();
        if !self.edit_select_all
            && !p.browsing
            && !self.edit_buffer.is_empty()
            && r.measure_text_width(display_input, family, 13.0 * fs, 500) > w - 16.0
        {
            let starts: Vec<_> = input.char_indices().map(|(i, _)| i).collect();
            let index = starts.partition_point(|i| {
                r.measure_text_width(&input[*i..], family, 13.0 * fs, 500) > w - 16.0
            });
            display_input = starts.get(index).map_or("", |i| &input[*i..]);
        }
        if self.edit_select_all {
            let width = (r.measure_text_width(&input, family, 13.0 * fs, 500) + 8.0)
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
            display_input,
            x + 8.0,
            iy,
            w - 16.0,
            29.0 * s,
            family,
            13.0 * fs,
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
            let marked;
            let label = if p.filter == crate::documents::FILTERS[i].0 {
                marked = format!("✓ {label}");
                marked.as_str()
            } else {
                label
            };
            r.draw_text(
                label,
                chip.x,
                fy,
                chip.w,
                chip.h,
                family,
                10.5 * fs,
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
        let compact = self.config.document_compact && !quick_look;
        let (visible, step) = p.layout(compact, s, self.config.font_scale);
        let first = p.selected.saturating_sub(visible - 1);
        let mut base_y = fy + 22.0 * s;
        if p.show_guide() && self.edit_buffer.is_empty() {
            let steps = if vi {
                ["1   Chọn thư mục và lập chỉ mục trong Kensaku.",
                 "2   Gõ tên tệp hoặc nội dung để tìm.",
                 "3   ↑↓ chọn · Space xem nhanh · Enter mở.",
                 "F10   Kiểm tra chỉ mục hoặc đổi kiểu danh sách."]
            } else {
                ["1   Choose a folder and index it in Kensaku.",
                 "2   Search by file name or contents.",
                 "3   ↑↓ select · Space preview · Enter open.",
                 "F10   Check the index or change list layout."]
            };
            for (i, line) in steps.iter().enumerate() {
                r.draw_text(line, x + 6.0 * s, base_y + i as f32 * 24.0 * s,
                    w - 12.0 * s, 24.0 * s, family, 12.0 * fs, 500,
                    if i == 3 { accent } else { pal.text_primary }, TextAlign::Left, crisp);
            }
        }
        for (i, hit) in p.hits.iter().enumerate().skip(first).take(visible) {
            let age = p.arrived.map_or(1.0, |t| t.elapsed().as_secs_f32());
            let alpha = if p.reduced {
                1.0
            } else {
                let t = ((age - (i - first) as f32 * 0.018) / 0.14).clamp(0.0, 1.0);
                1.0 - (1.0 - t).powi(3)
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
                h: (step - 2.0) * s,
            };
            if i == p.selected || row.contains(self.mouse_x, self.mouse_y) {
                r.fill_rounded_rect(
                    x,
                    ry,
                    w,
                    row.h,
                    7.0 * s,
                    accent.with_alpha(
                        alpha
                            * if p.opening.as_ref() == Some(&hit.path) {
                                0.55
                            } else if i == p.selected {
                                0.18
                            } else {
                                0.09
                            },
                    ),
                );
            }
            let name = hit.path.file_name().unwrap_or_default().to_string_lossy();
            let parent = p.folder_label(i);
            let days = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                .saturating_sub(hit.modified)
                / 86400;
            let age = if hit.modified == 0 {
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
                "PDF" => Rgba::u8(255, 155, 150, 1.0),
                "XLSX" | "XLS" => Rgba::u8(128, 216, 160, 1.0),
                "PPTX" | "PPT" => Rgba::u8(255, 185, 120, 1.0),
                _ => accent,
            };
            r.draw_text(
                &ext,
                x,
                ry,
                38.0 * s,
                row.h,
                family,
                9.5 * fs,
                700,
                badge,
                TextAlign::Center,
                crisp,
            );
            let tx = x + 40.0 * s;
            let tw = w - 48.0 * s;
            let (a, b) = crate::documents::highlight(&name, &p.query).unwrap_or((0, 0));
            let details = if p.unavailable.contains(&hit.path) {
                if vi {
                    format!("Không truy cập được · {parent}")
                } else {
                    format!("Unavailable · {parent}")
                }
            } else if p.copied.as_ref() == Some(&hit.path) {
                if vi {
                    "Đã chép đường dẫn".into()
                } else {
                    "Path copied".into()
                }
            } else {
                format!("{parent}   {age}")
            };
            let mut left = tx;
            for (part, color, weight) in [
                (&name[..a], pal.text_primary, 600),
                (&name[a..b], accent, 700),
                (&name[b..], pal.text_primary, 600),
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
                    13.0 * fs,
                    weight,
                    color.with_alpha(alpha * if p.stale { 0.5 } else { 1.0 }),
                    TextAlign::Left,
                    crisp,
                );
                left += r.measure_text_width(part, family, 13.0 * fs, weight);
            }
            let hovering = row.contains(self.mouse_x, self.mouse_y) && !p.stale;
            let actions = if p.query.is_empty() { 5 } else { 4 };
            let meta_width = if hovering {
                (tw - actions as f32 * 47.0 * s).max(0.0)
            } else {
                tw
            };
            r.draw_text(
                &details,
                tx,
                ry + 20.0 * s,
                meta_width,
                18.0 * s,
                family,
                10.5 * fs,
                500,
                pal.text_primary.with_alpha(alpha),
                TextAlign::Left,
                crisp,
            );
            if !compact {
                let line = hit
                    .snippet
                    .as_deref()
                    .filter(|_| !quick_look)
                    .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                    .unwrap_or_else(|| hit.path.display().to_string());
                let (start, end) = crate::documents::highlight(&line, &p.query).unwrap_or((0, 0));
                let prefix_at = excerpt_start(&line[..start], 24);
                let mut left = tx;
                for (text, color, weight) in [
                    (if prefix_at > 0 { "… " } else { "" }, secondary, 400),
                    (&line[prefix_at..start], secondary, 400),
                    (&line[start..end], accent, 650),
                    (&line[end..], secondary, 400),
                ] {
                    if left >= tx + tw {
                        break;
                    }
                    r.draw_text(
                        text,
                        left,
                        ry + 38.0 * s,
                        tx + tw - left,
                        21.0 * s,
                        family,
                        11.5 * fs,
                        weight,
                        color.with_alpha(alpha * if p.stale { 0.5 } else { 1.0 }),
                        TextAlign::Left,
                        crisp,
                    );
                    left += r.measure_text_width(text, family, 11.5 * fs, weight);
                }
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
                    (
                        match (vi, Self::shelf_index(&self.config.pinned_files, &hit.path.to_string_lossy()).is_some()) {
                            (true, true) => "Bỏ ghim",
                            (true, false) => "Ghim",
                            (false, true) => "Unpin",
                            (false, false) => "Pin",
                        },
                        WidgetAction::DocumentPin(i),
                    ),
                    (
                        if vi { "Bỏ" } else { "Forget" },
                        WidgetAction::ForgetDocument(i),
                    ),
                ]
                .into_iter()
                .take(actions)
                .enumerate()
                {
                    let b = RectF {
                        x: x + w - (actions - n) as f32 * 47.0 * s,
                        y: ry + 18.0 * s,
                        w: 46.0 * s,
                        h: 22.0 * s,
                    };
                    r.fill_rounded_rect(
                        b.x,
                        b.y,
                        b.w,
                        b.h,
                        4.0 * s,
                        pal.control_bg.with_alpha(1.0),
                    );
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
            base_y += step * s;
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
        let preview = p
            .preview
            .as_deref()
            .filter(|text| !text.trim().is_empty())
            .or_else(|| p.hover_text())
            .or_else(|| p.preview_path().and_then(|path| path.to_str()))
            .unwrap_or("");
        let body = if !status.is_empty() { status } else { preview };
        let bottom = rect.y + rect.h - 30.0 * s;
        let mut text_x = x + 6.0 * s;
        if let Some(image) = &p.thumbnail {
            let max_w = if quick_look { w * 0.51 } else { 62.0 * s };
            let max_h = (bottom - ry).max(0.0);
            let iw = image.content_rect.right;
            let ih = image.content_rect.bottom;
            let ratio = (max_w / iw).min(max_h / ih);
            if ratio > 0.0 {
                r.draw_art_cover(image, x, ry, iw * ratio, ih * ratio, 4.0 * s);
                text_x = x + iw * ratio + 10.0 * s;
            }
        }
        if !body.is_empty() {
            let text_w = (x + w - text_x - 6.0 * s).max(0.0);
            let size = 11.5 * fs;
            let line_h = (16.0 * s).max(size * 1.28);
            let query = if status.is_empty() { &p.query[..] } else { "" };
            let mut rest = body.trim();
            if let Some((pos, _)) = crate::documents::highlight(rest, query) {
                let context = if quick_look { 60 } else { 24 };
                let start = excerpt_start(&rest[..pos], context);
                rest = &rest[start..];
            }
            while !rest.is_empty() && ry + line_h <= bottom && text_w > size {
                let end = preview_line_end(rest, |line| {
                    r.measure_text_width(line, family, size, 400) <= text_w
                });
                if end == 0 {
                    break;
                }
                let line = rest[..end].trim_end();
                let (a, b) = crate::documents::highlight(line, query).unwrap_or((0, 0));
                let mut left = text_x;
                for (part, color, weight) in [
                    (&line[..a], secondary, 400),
                    (&line[a..b], accent, 650),
                    (&line[b..], secondary, 400),
                ] {
                    if !part.is_empty() {
                        r.draw_text(
                            part,
                            left,
                            ry,
                            text_x + text_w - left,
                            line_h,
                            family,
                            size,
                            weight,
                            color,
                            TextAlign::Left,
                            crisp,
                        );
                        left += r.measure_text_width(part, family, size, weight);
                    }
                }
                rest = rest[end..].trim_start();
                ry += line_h;
            }
        }
        if p.hits.is_empty() && !p.pending && p.error.is_empty() && p.filter != "all" {
            let b = RectF {
                x,
                y: ry,
                w,
                h: 22.0 * s,
            };
            r.draw_text(
                if vi {
                    "Tìm trong tất cả loại tệp"
                } else {
                    "Search all file types"
                },
                b.x,
                b.y,
                b.w,
                b.h,
                family,
                11.5 * fs,
                650,
                pal.text_primary,
                TextAlign::Left,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: b,
                action: WidgetAction::DocumentFilter(0),
            });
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
        let menu = RectF {
            x: x + w - 58.0 * s,
            y: rect.y + rect.h - 25.0 * s,
            w: 58.0 * s,
            h: 20.0 * s,
        };
        r.draw_text(
            "Menu F10",
            menu.x,
            menu.y,
            menu.w,
            menu.h,
            family,
            10.5 * fs,
            600,
            pal.text_primary,
            TextAlign::Center,
            crisp,
        );
        self.widgets.push(HitItem {
            rect: menu,
            action: WidgetAction::DocumentMenu,
        });
        if !p.hits.is_empty() {
            let hint = if quick_look {
                match (vi, p.copies.is_empty()) {
                    (true, false) => "Space Đóng   ·   F10 Xem bản trùng",
                    (false, false) => "Space Close   ·   F10 View duplicates",
                    (true, true) => "Space Đóng    Enter Mở",
                    (false, true) => "Space Close    Enter Open",
                }
            } else if vi {
                "↑↓ Chọn    Enter Mở    Space Xem khi đã chọn"
            } else {
                "↑↓ Select    Enter Open    Space Preview selection"
            };
            r.draw_text(
                &format!(
                    "{} / {}    ·    {hint}",
                    p.selected + 1,
                    p.hits.len()
                ),
                x,
                rect.y + rect.h - 25.0 * s,
                w - menu.w,
                18.0 * s,
                family,
                10.5 * fs,
                500,
                secondary,
                TextAlign::Center,
                crisp,
            );
        }
    }

    fn studio_palette(&self) -> StudioPalette {
        if self.config.glass_preset == "github-dark-dimmed" {
            StudioPalette {
                is_gh: true,
                tab_bar_bg: Rgba::u8(28, 33, 40, 0.94),
                card_bg: Rgba::u8(45, 51, 59, 0.94),
                card_border: Rgba::u8(68, 76, 86, 0.92),
                control_bg: Rgba::u8(34, 39, 46, 0.95),
                control_hover: Rgba::u8(55, 62, 71, 0.96),
                text_primary: Rgba::u8(205, 217, 229, 0.98),
                text_secondary: Rgba::u8(194, 206, 219, 0.96),
                toggle_off: Rgba::u8(68, 76, 86, 0.95),
            }
        } else {
            StudioPalette {
                is_gh: false,
                tab_bar_bg: Rgba::new(1.0, 1.0, 1.0, 0.08),
                card_bg: Rgba::new(1.0, 1.0, 1.0, 0.08),
                card_border: Rgba::new(1.0, 1.0, 1.0, 0.16),
                control_bg: Rgba::new(1.0, 1.0, 1.0, 0.10),
                control_hover: Rgba::new(1.0, 1.0, 1.0, 0.18),
                text_primary: Rgba::new(1.0, 1.0, 1.0, 0.96),
                text_secondary: Rgba::new(1.0, 1.0, 1.0, 0.65),
                toggle_off: Rgba::new(1.0, 1.0, 1.0, 0.22),
            }
        }
    }

    pub fn on_clipboard_preview(&mut self, preview: ClipPreview) {
        if !self.config.show_clipboard_preview {
            return;
        }
        match preview {
            ClipPreview::Color { hex, r, g, b } => {
                self.on_system_hud(SystemHudKind::ClipColor { hex, r, g, b });
            }
            ClipPreview::Math { expr, result } => {
                self.on_system_hud(SystemHudKind::ClipMath { expr, result });
            }
            ClipPreview::Translate { translated, .. } => {
                if self.config.can_translate_clip() {
                    self.on_system_hud(SystemHudKind::ClipTranslate { translated });
                }
            }
        }
    }

    fn shelf_index(files: &[String], path: &str) -> Option<usize> {
        files.iter().position(|p| p.eq_ignore_ascii_case(path))
    }

    fn pin_file(&mut self, path: &str) -> bool {
        if Self::shelf_index(&self.config.pinned_files, path).is_some() {
            return false;
        }
        self.config.pinned_files.insert(0, path.to_owned());
        self.config.pinned_files.truncate(12);
        true
    }

    pub fn toggle_document_pin(&mut self, path: &std::path::Path) {
        let name = path.to_string_lossy();
        if let Some(index) = Self::shelf_index(&self.config.pinned_files, &name) {
            self.config.pinned_files.remove(index);
        } else {
            self.pin_file(&name);
        }
        self.dirty = true;
    }

    pub fn on_files_dropped(&mut self, paths: Vec<String>) -> Vec<UiEffect> {
        let mut valid_count = 0usize;
        let mut changed = false;
        for path in paths {
            let trimmed = path.trim();
            if trimmed.is_empty() {
                continue;
            }
            valid_count += 1;
            changed |= self.pin_file(trimmed);
        }
        if valid_count == 0 {
            return Vec::new();
        }
        self.hover_open_at = None;
        self.expanded = true;
        self.settings_open = false;
        self.audio_picker_open = false;
        self.expanded_panel = ExpandedPanel::Shelf;
        // If Explorer drag capture prevented hover tracking (or cursor left on drop), schedule a
        // graceful auto-collapse so the File Shelf NEVER gets permanently stuck expanded!
        if !self.hovered {
            self.collapse_at = Some(Instant::now() + std::time::Duration::from_millis(3500));
        } else {
            self.collapse_at = None;
        }
        self.dirty = true;
        if changed {
            vec![UiEffect::SaveConfig]
        } else {
            Vec::new()
        }
    }

    pub fn wants_live_sys_stats(&self) -> bool {
        self.documents.is_none()
            && (self.config.show_sys_stats
                || (self.show_now_playing() && self.expanded_panel == ExpandedPanel::Perf))
    }

    pub fn wants_live_spectrum(&self) -> bool {
        self.documents.is_none()
            && self.media.has_session
            && self.media.is_playing
            && !self.is_edge_tucked()
            && self.config.visualizer_style != "classic"
            && ((self.show_now_playing() && self.expanded_panel == ExpandedPanel::Media)
                || (!self.expanded
                    && !self.show_vol_hud()
                    && !self.show_system_hud()
                    && !self.show_notif_banner()
                    && self.config.show_media_in_idle
                    && !self.is_lyric_pill_active()))
    }

    fn karaoke_progress(&self) -> f32 {
        let Some(idx) = self.lyric_line_idx else {
            return 1.0;
        };
        let Some(cur_line) = self.lyrics.lines.get(idx) else {
            return 1.0;
        };
        let next_time = self
            .lyrics
            .lines
            .iter()
            .skip(idx + 1)
            .find(|l| !l.text.trim().is_empty())
            .map(|l| l.time_secs)
            .unwrap_or(cur_line.time_secs + 4.0);
        let span = (next_time - cur_line.time_secs).clamp(1.0, 12.0);
        let eff_pos = (self.display_pos_secs
            - (crate::lyrics::BASE_LYRIC_DELAY_SECS + self.effective_lyrics_offset()))
        .max(0.0);
        ((eff_pos - cur_line.time_secs) / span).clamp(0.0, 1.0) as f32
    }

    fn is_taskbar_docked(&self) -> bool {
        self.config.dock_position == "taskbar-left"
    }

    fn compact_pill_h(&self, scale: f32) -> f32 {
        if self.is_taskbar_docked() {
            36.0 * scale
        } else {
            38.0 * scale
        }
    }

    pub fn set_anchor(&mut self, expand_up: bool, anchor_align: u8) {
        self.expand_up = expand_up;
        self.anchor_align = anchor_align;
        self.cur_x = self.target_x(self.cur_w);
        self.capsule_rect = RectF {
            x: self.cur_x,
            y: self.capsule_y(self.cur_h),
            w: self.cur_w,
            h: self.cur_h,
        };
        self.dirty = true;
    }

    pub fn on_pill_click(&mut self) {
        if !self.expanded {
            self.volume_hud_until = None;
            self.expanded = true;
            self.dirty = true;
        }
    }

    pub fn show_vol_hud(&self) -> bool {
        !self.expanded
            && self
                .volume_hud_until
                .map(|t| Instant::now() < t)
                .unwrap_or(false)
    }

    pub fn show_notif_banner(&self) -> bool {
        !self.expanded
            && !self.show_vol_hud()
            && !self.show_system_hud()
            && self.active_notif.is_some()
            && self
                .notif_until
                .map(|t| Instant::now() < t || self.hovered)
                .unwrap_or(false)
    }

    pub fn on_notification(&mut self, banner: NotifBanner) {
        if !self.config.show_notifications || self.config.dnd_mode {
            return;
        }
        let dur_ms = self.config.notif_duration_ms.clamp(2000, 15000) as u64;
        self.active_notif = Some(banner);
        self.notif_until = Some(Instant::now() + std::time::Duration::from_millis(dur_ms));
        self.dirty = true;
    }

    pub fn show_now_playing(&self) -> bool {
        self.expanded && !self.settings_open
    }

    pub fn show_studio(&self) -> bool {
        self.expanded && self.settings_open
    }

    /// True ONLY when synced lyrics are actually available for the playing track — if no lyrics
    /// are found (e.g. non-music YouTube video, podcast, or 90s preview), automatically hides lyrics
    /// and reverts to the original compact Dynamic Island pill (album art + EQ + clock/widgets)!
    pub fn is_lyric_pill_active(&self) -> bool {
        self.config.show_media_in_idle
            && self.media.is_playing
            && self.has_expanded_lyrics()
    }

    #[inline]
    fn track_key_matches(&self) -> bool {
        let t = self.media.title.trim().as_bytes();
        let a = self.media.artist.trim().as_bytes();
        let tk = self.lyrics.track_key.as_bytes();
        tk.len() == t.len() + 1 + a.len()
            && tk[t.len()] == b'|'
            && &tk[..t.len()] == t
            && &tk[t.len() + 1..] == a
    }

    /// True when the expanded Now Playing card should show the centered 3-line Live Lyrics stage.
    pub fn has_expanded_lyrics(&self) -> bool {
        if !self.config.show_lyrics
            || !self.media.has_session
            || self.media.title.trim().is_empty()
        {
            return false;
        }
        self.lyrics.status == LyricStatus::Ready
            && self.track_key_matches()
            && !self.lyrics.lines.is_empty()
    }

    pub fn on_lyrics_update(&mut self, lyrics: TrackLyrics) {
        if self.media.duration_secs <= 0.0 {
            if let Some(dur) = lyrics.duration_secs {
                if dur > 0.0 {
                    self.media.duration_secs = dur.round();
                }
            }
        }
        self.lyrics = lyrics;
        self.sync_active_lyric(Instant::now(), 0.0);
        self.dirty = true;
    }

    fn lyric_fallback_text(&self) -> String {
        let title = self.media.title.trim();
        format!("\u{266A}  {title}")
    }

    fn lyric_text_align(&self) -> TextAlign {
        match self.config.lyrics_align.as_str() {
            "left" => TextAlign::Left,
            "right" => TextAlign::Right,
            _ => TextAlign::Center,
        }
    }

    fn sync_active_lyric(&mut self, now: Instant, dt: f32) {
        let want_lyrics =
            self.is_lyric_pill_active() || (self.show_now_playing() && self.has_expanded_lyrics());
        if !want_lyrics {
            return;
        }
        let offset = self.effective_lyrics_offset();
        let matched = self.lyrics.status == LyricStatus::Ready && self.track_key_matches();
        let (next_idx, next_real_line): (Option<usize>, Option<&str>) = if matched {
            match self.lyrics.line_at(self.display_pos_secs, offset).0 {
                Some((idx, line)) => (Some(idx), Some(line)),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        let is_real = next_real_line.is_some();
        let text_changed = if let Some(line) = next_real_line {
            self.lyric_cur_text != line
        } else {
            let title = self.media.title.trim();
            match self.lyric_cur_text.strip_prefix("\u{266A}  ") {
                Some(rest) => rest != title,
                None => true,
            }
        };

        if next_idx != self.lyric_line_idx || text_changed || is_real != self.lyric_is_real {
            let next_text = match next_real_line {
                Some(line) => line.to_string(),
                None => self.lyric_fallback_text(),
            };
            if !self.lyric_cur_text.is_empty() && next_text != self.lyric_cur_text {
                self.lyric_prev_text = std::mem::take(&mut self.lyric_cur_text);
                self.lyric_prev_w = self.lyric_cur_w;
                self.lyric_prev_scroll_px = self.lyric_scroll_px;
            }
            self.lyric_line_idx = next_idx;
            self.lyric_cur_text = next_text;
            self.lyric_is_real = is_real;
            let instant_1line = !self.expanded
                && self.config.lyrics_idle_lines.clamp(1, 3) == 1
                && self.config.lyrics_transition == "none";
            self.lyric_anim =
                if self.config.reduce_motion || instant_1line || self.lyric_prev_text.is_empty() {
                    1.0
                } else {
                    0.0
                };
            self.lyric_line_started_at = now;
            self.lyric_cur_w = 0.0;
            self.lyric_prev_w = 0.0;
            self.lyric_prev_scroll_px = 0.0;
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
            self.dirty = true;
        } else if dt > 0.0 && now.duration_since(self.lyric_line_started_at).as_micros() > 500 {
            if self.lyric_anim < 1.0 {
                if self.config.reduce_motion {
                    self.lyric_anim = 1.0;
                } else {
                    let speed = 3.1 * self.config.lyrics_transition_speed.clamp(0.3, 2.5);
                    self.lyric_anim = (self.lyric_anim + dt * speed).min(1.0);
                }
                self.dirty = true;
            }
            if self.lyric_overflow_px > 0.5
                && now.duration_since(self.lyric_line_started_at).as_secs_f32() > 0.65
                && self.lyric_scroll_px < self.lyric_overflow_px
            {
                let s = self.config.scale.clamp(0.85, 1.25);
                self.lyric_scroll_px =
                    (self.lyric_scroll_px + dt * 32.0 * s).min(self.lyric_overflow_px);
                self.dirty = true;
            }
        }
    }

    pub fn target_size(&self) -> (f32, f32, f32) {
        let scale = self.config.scale.clamp(0.85, 1.25);
        if self.show_studio() {
            // Keep Studio at crisp 1.0x so controls never shrink or clip
            (536.0, 412.0, 26.0)
        } else if self.show_now_playing() {
            let w = (456.0 * scale).min(CANVAS_W - 16.0);
            if let Some(panel) = &self.documents {
                let (limit, step) = panel.layout(self.config.document_compact, scale, self.config.font_scale);
                let rows = panel.hits.len().min(limit) as f32;
                let height = if panel.preview.is_some() {
                    350.0
                } else if panel.show_guide() && self.edit_buffer.is_empty() {
                    222.0
                } else if panel.hover_text().is_some() || !panel.error.is_empty() {
                    158.0 + step * rows
                } else {
                    116.0 + step * rows.max(1.0)
                };
                return (w, height * scale, 23.0 * scale);
            }
            let h = match self.expanded_panel {
                ExpandedPanel::Focus | ExpandedPanel::Perf => 186.0 * scale,
                ExpandedPanel::Quick => 249.0 * scale,
                ExpandedPanel::Clipboard => {
                    let count = self.clipboard_history.all_items().len();
                    if count == 0 {
                        164.0 * scale
                    } else {
                        let rows = count.clamp(1, 5) as f32;
                        (126.0 + rows * 34.0).max(176.0) * scale
                    }
                }
                ExpandedPanel::Shelf => {
                    if self.config.pinned_files.is_empty() {
                        164.0 * scale
                    } else {
                        let rows = self.config.pinned_files.len().clamp(1, 5) as f32;
                        (112.0 + rows * 34.0).max(156.0) * scale
                    }
                }
                ExpandedPanel::Media => {
                    let lyrics_extra = if self.has_expanded_lyrics() {
                        92.0 * scale
                    } else {
                        0.0
                    };
                    let base_h = 194.0 * scale + lyrics_extra;
                    let picker_extra = if self.audio_picker_open {
                        let count = self.audio_devices.len().clamp(1, 5) as f32;
                        34.0 + count * 34.0 + 10.0
                    } else {
                        0.0
                    };
                    base_h + picker_extra
                }
            };
            (w, h.min(CANVAS_H - 16.0), 26.0 * scale)
        } else if self.show_vol_hud() {
            (
                (288.0 * scale).min(CANVAS_W - 16.0),
                (46.0 * scale).min(CANVAS_H - 16.0),
                23.0 * scale,
            )
        } else if self.show_system_hud() {
            let wide_hud = matches!(
                self.system_hud.as_ref().map(|(k, _)| k),
                Some(
                    SystemHudKind::ClipMath { .. }
                        | SystemHudKind::ClipTranslate { .. }
                        | SystemHudKind::ClipColor { .. }
                        | SystemHudKind::DownloadDone(_)
                )
            );
            let piewheel_hud = matches!(
                self.system_hud.as_ref().map(|(k, _)| k),
                Some(SystemHudKind::PieWheel { .. })
            );
            let w = if piewheel_hud {
                400.0
            } else if wide_hud {
                340.0
            } else {
                276.0
            };
            (
                (w * scale).min(CANVAS_W - 16.0),
                (44.0 * scale).min(CANVAS_H - 16.0),
                22.0 * scale,
            )
        } else if self.show_notif_banner() {
            (
                (376.0 * scale).min(CANVAS_W - 16.0),
                (72.0 * scale).min(CANVAS_H - 16.0),
                24.0 * scale,
            )
        } else if self.is_edge_tucked() {
            ((68.0 * scale).round(), 4.5, 2.25)
        } else if self.is_lyric_pill_active() {
            // Uniform Spotify-style compact column width: normal/long lyric sentences wrap into
            // 1, 2, or 3 balanced sub-lines with generous breathing room between sentences 1 / 2 / 3!
            let eff_fscale = self.config.font_scale.clamp(0.85, 1.35) * scale;
            let active_lh = (12.8 * eff_fscale * 1.15).max(14.0 * scale);
            let sub_lh = (11.0 * eff_fscale * 1.15).max(12.5 * scale);
            let sentence_gap = 7.5 * scale;

            let lines = if self.has_expanded_lyrics() && self.lyric_is_real {
                self.config.lyrics_idle_lines.clamp(1, 3)
            } else {
                1
            };
            let (h, r) = if self.has_expanded_lyrics() && self.lyric_is_real {
                if !self.config.lyrics_dynamic_width && self.lyric_fixed_h > 20.0 {
                    let rad = if lines >= 2 { 16.0 * scale } else { 18.0 * scale };
                    (self.lyric_fixed_h.round(), rad)
                } else {
                    let a_n = self.lyric_active_sublines.clamp(1, 4) as f32;
                    let n_n = self.lyric_next_sublines.clamp(1, 4) as f32;
                    let p_n = self.lyric_prev_sublines.clamp(1, 4) as f32;
                    let active_h = (active_lh * a_n).max(16.5 * scale);
                    let next_h = (sub_lh * n_n).max(14.0 * scale);
                    let prev_h = (sub_lh * p_n).max(14.0 * scale);
                    match lines {
                        3 => (
                            (prev_h
                                + sentence_gap
                                + active_h
                                + sentence_gap
                                + next_h
                                + 28.0 * scale)
                                .round(),
                            16.0 * scale,
                        ),
                        2 => (
                            (active_h + sentence_gap + next_h + 26.0 * scale).round(),
                            16.0 * scale,
                        ),
                        _ => {
                            let min_h = self.compact_pill_h(scale);
                            let pad_v = if self.is_taskbar_docked() {
                                16.0 * scale
                            } else {
                                18.0 * scale
                            };
                            let h = (active_h + pad_v).max(min_h).round();
                            (h, (h * 0.5).min(20.0 * scale))
                        }
                    }
                }
            } else {
                let h = self.compact_pill_h(scale).round();
                (h, h * 0.5)
            };
            let cap_w = (if self.config.lyrics_show_icon {
                480.0 * scale
            } else {
                460.0 * scale
            })
            .min(CANVAS_W - 24.0);
            (
                self.lyric_pill_measured_w
                    .clamp(150.0 * scale, cap_w),
                h.min(CANVAS_H - 20.0),
                r,
            )
        } else {
            // idle_measured_w already includes exact `scale`!
            let h = self.compact_pill_h(scale).round();
            (self.idle_measured_w.clamp(92.0, 420.0), h, h * 0.5)
        }
    }

    pub fn target_x(&self, w: f32) -> f32 {
        match self.anchor_align {
            0 => 12.0,
            2 => (CANVAS_W - w - 12.0).max(10.0),
            _ => (CANVAS_W - w) * 0.5,
        }
    }

    pub fn is_spring_moving(&self) -> bool {
        let (tw, th, tr) = self.target_size();
        let tx = self.target_x(tw);
        (self.cur_w - tw).abs() > 0.35
            || (self.cur_h - th).abs() > 0.35
            || (self.cur_r - tr).abs() > 0.25
            || (self.cur_x - tx).abs() > 0.35
    }

    fn caret_blinks(&self) -> bool {
        match self.focused_field {
            None | Some(FieldId::QuickCapture) => false,
            Some(FieldId::DocumentQuery) => !self.edit_select_all
                && self.documents.as_ref().is_some_and(|panel| !panel.browsing),
            Some(_) => !self.edit_select_all,
        }
    }

    fn tab_animating(&self) -> bool {
        self.expanded && self.documents.is_none()
            && self.tab_position != self.expanded_panel as u8 as f32
    }

    fn documents_animating(&self) -> bool {
        self.documents.as_ref().is_some_and(|p| {
            p.opened.is_some_and(|t| t.elapsed().as_millis() < 180)
                || (!p.reduced
                    && (p.arrived.is_some_and(|t| t.elapsed().as_millis() < 260)
                        || p.opening.is_some()))
        })
    }
    pub fn is_animating(&self) -> bool {
        // Search replaces the entire media card, including EQ and scrolling lyrics.
        if self.documents.is_some() {
            return self.documents_animating() || self.is_spring_moving();
        }
        if self.tab_animating() {
            return true;
        }
        let edge_tucked = self.is_edge_tucked();
        let lyric_mode = !self.expanded && !edge_tucked && self.is_lyric_pill_active();
        let eq_active = self.media.has_session
            && self.media.is_playing
            && !edge_tucked
            && ((self.show_now_playing() && self.expanded_panel == ExpandedPanel::Media)
                || (!self.expanded
                    && !self.show_vol_hud()
                    && !self.show_system_hud()
                    && !self.show_notif_banner()
                    && self.config.show_media_in_idle
                    && !lyric_mode));

        let karaoke_active = lyric_mode
            && self.lyric_is_real
            && self.media.is_playing
            && self.config.lyrics_idle_lines.clamp(1, 3) == 1
            && self.config.lyrics_transition == "karaoke";

        let wavy_active = self.show_now_playing()
            && self.expanded_panel == ExpandedPanel::Media
            && self.media.has_session
            && self.media.is_playing
            && self.config.progress_style == "wavy";

        let lyric_animating = (lyric_mode
            && (self.lyric_anim < 0.999
                || (self.lyric_overflow_px > 0.5
                    && self.lyric_scroll_px + 0.25 < self.lyric_overflow_px
                    && Instant::now()
                        .duration_since(self.lyric_line_started_at)
                        .as_secs_f32()
                        >= 0.65)))
            || (self.show_now_playing()
                && self.expanded_panel == ExpandedPanel::Media
                && self.has_expanded_lyrics()
                && self.lyric_anim < 0.999);

        let title_marquee_active = (self.show_now_playing()
            && self.expanded_panel == ExpandedPanel::Media
            && self.media.is_playing
            && self.title_has_overflow)
            || (lyric_mode && !self.lyric_is_real && self.lyric_overflow_px > 0.5);

        self.is_spring_moving()
            || eq_active
            || karaoke_active
            || wavy_active
            || lyric_animating
            || title_marquee_active
    }

    /// Returns the exact microseconds until the earliest one-shot UI deadline expires so the main loop
    /// can sleep completely in kernel (0 GPU frames, 0% CPU) instead of redrawing static frames!
    pub fn next_deadline_us(&self) -> Option<u64> {
        let now = Instant::now();
        let mut soonest: Option<Instant> = None;
        let mut consider = |opt: Option<Instant>| {
            if let Some(t) = opt {
                soonest = Some(match soonest {
                    Some(cur) => cur.min(t),
                    None => t,
                });
            }
        };
        if self.caret_blinks() {
            consider(self.next_blink.or(Some(now)));
        }
        consider(self.documents.as_ref().and_then(|p| p.hover.as_ref()?.due));
        if self.index_guide_visible() {
            consider(self.index_refresh_at);
        }
        consider(self.hover_open_at);
        consider(self.collapse_at);
        consider(self.edge_reveal_until);
        consider(self.volume_hud_until);
        consider(self.system_hud.as_ref().map(|(_, t)| *t));
        if self.focus_running {
            consider(Some(self.focus_last_tick + std::time::Duration::from_secs(1)));
        }
        if self.quick_timer_running {
            consider(Some(
                self.quick_timer_last_tick + std::time::Duration::from_secs(1),
            ));
        }
        if !self.hovered {
            consider(self.notif_until);
        }
        consider(self.idle_trim_at);

        // Schedule exact zero-CPU wakeup for the next synced lyric sentence (or marquee start)!
        if !self.expanded && self.is_lyric_pill_active() {
            if self.lyrics.status == LyricStatus::Ready && self.track_key_matches() {
                let offset = self.effective_lyrics_offset();
                let rate = self.media.effective_rate();
                let elapsed = now.duration_since(self.last_pos_tick).as_secs_f64();
                let est_pos = self.estimate_pos_at(now, elapsed, rate);
                let (cur_at_est, next_t) = self.lyrics.line_at(est_pos, offset);
                let est_idx = cur_at_est.map(|(i, _)| i);
                if est_idx != self.lyric_line_idx {
                    // Line boundary already crossed -> trigger immediate deadline_due wakeup!
                    consider(Some(now));
                } else if let Some(nt) = next_t {
                    let delta = (nt - est_pos) / rate;
                    if delta <= 0.002 {
                        consider(Some(now));
                    } else {
                        consider(Some(
                            now + std::time::Duration::from_micros((delta * 1_000_000.0) as u64),
                        ));
                    }
                }
            }
            if self.lyric_overflow_px > 0.5 && self.lyric_scroll_px < 0.1 {
                consider(Some(
                    self.lyric_line_started_at + std::time::Duration::from_millis(650),
                ));
            }
        }

        // If the FPS counter is visible and still displays a non-zero value from a recently
        // completed animation, schedule a single one-shot wake at +900ms to drop it cleanly to 0Hz
        // and then sleep at 0% CPU.
        if (self.config.show_fps_overlay || self.show_studio()) && self.live_fps > 0 {
            consider(Some(
                self.fps_last_sample + std::time::Duration::from_millis(900),
            ));
        }

        soonest.map(|t| {
            if t <= now {
                500
            } else {
                (t.duration_since(now).as_micros() as u64).max(500)
            }
        })
    }

    /// Returns desired frame interval in microseconds for continuous animations only:
    /// - Caps collapsed lyric transitions and Auto springs to 120Hz unless the user explicitly
    ///   selects higher `target_fps` or `uncap_fps` (never forces spin just for `show_fps_overlay`!)
    /// - 20Hz/30Hz for EQ bars. Caret blinks use one-shot deadlines.
    pub fn desired_frame_us(&self, effective_hz: u32) -> u64 {
        let explicit_high_hz = self.config.target_fps > 0 || self.config.uncap_fps;
        let full_us = (1_000_000 / effective_hz.clamp(30, 500) as u64).max(1800);
        let auto_spring_us = if explicit_high_hz {
            full_us
        } else {
            full_us.max(8_333) // Cap Auto springs at 120Hz (half GPU frames on 240Hz panels!)
        };
        let lyric_trans_us = if explicit_high_hz {
            full_us
        } else {
            full_us.max(8_333) // 120Hz exact 1/2 VSync lock on 240Hz monitors -> zero beat judder, half GPU!
        };

        if self.active_slider.is_some() {
            full_us
        } else if !self.expanded
            && self.is_lyric_pill_active()
            && (self.lyric_anim < 0.999 || self.is_spring_moving())
        {
            lyric_trans_us
        } else if self.tab_animating() || self.is_spring_moving() || self.documents_animating() {
            auto_spring_us
        } else if self.show_now_playing() && self.has_expanded_lyrics() && self.lyric_anim < 0.999
        {
            lyric_trans_us
        } else if (!self.expanded
            && self.is_lyric_pill_active()
            && self.lyric_overflow_px > 0.5)
            || (self.show_now_playing()
                && self.expanded_panel == ExpandedPanel::Media
                && self.media.is_playing
                && self.title_has_overflow)
        {
            16_666 // 60Hz silky horizontal marquee scroll (long titles/artists or fallback title)
        } else if self.media.has_session && self.media.is_playing {
            if self.expanded {
                if self.wants_live_spectrum() {
                    25_000 // 40Hz crisp live WASAPI FFT visualizer & wavy progress
                } else {
                    33_333 // 30Hz smooth EQ/wavy when expanded
                }
            } else if (self.is_lyric_pill_active()
                && self.config.lyrics_idle_lines.clamp(1, 3) == 1
                && self.config.lyrics_transition == "karaoke")
                || self.wants_live_spectrum()
            {
                33_333 // 30Hz silky low-GPU karaoke sweep or live WASAPI spectrum in collapsed pill
            } else {
                50_000 // 20Hz ultra-low-GPU EQ when collapsed pill
            }
        } else {
            // Defensive fallback for other visual transitions.
            auto_spring_us
        }
    }

    /// Advances frame-rate-independent damped springs & timers. Returns any side effects.
    /// Predicts the monotonic smoothed lyric playback position at `now`: advances at
    /// `playback_rate`, smoothly eases toward the SMTC anchor without ever stepping backwards
    /// across a lyric boundary, and snaps cleanly on large seeks (>350ms).
    fn estimate_pos_at(&self, now: Instant, elapsed: f64, rate: f64) -> f64 {
        if !self.media.is_playing {
            return self.display_pos_secs;
        }
        let predicted = self.display_pos_secs + elapsed.max(0.0) * rate;
        let next = if let Some((anchor_pos, anchor_at)) = self.smtc_anchor {
            let target = anchor_pos + now.saturating_duration_since(anchor_at).as_secs_f64() * rate;
            let err = target - predicted;
            if err.abs() > 0.35 {
                target
            } else {
                // Frame-rate-independent exponential convergence toward audio anchor, never backwards!
                let gain = (1.0 - (-6.0 * elapsed.max(0.0)).exp()).clamp(0.0, 1.0);
                (predicted + err * gain).max(self.display_pos_secs)
            }
        } else {
            predicted
        };
        if self.media.duration_secs > 0.0 {
            next.min(self.media.duration_secs).max(0.0)
        } else {
            next.max(0.0)
        }
    }

    fn index_guide_visible(&self) -> bool {
        self.show_index_guide && self.expanded && self.expanded_panel == ExpandedPanel::Quick
            && self.documents.is_none() && !self.settings_open && !self.audio_picker_open
    }

    pub fn tick(&mut self, dt: f32) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        let now = Instant::now();

        if self.caret_blinks() {
            if self.next_blink.is_none_or(|at| now >= at) {
                self.caret_on = self.next_blink.is_none() || !self.caret_on;
                self.next_blink = Some(now + std::time::Duration::from_millis(500));
                self.dirty = true;
            }
        } else {
            self.next_blink = None;
            self.caret_on = true;
        }

        if let Some(hover) = self.documents.as_mut().and_then(|p| p.hover.as_mut()) {
            if hover.due.is_some_and(|due| due <= now) {
                hover.due = None;
                self.dirty = true;
            }
        }
        if self.index_guide_visible() && self.index_refresh_at.is_some_and(|due| due <= now) {
            self.index_refresh_at = Some(now + std::time::Duration::from_secs(8));
            effects.push(UiEffect::RefreshIndex);
        }

        // Count live FPS ONLY during continuous animation bursts (demand-driven idle sleep = 0% GPU, not "1 FPS"!)
        let fps_elapsed = now.duration_since(self.fps_last_sample).as_secs_f32();
        if fps_elapsed > 0.85 {
            if self.live_fps != 0 {
                self.live_fps = 0;
                self.dirty = true;
            }
            self.fps_frames = 1;
            self.fps_last_sample = now;
        } else {
            self.fps_frames += 1;
            if fps_elapsed >= 0.45 {
                let next_fps = if self.fps_frames >= 4 {
                    ((self.fps_frames as f32) / fps_elapsed).round() as u32
                } else {
                    0
                };
                if self.live_fps != next_fps {
                    self.live_fps = next_fps;
                    if self.config.show_fps_overlay || self.show_studio() {
                        self.dirty = true;
                    }
                }
                self.fps_frames = 0;
                self.fps_last_sample = now;
            }
        }

        // Hover-to-open timer
        if let Some(open_at) = self.hover_open_at {
            if now >= open_at {
                self.hover_open_at = None;
                if self.hovered && !self.expanded {
                    self.volume_hud_until = None;
                    self.expanded = true;
                    self.dirty = true;
                }
            }
        }

        // Delayed collapse timer (when instantCollapse is OFF)
        if let Some(col_at) = self.collapse_at {
            if now >= col_at {
                self.collapse_at = None;
                if !self.hovered && !self.settings_open && self.active_slider.is_none() {
                    self.expanded = false;
                    self.audio_picker_open = false;
                    self.idle_trim_at = Some(now + std::time::Duration::from_millis(1200));
                    self.dirty = true;
                }
            }
        }

        // Volume HUD auto-dismiss
        if let Some(until) = self.volume_hud_until {
            if now >= until {
                self.volume_hud_until = None;
                self.dirty = true;
            }
        }

        // Edge auto-hide grace timer expiry -> smoothly tuck back to top edge
        if let Some(until) = self.edge_reveal_until {
            if now >= until {
                self.edge_reveal_until = None;
                self.dirty = true;
            }
        }

        // System HUD auto-dismiss (Caps/NumLock, Brightness, Bluetooth/USB, Focus complete)
        if let Some((_, until)) = self.system_hud {
            if now >= until {
                self.system_hud = None;
                self.dirty = true;
            }
        }

        // Pomodoro Focus Timer (event-driven 1Hz tick — zero GPU spin when idle!)
        if self.focus_running {
            let elapsed_secs = now.duration_since(self.focus_last_tick).as_secs() as u32;
            if elapsed_secs >= 1 {
                self.focus_last_tick += std::time::Duration::from_secs(elapsed_secs as u64);
                self.focus_rem_secs = self.focus_rem_secs.saturating_sub(elapsed_secs);
                self.dirty = true;
                if self.focus_rem_secs == 0 {
                    self.focus_running = false;
                    self.focus_rem_secs = self.focus_total_secs;
                    self.on_system_hud(SystemHudKind::FocusComplete);
                }
            }
        }

        // Instant Quick Timer countdown (event-driven 1Hz tick)
        if self.quick_timer_running {
            let elapsed_secs = now.duration_since(self.quick_timer_last_tick).as_secs() as u32;
            if elapsed_secs >= 1 {
                self.quick_timer_last_tick += std::time::Duration::from_secs(elapsed_secs as u64);
                self.quick_timer_rem = self.quick_timer_rem.saturating_sub(elapsed_secs);
                self.dirty = true;
                if self.quick_timer_rem == 0 {
                    self.quick_timer_running = false;
                    self.quick_timer_total = 0;
                    self.quick_timer_label.clear();
                    self.on_system_hud(SystemHudKind::FocusComplete);
                }
            }
        }

        // Notification banner auto-dismiss (pauses while hovered so user can read/click!)
        if let Some(until) = self.notif_until {
            if !self.hovered && now >= until {
                self.notif_until = None;
                self.active_notif = None;
                self.dirty = true;
            }
        }

        // Idle RAM & GPU working-set trim (runs in both ultra-low and balanced modes!)
        if let Some(trim_at) = self.idle_trim_at {
            if now >= trim_at {
                self.idle_trim_at = None;
                if !self.expanded && self.config.memory_mode != "performance" {
                    effects.push(UiEffect::TrimRam);
                }
            }
        }

        // Smooth sub-10ms monotonic playback clock (rate-aware + anchor-convergent, zero backward snap!)
        if self.media.is_playing
            && self.active_slider.map(|s| s.0) != Some(SliderId::Seek)
            && self.seek_hold_until.map(|t| now > t).unwrap_or(true)
        {
            let elapsed = now.duration_since(self.last_pos_tick).as_secs_f64();
            if elapsed > 0.0 {
                let rate = self.media.effective_rate();
                self.display_pos_secs = self.estimate_pos_at(now, elapsed, rate);
                self.last_pos_tick = now;
            }
        } else {
            self.last_pos_tick = now;
            // Clear stale anchor while paused or seeking so resuming NEVER adds paused wall time!
            self.smtc_anchor = None;
        }

        self.sync_active_lyric(now, dt);

        // Ping-pong marquee clock for long song titles/artists (Now Playing or fallback lyric pill)
        if self.show_now_playing() || (self.is_lyric_pill_active() && !self.lyric_is_real) {
            self.title_marquee_secs = (self.title_marquee_secs + dt) % 3600.0;
        } else {
            self.title_marquee_secs = 0.0;
        }

        // Equalizer, smoothed visualizer & wavy progress bar phases
        if self.media.has_session && self.media.is_playing {
            self.eq_phase = (self.eq_phase + dt * 6.5) % (std::f32::consts::TAU * 100.0);
            self.wavy_phase = (self.wavy_phase + dt * 5.2) % (std::f32::consts::TAU * 100.0);
        }
        // Frame-rate-independent 4-bar visualizer smoothing (zero 4<->5 bar geometry flicker!)
        let has_signal = self.spectrum_bands.iter().any(|&v| v > 0.01);
        if has_signal && self.media.is_playing && self.config.visualizer_style != "classic" {
            self.viz_live_seen = (self.viz_live_seen + dt * 4.0).min(1.0);
        } else {
            self.viz_live_seen = (self.viz_live_seen - dt * 0.8).max(0.0);
        }
        let freqs = [1.0f32, 1.35, 0.85, 1.18];
        let offsets = [0.0f32, 1.2, 2.4, 0.6];
        let live_targets = [
            self.spectrum_bands[0],
            (self.spectrum_bands[1] * 0.65 + self.spectrum_bands[2] * 0.35),
            (self.spectrum_bands[2] * 0.45 + self.spectrum_bands[3] * 0.55),
            (self.spectrum_bands[3] * 0.35 + self.spectrum_bands[4] * 0.65),
        ];
        let alpha = (1.0 - (-14.0 * dt.clamp(0.001, 0.05)).exp()).clamp(0.05, 1.0);
        for i in 0..4 {
            let target = if !self.media.is_playing {
                0.30
            } else if self.config.visualizer_style == "classic" || self.viz_live_seen <= 0.01 {
                0.30 + 0.70 * ((self.eq_phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5)
            } else {
                // Blend smoothly between live FFT energy and classic sine during transitions
                let sine_lvl =
                    0.30 + 0.70 * ((self.eq_phase * freqs[i] + offsets[i]).sin() * 0.5 + 0.5);
                let live_lvl = (0.28 + live_targets[i].clamp(0.0, 1.0) * 0.72).clamp(0.28, 1.0);
                sine_lvl + (live_lvl - sine_lvl) * self.viz_live_seen
            };
            self.viz_smooth[i] += (target - self.viz_smooth[i]) * alpha;
        }

        // Critically-damped exponential spring interpolation (identically silky at 60Hz..360Hz!)
        let (tw, th, tr) = self.target_size();
        let tx = self.target_x(tw);
        let tab = self.expanded_panel as u8 as f32;
        if self.config.reduce_motion || self.documents.as_ref().is_some_and(|p| p.reduced) {
            self.tab_position = tab;
            self.cur_w = tw;
            self.cur_h = th;
            self.cur_r = tr;
            self.cur_x = tx;
        } else {
            let speed = 18.0 * self.config.animation_speed.clamp(0.3, 2.0);
            let alpha = 1.0 - (-speed * dt.clamp(0.001, 0.05)).exp();
            self.tab_position += (tab - self.tab_position) * alpha;
            if !self.expanded || self.documents.is_some() || (tab - self.tab_position).abs() < 0.003 {
                self.tab_position = tab;
            }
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
        effects
    }

    pub fn on_hover_enter(&mut self) {
        self.hovered = true;
        self.collapse_at = None;
        self.edge_reveal_until = None;
        self.idle_trim_at = None;
        // When a notification banner is showing, hovering keeps it open for reading/clicking
        // instead of immediately replacing it with the media player!
        if self.show_notif_banner() {
            self.dirty = true;
            return;
        }
        if !self.expanded && self.config.hover_to_open {
            let delay_ms = self.config.hover_open_delay_ms as u64;
            if delay_ms == 0 {
                self.volume_hud_until = None;
                self.expanded = true;
            } else {
                self.hover_open_at =
                    Some(Instant::now() + std::time::Duration::from_millis(delay_ms));
            }
        }
        self.dirty = true;
    }

    pub fn on_hover_leave(&mut self) {
        if let Some(p) = self.documents.as_mut() {
            self.dirty |= p.hover.take().is_some();
            p.pressed_pin = None;
        }
        self.hovered = false;
        self.hover_open_at = None;

        // While Settings Studio or Quick Capture input is active, NEVER auto-collapse on cursor leave!
        if self.settings_open
            || self.active_slider.is_some()
            || self.documents.is_some()
            || self.focused_field == Some(FieldId::QuickCapture)
        {
            return;
        }

        if self.active_notif.is_some() && !self.expanded {
            // Give a short grace period after cursor leaves notification banner
            self.notif_until = Some(Instant::now() + std::time::Duration::from_millis(1200));
            self.dirty = true;
        }

        if self.expanded {
            if self.config.instant_collapse {
                // Instant 0ms collapse the exact moment cursor exits Dynamic Island border!
                self.expanded = false;
                self.audio_picker_open = false;
                self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
            } else if self.config.auto_collapse_ms > 0 {
                self.collapse_at = Some(
                    Instant::now()
                        + std::time::Duration::from_millis(self.config.auto_collapse_ms as u64),
                );
            }
            self.dirty = true;
        }
        if self.config.auto_hide_edge && !self.expand_up {
            // Brief grace before tucking back into the top edge lip
            self.edge_reveal_until = Some(Instant::now() + std::time::Duration::from_millis(650));
            self.dirty = true;
        }
    }

    pub fn on_volume_external(&mut self, vol: VolumeState) {
        self.volume = vol;
        if self.config.show_volume_hud && !self.expanded {
            self.volume_hud_until = Some(Instant::now() + std::time::Duration::from_millis(1600));
        }
        self.dirty = true;
    }

    pub fn on_media_update(&mut self, media: MediaInfo) {
        let track_changed =
            media.title.trim() != self.media.title.trim()
                || media.artist.trim() != self.media.artist.trim();
        let seek_locked = self
            .seek_hold_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        let now = Instant::now();
        if self.active_slider.map(|s| s.0) != Some(SliderId::Seek)
            && !seek_locked
            && (track_changed || media.has_valid_position)
        {
            if track_changed && !media.has_valid_position {
                self.display_pos_secs = 0.0;
                self.smtc_anchor = None;
                self.last_pos_tick = now;
            } else {
                let rate = media.effective_rate();
                let hop = if media.is_playing {
                    media
                        .position_updated_at
                        .map(|t| now.saturating_duration_since(t).as_secs_f64())
                        .unwrap_or(0.0)
                        .min(1.0)
                        * rate
                } else {
                    0.0
                };
                let pos = if media.duration_secs > 0.0 {
                    (media.position_secs + hop).min(media.duration_secs)
                } else {
                    media.position_secs + hop
                };
                // Only keep a live convergence anchor when actively playing with a valid SMTC timeline!
                self.smtc_anchor = if media.is_playing && media.has_valid_position {
                    Some((pos, now))
                } else {
                    None
                };
                // Snap immediately on track change, pause/resume, or real seek (>350ms drift).
                // Smaller SMTC jitter converges smoothly via `estimate_pos_at` without ever stepping backwards!
                let diff = pos - self.display_pos_secs;
                let snap = track_changed
                    || !media.is_playing
                    || !self.media.is_playing
                    || diff.abs() > 0.35;
                if snap {
                    self.display_pos_secs = pos;
                    self.last_pos_tick = now;
                }
            }
        } else if !media.is_playing {
            self.smtc_anchor = None;
        }
        if track_changed {
            self.art = None;
            self.art_id = 0;
            self.lyric_line_idx = None;
            self.lyric_cur_text.clear();
            self.lyric_prev_text.clear();
            self.title_marquee_secs = 0.0;
            self.title_has_overflow = false;
            self.lyric_is_real = false;
            self.lyric_anim = 1.0;
            self.lyric_cur_w = 0.0;
            self.lyric_prev_w = 0.0;
            self.lyric_prev_scroll_px = 0.0;
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
        }
        self.media = media;
        self.sync_active_lyric(now, 0.0);
        self.dirty = true;
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) -> Vec<UiEffect> {
        if let Some(p) = self.documents.as_mut() {
            if !p.results_current(&self.edit_buffer, &self.config.document_filter) {
                p.pressed = None;
            }
            let row = self.widgets.iter().rev().find(|w| w.rect.contains(x, y));
            let hit = match row.map(|w| &w.action) {
                Some(WidgetAction::OpenDocument(i))
                    if p.results_current(&self.edit_buffer, &self.config.document_filter)
                        && !p.native_menu && !p.dragging && p.pressed.is_none()
                        && p.pressed_pin.is_none() && p.preview.is_none() && p.opening.is_none() =>
                    p.hits.get(*i).filter(|hit| !p.unavailable.contains(&hit.path)),
                _ => None,
            };
            if p.hover.as_ref().map(|h| &h.path) != hit.map(|h| &h.path) {
                p.hover = hit.map(|h| crate::documents::HoverPreview {
                    path: h.path.clone(),
                    due: Some(Instant::now() + std::time::Duration::from_millis(350)),
                });
                self.dirty = true;
            }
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
        let prev_hov = if self.expanded && self.active_slider.is_none() {
            self.widgets
                .iter()
                .rposition(|w| w.rect.contains(self.mouse_x, self.mouse_y))
        } else {
            None
        };
        let prev_lyr_hov = self
            .lyrics_stage_rect
            .map(|r| r.contains(self.mouse_x, self.mouse_y))
            .unwrap_or(false);
        self.mouse_x = x;
        self.mouse_y = y;
        let mut effects = Vec::new();
        if let Some((sid, rect, min, max)) = self.active_slider {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, false);
            self.dirty = true;
        } else if self.expanded {
            let next_hov = self.widgets.iter().rposition(|w| w.rect.contains(x, y));
            if next_hov != prev_hov
                && next_hov.is_some_and(|i| {
                    matches!(self.widgets[i].action, WidgetAction::DocumentLauncher)
                })
            {
                effects.push(UiEffect::PrewarmDocuments);
            }
            let next_lyr_hov = self
                .lyrics_stage_rect
                .map(|r| r.contains(x, y))
                .unwrap_or(false);
            if next_hov != prev_hov || next_lyr_hov != prev_lyr_hov {
                self.dirty = true;
            }
        }
        effects
    }

    /// Returns `(effects, can_start_drag)`.
    pub fn on_mouse_down(&mut self, x: f32, y: f32) -> (Vec<UiEffect>, bool) {
        self.pressed_quick_action = None;
        self.mouse_x = x;
        self.mouse_y = y;
        let mut effects = Vec::new();

        // Commit any open text field if clicking outside it
        let clicked_widget = self
            .widgets
            .iter()
            .rev()
            .find(|w| w.rect.contains(x, y))
            .map(|w| (w.rect, w.action.clone()));

        if let Some(p) = self.documents.as_mut() {
            self.dirty |= p.hover.take().is_some();
            p.pressed_pin = None;
            match clicked_widget.map(|(_, a)| a) {
                Some(WidgetAction::DocumentPin(i)) => {
                    if p.results_current(&self.edit_buffer, &self.config.document_filter) {
                        p.pressed_pin = p.hits.get(i).map(|hit| hit.path.clone());
                    }
                }
                Some(WidgetAction::DocumentMenu) => effects.push(UiEffect::DocumentMenu),
                Some(WidgetAction::ClearRecentDocuments) if p.query.is_empty() => {
                    if p.confirm_clear {
                        self.config.recent_documents.clear();
                        self.config.document_opens.clear();
                        p.filter.clear();
                        effects.push(UiEffect::SaveConfig);
                    }
                    p.confirm_clear = !p.confirm_clear;
                    self.dirty = true;
                }
                Some(WidgetAction::ForgetDocument(i)) if p.query.is_empty() => {
                    if let Some(hit) = p.hits.get(i) {
                        self.config
                            .recent_documents
                            .retain(|path| path != &hit.path);
                        self.config.retain_document_history();
                        p.filter.clear();
                        effects.push(UiEffect::SaveConfig);
                        self.dirty = true;
                    }
                }
                Some(WidgetAction::DocumentHelp(install)) => {
                    effects.push(UiEffect::DocumentHelp(install))
                }
                Some(WidgetAction::DocumentFilter(i)) => {
                    self.config.document_filter = crate::documents::FILTERS[i].0.into();
                    effects.push(UiEffect::SaveConfig);
                    self.dirty = true;
                }
                Some(WidgetAction::OpenDocument(i)) => {
                    if p.results_current(&self.edit_buffer, &self.config.document_filter) {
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
                    if p.preview.take().is_some() {
                        self.dirty = true;
                    } else {
                        effects.push(UiEffect::CloseDocuments(true));
                    }
                }
                _ => {
                    if let Some(p) = self.documents.as_mut() {
                        p.browsing = false;
                        p.preview = None;
                    }
                    self.dirty = true;
                }
            }
            return (effects, false);
        }
        if let Some((rect, action)) = &clicked_widget {
            if matches!(action, WidgetAction::DocumentIndexGuide | WidgetAction::DocumentSetup |
                WidgetAction::DocumentHelp(false) | WidgetAction::DocumentLauncher) {
                self.pressed_quick_action = Some((*rect, action.clone()));
                return (effects, false);
            }
        }
        if let Some(prev_field) = self.focused_field {
            let same_field = matches!(
                clicked_widget,
                Some((_, WidgetAction::FocusField(f))) if f == prev_field
            );
            if !same_field {
                self.commit_focused_field(&mut effects);
                effects.push(UiEffect::SetFocusable(false));
            }
        }

        if let Some((rect, action)) = clicked_widget {
            match action {
                WidgetAction::DocumentMenu
                | WidgetAction::ClearRecentDocuments
                | WidgetAction::ForgetDocument(_)
                | WidgetAction::DocumentHelp(_)
                | WidgetAction::DocumentFolder(_)
                | WidgetAction::DocumentCopy(_)
                | WidgetAction::DocumentPin(_)
                | WidgetAction::DocumentFilter(_)
                | WidgetAction::OpenDocument(_)
                | WidgetAction::CloseDocuments => {}
                WidgetAction::MediaPrev => effects.push(UiEffect::MediaCmd(MediaCommand::Previous)),
                WidgetAction::MediaToggle => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::TogglePlay))
                }
                WidgetAction::MediaNext => effects.push(UiEffect::MediaCmd(MediaCommand::Next)),
                WidgetAction::MediaSwitch => {
                    effects.push(UiEffect::MediaCmd(MediaCommand::SwitchSession(1)))
                }
                WidgetAction::ActivateMediaSource => {
                    effects.push(UiEffect::ActivateMediaSource);
                }
                WidgetAction::ToggleMute => effects.push(UiEffect::ToggleMute),
                WidgetAction::ToggleAudioPicker => {
                    self.audio_picker_open = !self.audio_picker_open;
                    self.picker_scroll_y = 0.0;
                    if self.audio_picker_open {
                        effects.push(UiEffect::RefreshAudioDevices);
                    }
                }
                WidgetAction::SelectAudioDevice(id) => {
                    for d in &mut self.audio_devices {
                        d.is_default = d.id == id;
                    }
                    effects.push(UiEffect::SetAudioOutputDevice(id));
                }
                WidgetAction::OpenStudio => {
                    self.expanded = true;
                    self.settings_open = true;
                    self.audio_picker_open = false;
                    self.scroll_y = 0.0;
                }
                WidgetAction::CloseStudio => {
                    self.settings_open = false;
                    self.focused_field = None;
                    self.edit_select_all = false;
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::CollapseAll => {
                    self.settings_open = false;
                    self.expanded = false;
                    self.audio_picker_open = false;
                    self.focused_field = None;
                    self.edit_select_all = false;
                    self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::SelectTab(tab) => {
                    self.studio_tab = tab;
                    self.scroll_y = 0.0;
                }
                WidgetAction::ResetConfig => effects.push(UiEffect::ResetConfig),
                WidgetAction::ToggleReduceMotion => {
                    self.config.reduce_motion = !self.config.reduce_motion;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetFontSharpness(m) => {
                    self.config.font_sharpness = m.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetFontFamily(f) => {
                    self.config.font_family = f.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetGlassPreset(p) => {
                    self.config.glass_preset = p.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAmbientGlow => {
                    self.config.ambient_glow = !self.config.ambient_glow;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetAccent(hex) => {
                    self.config.accent_color = hex.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetDockPosition(pos) => {
                    self.config.dock_position = pos.to_string();
                    effects.push(UiEffect::SaveConfig);
                    effects.push(UiEffect::RepositionWindow);
                }
                WidgetAction::ToggleHoverOpen => {
                    self.config.hover_to_open = !self.config.hover_to_open;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleInstantCollapse => {
                    self.config.instant_collapse = !self.config.instant_collapse;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyrics => {
                    self.config.show_lyrics = !self.config.show_lyrics;
                    if self.config.show_lyrics {
                        self.sync_active_lyric(Instant::now(), 0.0);
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyricsIcon => {
                    self.config.lyrics_show_icon = !self.config.lyrics_show_icon;
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleWebBrowsingMode => {
                    self.config.web_browsing_mode = !self.config.web_browsing_mode;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsIdleLines(n) => {
                    self.config.lyrics_idle_lines = n.clamp(1, 3);
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLyricsDynamicWidth => {
                    self.config.lyrics_dynamic_width = !self.config.lyrics_dynamic_width;
                    self.lyric_cur_w = 0.0;
                    self.lyric_scroll_px = 0.0;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsAlign(align) => {
                    self.config.lyrics_align = align.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLyricsTransition(mode) => {
                    self.config.lyrics_transition = mode.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAutoBtLyricsOffset => {
                    self.config.auto_bt_lyrics_offset = !self.config.auto_bt_lyrics_offset;
                    self.sync_active_lyric(Instant::now(), 0.0);
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::NudgeSongLyricOffset(delta) => {
                    if let Some(key) = self.active_song_offset_key() {
                        let cur = self
                            .config
                            .song_lyrics_offsets
                            .get(&key)
                            .copied()
                            .unwrap_or(0.0);
                        let next = ((cur + delta) * 10.0).round() / 10.0;
                        let clamped = next.clamp(-60.0, 60.0);
                        if clamped.abs() < 0.05 {
                            self.config.song_lyrics_offsets.remove(&key);
                        } else {
                            if !self.config.song_lyrics_offsets.contains_key(&key)
                                && self.config.song_lyrics_offsets.len() >= 200
                            {
                                if let Some(first_k) =
                                    self.config.song_lyrics_offsets.keys().next().cloned()
                                {
                                    self.config.song_lyrics_offsets.remove(&first_k);
                                }
                            }
                            self.config.song_lyrics_offsets.insert(key, clamped);
                        }
                        self.sync_active_lyric(Instant::now(), 0.0);
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::ResetSongLyricOffset => {
                    if let Some(key) = self.active_song_offset_key() {
                        if self.config.song_lyrics_offsets.remove(&key).is_some() {
                            self.sync_active_lyric(Instant::now(), 0.0);
                            effects.push(UiEffect::SaveConfig);
                        }
                    }
                }
                WidgetAction::SetVisualizerStyle(style) => {
                    self.config.visualizer_style = style.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetProgressStyle(style) => {
                    self.config.progress_style = style.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetIslandShape(shape) => {
                    self.config.island_shape = shape.to_string();
                    self.capsule_rect.y = self.capsule_y(self.cur_h);
                    effects.push(UiEffect::SaveConfig);
                    effects.push(UiEffect::RepositionWindow);
                }
                WidgetAction::ToggleCtrlClickThrough => {
                    self.config.ctrl_click_through = !self.config.ctrl_click_through;
                    if !self.config.ctrl_click_through {
                        self.ctrl_passthrough = false;
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleAutoHideEdge => {
                    self.config.auto_hide_edge = !self.config.auto_hide_edge;
                    self.edge_reveal_until = None;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleMagneticSnap => {
                    self.config.magnetic_snap = !self.config.magnetic_snap;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleSystemHuds => {
                    self.config.show_system_huds = !self.config.show_system_huds;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLockPosition => {
                    self.config.lock_position = !self.config.lock_position;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SelectExpandedPanel(panel) => {
                    self.audio_picker_open = false;
                    self.clip_scroll_y = 0.0;
                    self.expanded_panel = panel;
                }
                WidgetAction::FocusToggleRun => {
                    self.focus_running = !self.focus_running;
                    self.focus_last_tick = Instant::now();
                }
                WidgetAction::FocusReset => {
                    self.focus_running = false;
                    self.focus_rem_secs = self.focus_total_secs;
                    self.focus_last_tick = Instant::now();
                }
                WidgetAction::FocusSetMinutes(mins) => {
                    let secs = mins.clamp(1, 120) * 60;
                    self.focus_total_secs = secs;
                    self.focus_rem_secs = secs;
                    self.focus_running = false;
                    self.focus_last_tick = Instant::now();
                }
                WidgetAction::ShelfOpenFile(idx) => {
                    if let Some(p) = self.config.pinned_files.get(idx).cloned() {
                        effects.push(UiEffect::OpenFilePath(p));
                    }
                }
                WidgetAction::ShelfDragFile(idx) => {
                    if let Some(p) = self.config.pinned_files.get(idx).cloned() {
                        effects.push(UiEffect::StartFileDragOut(p));
                    }
                }
                WidgetAction::ShelfRemoveFile(idx) => {
                    if idx < self.config.pinned_files.len() {
                        self.config.pinned_files.remove(idx);
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::ShelfClearAll => {
                    if !self.config.pinned_files.is_empty() {
                        self.config.pinned_files.clear();
                        effects.push(UiEffect::SaveConfig);
                    }
                }
                WidgetAction::ToggleClock => {
                    self.config.show_clock = !self.config.show_clock;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleClock24h => {
                    self.config.clock_24h = !self.config.clock_24h;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleSysStats => {
                    self.config.show_sys_stats = !self.config.show_sys_stats;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleBattery => {
                    self.config.show_battery = !self.config.show_battery;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::TogglePrivacyDots => {
                    self.config.show_privacy_dots = !self.config.show_privacy_dots;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleNotifications => {
                    self.config.show_notifications = !self.config.show_notifications;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::OpenNotif => {
                    if let Some(n) = self.active_notif.take() {
                        self.notif_until = None;
                        effects.push(UiEffect::ActivateNotification {
                            target_hwnd: n.target_hwnd,
                            app_match_hint: n.app_match_hint,
                        });
                    }
                }
                WidgetAction::DismissNotif => {
                    self.active_notif = None;
                    self.notif_until = None;
                }
                WidgetAction::ToggleFullscreenHide => {
                    self.config.fullscreen_auto_hide = !self.config.fullscreen_auto_hide;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::DocumentIndexGuide | WidgetAction::DocumentSetup | WidgetAction::DocumentLauncher => {}
                WidgetAction::ToggleGhostMode => {
                    self.config.ghost_mode = !self.config.ghost_mode;
                    effects.push(UiEffect::ApplyGhostMode(self.config.ghost_mode));
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleStartWithWindows => {
                    self.config.start_with_windows = !self.config.start_with_windows;
                    effects.push(UiEffect::ApplyStartWithWindows(self.config.start_with_windows));
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::SetLanguage(code) => {
                    self.config.language = code.to_string();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleMicMute => {
                    effects.push(UiEffect::ToggleMicMute);
                }
                WidgetAction::PasteClipText(text) => {
                    self.expanded = false;
                    self.settings_open = false;
                    self.audio_picker_open = false;
                    self.focused_field = None;
                    self.edit_select_all = false;
                    self.collapse_at = None;
                    effects.push(UiEffect::SetFocusable(false));
                    effects.push(UiEffect::PasteClipText(text));
                    self.on_system_hud(SystemHudKind::ClipPasted);
                }
                WidgetAction::TogglePinClip(text) => {
                    self.clipboard_history.toggle_pin(&text);
                    self.config.pinned_clips = self.clipboard_history.pinned.clone();
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ClearClipRecent => {
                    self.clipboard_history.clear_recent();
                }
                WidgetAction::ToggleDnd => {
                    self.config.dnd_mode = !self.config.dnd_mode;
                    if self.config.dnd_mode {
                        self.active_notif = None;
                        self.notif_until = None;
                    }
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::TriggerScreenshot => {
                    self.expanded = false;
                    self.settings_open = false;
                    self.focused_field = None;
                    effects.push(UiEffect::SetFocusable(false));
                    effects.push(UiEffect::TriggerScreenshot);
                }
                WidgetAction::OpenBluetooth => {
                    effects.push(UiEffect::OpenBluetooth);
                }
                WidgetAction::SubmitQuickCapture => {
                    if self.focused_field != Some(FieldId::QuickCapture) {
                        self.focused_field = Some(FieldId::QuickCapture);
                    }
                    self.commit_focused_field(&mut effects);
                    effects.push(UiEffect::SetFocusable(false));
                }
                WidgetAction::OpenNotesFile => {
                    effects.push(UiEffect::OpenNotesFile);
                }
                WidgetAction::ToggleClipPreview => {
                    self.config.show_clipboard_preview = !self.config.show_clipboard_preview;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleOnlineClipTranslation => {
                    self.config.online_clip_translation = !self.config.online_clip_translation;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::ToggleLiveActivities => {
                    self.config.show_live_activities = !self.config.show_live_activities;
                    effects.push(UiEffect::SaveConfig);
                }
                WidgetAction::CopyHudText(text) => {
                    self.system_hud = None;
                    effects.push(UiEffect::CopyClipText(text));
                    self.on_system_hud(SystemHudKind::ClipCopied);
                }
                WidgetAction::FocusField(field) => {
                    self.focused_field = Some(field);
                    self.edit_buffer = self.read_field_text(field);
                    self.edit_select_all = false;
                    effects.push(UiEffect::SetFocusable(true));
                }
                WidgetAction::DragSlider { id, min, max } => {
                    self.active_slider = Some((id, rect, min, max));
                    self.apply_slider_pos(id, rect, min, max, x, &mut effects, false);
                }
            }
            self.dirty = true;
            return (effects, false);
        }

        // Clicking empty surface inside capsule arms free drag-anywhere
        // (short click without drag expands collapsed pill via on_pill_click on mouse-up!)
        let in_capsule = self.capsule_rect.contains(x, y);
        let drag_ok = in_capsule
            && (!self.expanded
                || self.show_now_playing()
                || (self.show_studio() && y <= self.capsule_rect.y + 48.0));
        (effects, drag_ok)
    }

    pub fn on_mouse_up(&mut self, x: f32, y: f32) -> Vec<UiEffect> {
        if let Some((rect, action)) = self.pressed_quick_action.take() {
            if self.expanded && self.expanded_panel == ExpandedPanel::Quick && rect.contains(x, y) {
                let mut effects = Vec::new();
                let effect = match action {
                    WidgetAction::DocumentIndexGuide => {
                        self.show_index_guide = !self.show_index_guide;
                        if self.show_index_guide {
                            self.index_refresh_at = Some(Instant::now() + std::time::Duration::from_secs(8));
                            self.index_status = None;
                            effects.push(UiEffect::RefreshIndex);
                        }
                        self.dirty = true;
                        return effects;
                    }
                    WidgetAction::DocumentHelp(false) => UiEffect::DocumentHelp(false),
                    WidgetAction::DocumentSetup => UiEffect::DocumentSetup,
                    WidgetAction::DocumentLauncher => UiEffect::DocumentLauncher,
                    _ => return effects,
                };
                if matches!(effect, UiEffect::DocumentLauncher)
                    && self.focused_field == Some(FieldId::QuickCapture)
                {
                    self.commit_focused_field(&mut effects);
                }
                effects.push(effect);
                return effects;
            }
            return vec![];
        }
        if let Some(p) = self.documents.as_mut() {
            let target = self.widgets.iter().rev().find(|w| w.rect.contains(x, y)).map(|w| &w.action);
            if let Some(path) = p.pressed_pin.take() {
                if let Some(WidgetAction::DocumentPin(i)) = target {
                    if p.results_current(&self.edit_buffer, &self.config.document_filter)
                        && p.hits.get(*i).is_some_and(|hit| hit.path == path)
                    {
                        return vec![UiEffect::ToggleDocumentPin(path)];
                    }
                }
                return vec![];
            }
            if let Some((path, _, _)) = p.pressed.take() {
                if matches!(target, Some(WidgetAction::OpenDocument(i)) if *i == p.selected)
                    && p.results_current(&self.edit_buffer, &self.config.document_filter)
                    && p.hits.get(p.selected).is_some_and(|h| h.path == path)
                {
                    return vec![UiEffect::OpenDocument(path)];
                }
            }
            return vec![];
        }
        let mut effects = Vec::new();
        if let Some((sid, rect, min, max)) = self.active_slider.take() {
            self.apply_slider_pos(sid, rect, min, max, x, &mut effects, true);
            if matches!(
                sid,
                SliderId::AnimSpeed
                    | SliderId::LyricsTransSpeed
                    | SliderId::LyricsOffset
                    | SliderId::LyricsBtOffset
                    | SliderId::FontScale
                    | SliderId::FontWeight
                    | SliderId::GlassOpacity
                    | SliderId::Specular
                    | SliderId::Shadow
                    | SliderId::HoverDelay
                    | SliderId::AutoCollapse
                    | SliderId::NotifDuration
                    | SliderId::IslandScale
            ) {
                effects.push(UiEffect::SaveConfig);
            }
            if !self.hovered && !self.settings_open && self.config.instant_collapse {
                self.expanded = false;
                self.audio_picker_open = false;
                self.idle_trim_at = Some(Instant::now() + std::time::Duration::from_millis(1200));
            }
            self.dirty = true;
        }
        effects
    }

    pub fn on_wheel(&mut self, delta: i32) -> Vec<UiEffect> {
        if self.documents.is_some() {
            self.move_document(if delta < 0 { 1 } else { -1 });
            return vec![];
        }
        let mut effects = Vec::new();
        if self.show_studio() {
            self.scroll_y = (self.scroll_y - (delta as f32) * 0.35).clamp(0.0, self.max_scroll);
            self.dirty = true;
        } else if self.show_now_playing() && self.audio_picker_open && self.picker_max_scroll > 0.0
        {
            self.picker_scroll_y =
                (self.picker_scroll_y - (delta as f32) * 0.35).clamp(0.0, self.picker_max_scroll);
            self.dirty = true;
        } else if self.show_now_playing() && !self.audio_picker_open {
            if self.expanded_panel == ExpandedPanel::Clipboard
                && self.clip_max_scroll > 0.5
                && self.clip_list_rect.contains(self.mouse_x, self.mouse_y)
            {
                self.clip_scroll_y =
                    (self.clip_scroll_y - (delta as f32) * 0.35).clamp(0.0, self.clip_max_scroll);
                self.dirty = true;
                return effects;
            }
            let over_volume = self.expanded_panel == ExpandedPanel::Media
                && self.widgets.iter().any(|w| {
                    matches!(
                        w.action,
                        WidgetAction::ToggleMute
                            | WidgetAction::DragSlider {
                                id: SliderId::Volume,
                                ..
                            }
                    ) && w.rect.contains(self.mouse_x, self.mouse_y)
                });
            if over_volume {
                let step = if delta > 0 { 4 } else { -4 };
                effects.push(UiEffect::AdjustVolume(step));
            } else if delta != 0 {
                // Scroll wheel cycles expanded Island pages cleanly: Media -> Clipboard -> Quick -> Focus -> Shelf -> Perf
                self.expanded_panel = match (self.expanded_panel, delta < 0) {
                    (ExpandedPanel::Media, true) => ExpandedPanel::Clipboard,
                    (ExpandedPanel::Clipboard, true) => ExpandedPanel::Quick,
                    (ExpandedPanel::Quick, true) => ExpandedPanel::Focus,
                    (ExpandedPanel::Focus, true) => ExpandedPanel::Shelf,
                    (ExpandedPanel::Shelf, true) => ExpandedPanel::Perf,
                    (ExpandedPanel::Perf, true) => ExpandedPanel::Media,
                    (ExpandedPanel::Media, false) => ExpandedPanel::Perf,
                    (ExpandedPanel::Perf, false) => ExpandedPanel::Shelf,
                    (ExpandedPanel::Shelf, false) => ExpandedPanel::Focus,
                    (ExpandedPanel::Focus, false) => ExpandedPanel::Quick,
                    (ExpandedPanel::Quick, false) => ExpandedPanel::Clipboard,
                    (ExpandedPanel::Clipboard, false) => ExpandedPanel::Media,
                };
                self.dirty = true;
            }
        } else {
            let step = if delta > 0 { 4 } else { -4 };
            effects.push(UiEffect::AdjustVolume(step));
        }
        effects
    }

    pub fn on_char(&mut self, ch: char) -> Vec<UiEffect> {
        let mut effects = Vec::new();
        let Some(field) = self.focused_field else {
            return effects;
        };
        if field == FieldId::DocumentQuery {
            let p = self.documents.as_mut().unwrap();
            p.hover = None;
            match ch {
                '\x1b' if p.preview.is_some() && p.results_current(&self.edit_buffer, &self.config.document_filter) => {
                    p.preview = None;
                    self.dirty = true;
                    return effects;
                }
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
                    return effects;
                }
                ' ' if p.browsing && p.results_current(&self.edit_buffer, &self.config.document_filter) => {
                    p.preview = if p.preview.is_some() {
                        None
                    } else {
                        Some(String::new())
                    };
                    self.dirty = true;
                    return effects;
                }
                _ => {
                    p.browsing = false;
                    p.preview = None;
                }
            }
        }
        if ch == '\r' || ch == '\n' {
            self.edit_select_all = false;
            self.commit_focused_field(&mut effects);
            effects.push(UiEffect::SetFocusable(false));
            self.dirty = true;
            return effects;
        }
        if ch == '\x1b' {
            self.edit_select_all = false;
            self.focused_field = None;
            effects.push(UiEffect::SetFocusable(false));
            self.dirty = true;
            return effects;
        }
        if ch == '\x01' {
            // Ctrl+A selects the whole active input buffer
            self.edit_select_all = !self.edit_buffer.is_empty();
            self.dirty = true;
            return effects;
        }
        if ch == '\x16' {
            // Ctrl+V pastes clipboard text into the active input field
            effects.push(UiEffect::PasteIntoFocusedField);
            return effects;
        }
        if ch == '\x08' {
            if self.edit_select_all {
                self.edit_buffer.clear();
                self.edit_select_all = false;
            } else {
                self.edit_buffer.pop();
            }
            self.dirty = true;
            return effects;
        }
        if ch == '\x7f' {
            // Ctrl+Backspace deletes the last word (or clears all when selected)
            if self.edit_select_all {
                self.edit_buffer.clear();
                self.edit_select_all = false;
            } else {
                while self.edit_buffer.ends_with(char::is_whitespace) {
                    self.edit_buffer.pop();
                }
                while self
                    .edit_buffer
                    .chars()
                    .last()
                    .is_some_and(|c| !c.is_whitespace())
                {
                    self.edit_buffer.pop();
                }
            }
            self.dirty = true;
            return effects;
        }
        if ch.is_control() {
            return effects;
        }
        let cur_chars = if self.edit_select_all {
            0
        } else {
            self.edit_buffer.chars().count()
        };
        let cur_bytes = if self.edit_select_all {
            0
        } else {
            self.edit_buffer.len()
        };
        let allowed = match field {
            FieldId::DocumentQuery | FieldId::QuickCapture => !ch.is_control() && cur_chars < 160,
            FieldId::AnimSpeed | FieldId::LyricsTransSpeed => {
                (ch.is_ascii_digit() || ch == '.') && cur_bytes < 6
            }
            FieldId::LyricsOffset | FieldId::LyricsBtOffset => {
                (ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+') && cur_bytes < 6
            }
            _ => ch.is_ascii_digit() && cur_bytes < 5,
        };
        if allowed {
            if self.edit_select_all {
                self.edit_buffer.clear();
                self.edit_select_all = false;
            }
            self.edit_buffer.push(ch);
            self.dirty = true;
        }
        effects
    }

    pub fn paste_into_focused_field(&mut self, text: &str) {
        let Some(field) = self.focused_field else {
            return;
        };
        if self.edit_select_all {
            self.edit_buffer.clear();
            self.edit_select_all = false;
        }
        let cleaned = text.replace(['\r', '\n'], " ");
        for ch in cleaned.chars() {
            let allowed = match field {
                FieldId::DocumentQuery | FieldId::QuickCapture => {
                    !ch.is_control() && self.edit_buffer.chars().count() < 160
                }
                FieldId::AnimSpeed | FieldId::LyricsTransSpeed => {
                    (ch.is_ascii_digit() || ch == '.') && self.edit_buffer.len() < 6
                }
                FieldId::LyricsOffset | FieldId::LyricsBtOffset => {
                    (ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '+')
                        && self.edit_buffer.len() < 6
                }
                _ => ch.is_ascii_digit() && self.edit_buffer.len() < 5,
            };
            if !allowed {
                if matches!(field, FieldId::DocumentQuery | FieldId::QuickCapture)
                    && self.edit_buffer.chars().count() >= 160
                {
                    break;
                }
                continue;
            }
            self.edit_buffer.push(ch);
        }
        self.dirty = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_slider_pos(
        &mut self,
        id: SliderId,
        rect: RectF,
        min: f32,
        max: f32,
        mouse_x: f32,
        effects: &mut Vec<UiEffect>,
        is_release: bool,
    ) {
        let ratio = ((mouse_x - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
        let val = min + ratio * (max - min);
        match id {
            SliderId::Seek => {
                let eff_dur = if self.media.duration_secs > 0.0 {
                    self.media.duration_secs
                } else if self.has_expanded_lyrics() {
                    self.lyrics.duration_secs.unwrap_or(0.0)
                } else {
                    0.0
                };
                if eff_dur > 0.0 {
                    let target = (ratio as f64 * eff_dur).round();
                    self.display_pos_secs = target;
                    self.smtc_anchor = None;
                    self.last_pos_tick = Instant::now();
                    if is_release {
                        self.seek_hold_until =
                            Some(Instant::now() + std::time::Duration::from_millis(1200));
                        effects.push(UiEffect::MediaCmd(MediaCommand::Seek(target)));
                    }
                }
            }
            SliderId::Volume => {
                let lvl = val.round().clamp(0.0, 100.0) as u32;
                let next_muted = lvl == 0;
                if self.volume.level != lvl || self.volume.muted != next_muted {
                    self.volume = VolumeState {
                        level: lvl,
                        muted: next_muted,
                    };
                    effects.push(UiEffect::SetVolume(lvl));
                }
                if !self.expanded {
                    self.volume_hud_until =
                        Some(Instant::now() + std::time::Duration::from_millis(1600));
                }
            }
            SliderId::AnimSpeed => {
                self.config.animation_speed = ((val * 20.0).round() / 20.0).clamp(0.3, 2.0);
            }
            SliderId::LyricsTransSpeed => {
                self.config.lyrics_transition_speed = ((val * 20.0).round() / 20.0).clamp(0.3, 2.5);
            }
            SliderId::LyricsOffset => {
                self.config.lyrics_offset_secs = ((val * 10.0).round() / 10.0).clamp(-5.0, 5.0);
                self.sync_active_lyric(Instant::now(), 0.0);
            }
            SliderId::LyricsBtOffset => {
                self.config.lyrics_bt_offset_secs =
                    ((val * 10.0).round() / 10.0).clamp(-5.0, 5.0);
                self.sync_active_lyric(Instant::now(), 0.0);
            }
            SliderId::FontScale => {
                self.config.font_scale = (val.round() / 100.0).clamp(0.85, 1.35);
            }
            SliderId::FontWeight => {
                self.config.font_weight = (((val / 50.0).round() * 50.0).clamp(400.0, 700.0)) as u16;
            }
            SliderId::GlassOpacity => {
                self.config.glass_opacity = (val.round() / 100.0).clamp(0.20, 0.88);
            }
            SliderId::Specular => {
                self.config.specular_intensity = (val.round() / 100.0).clamp(0.0, 1.0);
            }
            SliderId::Shadow => {
                self.config.shadow_intensity = (val.round() / 100.0).clamp(0.0, 1.0);
            }
            SliderId::HoverDelay => {
                self.config.hover_open_delay_ms =
                    (((val / 10.0).round() * 10.0).clamp(0.0, 800.0)) as u32;
            }
            SliderId::AutoCollapse => {
                self.config.auto_collapse_ms =
                    (((val / 50.0).round() * 50.0).clamp(0.0, 6000.0)) as u32;
            }
            SliderId::NotifDuration => {
                let secs = val.round().clamp(2.0, 15.0) as u32;
                self.config.notif_duration_ms = secs * 1000;
            }
            SliderId::IslandScale => {
                self.config.scale = (val.round() / 100.0).clamp(0.85, 1.25);
            }
        }
    }

    fn read_field_text(&self, field: FieldId) -> String {
        match field {
            FieldId::DocumentQuery | FieldId::QuickCapture => self.edit_buffer.clone(),
            FieldId::AnimSpeed => format!("{:.2}", self.config.animation_speed),
            FieldId::LyricsTransSpeed => format!("{:.2}", self.config.lyrics_transition_speed),
            FieldId::LyricsOffset => format!("{:.1}", self.config.lyrics_offset_secs),
            FieldId::LyricsBtOffset => format!("{:.1}", self.config.lyrics_bt_offset_secs),
            FieldId::FontScale => format!("{}", (self.config.font_scale * 100.0).round() as u32),
            FieldId::FontWeight => self.config.font_weight.to_string(),
            FieldId::GlassOpacity => {
                format!("{}", (self.config.glass_opacity * 100.0).round() as u32)
            }
            FieldId::Specular => {
                format!("{}", (self.config.specular_intensity * 100.0).round() as u32)
            }
            FieldId::Shadow => {
                format!("{}", (self.config.shadow_intensity * 100.0).round() as u32)
            }
            FieldId::HoverDelay => self.config.hover_open_delay_ms.to_string(),
            FieldId::AutoCollapse => self.config.auto_collapse_ms.to_string(),
            FieldId::NotifDuration => ((self.config.notif_duration_ms + 500) / 1000)
                .clamp(2, 15)
                .to_string(),
            FieldId::IslandScale => format!("{}", (self.config.scale * 100.0).round() as u32),
        }
    }

    fn commit_focused_field(&mut self, effects: &mut Vec<UiEffect>) {
        self.edit_select_all = false;
        let Some(field) = self.focused_field.take() else {
            return;
        };
        let raw = self.edit_buffer.trim().to_string();
        let mut changed = true;

        match field {
            FieldId::DocumentQuery => return,
            FieldId::QuickCapture => {
                changed = false;
                if !raw.is_empty() {
                    if let Some((secs, label)) = parse_quick_timer(&raw) {
                        self.quick_timer_total = secs;
                        self.quick_timer_rem = secs;
                        self.quick_timer_running = true;
                        self.quick_timer_label = label.clone();
                        self.quick_timer_last_tick = Instant::now();
                        self.edit_buffer.clear();
                        let hud_label = if label.is_empty() {
                            format!("{:02}:{:02}", secs / 60, secs % 60)
                        } else {
                            format!("{label} ({:02}:{:02})", secs / 60, secs % 60)
                        };
                        self.expanded = false;
                        self.on_system_hud(SystemHudKind::QuickTimerStarted(hud_label));
                    } else {
                        self.edit_buffer.clear();
                        effects.push(UiEffect::SaveQuickNote(raw));
                        self.expanded = false;
                        self.on_system_hud(SystemHudKind::QuickNoteSaved);
                    }
                }
            }
            FieldId::AnimSpeed => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.animation_speed = v.clamp(0.3, 2.0);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsTransSpeed => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_transition_speed = v.clamp(0.3, 2.5);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsOffset => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_offset_secs =
                        ((v * 10.0).round() / 10.0).clamp(-60.0, 60.0);
                    self.sync_active_lyric(Instant::now(), 0.0);
                } else {
                    changed = false;
                }
            }
            FieldId::LyricsBtOffset => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.lyrics_bt_offset_secs =
                        ((v * 10.0).round() / 10.0).clamp(-60.0, 60.0);
                    self.sync_active_lyric(Instant::now(), 0.0);
                } else {
                    changed = false;
                }
            }
            FieldId::FontScale => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.font_scale = (v / 100.0).clamp(0.85, 1.35);
                } else {
                    changed = false;
                }
            }
            FieldId::FontWeight => {
                if let Ok(v) = raw.parse::<u16>() {
                    self.config.font_weight = v.clamp(400, 700);
                } else {
                    changed = false;
                }
            }
            FieldId::GlassOpacity => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.glass_opacity = (v / 100.0).clamp(0.20, 0.88);
                } else {
                    changed = false;
                }
            }
            FieldId::Specular => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.specular_intensity = (v / 100.0).clamp(0.0, 1.0);
                } else {
                    changed = false;
                }
            }
            FieldId::Shadow => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.shadow_intensity = (v / 100.0).clamp(0.0, 1.0);
                } else {
                    changed = false;
                }
            }
            FieldId::HoverDelay => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.hover_open_delay_ms = v.clamp(0, 1000);
                } else {
                    changed = false;
                }
            }
            FieldId::AutoCollapse => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.auto_collapse_ms = v.clamp(0, 12000);
                } else {
                    changed = false;
                }
            }
            FieldId::NotifDuration => {
                if let Ok(v) = raw.parse::<u32>() {
                    self.config.notif_duration_ms = v.clamp(2, 15) * 1000;
                } else {
                    changed = false;
                }
            }
            FieldId::IslandScale => {
                if let Ok(v) = raw.parse::<f32>() {
                    self.config.scale = (v / 100.0).clamp(0.85, 1.25);
                } else {
                    changed = false;
                }
            }
        }
        if changed {
            effects.push(UiEffect::SaveConfig);
        }
    }

    /// Renders a complete GPU Direct2D frame!
    pub fn render(&mut self, r: &mut NativeRenderer) {
        self.widgets.clear();
        self.lyrics_stage_rect = None;

        // Decode updated album art lazily on GPU only when thumbnail_id changes,
        // filtering out temporary transparent-corner browser icons (Chrome/Edge logo flash!)
        // and holding the previous artwork cleanly until real artwork arrives!
        if self.media.thumbnail_id != self.art_id {
            self.art_id = self.media.thumbnail_id;
            if let Some(bytes) = self.media.thumbnail_bytes.take() {
                if let Some(decoded) = r.decode_art(&bytes) {
                    let is_browser = matches!(
                        self.media.app_name.as_str(),
                        "Chrome"
                            | "Edge"
                            | "Cốc Cốc"
                            | "Brave"
                            | "Opera"
                            | "Vivaldi"
                            | "Firefox"
                            | "Zen"
                    );
                    if !(is_browser && decoded.is_placeholder_icon) {
                        self.art = Some(decoded);
                    }
                }
            } else if self.media.thumbnail_id == 0 {
                self.art = None;
            }
        } else if self.media.thumbnail_bytes.is_some() {
            self.media.thumbnail_bytes = None;
        }

        // Measure dynamic idle pill width only when collapsed/idle inputs change (zero per-frame DirectWrite allocs!)
        if !self.show_studio() {
            let minute = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                / 60;
            let sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.media.has_session.hash(&mut h);
                self.config.show_media_in_idle.hash(&mut h);
                self.config.show_clock.hash(&mut h);
                self.config.clock_24h.hash(&mut h);
                self.config.show_sys_stats.hash(&mut h);
                self.config.show_fps_overlay.hash(&mut h);
                self.config.show_battery.hash(&mut h);
                self.stats.has_battery.hash(&mut h);
                self.stats.is_charging.hash(&mut h);
                self.config.show_privacy_dots.hash(&mut h);
                self.stats.camera_active.hash(&mut h);
                self.stats.mic_active.hash(&mut h);
                self.mic_muted.hash(&mut h);
                self.stats.battery_percent.hash(&mut h);
                self.stats.cpu_percent.hash(&mut h);
                self.stats.ram_percent.hash(&mut h);
                self.live_fps.hash(&mut h);
                self.focus_running.hash(&mut h);
                (if self.focus_running { self.focus_rem_secs } else { 0 }).hash(&mut h);
                self.config.show_live_activities.hash(&mut h);
                self.quick_timer_running.hash(&mut h);
                (if self.quick_timer_running { self.quick_timer_rem } else { 0 }).hash(&mut h);
                self.live_download.as_ref().map(|d| (&d.title, &d.subtitle)).hash(&mut h);
                (self.config.scale * 100.0).round().to_bits().hash(&mut h);
                (self.config.font_scale * 100.0).round().to_bits().hash(&mut h);
                self.config.font_family.hash(&mut h);
                minute.hash(&mut h);
                h.finish()
            };
            if sig != self.idle_width_sig {
                self.idle_width_sig = sig;
                self.update_idle_width(r);
            }

            // Compute Lyric Pill width: dynamic per-sentence spring OR fixed per-song longest line!
            if self.is_lyric_pill_active() {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.config.lyrics_show_icon.hash(&mut h);
                self.config.lyrics_idle_lines.hash(&mut h);
                self.config.lyrics_dynamic_width.hash(&mut h);
                self.config.lyrics_align.hash(&mut h);
                (self.lyrics.status as u8).hash(&mut h);
                self.lyrics.lines.len().hash(&mut h);
                self.lyrics.track_key.hash(&mut h);
                self.media.title.hash(&mut h);
                self.media.artist.hash(&mut h);
                // Always re-evaluate width & wrap state when active sentence changes!
                self.lyric_line_idx.hash(&mut h);
                self.lyric_is_real.hash(&mut h);
                self.lyric_cur_text.hash(&mut h);
                (self.config.scale * 100.0).round().to_bits().hash(&mut h);
                (self.config.font_scale * 100.0)
                    .round()
                    .to_bits()
                    .hash(&mut h);
                self.config.font_family.hash(&mut h);
                self.config.dock_position.hash(&mut h);
                let lyr_sig = h.finish();
                if lyr_sig != self.lyric_pill_w_sig {
                    self.lyric_pill_w_sig = lyr_sig;
                    self.update_lyric_pill_width(r);
                }
            }
        }

        let accent = Rgba::from_hex(&self.config.accent_color, 1.0);
        let crisp = self.config.font_sharpness == "crisp";
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35);
        let base_w = self.config.font_weight.clamp(400, 700);

        r.github_dimmed = self.config.glass_preset == "github-dark-dimmed";
        r.begin_frame(&self.config.font_sharpness);

        let cx = self.capsule_rect.x;
        let cy = self.capsule_rect.y;
        let cw = self.capsule_rect.w;
        let ch = self.capsule_rect.h;
        let cr = self.cur_r;

        let (ambient_art, ambient_opacity) =
            if self.config.ambient_glow && self.media.has_session && !self.show_studio() {
                let op = if self.show_now_playing() { 0.58 } else { 0.34 };
                (self.art.as_ref(), op)
            } else {
                (None, 0.0)
            };

        let notch = self.is_notch_mode();
        let tucked_lip = self.config.auto_hide_edge && !self.expand_up && ch < 16.0;
        let pass_mul = if self.ctrl_passthrough {
            0.42
        } else if tucked_lip {
            0.55
        } else {
            1.0
        };
        let (cap_y, cap_h) = if notch && !tucked_lip {
            (cy - cr, ch + cr)
        } else {
            (cy, ch)
        };

        // Sync real-time DWM GPU Gaussian-blurred backdrop strictly to our morphing capsule!
        r.sync_backdrop(
            cx,
            cap_y,
            cw,
            cap_h,
            cr,
            &self.config.glass_preset,
            if tucked_lip { 0.0 } else { pass_mul },
        );

        if notch && !tucked_lip {
            r.push_rect_clip(0.0, 0.0, CANVAS_W, CANVAS_H);
        }
        if tucked_lip {
            // Ultra-minimal translucent top-edge lip (unobtrusive over browser tabs, reveals on hover)
            r.fill_rounded_rect(
                cx,
                cy,
                cw,
                ch,
                cr,
                Rgba::new(0.88, 0.92, 0.98, 0.34),
            );
            r.draw_rounded_rect(
                cx,
                cy,
                cw,
                ch,
                cr,
                0.75,
                Rgba::new(1.0, 1.0, 1.0, 0.42),
            );
        } else {
            r.draw_liquid_capsule(
                cx,
                cap_y,
                cw,
                cap_h,
                cr,
                &self.config.glass_preset,
                self.config.glass_opacity * pass_mul,
                self.config.specular_intensity * pass_mul,
                self.config.shadow_intensity * pass_mul,
                self.show_studio(),
                ambient_art,
                ambient_opacity * pass_mul,
            );
        }
        if notch && !tucked_lip {
            r.pop_rect_clip();
        }

        // Clip interior cleanly inside capsule bounds
        r.push_rect_clip(cx + 2.0, cy + 2.0, (cw - 4.0).max(1.0), (ch - 4.0).max(1.0));

        let scale_now = self.config.scale.clamp(0.85, 1.25);
        if tucked_lip || ch < 20.0 {
            // Slim edge lip: skip interior text/icons cleanly
        } else if self.show_studio() && ch > 230.0 {
            self.render_studio(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        } else if self.show_now_playing() && ch > (90.0 * scale_now) {
            self.render_now_playing(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        } else if self.show_vol_hud() && cw > 210.0 {
            self.render_volume_hud(r, cx, cy, cw, ch, accent, &family, fscale, crisp);
        } else if self.show_system_hud() && cw > 180.0 {
            self.render_system_hud(r, cx, cy, cw, ch, accent, &family, fscale, crisp);
        } else if self.show_notif_banner() && ch > 54.0 {
            self.render_notif_banner(r, cx, cy, cw, ch, &family, fscale, base_w, crisp);
        } else {
            self.render_idle_pill(r, cx, cy, cw, ch, accent, &family, fscale, base_w, crisp);
        }

        r.pop_rect_clip();
        r.end_frame_dirty(!self.config.uncap_fps, cx, cy, cw, ch);
        self.dirty = false;
    }

    /// Resolves `(prev2, prev, cur, next)` non-empty lyric texts around active playback time (0 allocs!).
    fn resolve_lyric_window(&self) -> (&str, &str, &str, &str) {
        let lines = &self.lyrics.lines;
        let find_prev_ne = |from: usize, skip: usize| -> &str {
            let mut rem = skip;
            for i in (0..from).rev() {
                let txt = lines[i].text.trim();
                if !txt.is_empty() {
                    if rem == 0 {
                        return txt;
                    }
                    rem -= 1;
                }
            }
            ""
        };
        let find_next_ne = |from_inclusive: usize, skip: usize| -> &str {
            let mut rem = skip;
            for l in lines.iter().skip(from_inclusive) {
                let txt = l.text.trim();
                if !txt.is_empty() {
                    if rem == 0 {
                        return txt;
                    }
                    rem -= 1;
                }
            }
            ""
        };

        if let Some(idx) = self.lyric_line_idx {
            let cur = lines.get(idx).map(|l| l.text.trim()).unwrap_or("");
            (
                find_prev_ne(idx, 1),
                find_prev_ne(idx, 0),
                cur,
                find_next_ne(idx + 1, 0),
            )
        } else {
            let total_delay =
                crate::lyrics::BASE_LYRIC_DELAY_SECS + self.effective_lyrics_offset();
            let next_start = lines
                .partition_point(|l| l.time_secs <= (self.display_pos_secs - total_delay).max(0.0));
            let intro_label = if !self.lyric_cur_text.is_empty() {
                self.lyric_cur_text.as_str()
            } else {
                self.media.title.trim()
            };
            (
                find_prev_ne(next_start, 1),
                find_prev_ne(next_start, 0),
                intro_label,
                find_next_ne(next_start, 0),
            )
        }
    }

    fn update_lyric_pill_width(&mut self, r: &mut NativeRenderer) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let family = self.config.font_family.clone();
        let eff_fscale = self.config.font_scale.clamp(0.85, 1.35) * s;
        let active_sz = 12.8 * eff_fscale;
        let sub_sz = 11.0 * eff_fscale;

        let extra = if self.config.lyrics_show_icon {
            66.0 * s
        } else {
            40.0 * s
        };
        let min_w = if self.config.lyrics_show_icon {
            170.0 * s
        } else {
            145.0 * s
        };
        let max_w = (if self.config.lyrics_show_icon {
            480.0 * s
        } else {
            460.0 * s
        })
        .min(CANVAS_W - 24.0);
        let max_text_w = (max_w - extra).max(150.0);
        let has_ready = self.has_expanded_lyrics();
        let cfg_lines = self.config.lyrics_idle_lines.clamp(1, 3);
        let vis_lines = if has_ready && self.lyric_is_real {
            cfg_lines
        } else {
            1
        };
        // Sleek horizontal column (`280 * eff_fscale` in 1-line mode, `258 * eff_fscale` in 2/3-line mode)
        // so medium 45-85 char lyrics ALWAYS stay on 2 balanced lines instead of splitting into 3!
        let base_col_w = (if cfg_lines == 1 {
            280.0 * eff_fscale
        } else {
            258.0 * eff_fscale
        })
        .min(max_text_w);

        // In Fixed Width mode, compute BOTH column width (preserving 2-line wraps & full font size!)
        // AND fixed box height ONCE per song so the card stays rock-solid!
        let col_w = if !self.config.lyrics_dynamic_width && has_ready {
            let song_sig = format!(
                "{}|{}|{}|{:.2}|{:.2}|{}",
                self.lyrics.track_key,
                family,
                cfg_lines,
                eff_fscale,
                base_col_w,
                self.is_taskbar_docked() as u8
            );
            if self.lyric_fixed_song_key != song_sig || self.lyric_fixed_col_w < 10.0 {
                let non_empty: Vec<&str> = self
                    .lyrics
                    .lines
                    .iter()
                    .map(|l| l.text.trim())
                    .filter(|t| !t.is_empty())
                    .collect();
                let active_wt = if cfg_lines == 1 { 600 } else { 700 };
                let active_sp = measure_space_width(r, &family, active_sz, active_wt);
                let mut widths: Vec<f32> = Vec::with_capacity(non_empty.len());
                let mut pass1_counts: Vec<u8> = Vec::with_capacity(non_empty.len());
                let mut min_preserve_wrap_w = 0.0f32;
                for &txt in &non_empty {
                    let blk = score_wrap_lyric_dp_with_space(
                        r, txt, base_col_w, max_text_w, &family, active_sz, active_wt, active_sp,
                    );
                    let lc = blk.lines.len().clamp(1, 4) as u8;
                    pass1_counts.push(lc);
                    let w = blk.widths.iter().copied().fold(0.0f32, f32::max);
                    if w > 1.0 {
                        widths.push(w);
                        // Preserve enough column width so sentences that fit on 2 balanced lines
                        // NEVER get squeezed into 3 short lines inside Fixed mode!
                        if blk.lines.len() >= 2 && w > min_preserve_wrap_w {
                            min_preserve_wrap_w = w;
                        }
                    }
                }
                let compact_w = if widths.is_empty() {
                    base_col_w
                } else {
                    widths.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    let p90_idx = ((widths.len() - 1) * 9) / 10;
                    widths[p90_idx]
                        .max(min_preserve_wrap_w + 2.0)
                        .clamp(185.0 * eff_fscale, base_col_w)
                };

                // Precompute exact fixed height across every real 1/2/3-sentence window of the song
                let active_lh = (12.8 * eff_fscale * 1.15).max(14.0 * s);
                let sub_lh = (11.0 * eff_fscale * 1.15).max(12.5 * s);
                let sentence_gap = 7.5 * s;
                let fit_lim = compact_w.max(150.0 * s);
                let reuse_pass1 = (compact_w - base_col_w).abs() < 1.0;
                let act_counts: Vec<u8> = if reuse_pass1 {
                    pass1_counts
                } else {
                    let mut v = Vec::with_capacity(non_empty.len());
                    for &txt in &non_empty {
                        let ba = score_wrap_lyric_dp_with_space(
                            r, txt, compact_w, fit_lim, &family, active_sz, active_wt, active_sp,
                        );
                        v.push(ba.lines.len().clamp(1, 4) as u8);
                    }
                    v
                };
                let mut sub_counts: Vec<u8> = if cfg_lines >= 2 {
                    Vec::with_capacity(non_empty.len())
                } else {
                    Vec::new()
                };
                if cfg_lines >= 2 {
                    let sub_sp = measure_space_width(r, &family, sub_sz, 500);
                    for (i, &txt) in non_empty.iter().enumerate() {
                        if act_counts[i] == 1 {
                            sub_counts.push(1);
                        } else {
                            let bs = score_wrap_lyric_dp_with_space(
                                r, txt, compact_w, fit_lim, &family, sub_sz, 500, sub_sp,
                            );
                            sub_counts.push(bs.lines.len().clamp(1, 4) as u8);
                        }
                    }
                }
                let mut win_heights: Vec<f32> = Vec::with_capacity(non_empty.len());
                for i in 0..non_empty.len() {
                    let ah = (active_lh * act_counts[i] as f32).max(16.5 * s);
                    let wh = match cfg_lines {
                        3 => {
                            let ph = if i > 0 {
                                (sub_lh * sub_counts[i - 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            let nh = if i + 1 < non_empty.len() {
                                (sub_lh * sub_counts[i + 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            ph + sentence_gap + ah + sentence_gap + nh + 24.0 * s
                        }
                        2 => {
                            let nh = if i + 1 < non_empty.len() {
                                (sub_lh * sub_counts[i + 1] as f32).max(14.0 * s)
                            } else {
                                14.0 * s
                            };
                            ah + sentence_gap + nh + 24.0 * s
                        }
                        _ => {
                            let min_h = self.compact_pill_h(s);
                            let pad_v = if self.is_taskbar_docked() {
                                16.0 * s
                            } else {
                                18.0 * s
                            };
                            (ah + pad_v).max(min_h)
                        }
                    };
                    win_heights.push(wh);
                }
                let min_fixed_h = if cfg_lines == 1 {
                    self.compact_pill_h(s)
                } else {
                    40.0 * s
                };
                let fixed_h = if win_heights.is_empty() {
                    min_fixed_h
                } else {
                    win_heights
                        .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    // For 1-line mode use P95 + generous 86 DIP cap so 3-4 line rap bars NEVER crowd the border!
                    // For 2/3-line mode keep P80 so normal windows stay snug without tall voids.
                    let idx = if cfg_lines == 1 {
                        ((win_heights.len() - 1) * 19) / 20
                    } else {
                        ((win_heights.len() - 1) * 4) / 5
                    };
                    let max_cap = match cfg_lines {
                        3 => 132.0 * eff_fscale,
                        2 => 96.0 * eff_fscale,
                        _ => 86.0 * eff_fscale,
                    };
                    win_heights[idx].clamp(min_fixed_h, max_cap)
                };
                self.lyric_fixed_col_w = compact_w;
                self.lyric_fixed_h = fixed_h.min(CANVAS_H - 20.0).ceil();
                self.lyric_fixed_song_key = song_sig;
            }
            self.lyric_fixed_col_w
        } else {
            base_col_w
        };

        let mut max_line_w = 0.0f32;
        let mut prev_sub: u8 = 1;
        let mut active_sub: u8 = 1;
        let mut next_sub: u8 = 1;
        let active_wt = if vis_lines == 1 { 600 } else { 700 };

        if has_ready && self.lyric_is_real {
            let (prev2_txt, prev_txt, cur_txt, next_txt) = self.resolve_lyric_window();
            let prev2_s = prev2_txt.to_string();
            let prev_s = prev_txt.to_string();
            let cur_s = cur_txt.to_string();
            let next_s = next_txt.to_string();
            let prev_anim_s = self.lyric_prev_text.clone();

            let fit_lim = if self.config.lyrics_dynamic_width {
                max_text_w
            } else {
                col_w.max(140.0 * s)
            };

            let blk_cur =
                score_wrap_lyric_dp(r, &cur_s, col_w, fit_lim, &family, active_sz, active_wt);
            let cur_w = blk_cur.widths.iter().copied().fold(0.0f32, f32::max);
            active_sub = blk_cur.lines.len().clamp(1, 4) as u8;

            let blk_next = if vis_lines >= 2 && !next_s.is_empty() {
                score_wrap_lyric_dp(r, &next_s, col_w, fit_lim, &family, sub_sz, 500)
            } else {
                WrappedBlock::default()
            };
            let next_w = blk_next.widths.iter().copied().fold(0.0f32, f32::max);
            next_sub = blk_next.lines.len().clamp(1, 4) as u8;

            let blk_prev = if vis_lines >= 2 && !prev_s.is_empty() {
                let (psz, pwt) = if vis_lines == 2 {
                    (12.4 * eff_fscale, 700)
                } else {
                    (sub_sz, 500)
                };
                score_wrap_lyric_dp(r, &prev_s, col_w, fit_lim, &family, psz, pwt)
            } else {
                WrappedBlock::default()
            };
            let prev_w = if vis_lines >= 3 {
                blk_prev.widths.iter().copied().fold(0.0f32, f32::max)
            } else {
                0.0
            };
            prev_sub = blk_prev.lines.len().clamp(1, 4) as u8;

            let blk_prev2 = if vis_lines >= 3 && !prev2_s.is_empty() {
                score_wrap_lyric_dp(r, &prev2_s, col_w, fit_lim, &family, sub_sz, 500)
            } else {
                WrappedBlock::default()
            };

            let blk_prev_anim = if vis_lines == 1 && !prev_anim_s.is_empty() {
                score_wrap_lyric_dp(r, &prev_anim_s, col_w, fit_lim, &family, active_sz, 600)
            } else {
                WrappedBlock::default()
            };

            self.lyric_cache_prev2 = blk_prev2;
            self.lyric_cache_prev = blk_prev;
            self.lyric_cache_cur = blk_cur;
            self.lyric_cache_next = blk_next;
            self.lyric_cache_prev_anim = blk_prev_anim;

            // Chromium Step C: shrink-wrap container tightly to `max(line_widths)` (zero empty right/left space!)
            if self.config.lyrics_dynamic_width {
                max_line_w = (cur_w.max(next_w).max(prev_w) + 2.0 * s).min(max_text_w);
            } else {
                max_line_w = (col_w.max(cur_w).max(next_w).max(prev_w) + 2.0 * s).min(max_text_w);
            }
        } else {
            self.lyric_cache_prev2 = WrappedBlock::default();
            self.lyric_cache_prev = WrappedBlock::default();
            self.lyric_cache_cur = WrappedBlock::default();
            self.lyric_cache_next = WrappedBlock::default();
            self.lyric_cache_prev_anim = WrappedBlock::default();
        }
        if max_line_w < 10.0 {
            // Fallback song title: NEVER 2-line wrap, NEVER truncate — expands cleanly or ping-pong scrolls!
            let fb = self.lyric_fallback_text();
            let w = r.measure_text_width(&fb, &family, active_sz, 600).ceil();
            max_line_w = (w + 10.0 * s).min(max_text_w);
            prev_sub = 1;
            active_sub = 1;
            next_sub = 1;
        }

        self.lyric_prev_sublines = prev_sub;
        self.lyric_active_sublines = active_sub;
        self.lyric_next_sublines = next_sub;
        self.lyric_pill_measured_w = (max_line_w + extra).clamp(min_w, max_w).ceil();
        self.lyric_cur_w = 0.0;
        self.lyric_scroll_px = 0.0;
    }

    fn update_idle_width(&mut self, r: &mut NativeRenderer) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let family = self.config.font_family.clone();
        let fscale = self.config.font_scale.clamp(0.85, 1.35) * s;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let has_bat = self.config.show_battery && self.stats.has_battery;
        let has_priv = self.config.show_privacy_dots
            && (self.stats.camera_active || self.stats.mic_active || self.mic_muted);
        let has_focus = self.focus_running;
        let live_str = if self.config.show_live_activities {
            if self.quick_timer_running {
                Some(format!(
                    "\u{23F1} {:02}:{:02}",
                    self.quick_timer_rem / 60,
                    self.quick_timer_rem % 60
                ))
            } else {
                self.live_download
                    .as_ref()
                    .map(|dl| format!("\u{2B07} {}", dl.subtitle))
            }
        } else {
            None
        };
        let live_w = live_str
            .as_ref()
            .map(|t| {
                let w = r.measure_text_width(t, &family, 11.2 * fscale, 700);
                (w + 14.0 * s).clamp(52.0 * s, 116.0 * s).ceil()
            })
            .unwrap_or(0.0);
        let has_right = live_w > 0.0
            || has_focus
            || self.config.show_clock
            || has_bat
            || self.config.show_sys_stats
            || self.config.show_fps_overlay
            || has_priv;

        // Compact minimal media group: album art + equalizer bars (song title hidden!)
        let thumb_sz = 22.0 * s;
        let eq_w = 16.5 * s;
        let media_gap = 8.0 * s;
        let left_w = if has_media {
            thumb_sz + media_gap + eq_w
        } else {
            0.0
        };

        let focus_str = if has_focus {
            Some(format!(
                "{:02}:{:02}",
                self.focus_rem_secs / 60,
                self.focus_rem_secs % 60
            ))
        } else {
            None
        };
        let focus_w = focus_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 12.2 * fscale, 700)
                    .max(r.measure_text_width("88:88", &family, 12.2 * fscale, 700));
                (w + 12.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let clk_str = if self.config.show_clock {
            Some(format_clock_now(self.config.clock_24h))
        } else {
            None
        };
        let clk_w = clk_str
            .as_ref()
            .map(|t| {
                let tmpl = if self.config.clock_24h {
                    "88:88"
                } else {
                    "12:88 PM"
                };
                let w = r
                    .measure_text_width(t, &family, 13.0 * fscale, 600)
                    .max(r.measure_text_width(tmpl, &family, 13.0 * fscale, 600));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let bat_str = if has_bat {
            Some(format!("{}%", self.stats.battery_percent))
        } else {
            None
        };
        let bat_txt_w = bat_str
            .as_ref()
            .map(|t| {
                r.measure_text_width(t, &family, 12.0 * fscale, 600)
                    .max(r.measure_text_width("100%", &family, 12.0 * fscale, 600))
                    .ceil()
            })
            .unwrap_or(0.0);
        let bat_icon_adv = (25.0 * s).round();
        let bat_w = if has_bat { bat_icon_adv + bat_txt_w } else { 0.0 };

        let sys_str = if self.config.show_sys_stats {
            Some(format!("{}% \u{00B7} {}%", self.stats.cpu_percent, self.stats.ram_percent))
        } else {
            None
        };
        let sys_w = sys_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 11.5 * fscale, 600)
                    .max(r.measure_text_width("99% \u{00B7} 99%", &family, 11.5 * fscale, 600));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let fps_str = if self.config.show_fps_overlay {
            Some(format!("{}Hz", self.live_fps))
        } else {
            None
        };
        let fps_w = fps_str
            .as_ref()
            .map(|t| {
                let w = r
                    .measure_text_width(t, &family, 11.5 * fscale, 700)
                    .max(r.measure_text_width("240Hz", &family, 11.5 * fscale, 700));
                (w + 2.0 * s).ceil()
            })
            .unwrap_or(0.0);

        let priv_w = if has_priv {
            let show_mic = self.stats.mic_active || self.mic_muted;
            let dots = (self.stats.camera_active as usize) + (show_mic as usize);
            (dots as f32 * 8.0 * s + (dots.saturating_sub(1) as f32) * 4.0 * s).ceil()
        } else {
            0.0
        };

        let gap_sm = (8.0 * s).round();
        let gap_md = (9.0 * s).round();
        let mut right_w = 0.0f32;
        let mut r_items = 0;
        if live_w > 0.0 {
            right_w += live_w;
            r_items += 1;
        }
        if focus_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += focus_w;
            r_items += 1;
        }
        if clk_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += clk_w;
            r_items += 1;
        }
        if bat_w > 0.0 {
            if r_items > 0 {
                right_w += gap_md;
            }
            right_w += bat_w;
            r_items += 1;
        }
        if sys_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += sys_w;
            r_items += 1;
        }
        if fps_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += fps_w;
            r_items += 1;
        }
        if priv_w > 0.0 {
            if r_items > 0 {
                right_w += gap_sm;
            }
            right_w += priv_w;
        }

        self.idle_metrics = IdleTextMetrics {
            live_str,
            live_w,
            focus_str,
            focus_w,
            clk_str,
            clk_w,
            bat_str,
            bat_txt_w,
            bat_w,
            sys_str,
            sys_w,
            fps_str,
            fps_w,
            priv_w,
            right_total: right_w,
        };

        let left_pad = if has_media { 9.0 * s } else { 14.0 * s };
        let right_pad = if has_priv { 11.0 * s } else { 14.0 * s };
        let group_gap = 12.0 * s;

        let total = if has_media && has_right {
            (left_pad + left_w + group_gap + right_w + right_pad).ceil()
        } else if has_media {
            (left_w + 18.0 * s).ceil()
        } else if has_right {
            (right_w + 28.0 * s).ceil()
        } else {
            (120.0 * s).ceil()
        };

        self.idle_measured_w = total.clamp(84.0, 410.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn render_idle_pill(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        _base_w: u16,
        crisp: bool,
    ) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let eff_fscale = fscale * s;
        let mid_y = cy + ch * 0.5;
        let mid_x = cx + cw * 0.5;

        let has_media = self.config.show_media_in_idle && self.media.has_session;
        let has_bat = self.config.show_battery && self.stats.has_battery;
        let has_priv = self.config.show_privacy_dots
            && (self.stats.camera_active || self.stats.mic_active || self.mic_muted);
        let has_right = self.idle_metrics.live_w > 0.0
            || self.focus_running
            || self.config.show_clock
            || has_bat
            || self.config.show_sys_stats
            || self.config.show_fps_overlay
            || has_priv;

        let thumb_sz = 22.0 * s;
        let thumb_r = 10.0 * s;
        let media_gap = 8.0 * s;
        let eq_w = 16.5 * s;
        let left_w = thumb_sz + media_gap + eq_w;
        let left_pad = 9.0 * s;
        let group_gap = 12.0 * s;

        // Dedicated Fixed-Width Compact Live Synced Lyrics Pill:
        // Auto-split sentences centered cleanly inside the pill; optional album art icon on left
        // (hides EQ bars & all right-side status widgets as requested!).
        if self.is_lyric_pill_active() {
            let (tx, tw) = if self.config.lyrics_show_icon {
                let art_x = cx + left_pad;
                let ty = mid_y - thumb_sz * 0.5;
                if let Some(ref art) = self.art {
                    r.draw_art_cover(art, art_x, ty, thumb_sz, thumb_sz, thumb_r);
                } else {
                    r.fill_rounded_rect(
                        art_x,
                        ty,
                        thumb_sz,
                        thumb_sz,
                        thumb_r,
                        Rgba::new(1.0, 1.0, 1.0, 0.14),
                    );
                    draw_music_icon(r, art_x + thumb_sz * 0.5, mid_y, 5.5 * s, accent);
                }
                let start = art_x + thumb_sz + 11.0 * s;
                (start, (cx + cw - 18.0 * s - start).max(24.0))
            } else {
                // Generous 20 DIP horizontal inset so 1-line & multi-line text never feels cramped near borders!
                let pad_x = 20.0 * s;
                (cx + pad_x, (cw - pad_x * 2.0).max(24.0))
            };
            let font_sz = 12.8 * eff_fscale;
            let lyr_align = self.lyric_text_align();
            let vis_lines = if self.has_expanded_lyrics() && self.lyric_is_real {
                self.config.lyrics_idle_lines.clamp(1, 3)
            } else {
                1
            };

            // Multi-line compact mode (2 or 3 rolling lines inside the collapsed pill — ZERO per-frame DirectWrite measuring!)
            if vis_lines >= 2 {
                let t = self.lyric_anim.clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t).powi(3);
                // Clip strictly inside the flat vertical region so scrolling lines NEVER poke into rounded corner arcs!
                r.push_rect_clip(tx, cy + 10.0 * s, tw, (ch - 20.0 * s).max(1.0));

                let active_lh = (12.8 * eff_fscale * 1.15).max(14.0 * s);
                let sub_lh = (11.0 * eff_fscale * 1.15).max(12.5 * s);
                let sentence_gap = 7.5 * s;

                if vis_lines == 2 {
                    let active_h = (active_lh * self.lyric_active_sublines.clamp(1, 4) as f32)
                        .max(16.5 * s);
                    let next_h =
                        (sub_lh * self.lyric_next_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let avail_h = (ch - 20.0 * s).max(24.0);
                    let gap = if active_h + sentence_gap + next_h > avail_h {
                        (avail_h - active_h - next_h).clamp(2.5 * s, sentence_gap)
                    } else {
                        sentence_gap
                    };
                    let total_h = active_h + gap + next_h;
                    let top_y = cy + (ch - total_h) * 0.5;
                    let shift = (18.0 * s) * (1.0 - ease);
                    if t < 0.999 && !self.lyric_cache_prev.lines.is_empty() {
                        let a = 0.96 * (1.0 - ease);
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev,
                                tx,
                                top_y - active_lh - gap + shift,
                                tw,
                                active_lh,
                                family,
                                700,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let a = 0.46 + (0.98 - 0.46) * ease;
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            top_y + shift,
                            tw,
                            active_h,
                            family,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_next.lines.is_empty() {
                        let a = 0.46 * ease;
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_next,
                                tx,
                                top_y + active_h + gap + shift,
                                tw,
                                next_h,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                } else {
                    let prev_h =
                        (sub_lh * self.lyric_prev_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let active_h = (active_lh * self.lyric_active_sublines.clamp(1, 4) as f32)
                        .max(16.5 * s);
                    let next_h =
                        (sub_lh * self.lyric_next_sublines.clamp(1, 4) as f32).max(14.0 * s);
                    let avail_h = (ch - 20.0 * s).max(36.0);
                    let content_h = prev_h + active_h + next_h;
                    let gap = if content_h + sentence_gap * 2.0 > avail_h {
                        ((avail_h - content_h) * 0.5).clamp(2.5 * s, sentence_gap)
                    } else {
                        sentence_gap
                    };
                    let total_h = content_h + gap * 2.0;
                    let top_y = cy + (ch - total_h) * 0.5;
                    let prev_y = top_y;
                    let active_y = prev_y + prev_h + gap;
                    let next_y = active_y + active_h + gap;
                    let shift = (18.0 * s) * (1.0 - ease);
                    if t < 0.999 && !self.lyric_cache_prev2.lines.is_empty() {
                        let a = 0.34 * (1.0 - ease).powi(3);
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev2,
                                tx,
                                prev_y - sub_lh - gap + shift,
                                tw,
                                sub_lh,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_prev.lines.is_empty() {
                        let a = 0.38 + (0.96 - 0.38) * (1.0 - ease);
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_prev,
                            tx,
                            prev_y + shift,
                            tw,
                            prev_h,
                            family,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let a = 0.44 + (0.98 - 0.44) * ease;
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            active_y + shift,
                            tw,
                            active_h,
                            family,
                            700,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                    if !self.lyric_cache_next.lines.is_empty() {
                        let a = 0.44 * ease;
                        if a > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_next,
                                tx,
                                next_y + shift,
                                tw,
                                next_h,
                                family,
                                500,
                                Rgba::new(1.0, 1.0, 1.0, a),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                }
                r.pop_rect_clip();
                return;
            }

            // Fallback song title (intro / instrumental break in 1-line mode):
            // NEVER 2-line wrap, NEVER truncate with "..."! Full width or smooth ping-pong scroll!
            if !self.lyric_is_real {
                let fb_owned;
                let fb: &str = if self.lyric_cur_text.is_empty() {
                    fb_owned = self.lyric_fallback_text();
                    &fb_owned
                } else {
                    self.lyric_cur_text.as_str()
                };
                let fb_sig = hash_measure_sig(fb, family, font_sz, 600);
                let fb_w = if self.fb_lyr_w_sig == fb_sig {
                    self.fb_lyr_w
                } else {
                    let w = r.measure_text_width(fb, family, font_sz, 600).ceil();
                    self.fb_lyr_w_sig = fb_sig;
                    self.fb_lyr_w = w;
                    w
                };
                let ov = (fb_w - tw + 8.0).max(0.0);
                self.lyric_overflow_px = ov;
                r.push_rect_clip(tx, cy + 2.0, tw, (ch - 4.0).max(1.0));
                if ov > 0.5 {
                    let off = ping_pong_offset(self.title_marquee_secs, ov, 26.0 * s);
                    r.draw_text(
                        fb,
                        tx - off,
                        cy,
                        fb_w + 24.0,
                        ch,
                        family,
                        font_sz,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                        TextAlign::Left,
                        crisp,
                    );
                } else {
                    let box_w = tw.max(fb_w + 16.0);
                    let draw_x = match lyr_align {
                        TextAlign::Left => tx,
                        TextAlign::Right => tx + tw - box_w,
                        TextAlign::Center => tx - (box_w - tw) * 0.5,
                    };
                    r.draw_text(
                        fb,
                        draw_x,
                        cy,
                        box_w,
                        ch,
                        family,
                        font_sz,
                        600,
                        Rgba::new(1.0, 1.0, 1.0, 0.78),
                        lyr_align,
                        crisp,
                    );
                }
                r.pop_rect_clip();
                return;
            }

            // Compact 1-line mode (uses cached DP-wrapped lines — ZERO per-frame DirectWrite measuring!)
            self.lyric_overflow_px = 0.0;
            self.lyric_scroll_px = 0.0;
            let t = self.lyric_anim.clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(4);
            let trans = self.config.lyrics_transition.as_str();
            let base_alpha = if self.lyric_is_real { 0.96 } else { 0.72 };

            r.push_rect_clip(tx, cy + 6.0 * s, tw, (ch - 12.0 * s).max(1.0));
            match trans {
                "none" => {
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                "slide" => {
                    let slide_dist = 6.5 * s;
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.92 * (1.0 - ease).powf(1.3);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy - slide_dist * ease,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy + slide_dist * (1.0 - ease),
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * ease),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                "wipe" => {
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.70 * (1.0 - ease).powf(1.5);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        let reveal_w = (tw * ease).max(1.0);
                        r.push_rect_clip(tx, cy + 2.0, reveal_w, (ch - 4.0).max(1.0));
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * (0.25 + 0.75 * ease)),
                            lyr_align,
                            crisp,
                        );
                        r.pop_rect_clip();
                    }
                }
                "karaoke" => {
                    if !self.lyric_cache_cur.lines.is_empty() {
                        // Dim base layer for unsung portion
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, 0.36),
                            lyr_align,
                            crisp,
                        );
                        // Bright accent-tinted highlight swept SEQUENTIALLY line-by-line (line 1 -> line 2 -> ...)
                        let kp = self.karaoke_progress();
                        if kp > 0.002 {
                            let glow_col = Rgba::new(
                                (0.78 + accent.r * 0.22).min(1.0),
                                (0.78 + accent.g * 0.22).min(1.0),
                                (0.78 + accent.b * 0.22).min(1.0),
                                base_alpha,
                            );
                            draw_wrapped_block_karaoke(
                                r,
                                &self.lyric_cache_cur,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                glow_col,
                                lyr_align,
                                crisp,
                                kp,
                            );
                        }
                    }
                }
                _ => {
                    // Default "fade": silky zero-jitter pure crossfade!
                    if t < 0.999 && !self.lyric_cache_prev_anim.lines.is_empty() {
                        let out_alpha = 0.92 * (1.0 - ease).powf(1.4);
                        if out_alpha > 0.02 {
                            draw_wrapped_block(
                                r,
                                &self.lyric_cache_prev_anim,
                                tx,
                                cy,
                                tw,
                                ch,
                                family,
                                600,
                                Rgba::new(1.0, 1.0, 1.0, out_alpha),
                                lyr_align,
                                crisp,
                            );
                        }
                    }
                    if !self.lyric_cache_cur.lines.is_empty() {
                        draw_wrapped_block(
                            r,
                            &self.lyric_cache_cur,
                            tx,
                            cy,
                            tw,
                            ch,
                            family,
                            600,
                            Rgba::new(1.0, 1.0, 1.0, base_alpha * ease),
                            lyr_align,
                            crisp,
                        );
                    }
                }
            }
            r.pop_rect_clip();
            return;
        }

        let viz_style = self.config.visualizer_style.clone();
        let viz_bars = self.viz_smooth;
        let spec_beat = self.spectrum_beat;
        let draw_media_group = |r: &mut NativeRenderer,
                                start_x: f32,
                                art: Option<&DecodedArt>,
                                is_playing: bool,
                                eq_phase: f32| {
            let ty = mid_y - thumb_sz * 0.5;
            if let Some(art) = art {
                r.draw_art_cover(art, start_x, ty, thumb_sz, thumb_sz, thumb_r);
            } else {
                r.fill_rounded_rect(
                    start_x,
                    ty,
                    thumb_sz,
                    thumb_sz,
                    thumb_r,
                    Rgba::new(1.0, 1.0, 1.0, 0.14),
                );
                draw_music_icon(r, start_x + thumb_sz * 0.5, mid_y, 5.5 * s, accent);
            }
            draw_visualizer_scaled(
                r,
                start_x + thumb_sz + media_gap,
                mid_y,
                s,
                is_playing,
                eq_phase,
                &viz_style,
                &viz_bars,
                spec_beat,
                accent,
            );
        };

        // Reuse pre-measured strings & widths from `update_idle_width` (ZERO DirectWrite layout allocs/frame!)
        // Anchor all compact status items to one unified integer origin & fixed compact pill height band
        // so numbers NEVER jitter relative to each other or vertically during expand/collapse morphs!
        let pill_h = self.compact_pill_h(s).round();
        let idle_alpha = if ch > pill_h + 2.0 {
            (1.0 - ((ch - pill_h) / 36.0).clamp(0.0, 1.0)).powf(1.4)
        } else if ch < pill_h - 2.0 {
            ((ch - 20.0) / (pill_h - 22.0).max(1.0)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if idle_alpha <= 0.02 {
            return;
        }
        let text_y = (mid_y - pill_h * 0.5).round();
        let locked_mid_y = text_y + pill_h * 0.5;
        let gap_sm = (8.0 * s).round();
        let gap_md = (9.0 * s).round();
        let bat_icon_adv = (25.0 * s).round();
        let right_total = self.idle_metrics.right_total;
        let m = &self.idle_metrics;

        let draw_right_group = |r: &mut NativeRenderer, raw_rx: f32| -> Option<(f32, f32)> {
            let mut rx = raw_rx.round();
            let mut mic_dot_center: Option<(f32, f32)> = None;
            if let Some(ref l_txt) = m.live_str {
                let bh = (18.0 * s).min(pill_h - 8.0).max(14.0).round();
                let by = (locked_mid_y - bh * 0.5).round();
                r.fill_rounded_rect(
                    rx,
                    by,
                    m.live_w,
                    bh,
                    bh * 0.5,
                    accent.with_alpha(0.18 * idle_alpha),
                );
                r.draw_rounded_rect(
                    rx,
                    by,
                    m.live_w,
                    bh,
                    bh * 0.5,
                    1.0,
                    accent.with_alpha(0.45 * idle_alpha),
                );
                r.draw_text(
                    l_txt,
                    rx,
                    by,
                    m.live_w,
                    bh,
                    family,
                    10.8 * eff_fscale,
                    700,
                    accent.with_alpha(accent.a * idle_alpha),
                    TextAlign::Center,
                    crisp,
                );
                rx += m.live_w + gap_sm;
            }
            if let Some(ref f_txt) = m.focus_str {
                let bh = (18.0 * s).min(pill_h - 8.0).max(14.0).round();
                let by = (locked_mid_y - bh * 0.5).round();
                r.fill_rounded_rect(
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    bh * 0.5,
                    Rgba::new(1.0, 1.0, 1.0, 0.14 * idle_alpha),
                );
                r.draw_rounded_rect(
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    bh * 0.5,
                    1.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.34 * idle_alpha),
                );
                r.draw_text(
                    f_txt,
                    rx,
                    by,
                    m.focus_w,
                    bh,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent.with_alpha(accent.a * idle_alpha),
                    TextAlign::Center,
                    crisp,
                );
                rx += m.focus_w + gap_sm;
            }
            if let Some(ref clk) = m.clk_str {
                r.draw_text(
                    clk,
                    rx,
                    text_y,
                    m.clk_w + 4.0,
                    pill_h,
                    family,
                    13.0 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96 * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.clk_w + gap_md;
            }
            if let Some(ref bat) = m.bat_str {
                if idle_alpha > 0.25 {
                    draw_battery_icon(
                        r,
                        rx,
                        locked_mid_y + 0.5 * s,
                        s,
                        self.stats.battery_percent,
                        self.stats.is_charging,
                    );
                }
                let bat_col = if self.stats.is_charging {
                    Rgba::u8(52, 211, 153, 0.96 * idle_alpha)
                } else if self.stats.battery_percent <= 20 {
                    Rgba::u8(248, 113, 113, 0.96 * idle_alpha)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.90 * idle_alpha)
                };
                r.draw_text(
                    bat,
                    rx + bat_icon_adv,
                    text_y,
                    m.bat_txt_w + 4.0,
                    pill_h,
                    family,
                    12.0 * eff_fscale,
                    600,
                    bat_col,
                    TextAlign::Left,
                    crisp,
                );
                rx += m.bat_w + gap_sm;
            }
            if let Some(ref sys) = m.sys_str {
                r.draw_text(
                    sys,
                    rx,
                    text_y,
                    m.sys_w + 4.0,
                    pill_h,
                    family,
                    11.5 * eff_fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.85 * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.sys_w + gap_sm;
            }
            if let Some(ref fps) = m.fps_str {
                r.draw_text(
                    fps,
                    rx,
                    text_y,
                    m.fps_w + 4.0,
                    pill_h,
                    family,
                    11.5 * eff_fscale,
                    700,
                    accent.with_alpha(accent.a * idle_alpha),
                    TextAlign::Left,
                    crisp,
                );
                rx += m.fps_w + gap_sm;
            }
            if has_priv && m.priv_w > 0.0 {
                let mut dx = rx + (4.0 * s).round();
                if self.stats.camera_active {
                    r.fill_circle(dx, locked_mid_y, 5.2 * s, Rgba::u8(34, 197, 94, 0.28 * idle_alpha));
                    r.fill_circle(dx, locked_mid_y, 3.1 * s, Rgba::u8(34, 197, 94, idle_alpha));
                    dx += (12.0 * s).round();
                }
                if self.stats.mic_active || self.mic_muted {
                    if self.mic_muted {
                        r.fill_circle(dx, locked_mid_y, 5.2 * s, Rgba::u8(244, 112, 103, 0.28 * idle_alpha));
                        r.fill_circle(dx, locked_mid_y, 3.1 * s, Rgba::u8(244, 112, 103, idle_alpha));
                        r.draw_line(
                            dx - 4.0 * s,
                            locked_mid_y + 4.0 * s,
                            dx + 4.0 * s,
                            locked_mid_y - 4.0 * s,
                            1.4 * s,
                            Rgba::u8(244, 112, 103, idle_alpha),
                        );
                    } else {
                        r.fill_circle(dx, locked_mid_y, 5.2 * s, Rgba::u8(224, 130, 61, 0.28 * idle_alpha));
                        r.fill_circle(dx, locked_mid_y, 3.1 * s, Rgba::u8(224, 130, 61, idle_alpha));
                    }
                    mic_dot_center = Some((dx, locked_mid_y));
                }
            }
            mic_dot_center
        };

        let mut push_mic_hit = |center: Option<(f32, f32)>| {
            if let Some((mx, my)) = center {
                let hit_sz = 18.0 * s;
                self.widgets.push(HitItem {
                    rect: RectF {
                        x: mx - hit_sz * 0.5,
                        y: my - hit_sz * 0.5,
                        w: hit_sz,
                        h: hit_sz,
                    },
                    action: WidgetAction::ToggleMicMute,
                });
            }
        };

        if has_media && has_right {
            // Clean tight Dynamic Island layout: concentric album art on left, status on right, no divider!
            let content_w = left_w + group_gap + right_total;
            let start_x = if cw >= content_w + left_pad + 10.0 * s {
                cx + left_pad
            } else {
                (mid_x - content_w * 0.5).max(cx + 6.0 * s)
            };
            draw_media_group(
                r,
                start_x,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );
            let mic_c = draw_right_group(r, start_x + left_w + group_gap);
            push_mic_hit(mic_c);
        } else if has_media {
            draw_media_group(
                r,
                mid_x - left_w * 0.5,
                self.art.as_ref(),
                self.media.is_playing,
                self.eq_phase,
            );
        } else if has_right {
            let mic_c = draw_right_group(r, mid_x - right_total * 0.5);
            push_mic_hit(mic_c);
        } else {
            let s_tr = i18n::tr(Lang::from_code(&self.config.language));
            r.draw_text(
                s_tr.app_name,
                cx,
                cy,
                cw,
                ch,
                family,
                13.0 * eff_fscale,
                600,
                accent,
                TextAlign::Center,
                crisp,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_volume_hud(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let mid_y = cy + ch * 0.5;
        let btn = RectF {
            x: cx + 12.0,
            y: mid_y - 14.0,
            w: 28.0,
            h: 28.0,
        };
        let hovered = btn.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(btn.x + 14.0, mid_y, 14.0, hovered, false, false, accent);
        draw_volume_icon(
            r,
            btn.x + 14.0,
            mid_y,
            self.volume.muted || self.volume.level == 0,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
        );
        self.widgets.push(HitItem {
            rect: btn,
            action: WidgetAction::ToggleMute,
        });

        let track_x = cx + 52.0;
        let track_w = (cw - 110.0).max(40.0);
        let track_rect = RectF {
            x: track_x,
            y: mid_y - 10.0,
            w: track_w,
            h: 20.0,
        };
        let pct = if self.volume.muted {
            0.0
        } else {
            self.volume.level as f32 / 100.0
        };
        draw_slider(r, track_rect, pct, accent);
        self.widgets.push(HitItem {
            rect: track_rect,
            action: WidgetAction::DragSlider {
                id: SliderId::Volume,
                min: 0.0,
                max: 100.0,
            },
        });

        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let lbl = if self.volume.muted {
            tr.mute.to_string()
        } else {
            format!("{}%", self.volume.level)
        };
        r.draw_text(
            &lbl,
            cx + cw - 62.0,
            cy,
            50.0,
            ch,
            family,
            12.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
            TextAlign::Right,
            crisp,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render_system_hud(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let Some((ref kind, _)) = self.system_hud else {
            return;
        };
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let mid_y = cy + ch * 0.5;
        let icon_x = cx + 22.0;

        match kind {
            SystemHudKind::Brightness(pct) => {
                // Crisp sun icon + sleek brightness bar + %
                let sun_col = Rgba::u8(250, 204, 21, 0.98);
                r.fill_circle(icon_x, mid_y, 4.2, sun_col);
                for i in 0..8 {
                    let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                    r.draw_line(
                        icon_x + ang.cos() * 6.0,
                        mid_y + ang.sin() * 6.0,
                        icon_x + ang.cos() * 8.2,
                        mid_y + ang.sin() * 8.2,
                        1.4,
                        sun_col,
                    );
                }
                let track = RectF {
                    x: cx + 44.0,
                    y: mid_y - 10.0,
                    w: (cw - 102.0).max(40.0),
                    h: 20.0,
                };
                draw_slider(r, track, (*pct as f32 / 100.0).clamp(0.0, 1.0), sun_col);
                r.draw_text(
                    &format!("{pct}%"),
                    cx + cw - 54.0,
                    cy,
                    42.0,
                    ch,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Right,
                    crisp,
                );
            }
            SystemHudKind::CapsLock(on) | SystemHudKind::NumLock(on) => {
                let is_caps = matches!(kind, SystemHudKind::CapsLock(_));
                let col = if *on {
                    accent
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.55)
                };
                r.fill_rounded_rect(
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    5.0,
                    col.with_alpha(if *on { 0.25 } else { 0.12 }),
                );
                r.draw_rounded_rect(
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    5.0,
                    1.2,
                    col.with_alpha(0.85),
                );
                r.draw_text(
                    if is_caps { "A" } else { "1" },
                    icon_x - 10.0,
                    mid_y - 9.0,
                    20.0,
                    18.0,
                    family,
                    10.5 * fscale,
                    700,
                    col,
                    TextAlign::Center,
                    crisp,
                );
                let title = if is_caps { "Caps Lock" } else { "Num Lock" };
                r.draw_text(
                    title,
                    cx + 42.0,
                    cy,
                    (cw - 106.0).max(60.0),
                    ch,
                    family,
                    12.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
                let state_txt = if *on { "ON" } else { "OFF" };
                let badge_w = 40.0;
                let badge_x = cx + cw - badge_w - 14.0;
                r.fill_rounded_rect(
                    badge_x,
                    mid_y - 10.0,
                    badge_w,
                    20.0,
                    10.0,
                    col.with_alpha(if *on { 0.28 } else { 0.12 }),
                );
                r.draw_text(
                    state_txt,
                    badge_x,
                    mid_y - 10.0,
                    badge_w,
                    20.0,
                    family,
                    10.5 * fscale,
                    700,
                    col,
                    TextAlign::Center,
                    crisp,
                );
            }
            SystemHudKind::DeviceConnected(name) | SystemHudKind::DeviceDisconnected(name) => {
                let connected = matches!(kind, SystemHudKind::DeviceConnected(_));
                let col = if connected {
                    Rgba::u8(52, 211, 153, 0.98)
                } else {
                    Rgba::u8(248, 113, 113, 0.95)
                };
                r.fill_circle(icon_x, mid_y, 7.5, col.with_alpha(0.22));
                r.fill_circle(icon_x, mid_y, 3.6, col);
                r.draw_text(
                    name,
                    cx + 38.0,
                    cy,
                    (cw - 54.0).max(80.0),
                    ch,
                    family,
                    12.0 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.96),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::FocusComplete => {
                let col = Rgba::u8(52, 211, 153, 0.98);
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                draw_check_icon(r, icon_x, mid_y, col);
                r.draw_text(
                    tr.focus_done,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    12.2 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::MicMute(muted) => {
                let col = if *muted {
                    Rgba::u8(244, 112, 103, 0.98)
                } else {
                    Rgba::u8(87, 171, 90, 0.98)
                };
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                r.fill_circle(icon_x, mid_y, 4.0, col);
                if *muted {
                    r.draw_line(
                        icon_x - 5.5,
                        mid_y + 5.5,
                        icon_x + 5.5,
                        mid_y - 5.5,
                        1.6,
                        col,
                    );
                }
                let txt = if *muted {
                    tr.mic_muted_hud
                } else {
                    tr.mic_unmuted_hud
                };
                r.draw_text(
                    txt,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::QuickNoteSaved => {
                let col = accent;
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                draw_check_icon(r, icon_x, mid_y, col);
                r.draw_text(
                    tr.note_saved_hud,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::QuickTimerStarted(lbl) => {
                let col = accent;
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                r.draw_circle(icon_x, mid_y, 5.2, 1.5, col);
                let msg = format!("{}: {lbl}", tr.timer_started_hud);
                r.draw_text(
                    &msg,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    11.8 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::ClipCopied | SystemHudKind::ClipPasted => {
                let is_paste = matches!(kind, SystemHudKind::ClipPasted);
                let col = Rgba::u8(87, 171, 90, 0.98);
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                draw_check_icon(r, icon_x, mid_y, col);
                r.draw_text(
                    if is_paste { tr.clip_pasted } else { tr.clip_copied },
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::DownloadDone(name) => {
                let col = Rgba::u8(87, 171, 90, 0.98);
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                draw_check_icon(r, icon_x, mid_y, col);
                let msg = format!("{}: {name}", tr.download_done_hud);
                r.draw_text(
                    &msg,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    11.8 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::ClipColor {
                hex,
                r: cr_u8,
                g: cg_u8,
                b: cb_u8,
            } => {
                let swatch = Rgba::u8(*cr_u8, *cg_u8, *cb_u8, 1.0);
                r.fill_rounded_rect(icon_x - 9.0, mid_y - 9.0, 18.0, 18.0, 5.0, swatch);
                r.draw_rounded_rect(
                    icon_x - 9.0,
                    mid_y - 9.0,
                    18.0,
                    18.0,
                    5.0,
                    1.2,
                    Rgba::u8(205, 217, 229, 0.7),
                );
                let txt = format!("{hex}  ·  rgb({cr_u8}, {cg_u8}, {cb_u8})");
                r.draw_text(
                    &txt,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    11.8 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: RectF { x: cx, y: cy, w: cw, h: ch },
                    action: WidgetAction::CopyHudText(format!("rgb({cr_u8}, {cg_u8}, {cb_u8})")),
                });
            }
            SystemHudKind::ClipMath { expr, result } => {
                r.fill_rounded_rect(
                    icon_x - 9.0,
                    mid_y - 9.0,
                    18.0,
                    18.0,
                    5.0,
                    accent.with_alpha(0.24),
                );
                r.draw_text(
                    "=",
                    icon_x - 9.0,
                    mid_y - 9.0,
                    18.0,
                    18.0,
                    family,
                    12.0 * fscale,
                    700,
                    accent,
                    TextAlign::Center,
                    crisp,
                );
                let txt = format!("{expr} = {result}");
                r.draw_text(
                    &txt,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    12.0 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: RectF { x: cx, y: cy, w: cw, h: ch },
                    action: WidgetAction::CopyHudText(result.clone()),
                });
            }
            SystemHudKind::PieWheel { title, body, error } => {
                let col = if *error {
                    Rgba::u8(244, 112, 103, 0.98)
                } else {
                    accent
                };
                r.fill_circle(icon_x, mid_y, 8.5, col.with_alpha(0.24));
                if *error {
                    r.fill_circle(icon_x, mid_y, 3.6, col);
                } else {
                    draw_check_icon(r, icon_x, mid_y, col);
                }
                let msg = match (title.is_empty(), body.is_empty()) {
                    (false, false) => format!("{title} · {body}"),
                    (false, true) => title.clone(),
                    _ => body.clone(),
                };
                r.draw_text(
                    &msg,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    11.8 * fscale,
                    700,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
            }
            SystemHudKind::ClipTranslate { translated } => {
                r.fill_rounded_rect(
                    icon_x - 9.0,
                    mid_y - 9.0,
                    18.0,
                    18.0,
                    5.0,
                    accent.with_alpha(0.24),
                );
                r.draw_text(
                    "VI",
                    icon_x - 9.0,
                    mid_y - 9.0,
                    18.0,
                    18.0,
                    family,
                    9.5 * fscale,
                    700,
                    accent,
                    TextAlign::Center,
                    crisp,
                );
                r.draw_text(
                    translated,
                    cx + 38.0,
                    cy,
                    (cw - 52.0).max(80.0),
                    ch,
                    family,
                    11.8 * fscale,
                    600,
                    Rgba::u8(205, 217, 229, 0.98),
                    TextAlign::Left,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: RectF { x: cx, y: cy, w: cw, h: ch },
                    action: WidgetAction::CopyHudText(translated.clone()),
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_notif_banner(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let Some(notif) = self.active_notif.clone() else {
            return;
        };
        let lang = Lang::from_code(&self.config.language);
        let brand_col = Rgba::from_hex(notif.accent_hex, 1.0);

        // Whole banner body is clickable to focus the notification's app/browser tab
        let open_rect = RectF {
            x: cx + 4.0,
            y: cy + 4.0,
            w: (cw - 40.0).max(40.0),
            h: (ch - 8.0).max(20.0),
        };
        self.widgets.push(HitItem {
            rect: open_rect,
            action: WidgetAction::OpenNotif,
        });

        // Brand badge squircle on left
        let icon_sz = 42.0;
        let ix = cx + 14.0;
        let iy = cy + (ch - icon_sz) * 0.5;
        r.fill_rounded_rect(ix, iy, icon_sz, icon_sz, 13.0, brand_col.with_alpha(0.92));
        r.draw_rounded_rect(
            ix,
            iy,
            icon_sz,
            icon_sz,
            13.0,
            1.0,
            Rgba::new(1.0, 1.0, 1.0, 0.30),
        );
        let badge_txt_col = if notif.accent_hex == "#E2E8F0" {
            Rgba::u8(15, 23, 42, 0.96)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.98)
        };
        r.draw_text(
            notif.badge_text,
            ix,
            iy,
            icon_sz,
            icon_sz,
            family,
            if notif.badge_text.len() > 1 {
                13.5 * fscale
            } else {
                17.0 * fscale
            },
            700,
            badge_txt_col,
            TextAlign::Center,
            crisp,
        );

        let tx = ix + icon_sz + 12.0;
        let tw = (cw - (tx - cx) - 38.0).max(80.0);

        let now_lbl = match lang {
            Lang::Vi => "vừa xong",
            Lang::En => "now",
        };
        let header_txt = format!("{}  \u{00B7}  {}", notif.app_name.to_uppercase(), now_lbl);
        r.draw_text(
            &header_txt,
            tx,
            cy + 9.0,
            tw,
            14.0,
            family,
            10.0 * fscale,
            700,
            brand_col.with_alpha(0.95),
            TextAlign::Left,
            crisp,
        );

        let (line1, line2) = if notif.unread_count > 0 {
            let msg = match lang {
                Lang::Vi => format!("{} thông báo mới", notif.unread_count),
                Lang::En => {
                    if notif.unread_count == 1 {
                        "1 new notification".to_string()
                    } else {
                        format!("{} new notifications", notif.unread_count)
                    }
                }
            };
            (msg, notif.title.clone())
        } else if notif.body.is_empty() {
            (notif.title.clone(), notif.app_name.clone())
        } else {
            (notif.title.clone(), notif.body.clone())
        };

        r.draw_text(
            &line1,
            tx,
            cy + 25.0,
            tw,
            19.0,
            family,
            13.0 * fscale,
            700,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            &line2,
            tx,
            cy + 45.0,
            tw,
            17.0,
            family,
            11.5 * fscale,
            base_w,
            Rgba::new(1.0, 1.0, 1.0, 0.74),
            TextAlign::Left,
            crisp,
        );

        // Dismiss button on right (Liquid Glass)
        let close_rect = RectF {
            x: cx + cw - 32.0,
            y: cy + (ch - 22.0) * 0.5,
            w: 22.0,
            h: 22.0,
        };
        let hov = close_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            close_rect.x + 11.0,
            close_rect.y + 11.0,
            11.0,
            hov,
            false,
            false,
            brand_col,
        );
        draw_close_icon(
            r,
            close_rect.x + 11.0,
            close_rect.y + 11.0,
            Rgba::new(1.0, 1.0, 1.0, 0.90),
        );
        self.widgets.push(HitItem {
            rect: close_rect,
            action: WidgetAction::DismissNotif,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn render_now_playing(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let s = self.config.scale.clamp(0.85, 1.25);
        let pad_x = 16.0 * s;
        let pad_r = pad_x;
        let top_y = cy + 11.0 * s;
        let top_h = 26.0 * s;
        let art_sz = (60.0 * s).round();
        let art_x = cx + pad_x;
        let art_y = cy + 44.0 * s;
        let art_r = 14.0 * s;
        let tr = i18n::tr(Lang::from_code(&self.config.language));
        let pal = self.studio_palette();
        let neutral_glass = Rgba::new(0.86, 0.90, 0.96, 1.0);

        if self.documents.is_some() {
            self.draw_documents(
                r,
                RectF {
                    x: cx,
                    y: cy,
                    w: cw,
                    h: ch,
                },
                accent,
                family,
                fscale,
                crisp,
            );
            return;
        }
        // Top-right utility buttons (Lock Position | Audio Output | Studio Gear)
        let btn_sz = 25.0;
        let btn_y = top_y + (top_h - btn_sz) * 0.5;
        let gear_rect = RectF {
            x: cx + cw - pad_r - btn_sz,
            y: btn_y,
            w: btn_sz,
            h: btn_sz,
        };
        let out_rect = RectF {
            x: gear_rect.x - (btn_sz + 5.0),
            y: btn_y,
            w: btn_sz,
            h: btn_sz,
        };
        let lock_rect = RectF {
            x: out_rect.x - (btn_sz + 5.0),
            y: btn_y,
            w: btn_sz,
            h: btn_sz,
        };

        // Top-left 6-tab navigation bar (replaces the old right-edge page dots!)
        let tab_bar_x = cx + pad_x;
        let tab_bar_w = (lock_rect.x - 8.0 - tab_bar_x).max(180.0);
        r.fill_rounded_rect(tab_bar_x, top_y, tab_bar_w, top_h, 13.0 * s, pal.tab_bar_bg);
        if pal.is_gh {
            r.draw_rounded_rect(tab_bar_x, top_y, tab_bar_w, top_h, 13.0 * s, 1.0, pal.card_border);
        }
        let top_tabs = [
            (ExpandedPanel::Media, tr.tab_panel_media),
            (ExpandedPanel::Clipboard, tr.tab_panel_clip),
            (ExpandedPanel::Quick, tr.tab_panel_quick),
            (ExpandedPanel::Focus, tr.tab_panel_focus),
            (ExpandedPanel::Shelf, tr.tab_panel_shelf),
            (ExpandedPanel::Perf, tr.tab_panel_perf),
        ];
        let tab_pad = 3.0;
        let tab_w = (tab_bar_w - tab_pad * 2.0) / (top_tabs.len() as f32);
        // Paint the moving marker behind all labels. Hit areas stay fixed.
        let marker = RectF {
            x: tab_bar_x + tab_pad + self.tab_position * tab_w,
            y: top_y + tab_pad,
            w: (tab_w - 1.5).max(20.0),
            h: (top_h - tab_pad * 2.0).max(14.0),
        };
        let radius = (marker.h * 0.5).max(8.0);
        let fill = if pal.is_gh {
            accent.with_alpha(0.20)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.22)
        };
        r.fill_rounded_rect(marker.x, marker.y, marker.w, marker.h, radius, fill);
        r.draw_rounded_rect(marker.x, marker.y, marker.w, marker.h, radius, 1.0, accent.with_alpha(0.65));
        for (i, (panel, lbl)) in top_tabs.iter().enumerate() {
            debug_assert_eq!(*panel as usize, i);
            let tr_rect = RectF {
                x: tab_bar_x + tab_pad + i as f32 * tab_w,
                ..marker
            };
            let active = self.expanded_panel == *panel;
            let hov = tr_rect.contains(self.mouse_x, self.mouse_y);
            if hov && !active {
                r.fill_rounded_rect(tr_rect.x, tr_rect.y, tr_rect.w, tr_rect.h, radius, pal.control_hover);
            }
            r.draw_text(
                lbl,
                tr_rect.x,
                tr_rect.y,
                tr_rect.w,
                tr_rect.h,
                family,
                10.4 * fscale,
                if active { 700 } else { 600 },
                if active {
                    accent
                } else if hov {
                    pal.text_primary
                } else {
                    pal.text_secondary
                },
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: tr_rect,
                action: WidgetAction::SelectExpandedPanel(*panel),
            });
        }

        let lock_active = self.config.lock_position;
        let lock_hov = lock_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            lock_rect.x + btn_sz * 0.5,
            lock_rect.y + btn_sz * 0.5,
            btn_sz * 0.5,
            lock_hov,
            lock_active,
            false,
            accent,
        );
        draw_lock_icon(
            r,
            lock_rect.x + btn_sz * 0.5,
            lock_rect.y + btn_sz * 0.5,
            lock_active,
            if lock_active {
                accent
            } else {
                pal.text_primary
            },
        );
        self.widgets.push(HitItem {
            rect: lock_rect,
            action: WidgetAction::ToggleLockPosition,
        });

        let out_hov = out_rect.contains(self.mouse_x, self.mouse_y);
        let active_is_hp = self
            .audio_devices
            .iter()
            .find(|d| d.is_default)
            .map(|d| d.is_headphone)
            .unwrap_or(false);
        r.draw_glass_circle_btn(
            out_rect.x + btn_sz * 0.5,
            out_rect.y + btn_sz * 0.5,
            btn_sz * 0.5,
            out_hov,
            self.audio_picker_open,
            false,
            accent,
        );
        let out_icon_col = if self.audio_picker_open {
            accent
        } else {
            pal.text_primary
        };
        if active_is_hp {
            draw_headphone_icon(
                r,
                out_rect.x + btn_sz * 0.5,
                out_rect.y + btn_sz * 0.5,
                out_icon_col,
            );
        } else {
            draw_speaker_output_icon(
                r,
                out_rect.x + btn_sz * 0.5,
                out_rect.y + btn_sz * 0.5,
                out_icon_col,
            );
        }
        self.widgets.push(HitItem {
            rect: out_rect,
            action: WidgetAction::ToggleAudioPicker,
        });

        let gear_hov = gear_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            gear_rect.x + btn_sz * 0.5,
            gear_rect.y + btn_sz * 0.5,
            btn_sz * 0.5,
            gear_hov,
            false,
            false,
            accent,
        );
        draw_gear_icon(
            r,
            gear_rect.x + btn_sz * 0.5,
            gear_rect.y + btn_sz * 0.5,
            pal.text_primary,
        );
        self.widgets.push(HitItem {
            rect: gear_rect,
            action: WidgetAction::OpenStudio,
        });

        if self.expanded_panel == ExpandedPanel::Clipboard {
            let panel_x = cx + pad_x;
            let panel_y = cy + 44.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 56.0 * s).max(96.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            let items = self.clipboard_history.all_items();
            if items.is_empty() {
                self.clip_max_scroll = 0.0;
                self.clip_scroll_y = 0.0;
                self.clip_list_rect = RectF {
                    x: panel_x,
                    y: panel_y,
                    w: panel_w,
                    h: panel_h,
                };
                r.draw_text(
                    tr.clip_empty,
                    panel_x + 16.0,
                    panel_y + 8.0,
                    panel_w - 32.0,
                    panel_h - 16.0,
                    family,
                    12.0 * fscale,
                    base_w,
                    pal.text_secondary,
                    TextAlign::Center,
                    crisp,
                );
            } else {
                // Mini header inside Clipboard panel (item count + Clear button)
                let count_txt = match Lang::from_code(&self.config.language) {
                    Lang::Vi => format!("{} ({})", tr.panel_clipboard, items.len()),
                    Lang::En => format!("{} ({})", tr.panel_clipboard, items.len()),
                };
                r.draw_text(
                    &count_txt,
                    panel_x + 12.0,
                    panel_y + 7.0,
                    panel_w - 86.0,
                    18.0,
                    family,
                    10.2 * fscale,
                    700,
                    pal.text_secondary,
                    TextAlign::Left,
                    crisp,
                );
                if !self.clipboard_history.recent.is_empty() {
                    let clr_rect = RectF {
                        x: panel_x + panel_w - 60.0,
                        y: panel_y + 6.0,
                        w: 50.0,
                        h: 20.0,
                    };
                    let clr_hov = clr_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_pill_btn(
                        clr_rect.x,
                        clr_rect.y,
                        clr_rect.w,
                        clr_rect.h,
                        10.0,
                        clr_hov,
                        false,
                        accent,
                    );
                    r.draw_text(
                        tr.clip_clear,
                        clr_rect.x,
                        clr_rect.y,
                        clr_rect.w,
                        clr_rect.h,
                        family,
                        10.0 * fscale,
                        600,
                        pal.text_primary,
                        TextAlign::Center,
                        crisp,
                    );
                    self.widgets.push(HitItem {
                        rect: clr_rect,
                        action: WidgetAction::ClearClipRecent,
                    });
                }

                let list_x = panel_x + 8.0;
                let list_y = panel_y + 30.0;
                let list_w = (panel_w - 16.0).max(80.0);
                let list_h = (panel_y + panel_h - list_y - 8.0).max(32.0);
                self.clip_list_rect = RectF {
                    x: list_x,
                    y: list_y,
                    w: list_w,
                    h: list_h,
                };
                let row_h = 28.0;
                let row_gap = 6.0;
                let total_h = (items.len() as f32) * (row_h + row_gap) - row_gap;
                self.clip_max_scroll = (total_h - list_h).max(0.0);
                self.clip_scroll_y = self.clip_scroll_y.clamp(0.0, self.clip_max_scroll);

                r.push_rect_clip(list_x, list_y, list_w, list_h);
                let row_right_pad = if self.clip_max_scroll > 0.5 { 8.0 } else { 0.0 };
                let mut ry = list_y - self.clip_scroll_y;
                for (text, is_pinned) in items {
                    if ry + row_h > list_y && ry < list_y + list_h {
                        let row_rect = RectF {
                            x: list_x + 2.0,
                            y: ry,
                            w: (list_w - 4.0 - row_right_pad).max(60.0),
                            h: row_h,
                        };
                        let pin_w = 54.0;
                        let copy_rect = RectF {
                            x: row_rect.x,
                            y: row_rect.y,
                            w: (row_rect.w - pin_w - 6.0).max(40.0),
                            h: row_h,
                        };
                        let pin_rect = RectF {
                            x: row_rect.x + row_rect.w - pin_w,
                            y: row_rect.y + 3.0,
                            w: pin_w,
                            h: row_h - 6.0,
                        };
                        let copy_hov = copy_rect.contains(self.mouse_x, self.mouse_y)
                            && self.clip_list_rect.contains(self.mouse_x, self.mouse_y);
                        r.fill_rounded_rect(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            9.0,
                            if is_pinned {
                                accent.with_alpha(if copy_hov { 0.22 } else { 0.14 })
                            } else if pal.is_gh {
                                if copy_hov {
                                    pal.control_hover
                                } else {
                                    pal.control_bg
                                }
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, if copy_hov { 0.14 } else { 0.07 })
                            },
                        );
                        if pal.is_gh {
                            r.draw_rounded_rect(
                                row_rect.x,
                                row_rect.y,
                                row_rect.w,
                                row_rect.h,
                                9.0,
                                1.0,
                                if is_pinned {
                                    accent.with_alpha(0.42)
                                } else {
                                    pal.card_border
                                },
                            );
                        }
                        let single_line: String = text
                            .replace(['\r', '\n'], " ")
                            .chars()
                            .take(56)
                            .collect();
                        r.draw_text(
                            &single_line,
                            copy_rect.x + 10.0,
                            copy_rect.y,
                            (copy_rect.w - 14.0).max(20.0),
                            row_h,
                            family,
                            11.5 * fscale,
                            if is_pinned { 600 } else { base_w },
                            pal.text_primary,
                            TextAlign::Left,
                            crisp,
                        );
                        let vis_top = copy_rect.y.max(list_y);
                        let vis_bot = (copy_rect.y + copy_rect.h).min(list_y + list_h);
                        if vis_bot > vis_top + 1.0 {
                            self.widgets.push(HitItem {
                                rect: RectF {
                                    x: copy_rect.x,
                                    y: vis_top,
                                    w: copy_rect.w,
                                    h: vis_bot - vis_top,
                                },
                                action: WidgetAction::PasteClipText(text.clone()),
                            });
                        }

                        let pin_hov = pin_rect.contains(self.mouse_x, self.mouse_y)
                            && self.clip_list_rect.contains(self.mouse_x, self.mouse_y);
                        r.draw_glass_pill_btn(
                            pin_rect.x,
                            pin_rect.y,
                            pin_rect.w,
                            pin_rect.h,
                            9.0,
                            pin_hov,
                            is_pinned,
                            accent,
                        );
                        r.draw_text(
                            if is_pinned { tr.clip_unpin } else { tr.clip_pin },
                            pin_rect.x,
                            pin_rect.y,
                            pin_rect.w,
                            pin_rect.h,
                            family,
                            10.0 * fscale,
                            600,
                            if is_pinned {
                                accent
                            } else {
                                pal.text_secondary
                            },
                            TextAlign::Center,
                            crisp,
                        );
                        let pin_top = pin_rect.y.max(list_y);
                        let pin_bot = (pin_rect.y + pin_rect.h).min(list_y + list_h);
                        if pin_bot > pin_top + 1.0 {
                            self.widgets.push(HitItem {
                                rect: RectF {
                                    x: pin_rect.x,
                                    y: pin_top,
                                    w: pin_rect.w,
                                    h: pin_bot - pin_top,
                                },
                                action: WidgetAction::TogglePinClip(text),
                            });
                        }
                    }
                    ry += row_h + row_gap;
                }
                if self.clip_max_scroll > 0.5 && total_h > 1.0 {
                    let sb_h = (list_h * (list_h / total_h)).clamp(18.0, list_h);
                    let sb_y = list_y + (self.clip_scroll_y / self.clip_max_scroll) * (list_h - sb_h);
                    r.fill_rounded_rect(
                        list_x + list_w - 4.0,
                        list_y,
                        3.0,
                        list_h,
                        1.5,
                        pal.card_border.with_alpha(0.45),
                    );
                    r.fill_rounded_rect(
                        list_x + list_w - 4.0,
                        sb_y,
                        3.0,
                        sb_h,
                        1.5,
                        accent.with_alpha(0.78),
                    );
                }
                r.pop_rect_clip();
            }
            return;
        }

        if self.expanded_panel == ExpandedPanel::Quick {
            let panel_x = cx + pad_x;
            let panel_y = cy + 44.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 56.0 * s).max(110.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            let vi = Lang::from_code(&self.config.language) == Lang::Vi;
            let search = RectF {
                x: panel_x + 10.0,
                y: panel_y + 8.0 * s,
                w: panel_w - 20.0 - 88.0 * s,
                h: 34.0 * s,
            };
            let check = RectF {
                x: search.x + search.w + 6.0 * s,
                y: search.y,
                w: 82.0 * s,
                h: search.h,
            };
            let guide = self.show_index_guide;
            let label = |viet, english| if vi { viet } else { english };
            let (primary, secondary) = if guide {
                let half = (search.w - 6.0 * s) / 2.0;
                let open = RectF { w: half, ..search };
                let status = RectF { x: search.x + half + 6.0 * s, w: half, ..search };
                ((open, label("Mở Kensaku", "Open Kensaku"), WidgetAction::DocumentHelp(false)),
                 Some((status, label("Kiểm tra", "Check index"), WidgetAction::DocumentSetup)))
            } else {
                ((search, label("⌕  Tìm tài liệu…", "⌕  Find documents…"), WidgetAction::DocumentLauncher), None)
            };
            let guide_label = if guide { label("Quay lại", "Back") } else { label("Tạo chỉ mục", "Index setup") };
            let navigation = (check, guide_label, WidgetAction::DocumentIndexGuide);
            for (rect, label, action) in [primary, navigation].into_iter().chain(secondary) {
                r.draw_glass_pill_btn(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    9.0 * s,
                    rect.contains(self.mouse_x, self.mouse_y),
                    false,
                    accent,
                );
                r.draw_text(
                    label,
                    rect.x + 6.0 * s,
                    rect.y,
                    rect.w - 12.0 * s,
                    rect.h,
                    family,
                    12.0 * fscale,
                    600,
                    pal.text_primary,
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem { rect, action });
            }

            // Row 1: 5 one-tap Quick Toggles (Mic | DND | Capture | BT | Ghost)
            let toggles = [
                (tr.quick_mic, self.mic_muted, WidgetAction::ToggleMicMute),
                (tr.quick_dnd, self.config.dnd_mode, WidgetAction::ToggleDnd),
                (tr.quick_shot, false, WidgetAction::TriggerScreenshot),
                (tr.quick_bt, false, WidgetAction::OpenBluetooth),
                (
                    tr.quick_ghost,
                    self.config.ghost_mode,
                    WidgetAction::ToggleGhostMode,
                ),
            ];
            let btn_gap = 6.0;
            let btn_w = ((panel_w - 20.0 - btn_gap * 4.0) / 5.0).max(40.0);
            let btn_y = search.y + search.h + 8.0 * s;
            let btn_h = 34.0;
            if guide {
                for (line, text) in [
                    self.index_status.as_deref().unwrap_or(label("Đang kiểm tra chỉ mục…", "Checking index…")),
                    label("Chọn thư mục trong Kensaku, quét xong bấm Kiểm tra.", "Choose a folder in Kensaku, then check after scanning."),
                ].into_iter().enumerate() {
                    r.draw_text(text, search.x, btn_y + line as f32 * btn_h / 2.0,
                        panel_w - 20.0, btn_h / 2.0, family, 11.0 * fscale, 500,
                        pal.text_primary, TextAlign::Left, crisp);
                }
            } else {
                for (i, (lbl, is_active, act)) in toggles.into_iter().enumerate() {
                    let bx = panel_x + 10.0 + i as f32 * (btn_w + btn_gap);
                    let br = RectF {
                        x: bx,
                        y: btn_y,
                        w: btn_w,
                        h: btn_h,
                    };
                    let hov = br.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_pill_btn(bx, btn_y, btn_w, btn_h, 11.0, hov, is_active, accent);
                    r.draw_text(
                        lbl,
                        bx,
                        btn_y,
                        btn_w,
                        btn_h,
                        family,
                        10.8 * fscale,
                        if is_active { 700 } else { 600 },
                        if is_active {
                            if i == 0 {
                                Rgba::u8(244, 112, 103, 0.98)
                            } else {
                                accent
                            }
                        } else {
                            pal.text_primary
                        },
                        TextAlign::Center,
                        crisp,
                    );
                    self.widgets.push(HitItem {
                        rect: br,
                        action: act,
                    });
                }

            }

            // Row 2: Quick Capture & Instant Timer input
            let cap_y = btn_y + btn_h + 12.0;
            r.draw_text(
                tr.quick_capture_title,
                panel_x + 12.0,
                cap_y,
                panel_w - 24.0,
                16.0,
                family,
                11.0 * fscale,
                600,
                pal.text_secondary,
                TextAlign::Left,
                crisp,
            );
            let inp_y = cap_y + 20.0;
            let save_w = 50.0;
            let open_w = 56.0;
            let inp_w = (panel_w - 20.0 - save_w - open_w - 10.0).max(80.0);
            let inp_rect = RectF {
                x: panel_x + 10.0,
                y: inp_y,
                w: inp_w,
                h: 32.0,
            };
            let is_editing = self.focused_field == Some(FieldId::QuickCapture);
            r.fill_rounded_rect(
                inp_rect.x,
                inp_rect.y,
                inp_rect.w,
                inp_rect.h,
                10.0,
                pal.control_bg,
            );
            if is_editing && self.edit_select_all && !self.edit_buffer.is_empty() {
                r.fill_rounded_rect(
                    inp_rect.x + 2.0,
                    inp_rect.y + 2.0,
                    inp_rect.w - 4.0,
                    inp_rect.h - 4.0,
                    8.0,
                    accent.with_alpha(0.28),
                );
            }
            r.draw_rounded_rect(
                inp_rect.x,
                inp_rect.y,
                inp_rect.w,
                inp_rect.h,
                10.0,
                if is_editing { 1.4 } else { 1.0 },
                if is_editing {
                    accent
                } else {
                    pal.card_border
                },
            );
            let show_txt = if self.edit_buffer.is_empty() && !is_editing {
                tr.quick_capture_placeholder.to_string()
            } else if is_editing && !self.edit_select_all {
                format!("{}|", self.edit_buffer)
            } else {
                self.edit_buffer.clone()
            };
            let txt_col = if self.edit_buffer.is_empty() && !is_editing {
                pal.text_secondary
            } else {
                pal.text_primary
            };
            r.draw_text(
                &show_txt,
                inp_rect.x + 10.0,
                inp_rect.y,
                inp_rect.w - 16.0,
                inp_rect.h,
                family,
                11.2 * fscale,
                base_w,
                txt_col,
                TextAlign::Left,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: inp_rect,
                action: WidgetAction::FocusField(FieldId::QuickCapture),
            });

            let save_rect = RectF {
                x: inp_rect.x + inp_rect.w + 5.0,
                y: inp_y,
                w: save_w,
                h: 32.0,
            };
            let save_hov = save_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                save_rect.x,
                save_rect.y,
                save_rect.w,
                save_rect.h,
                10.0,
                save_hov,
                true,
                accent,
            );
            r.draw_text(
                tr.quick_save_btn,
                save_rect.x,
                save_rect.y,
                save_rect.w,
                save_rect.h,
                family,
                11.0 * fscale,
                700,
                accent,
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: save_rect,
                action: WidgetAction::SubmitQuickCapture,
            });

            let notes_rect = RectF {
                x: save_rect.x + save_w + 5.0,
                y: inp_y,
                w: open_w,
                h: 32.0,
            };
            let notes_hov = notes_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                notes_rect.x,
                notes_rect.y,
                notes_rect.w,
                notes_rect.h,
                10.0,
                notes_hov,
                false,
                accent,
            );
            r.draw_text(
                tr.quick_notes_btn,
                notes_rect.x,
                notes_rect.y,
                notes_rect.w,
                notes_rect.h,
                family,
                10.5 * fscale,
                600,
                pal.text_primary,
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: notes_rect,
                action: WidgetAction::OpenNotesFile,
            });

            return;
        }

        // Alternate expanded pages: Focus, Shelf, Perf
        if self.expanded_panel == ExpandedPanel::Focus {
            let panel_x = cx + pad_x;
            let panel_y = cy + 44.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 56.0 * s).max(96.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );
            // Preset duration pills: 25m / 5m / 15m
            let presets: [(u32, &str); 3] = [(25, "25m"), (5, "5m"), (15, "15m")];
            let pw = 52.0;
            let ph = 24.0;
            let mut px = panel_x + 14.0;
            let py = panel_y + 12.0;
            for (mins, lbl) in presets {
                let pr = RectF {
                    x: px,
                    y: py,
                    w: pw,
                    h: ph,
                };
                let active = self.focus_total_secs == mins * 60;
                let hov = pr.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(pr.x, pr.y, pr.w, pr.h, 12.0, hov, active, accent);
                r.draw_text(
                    lbl,
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    family,
                    11.5 * fscale,
                    700,
                    if active {
                        accent
                    } else {
                        pal.text_primary
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: pr,
                    action: WidgetAction::FocusSetMinutes(mins),
                });
                px += pw + 8.0;
            }

            // Large crisp countdown clock
            let clock_txt = format!(
                "{:02}:{:02}",
                self.focus_rem_secs / 60,
                self.focus_rem_secs % 60
            );
            r.draw_text(
                &clock_txt,
                panel_x + 14.0,
                panel_y + 42.0,
                170.0,
                52.0,
                family,
                34.0 * fscale,
                700,
                if self.focus_running {
                    accent
                } else {
                    pal.text_primary
                },
                TextAlign::Left,
                crisp,
            );

            // Start/Pause + Reset action buttons on right
            let btn_w = 88.0;
            let btn_h = 30.0;
            let run_rect = RectF {
                x: panel_x + panel_w - btn_w * 2.0 - 22.0,
                y: panel_y + panel_h - btn_h - 14.0,
                w: btn_w,
                h: btn_h,
            };
            let run_hov = run_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                run_rect.x,
                run_rect.y,
                run_rect.w,
                run_rect.h,
                15.0,
                run_hov,
                self.focus_running,
                accent,
            );
            r.draw_text(
                if self.focus_running {
                    tr.focus_pause
                } else {
                    tr.focus_start
                },
                run_rect.x,
                run_rect.y,
                run_rect.w,
                run_rect.h,
                family,
                12.0 * fscale,
                700,
                pal.text_primary,
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: run_rect,
                action: WidgetAction::FocusToggleRun,
            });

            let reset_rect = RectF {
                x: panel_x + panel_w - btn_w - 14.0,
                y: panel_y + panel_h - btn_h - 14.0,
                w: btn_w,
                h: btn_h,
            };
            let reset_hov = reset_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                reset_rect.x,
                reset_rect.y,
                reset_rect.w,
                reset_rect.h,
                15.0,
                reset_hov,
                false,
                accent,
            );
            r.draw_text(
                tr.focus_reset,
                reset_rect.x,
                reset_rect.y,
                reset_rect.w,
                reset_rect.h,
                family,
                12.0 * fscale,
                600,
                pal.text_primary,
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: reset_rect,
                action: WidgetAction::FocusReset,
            });
            return;
        }

        if self.expanded_panel == ExpandedPanel::Shelf {
            let panel_x = cx + pad_x;
            let panel_y = cy + 44.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 56.0 * s).max(96.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            if self.config.pinned_files.is_empty() {
                r.draw_text(
                    tr.shelf_empty,
                    panel_x + 16.0,
                    panel_y + 8.0,
                    panel_w - 32.0,
                    panel_h - 16.0,
                    family,
                    12.0 * fscale,
                    base_w,
                    pal.text_secondary,
                    TextAlign::Center,
                    crisp,
                );
            } else {
                r.draw_text(
                    &format!("{} ({})", tr.shelf_title, self.config.pinned_files.len()),
                    panel_x + 12.0,
                    panel_y + 7.0,
                    panel_w - 92.0,
                    18.0,
                    family,
                    10.2 * fscale,
                    700,
                    pal.text_secondary,
                    TextAlign::Left,
                    crisp,
                );
                let clr_rect = RectF {
                    x: panel_x + panel_w - 64.0,
                    y: panel_y + 6.0,
                    w: 54.0,
                    h: 20.0,
                };
                let clr_hov = clr_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    10.0,
                    clr_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    tr.shelf_clear,
                    clr_rect.x,
                    clr_rect.y,
                    clr_rect.w,
                    clr_rect.h,
                    family,
                    10.0 * fscale,
                    600,
                    pal.text_primary,
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: clr_rect,
                    action: WidgetAction::ShelfClearAll,
                });

                let mut ry = panel_y + 30.0;
                let row_h = 26.0;
                for (idx, path) in self.config.pinned_files.iter().take(4).enumerate() {
                    let row_rect = RectF {
                        x: panel_x + 10.0,
                        y: ry,
                        w: panel_w - 20.0,
                        h: row_h,
                    };
                    let name = std::path::Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path.as_str());
                    let open_rect = RectF {
                        x: row_rect.x,
                        y: row_rect.y,
                        w: (row_rect.w - 58.0).max(40.0),
                        h: row_h,
                    };
                    let drag_rect = RectF {
                        x: row_rect.x + row_rect.w - 54.0,
                        y: row_rect.y + 1.0,
                        w: 24.0,
                        h: 24.0,
                    };
                    let rm_rect = RectF {
                        x: row_rect.x + row_rect.w - 26.0,
                        y: row_rect.y + 1.0,
                        w: 24.0,
                        h: 24.0,
                    };
                    let open_hov = open_rect.contains(self.mouse_x, self.mouse_y);
                    r.fill_rounded_rect(
                        row_rect.x,
                        row_rect.y,
                        row_rect.w,
                        row_rect.h,
                        9.0,
                        if pal.is_gh {
                            if open_hov {
                                pal.control_hover
                            } else {
                                pal.control_bg
                            }
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, if open_hov { 0.14 } else { 0.07 })
                        },
                    );
                    if pal.is_gh {
                        r.draw_rounded_rect(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            9.0,
                            1.0,
                            pal.card_border,
                        );
                    }
                    draw_folder_icon(r, row_rect.x + 14.0, row_rect.y + row_h * 0.5, accent);
                    r.draw_text(
                        name,
                        row_rect.x + 28.0,
                        row_rect.y,
                        (open_rect.w - 32.0).max(20.0),
                        row_h,
                        family,
                        11.5 * fscale,
                        600,
                        pal.text_primary,
                        TextAlign::Left,
                        crisp,
                    );
                    self.widgets.push(HitItem {
                        rect: open_rect,
                        action: WidgetAction::ShelfOpenFile(idx),
                    });

                    let drag_hov = drag_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_circle_btn(
                        drag_rect.x + 12.0,
                        drag_rect.y + 12.0,
                        11.5,
                        drag_hov,
                        false,
                        false,
                        accent,
                    );
                    draw_drag_handle_icon(
                        r,
                        drag_rect.x + 12.0,
                        drag_rect.y + 12.0,
                        pal.text_primary,
                    );
                    self.widgets.push(HitItem {
                        rect: drag_rect,
                        action: WidgetAction::ShelfDragFile(idx),
                    });

                    let rm_hov = rm_rect.contains(self.mouse_x, self.mouse_y);
                    r.draw_glass_circle_btn(
                        rm_rect.x + 12.0,
                        rm_rect.y + 12.0,
                        11.5,
                        rm_hov,
                        false,
                        false,
                        Rgba::u8(248, 113, 113, 1.0),
                    );
                    draw_close_icon(
                        r,
                        rm_rect.x + 12.0,
                        rm_rect.y + 12.0,
                        pal.text_secondary,
                    );
                    self.widgets.push(HitItem {
                        rect: rm_rect,
                        action: WidgetAction::ShelfRemoveFile(idx),
                    });
                    ry += row_h + 6.0;
                }
            }
            return;
        }

        if self.expanded_panel == ExpandedPanel::Perf {
            let panel_x = cx + pad_x;
            let panel_y = cy + 44.0 * s;
            let panel_w = (cw - pad_x - pad_r).max(120.0);
            let panel_h = (ch - 56.0 * s).max(96.0);
            r.draw_liquid_glass_panel(
                panel_x,
                panel_y,
                panel_w,
                panel_h,
                16.0 * s,
                neutral_glass,
                self.config.specular_intensity,
            );

            let bar_x = panel_x + 14.0;
            let bar_w = (panel_w - 28.0).max(80.0);

            // Row 1: CPU Load
            let cpu = self.stats.cpu_percent.min(100);
            let cpu_y = panel_y + 12.0;
            r.draw_text(
                "CPU",
                bar_x,
                cpu_y,
                48.0,
                16.0,
                family,
                11.0 * fscale,
                700,
                pal.text_secondary,
                TextAlign::Left,
                crisp,
            );
            let cpu_detail = format!("{cpu}%  \u{00B7}  {} {}", self.hardware.cpu_cores, tr.perf_cores);
            r.draw_text(
                &cpu_detail,
                bar_x + 52.0,
                cpu_y,
                bar_w - 52.0,
                16.0,
                family,
                11.5 * fscale,
                700,
                if cpu >= 85 {
                    Rgba::u8(248, 113, 113, 0.98)
                } else {
                    pal.text_primary
                },
                TextAlign::Right,
                crisp,
            );
            r.fill_rounded_rect(bar_x, cpu_y + 19.0, bar_w, 5.5, 2.75, pal.toggle_off);
            let cpu_fill = (bar_w * (cpu as f32 / 100.0)).max(if cpu > 0 { 4.0 } else { 0.0 });
            if cpu_fill > 0.5 {
                r.fill_rounded_rect(
                    bar_x,
                    cpu_y + 19.0,
                    cpu_fill,
                    5.5,
                    2.75,
                    if cpu >= 85 {
                        Rgba::u8(248, 113, 113, 0.95)
                    } else {
                        accent
                    },
                );
            }

            // Row 2: System RAM
            let ram = self.stats.ram_percent.min(100);
            let ram_y = panel_y + 48.0;
            r.draw_text(
                "RAM",
                bar_x,
                ram_y,
                48.0,
                16.0,
                family,
                11.0 * fscale,
                700,
                pal.text_secondary,
                TextAlign::Left,
                crisp,
            );
            let total_gb = if self.stats.ram_total_gb > 0.1 {
                self.stats.ram_total_gb
            } else {
                self.hardware.total_ram_gb
            };
            let ram_detail = format!("{ram}%  \u{00B7}  {:.1} / {:.1} GB", self.stats.ram_used_gb, total_gb);
            r.draw_text(
                &ram_detail,
                bar_x + 52.0,
                ram_y,
                bar_w - 52.0,
                16.0,
                family,
                11.5 * fscale,
                700,
                if ram >= 88 {
                    Rgba::u8(248, 113, 113, 0.98)
                } else {
                    pal.text_primary
                },
                TextAlign::Right,
                crisp,
            );
            r.fill_rounded_rect(bar_x, ram_y + 19.0, bar_w, 5.5, 2.75, pal.toggle_off);
            let ram_fill = (bar_w * (ram as f32 / 100.0)).max(if ram > 0 { 4.0 } else { 0.0 });
            if ram_fill > 0.5 {
                r.fill_rounded_rect(
                    bar_x,
                    ram_y + 19.0,
                    ram_fill,
                    5.5,
                    2.75,
                    if ram >= 88 {
                        Rgba::u8(248, 113, 113, 0.95)
                    } else {
                        accent
                    },
                );
            }

            // Row 3: App footprint & display Hz / battery
            let foot_y = panel_y + panel_h - 32.0;
            let foot_txt = if self.stats.has_battery {
                format!(
                    "{}: {:.1} MB  \u{00B7}  {}Hz  \u{00B7}  {}%",
                    tr.app_name,
                    self.hardware.app_ram_mb,
                    self.hardware.detected_refresh_hz,
                    self.stats.battery_percent
                )
            } else {
                format!(
                    "{}: {:.1} MB  \u{00B7}  {}Hz",
                    tr.app_name,
                    self.hardware.app_ram_mb,
                    self.hardware.detected_refresh_hz
                )
            };
            r.draw_text(
                &foot_txt,
                bar_x,
                foot_y,
                bar_w,
                24.0,
                family,
                11.0 * fscale,
                600,
                pal.text_secondary,
                TextAlign::Left,
                crisp,
            );

            return;
        }

        // Media page: Album artwork + source badge + metadata + controls
        let art_rect = RectF {
            x: art_x,
            y: art_y,
            w: art_sz,
            h: art_sz,
        };
        let art_hov = self.media.has_session && art_rect.contains(self.mouse_x, self.mouse_y);
        if let Some(ref art) = self.art {
            r.draw_art_cover(art, art_x, art_y, art_sz, art_sz, art_r);
            r.draw_rounded_rect(
                art_x,
                art_y,
                art_sz,
                art_sz,
                art_r,
                if art_hov { 1.5 } else { 1.0 },
                if art_hov {
                    accent.with_alpha(0.75)
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.28)
                },
            );
        } else {
            r.draw_glass_pill_btn(art_x, art_y, art_sz, art_sz, art_r, art_hov, false, accent);
            draw_music_icon(r, art_x + art_sz * 0.5, art_y + art_sz * 0.5, 13.0 * s, accent);
        }
        if self.media.has_session {
            self.widgets.push(HitItem {
                rect: art_rect,
                action: WidgetAction::ActivateMediaSource,
            });
        }

        // Metadata column
        let meta_x = art_x + art_sz + 13.0;
        let meta_w = (cw - pad_x - pad_r - art_sz - 13.0).max(120.0);

        let source_txt = if self.media.has_session {
            if self.media.app_name.is_empty() {
                tr.source_media.to_string()
            } else {
                self.media.app_name.to_uppercase()
            }
        } else {
            tr.source_fallback.to_string()
        };
        let badge_sig = hash_measure_sig(&source_txt, family, 10.0 * fscale, 700);
        let badge_txt_w = if self.np_badge_w_sig == badge_sig {
            self.np_badge_w
        } else {
            let w = r
                .measure_text_width(&source_txt, family, 10.0 * fscale, 700)
                .ceil();
            self.np_badge_w_sig = badge_sig;
            self.np_badge_w = w;
            w
        };
        let badge_w = (badge_txt_w + 18.0).clamp(48.0, 156.0);
        let badge_h = 19.0;
        let badge_rect = RectF {
            x: meta_x,
            y: art_y,
            w: badge_w,
            h: badge_h,
        };
        let badge_hov = self.media.has_session && badge_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_pill_btn(
            meta_x,
            art_y,
            badge_w,
            badge_h,
            badge_h * 0.5,
            badge_hov,
            false,
            accent,
        );
        r.draw_text(
            &source_txt,
            meta_x,
            art_y,
            badge_w,
            badge_h,
            family,
            10.0 * fscale,
            700,
            accent,
            TextAlign::Center,
            crisp,
        );
        if self.media.has_session {
            self.widgets.push(HitItem {
                rect: badge_rect,
                action: WidgetAction::ActivateMediaSource,
            });
        }

        if self.media.session_count > 1 {
            let sw_txt = format!("{}/{}", self.media.session_index + 1, self.media.session_count);
            let sw_rect = RectF {
                x: meta_x + badge_w + 6.0,
                y: art_y,
                w: 34.0,
                h: badge_h,
            };
            let hov = sw_rect.contains(self.mouse_x, self.mouse_y);
            r.draw_glass_pill_btn(
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                badge_h * 0.5,
                hov,
                false,
                accent,
            );
            r.draw_text(
                &sw_txt,
                sw_rect.x,
                sw_rect.y,
                sw_rect.w,
                sw_rect.h,
                family,
                10.0 * fscale,
                600,
                Rgba::new(1.0, 1.0, 1.0, 0.94),
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: sw_rect,
                action: WidgetAction::MediaSwitch,
            });
        }

        let title = if self.media.has_session {
            if self.media.title.is_empty() {
                tr.now_playing
            } else {
                &self.media.title
            }
        } else {
            tr.ready_title
        };
        let artist = if self.media.has_session {
            if !self.media.artist.is_empty() {
                self.media.artist.as_str()
            } else if !self.media.album.is_empty() {
                self.media.album.as_str()
            } else {
                tr.playing_windows
            }
        } else {
            tr.ready_sub
        };

        // Ping-pong horizontal marquee for long song titles & artists so NOTHING EVER gets truncated with "..."!
        let title_avail_w = (meta_w - 96.0).max(70.0);
        let title_sz = 14.2 * fscale;
        let title_sig = hash_measure_sig(title, family, title_sz, 700);
        let title_w = if self.np_title_w_sig == title_sig {
            self.np_title_w
        } else {
            let w = r.measure_text_width(title, family, title_sz, 700).ceil();
            self.np_title_w_sig = title_sig;
            self.np_title_w = w;
            w
        };
        let title_overflow = (title_w - title_avail_w + 8.0).max(0.0);
        r.push_rect_clip(meta_x, art_y + 21.0, title_avail_w, 23.0);
        if title_overflow > 0.5 {
            let off = ping_pong_offset(self.title_marquee_secs, title_overflow, 26.0 * s);
            r.draw_text(
                title,
                meta_x - off,
                art_y + 22.0,
                title_w + 24.0,
                21.0,
                family,
                title_sz,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
                crisp,
            );
        } else {
            r.draw_text(
                title,
                meta_x,
                art_y + 22.0,
                title_avail_w.max(title_w + 20.0),
                21.0,
                family,
                title_sz,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.98),
                TextAlign::Left,
                crisp,
            );
        }
        r.pop_rect_clip();

        let artist_sz = 11.8 * fscale;
        let artist_sig = hash_measure_sig(artist, family, artist_sz, base_w);
        let artist_w = if self.np_artist_w_sig == artist_sig {
            self.np_artist_w
        } else {
            let w = r.measure_text_width(artist, family, artist_sz, base_w).ceil();
            self.np_artist_w_sig = artist_sig;
            self.np_artist_w = w;
            w
        };
        let artist_overflow = (artist_w - meta_w + 8.0).max(0.0);
        r.push_rect_clip(meta_x, art_y + 42.0, meta_w, 19.0);
        if artist_overflow > 0.5 {
            let off = ping_pong_offset(self.title_marquee_secs, artist_overflow, 24.0 * s);
            r.draw_text(
                artist,
                meta_x - off,
                art_y + 43.0,
                artist_w + 24.0,
                17.0,
                family,
                artist_sz,
                base_w,
                Rgba::new(1.0, 1.0, 1.0, 0.74),
                TextAlign::Left,
                crisp,
            );
        } else {
            r.draw_text(
                artist,
                meta_x,
                art_y + 43.0,
                meta_w.max(artist_w + 20.0),
                17.0,
                family,
                artist_sz,
                base_w,
                Rgba::new(1.0, 1.0, 1.0, 0.74),
                TextAlign::Left,
                crisp,
            );
        }
        r.pop_rect_clip();
        self.title_has_overflow = title_overflow > 0.5 || artist_overflow > 0.5;

        // Tight, balanced vertical rhythm + optional centered 3-line Liquid Glass Live Lyrics stage!
        let show_lyr = self.has_expanded_lyrics();
        let lyrics_extra_h = if show_lyr { 92.0 * s } else { 0.0 };
        if show_lyr {
            let stage_x = cx + pad_x;
            let stage_y = cy + 112.0 * s;
            let stage_w = (cw - pad_x - pad_r).max(80.0);
            let stage_h = 84.0 * s;
            let panel_tint = self.art.as_ref().map(|a| a.tint).unwrap_or(accent);
            r.draw_liquid_glass_panel(
                stage_x,
                stage_y,
                stage_w,
                stage_h,
                15.0 * s,
                panel_tint,
                self.config.specular_intensity,
            );

            let tx = stage_x + 12.0 * s;
            let tw = (stage_w - 24.0 * s).max(40.0);
            let cur_sz = 13.0 * fscale;
            let sub_sz = 11.0 * fscale;
            let lyr_align = self.lyric_text_align();

            let exp_sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.lyrics.track_key.hash(&mut h);
                self.lyric_line_idx.hash(&mut h);
                self.lyric_is_real.hash(&mut h);
                self.lyric_cur_text.hash(&mut h);
                (tw * 2.0).round().to_bits().hash(&mut h);
                (cur_sz * 10.0).round().to_bits().hash(&mut h);
                family.hash(&mut h);
                lyr_align.hash(&mut h);
                h.finish()
            };
            if self.exp_lyr_sig != exp_sig {
                self.exp_lyr_sig = exp_sig;
                let (prev2_txt, prev_txt, cur_txt, next_txt) = self.resolve_lyric_window();
                let prev2_s = prev2_txt.to_string();
                let prev_s = prev_txt.to_string();
                let cur_s = cur_txt.to_string();
                let next_s = next_txt.to_string();
                if !self.lyric_is_real {
                    let intro_title = if !self.lyric_cur_text.is_empty() {
                        self.lyric_cur_text.clone()
                    } else {
                        self.media.title.trim().to_string()
                    };
                    self.exp_lyr_intro =
                        wrap_lyric_to_block(r, &intro_title, tw, family, cur_sz, 700, lyr_align);
                    self.exp_lyr_prev2 = WrappedBlock::default();
                    self.exp_lyr_prev = WrappedBlock::default();
                    self.exp_lyr_cur = WrappedBlock::default();
                    self.exp_lyr_next = WrappedBlock::default();
                } else {
                    self.exp_lyr_intro = WrappedBlock::default();
                    self.exp_lyr_prev2 =
                        wrap_lyric_to_block(r, &prev2_s, tw, family, sub_sz, 500, lyr_align);
                    self.exp_lyr_prev =
                        wrap_lyric_to_block(r, &prev_s, tw, family, sub_sz, 500, lyr_align);
                    self.exp_lyr_cur =
                        wrap_lyric_to_block(r, &cur_s, tw, family, cur_sz, 700, lyr_align);
                    self.exp_lyr_next =
                        wrap_lyric_to_block(r, &next_s, tw, family, sub_sz, 500, lyr_align);
                }
            }

            let prev_wraps = self.exp_lyr_prev.lines.len() > 1;
            let cur_wraps = self.exp_lyr_cur.lines.len() > 1;
            let next_wraps = self.exp_lyr_next.lines.len() > 1;

            let row_h = 16.5 * s;
            let prev_h = if prev_wraps { 25.5 * s } else { row_h };
            let active_h = if cur_wraps { 29.0 * s } else { 19.0 * s };
            let next_h = if next_wraps { 25.5 * s } else { row_h };
            let exp_gap = if prev_wraps || cur_wraps || next_wraps {
                3.5 * s
            } else {
                5.5 * s
            };
            let total_h = prev_h + active_h + next_h + exp_gap * 2.0;
            let top_y = stage_y + (stage_h - total_h) * 0.5;
            let prev_y = top_y;
            let active_y = prev_y + prev_h + exp_gap;
            let next_y = active_y + active_h + exp_gap;
            let t = self.lyric_anim.clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            let shift = row_h * (1.0 - ease);

            r.push_rect_clip(tx, stage_y + 2.0 * s, tw, (stage_h - 4.0 * s).max(1.0));
            if !self.lyric_is_real {
                draw_wrapped_block(
                    r,
                    &self.exp_lyr_intro,
                    tx,
                    stage_y + 6.0 * s,
                    tw,
                    (stage_h - 12.0 * s).max(20.0),
                    family,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.92),
                    lyr_align,
                    crisp,
                );
            } else {
                if t < 0.999 && !self.exp_lyr_prev2.lines.is_empty() {
                    let a = 0.36 * (1.0 - ease);
                    if a > 0.02 {
                        draw_wrapped_block(
                            r,
                            &self.exp_lyr_prev2,
                            tx,
                            prev_y - row_h + shift,
                            tw,
                            row_h,
                            family,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                }
                if !self.exp_lyr_prev.lines.is_empty() {
                    let a = 0.38 + (0.96 - 0.38) * (1.0 - ease);
                    draw_wrapped_block(
                        r,
                        &self.exp_lyr_prev,
                        tx,
                        prev_y + shift,
                        tw,
                        prev_h,
                        family,
                        500,
                        Rgba::new(1.0, 1.0, 1.0, a),
                        lyr_align,
                        crisp,
                    );
                }
                if !self.exp_lyr_cur.lines.is_empty() {
                    let a = 0.44 + (0.98 - 0.44) * ease;
                    draw_wrapped_block(
                        r,
                        &self.exp_lyr_cur,
                        tx,
                        active_y + shift,
                        tw,
                        active_h,
                        family,
                        700,
                        Rgba::new(1.0, 1.0, 1.0, a),
                        lyr_align,
                        crisp,
                    );
                }
                if !self.exp_lyr_next.lines.is_empty() {
                    let a = 0.44 * ease;
                    if a > 0.02 {
                        draw_wrapped_block(
                            r,
                            &self.exp_lyr_next,
                            tx,
                            next_y + shift,
                            tw,
                            next_h,
                            family,
                            500,
                            Rgba::new(1.0, 1.0, 1.0, a),
                            lyr_align,
                            crisp,
                        );
                    }
                }
            }
            r.pop_rect_clip();

            // Per-song quick lyric sync nudge pill: invisible unless hovering the lyrics box
            // (or showing a tiny saved offset readout when non-zero for an MV!)
            let stage_rect = RectF {
                x: stage_x,
                y: stage_y,
                w: stage_w,
                h: stage_h,
            };
            self.lyrics_stage_rect = Some(stage_rect);
            let song_off = self.current_song_offset();
            let stage_hov = stage_rect.contains(self.mouse_x, self.mouse_y);
            if stage_hov {
                let bh = 18.0;
                let by = stage_y + 5.0;
                let minus_rect = RectF {
                    x: stage_x + stage_w - 86.0,
                    y: by,
                    w: 22.0,
                    h: bh,
                };
                let val_rect = RectF {
                    x: stage_x + stage_w - 62.0,
                    y: by,
                    w: 36.0,
                    h: bh,
                };
                let plus_rect = RectF {
                    x: stage_x + stage_w - 24.0,
                    y: by,
                    w: 20.0,
                    h: bh,
                };
                let m_hov = minus_rect.contains(self.mouse_x, self.mouse_y);
                let v_hov = val_rect.contains(self.mouse_x, self.mouse_y);
                let p_hov = plus_rect.contains(self.mouse_x, self.mouse_y);
                r.draw_glass_pill_btn(
                    minus_rect.x,
                    minus_rect.y,
                    minus_rect.w,
                    minus_rect.h,
                    9.0,
                    m_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "-",
                    minus_rect.x,
                    minus_rect.y,
                    minus_rect.w,
                    minus_rect.h,
                    family,
                    11.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: minus_rect,
                    action: WidgetAction::NudgeSongLyricOffset(-0.5),
                });

                r.draw_glass_pill_btn(
                    val_rect.x,
                    val_rect.y,
                    val_rect.w,
                    val_rect.h,
                    9.0,
                    v_hov,
                    song_off.abs() >= 0.05,
                    accent,
                );
                let off_lbl = if song_off.abs() < 0.05 {
                    "0s".to_string()
                } else {
                    format!("{song_off:+.1}s")
                };
                r.draw_text(
                    &off_lbl,
                    val_rect.x,
                    val_rect.y,
                    val_rect.w,
                    val_rect.h,
                    family,
                    9.5 * fscale,
                    700,
                    if song_off.abs() >= 0.05 {
                        accent
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.82)
                    },
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: val_rect,
                    action: WidgetAction::ResetSongLyricOffset,
                });

                r.draw_glass_pill_btn(
                    plus_rect.x,
                    plus_rect.y,
                    plus_rect.w,
                    plus_rect.h,
                    9.0,
                    p_hov,
                    false,
                    accent,
                );
                r.draw_text(
                    "+",
                    plus_rect.x,
                    plus_rect.y,
                    plus_rect.w,
                    plus_rect.h,
                    family,
                    11.0 * fscale,
                    700,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Center,
                    crisp,
                );
                self.widgets.push(HitItem {
                    rect: plus_rect,
                    action: WidgetAction::NudgeSongLyricOffset(0.5),
                });
            } else if song_off.abs() >= 0.05 {
                let tag_rect = RectF {
                    x: stage_x + stage_w - 44.0,
                    y: stage_y + 5.0,
                    w: 38.0,
                    h: 16.0,
                };
                r.fill_rounded_rect(
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    8.0,
                    Rgba::new(1.0, 1.0, 1.0, 0.12),
                );
                r.draw_text(
                    &format!("{song_off:+.1}s"),
                    tag_rect.x,
                    tag_rect.y,
                    tag_rect.w,
                    tag_rect.h,
                    family,
                    9.0 * fscale,
                    700,
                    accent.with_alpha(0.90),
                    TextAlign::Center,
                    crisp,
                );
            }
        }

        let media_base_h =
            ((194.0 + if show_lyr { 92.0 } else { 0.0 }) * self.config.scale.clamp(0.85, 1.25))
                .min(ch);
        let seek_y = cy + 116.0 * s + lyrics_extra_h;
        let eff_dur = if self.media.duration_secs > 0.0 {
            self.media.duration_secs
        } else if self.has_expanded_lyrics() {
            self.lyrics.duration_secs.unwrap_or(0.0)
        } else {
            0.0
        };
        let mut pos_buf = [0u8; 16];
        let mut dur_buf = [0u8; 16];
        let pos_txt = format_duration_buf(self.display_pos_secs, &mut pos_buf);
        let dur_txt = format_duration_buf(eff_dur, &mut dur_buf);
        r.draw_text(
            pos_txt,
            cx + pad_x,
            seek_y,
            36.0,
            20.0,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.76),
            TextAlign::Left,
            crisp,
        );
        let track_rect = RectF {
            x: cx + pad_x + 42.0,
            y: seek_y,
            w: (cw - pad_x - pad_r - 84.0).max(40.0),
            h: 20.0,
        };
        let pct = if eff_dur > 0.0 {
            (self.display_pos_secs / eff_dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if self.config.progress_style == "wavy" {
            draw_wavy_progress(
                r,
                track_rect,
                pct,
                self.media.is_playing && !self.config.reduce_motion,
                self.wavy_phase,
                accent,
            );
        } else {
            draw_slider(r, track_rect, pct, accent);
        }
        if self.media.has_session && eff_dur > 0.0 {
            self.widgets.push(HitItem {
                rect: track_rect,
                action: WidgetAction::DragSlider {
                    id: SliderId::Seek,
                    min: 0.0,
                    max: self.media.duration_secs as f32,
                },
            });
        }
        r.draw_text(
            dur_txt,
            cx + cw - pad_r - 36.0,
            seek_y,
            36.0,
            20.0,
            family,
            11.0 * fscale,
            600,
            Rgba::new(1.0, 1.0, 1.0, 0.76),
            TextAlign::Right,
            crisp,
        );

        // Bottom controls row: Prev, Play/Pause, Next, EQ, and inline volume (all Liquid Glass!)
        let ctrl_y = cy + 161.0 * s + lyrics_extra_h;
        let prev_rect = RectF {
            x: cx + pad_x,
            y: ctrl_y - 16.0,
            w: 32.0,
            h: 32.0,
        };
        let play_rect = RectF {
            x: cx + pad_x + 40.0,
            y: ctrl_y - 18.0,
            w: 36.0,
            h: 36.0,
        };
        let next_rect = RectF {
            x: cx + pad_x + 84.0,
            y: ctrl_y - 16.0,
            w: 32.0,
            h: 32.0,
        };

        let prev_hov = prev_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            prev_rect.x + 16.0,
            ctrl_y,
            16.0,
            prev_hov,
            false,
            false,
            accent,
        );
        draw_skip_icon(r, prev_rect.x + 16.0, ctrl_y, false, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: prev_rect,
            action: WidgetAction::MediaPrev,
        });

        let play_hov = play_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            play_rect.x + 18.0,
            ctrl_y,
            if play_hov { 19.0 } else { 18.0 },
            play_hov,
            false,
            true,
            accent,
        );
        draw_play_pause_icon(
            r,
            play_rect.x + 18.0,
            ctrl_y,
            self.media.is_playing,
            Rgba::new(1.0, 1.0, 1.0, 0.98),
        );
        self.widgets.push(HitItem {
            rect: play_rect,
            action: WidgetAction::MediaToggle,
        });

        let next_hov = next_rect.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            next_rect.x + 16.0,
            ctrl_y,
            16.0,
            next_hov,
            false,
            false,
            accent,
        );
        draw_skip_icon(r, next_rect.x + 16.0, ctrl_y, true, Rgba::new(1.0, 1.0, 1.0, 0.96));
        self.widgets.push(HitItem {
            rect: next_rect,
            action: WidgetAction::MediaNext,
        });

        draw_visualizer_scaled(
            r,
            cx + pad_x + 128.0,
            ctrl_y,
            1.0,
            self.media.is_playing,
            self.eq_phase,
            &self.config.visualizer_style,
            &self.viz_smooth,
            self.spectrum_beat,
            accent,
        );

        // Inline Volume (Liquid Glass mute button)
        let vol_btn = RectF {
            x: cx + cw - pad_r - 134.0,
            y: ctrl_y - 13.5,
            w: 27.0,
            h: 27.0,
        };
        let vol_hov = vol_btn.contains(self.mouse_x, self.mouse_y);
        r.draw_glass_circle_btn(
            vol_btn.x + 13.5,
            ctrl_y,
            13.5,
            vol_hov,
            self.volume.muted,
            false,
            Rgba::u8(248, 113, 113, 1.0),
        );
        draw_volume_icon(
            r,
            vol_btn.x + 13.5,
            ctrl_y,
            self.volume.muted || self.volume.level == 0,
            Rgba::new(1.0, 1.0, 1.0, 0.96),
        );
        self.widgets.push(HitItem {
            rect: vol_btn,
            action: WidgetAction::ToggleMute,
        });

        let vol_track = RectF {
            x: vol_btn.x + 34.0,
            y: ctrl_y - 10.0,
            w: 100.0,
            h: 20.0,
        };
        let vol_pct = if self.volume.muted {
            0.0
        } else {
            self.volume.level as f32 / 100.0
        };
        draw_slider(r, vol_track, vol_pct, accent);
        self.widgets.push(HitItem {
            rect: vol_track,
            action: WidgetAction::DragSlider {
                id: SliderId::Volume,
                min: 0.0,
                max: 100.0,
            },
        });

        // Inline expandable Audio Output Device Switcher (Speakers / Headphones / Bluetooth)
        let picker_top = cy + media_base_h + 2.0;
        let picker_avail = (cy + ch - 10.0) - picker_top;
        if self.audio_picker_open && picker_avail > 28.0 {
            let picker_w = (cw - pad_x - pad_r).max(80.0);
            r.fill_rounded_rect(
                cx + pad_x,
                picker_top,
                picker_w,
                1.0,
                0.5,
                Rgba::new(1.0, 1.0, 1.0, 0.16),
            );
            r.draw_text(
                &tr.audio_output_title.to_uppercase(),
                cx + pad_x,
                picker_top + 6.0,
                picker_w,
                16.0,
                family,
                10.0 * fscale,
                700,
                Rgba::new(1.0, 1.0, 1.0, 0.56),
                TextAlign::Left,
                crisp,
            );

            let list_y = picker_top + 26.0;
            let list_h = (cy + ch - 10.0 - list_y).max(1.0);
            let row_w = picker_w;
            let row_h = 30.0;
            let row_gap = 4.0;

            let total_h = (self.audio_devices.len().max(1) as f32) * (row_h + row_gap) - row_gap;
            self.picker_max_scroll = (total_h - list_h).max(0.0);
            self.picker_scroll_y = self.picker_scroll_y.clamp(0.0, self.picker_max_scroll);

            r.push_rect_clip(cx + pad_x - 2.0, list_y, row_w + 4.0, list_h);
            if self.audio_devices.is_empty() {
                r.draw_text(
                    tr.audio_no_devices,
                    cx + pad_x,
                    list_y,
                    row_w,
                    row_h,
                    family,
                    11.5 * fscale,
                    base_w,
                    Rgba::new(1.0, 1.0, 1.0, 0.62),
                    TextAlign::Center,
                    crisp,
                );
            } else {
                let mut ry = list_y - self.picker_scroll_y;
                for i in 0..self.audio_devices.len() {
                    let row_rect = RectF {
                        x: cx + pad_x,
                        y: ry,
                        w: row_w,
                        h: row_h,
                    };
                    if row_rect.y + row_rect.h > list_y && row_rect.y < list_y + list_h {
                        let hov = row_rect.contains(self.mouse_x, self.mouse_y);
                        let is_def = self.audio_devices[i].is_default;
                        let is_hp = self.audio_devices[i].is_headphone;
                        r.draw_glass_pill_btn(
                            row_rect.x,
                            row_rect.y,
                            row_rect.w,
                            row_rect.h,
                            10.0,
                            hov,
                            is_def,
                            accent,
                        );
                        let icon_col = if is_def {
                            accent
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.80)
                        };
                        if is_hp {
                            draw_headphone_icon(
                                r,
                                row_rect.x + 15.0,
                                row_rect.y + row_rect.h * 0.5,
                                icon_col,
                            );
                        } else {
                            draw_speaker_output_icon(
                                r,
                                row_rect.x + 15.0,
                                row_rect.y + row_rect.h * 0.5,
                                icon_col,
                            );
                        }
                        r.draw_text(
                            &self.audio_devices[i].name,
                            row_rect.x + 30.0,
                            row_rect.y,
                            (row_rect.w - 56.0).max(40.0),
                            row_rect.h,
                            family,
                            11.5 * fscale,
                            if is_def { 600 } else { base_w },
                            Rgba::new(1.0, 1.0, 1.0, if is_def { 0.98 } else { 0.86 }),
                            TextAlign::Left,
                            crisp,
                        );
                        if is_def {
                            draw_check_icon(
                                r,
                                row_rect.x + row_rect.w - 15.0,
                                row_rect.y + row_rect.h * 0.5,
                                accent,
                            );
                        }
                        self.widgets.push(HitItem {
                            rect: row_rect,
                            action: WidgetAction::SelectAudioDevice(
                                self.audio_devices[i].id.clone(),
                            ),
                        });
                    }
                    ry += row_h + row_gap;
                }
            }
            r.pop_rect_clip();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_studio(
        &mut self,
        r: &mut NativeRenderer,
        cx: f32,
        cy: f32,
        cw: f32,
        ch: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) {
        let pad = 16.0;
        let inner_x = cx + pad;
        let inner_w = cw - pad * 2.0;
        let lang = Lang::from_code(&self.config.language);
        let tr = i18n::tr(lang);
        let pal = self.studio_palette();

        // Top Row: Back + Title + [VI | EN] + Close X
        let back_rect = RectF {
            x: inner_x,
            y: cy + 14.0,
            w: 28.0,
            h: 28.0,
        };
        let back_hov = back_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            back_rect.x + 14.0,
            back_rect.y + 14.0,
            14.0,
            if pal.is_gh {
                if back_hov { pal.control_hover } else { pal.card_bg }
            } else {
                Rgba::new(1.0, 1.0, 1.0, if back_hov { 0.24 } else { 0.12 })
            },
        );
        if pal.is_gh {
            r.draw_circle(back_rect.x + 14.0, back_rect.y + 14.0, 14.0, 1.0, pal.card_border);
        }
        draw_back_icon(r, back_rect.x + 14.0, back_rect.y + 14.0, pal.text_primary);
        self.widgets.push(HitItem {
            rect: back_rect,
            action: WidgetAction::CloseStudio,
        });

        r.draw_text(
            tr.studio_title,
            inner_x + 36.0,
            cy + 14.0,
            inner_w - 190.0,
            28.0,
            family,
            13.5 * fscale,
            700,
            pal.text_primary,
            TextAlign::Left,
            crisp,
        );

        // Compact 1-click language switcher (VI | EN) in Studio header
        let lang_box_w = 78.0;
        let lang_box_h = 24.0;
        let lang_box_x = inner_x + inner_w - 28.0 - 8.0 - lang_box_w;
        let lang_box_y = cy + 16.0;
        r.fill_rounded_rect(
            lang_box_x,
            lang_box_y,
            lang_box_w,
            lang_box_h,
            12.0,
            pal.tab_bar_bg,
        );
        if pal.is_gh {
            r.draw_rounded_rect(lang_box_x, lang_box_y, lang_box_w, lang_box_h, 12.0, 1.0, pal.card_border);
        }
        let lang_items = [("VI", "vi", Lang::Vi), ("EN", "en", Lang::En)];
        let seg_w = (lang_box_w - 4.0) / 2.0;
        for (i, (lbl, code, l)) in lang_items.iter().enumerate() {
            let lr = RectF {
                x: lang_box_x + 2.0 + i as f32 * seg_w,
                y: lang_box_y + 2.0,
                w: seg_w,
                h: lang_box_h - 4.0,
            };
            let active = lang == *l;
            let hov = lr.contains(self.mouse_x, self.mouse_y);
            if active || hov {
                r.fill_rounded_rect(
                    lr.x,
                    lr.y,
                    lr.w,
                    lr.h,
                    10.0,
                    if active {
                        if pal.is_gh {
                            accent.with_alpha(0.20)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.24)
                        }
                    } else {
                        pal.control_hover
                    },
                );
            }
            r.draw_text(
                lbl,
                lr.x,
                lr.y,
                lr.w,
                lr.h,
                family,
                10.5 * fscale,
                if active { 700 } else { 600 },
                if active {
                    accent
                } else {
                    pal.text_secondary
                },
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: lr,
                action: WidgetAction::SetLanguage(code),
            });
        }

        let close_rect = RectF {
            x: inner_x + inner_w - 28.0,
            y: cy + 14.0,
            w: 28.0,
            h: 28.0,
        };
        let close_hov = close_rect.contains(self.mouse_x, self.mouse_y);
        r.fill_circle(
            close_rect.x + 14.0,
            close_rect.y + 14.0,
            14.0,
            if pal.is_gh {
                if close_hov { pal.control_hover } else { pal.card_bg }
            } else {
                Rgba::new(1.0, 1.0, 1.0, if close_hov { 0.24 } else { 0.12 })
            },
        );
        if pal.is_gh {
            r.draw_circle(close_rect.x + 14.0, close_rect.y + 14.0, 14.0, 1.0, pal.card_border);
        }
        draw_close_icon(
            r,
            close_rect.x + 14.0,
            close_rect.y + 14.0,
            pal.text_primary,
        );
        self.widgets.push(HitItem {
            rect: close_rect,
            action: WidgetAction::CollapseAll,
        });

        // Row 2: 3 Clean Tabs (Engine / Glass / Island)
        let nav_y = cy + 50.0;
        let nav_h = 30.0;
        r.fill_rounded_rect(inner_x, nav_y, inner_w, nav_h, 15.0, pal.tab_bar_bg);
        if pal.is_gh {
            r.draw_rounded_rect(inner_x, nav_y, inner_w, nav_h, 15.0, 1.0, pal.card_border);
        }
        let tabs = [
            (StudioTab::Engine, tr.tab_engine),
            (StudioTab::Glass, tr.tab_glass),
            (StudioTab::Island, tr.tab_island),
        ];
        let tab_w = (inner_w - 8.0) / 3.0;
        for (i, (tab, label)) in tabs.iter().enumerate() {
            let tr = RectF {
                x: inner_x + 4.0 + i as f32 * tab_w,
                y: nav_y + 3.0,
                w: tab_w - 2.0,
                h: nav_h - 6.0,
            };
            let active = self.studio_tab == *tab;
            let hov = tr.contains(self.mouse_x, self.mouse_y);
            if active || hov {
                r.fill_rounded_rect(
                    tr.x,
                    tr.y,
                    tr.w,
                    tr.h,
                    12.0,
                    if active {
                        if pal.is_gh {
                            accent.with_alpha(0.20)
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, 0.24)
                        }
                    } else {
                        pal.control_hover
                    },
                );
            }
            if active && pal.is_gh {
                r.draw_rounded_rect(tr.x, tr.y, tr.w, tr.h, 12.0, 1.0, accent.with_alpha(0.65));
            }
            r.draw_text(
                label,
                tr.x,
                tr.y,
                tr.w,
                tr.h,
                family,
                12.0 * fscale,
                600,
                if active {
                    if pal.is_gh { accent } else { pal.text_primary }
                } else {
                    pal.text_secondary
                },
                TextAlign::Center,
                crisp,
            );
            self.widgets.push(HitItem {
                rect: tr,
                action: WidgetAction::SelectTab(*tab),
            });
        }

        // Scrollable content viewport
        let view_y = nav_y + nav_h + 10.0;
        let view_h = (cy + ch - view_y - 12.0).max(60.0);
        r.push_rect_clip(inner_x, view_y, inner_w, view_h);

        let mut y = view_y - self.scroll_y;
        let start_y = y;
        let row_w = inner_w;

        match self.studio_tab {
            StudioTab::Engine => {
                // Hardware Telemetry Strip
                let strip_h = 36.0;
                r.fill_rounded_rect(inner_x, y, row_w, strip_h, 12.0, accent.with_alpha(0.14));
                r.draw_rounded_rect(inner_x, y, row_w, strip_h, 12.0, 1.0, accent.with_alpha(0.32));
                let fps_label = if self.live_fps > 0 {
                    format!("{} FPS", self.live_fps)
                } else {
                    match lang {
                        Lang::Vi => "Nghỉ (0% GPU)".to_string(),
                        Lang::En => "Idle (0% GPU)".to_string(),
                    }
                };
                let hw_txt = format!(
                    "{}Hz · {}  |  RAM: {:.1} MB  |  {}C · {:.0}GB",
                    self.hardware.detected_refresh_hz,
                    fps_label,
                    self.hardware.app_ram_mb,
                    self.hardware.cpu_cores,
                    self.hardware.total_ram_gb,
                );
                r.draw_text(
                    &hw_txt,
                    inner_x + 12.0,
                    y,
                    row_w - 24.0,
                    strip_h,
                    family,
                    11.5 * fscale,
                    600,
                    Rgba::new(1.0, 1.0, 1.0, 0.95),
                    TextAlign::Left,
                    crisp,
                );
                y += strip_h + 8.0;

                // Animation Speed
                let anim_sub = i18n::anim_speed_sub(lang, self.config.animation_speed);
                let anim_val = self.config.animation_speed;
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.anim_speed_title,
                    &anim_sub,
                    SliderId::AnimSpeed,
                    anim_val,
                    0.3,
                    2.0,
                    FieldId::AnimSpeed,
                    "x",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Reduce Motion toggle
                let red = self.config.reduce_motion;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.reduce_motion_title,
                    tr.reduce_motion_sub,
                    red,
                    WidgetAction::ToggleReduceMotion,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Rendering Sharpness
                let sharp = self.config.font_sharpness.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_render_title,
                    tr.font_render_sub,
                    &[
                        (tr.sharp_crisp, sharp == "crisp", WidgetAction::SetFontSharpness("crisp")),
                        (tr.sharp_smooth, sharp == "smooth", WidgetAction::SetFontSharpness("smooth")),
                        (tr.sharp_native, sharp == "native", WidgetAction::SetFontSharpness("native")),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Family (2-row clean card: 4 presets on row 1 + editable font box on row 2)
                let cur_font = self.config.font_family.clone();
                y = self.draw_font_family_card(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_family_title,
                    tr.font_family_sub,
                    &cur_font,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Scale
                let fs_pct = (self.config.font_scale * 100.0).round();
                let fs_sub = i18n::font_scale_sub(lang, fs_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_scale_title,
                    &fs_sub,
                    SliderId::FontScale,
                    fs_pct,
                    85.0,
                    135.0,
                    FieldId::FontScale,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Font Weight
                let fw = self.config.font_weight as f32;
                let fw_sub = i18n::font_weight_sub(lang, self.config.font_weight);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.font_weight_title,
                    &fw_sub,
                    SliderId::FontWeight,
                    fw,
                    400.0,
                    700.0,
                    FieldId::FontWeight,
                    "",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );
            }

            StudioTab::Glass => {
                // 5 Theme & Glass Preset Cards (GH Dimmed flagship + 4 classic Liquid Glass presets)
                let presets = [
                    ("github-dark-dimmed", tr.preset_github_dimmed),
                    ("liquid", tr.preset_liquid),
                    ("crystal", tr.preset_crystal),
                    ("frosted", tr.preset_frosted),
                    ("smoked", tr.preset_smoked),
                ];
                let pw = (row_w - 24.0) / 5.0;
                for (i, (id, lbl)) in presets.iter().enumerate() {
                    let pr = RectF {
                        x: inner_x + i as f32 * (pw + 6.0),
                        y,
                        w: pw,
                        h: 34.0,
                    };
                    let active = self.config.glass_preset == *id;
                    let hov = pr.contains(self.mouse_x, self.mouse_y);
                    r.fill_rounded_rect(
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        12.0,
                        if active {
                            if pal.is_gh {
                                accent.with_alpha(0.20)
                            } else {
                                Rgba::new(1.0, 1.0, 1.0, 0.24)
                            }
                        } else if pal.is_gh {
                            if hov { pal.control_hover } else { pal.card_bg }
                        } else {
                            Rgba::new(1.0, 1.0, 1.0, if hov { 0.16 } else { 0.08 })
                        },
                    );
                    r.draw_rounded_rect(
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        12.0,
                        1.0,
                        if active {
                            if pal.is_gh { accent.with_alpha(0.75) } else { Rgba::new(1.0, 1.0, 1.0, 0.52) }
                        } else {
                            pal.card_border
                        },
                    );
                    r.draw_text(
                        lbl,
                        pr.x,
                        pr.y,
                        pr.w,
                        pr.h,
                        family,
                        11.0 * fscale,
                        if active { 700 } else { 600 },
                        if active {
                            accent
                        } else {
                            pal.text_primary
                        },
                        TextAlign::Center,
                        crisp,
                    );
                    if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                        self.widgets.push(HitItem {
                            rect: pr,
                            action: WidgetAction::SetGlassPreset(id),
                        });
                    }
                }
                y += 42.0;

                let op_pct = (self.config.glass_opacity * 100.0).round();
                let op_sub = i18n::glass_opacity_sub(lang, op_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.glass_opacity_title,
                    &op_sub,
                    SliderId::GlassOpacity,
                    op_pct,
                    20.0,
                    88.0,
                    FieldId::GlassOpacity,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sp_pct = (self.config.specular_intensity * 100.0).round();
                let sp_sub = i18n::specular_sub(lang, sp_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.specular_title,
                    &sp_sub,
                    SliderId::Specular,
                    sp_pct,
                    0.0,
                    100.0,
                    FieldId::Specular,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sh_pct = (self.config.shadow_intensity * 100.0).round();
                let sh_sub = i18n::shadow_sub(lang, sh_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.shadow_title,
                    &sh_sub,
                    SliderId::Shadow,
                    sh_pct,
                    0.0,
                    100.0,
                    FieldId::Shadow,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let amb = self.config.ambient_glow;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ambient_title,
                    tr.ambient_sub,
                    amb,
                    WidgetAction::ToggleAmbientGlow,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Accent Color Row
                let rh = 48.0;
                r.fill_rounded_rect(inner_x, y, row_w, rh, 14.0, pal.card_bg);
                if pal.is_gh {
                    r.draw_rounded_rect(inner_x, y, row_w, rh, 14.0, 1.0, pal.card_border);
                }
                r.draw_text(
                    tr.accent_title,
                    inner_x + 12.0,
                    y + 7.0,
                    180.0,
                    17.0,
                    family,
                    12.0 * fscale,
                    600,
                    pal.text_primary,
                    TextAlign::Left,
                    crisp,
                );
                r.draw_text(
                    tr.accent_sub,
                    inner_x + 12.0,
                    y + 24.0,
                    200.0,
                    16.0,
                    family,
                    11.0 * fscale,
                    base_w,
                    pal.text_secondary,
                    TextAlign::Left,
                    crisp,
                );
                let dots_start = inner_x + row_w - (ACCENT_PALETTE.len() as f32 * 26.0) - 8.0;
                for (i, hex) in ACCENT_PALETTE.iter().enumerate() {
                    let dr = RectF {
                        x: dots_start + i as f32 * 26.0,
                        y: y + 14.0,
                        w: 20.0,
                        h: 20.0,
                    };
                    let col = Rgba::from_hex(hex, 1.0);
                    let active = self.config.accent_color.eq_ignore_ascii_case(hex);
                    r.fill_circle(dr.x + 10.0, dr.y + 10.0, if active { 10.0 } else { 8.5 }, col);
                    if active {
                        r.draw_circle(
                            dr.x + 10.0,
                            dr.y + 10.0,
                            10.0,
                            2.0,
                            Rgba::new(1.0, 1.0, 1.0, 0.95),
                        );
                    }
                    if dr.y + dr.h > view_y && dr.y < view_y + view_h {
                        self.widgets.push(HitItem {
                            rect: dr,
                            action: WidgetAction::SetAccent(hex),
                        });
                    }
                }
                y += rh + 8.0;

                // Island Shape: Floating Pill vs. Top-Edge Flush Notch
                let shape = self.config.island_shape.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.island_shape_title,
                    tr.island_shape_sub,
                    &[
                        (
                            tr.shape_pill,
                            shape != "notch",
                            WidgetAction::SetIslandShape("pill"),
                        ),
                        (
                            tr.shape_notch,
                            shape == "notch",
                            WidgetAction::SetIslandShape("notch"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Audio Visualizer: Live WASAPI 5-Band Bars | Beat Pulse Orb | Classic
                let viz = self.config.visualizer_style.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.viz_style_title,
                    tr.viz_style_sub,
                    &[
                        (
                            tr.viz_bars,
                            viz != "pulse" && viz != "classic",
                            WidgetAction::SetVisualizerStyle("bars"),
                        ),
                        (
                            tr.viz_pulse,
                            viz == "pulse",
                            WidgetAction::SetVisualizerStyle("pulse"),
                        ),
                        (
                            tr.viz_classic,
                            viz == "classic",
                            WidgetAction::SetVisualizerStyle("classic"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Progress Bar Style: Animated Wavy vs. Sleek Slim
                let prog = self.config.progress_style.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.progress_style_title,
                    tr.progress_style_sub,
                    &[
                        (
                            tr.prog_wavy,
                            prog != "slim",
                            WidgetAction::SetProgressStyle("wavy"),
                        ),
                        (
                            tr.prog_slim,
                            prog == "slim",
                            WidgetAction::SetProgressStyle("slim"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );
            }

            StudioTab::Island => {
                let pos = self.config.dock_position.clone();
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.align_title,
                    tr.align_sub,
                    &[
                        (
                            tr.align_taskbar,
                            pos == "taskbar-left",
                            WidgetAction::SetDockPosition("taskbar-left"),
                        ),
                        (
                            tr.align_center,
                            pos == "top-center",
                            WidgetAction::SetDockPosition("top-center"),
                        ),
                        (
                            tr.align_left,
                            pos == "top-left",
                            WidgetAction::SetDockPosition("top-left"),
                        ),
                        (
                            tr.align_right,
                            pos == "top-right",
                            WidgetAction::SetDockPosition("top-right"),
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let hover_open = self.config.hover_to_open;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.hover_open_title,
                    tr.hover_open_sub,
                    hover_open,
                    WidgetAction::ToggleHoverOpen,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if hover_open {
                    let hd = self.config.hover_open_delay_ms as f32;
                    let hd_sub = i18n::hover_delay_sub(lang, self.config.hover_open_delay_ms);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.hover_delay_title,
                        &hd_sub,
                        SliderId::HoverDelay,
                        hd,
                        0.0,
                        800.0,
                        FieldId::HoverDelay,
                        "ms",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let inst = self.config.instant_collapse;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.instant_collapse_title,
                    tr.instant_collapse_sub,
                    inst,
                    WidgetAction::ToggleInstantCollapse,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if !inst {
                    let ac = self.config.auto_collapse_ms as f32;
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.auto_collapse_title,
                        if self.config.auto_collapse_ms == 0 {
                            tr.auto_collapse_manual
                        } else {
                            tr.auto_collapse_sub
                        },
                        SliderId::AutoCollapse,
                        ac,
                        0.0,
                        6000.0,
                        FieldId::AutoCollapse,
                        "ms",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let sc_pct = (self.config.scale * 100.0).round();
                let sc_sub = i18n::island_scale_sub(lang, sc_pct);
                y = self.draw_slider_num_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.scale_title,
                    &sc_sub,
                    SliderId::IslandScale,
                    sc_pct,
                    85.0,
                    125.0,
                    FieldId::IslandScale,
                    "%",
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Live Synced Lyrics + optional Icon row
                let lyrics_on = self.config.show_lyrics;
                let lyrics_icon = self.config.lyrics_show_icon;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.lyrics_title,
                    tr.lyrics_sub,
                    &[
                        (tr.lyrics_icon, lyrics_icon, WidgetAction::ToggleLyricsIcon),
                        (
                            if lyrics_on { tr.clock_shown } else { tr.clock_hidden },
                            lyrics_on,
                            WidgetAction::ToggleLyrics,
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Web Browsing Mode: auto-ignore short social/feed videos (TikTok, Facebook, Threads, Shorts)
                let web_browse = self.config.web_browsing_mode;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.web_browse_title,
                    tr.web_browse_sub,
                    &[(
                        if web_browse {
                            tr.web_browse_on
                        } else {
                            tr.web_browse_off
                        },
                        web_browse,
                        WidgetAction::ToggleWebBrowsingMode,
                    )],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if lyrics_on {
                    let idle_lines = self.config.lyrics_idle_lines.clamp(1, 3);
                    let dyn_w = self.config.lyrics_dynamic_width;
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_style_title,
                        tr.lyrics_style_sub,
                        &[
                            ("1", idle_lines == 1, WidgetAction::SetLyricsIdleLines(1)),
                            ("2", idle_lines == 2, WidgetAction::SetLyricsIdleLines(2)),
                            ("3", idle_lines == 3, WidgetAction::SetLyricsIdleLines(3)),
                            (
                                if dyn_w {
                                    tr.lyrics_width_dyn
                                } else {
                                    tr.lyrics_width_fixed
                                },
                                dyn_w,
                                WidgetAction::ToggleLyricsDynamicWidth,
                            ),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // 1-line transition style selector (ONLY shown & applied for 1-line mode; 2-3 lines use default!)
                    if idle_lines == 1 {
                        let lt = self.config.lyrics_transition.clone();
                        y = self.draw_pills_row(
                            r,
                            inner_x,
                            y,
                            row_w,
                            view_y,
                            view_h,
                            tr.lyrics_trans_title,
                            tr.lyrics_trans_sub,
                            &[
                                (
                                    tr.trans_fade,
                                    lt == "fade" || lt == "wipe",
                                    WidgetAction::SetLyricsTransition("fade"),
                                ),
                                (
                                    tr.trans_slide,
                                    lt == "slide",
                                    WidgetAction::SetLyricsTransition("slide"),
                                ),
                                (
                                    tr.trans_karaoke,
                                    lt == "karaoke",
                                    WidgetAction::SetLyricsTransition("karaoke"),
                                ),
                                (
                                    tr.trans_none,
                                    lt == "none",
                                    WidgetAction::SetLyricsTransition("none"),
                                ),
                            ],
                            accent,
                            family,
                            fscale,
                            base_w,
                            crisp,
                        );
                    }

                    // Lyric text alignment selector (Left | Center | Right)
                    let la = self.config.lyrics_align.clone();
                    y = self.draw_pills_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_align_title,
                        tr.lyrics_align_sub,
                        &[
                            (
                                tr.lyrics_align_left,
                                la == "left",
                                WidgetAction::SetLyricsAlign("left"),
                            ),
                            (
                                tr.lyrics_align_center,
                                la != "left" && la != "right",
                                WidgetAction::SetLyricsAlign("center"),
                            ),
                            (
                                tr.lyrics_align_right,
                                la == "right",
                                WidgetAction::SetLyricsAlign("right"),
                            ),
                        ],
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // Lyric transition speed slider + exact numeric input
                    let lspd = self.config.lyrics_transition_speed.clamp(0.3, 2.5);
                    let lspd_sub = i18n::lyrics_speed_sub(lang, lspd);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_speed_title,
                        &lspd_sub,
                        SliderId::LyricsTransSpeed,
                        lspd,
                        0.3,
                        2.5,
                        FieldId::LyricsTransSpeed,
                        "x",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                    // Lyric sync offset fine-tuner (slider -5.0s .. +5.0s, direct input -60s .. +60s)
                    let loff = self.config.lyrics_offset_secs.clamp(-60.0, 60.0);
                    let loff_sub = i18n::lyrics_offset_sub(lang, loff);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_offset_title,
                        &loff_sub,
                        SliderId::LyricsOffset,
                        loff,
                        -5.0,
                        5.0,
                        FieldId::LyricsOffset,
                        "s",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );

                    // Auto Wired vs. Bluetooth Lyrics Offset
                    let auto_bt = self.config.auto_bt_lyrics_offset;
                    y = self.draw_toggle_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.lyrics_bt_auto_title,
                        tr.lyrics_bt_auto_sub,
                        auto_bt,
                        WidgetAction::ToggleAutoBtLyricsOffset,
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                    if auto_bt {
                        let btoff = self.config.lyrics_bt_offset_secs.clamp(-60.0, 60.0);
                        let btoff_sub = i18n::lyrics_offset_sub(lang, btoff);
                        y = self.draw_slider_num_row(
                            r,
                            inner_x,
                            y,
                            row_w,
                            view_y,
                            view_h,
                            tr.lyrics_bt_offset_title,
                            &btoff_sub,
                            SliderId::LyricsBtOffset,
                            btoff,
                            -5.0,
                            5.0,
                            FieldId::LyricsBtOffset,
                            "s",
                            accent,
                            family,
                            fscale,
                            base_w,
                            crisp,
                        );
                    }
                }

                // Clock + 24h row
                let show_clk = self.config.show_clock;
                let c24 = self.config.clock_24h;
                y = self.draw_pills_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.clock_title,
                    tr.clock_sub,
                    &[
                        (
                            if c24 { "24h" } else { "12h" },
                            c24,
                            WidgetAction::ToggleClock24h,
                        ),
                        (
                            if show_clk { tr.clock_shown } else { tr.clock_hidden },
                            show_clk,
                            WidgetAction::ToggleClock,
                        ),
                    ],
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sys_on = self.config.show_sys_stats;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.sys_stats_title,
                    tr.sys_stats_sub,
                    sys_on,
                    WidgetAction::ToggleSysStats,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let bat_on = self.config.show_battery;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.battery_title,
                    tr.battery_sub,
                    bat_on,
                    WidgetAction::ToggleBattery,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let priv_on = self.config.show_privacy_dots;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.privacy_dots_title,
                    tr.privacy_dots_sub,
                    priv_on,
                    WidgetAction::TogglePrivacyDots,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let dnd_on = self.config.dnd_mode;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.dnd_title,
                    tr.dnd_sub,
                    dnd_on,
                    WidgetAction::ToggleDnd,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let clip_prev_on = self.config.show_clipboard_preview;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.clip_preview_title,
                    tr.clip_preview_sub,
                    clip_prev_on,
                    WidgetAction::ToggleClipPreview,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.clip_translation_title,
                    tr.clip_translation_sub,
                    self.config.online_clip_translation,
                    WidgetAction::ToggleOnlineClipTranslation,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let live_act_on = self.config.show_live_activities;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.live_act_title,
                    tr.live_act_sub,
                    live_act_on,
                    WidgetAction::ToggleLiveActivities,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let notif_on = self.config.show_notifications;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.notif_title,
                    tr.notif_sub,
                    notif_on,
                    WidgetAction::ToggleNotifications,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                if notif_on {
                    let secs = ((self.config.notif_duration_ms + 500) / 1000).clamp(2, 15);
                    let nd_sub = i18n::notif_duration_sub(lang, secs);
                    y = self.draw_slider_num_row(
                        r,
                        inner_x,
                        y,
                        row_w,
                        view_y,
                        view_h,
                        tr.notif_duration_title,
                        &nd_sub,
                        SliderId::NotifDuration,
                        secs as f32,
                        2.0,
                        15.0,
                        FieldId::NotifDuration,
                        "s",
                        accent,
                        family,
                        fscale,
                        base_w,
                        crisp,
                    );
                }

                let fs_hide = self.config.fullscreen_auto_hide;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.fullscreen_hide_title,
                    tr.fullscreen_hide_sub,
                    fs_hide,
                    WidgetAction::ToggleFullscreenHide,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let ctrl_pass = self.config.ctrl_click_through;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ctrl_pass_title,
                    tr.ctrl_pass_sub,
                    ctrl_pass,
                    WidgetAction::ToggleCtrlClickThrough,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let auto_hide_edge = self.config.auto_hide_edge;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.auto_hide_edge_title,
                    tr.auto_hide_edge_sub,
                    auto_hide_edge,
                    WidgetAction::ToggleAutoHideEdge,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let magnetic_snap = self.config.magnetic_snap;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.magnetic_snap_title,
                    tr.magnetic_snap_sub,
                    magnetic_snap,
                    WidgetAction::ToggleMagneticSnap,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let sys_huds = self.config.show_system_huds;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.sys_huds_title,
                    tr.sys_huds_sub,
                    sys_huds,
                    WidgetAction::ToggleSystemHuds,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let ghost_on = self.config.ghost_mode;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.ghost_mode_title,
                    tr.ghost_mode_sub,
                    ghost_on,
                    WidgetAction::ToggleGhostMode,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                let startup_on = self.config.start_with_windows;
                y = self.draw_toggle_row(
                    r,
                    inner_x,
                    y,
                    row_w,
                    view_y,
                    view_h,
                    tr.startup_title,
                    tr.startup_sub,
                    startup_on,
                    WidgetAction::ToggleStartWithWindows,
                    accent,
                    family,
                    fscale,
                    base_w,
                    crisp,
                );

                // Reset row
                let rrow_h = 46.0;
                r.fill_rounded_rect(inner_x, y, row_w, rrow_h, 14.0, pal.card_bg);
                if pal.is_gh {
                    r.draw_rounded_rect(inner_x, y, row_w, rrow_h, 14.0, 1.0, pal.card_border);
                }
                r.draw_text(
                    tr.reset_title,
                    inner_x + 12.0,
                    y + 7.0,
                    240.0,
                    17.0,
                    family,
                    12.0 * fscale,
                    600,
                    pal.text_primary,
                    TextAlign::Left,
                    crisp,
                );
                r.draw_text(
                    tr.reset_sub,
                    inner_x + 12.0,
                    y + 23.0,
                    280.0,
                    16.0,
                    family,
                    11.0 * fscale,
                    base_w,
                    pal.text_secondary,
                    TextAlign::Left,
                    crisp,
                );
                let reset_btn = RectF {
                    x: inner_x + row_w - 76.0,
                    y: y + 10.0,
                    w: 66.0,
                    h: 26.0,
                };
                let rhov = reset_btn.contains(self.mouse_x, self.mouse_y);
                r.fill_rounded_rect(
                    reset_btn.x,
                    reset_btn.y,
                    reset_btn.w,
                    reset_btn.h,
                    10.0,
                    Rgba::u8(248, 113, 113, if rhov { 0.34 } else { 0.22 }),
                );
                r.draw_text(
                    tr.reset_btn,
                    reset_btn.x,
                    reset_btn.y,
                    reset_btn.w,
                    reset_btn.h,
                    family,
                    11.5 * fscale,
                    700,
                    Rgba::u8(254, 202, 202, 1.0),
                    TextAlign::Center,
                    crisp,
                );
                if reset_btn.y + reset_btn.h > view_y && reset_btn.y < view_y + view_h {
                    self.widgets.push(HitItem {
                        rect: reset_btn,
                        action: WidgetAction::ResetConfig,
                    });
                }
                y += rrow_h + 6.0;
            }
        }

        let content_h = y - start_y;
        self.max_scroll = (content_h - view_h).max(0.0);
        if self.scroll_y > self.max_scroll {
            self.scroll_y = self.max_scroll;
        }

        r.pop_rect_clip();
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pills_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        pills: &[(&str, bool, WidgetAction)],
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        let pal = self.studio_palette();
        r.fill_rounded_rect(x, y, w, h, 14.0, pal.card_bg);
        if pal.is_gh {
            r.draw_rounded_rect(x, y, w, h, 14.0, 1.0, pal.card_border);
        }

        // Measure total pills width first so they NEVER wrap!
        let mut widths = [0.0f32; 8];
        let mut total_pw = 0.0f32;
        for (i, (lbl, _, _)) in pills.iter().take(widths.len()).enumerate() {
            let pw = (r.measure_text_width(lbl, family, 11.0 * fscale, 600) + 18.0).max(40.0);
            widths[i] = pw;
            total_pw += pw;
        }
        total_pw += (pills.len().min(widths.len()).saturating_sub(1) as f32) * 5.0;

        let label_w = (w - total_pw - 26.0).max(110.0);
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            label_w,
            17.0,
            family,
            12.0 * fscale,
            600,
            pal.text_primary,
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            label_w,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            pal.text_secondary,
            TextAlign::Left,
            crisp,
        );

        let mut px = x + w - 10.0 - total_pw;
        for (i, (lbl, active, act)) in pills.iter().enumerate() {
            let pw = widths[i];
            let pr = RectF {
                x: px,
                y: y + 12.0,
                w: pw,
                h: 24.0,
            };
            let hov = pr.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                12.0,
                if *active {
                    if pal.is_gh {
                        accent.with_alpha(0.20)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.24)
                    }
                } else if hov {
                    pal.control_hover
                } else {
                    pal.control_bg
                },
            );
            if *active {
                r.draw_rounded_rect(
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    12.0,
                    1.0,
                    if pal.is_gh {
                        accent.with_alpha(0.68)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.48)
                    },
                );
            } else if pal.is_gh {
                r.draw_rounded_rect(pr.x, pr.y, pr.w, pr.h, 12.0, 1.0, pal.card_border);
            }
            r.draw_text(
                lbl,
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                family,
                11.0 * fscale,
                if *active { 700 } else { 600 },
                if *active {
                    accent
                } else {
                    pal.text_primary
                },
                TextAlign::Center,
                crisp,
            );
            if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                self.widgets.push(HitItem {
                    rect: pr,
                    action: act.clone(),
                });
            }
            px += pw + 5.0;
        }
        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_font_family_card(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        cur_font: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        let pal = self.studio_palette();
        r.fill_rounded_rect(x, y, w, h, 14.0, pal.card_bg);
        if pal.is_gh {
            r.draw_rounded_rect(x, y, w, h, 14.0, 1.0, pal.card_border);
        }

        // 3 clean presets rendered in their own font: native Segoe Var + embedded Inter & Plus Jakarta Sans (SIL OFL)
        let presets = [
            ("Segoe Var", "Segoe UI Variable Text"),
            ("Inter", "Inter"),
            ("Jakarta", "Plus Jakarta Sans"),
        ];
        let mut widths = [0.0f32; 3];
        let mut total = 0.0f32;
        for (i, (lbl, font_id)) in presets.iter().enumerate() {
            widths[i] = (r.measure_text_width(lbl, font_id, 11.5 * fscale, 600) + 20.0).max(56.0);
            total += widths[i];
        }
        total += 10.0;

        let label_w = (w - total - 26.0).max(120.0);
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            label_w,
            17.0,
            family,
            12.0 * fscale,
            600,
            pal.text_primary,
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            label_w,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            pal.text_secondary,
            TextAlign::Left,
            crisp,
        );

        let mut px = x + w - 10.0 - total;
        for (i, (lbl, font_id)) in presets.iter().enumerate() {
            let pr = RectF {
                x: px,
                y: y + 12.0,
                w: widths[i],
                h: 24.0,
            };
            let active = cur_font.eq_ignore_ascii_case(font_id);
            let hov = pr.contains(self.mouse_x, self.mouse_y);
            r.fill_rounded_rect(
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                12.0,
                if active {
                    if pal.is_gh {
                        accent.with_alpha(0.20)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.24)
                    }
                } else if hov {
                    pal.control_hover
                } else {
                    pal.control_bg
                },
            );
            if active {
                r.draw_rounded_rect(
                    pr.x,
                    pr.y,
                    pr.w,
                    pr.h,
                    12.0,
                    1.0,
                    if pal.is_gh {
                        accent.with_alpha(0.68)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, 0.48)
                    },
                );
            } else if pal.is_gh {
                r.draw_rounded_rect(pr.x, pr.y, pr.w, pr.h, 12.0, 1.0, pal.card_border);
            }
            r.draw_text(
                lbl,
                pr.x,
                pr.y,
                pr.w,
                pr.h,
                font_id,
                11.5 * fscale,
                if active { 700 } else { 600 },
                if active {
                    accent
                } else {
                    pal.text_primary
                },
                TextAlign::Center,
                crisp,
            );
            if pr.y + pr.h > view_y && pr.y < view_y + view_h {
                self.widgets.push(HitItem {
                    rect: pr,
                    action: WidgetAction::SetFontFamily(font_id),
                });
            }
            px += widths[i] + 5.0;
        }

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_slider_num_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        slider_id: SliderId,
        val: f32,
        min: f32,
        max: f32,
        field: FieldId,
        unit: &str,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        let pal = self.studio_palette();
        r.fill_rounded_rect(x, y, w, h, 14.0, pal.card_bg);
        if pal.is_gh {
            r.draw_rounded_rect(x, y, w, h, 14.0, 1.0, pal.card_border);
        }
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            w - 208.0,
            17.0,
            family,
            12.0 * fscale,
            600,
            pal.text_primary,
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            w - 208.0,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            pal.text_secondary,
            TextAlign::Left,
            crisp,
        );

        let track = RectF {
            x: x + w - 194.0,
            y: y + 14.0,
            w: 106.0,
            h: 20.0,
        };
        let ratio = ((val - min) / (max - min).max(0.001)).clamp(0.0, 1.0);
        draw_slider(r, track, ratio, accent);
        if track.y + track.h > view_y && track.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect: track,
                action: WidgetAction::DragSlider {
                    id: slider_id,
                    min,
                    max,
                },
            });
        }

        self.draw_field_box(
            r,
            RectF {
                x: x + w - 80.0,
                y: y + 11.0,
                w: 70.0,
                h: 26.0,
            },
            field,
            unit,
            view_y,
            view_h,
            accent,
            family,
            fscale,
            crisp,
        );

        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_toggle_row(
        &mut self,
        r: &mut NativeRenderer,
        x: f32,
        y: f32,
        w: f32,
        view_y: f32,
        view_h: f32,
        title: &str,
        sub: &str,
        on: bool,
        action: WidgetAction,
        accent: Rgba,
        family: &str,
        fscale: f32,
        base_w: u16,
        crisp: bool,
    ) -> f32 {
        let h = 48.0;
        if y + h <= view_y || y >= view_y + view_h {
            return y + h + 8.0;
        }
        let pal = self.studio_palette();
        r.fill_rounded_rect(x, y, w, h, 14.0, pal.card_bg);
        if pal.is_gh {
            r.draw_rounded_rect(x, y, w, h, 14.0, 1.0, pal.card_border);
        }
        r.draw_text(
            title,
            x + 12.0,
            y + 7.0,
            w - 68.0,
            17.0,
            family,
            12.0 * fscale,
            600,
            pal.text_primary,
            TextAlign::Left,
            crisp,
        );
        r.draw_text(
            sub,
            x + 12.0,
            y + 24.0,
            w - 68.0,
            16.0,
            family,
            11.0 * fscale,
            base_w,
            pal.text_secondary,
            TextAlign::Left,
            crisp,
        );

        let sw = RectF {
            x: x + w - 50.0,
            y: y + 13.0,
            w: 38.0,
            h: 22.0,
        };
        r.fill_rounded_rect(
            sw.x,
            sw.y,
            sw.w,
            sw.h,
            11.0,
            if on {
                accent
            } else {
                pal.toggle_off
            },
        );
        let knob_x = if on { sw.x + 27.0 } else { sw.x + 11.0 };
        r.fill_circle(knob_x, sw.y + 11.0, 8.5, Rgba::new(1.0, 1.0, 1.0, 0.98));

        if sw.y + sw.h > view_y && sw.y < view_y + view_h {
            self.widgets.push(HitItem { rect: sw, action });
        }
        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_field_box(
        &mut self,
        r: &mut NativeRenderer,
        rect: RectF,
        field: FieldId,
        unit: &str,
        view_y: f32,
        view_h: f32,
        accent: Rgba,
        family: &str,
        fscale: f32,
        crisp: bool,
    ) {
        let focused = self.focused_field == Some(field);
        let hov = rect.contains(self.mouse_x, self.mouse_y);
        let pal = self.studio_palette();
        r.fill_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            8.0,
            if focused {
                accent.with_alpha(0.18)
            } else if hov {
                pal.control_hover
            } else {
                pal.control_bg
            },
        );
        if focused && self.edit_select_all && !self.edit_buffer.is_empty() {
            r.fill_rounded_rect(
                rect.x + 2.0,
                rect.y + 2.0,
                rect.w - 4.0,
                rect.h - 4.0,
                6.0,
                accent.with_alpha(0.28),
            );
        }
        r.draw_rounded_rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            8.0,
            1.0,
            if focused {
                accent.with_alpha(0.9)
            } else {
                pal.card_border
            },
        );

        let text = if focused {
            if self.caret_on && !self.edit_select_all {
                format!("{}|", self.edit_buffer)
            } else {
                self.edit_buffer.clone()
            }
        } else {
            self.read_field_text(field)
        };

        let unit_w = if unit.is_empty() { 0.0 } else { 20.0 };
        r.draw_text(
            &text,
            rect.x + 8.0,
            rect.y,
            (rect.w - 16.0 - unit_w).max(10.0),
            rect.h,
            family,
            12.0 * fscale,
            600,
            pal.text_primary,
            TextAlign::Right,
            crisp,
        );
        if !unit.is_empty() {
            r.draw_text(
                unit,
                rect.x + rect.w - unit_w - 6.0,
                rect.y,
                unit_w,
                rect.h,
                family,
                10.5 * fscale,
                600,
                pal.text_secondary,
                TextAlign::Right,
                crisp,
            );
        }

        if rect.y + rect.h > view_y && rect.y < view_y + view_h {
            self.widgets.push(HitItem {
                rect,
                action: WidgetAction::FocusField(field),
            });
        }
    }
}

fn draw_slider(r: &NativeRenderer, rect: RectF, ratio: f32, accent: Rgba) {
    let mid_y = rect.y + rect.h * 0.5;
    let rail_h = 5.0;
    r.fill_rounded_rect(
        rect.x,
        mid_y - rail_h * 0.5,
        rect.w,
        rail_h,
        2.5,
        Rgba::new(1.0, 1.0, 1.0, 0.22),
    );
    let fill_w = (rect.w * ratio.clamp(0.0, 1.0)).max(0.0);
    if fill_w > 1.0 {
        r.fill_rounded_rect(rect.x, mid_y - rail_h * 0.5, fill_w, rail_h, 2.5, accent);
    }
    let thumb_x = rect.x + fill_w;
    r.fill_circle(thumb_x, mid_y, 6.2, Rgba::new(1.0, 1.0, 1.0, 0.98));
}

fn draw_wavy_progress(
    r: &NativeRenderer,
    rect: RectF,
    ratio: f32,
    playing: bool,
    phase: f32,
    accent: Rgba,
) {
    let mid_y = rect.y + rect.h * 0.5;
    let rail_h = 4.4;
    let fill_w = (rect.w * ratio.clamp(0.0, 1.0)).max(0.0);
    // Unplayed flat rail on right
    let rem_x = rect.x + fill_w;
    let rem_w = (rect.w - fill_w).max(0.0);
    if rem_w > 1.0 {
        r.fill_rounded_rect(
            rem_x,
            mid_y - rail_h * 0.5,
            rem_w,
            rail_h,
            2.2,
            Rgba::new(1.0, 1.0, 1.0, 0.22),
        );
    }
    // Animated smooth sinusoidal squiggle along the played portion while playing; flattens when paused!
    if fill_w > 2.0 {
        if playing {
            let amp = 2.6f32;
            let freq = 0.28f32;
            let step = 3.0f32;
            let mut pts = [(0.0f32, 0.0f32); 180];
            let mut n = 0usize;
            let end_x = rect.x + fill_w;
            let mut x = rect.x;
            loop {
                let env = ((x - rect.x) / 8.0)
                    .min((end_x - x) / 8.0)
                    .clamp(0.0, 1.0);
                let py = mid_y + (x * freq - phase).sin() * amp * env;
                pts[n] = (x, py);
                n += 1;
                if x >= end_x || n >= pts.len() {
                    break;
                }
                x = (x + step).min(end_x);
            }
            r.draw_polyline(&pts[..n], 2.8, accent);
        } else {
            r.fill_rounded_rect(rect.x, mid_y - rail_h * 0.5, fill_w, rail_h, 2.2, accent);
        }
    }
    let thumb_x = rect.x + fill_w;
    r.fill_circle(thumb_x, mid_y, 5.8, Rgba::new(1.0, 1.0, 1.0, 0.98));
}

#[allow(clippy::too_many_arguments)]
fn draw_visualizer_scaled(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    scale: f32,
    playing: bool,
    phase: f32,
    style: &str,
    bars: &[f32; 4],
    beat: f32,
    accent: Rgba,
) {
    if style == "pulse" {
        let cx = x + 8.5 * scale;
        let energy = if playing {
            if beat > 0.015 {
                beat.clamp(0.0, 1.0)
            } else {
                (phase * 1.1).sin() * 0.35 + 0.5
            }
        } else {
            0.12
        };
        let outer = (5.0 + energy * 4.5) * scale;
        let core = (3.0 + energy * 2.2) * scale;
        r.fill_circle(cx, mid_y, outer, accent.with_alpha(0.24 + energy * 0.25));
        r.fill_circle(cx, mid_y, core, accent.with_alpha(if playing { 0.98 } else { 0.60 }));
        return;
    }
    // Centered Apple-style 4-bar waveform (tall, symmetric, zero 4<->5 bar jitter!)
    let max_h = 15.5 * scale;
    let bar_w = 2.4 * scale;
    let step = 4.5 * scale;
    for (i, &lvl) in bars.iter().enumerate() {
        let level = if playing {
            lvl.clamp(0.28, 1.0)
        } else {
            0.30
        };
        let bh = max_h * level;
        r.fill_rounded_rect(
            x + i as f32 * step,
            mid_y - bh * 0.5,
            bar_w,
            bh,
            bar_w * 0.5,
            accent.with_alpha(if playing { 0.96 } else { 0.65 }),
        );
    }
}

fn draw_lock_icon(r: &NativeRenderer, cx: f32, cy: f32, locked: bool, color: Rgba) {
    // Crisp padlock body
    r.fill_rounded_rect(cx - 4.6, cy - 0.6, 9.2, 6.6, 1.8, color);
    // Shackle arch (closed when locked, lifted slightly right when unlocked)
    let sh_y = if locked { cy - 0.6 } else { cy - 2.2 };
    r.draw_line(cx - 2.6, cy - 0.6, cx - 2.6, cy - 3.6, 1.45, color);
    r.draw_line(cx - 2.6, cy - 3.6, cx - 1.2, cy - 5.2, 1.45, color);
    r.draw_line(cx - 1.2, cy - 5.2, cx + 1.2, cy - 5.2, 1.45, color);
    r.draw_line(cx + 1.2, cy - 5.2, cx + 2.6, cy - 3.6, 1.45, color);
    r.draw_line(cx + 2.6, cy - 3.6, cx + 2.6, sh_y, 1.45, color);
}

fn draw_folder_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_rounded_rect(cx - 5.5, cy - 3.2, 11.0, 7.6, 1.8, 1.35, color);
    r.draw_line(cx - 5.0, cy - 4.4, cx - 1.2, cy - 4.4, 1.4, color);
    r.draw_line(cx - 1.2, cy - 4.4, cx + 0.2, cy - 3.2, 1.4, color);
}

fn draw_drag_handle_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    for dy in [-3.2f32, 0.0, 3.2] {
        r.fill_circle(cx - 1.8, cy + dy, 1.0, color);
        r.fill_circle(cx + 1.8, cy + dy, 1.0, color);
    }
}

fn draw_music_icon(r: &NativeRenderer, cx: f32, cy: f32, s: f32, color: Rgba) {
    r.fill_circle(cx - s * 0.35, cy + s * 0.45, s * 0.28, color);
    r.fill_circle(cx + s * 0.45, cy + s * 0.30, s * 0.28, color);
    r.draw_line(
        cx - s * 0.12,
        cy + s * 0.4,
        cx - s * 0.12,
        cy - s * 0.55,
        1.6,
        color,
    );
    r.draw_line(
        cx + s * 0.68,
        cy + s * 0.25,
        cx + s * 0.68,
        cy - s * 0.70,
        1.6,
        color,
    );
    r.draw_line(
        cx - s * 0.12,
        cy - s * 0.55,
        cx + s * 0.68,
        cy - s * 0.70,
        2.0,
        color,
    );
}

fn draw_play_pause_icon(r: &NativeRenderer, cx: f32, cy: f32, playing: bool, color: Rgba) {
    if playing {
        r.fill_rounded_rect(cx - 5.0, cy - 6.0, 3.4, 12.0, 1.2, color);
        r.fill_rounded_rect(cx + 1.6, cy - 6.0, 3.4, 12.0, 1.2, color);
    } else {
        r.fill_triangle((cx - 4.0, cy - 6.5), (cx - 4.0, cy + 6.5), (cx + 6.5, cy), color);
    }
}

fn draw_skip_icon(r: &NativeRenderer, cx: f32, cy: f32, forward: bool, color: Rgba) {
    if forward {
        r.fill_triangle((cx - 5.5, cy - 5.0), (cx - 5.5, cy + 5.0), (cx + 2.5, cy), color);
        r.fill_rounded_rect(cx + 3.2, cy - 5.0, 2.2, 10.0, 1.0, color);
    } else {
        r.fill_rounded_rect(cx - 5.4, cy - 5.0, 2.2, 10.0, 1.0, color);
        r.fill_triangle((cx + 5.5, cy - 5.0), (cx + 5.5, cy + 5.0), (cx - 2.5, cy), color);
    }
}

fn draw_volume_icon(r: &NativeRenderer, cx: f32, cy: f32, muted: bool, color: Rgba) {
    r.fill_rounded_rect(cx - 6.0, cy - 2.5, 3.5, 5.0, 1.0, color);
    r.fill_triangle((cx - 3.0, cy - 2.5), (cx - 3.0, cy + 2.5), (cx + 1.5, cy - 5.5), color);
    r.fill_triangle((cx - 3.0, cy + 2.5), (cx + 1.5, cy - 5.5), (cx + 1.5, cy + 5.5), color);
    if muted {
        r.draw_line(cx + 3.5, cy - 3.0, cx + 7.5, cy + 3.0, 1.4, Rgba::u8(248, 113, 113, 1.0));
        r.draw_line(cx + 7.5, cy - 3.0, cx + 3.5, cy + 3.0, 1.4, Rgba::u8(248, 113, 113, 1.0));
    } else {
        r.draw_line(cx + 4.0, cy - 2.5, cx + 4.0, cy + 2.5, 1.4, color);
        r.draw_line(cx + 6.5, cy - 4.2, cx + 6.5, cy + 4.2, 1.4, color.with_alpha(0.75));
    }
}

fn draw_gear_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_circle(cx, cy, 4.2, 1.6, color);
    for i in 0..6 {
        let ang = i as f32 * std::f32::consts::PI / 3.0;
        let x1 = cx + ang.cos() * 4.8;
        let y1 = cy + ang.sin() * 4.8;
        let x2 = cx + ang.cos() * 6.5;
        let y2 = cy + ang.sin() * 6.5;
        r.draw_line(x1, y1, x2, y2, 1.5, color);
    }
}

fn draw_back_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx + 4.0, cy, cx - 4.0, cy, 1.7, color);
    r.draw_line(cx - 4.0, cy, cx - 0.5, cy - 3.8, 1.7, color);
    r.draw_line(cx - 4.0, cy, cx - 0.5, cy + 3.8, 1.7, color);
}

fn draw_close_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx - 4.2, cy - 4.2, cx + 4.2, cy + 4.2, 1.7, color);
    r.draw_line(cx + 4.2, cy - 4.2, cx - 4.2, cy + 4.2, 1.7, color);
}

fn draw_headphone_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Crisp headband arch + left/right ear cups
    r.draw_line(cx - 5.2, cy + 0.5, cx - 4.4, cy - 3.2, 1.5, color);
    r.draw_line(cx - 4.4, cy - 3.2, cx - 1.8, cy - 5.2, 1.5, color);
    r.draw_line(cx - 1.8, cy - 5.2, cx + 1.8, cy - 5.2, 1.5, color);
    r.draw_line(cx + 1.8, cy - 5.2, cx + 4.4, cy - 3.2, 1.5, color);
    r.draw_line(cx + 4.4, cy - 3.2, cx + 5.2, cy + 0.5, 1.5, color);
    r.fill_rounded_rect(cx - 6.5, cy - 0.5, 2.8, 5.8, 1.3, color);
    r.fill_rounded_rect(cx + 3.7, cy - 0.5, 2.8, 5.8, 1.3, color);
}

fn draw_speaker_output_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    // Crisp speaker cabinet with tweeter & woofer
    r.draw_rounded_rect(cx - 4.5, cy - 6.0, 9.0, 12.0, 2.0, 1.4, color);
    r.fill_circle(cx, cy - 2.6, 1.3, color);
    r.draw_circle(cx, cy + 2.2, 2.3, 1.3, color);
}

fn draw_check_icon(r: &NativeRenderer, cx: f32, cy: f32, color: Rgba) {
    r.draw_line(cx - 4.0, cy + 0.2, cx - 1.2, cy + 3.2, 1.8, color);
    r.draw_line(cx - 1.2, cy + 3.2, cx + 4.4, cy - 3.0, 1.8, color);
}

fn draw_battery_icon(
    r: &NativeRenderer,
    x: f32,
    mid_y: f32,
    s: f32,
    percent: u8,
    charging: bool,
) {
    // Pixel-snapped Direct2D coordinates for razor-sharp outline & symmetrical inner fill
    let bw = (17.0 * s).round();
    let bh = (10.0 * s).round();
    let bx = x.round();
    let by = (mid_y - bh * 0.5).round();
    let col = if charging {
        Rgba::u8(52, 211, 153, 0.96)
    } else if percent <= 20 {
        Rgba::u8(248, 113, 113, 0.96)
    } else {
        Rgba::new(1.0, 1.0, 1.0, 0.92)
    };
    let stroke = (1.2 * s).max(1.0);
    r.draw_rounded_rect(
        bx + 0.5,
        by + 0.5,
        bw - 1.0,
        bh - 1.0,
        2.5 * s,
        stroke,
        col.with_alpha(0.88),
    );
    // Crisp battery positive terminal nub centered vertically
    let nub_h = (4.0 * s).round().max(3.0);
    r.fill_rounded_rect(
        bx + bw + 1.0,
        (by + (bh - nub_h) * 0.5).round(),
        (1.8 * s).round().max(1.5),
        nub_h,
        0.8,
        col.with_alpha(0.82),
    );
    let inset = (2.2 * s).round().max(2.0);
    let inner_w = (bw - inset * 2.0).max(2.0);
    let inner_h = (bh - inset * 2.0).max(2.0);
    let fill_w = (inner_w * (percent.min(100) as f32 / 100.0)).max(2.0);
    r.fill_rounded_rect(
        bx + inset,
        by + inset,
        fill_w,
        inner_h,
        1.1 * s,
        col,
    );
}

fn format_clock_now(is24h: bool) -> String {
    let (h, m) = unsafe {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let st: SYSTEMTIME = GetLocalTime();
        (st.wHour, st.wMinute)
    };
    if is24h {
        format!("{h:02}:{m:02}")
    } else {
        let suffix = if h >= 12 { "PM" } else { "AM" };
        let h12 = if h.is_multiple_of(12) { 12 } else { h % 12 };
        format!("{h12}:{m:02} {suffix}")
    }
}

fn hash_measure_sig(text: &str, family: &str, size: f32, weight: u16) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    0xffu8.hash(&mut h);
    family.hash(&mut h);
    (size * 10.0).round().to_bits().hash(&mut h);
    weight.hash(&mut h);
    h.finish()
}

fn format_duration_buf(secs: f64, buf: &mut [u8; 16]) -> &str {
    use std::io::Write;
    let total = if !secs.is_finite() || secs < 0.0 {
        0u64
    } else {
        secs.floor() as u64
    };
    let m = total / 60;
    let s = total % 60;
    let mut cur = std::io::Cursor::new(&mut buf[..]);
    let _ = write!(cur, "{m}:{s:02}");
    let len = cur.position() as usize;
    std::str::from_utf8(&buf[..len]).unwrap_or("0:00")
}

/// Smooth Apple Music-style ping-pong horizontal scroll offset (pause -> glide left -> pause -> glide back).
fn ping_pong_offset(elapsed: f32, overflow: f32, speed: f32) -> f32 {
    if overflow <= 0.5 || speed <= 1.0 {
        return 0.0;
    }
    let pause_start = 1.3;
    let pause_end = 1.1;
    let travel = (overflow / speed).max(0.4);
    let period = pause_start + travel + pause_end + travel;
    let t = elapsed.rem_euclid(period);
    if t < pause_start {
        0.0
    } else if t < pause_start + travel {
        let p = ((t - pause_start) / travel).clamp(0.0, 1.0);
        // Smoothstep S-curve for gentle acceleration/deceleration at ends
        let s = p * p * (3.0 - 2.0 * p);
        overflow * s
    } else if t < pause_start + travel + pause_end {
        overflow
    } else {
        let p = ((t - pause_start - travel - pause_end) / travel).clamp(0.0, 1.0);
        let s = p * p * (3.0 - 2.0 * p);
        overflow * (1.0 - s)
    }
}

/// Zero-allocation Spotify-style balanced 2-line split at natural word/comma/parenthesis boundaries
/// (visual wrapping ONLY — keeps the exact same LRC timestamp so sync never drifts!).
fn split_balanced_two_lines(text: &str) -> Option<(&str, &str)> {
    let trimmed = text.trim();
    let total_chars = trimmed.chars().count();
    if total_chars < 14 {
        return None;
    }
    let mid = total_chars as f32 * 0.5;
    let mut best_byte: Option<usize> = None;
    let mut best_score = f32::INFINITY;

    let mut char_idx = 0usize;
    let mut prev_char = '\0';
    let mut iter = trimmed.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        if ch == ' ' && char_idx >= 3 && total_chars.saturating_sub(char_idx) >= 3 {
            let next_char = iter.peek().map(|&(_, c)| c).unwrap_or('\0');
            let dist = (char_idx as f32 - mid).abs();
            // Prefer splitting naturally after ','/';'/'!'/'?' or right before '(' (e.g. ad-lib parentheticals!)
            let bonus = if prev_char == ','
                || prev_char == ';'
                || prev_char == '!'
                || prev_char == '?'
                || next_char == '('
            {
                4.5
            } else {
                0.0
            };
            let score = dist - bonus;
            if score < best_score {
                best_score = score;
                best_byte = Some(byte_idx);
            }
        }
        prev_char = ch;
        char_idx += 1;
    }

    let split_at = best_byte?;
    let a = trimmed[..split_at].trim();
    let b = trimmed[split_at..].trim();
    if a.is_empty() || b.is_empty() {
        None
    } else {
        Some((a, b))
    }
}

/// Zero-allocation Spotify-style balanced 3-line split at natural word/comma/parenthesis boundaries
/// for extra-long sentences (e.g. > 2 lines at column width) so pill width stays sleek without wide side gaps!
fn split_balanced_three_lines(text: &str) -> Option<(&str, &str, &str)> {
    let trimmed = text.trim();
    let total_chars = trimmed.chars().count();
    if total_chars < 24 {
        return None;
    }
    let target1 = total_chars as f32 / 3.0;
    let mut best_byte1: Option<usize> = None;
    let mut best_score1 = f32::INFINITY;

    let mut char_idx = 0usize;
    let mut prev_char = '\0';
    let mut iter = trimmed.char_indices().peekable();
    while let Some((byte_idx, ch)) = iter.next() {
        if ch == ' ' && char_idx >= 4 && total_chars.saturating_sub(char_idx) >= 12 {
            let next_char = iter.peek().map(|&(_, c)| c).unwrap_or('\0');
            let dist = (char_idx as f32 - target1).abs();
            let bonus = if prev_char == ','
                || prev_char == ';'
                || prev_char == '!'
                || prev_char == '?'
                || next_char == '('
            {
                4.5
            } else {
                0.0
            };
            let score = dist - bonus;
            if score < best_score1 {
                best_score1 = score;
                best_byte1 = Some(byte_idx);
            }
        }
        prev_char = ch;
        char_idx += 1;
    }

    let s1 = best_byte1?;
    let first = trimmed[..s1].trim();
    let rest = trimmed[s1..].trim();
    let (second, third) = split_balanced_two_lines(rest)?;
    if first.is_empty() || second.is_empty() || third.is_empty() {
        None
    } else {
        Some((first, second, third))
    }
}

/// Wraps a lyric sentence into 1, 2, or 3 balanced sub-lines against `wrap_w` (ZERO heap allocs!).
fn wrap_lyric_lines<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> ([&'a str; 3], usize) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (["", "", ""], 0);
    }
    let full_w = r.measure_text_width(trimmed, family, size, weight);
    if full_w <= wrap_w + 1.0 {
        return ([trimmed, "", ""], 1);
    }
    if let Some((a, b)) = split_balanced_two_lines(trimmed) {
        let wa = r.measure_text_width(a, family, size, weight);
        let wb = r.measure_text_width(b, family, size, weight);
        if wa.max(wb) <= wrap_w + 8.0 {
            return ([a, b, ""], 2);
        }
        if let Some((x, y, z)) = split_balanced_three_lines(trimmed) {
            return ([x, y, z], 3);
        }
        return ([a, b, ""], 2);
    }
    ([trimmed, "", ""], 1)
}

// Keep a short prefix intact. Start longer excerpts at a word boundary.
fn excerpt_start(prefix: &str, limit: usize) -> usize {
    let Some((cut, _)) = prefix.char_indices().rev().nth(limit) else { return 0 };
    if cut <= 12 { return 0; }
    prefix[cut..].find(char::is_whitespace).map_or(cut, |i| {
        prefix.len() - prefix[cut + i..].trim_start().len()
    })
}

// Limit DirectWrite measurements even for paths or OCR output without whitespace.
fn preview_line_end(text: &str, mut fits: impl FnMut(&str) -> bool) -> usize {
    let mut ends = [0; 128];
    let mut count = 0;
    for (i, c) in text.char_indices().take(ends.len()) {
        ends[count] = i + c.len_utf8();
        count += 1;
    }
    let n = ends[..count].partition_point(|&i| fits(&text[..i]));
    if n == 0 {
        return 0;
    }
    let end = ends[n - 1];
    if end < text.len() {
        if let Some((i, c)) = text[..end]
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
        {
            return i + c.len_utf8();
        }
    }
    end
}

/// Greedy word-wrapping (1..=3 sub-lines) that fills each line naturally up to `wrap_w`
/// — matches Spotify's left/right lyric layout with ZERO wasted empty space on the trailing edge!
fn wrap_lyric_greedy<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> ([&'a str; 3], usize) {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return (["", "", ""], 0);
    }
    if r.measure_text_width(trimmed, family, size, weight) <= wrap_w + 1.0 {
        return ([trimmed, "", ""], 1);
    }

    let mut out = ["", "", ""];
    let mut rem = trimmed;
    let mut count = 0usize;

    while !rem.is_empty() && count < 3 {
        if count == 2 || r.measure_text_width(rem, family, size, weight) <= wrap_w + 1.0 {
            out[count] = rem;
            count += 1;
            break;
        }
        // Greedily pick the longest prefix ending at a space that fits within `wrap_w`
        let mut best_end: Option<usize> = None;
        for (byte_idx, ch) in rem.char_indices() {
            if ch == ' ' && byte_idx > 0 {
                let candidate = rem[..byte_idx].trim_end();
                if !candidate.is_empty() {
                    if r.measure_text_width(candidate, family, size, weight) <= wrap_w + 1.0 {
                        best_end = Some(byte_idx);
                    } else {
                        break;
                    }
                }
            }
        }
        let split_at = best_end.or_else(|| rem.find(' '));
        if let Some(idx) = split_at {
            let line = rem[..idx].trim();
            let tail = rem[idx..].trim();
            if line.is_empty() || tail.is_empty() {
                out[count] = rem;
                count += 1;
                break;
            }
            out[count] = line;
            count += 1;
            rem = tail;
        } else {
            out[count] = rem;
            count += 1;
            break;
        }
    }
    (out, count)
}

/// Alignment-aware lyric wrapper:
/// - `Center`: symmetrical balanced 1 / 2 / 3-line splits
/// - `Left` / `Right`: Spotify-style greedy word-wrap filling each line cleanly without empty side gaps!
fn wrap_lyric_for_align<'a>(
    r: &mut NativeRenderer,
    text: &'a str,
    wrap_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    align: TextAlign,
) -> ([&'a str; 3], usize) {
    match align {
        TextAlign::Center => wrap_lyric_lines(r, text, wrap_w, family, size, weight),
        TextAlign::Left | TextAlign::Right => {
            wrap_lyric_greedy(r, text, wrap_w, family, size, weight)
        }
    }
}

/// Chromium Blink `ScoreLineBreaker` + `ParagraphLineBreaker` DP optimal lyric line wrapper:
/// - Minimizes squared raggedness `(target_w - line_w)^2` across 1..=3 lines so every line is
///   compact & visually balanced (zero lopsided half-empty trailing space!)
/// - Applies Chromium's `kOrphansPenalty` (`12_000`) to prevent stranding a lonely 1-word orphan
/// - Prefers natural musical breaks after `,` / `;` / `!` / `?` or before `(`
/// - Runs ONCE per sentence change and caches pre-measured widths -> ZERO per-frame DirectWrite allocs!
fn measure_space_width(r: &mut NativeRenderer, family: &str, size: f32, weight: u16) -> f32 {
    (r.measure_text_width("a a", family, size, weight)
        - r.measure_text_width("aa", family, size, weight))
    .max(size * 0.24)
}

fn score_wrap_lyric_dp(
    r: &mut NativeRenderer,
    text: &str,
    max_col_w: f32,
    max_fit_w: f32,
    family: &str,
    size: f32,
    weight: u16,
) -> WrappedBlock {
    let sp = measure_space_width(r, family, size, weight);
    score_wrap_lyric_dp_with_space(r, text, max_col_w, max_fit_w, family, size, weight, sp)
}

#[allow(clippy::too_many_arguments)]
fn score_wrap_lyric_dp_with_space(
    r: &mut NativeRenderer,
    text: &str,
    max_col_w: f32,
    max_fit_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    sp: f32,
) -> WrappedBlock {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return WrappedBlock::default();
    }
    let full_w = r.measure_text_width(trimmed, family, size, weight).ceil();
    if full_w <= max_col_w + 1.0 {
        let fit_sz = if full_w > max_fit_w - 2.0 {
            (size * ((max_fit_w - 2.0) / full_w)).clamp(9.0, size)
        } else {
            size
        };
        let eff_w = if (fit_sz - size).abs() > 0.05 {
            r.measure_text_width(trimmed, family, fit_sz, weight).ceil()
        } else {
            full_w
        };
        return WrappedBlock {
            lines: vec![trimmed.to_string()],
            widths: vec![eff_w],
            fit_sz,
        };
    }

    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let m = words.len();
    if m <= 1 {
        let fit_sz = if full_w > max_fit_w - 2.0 {
            (size * ((max_fit_w - 2.0) / full_w)).clamp(9.0, size)
        } else {
            size
        };
        let eff_w = r.measure_text_width(trimmed, family, fit_sz, weight).ceil();
        return WrappedBlock {
            lines: vec![trimmed.to_string()],
            widths: vec![eff_w],
            fit_sz,
        };
    }

    let mut ww: Vec<f32> = Vec::with_capacity(m);
    for &w in &words {
        ww.push(r.measure_text_width(w, family, size, weight));
    }

    // Prefix sum of word widths for O(1) span width queries
    let mut pref: Vec<f32> = Vec::with_capacity(m + 1);
    pref.push(0.0);
    for &w in &ww {
        pref.push(pref.last().copied().unwrap_or(0.0) + w);
    }
    let span_w = |i: usize, j: usize| -> f32 {
        if j <= i {
            0.0
        } else {
            (pref[j] - pref[i]) + sp * ((j - i - 1) as f32)
        }
    };

    let total_w = span_w(0, m);
    let stride = m + 1;
    let max_k = 4.min(m).max(2);
    let mut dp = vec![f32::INFINITY; (max_k + 1) * stride];
    let mut prev = vec![0usize; (max_k + 1) * stride];

    let mut run_dp = |n_lines: usize| -> Vec<(usize, usize)> {
        let target_w = (total_w / n_lines as f32).clamp(max_col_w * 0.45, max_col_w);
        dp[..(n_lines + 1) * stride].fill(f32::INFINITY);
        dp[0] = 0.0;

        for k in 1..=n_lines {
            let row = k * stride;
            let prev_row = (k - 1) * stride;
            for j in k..=m {
                if k == n_lines && j != m {
                    continue;
                }
                for i in (k - 1)..j {
                    let base = dp[prev_row + i];
                    if !base.is_finite() {
                        continue;
                    }
                    let lw = span_w(i, j);
                    let mut penalty = 0.0f32;
                    if lw > max_col_w + 3.0 && (j - i) > 1 {
                        let over = lw - max_col_w;
                        penalty += 50_000.0 + over * over * 50.0;
                    }
                    let diff = target_w - lw;
                    penalty += diff * diff;
                    if k == n_lines && j == m && (j - i) == 1 && m >= 4 && lw < target_w * 0.48 {
                        penalty += 12_000.0;
                    }
                    if j < m {
                        let last_ch = words[j - 1].chars().last().unwrap_or('\0');
                        let next_ch = words[j].chars().next().unwrap_or('\0');
                        if matches!(last_ch, ',' | ';' | '!' | '?') || next_ch == '(' {
                            penalty -= 400.0;
                        }
                    }
                    let total = base + penalty;
                    if total < dp[row + j] {
                        dp[row + j] = total;
                        prev[row + j] = i;
                    }
                }
            }
        }

        let mut bounds: Vec<(usize, usize)> = Vec::with_capacity(n_lines);
        let mut cur = m;
        for k in (1..=n_lines).rev() {
            let start = prev[k * stride + cur];
            bounds.push((start, cur));
            cur = start;
        }
        bounds.reverse();
        bounds
    };

    let mut lines: Vec<String> = Vec::new();
    let mut widths: Vec<f32> = Vec::new();
    let mut widest = 0.0f32;

    for k_try in 2..=max_k {
        let bounds = run_dp(k_try);
        let mut cand_lines: Vec<String> = Vec::with_capacity(bounds.len());
        let mut cand_widths: Vec<f32> = Vec::with_capacity(bounds.len());
        let mut cand_widest = 0.0f32;
        for (s_i, e_i) in bounds {
            if s_i < e_i {
                let line = words[s_i..e_i].join(" ");
                let lw = r.measure_text_width(&line, family, size, weight).ceil();
                if lw > cand_widest {
                    cand_widest = lw;
                }
                cand_lines.push(line);
                cand_widths.push(lw);
            }
        }
        lines = cand_lines;
        widths = cand_widths;
        widest = cand_widest;
        if widest <= max_col_w + 3.0 {
            break;
        }
    }

    let fit_sz = if widest > max_fit_w - 2.0 && widest > 1.0 {
        (size * ((max_fit_w - 2.0) / widest)).clamp(9.0, size)
    } else {
        size
    };
    if (fit_sz - size).abs() > 0.05 {
        for (line, w_slot) in lines.iter().zip(widths.iter_mut()) {
            *w_slot = r.measure_text_width(line, family, fit_sz, weight).ceil();
        }
    }

    WrappedBlock {
        lines,
        widths,
        fit_sz,
    }
}

/// Draws a pre-wrapped `WrappedBlock` with ZERO DirectWrite measuring or allocations per frame!
#[allow(clippy::too_many_arguments)]
fn draw_wrapped_block(
    r: &mut NativeRenderer,
    block: &WrappedBlock,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    weight: u16,
    color: Rgba,
    align: TextAlign,
    crisp: bool,
) {
    let count = block.lines.len();
    if count == 0 || w <= 2.0 || color.a <= 0.01 {
        return;
    }
    let sz = block.fit_sz;
    let draw_line = |r: &mut NativeRenderer, line: &str, lw: f32, dy: f32, dh: f32| {
        let box_w = w.max(lw + 16.0);
        let draw_x = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + w - box_w,
            TextAlign::Center => x - (box_w - w) * 0.5,
        };
        r.draw_text(
            line,
            draw_x,
            dy,
            box_w,
            dh,
            family,
            sz,
            weight,
            color,
            align,
            crisp,
        );
    };
    if count == 1 {
        draw_line(r, &block.lines[0], block.widths[0], y, h);
    } else {
        let line_h = (sz * 1.15).max(12.0);
        let top = y + (h - line_h * count as f32) * 0.5;
        for (i, (line, &lw)) in block.lines.iter().zip(block.widths.iter()).enumerate() {
            draw_line(r, line, lw, top + line_h * i as f32, line_h);
        }
    }
}

/// Draws a sequential line-by-line karaoke highlight overlay across a wrapped lyric block:
/// sweeps sub-line 0 left-to-right from 0%→100% FIRST, then sub-line 1, then sub-line 2...
#[allow(clippy::too_many_arguments)]
fn draw_wrapped_block_karaoke(
    r: &mut NativeRenderer,
    block: &WrappedBlock,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    family: &str,
    weight: u16,
    color: Rgba,
    align: TextAlign,
    crisp: bool,
    progress: f32,
) {
    let count = block.lines.len();
    if count == 0 || w <= 2.0 || color.a <= 0.01 {
        return;
    }
    let sz = block.fit_sz;
    let total_w: f32 = block
        .widths
        .iter()
        .copied()
        .map(|lw| lw.min(w).max(1.0))
        .sum();
    if total_w <= 1.0 {
        return;
    }
    let mut rem = total_w * progress.clamp(0.0, 1.0);
    let line_h = if count == 1 {
        h
    } else {
        (sz * 1.15).max(12.0)
    };
    let top = if count == 1 {
        y
    } else {
        y + (h - line_h * count as f32) * 0.5
    };

    for (i, (line, &raw_lw)) in block.lines.iter().zip(block.widths.iter()).enumerate() {
        let lw = raw_lw.min(w).max(1.0);
        let sub_lit = rem.clamp(0.0, lw);
        rem = (rem - lw).max(0.0);
        if sub_lit <= 0.5 {
            break;
        }
        let dy = if count == 1 {
            y
        } else {
            top + line_h * i as f32
        };
        let box_w = w.max(raw_lw + 16.0);
        let draw_x = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + w - box_w,
            TextAlign::Center => x - (box_w - w) * 0.5,
        };
        let line_left = match align {
            TextAlign::Left => x,
            TextAlign::Right => x + (w - lw).max(0.0),
            TextAlign::Center => x + ((w - lw) * 0.5).max(0.0),
        };
        let clip_y = if count == 1 { dy + 1.0 } else { dy - 1.5 };
        let clip_h = if count == 1 {
            (line_h - 2.0).max(1.0)
        } else {
            line_h + 3.0
        };
        r.push_rect_clip(line_left, clip_y, sub_lit, clip_h);
        r.draw_text(
            line,
            draw_x,
            dy,
            box_w,
            line_h,
            family,
            sz,
            weight,
            color,
            align,
            crisp,
        );
        r.pop_rect_clip();
    }
}

fn wrap_lyric_to_block(
    r: &mut NativeRenderer,
    text: &str,
    max_w: f32,
    family: &str,
    size: f32,
    weight: u16,
    align: TextAlign,
) -> WrappedBlock {
    if text.trim().is_empty() || max_w <= 2.0 {
        return WrappedBlock::default();
    }
    let max_fit = max_w.max(20.0);
    let (parts, count) =
        wrap_lyric_for_align(r, text, (max_fit - 2.0).max(20.0), family, size, weight, align);
    if count == 0 {
        return WrappedBlock::default();
    }
    let mut widths = Vec::with_capacity(count);
    let mut widest = 0.0f32;
    for part in parts.iter().take(count) {
        let pw = r.measure_text_width(part, family, size, weight).ceil();
        if pw > widest {
            widest = pw;
        }
        widths.push(pw);
    }
    let fit_sz = if widest > max_fit - 2.0 && widest > 1.0 {
        (size * ((max_fit - 2.0) / widest)).clamp(9.0, size)
    } else {
        size
    };
    if (fit_sz - size).abs() > 0.05 {
        for (part, slot) in parts.iter().take(count).zip(widths.iter_mut()) {
            *slot = r.measure_text_width(part, family, fit_sz, weight).ceil();
        }
    }
    WrappedBlock {
        lines: parts.iter().take(count).map(|s| (*s).to_string()).collect(),
        widths,
        fit_sz,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagneticSnapResult {
    pub left: f32,
    pub top: f32,
    pub preset: Option<&'static str>,
}

/// Magnetically snaps a dragged capsule `(left, top, w, h)` in monitor-relative DIPs to canonical
/// anchor points (top-center, top-left, top-right, taskbar-left, bottom work-area/center/edges)
/// whenever within `threshold` DIPs.
#[allow(clippy::too_many_arguments)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn compute_magnetic_snap(
    left: f32,
    top: f32,
    w: f32,
    h: f32,
    mon_w: f32,
    mon_h: f32,
    work_bottom: f32,
    notch_mode: bool,
    threshold: f32,
) -> MagneticSnapResult {
    let left_edge = 12.0f32;
    let center_x = ((mon_w - w) * 0.5).max(4.0);
    let right_edge = (mon_w - w - 12.0).max(4.0);

    let h_targets: [(u8, f32); 3] = [(0, left_edge), (1, center_x), (2, right_edge)];
    let mut best_h: Option<(u8, f32, f32)> = None;
    for (idx, tx) in h_targets {
        let d = (left - tx).abs();
        if d <= threshold && best_h.is_none_or(|(_, _, bd)| d < bd) {
            best_h = Some((idx, tx, d));
        }
    }

    let top_edge = if notch_mode { 0.0f32 } else { 10.0f32 };
    let tb_h = (mon_h - work_bottom).max(48.0);
    let tb_top = (mon_h - tb_h).max(0.0);
    let tb_pill_top = (tb_top + (tb_h - h) * 0.5).clamp(4.0, (mon_h - h - 2.0).max(4.0));
    let work_pill_top = (work_bottom - h - 8.0).clamp(4.0, (mon_h - h - 4.0).max(4.0));

    let v_targets: [(u8, f32); 3] = [(0, top_edge), (1, tb_pill_top), (2, work_pill_top)];
    let mut best_v: Option<(u8, f32, f32)> = None;
    for (idx, ty) in v_targets {
        let d = (top - ty).abs();
        if d <= threshold && best_v.is_none_or(|(_, _, bd)| d < bd) {
            best_v = Some((idx, ty, d));
        }
    }

    let snapped_left = best_h.map(|(_, tx, _)| tx).unwrap_or(left);
    let snapped_top = best_v.map(|(_, ty, _)| ty).unwrap_or(top);
    let preset = match (best_h.map(|x| x.0), best_v.map(|y| y.0)) {
        (Some(1), Some(0)) => Some("top-center"),
        (Some(0), Some(0)) => Some("top-left"),
        (Some(2), Some(0)) => Some("top-right"),
        (Some(0), Some(1)) => Some("taskbar-left"),
        _ => None,
    };

    MagneticSnapResult {
        left: snapped_left,
        top: snapped_top,
        preset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_fps_overlay_does_not_force_continuous_idle_animation() {
        let cfg = AppConfig {
            show_fps_overlay: true,
            dock_position: "taskbar-left".to_string(),
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 144,
            effective_fps_target: 144,
            effective_hit_test_hz: 60,
            cpu_cores: 8,
            total_ram_gb: 16.0,
            app_ram_mb: 12.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(true, 0);
        // Settle springs onto target dimensions
        let (tw, th, tr) = ui.target_size();
        ui.cur_w = tw;
        ui.cur_h = th;
        ui.cur_r = tr;
        ui.cur_x = ui.target_x(tw);
        assert!(
            !ui.is_animating(),
            "show_fps_overlay must observe real FPS without spinning the render loop while idle"
        );
        // When live_fps is still non-zero after an animation finishes, schedule a one-shot reset wake
        ui.live_fps = 120;
        assert!(
            ui.next_deadline_us().is_some(),
            "non-zero live_fps should schedule a single one-shot reset deadline"
        );
        ui.live_fps = 0;
        assert!(
            ui.next_deadline_us().is_none(),
            "once live_fps resets to 0 while idle, main loop must sleep infinitely at 0% CPU"
        );
    }

    #[test]
    fn bluetooth_auto_lyrics_offset_switches_automatically() {
        let cfg = AppConfig {
            lyrics_offset_secs: -0.1,
            lyrics_bt_offset_secs: 0.25,
            auto_bt_lyrics_offset: true,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.audio_devices = vec![
            AudioDevice {
                id: "wired".to_string(),
                name: "Speakers (Realtek)".to_string(),
                is_default: true,
                is_headphone: false,
                is_bluetooth: false,
            },
            AudioDevice {
                id: "bt".to_string(),
                name: "AirPods Pro Stereo".to_string(),
                is_default: false,
                is_headphone: true,
                is_bluetooth: true,
            },
        ];
        assert!((ui.effective_lyrics_offset() - (-0.1)).abs() < 1e-4);

        ui.audio_devices[0].is_default = false;
        ui.audio_devices[1].is_default = true;
        assert!((ui.effective_lyrics_offset() - 0.25).abs() < 1e-4);

        ui.config.auto_bt_lyrics_offset = false;
        assert!((ui.effective_lyrics_offset() - (-0.1)).abs() < 1e-4);
    }

    #[test]
    fn notch_mode_flushes_top_edge_to_zero() {
        let cfg = AppConfig {
            island_shape: "notch".to_string(),
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        assert!(ui.is_notch_mode());
        assert_eq!(ui.capsule_y(38.0), 0.0);
        // Bottom-docked taskbar never clips top edge
        ui.set_anchor(true, 0);
        assert!(!ui.is_notch_mode());
    }

    #[test]
    fn file_shelf_dedups_and_caps_at_twelve() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let paths: Vec<String> = (0..15).map(|i| format!("C:\\tmp\\file_{i}.txt")).collect();
        let fx = ui.on_files_dropped(paths);
        assert!(!fx.is_empty());
        assert_eq!(ui.config.pinned_files.len(), 12);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.expanded);
        // Duplicate drop does not add a second copy
        let fx_dup = ui.on_files_dropped(vec!["c:\\tmp\\FILE_14.TXT".to_string()]);
        assert!(fx_dup.is_empty());
        assert_eq!(ui.config.pinned_files.len(), 12);
    }

    #[test]
    fn focus_timer_uses_one_second_deadline_without_gpu_spin() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        let (tw, th, tr) = ui.target_size();
        ui.cur_w = tw;
        ui.cur_h = th;
        ui.cur_r = tr;
        ui.cur_x = ui.target_x(tw);
        ui.focus_running = true;
        ui.focus_last_tick = Instant::now();
        assert!(
            !ui.is_animating(),
            "Pomodoro focus timer must NOT spin GPU frames between 1s ticks"
        );
        let dl = ui.next_deadline_us().expect("1s focus timer deadline");
        assert!(dl <= 1_050_000);
    }

    #[test]
    fn wheel_cycles_expanded_pages_and_controls_volume_when_collapsed() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        // Collapsed pill -> wheel adjusts volume
        let eff_collapsed = ui.on_wheel(120);
        assert!(matches!(
            eff_collapsed.first(),
            Some(UiEffect::AdjustVolume(4))
        ));

        // Expanded Island -> wheel down cycles Media -> Clipboard -> Quick -> Focus -> Shelf -> Perf -> Media
        ui.expanded = true;
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert!(!ui.wants_live_sys_stats());
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Clipboard);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Quick);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Focus);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Perf);
        assert!(ui.wants_live_sys_stats());
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Media);
        assert!(!ui.wants_live_sys_stats());
        // Wheel up cycles backwards
        assert!(ui.on_wheel(120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Perf);
    }

    #[test]
    fn quick_capture_starts_timer_or_emits_note_and_dnd_blocks_notifications() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.open_quick_capture();
        assert_eq!(ui.expanded_panel, ExpandedPanel::Quick);
        assert_eq!(ui.focused_field, Some(FieldId::QuickCapture));
        for c in "10m Họp nhóm".chars() {
            let _ = ui.on_char(c);
        }
        let fx = ui.on_char('\r');
        assert!(matches!(fx.as_slice(), [UiEffect::SetFocusable(false)]));
        assert!(ui.quick_timer_running);
        assert_eq!(ui.quick_timer_rem, 600);
        assert_eq!(ui.quick_timer_label, "Họp nhóm");

        ui.open_quick_capture();
        for c in "Mua cà phê".chars() {
            let _ = ui.on_char(c);
        }
        let fx2 = ui.on_char('\r');
        assert!(matches!(fx2.first(), Some(UiEffect::SaveQuickNote(ref t)) if t == "Mua cà phê"));

        ui.config.dnd_mode = true;
        ui.on_notification(NotifBanner {
            id: 1,
            app_name: "Discord".to_string(),
            badge_text: "D",
            accent_hex: "#5865F2",
            title: "Ping".to_string(),
            body: "Hello".to_string(),
            unread_count: 0,
            target_hwnd: 0,
            app_match_hint: String::new(),
        });
        assert!(ui.active_notif.is_none());
    }

    #[test]
    fn per_song_lyric_offset_keys_by_youtube_video_id_and_adds_to_base() {
        let cfg = AppConfig {
            lyrics_offset_secs: 0.2,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.media.title = "Nếu Những Tiếc Nuối".to_string();
        ui.media.artist = "Vũ.".to_string();
        ui.media.browser_tab_hint = Some(crate::notifications::BrowserTabHint {
            hwnd: 0,
            tab_index: Some(0),
            tab_title: "Nếu Những Tiếc Nuối - YouTube Music".to_string(),
            video_id: Some("e5Td3zrVdX4".to_string()),
        });
        assert_eq!(
            ui.active_song_offset_key().as_deref(),
            Some("yt:e5Td3zrVdX4")
        );
        ui.config
            .song_lyrics_offsets
            .insert("yt:e5Td3zrVdX4".to_string(), -12.0);
        assert!((ui.effective_lyrics_offset() - (-11.8)).abs() < 1e-4);

        // Switching to the Official Audio cut (different videoId) uses its own 0.0s per-song offset!
        ui.media.browser_tab_hint.as_mut().unwrap().video_id = Some("AAAAAAAAAAA".to_string());
        assert!((ui.effective_lyrics_offset() - 0.2).abs() < 1e-4);
    }

    #[test]
    fn file_drop_shelf_height_stays_above_render_threshold_and_auto_collapses_unhovered() {
        let cfg = AppConfig {
            scale: 0.85,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw.clone());
        let fx = ui.on_files_dropped(vec!["C:\\tmp\\report.pdf".to_string()]);
        assert!(!fx.is_empty());
        assert!(ui.expanded);
        assert_eq!(ui.expanded_panel, ExpandedPanel::Shelf);
        assert!(ui.collapse_at.is_some()); // unhovered drop schedules graceful collapse
        let (_tw, th, _tr) = ui.target_size();
        assert!(th > 90.0 * 0.85 + 20.0);

        // Empty/whitespace drop does not trap the pill expanded
        let mut ui2 = UiState::new(AppConfig::default(), hw);
        assert!(ui2.on_files_dropped(vec!["   ".to_string()]).is_empty());
        assert!(!ui2.expanded);
    }

    #[test]
    fn auto_hide_edge_tucks_to_slim_lip_and_widens_hover_trigger() {
        let cfg = AppConfig {
            auto_hide_edge: true,
            ..Default::default()
        };
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(cfg, hw);
        ui.set_anchor(false, 1);
        assert!(ui.is_edge_tucked());
        let (tw, th, _tr) = ui.target_size();
        assert!((th - 4.5).abs() < 0.01);
        ui.capsule_rect = RectF {
            x: ui.target_x(tw),
            y: ui.capsule_y(th),
            w: tw,
            h: th,
        };
        assert!(ui.capsule_rect.y <= 2.5);
        let hit = ui.hover_hit_rect();
        assert!(hit.y <= 0.1 && hit.h >= 14.0 && hit.w >= 140.0);

        ui.on_hover_enter();
        assert!(!ui.is_edge_tucked());
        // Once revealed (pill at y=12, h=36), top-edge cursor (y=4) MUST stay inside hover_hit_rect
        // so holding the cursor at the top monitor bezel never oscillates open/closed!
        ui.capsule_rect = RectF {
            x: ui.target_x(210.0),
            y: 12.0,
            w: 210.0,
            h: 36.0,
        };
        let revealed_hit = ui.hover_hit_rect();
        assert!(revealed_hit.y <= 0.1);
        assert!(revealed_hit.contains(ui.capsule_rect.x + 105.0, 4.0));
        assert!(revealed_hit.contains(ui.capsule_rect.x + 105.0, 30.0));
        assert!(!revealed_hit.contains(ui.capsule_rect.x + 105.0, 56.0));
    }

    #[test]
    fn magnetic_snap_clicks_to_canonical_anchors_and_edges() {
        let top_c = compute_magnetic_snap(855.0, 18.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(top_c.preset, Some("top-center"));
        assert!((top_c.left - 860.0).abs() < 0.01);
        assert!((top_c.top - 10.0).abs() < 0.01);

        let tb_l = compute_magnetic_snap(18.0, 1044.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(tb_l.preset, Some("taskbar-left"));
        assert!((tb_l.left - 12.0).abs() < 0.01);

        let free = compute_magnetic_snap(420.0, 360.0, 200.0, 36.0, 1920.0, 1080.0, 1032.0, false, 24.0);
        assert_eq!(free.preset, None);
        assert!((free.left - 420.0).abs() < 0.01);
        assert!((free.top - 360.0).abs() < 0.01);
    }

    #[test]
    fn clipboard_scroll_and_paste_action() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        for i in 1..=8 {
            ui.clipboard_history.push_copied(format!("clip item {i}"));
        }
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Clipboard;
        ui.clip_max_scroll = 96.0;
        ui.clip_list_rect = RectF {
            x: 20.0,
            y: 80.0,
            w: 400.0,
            h: 140.0,
        };
        ui.mouse_x = 100.0;
        ui.mouse_y = 120.0;

        // Scrolling inside clipboard list scrolls internally without leaving Clipboard panel
        assert!(ui.on_wheel(-120).is_empty());
        assert_eq!(ui.expanded_panel, ExpandedPanel::Clipboard);
        assert!(ui.clip_scroll_y > 0.0);

        // Clicking a clip row triggers PasteClipText, collapses Island, and shows ClipPasted HUD
        ui.widgets.push(HitItem {
            rect: RectF {
                x: 28.0,
                y: 86.0,
                w: 300.0,
                h: 28.0,
            },
            action: WidgetAction::PasteClipText("clip item 8".to_string()),
        });
        let (fx, _drag) = ui.on_mouse_down(60.0, 96.0);
        assert!(!ui.expanded);
        assert!(fx.iter().any(|e| matches!(e, UiEffect::SetFocusable(false))));
        assert!(fx
            .iter()
            .any(|e| matches!(e, UiEffect::PasteClipText(t) if t == "clip item 8")));
        assert!(matches!(
            ui.system_hud.as_ref().map(|(k, _)| k),
            Some(SystemHudKind::ClipPasted)
        ));
    }

    #[test]
    fn preview_wrapping_keeps_unicode_boundaries() {
        let prefix = "Bài giảng giới thiệu chuẩn hóa ";
        assert_eq!(excerpt_start(prefix, 24), 0);
        let from = excerpt_start(prefix, 12);
        assert_eq!(&prefix[from..], "chuẩn hóa ");
        let text = "Tài liệu mới";
        assert_eq!(
            &text[..preview_line_end(text, |s| s.chars().count() <= 6)],
            "Tài "
        );
        assert_eq!(preview_line_end("ảnh", |_| false), 0);
        assert_eq!(preview_line_end("文件名", |s| s.len() <= 6), 6);
    }

    #[test]
    fn document_hover_is_passive_and_pin_requires_release_on_same_target() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 5.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.open_documents("db".into());
        let p = ui.documents.as_mut().unwrap();
        p.query = "db".into();
        p.filter = "all".into();
        p.hits.push(crate::documents::Hit {
            path: "db.pdf".into(),
            snippet: Some("Sample text".into()),
            modified: 0,
        });
        ui.widgets.push(HitItem {
            rect: RectF { x: 0., y: 0., w: 80., h: 30. },
            action: WidgetAction::OpenDocument(0),
        });
        let start = Instant::now();
        assert!(ui.on_mouse_move(10., 10.).is_empty());
        let p = ui.documents.as_mut().unwrap();
        assert!(p.hover_text().is_none());
        let hover = p.hover.as_mut().unwrap();
        assert!(hover.due.unwrap() >= start + std::time::Duration::from_millis(350));
        hover.due = Some(start);
        assert!(!ui.tick(0.01).iter().any(|e| matches!(e, UiEffect::OpenDocument(_))));
        let p = ui.documents.as_ref().unwrap();
        assert_eq!(p.hover_text(), Some("Sample text"));
        assert!(!p.browsing && p.preview.is_none());
        ui.on_hover_leave();
        assert!(ui.documents.as_ref().unwrap().hover.is_none());
        ui.on_mouse_down(10., 10.);
        assert!(ui.on_mouse_up(90., 10.).is_empty());
        ui.on_mouse_down(10., 10.);
        assert!(matches!(ui.on_mouse_up(10., 10.).as_slice(), [UiEffect::OpenDocument(_)]));
        ui.widgets[0].action = WidgetAction::DocumentPin(0);
        assert!(ui.on_mouse_down(10., 10.).0.is_empty());
        assert!(ui.on_mouse_up(90., 10.).is_empty());
        ui.on_mouse_down(10., 10.);
        assert!(matches!(ui.on_mouse_up(10., 10.).as_slice(), [UiEffect::ToggleDocumentPin(_)]));
        ui.on_mouse_down(10., 10.);
        ui.documents.as_mut().unwrap().hits[0].path = "other.pdf".into();
        assert!(ui.on_mouse_up(10., 10.).is_empty());
    }

    #[test]
    fn document_search_only_wakes_for_visible_changes() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 5.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.media.has_session = true;
        ui.media.is_playing = true;
        ui.config.visualizer_style = "bars".into();
        ui.config.show_sys_stats = true;
        ui.open_documents(String::new());
        ui.documents.as_mut().unwrap().opened = None;
        for _ in 0..60 {
            ui.tick(0.016);
        }
        assert!(!ui.is_animating());
        assert!(!ui.wants_live_spectrum());
        assert!(!ui.wants_live_sys_stats());
        assert!(ui.next_deadline_us().is_some_and(|us| us <= 500_000));
        ui.dirty = false;
        ui.next_blink = Some(Instant::now());
        ui.tick(0.016);
        assert!(!ui.caret_on && ui.dirty);

        ui.documents.as_mut().unwrap().browsing = true;
        ui.tick(0.016);
        assert!(ui.next_deadline_us().is_none());
        ui.documents.as_mut().unwrap().browsing = false;
        ui.edit_select_all = true;
        ui.tick(0.016);
        assert!(ui.next_deadline_us().is_none());
        ui.documents = None;
        ui.focused_field = None;
        assert!(ui.wants_live_spectrum() && ui.wants_live_sys_stats());
    }

    #[test]
    fn tab_animation_settles_and_respects_reduce_motion() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 5.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Quick;
        ui.tick(0.016);
        assert!(ui.tab_position > 0.0 && ui.tab_position < 2.0);
        for _ in 0..60 {
            ui.tick(0.016);
        }
        assert_eq!(ui.tab_position, 2.0);
        ui.expanded_panel = ExpandedPanel::Focus;
        for _ in 0..60 {
            ui.tick(0.016);
        }
        ui.expanded_panel = ExpandedPanel::Perf;
        assert!(!ui.is_spring_moving() && ui.is_animating());
        assert_eq!(ui.desired_frame_us(60), 16_666);
        ui.config.reduce_motion = true;
        ui.expanded_panel = ExpandedPanel::Perf;
        ui.tick(0.016);
        assert_eq!(ui.tab_position, 5.0);
    }

    #[test]
    fn compact_keeps_preview_and_guide_readable() {
        let mut panel = crate::documents::Panel { filter: "all".into(), ..Default::default() };
        assert!(panel.show_guide());
        assert_eq!(panel.layout(true, 1.25, 1.35), (3, 44.0));
        assert_eq!(panel.layout(false, 1.0, 1.0), (4, 61.0));
        panel.filter = "pdf".into();
        assert!(!panel.show_guide());
        panel.filter = "all".into();
        panel.pending = true;
        assert!(!panel.show_guide());
        panel.pending = false;
        panel.preview = Some("Sample".into());
        assert!(!panel.show_guide());
        assert_eq!(panel.layout(true, 1.25, 1.35), (1, 61.0));
    }

    #[test]
    fn document_search_keyboard() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 5.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.open_documents("old".into());
        ui.on_char('c');
        ui.on_char(' ');
        ui.on_char('s');
        assert_eq!(ui.edit_buffer, "c s");
        {
            let p = ui.documents.as_mut().unwrap();
            p.query = "c s".into();
            p.filter = "all".into();
            p.hits.push(crate::documents::Hit {
                path: r"C:\sample.pdf".into(),
                modified: 0,
                snippet: None,
            });
        }
        let path = std::path::Path::new(r"C:\sample.pdf");
        assert!(ui.document_menu_items().iter().any(|(_, effect)| {
            matches!(effect, UiEffect::PreviewDocument(p) if p == path)
        }));
        ui.toggle_document_pin(path);
        assert_eq!(ui.config.pinned_files, [r"C:\sample.pdf"]);
        ui.toggle_document_pin(path);
        assert!(ui.config.pinned_files.is_empty());
        ui.move_document(1);
        ui.on_char(' ');
        assert!(ui.documents.as_ref().unwrap().preview.is_some());
        assert!(ui.on_char('\x1b').is_empty());
        assert!(ui.documents.as_ref().unwrap().preview.is_none());
        assert_eq!(ui.edit_buffer, "c s");
        assert!(matches!(
            ui.on_char('\r').first(),
            Some(UiEffect::OpenDocument(_))
        ));
        ui.config.document_filter = "docx".into();
        assert!(ui.on_char('\r').is_empty());
        assert!(ui.document_aux(0, false).is_empty());
        ui.config.document_filter = "all".into();
        ui.edit_buffer.push('x');
        assert!(ui.on_char('\r').is_empty());
        assert!(ui.document_aux(0, true).is_empty());
        ui.documents.as_mut().unwrap().pressed = Some((r"C:\sample.pdf".into(), 0., 0.));
        assert!(ui.on_mouse_move(20., 20.).is_empty());
        assert!(matches!(
            ui.on_char('\x1b').first(),
            Some(UiEffect::CloseDocuments(true))
        ));
    }

    #[test]
    fn search_hover_prewarms_and_only_click_release_inside_opens() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.expanded = true;
        ui.expanded_panel = ExpandedPanel::Quick;
        ui.widgets.push(HitItem {
            rect: RectF {
                x: 0.,
                y: 0.,
                w: 90.,
                h: 30.,
            },
            action: WidgetAction::DocumentLauncher,
        });
        assert!(matches!(
            ui.on_mouse_move(15., 15.).as_slice(),
            [UiEffect::PrewarmDocuments]
        ));
        assert!(ui.on_mouse_move(20., 15.).is_empty());
        assert!(ui.on_mouse_down(20., 15.).0.is_empty());
        assert!(ui.on_mouse_up(100., 15.).is_empty());
        ui.on_mouse_down(20., 15.);
        assert!(matches!(
            ui.on_mouse_up(20., 15.).as_slice(),
            [UiEffect::DocumentLauncher]
        ));
        assert!(ui.on_mouse_up(20., 15.).is_empty());
        ui.widgets[0].action = WidgetAction::DocumentIndexGuide;
        ui.on_mouse_down(20., 15.);
        ui.on_mouse_up(110., 15.);
        assert!(!ui.show_index_guide);
        ui.on_mouse_down(20., 15.);
        assert!(matches!(ui.on_mouse_up(20., 15.).as_slice(), [UiEffect::RefreshIndex]));
        assert!(ui.show_index_guide);
        ui.index_refresh_at = Some(Instant::now());
        ui.expanded = false;
        assert!(!ui.tick(0.01).iter().any(|e| matches!(e, UiEffect::RefreshIndex)));
        ui.expanded = true;
        assert!(ui.tick(0.01).iter().any(|e| matches!(e, UiEffect::RefreshIndex)));
        assert!(!ui.tick(0.01).iter().any(|e| matches!(e, UiEffect::RefreshIndex)));
        ui.widgets[0].action = WidgetAction::DocumentHelp(false);
        ui.on_mouse_down(20., 15.);
        assert!(matches!(ui.on_mouse_up(20., 15.).as_slice(), [UiEffect::DocumentHelp(false)]));
        ui.widgets[0].action = WidgetAction::DocumentSetup;
        assert!(ui.on_mouse_down(20., 15.).0.is_empty());
        assert!(ui.on_mouse_up(110., 15.).is_empty());
        ui.on_mouse_down(20., 15.);
        assert!(matches!(
            ui.on_mouse_up(20., 15.).as_slice(),
            [UiEffect::DocumentSetup]
        ));
    }

    #[test]
    fn quick_capture_ctrl_a_ctrl_v_ctrl_backspace() {
        let hw = HardwareProfile {
            detected_refresh_hz: 60,
            effective_fps_target: 60,
            effective_hit_test_hz: 60,
            cpu_cores: 4,
            total_ram_gb: 8.0,
            app_ram_mb: 10.0,
        };
        let mut ui = UiState::new(AppConfig::default(), hw);
        ui.open_quick_capture();
        for c in "hello world".chars() {
            let _ = ui.on_char(c);
        }
        assert_eq!(ui.edit_buffer, "hello world");

        // Ctrl+Backspace deletes the trailing word ("world")
        let _ = ui.on_char('\x7f');
        assert_eq!(ui.edit_buffer, "hello ");

        // Ctrl+A selects all; typing or pasting replaces the buffer
        let _ = ui.on_char('\x01');
        assert!(ui.edit_select_all);

        let fx_paste = ui.on_char('\x16');
        assert!(matches!(
            fx_paste.as_slice(),
            [UiEffect::PasteIntoFocusedField]
        ));
        ui.paste_into_focused_field("line 1\nline 2");
        assert_eq!(ui.edit_buffer, "line 1 line 2");
        assert!(!ui.edit_select_all);

        // Ctrl+A followed by Backspace clears the whole buffer
        let _ = ui.on_char('\x01');
        let _ = ui.on_char('\x08');
        assert!(ui.edit_buffer.is_empty());
        assert!(!ui.edit_select_all);
    }
}
