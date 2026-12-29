# Changelog

All notable changes to **Rustamic (Dynamic Rust)** are documented in this file.

## v1.11.1 (2026-12-29)

- Tin chat từ facebook.com hiện tên và icon Messenger. Thông báo khác của Facebook như bình luận, lượt thích, lời mời kết bạn vẫn ghi Facebook.
- Bấm vào tin đó sẽ mở đúng cửa sổ đang có tab Facebook.

## v1.11.0 (2026-12-28)

- Bản phát hành đầu tiên của Trung tâm Thông báo, thay cho v1.10.0. App bỏ viên thuốc cạnh trên, điều khiển nhạc, lời bài hát và Live Activity để tập trung vào thông báo, tìm tài liệu và ghi chú nhanh.
- Gồm mọi thay đổi từ v1.8.1 tới v1.9.5 bên dưới. Các bản đó chỉ dùng nội bộ và không liên quan tới bản v1.9.0 từng phát hành trên GitHub.
- Tin Messenger mở facebook.com/messages vì messenger.com đã ngừng phần chat trên web.

## v1.9.5 (2026-12-28)

- Trong danh sách `+N`, mỗi khối có lại màu nền riêng của app, cùng kiểu với popup. Tên app chuyển sang màu chữ chính để luôn rõ trên nền màu.

## v1.9.4 (2026-12-28)

- Nút gom `+N` tách tin theo từng app: mỗi app một khối có icon, tên, số tin và nút *Đọc hết* riêng. App nhắn tin đứng trước. Trước đây tin của mọi app nằm chung một danh sách theo giờ.
- Giao diện tối có nền gần đen, viền sáng ở đỉnh và đáy, màu app phủ nhẹ hơn. Khi Windows bật hiệu ứng trong suốt, độ đục mặc định vẫn đủ để đọc chữ phụ.

## v1.9.3 (2026-12-28)

- Reply chỉ tự gõ khi tiêu đề cửa sổ có đúng tên người nhận. Nếu không chắc, app mở ứng dụng, chép sẵn câu trả lời và báo "Đã chép · chọn đúng người rồi Ctrl+V". Trước đây `Enter` có thể điền vào cuộc trò chuyện Zalo đang mở, dù là của người khác.
- Chờ nhả `Ctrl`, `Shift`, `Alt`, `Win` và `Enter` rồi mới gõ. Trước đây giữ `Ctrl` hơi lâu làm mất chữ mà app vẫn báo thành công.
- Nhận đúng tên khi tiêu đề có số tin chưa đọc, như "(1) Minh Anh | Messenger".
- Luôn báo khi Reply chưa gõ xong, và giữ bản nháp trên tin đó.

## v1.9.2 (2026-12-28)

- Nhận tin mới sau vài trăm ms thay vì vài giây. App chỉ đọc số thứ tự tin mới từ dữ liệu thông báo của Windows, không hỏi lại cả danh sách mỗi 1,5 giây, nên dịch vụ thông báo của Windows không còn tốn CPU liên tục.
- Vẽ đúng nhịp màn hình (vsync). Popup trượt vào, trượt ra bằng bộ dựng hình của Windows.
- Nhiều tin tới liền nhau: popup đứng yên và đổi nội dung, không trượt lại từ đầu.
- Popup đầu tiên trượt đủ từ đầu thay vì nhảy vào giữa chừng.

## v1.9.1 (2026-12-28)

- Mọi app hiện icon gốc do Windows cung cấp, gồm app Microsoft Store, app web đã cài và thông báo hệ thống. Chữ viết tắt chỉ còn dùng khi app không có icon.
- Icon nạp ở luồng nền để popup không khựng. Icon dạng ô phủ kín đĩa tròn, icon tối màu có đĩa sáng.
- Nội dung tin không còn làm nhận nhầm app: tin Telegram nhắc tới "Zalo" vẫn là Telegram.
- Vẽ lại logo GitHub và YouTube cho đúng bản gốc.

## v1.9.0 (2026-12-28)

### Mới

- **Cài đặt** trong menu khay, có popup xem trước: giao diện, màu nhấn, cỡ chữ, độ đục của nền, thời gian hiện popup, Không làm phiền, giảm chuyển động, ẩn banner trùng và ngôn ngữ.
- **Lịch sử thông báo** giữ tối đa 50 tin gần nhất trong RAM, mất khi thoát app.
- **Không làm phiền**: tin vẫn vào khay và lịch sử, chỉ không hiện popup.
- **Giao diện sáng**, tự theo Windows. Hỗ trợ chế độ tương phản cao. Nền tô đặc khi Windows tắt hiệu ứng trong suốt.

### Sửa lỗi

