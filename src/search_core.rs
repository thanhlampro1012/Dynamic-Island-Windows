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
    let chars = mapped(text);
    let haystack: Vec<_> = chars.iter().map(|(_, c)| *c).collect();
    std::iter::once(query)
        .chain(query.split_whitespace())
        .find_map(|q| {
            let needle: Vec<_> = mapped(q).into_iter().map(|(_, c)| c).collect();
            if needle.is_empty() {
                return None;
            }
            let i = haystack.windows(needle.len()).position(|s| s == needle)?;
            Some((
                chars[i].0,
                chars.get(i + needle.len()).map_or(text.len(), |c| c.0),
            ))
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

fn mapped(text: &str) -> Vec<(usize, char)> {
    let mut out = Vec::new();
    for (at, c) in text.char_indices() {
        if ('\u{300}'..='\u{36f}').contains(&c) {
            continue;
        }
        if c.is_whitespace() {
            if out.last().is_some_and(|&(_, c)| c == ' ') {
                continue;
            }
            out.push((at, ' '));
        } else {
            out.push((at, plain(c)));
        }
    }
    out
}
pub fn folded(s: &str) -> String {
    mapped(s).into_iter().map(|(_, c)| c).collect()
}
pub fn read_reply(
    lines: &std::sync::mpsc::Receiver<String>,
    id: u64,
    timeout: std::time::Duration,
) -> Result<serde_json::Value, String> {
    let end = std::time::Instant::now() + timeout;
    loop {
        let left = end
            .checked_duration_since(std::time::Instant::now())
            .ok_or("Kensaku timeout")?;
        let line = lines
            .recv_timeout(left)
            .map_err(|e| format!("Kensaku · {e}"))?;
        let msg: serde_json::Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if msg.get("id").is_none() && msg["method"].is_string() {
            continue;
        }
        match msg["id"].as_u64() {
            Some(old) if old < id => continue,
            Some(n) if n == id => {
                return msg.get("result").cloned().ok_or_else(|| {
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
