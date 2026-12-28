# Privacy Policy: DynamicRust (Rustamic)

_Last updated: December 28, 2026_

DynamicRust (packaged as **Rustamic**) is a 100% offline Windows desktop utility providing a Liquid Glass notification center, local Kensaku document search, and quick markdown note capture.

## Data collection
**The app does not collect, transmit, sell, or share any personal data.**

- 100% offline: no network requests, no telemetry, no analytics, no accounts, and no crash-reporting SDKs.

## Information processed locally (in memory only)
To provide its features, the app accesses the following strictly on your computer:

| Information | Purpose |
|---|---|
| Windows Action Center toast notifications (`UserNotificationListener`) & local IPC notifications (`WM_COPYDATA`) from AI hooks / PieWheel | Display Liquid Glass notification popups, taskbar unread badges, and hover popovers. Kept in RAM only while running; never uploaded. |
| IDs of new notifications in the local Windows notification database (`wpndatabase.db`) | Read-only check for new items. Only the numeric ID is read; the content is fetched through `UserNotificationListener` with the permission you granted. |
| Running window titles, executable paths, foreground window, keyboard focus and app icons | Render icons and check the destination before entering text. Quick Reply uses Windows keyboard input. It cannot confirm delivery to the recipient. If the recipient cannot be confirmed, your reply is placed on the Windows clipboard, replacing its content, so you can paste it yourself. |
| Notification history | The last 50 notifications (sender, app, text, time) are kept in RAM so you can review them. They are never written to disk, are lost on exit, and can be cleared from the history panel. |
| Quick Reply and Quick Note drafts | If you close the box or input fails, reopening it can recover the text from memory. Drafts are never saved to disk and are lost on exit. |
| Foreground window bounds (same monitor) & Taskbar geometry (`Shell_TrayWnd`) | Fullscreen Auto-Hide and 1:1 Auto-Hide Taskbar alignment. |
| Local document search results from Kensaku CLI (stdio MCP) | Display results and snippets. The active MCP session keeps the last matched accented phrase, filter and up to three file paths with modification times in memory. It rechecks snippets if the same phrase is typed without accents. |
| Optional runtime measurement script | A local CSV contains timestamps, process ID, visibility, CPU, memory, handles, threads and responsiveness. The script exits after the selected duration or when that app process exits. |

## Local files & Windows Registry settings
- **Configuration (`%APPDATA%\DynamicRust\config.json`)**: stores user preferences (theme, accent colour, UI scale, font, Do Not Disturb, `notesPath`, up to 5 recent document paths in `recentDocuments`, and `bannerBackup`). If `config.json` becomes corrupted, the app preserves it as `config.json.corrupt.bak` without overwriting your original file.
- **Quick Notes (`%USERPROFILE%\Documents\DynamicIsland_Notes.md` or custom `notesPath`)**: local Markdown file where your Quick Note entries are appended.
- **Windows Notification Banner suppression (`HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\<AUMID>\ShowBanner`)**: when `notifyHideWindowsBanners` is enabled, the app temporarily sets `ShowBanner = 0` for apps whose notifications it handles to avoid duplicate Windows banners, backs up original values in `bannerBackup`, and restores them on exit, Windows shutdown (`WM_ENDSESSION`), or when `notifyHideWindowsBanners` is turned off.
- **Optional external AI agent hook logs**: if you use local hooks (such as `~/.gemini/config/hooks/ai_notify.py`), note that the hook script maintains a small rotated local debug log (`last_run.log`) outside DynamicRust.

## Children
The app does not knowingly collect any information from anyone, including children under 13.

## Contact
Questions: open an issue at https://github.com/AndrewQng/DynamicRust/issues
