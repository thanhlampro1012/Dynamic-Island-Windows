/// WM_CHAR delivers UTF-16 code units, including pairs for supplementary characters.
pub fn input_char(pending: &mut Option<u16>, value: u32) -> Option<char> {
    let high = pending.take();
    match value {
        0xd800..=0xdbff => {
            *pending = Some(value as u16);
            None
        }
        0xdc00..=0xdfff => {
            char::from_u32(0x10000 + ((high? as u32 - 0xd800) << 10) + value - 0xdc00)
        }
        other => char::from_u32(other),
    }
}

fn plain(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ' | 'ặ'
        | 'ẳ' | 'ẵ' => 'a',
        'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => 'e',
        'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
        'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ' | 'ợ'
        | 'ở' | 'ỡ' => 'o',
        'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => 'u',
        'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
        'đ' => 'd',
        c => c,
    }
}

/// Byte range in the original UTF-8 snippet, including combining marks.
pub fn highlight(text: &str, query: &str) -> Option<(usize, usize)> {
    if text.is_empty() || query.trim().is_empty() {
        return None;
    }
    let haystack = folded(text);
    std::iter::once(query)
        .chain(query.split_whitespace().filter(|word| *word != query))
        .find_map(|q| {
            let needle = folded(q);
            if needle.is_empty() {
                return None;
            }
            let start = haystack.find(&needle)?;
            // Recover original byte boundaries only for successful matches.
            let mut offsets = mapped(text).map(|(at, _)| at);
            let from = offsets.nth(haystack[..start].chars().count())?;
            let to = offsets
                .nth(needle.chars().count() - 1)
                .unwrap_or(text.len());
            Some((from, to))
        })
}

// Match a whole indexed token. The stock Kensaku analyzer retains Vietnamese accents.
pub fn accent_pattern(query: &str) -> Option<String> {
    if !query.bytes().all(|c| c.is_ascii_alphabetic() || c == b' ') {
        return None;
    }
    let word = query
        .split_whitespace()
        .filter(|s| s.len() >= 2 && s.contains(['a', 'd', 'e', 'i', 'o', 'u', 'y']))
        .max_by_key(|w| w.len())?;
    let mut regex = String::new();
    for c in word.chars() {
        match c {
            'a' => regex.push_str("[aàáạảãâầấậẩẫăằắặẳẵ]"),
            'e' => regex.push_str("[eèéẹẻẽêềếệểễ]"),
            'i' => regex.push_str("[iìíịỉĩ]"),
            'o' => regex.push_str("[oòóọỏõôồốộổỗơờớợởỡ]"),
            'u' => regex.push_str("[uùúụủũưừứựửữ]"),
            'y' => regex.push_str("[yỳýỵỷỹ]"),
            'd' => regex.push_str("[dđ]"),
            c => regex.push(c),
        }
    }
    (regex.len() <= 512).then_some(regex)
}

fn mapped(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut space = false;
    text.char_indices().filter_map(move |(at, c)| {
        if ('\u{300}'..='\u{36f}').contains(&c) {
            return None;
        }
        let previous_space = space;
        space = c.is_whitespace();
        if space {
            (!previous_space).then_some((at, ' '))
        } else {
            Some((
                at,
                if c.is_ascii() {
                    c.to_ascii_lowercase()
                } else {
                    plain(c)
                },
            ))
        }
    })
}

pub fn folded(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    result.extend(mapped(s).map(|(_, c)| c));
    result
}

pub fn read_reply(
    lines: &std::sync::mpsc::Receiver<String>,
    id: u64,
    timeout: std::time::Duration,
) -> Result<serde_json::Value, String> {
    read_reply_while(lines, id, timeout, || true)
}