- Ghi chú nhanh và Reply giữ lại chữ đang gõ khi đóng bằng `Esc`. Ghi chú nhanh cũng giữ chữ khi mất focus.
- Tin đến lúc đang xem toàn màn hình không còn bị bỏ qua.
- Chữ to không còn bị cắt chân chữ và dấu nặng. Popup cao thêm theo `fontScale`, kích thước mặc định giữ nguyên.
- Emoji hiện đủ màu.
- Tìm tài liệu không còn tô sáng một phần của từ khác.

### Giao diện

- Bốn cỡ chữ và một bảng 12 màu dùng chung. Chữ trên nút tự chọn trắng hoặc đen theo màu nền. Tin lỗi có thêm biểu tượng, không chỉ dựa vào màu.
- Trong bảng tìm tài liệu, các nút không còn che tên tệp.

## v1.8.1 (2026-12-27)

- Giảm số lần kiểm tra taskbar khi chuột ở xa. Làm mới vị trí và tần số màn hình sau Sleep/Wake, đổi DPI và khi Explorer khởi động lại. Thử tạo lại renderer nếu GPU mất kết nối lúc giao diện đứng yên.
- Khắc phục popup kẹt khi rê thẳng sang icon. Giữ ID tin cũ khi Windows chỉ trả một phần danh sách và thử đọc lại tin chưa có nội dung.
- Reply kiểm tra kỹ hơn tên app và người nhận, giữ nguyên cặp UTF-16 của emoji khi nhập.
- Tìm kiếm giữ tối đa ba kết quả đã xác minh khi nhập lại cụm từ không dấu với cùng bộ lọc trong phiên Kensaku.
- Bổ sung script đo độ ổn định và test hồi quy. Giữ nguyên kích thước popup, icon và màu kính theo app.

## v1.8.0 (2026-12-12)

- Tìm tài liệu từ PieWheel, tab Nhanh hoặc menu khay. Bảng kết quả hỗ trợ bộ lọc, lịch sử mở, trích đoạn, kéo tệp, mở thư mục và chép đường dẫn.
- Tái sử dụng phiên Kensaku MCP trong 60 giây, hiển thị kết quả trước khi bổ sung trích đoạn và khôi phục sau phản hồi đến trễ.
- Tôn trọng cài đặt giảm chuyển động. Logic tìm tiếng Việt và giao thức IPC có bộ test chạy độc lập với Win32.

## [v1.7.0] - 2026-12-09

### Added
- **PieWheel integration** (`src/piewheel_link.rs`): Island receives PieWheel results over `WM_COPYDATA` (`dwData = "PWHE"`, JSON v1) and shows them as a new `PieWheel` system HUD (✓ accent / red dot for errors, 400 px wide). Returns `0` while the Island is hidden so PieWheel falls back to its tray balloon.
- **Clipboard quiet window**: PieWheel can ask the Island to ignore `WM_CLIPBOARDUPDATE` for up to 5 s while Text Tools copy/paste temporary text, keeping Clip history and Mini Preview clean.

### Removed
- **All global hotkeys** (`Ctrl+Shift+M` mic mute, `Ctrl+Shift+N` quick capture, `Ctrl+Shift+I` show/hide). They stole common shortcuts from Chrome / Edge / VS Code / Teams. The features stay reachable from the tray menu (new *Quick Capture & Timer* item), the mic dot / *Quick* tab, and PieWheel's 6 o'clock sub-wheel chips (`quick_capture` / `mic_mute` over `WM_COPYDATA`).

### Changed
- **Quick Toggle "Screenshot"** now opens PieWheel SnapLens (OCR / QR / pin / table) when PieWheel is running (granting it foreground via `AllowSetForegroundWindow`), falling back to `ms-screenclip:`.
- `WM_COPYDATA` is allowed through UIPI (`ChangeWindowMessageFilterEx`) so the link works when either app runs elevated.

## [v1.6.3] - 2026-12-08

### Changed
- **UI polish** (`56d045e`): top 6-tab bar in the expanded Island, scrollable clipboard list with auto-paste, Quick Capture shortcuts (removed again in v1.7.0), and the full GitHub Dark Dimmed theme in Studio.

## [v1.6.2] - 2026-12-08

### Changed
- **Windows specialization** (`a0626bc`): codebase specialized for Windows, with the GitHub Dark Dimmed theme and 6 productivity tools.
- README uses the native GitHub Actions CI badge (`86d4586`).

## [v1.6.1] - 2026-12-08

