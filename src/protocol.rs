use serde::{Deserialize, Serialize};
pub const MAGIC: usize = 0x5057_4845; // "PWHE"
/// Gói tin lớn hơn mức này bị bỏ qua (chống dữ liệu rác).
pub const MAX_BYTES: usize = 16 * 1024;
/// Thời gian tối đa được phép "tạm bỏ qua clipboard" cho 1 yêu cầu.
pub const MAX_QUIET_MS: u64 = 5_000;
const MAX_TITLE: usize = 84;
const MAX_BODY: usize = 280;
const MAX_SHORT: usize = 32;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Wire {
    v: u8,
    app: String,
    kind: String,
    title: String,
    body: String,
    ms: u64,
    group: String,
    tag: String,
    color: String,
    badge: String,
    target: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// Hiện thông báo trên khay thông báo góc dưới-phải (PieWheel, Antigravity, Claude Code, Codex...).
    Notify {
        app: String,
        group: String,
        tag: String,
        color: String,
        badge: String,
        target: String,
        title: String,
        body: String,
        error: bool,
    },
    /// Bỏ qua thay đổi clipboard trong `ms` mili-giây tới.
    ClipQuiet {
        ms: u64,
    },
    /// Mở ô Ghi chú nhanh (thay cho phím tắt toàn máy Ctrl+Shift+N cũ).
    QuickCapture,
    Prewarm,
    DocumentSearch(String, Option<String>),
    /// Tắt / bật micro toàn máy (giao cho MuBar).
    MicMute,
}

/// Gộp nhiều dòng thành 1 dòng ngắn gọn cho HUD.
fn one_line(s: &str, max: usize) -> String {
    let joined = s
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let clean: String = joined.chars().filter(|c| !c.is_control()).collect();
    if clean.chars().count() > max {
        let mut t: String = clean.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    } else {
        clean
    }
}

pub fn parse(bytes: &[u8]) -> Option<Msg> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return None;
    }
    let w: Wire = serde_json::from_slice(bytes).ok()?;
    if w.v != 1 {
        return None;
    }
    match w.kind.as_str() {
        "info" | "error" => {
            let title = one_line(&w.title, MAX_TITLE);
            let body = one_line(&w.body, MAX_BODY);
            if title.is_empty() && body.is_empty() {
                return None;
            }
            Some(Msg::Notify {
                app: one_line(&w.app, MAX_SHORT),
                group: one_line(&w.group, MAX_SHORT),
                tag: one_line(&w.tag, MAX_SHORT),
                color: one_line(&w.color, 16),
                badge: one_line(&w.badge, 4),
                target: one_line(&w.target, MAX_SHORT),
                title,
                body,
                error: w.kind == "error",
            })
        }
        "clip_quiet" => Some(Msg::ClipQuiet {
            ms: w.ms.clamp(1, MAX_QUIET_MS),
        }),
        "quick_capture" => Some(Msg::QuickCapture),
        "prewarm" if w.app == "PieWheel" => Some(Msg::Prewarm),
        "document_search" if w.app == "PieWheel" => Some(Msg::DocumentSearch(
            w.body
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(160)
                .collect(),
            match w.title.as_str() {
                "pdf" | "docx" | "xlsx" | "pptx" | "image" | "all" => Some(w.title),
                _ => None,
            },
        )),
        "mic_mute" => Some(Msg::MicMute),
        _ => None,
    }
}