/// Poll the generation while waiting for a slow search. The caller must
/// discard the session on cancellation because its child may still be busy.
pub fn read_reply_while(
    lines: &std::sync::mpsc::Receiver<String>,
    id: u64,
    timeout: std::time::Duration,
    current: impl Fn() -> bool,
) -> Result<serde_json::Value, String> {
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    // Give a short request time to finish so rapid edits can reuse the
    // warm CLI instead of repeatedly spawning it. Discard stale rows upstream.
    let started = std::time::Instant::now();
    let end = started + timeout;
    loop {
        let left = end
            .checked_duration_since(std::time::Instant::now())
            .ok_or("Kensaku timeout")?;
        if started.elapsed() >= Duration::from_millis(100) && !current() {
            return Err("Search superseded".into());
        }
        let line = match lines.recv_timeout(left.min(Duration::from_millis(40))) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(e) => return Err(format!("Kensaku · {e}")),
        };
        let mut msg: serde_json::Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if msg.get("id").is_none() && msg["method"].is_string() {
            continue;
        }
        match msg["id"].as_u64() {
            Some(old) if old < id => continue,
            Some(n) if n == id => {
                return msg
                    .get_mut("result")
                    .map(serde_json::Value::take)
                    .ok_or_else(|| {
                        msg["error"]["message"]
                            .as_str()
                            .unwrap_or("Invalid Kensaku response")
                            .into()
                    })
            }
            _ => return Err("Invalid Kensaku response ID".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn highlight_maps_folded_matches_to_original_bytes() {
        let text = "📄  Đề   co\u{31b} so\u{31b}\u{309}!";
        for (q, expected) in [
            ("de co so", "Đề   co\u{31b} so\u{31b}\u{309}"),
            ("missing cơ", "co\u{31b}"),
            ("sở!", "so\u{31b}\u{309}!"),
            ("📄", "📄"),
        ] {
            let (from, to) = highlight(text, q).unwrap();
            assert_eq!(&text[from..to], expected);
        }
        assert_eq!(highlight(text, "  "), None);
        assert_eq!(highlight(text, "\u{301}"), None);
    }

    #[test]
    fn utf16_keyboard_and_composed_vietnamese() {
        let mut high = None;
        let text = "Đề 📄: co\u{31b} so\u{31b}\u{309}";
        let got: String = text
            .encode_utf16()
            .filter_map(|c| input_char(&mut high, c as u32))
            .collect();
        assert_eq!(got, text);
        assert_eq!(folded(&got), folded("Đề 📄: cơ sở"));
    }

    #[test]
    fn superseded_search_stops_waiting_on_a_silent_server() {
        let (_tx, rx) = std::sync::mpsc::channel();
        let active = std::cell::Cell::new(true);
        let result = read_reply_while(&rx, 1, std::time::Duration::from_secs(2), || {
            active.replace(false)
        });
        assert_eq!(result.unwrap_err(), "Search superseded");
    }

    #[test]
    fn current_search_still_obeys_its_deadline() {
        let (_tx, rx) = std::sync::mpsc::channel();
        let result = read_reply(&rx, 1, std::time::Duration::from_millis(55));
        assert_eq!(result.unwrap_err(), "Kensaku timeout");
    }

    #[test]
    fn read_reply_skips_notifications_and_stale_ids() {
        let (tx, rx) = std::sync::mpsc::channel();
        for s in [
            r#"{"method":"notifications/progress"}"#,
            r#"{"id":4,"result":"old"}"#,
            r#"{"id":5,"result":"new"}"#,
        ] {
            tx.send(s.into()).unwrap();
        }
        assert_eq!(
            read_reply(&rx, 5, std::time::Duration::from_secs(1)).unwrap(),
            "new"
        );
    }
    #[test]
    fn folded_phrase() {
        let text = "Cơ  sở dữ liệu";
        assert_eq!(highlight(text, "co   so"), Some((0, "Cơ  sở".len())));
        assert_eq!(folded(text), "co so du lieu");
        assert!(accent_pattern("lieu").is_some());
    }
}
