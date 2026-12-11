//! One read-only Kensaku MCP session per open search panel.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Hit {
    pub path: PathBuf,
    pub snippet: Option<String>,
}

#[derive(Debug)]
pub enum Task {
    Find(String),
    Preview { path: PathBuf, query: String },
}

pub enum Output {
    Hits(Vec<Hit>),
    Preview(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_original_unicode_offsets() {
        let s = "Bài: CƠ SỞ DỮ LIỆU.";
        let (a, b) = highlight(s, "co so du lieu").unwrap();
        assert_eq!(&s[a..b], "CƠ SỞ DỮ LIỆU");
        assert_eq!(highlight("đường", "duong"), Some((0, "đường".len())));
        assert!(accent_pattern("ext:pdf").is_none());
    }

    #[test]
    #[ignore = "set KENSAKU_CLI, KENSAKU_DATA_DIR and DOCUMENT_SEARCH_TEST_PDF to an isolated indexed PDF containing 'cơ sở dữ liệu'"]
    fn indexed_pdf_via_stdio() {
        let path = PathBuf::from(env::var_os("DOCUMENT_SEARCH_TEST_PDF").unwrap());
        let mut c = Client::open().unwrap();
        for query in ["cơ sở dữ liệu", "co so du lieu"] {
            let hits = c.search(query, || true, |_| {}).unwrap();
            let hit = hits.iter().find(|h| h.path == path).expect("indexed PDF");
            let snippet = hit.snippet.as_deref().unwrap();
            assert!(snippet.contains("cơ sở dữ liệu"), "{snippet:?}");
            assert!(c
                .excerpt(hit, "cơ sở dữ liệu", 128)
                .unwrap()
                .contains("cơ sở dữ liệu"));
        }
    }
}

#[derive(Default)]
pub struct Panel {
    pub query: String,
    pub hits: Vec<Hit>,
    pub selected: usize,
    pub browsing: bool,
    pub preview: Option<String>,
    pub pending: bool,
    pub error: String,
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
    let letters = |c: char| !('\u{300}'..='\u{36f}').contains(&c);
    let chars: Vec<_> = text.char_indices().filter(|(_, c)| letters(*c)).collect();
    let haystack: Vec<_> = chars.iter().map(|(_, c)| plain(*c)).collect();
    std::iter::once(query)
        .chain(query.split_whitespace())
        .find_map(|q| {
            let needle: Vec<_> = q.chars().filter(|c| letters(*c)).map(plain).collect();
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

pub struct Worker {
    tx: Sender<(u64, Task)>,
    latest: Arc<AtomicU64>,
    pub replies: Receiver<(u64, Result<Output, String>)>,
}

impl Worker {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let (tx, requests) = mpsc::channel();
        let (send, replies) = mpsc::channel();
        let latest = Arc::new(AtomicU64::new(0));
        let wanted = latest.clone();
        thread::spawn(move || {
            let mut client = None;
            while let Ok(mut request) = requests.recv() {
                // Collapse queued keystrokes while the previous request was running.
                while let Ok(newer) = requests.try_recv() {
                    request = newer;
                }
                let (id, task) = request;
                let result = (|| {
                    if client.is_none() {
                        client = Some(Client::open()?);
                    }
                    let client = client.as_mut().unwrap();
                    match task {
                        Task::Find(query) => Ok(Output::Hits(client.search(
                            &query,
                            || wanted.load(Ordering::Acquire) == id,
                            |hits| {
                                if send.send((id, Ok(Output::Hits(hits.to_vec())))).is_ok() {
                                    wake();
                                }
                            },
                        )?)),
                        Task::Preview { path, query } => {
                            let data = client.call(
                                "read_snippet",
                                json!({"path":path,"query":query,"max_tokens":128}),
                            )?;
                            Ok(Output::Preview(
                                data["text"].as_str().ok_or("Invalid snippet")?.to_owned(),
                            ))
                        }
                    }
                })();
                if result.is_err() {
                    client = None;
                }
                if send.send((id, result)).is_err() {
                    break;
                }
                wake();
            }
        });
        Self {
            tx,
            replies,
            latest,
        }
    }

    pub fn invalidate(&self, id: u64) {
        self.latest.store(id, Ordering::Release);
    }
    pub fn request(&self, id: u64, task: Task) {
        self.invalidate(id);
        let _ = self.tx.send((id, task));
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.invalidate(u64::MAX);
    }
}

// Match a whole indexed token. The stock Kensaku analyzer retains Vietnamese accents.
fn accent_pattern(query: &str) -> Option<String> {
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

struct Client {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    id: u64,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Client {
    fn open() -> Result<Self, String> {
        let path = env::var_os("KENSAKU_CLI")
            .map(PathBuf::from)
            .or_else(|| {
                Some(env::current_exe().ok()?.with_file_name("kensaku-cli.exe"))
                    .filter(|p| p.is_file())
            })
            .or_else(|| {
                env::split_paths(&env::var_os("PATH")?)
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join("kensaku-cli.exe"))
                    .find(|p| p.is_file())
            })
            .filter(|p| p.is_absolute())
            .ok_or("kensaku-cli.exe · PATH / KENSAKU_CLI")?;
        let mut child = Command::new(path)
            .arg("mcp")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("kensaku-cli.exe · {e}"))?;
        let input = child.stdin.take().unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let (send, lines) = mpsc::channel();
        thread::spawn(move || loop {
            let mut line = String::new();
            if reader
                .by_ref()
                .take(1024 * 1024)
                .read_line(&mut line)
                .is_err()
                || !line.ends_with('\n')
                || send.send(line).is_err()
            {
                break;
            }
        });
        let mut client = Self {
            child,
            input,
            lines,
            id: 0,
        };
        client.rpc("initialize", json!({"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"DynamicIsland","version":"1"}}))?;
        writeln!(
            client.input,
            "{}",
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})
        )
        .map_err(|e| e.to_string())?;
        Ok(client)
    }

    fn hits(&mut self, query: &str, limit: u8) -> Result<Vec<Hit>, String> {
        let data = self.call(
            "search",
            json!({"query":format!("type:doc {query}"),"page_size":limit}),
        )?;
        let rows: Vec<Hit> =
            serde_json::from_value(data["results"].clone()).map_err(|e| e.to_string())?;
        Ok(rows
            .into_iter()
            .filter(|h| h.path.is_absolute())
            .take(limit as usize)
            .collect())
    }

    fn excerpt(&mut self, hit: &Hit, query: &str, budget: u32) -> Result<String, String> {
        let data = self.call(
            "read_snippet",
            json!({"path":hit.path,"query":query,"max_tokens":budget}),
        )?;
        Ok(data["text"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "))
    }

    fn search(
        &mut self,
        query: &str,
        current: impl Fn() -> bool,
        publish: impl Fn(&[Hit]),
    ) -> Result<Vec<Hit>, String> {
        let mut hits = self.hits(query, 3)?;
        if !hits.is_empty() && current() {
            publish(&hits);
        }
        for hit in &mut hits {
            if !current() {
                return Ok(vec![]);
            }
            if hit.snippet.as_deref().unwrap_or("").is_empty() {
                hit.snippet = self.excerpt(hit, query, 96).ok();
            }
        }
        if hits.len() == 3 || !current() {
            return Ok(hits);
        }
        if let Some(pattern) = accent_pattern(&query.to_ascii_lowercase()) {
            // Bound this secondary lookup for interactive typing. Verify the entire
            // accent-folded phrase before inserting any candidate from the token search.
            for mut hit in self.hits(&format!("re:\"{pattern}\""), 6)? {
                if !current() || hits.len() == 3 {
                    break;
                }
                if hits.iter().any(|h| h.path == hit.path) {
                    continue;
                }
                let text = self.excerpt(&hit, query, 1024).unwrap_or_default();
                let phrase: String = query.chars().map(plain).collect();
                if let Some((start, _)) = highlight(&text, query).filter(|(a, b)| {
                    text[*a..*b]
                        .chars()
                        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
                        .map(plain)
                        .eq(phrase.chars())
                }) {
                    let from = text[..start]
                        .char_indices()
                        .rev()
                        .nth(32)
                        .map_or(0, |(i, _)| i);
                    hit.snippet = Some(text[from..].chars().take(240).collect());
                    hits.push(hit);
                }
            }
        }
        Ok(hits)
    }

    fn rpc(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        writeln!(
            self.input,
            "{}",
            json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params})
        )
        .map_err(|e| e.to_string())?;
        self.input.flush().map_err(|e| e.to_string())?;
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(8))
            .map_err(|e| format!("Kensaku · {e}"))?;
        let msg: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if msg["id"] != self.id {
            return Err("Invalid Kensaku response ID".into());
        }
        msg.get("result").cloned().ok_or_else(|| {
            msg["error"]["message"]
                .as_str()
                .unwrap_or("Invalid Kensaku response")
                .to_owned()
        })
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        let result = self.rpc("tools/call", json!({"name":name,"arguments":args}))?;
        let text = result["content"][0]["text"]
            .as_str()
            .ok_or("Invalid Kensaku response")?;
        if result["isError"] == true {
            return Err(text.chars().take(240).collect());
        }
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}