### Fixed
- **Top-Edge Auto-Hide Hover Oscillation** (#20): Extended `hover_hit_rect()` up to `y = 0` while revealed (bridging the top bezel gap) and smoothly faded compact pill text while tucking into the top-edge handle so holding the cursor at the top screen edge never oscillates open/closed.
- **Sequential Multi-Line Karaoke Sweep** (#20): Fixed 1-line compact Karaoke mode sweeping wrapped 2-line sentences simultaneously — now sweeps sub-line 1 left-to-right from 0%→100% first, then seamlessly sweeps sub-line 2 (and any subsequent sub-lines).
- **SponsorBlock MV / Lyric Video Alignment & YouTube Web Lookup** (#20): Fixed YouTube Music videos (including `[Official Lyric Video]` and long cinematic MV intros like 54s+ intros) staying unshifted when LRCLIB holds an unshifted record tagged with the MV's duration or when playing from a background browser tab — now queries `www.youtube.com/youtubei/v1/search?prettyPrint=false` with clean `{title} {artist}` (1.5 MB POST cap, penalizing unofficial karaoke/beat/cover uploads and falling back to YouTube Music search), preserves browser `source_hint`s for background tabs, removes the `<= 18s` intro cap on unshifted MV-duration records while keeping the double-shift guard (`last_ts + skip <= music_end - 4s`), and bumps `DISK_CACHE_VERSION` to `9` to auto-refresh stale cached tracks.
- **Cleaner Studio Lyric Transition Row** (#20): Trimmed the crowded 5-pill row down to 4 concise pills (`Fade · Slide · Karaoke · Off` / `Mờ dần · Trượt · Karaoke · Tắt`) so the label and subtitle never clip.

---

## [v1.6.0] - 2026-12-08

### Added
- **Auto-Hide at Top Screen Edge & Magnetic Auto-Snap** (#18):
  - Added optional **Auto-Hide at Top Edge** (`autoHideEdge`) in **Rustamic Studio → Island Behavior** (EN / VI / 中文): when idle at the top edge, the pill smoothly tucks into a slim translucent top-edge handle (sleeping at 0.00% CPU) and glides down immediately on edge hover, Volume/System HUDs, or notifications across Windows, Linux, and macOS.
  - Added **Magnetic Auto-Snap** (`magneticSnap`, enabled by default; hold `Shift` while dragging to bypass) so dragging the Island magnetically snaps to **Top-Center**, **Top-Left**, **Top-Right**, **Taskbar-Left**, bottom work-area, and screen edges.
- **Cross-Platform Performance Overhaul & Direct `swash` Font Pipeline** (#14):
  - Replaced `cosmic-text` / `fontconfig` / `rayon` on Linux & macOS with direct `swash` + `mmap` font loading, dirty-rect tracking, capsule backdrop caching, and zero-swizzle RGBA premul `CGImage` on macOS, cutting Linux idle RAM from ~54 MB down to ~10 MB and active CPU by >10×.
  - Batched the wavy progress bar into a single `draw_polyline` geometry, eliminated duplicate WIC artwork decoding, cached text widths, clipped Direct2D `Clear` to dirty union, and added safe `device_lost` composition target recovery.

### Fixed
- **Compact Pill Number Jitter on Expand/Collapse & Live Updates** (#15):
  - Locked tabular-safe minimum widths (`88:88`, `100%`, `99% · 99%`, `240Hz`) and integer-snapped group offsets inside a fixed compact pill height band with smooth expand/collapse cross-fade, eliminating relative sub-pixel shaking of clock, battery, and CPU/RAM readouts.
- **Chrome `Alt+Tab` 1–2s Intermittent Delay** (#16):
  - Added tight `IUIAutomation2` connection/transaction timeouts (`250ms` / `400ms`), removed full-window `root_el` `FindAll(TreeScope_Descendants)` web DOM fallbacks in favor of strict `no_doc_walker` Chrome-chrome-only traversal, skipped cross-process UIA polling on the actively focused browser window, and moved `EVENT_SYSTEM_FOREGROUND` handling off the WinEvent hook with zero unnecessary `SetWindowPos` calls when top-docked.
- **Pill Stuck in Oversized Empty State After File Drop** (#17):
  - Raised the minimum `ExpandedPanel::Shelf` height (`>= 156 * scale`) and scaled the expanded-panel render threshold (`90 * scale`) so dropping a first file at `0.85x–0.90x` scale never falls through to the idle status line inside an oversized empty container, and armed a graceful auto-collapse + immediate cursor hover re-evaluation after `WM_DROPFILES`.
- **Windows 11 System Tray Overflow Right-Click Menu Reliability**:
  - Deferred tray menu opening via `PostMessageW` (handling both `WM_RBUTTONUP` and `WM_CONTEXTMENU`), temporarily stripped `WS_EX_NOACTIVATE` before `SetForegroundWindow`, and switched to `TPM_RETURNCMD` so right-clicking Rustamic inside the Windows 11 System Tray Overflow flyout reliably displays the menu every time.

### Credits
- Huge thanks to **@Imaginalities** for the massive cross-platform optimization & bug-fix overhaul (#14)! 🙏
- Huge thanks to **hoangf._.cun** for reporting compact pill number jitter (#15)! 🙏
- Huge thanks to **adsk043** for reporting the Chrome `Alt+Tab` delay (#16)! 🙏
- Huge thanks to **alt.dxdiag** for reporting the oversized empty pill after file drop (#17)! 🙏
- Huge thanks to **odd.ynd** for suggesting Auto-Hide at Top Edge and Magnetic Auto-Snap (#18)! 🙏

<p>
  <img src="docs/credits/hoangf._.cun-number-jitter.png" alt="Credit to hoangf._.cun for reporting compact pill number jitter" width="320" />
  <img src="docs/credits/adsk043-chrome-alttab-delay.png" alt="Credit to adsk043 for reporting Chrome Alt+Tab delay" width="320" />
  <img src="docs/credits/alt.dxdiag-file-drop-stuck.png" alt="Credit to alt.dxdiag for reporting file drop stuck oversized state" width="320" />
  <img src="docs/credits/odd.ynd-autohide-autosnap.png" alt="Credit to odd.ynd for suggesting auto-hide and auto-snap" width="320" />
</p>

---

## [v1.5.0] - 2026-12-07

### Added
- **Multi-Page Expanded Island with Vertical Page Rail & Mouse-Wheel Cycling**:
  - Added a 4-page vertical dot indicator rail on the right edge of the expanded Island with mouse-wheel cycling across **Media**, **Focus Timer** (Pomodoro presets + live countdown), **File Drop Shelf** (pin file references & drag-out via native OLE `DoDragDrop`), and **System Monitor** (live CPU %, RAM %, App RAM MB, and 1-click `Trim RAM` — strictly event-driven so it consumes 0% CPU when closed).
  - Replaced top-right panel switches with a dedicated **Lock Position** padlock toggle (`lockPosition`) across Windows, Linux, and macOS to prevent accidental drag-move.
  - Neutralized glass button & card fills to frosted neutral Liquid Glass while preserving the adaptive accent color on typography, icons, progress fills, and active indicators.
- **Native Real-Time WASAPI Loopback Spectrum & Smooth 4-Bar Apple-Style Visualizer**:
  - Pure Win32 WASAPI loopback capture + 64-point radix-2 FFT with 4-sample anti-aliased decimation, global AGC, per-band auto-leveling, and pink-noise tilt compensation powering **Spectrum Bars**, **Beat Orb Pulse**, and **Classic** visualizer styles (zero extra Cargo crates, auto-pauses when media is idle).
- **Wavy Progress Bar, Karaoke Wipe, Notch Shape, System HUDs & Ctrl+Hover Click-Through**:
  - Added animated **Wavy** seekable progress bar, **Karaoke** 1-line wipe lyric transition, **Notch** flush-top bezel shape, **Ctrl+Hover** temporary click-through, and event-driven **System HUDs** (CapsLock/NumLock, laptop brightness, Bluetooth & USB connect/disconnect).
- **Video-ID Synced Lyrics, Apple Music Live Lyrics, Auto Wired/Bluetooth Offset & Per-Song Saved Offset**:
  - Added native **Apple Music** Windows desktop live synced lyrics via hybrid UI Automation + SMTC timeline anchoring.
  - Added **Unison** YouTube `videoId`-keyed community synced lyrics lookup (pure-Rust LRC & TTML parser with exact `<p begin/end>` instrumental breaks, `DISK_CACHE_VERSION = 6`) prioritized before LRCLIB + SponsorBlock.
  - Added automatic **Wired vs. Bluetooth** output detection (`autoBtLyricsOffset`) with separate default offsets, plus **Per-Song Saved Lyric Offset** (`songLyricsOffsets` keyed by `yt:<videoId>` or `title|artist`) with a hover-only `[ - | offset | + ]` quick nudge pill (`±0.5s`, center click to reset) directly on the expanded Lyrics stage.

### Fixed
- **SponsorBlock Live Session Clamping & Album-Art Panel Overlap**:
  - Clamped SponsorBlock non-music intro offsets against actual extra video duration so live sessions / acoustic cuts never overshoot into mid-song lyrics, and fixed album artwork clipping behind Focus/Shelf panels.
- **Release CI Single-Job Fan-In**:
  - Published GitHub Releases in a single fan-in job so cross-platform assets never generate duplicate release notes.

---

## [v1.4.0] - 2026-12-07

### Added
- **100% Pure Rust Native macOS Port (Universal Apple Silicon + Intel `.dmg`)**:
  - Added full native macOS backend (`src/macos/`) powered by `objc2` (`AppKit` floating borderless `NSPanel`, `CALayer` / `CoreGraphics` + `tiny-skia` / `cosmic-text` rendering, `NSStatusBar` menu bar tray), CoreAudio hardware volume & 1-click output device switching, Apple Events + browser tab Now Playing controls (Spotify, Apple Music, Safari, Chrome, Edge, Brave, Arc), `pmset` / `sysctl` system telemetry, Ghost Mode (`NSWindowSharingNone`), and `flock` single-instance enforcement.
  - Added automated `macos-15` CI verification and ad-hoc signed Universal `.dmg` (`arm64` + `x86_64`) release packaging (`Rustamic-vX.Y.Z-macos-universal.dmg`).

### Fixed
- **YouTube MV Non-Music Intro Auto-Alignment & Zero-Lag Lyric Sync**:
  - Added privacy-preserving SponsorBlock `music_offtopic` lookup using a zero-dependency pure-Rust SHA-256 `4`-hex k-anonymity prefix to automatically shift studio LRC timestamps past YouTube Official MV non-music intros and mid-song skits (with double-shift guards so already MV-timed LRC tracks remain untouched).
  - Added `<1ms` active browser YouTube video ID extraction via Windows UI Automation address bar inspection (strictly skipping web DOM) plus a cross-platform YouTube Music search video-ID fallback for background tabs, Linux, and macOS.
  - Removed the legacy `350ms` base lyric delay (`BASE_LYRIC_DELAY_SECS = 0.0`) for exact media-clock alignment, isolated MV vs. Studio Audio lyric cache keys (`DISK_CACHE_VERSION = 4`), and widened `Lyric Sync Offset` to `-5.0s..+5.0s` on the slider (`-60.0s..+60.0s` via direct input).

---

## [v1.3.0] - 2026-12-07

### Added
- **100% Pure Rust Native Linux Port (Wayland & X11)**:
  - Flattened crate layout to repository root with all Linux-only dependencies cleanly isolated under `[target.'cfg(target_os = "linux")'.dependencies]` (Windows binary size & dependencies remain completely unchanged).
  - Added full Linux backend (`src/linux/`) using `tiny-skia`, `cosmic-text`, `image`, `wayland-client` (`zwlr_layer_shell_v1` + KDE `org_kde_kwin_blur`), `x11rb` (X11/XWayland fallback + `XShape` + `RandR`), `zbus` (MPRIS2 media & SNI system tray), PipeWire/PulseAudio (`wpctl`/`pactl`) volume & device switching, `/proc` + `/sys` telemetry, and `flock` single-instance lock.
  - Added automated Linux CI checks (`ubuntu-latest`) and release packaging (`Rustamic-vX.Y.Z-linux-x86_64.tar.gz`) alongside Windows portable `.exe` and Microsoft Store `.msix`.

### Fixed
- **Windows 11 Taskbar Z-Order Behind Start Menu & Compact `36px` Taskbar Fit**:
  - Attached the same-monitor Windows Taskbar (`Shell_TrayWnd` / `Shell_SecondaryTrayWnd`) as Win32 owner (`GWLP_HWNDPARENT`) for the top-level `WS_POPUP` Island while bottom-docked (`expand_up`), keeping the unclipped Island strictly above the Taskbar even when Windows 11 promotes `Shell_TrayWnd` to `ZBID_IMMERSIVE_MOGO` (band 6) on pressing the `Win` key.
  - Added `SWP_NOOWNERZORDER`, `EVENT_SYSTEM_MENUPOPUPEND` hook, self-cancelling burst re-seating, clean owner detach during drag / fullscreen auto-hide / modal tray menu / exit, and `"TaskbarCreated"` re-attachment.
  - Reduced bottom canvas padding (`BOTTOM_PAD = 5.0`) and tightened the `Taskbar Left` idle & 1-line lyrics pill height to `36px` so it sits symmetrically centered (`6px` top & bottom margins, zero overhang) inside the 48px Windows 11 Taskbar.
- **0%-CPU Idle Fix When Live FPS Overlay Is Enabled**:
  - Fixed `show_fps_overlay: true` previously forcing continuous full-refresh-rate (144–240Hz) rendering even while static/idle. The FPS badge now passively measures real animation FPS, schedules a single one-shot reset to `0Hz` after animations settle, and sleeps at 0.00% CPU while idle.
- **Inline Missing-Newline LRC Timestamp Parsing**:
  - Added `split_inline_lrc_segments` in `src/lyrics.rs` (and bumped `DISK_CACHE_VERSION = 3`) so malformed LRCLIB tracks containing multiple `[mm:ss.xx]` timestamps on a single line without newlines split cleanly into individual synced lyric lines.

### Credits
- Huge thanks to **buh_buh.dark** for reporting the Windows 11 Taskbar Z-order occlusion bug when pressing the `Win` key! 🙏

<p>
  <img src="docs/credits/buh_buh.dark-taskbar-zorder.jpg" alt="Credit to buh_buh.dark for reporting Taskbar Z-order issue" width="420" />
</p>

---

## [v1.2.1] - 2026-12-07

### Fixed
- **Single-Instance Enforcement & Multi-Monitor Duplicate Island Hotfix**:
  - Added a process-wide named mutex (`Local\Rustamic_DynamicRust_SingleInstance_v1`) so strictly **one** Rustamic Dynamic Island can ever run at a time across multi-monitor setups, Startup launches, or portable/MSIX installs. Launching Rustamic again now smoothly reveals/expands the existing Island (`WM_APP_REVEAL`) instead of spawning a second window.
  - Added `close_legacy_duplicate_windows` on startup to cleanly close any leftover pre-mutex Rustamic windows from older versions.
  - Added `clamp_window_to_monitor` in both `position_window` and `finalize_drag_drop` so the DirectComposition `WS_EX_NOREDIRECTIONBITMAP` canvas stays strictly within its single target monitor (eliminating 2px top-edge / bezel straddling on 2- and 3-monitor setups) and re-applied `extend_dwm_glass_frame` on `WM_DISPLAYCHANGE` and `WM_DPICHANGED`.

### Credits
- Huge thanks to **inshostline** for reporting the multi-monitor duplicate Island issue on a 3-monitor setup! 🙏

<p>
  <img src="docs/credits/inshostline-triple-monitor.png" alt="Credit to inshostline for reporting duplicate Island on 3-monitor setup" width="420" />
</p>

---

## [v1.2.0] - 2026-12-07

### Added
- **Web Browsing Mode (`Settings Studio -> Lyrics & Media`)**: Optional toggle (English, Tiếng Việt, 中文) that automatically ignores noisy short social/web feed clips (Threads, TikTok, Facebook, Instagram, X/Twitter, Reddit, YouTube Shorts, `< 60s` clips, and unattributed HTML5 web videos) while preserving actively playing browser music, album art, and synced lyrics seamlessly via `PlayingMusicGuard`.
- **Upgraded Native Lyrics Engine** (zero new Cargo crates, pure Win32 WinHTTP):
  - Pooled WinHTTP keep-alive client with bounded retries on HTTP `429` (`Retry-After`) and `502..=504`.
  - Persistent atomic disk cache (`%APPDATA%\DynamicRust\lyrics_cache\`, 14-day found / 3-day negative TTL, 5 MB LRU cap, plus stale-while-outage fallback).
  - Speed-edit detection & consensus duration retiming for `Slowed`, `Slowed + Reverb`, `Sped Up`, `Nightcore`, and `Daycore` tracks.
  - NetEase Cloud Music fallback with bilingual CJK base-title matching and YRC word-level timestamp parsing.
  - Enhanced LRC inline `<mm:ss.xx>` / `[bg: ...]` cleanup, `h:mm:ss.xx` timestamps, credit/notice line filtering, and `> 5s` instrumental break clearing.
- **GitHub Actions CI & Community Templates**: Automated `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release` workflow plus issue/PR/release templates.

### Fixed
- **Lyric Sync Delay (~1s Lag) & Pause Drift**:
  - Replaced coarse position stepping with a smoothed monotonic lyric playback clock (`estimate_pos_at`) using live SMTC `playback_rate` and rate-aware `next_deadline_us()` wake scheduling.
  - Cleared the SMTC convergence anchor while paused or seeking so lyrics never drift out of sync after pausing and resuming.
- **Wrong Lyrics Matching on YouTube & Music Titles**:
  - Added smart YouTube pipe-segment & MV title parsing (e.g., `TRÚC NHÂN ft. RHYMASTIC | VỀ ĐI EM | OFFICIAL PERFORMANCE` → `"VỀ ĐI EM"`, leading `Artist - ` stripping, invisible Unicode removal, remaster/radio-edit cleanup).
  - Enforced strict `track_title_matches` verification against `track_name` only (`>= 60%` mutual word overlap and `<= 25s` duration check) plus LRCLIB `instrumental: true` filtering so unavailable songs hide lyrics cleanly instead of showing a wrong song by the same artist.
- **Chromium Two-Stage Album Art Race & High-Res YouTube Covers**:
  - Added `ThumbnailTracker` to immediately clear the previous track's GPU texture on track change, reject stale previous-track bitmap hashes across unrelated tracks, retry over a 4.5s wall-clock window, and always re-hash on `MediaPropertiesChanged` Event 2.
  - Raised the thumbnail stream limit from `1.5 MB` to `8 MB` (fixing 1280×720 lossless PNG YouTube covers that were previously dropped) and switched to direct `DataReaderLoadOperation` waiting with `1200ms` timeouts.
- **SMTC Session Stability & Tab Navigation**:
  - Added bounded timeouts (`await_op`) to all WinRT SMTC async operations so closing/scrolling browser video tabs can never stall `media-smtc`.
  - Kept session switching strictly backed by real OS SMTC sessions (`GetSessions()`), preventing closed browser tabs from lingering as ghost slots while preserving multi-session `1/2` switching across paused browsers (e.g. Chrome ↔ Edge).
  - Improved Vertical Tabs discovery and paused Spotify Web vs. YouTube tab scoring when clicking the source badge or double-clicking the Island.

### Credits
- Huge thanks to **dinbatrenxega**, **_baothanhbin_**, and **norsche.33** for reporting the lyric matching and ~1s sync delay issues and helping make Rustamic's lyrics engine rock-solid! 🙏

<p>
  <img src="docs/credits/dinbatrenxega-wrong-lyrics.png" alt="Credit to dinbatrenxega for reporting wrong lyrics matching" width="380" />
  <img src="docs/credits/baothanhbin-lyrics-delay.png" alt="Credit to _baothanhbin_ for reporting 1s lyric sync delay" width="380" />
  <img src="docs/credits/norsche33-wrong-song-lyrics.png" alt="Credit to norsche.33 for reporting wrong song lyrics on YouTube MV" width="380" />
</p>

---

## [v1.1.0] - 2026-12-07

### Added
- **Double-Click to Jump to Playing App / Browser Tab**: Double-clicking the Dynamic Island (collapsed pill or expanded Now Playing card — album art, title, lyrics stage, or empty surface) now restores and focuses the active music app or switches straight to the exact playing browser tab (Chrome, Edge, Cốc Cốc, Brave, Firefox, Opera, Vivaldi, Zen, Arc) via cached UI Automation TabStrip matching, plus native desktop/UWP support for Spotify, Apple Music, iTunes, VLC, Tidal, and more.
- **Native Live Synced Lyrics**: Real-time synced lyrics for Spotify, YouTube Music, YouTube MVs, and compatible Windows/web players (excluding Apple Music), powered by Win32 WinHTTP + LRCLIB (zero extra crates, `< 1 MB` binary, 0% idle CPU kernel sleep between lines):
  - Collapsed Lyric Pill with **1 / 2 / 3 visible lines**, **Auto-Fit / Fixed** box modes, **Left / Center / Right** text alignment, optional album art **Icon** toggle, **1-line transition styles** (`Fade`, `Slide`, `Wipe`, `Instant`), **Transition Speed** (`0.30x–2.50x`), and **Lyric Sync Offset** (`-2.0s..+2.0s`).
  - Chromium `ScoreLineBreaker`-inspired DP optimal wrapping (prioritizing balanced 2-line breaks before 3–4 lines, avoiding 1-word orphans, keeping full font size) + expanded **3-line Liquid Glass Live Lyrics stage** inside Now Playing, aspect-preserving center-cropped ambient album backdrop, and smooth ping-pong horizontal marquee so neither lyrics nor long song titles/artists ever truncate with `...`.
  - **Smart YouTube Music/MV Detection & Auto-Hide Fallback**: Automatically parses `"Song - Artist"` and `"Artist - Song"` YouTube MV titles (ignoring third-party uploader channel names and `| Official MV Lyrics` suffixes) with strict duration matching (`<= 22s`), and automatically reverts to the classic compact Dynamic Island pill (hiding lyrics) whenever no synced lyrics are found (e.g., podcasts or gaming videos) or when playing on Apple Music.

### Fixed
- **Playback Sync, Transitions & Window Activation Reliability**:
  - Added frozen/stale SMTC timeline detection (`has_valid_position`) and monotonic playback jitter guards so minor SMTC timestamp jitter never snaps playback progress or lyrics backwards.
  - Filtered out ghost Windows system SMTC sessions (such as Snipping Tool `ScreenSketch` and Xbox Game Bar) and fixed first-click session switching.
  - Upgraded window/tab foreground activation (`bring_window_to_front` with `SwitchToThisWindow` + `AttachThreadInput`) and UIA multi-pattern tab selection so clicking notifications or double-clicking the Island reliably brings the target window/tab to the front from a `WS_EX_NOACTIVATE` overlay.

### Credits
- Huge thanks to **t_hoang487** for suggesting the double-click to jump straight to the playing tab/app feature! 🙏

<p>
  <img src="docs/credits/t_hoang487-doubleclick.png" alt="Credit to t_hoang487 for suggesting double-click to jump to playing tab" width="420" />
</p>

---

## [v1.0.9] - 2026-12-06

### Fixed
- **Multi-Monitor Drag & Persistence**: Fixed an issue where dragging the Dynamic Island onto a secondary monitor (left/right/top/bottom, portrait/vertical displays, or mixed-DPI setups) snapped it back to the primary monitor upon release.
  - Replaced primary-only clamping in `finalize_drag_drop` and `position_window` with full virtual-screen multi-monitor resolution (`MonitorFromPoint(..., MONITOR_DEFAULTTONEAREST)` + `GetDpiForMonitor`).
  - Added backwards-compatible virtual physical coordinates (`customScreenX`/`customScreenY` and `monitorAnchorX`/`monitorAnchorY` in `config.json`) supporting negative coordinates for monitors positioned to the left or above the primary display, while safely falling back to a connected monitor if a display is unplugged (`WM_DISPLAYCHANGE`).
  - Prevented mid-drag `WM_DPICHANGED` snap-backs/ping-ponging across mixed-DPI monitor bezels, guarded hover hit-testing while drag is armed, and handled `WM_CAPTURECHANGED` so drag state never sticks.
  - Kept preset dock positions (`Top Center`, `Top Left`, `Top Right`, `Taskbar Left`) on the monitor where the Island currently lives and automatically adapted refresh rate detection (`detect_monitor_refresh_hz_for_window`) when moving between monitors with different Hz.

### Credits
- Huge thanks to **quativated** for discovering and reporting the multi-monitor drag issue! 🙏

<p>
  <img src="docs/credits/quativated-multimonitor.jpg" alt="Credit to quativated for reporting multi-monitor drag issue" width="420" />
</p>

---

## [v1.0.8] - 2026-12-06

### Fixed
- **System Tray Menu Crash (`RefCell` Re-entrancy)**: Fixed an immediate crash/exit that occurred when right-clicking the Rustamic tray icon and then clicking or right-clicking outside the popup menu.
  - Dropped the `APP_CTX` `RefCell` borrow before invoking Win32's blocking `TrackPopupMenu` modal loop (`tray::show_context_menu`).
  - Added `PostMessageW(hwnd, WM_NULL, ...)` per Microsoft KB135788 for clean menu dismissal and an atomic guard preventing nested tray menus.
  - Hardened all `wnd_proc` and `win_event_proc` callbacks with re-entrancy-safe `try_borrow_mut()` (`with_ctx`).

### Docs
- Added Expanded Liquid Glass Now Playing & Compact Idle Pill preview screenshots to `README.md`.

### Credits
- Huge thanks to **mduc_28** for discovering and reporting the system tray context menu crash! 🙏

---

## [v1.0.7] - 2026-12-06

### Fixed
- **In-Game & Elevated Admin Window Hover**: Added a hybrid `GetCursorPos` watchdog (`TIMER_FALLBACK_HIT_ID`) that automatically boosts from 120ms to 16ms (60Hz) whenever `WM_INPUT` is blocked by games (exclusive Raw Input / anti-cheat) or elevated Admin windows (UIPI), plus `HWND_TOPMOST` reinforcement on hover enter.

---

## [v1.0.6] - 2026-12-06

### Added & Improved
- **Album-Art Adaptive Liquid Glass**: 12-hue saturation-weighted dominant color extraction from active song artwork dynamically tints the entire Liquid Glass capsule.
- **Gapless Track Transitions**: Added 2.2s session/empty-title grace period and transparent-corner browser placeholder icon filtering to prevent Chrome icon flashes or "Ready for Music" flickers when switching tracks.
- **Major Performance, RAM & Binary Overhaul**:
  - Event-driven Raw Input, WinRT SMTC/Notification callbacks, Core Audio callbacks, kernel `RegNotifyChangeKeyValue`, `SetWinEventHook`, and `WM_POWERBROADCAST` (**0.00% idle CPU**, **~11–13 MB RAM**).
  - Cached TabStrip UIA (skips web DOM & Electron apps).
  - Zero-alloc GPU brushes, single-pass `ID2D1BitmapBrush`, WIC `<=160px` album art downscaling, and DXGI `Present1` dirty-rect composition.
  - Subsetted embedded `Inter` & `Plus Jakarta Sans` fonts (**~915 KB** standalone `.exe`).
