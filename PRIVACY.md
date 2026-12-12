# Privacy Policy: Rustamic (Dynamic Rust)

_Last updated: December 12, 2026_

Rustamic ("the app") is a Windows desktop utility that shows a Dynamic Island–style overlay with media playback, optional live synced lyrics, volume, clock and system information.

## Clipboard and document search

The app keeps clipboard history in memory. Pinned snippets and file references persist in the local configuration. Treat that file as private.

**Clipboard Mini Preview** (Trợ lý Clipboard nhanh) is enabled by default. The app checks copied text locally for previews such as colors and arithmetic. **Online translation (EN → VI)** is off by default, including when upgrading from versions without this option. When both settings are enabled, the app can automatically send short text that looks like English to Google Translate (`translate.googleapis.com`) over HTTPS. The filter can mistake sensitive text for a phrase. Keep online translation off to use local previews without sending copied text for translation.

Document search uses a local Kensaku index. Island passes the search terms to Kensaku on this device. The index is managed separately by Kensaku. Island saves up to five recent document paths and their usage counts in `config.json`. Dragging a file to another app makes it available to that app.

## Network requests

- Live Synced Lyrics can send track details such as title, artist, album and duration to lyrics services including LRCLIB. The app can query YouTube and YouTube Music to identify videos and use a short hash prefix of the video ID to look up timing information on SponsorBlock. Lyrics may be cached locally.
- Checking for updates contacts GitHub for release information.
- These services can see your IP address. Disabling lyrics leaves other features such as translation available.

## Information processed locally

| Information | Purpose |
|---|---|
| Currently playing media (title, artist, album art, playback position) via Windows Media Session (SMTC) | Show the "Now Playing" view and control playback |
| System volume level, mute state, and active audio output device names (CoreAudio) | Volume HUD, volume slider, and 1-click speaker/headphone output switching |
| Windows Toast notifications & unread social browser tab titles (Instagram, Facebook, Threads, Messenger, Zalo) | Show temporary Dynamic Island notification banners (kept in memory only while displayed, never saved or logged) |
| Camera & Microphone active status flags (`CapabilityAccessManager` / WASAPI capture session state) | Show optional green/orange privacy dots (the app **never** accesses camera video or microphone audio) |
| Foreground window bounds (same monitor) | Optional Fullscreen Auto-Hide during fullscreen games & videos |
| CPU / RAM usage, battery status, display refresh rate | Optional telemetry shown inside the Island |
| Visible browser window titles (only when no media session exists) | Fall back to detecting a playing YouTube tab |

Some media details can also be used for the network requests described above.

## Local settings
Your preferences (theme, size, font, etc.) are saved in a local `config.json` file inside the app's own data folder.

## Contact

For questions, open an issue at https://github.com/thanhlampro1012/Dynamic-Island-Windows/issues. Omit private paths, clipboard contents and configuration files.