/// JSON yêu cầu PieWheel mở SnapLens.
pub fn snaplens_request() -> String {
    serde_json::to_string(&Wire {
        v: 1,
        app: "DynamicIsland".into(),
        kind: "snaplens".into(),
        ..Default::default()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prewarm_requires_piewheel_and_filter_is_optional() {
        for (app, expected) in [("PieWheel", Some(Msg::Prewarm)), ("Other", None)] {
            assert_eq!(
                parse(
                    serde_json::json!({"app":app,"kind":"prewarm","v":1})
                        .to_string()
                        .as_bytes()
                ),
                expected
            );
        }
        assert_eq!(
            parse(br#"{"app":"PieWheel","kind":"document_search","v":1,"title":"pdf"}"#),
            Some(Msg::DocumentSearch(String::new(), Some("pdf".into())))
        );
    }

    #[test]
    fn magic_spells_pwhe() {
        assert_eq!(&(MAGIC as u32).to_be_bytes(), b"PWHE");
    }

    #[test]
    fn parses_notify() {
        let m = parse(
            r#"{"v":1,"app":"PieWheel","kind":"info","title":"Nộp bài","body":"Đã nộp Lab3\nBài cũ đã cất vào _DaNop/"}"#
                .as_bytes(),
        );
        assert_eq!(
            m,
            Some(Msg::Notify {
                app: "PieWheel".into(),
                group: String::new(),
                tag: String::new(),
                color: String::new(),
                badge: String::new(),
                target: String::new(),
                title: "Nộp bài".into(),
                body: "Đã nộp Lab3 · Bài cũ đã cất vào _DaNop/".into(),
                error: false,
            })
        );
        let m = parse(r#"{"v":1,"kind":"error","title":"Lỗi"}"#.as_bytes()).unwrap();
        assert!(matches!(m, Msg::Notify { error: true, .. }));
        let ai = parse(
            r##"{"v":1,"app":"Claude Code","group":"claude","tag":"abc123","color":"#D97757","badge":"CC","target":"antigravity","kind":"info","title":"Cần cấp quyền","body":"Chạy pytest"}"##
                .as_bytes(),
        );
        assert_eq!(
            ai,
            Some(Msg::Notify {
                app: "Claude Code".into(),
                group: "claude".into(),
                tag: "abc123".into(),
                color: "#D97757".into(),
                badge: "CC".into(),
                target: "antigravity".into(),
                title: "Cần cấp quyền".into(),
                body: "Chạy pytest".into(),
                error: false,
            })
        );
    }

    #[test]
    fn parses_quiet_and_clamps() {
        assert_eq!(
            parse(br#"{"v":1,"kind":"clip_quiet","ms":1500}"#),
            Some(Msg::ClipQuiet { ms: 1500 })
        );
        assert_eq!(
            parse(br#"{"v":1,"kind":"clip_quiet","ms":999999}"#),
            Some(Msg::ClipQuiet { ms: MAX_QUIET_MS })
        );
    }

    #[test]
    fn document_command_bounds_and_sender() {
        assert!(parse(br#"{"v":1,"app":"Other","kind":"document_search"}"#).is_none());
        let msg = serde_json::json!({"v":1,"app":"PieWheel","kind":"document_search","body":"đ".repeat(190)});
        assert_eq!(
            parse(msg.to_string().as_bytes()),
            Some(Msg::DocumentSearch("đ".repeat(160), None))
        );
    }

    #[test]
    fn parses_island_commands() {
        assert_eq!(
            parse(br#"{"v":1,"app":"PieWheel","kind":"quick_capture"}"#),
            Some(Msg::QuickCapture)
        );
        assert_eq!(parse(br#"{"v":1,"kind":"mic_mute"}"#), Some(Msg::MicMute));
    }

    #[test]
    fn rejects_junk() {
        assert_eq!(parse(b""), None);
        assert_eq!(parse(b"not json"), None);
        assert_eq!(parse(br#"{"v":2,"kind":"info","title":"x"}"#), None);
        assert_eq!(parse(br#"{"v":1,"kind":"rm -rf","title":"x"}"#), None);
        assert_eq!(parse(br#"{"v":1,"kind":"info"}"#), None);
        assert_eq!(parse(&vec![b' '; MAX_BYTES + 1]), None);
    }

    #[test]
    fn long_text_is_trimmed() {
        let body = "a".repeat(500);
        let json = format!(r#"{{"v":1,"kind":"info","title":"t","body":"{body}"}}"#);
        let Some(Msg::Notify { body, .. }) = parse(json.as_bytes()) else {
            panic!()
        };
        assert_eq!(body.chars().count(), MAX_BODY);
        assert!(body.ends_with('…'));
    }

    #[test]
    fn snaplens_request_is_v1() {
        let v: serde_json::Value = serde_json::from_str(&snaplens_request()).unwrap();
        assert_eq!(v["v"], 1);
        assert_eq!(v["kind"], "snaplens");
    }
}
