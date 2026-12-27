pub use crate::search_core::highlight;
use crate::search_core::{accent_pattern, folded, read_reply};
// One read-only Kensaku MCP session per open search panel.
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
    #[serde(default)]
    pub modified: u64,
}

#[derive(Debug)]
pub enum Task {
    Warm,
    Find(String, String),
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
    fn accent_hint_is_limited_to_the_same_phrase_and_filter() {
        let previous = ("Cơ sở dữ liệu".to_string(), "ext:pdf".to_string());
        assert_eq!(
            accent_hint(&previous, "CO SO DU LIEU", "ext:pdf"),
            Some("Cơ sở dữ liệu")
        );
        assert_eq!(accent_hint(&previous, "co so du lieu", "ext:docx"), None);
        assert_eq!(accent_hint(&previous, "co so", "ext:pdf"), None);
        assert_eq!(accent_hint(&previous, "cơ sở dữ liệu", "ext:pdf"), None);
        assert_eq!(accent_hint(&("bản".into(), "".into()), "ban", ""), None);
    }

    #[test]
    fn known_install_cli_paths_checks_standard_windows_dirs() {
        let paths = known_install_cli_paths(
            Some(PathBuf::from(r"C:\Users\demo\AppData\Local")),
            Some(PathBuf::from(r"C:\Program Files")),
            Some(PathBuf::from(r"C:\Program Files (x86)")),
        );
        assert_eq!(
            paths,
            vec![
                PathBuf::from(r"C:\Users\demo\AppData\Local\Programs\Kensaku\kensaku-cli.exe"),
                PathBuf::from(r"C:\Program Files\Kensaku\kensaku-cli.exe"),
                PathBuf::from(r"C:\Program Files (x86)\Kensaku\kensaku-cli.exe"),
            ]
        );
    }

    #[test]
    #[ignore = "set KENSAKU_CLI, KENSAKU_DATA_DIR and DOCUMENT_SEARCH_TEST_PDF to an isolated indexed PDF containing 'cơ sở dữ liệu'"]
    fn indexed_pdf_via_stdio() {
        let path = PathBuf::from(env::var_os("DOCUMENT_SEARCH_TEST_PDF").unwrap());
        let mut c = Client::open(Duration::from_secs(8)).unwrap();
        for query in ["cơ sở dữ liệu", "co so du lieu"] {
            let started = std::time::Instant::now();
            let first = std::cell::Cell::new(None);
            let hits = c
                .search(
                    query,
                    "",
                    || true,
                    |rows| {
                        if first.get().is_none() && !rows.is_empty() {
                            first.set(Some(started.elapsed()));
                        }
                    },
                )
                .unwrap();
            eprintln!(
                "Warm MCP first match for {query:?}: {:?}",
                first.get().unwrap()
            );
            let hit = hits.iter().find(|h| h.path == path).expect("indexed PDF");
            let snippet = hit.snippet.as_deref().unwrap();
            assert!(snippet.contains("cơ sở dữ liệu"), "{snippet:?}");
            assert!(c
                .excerpt(&hit.path, "cơ sở dữ liệu", 128)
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
    pub filter: String,
    pub stale: bool,
    pub pressed: Option<(PathBuf, f32, f32)>,
    pub dragging: bool,
    pub input_paint_started: Option<std::time::Instant>,
    pub search_started: Option<std::time::Instant>,
    pub help: Option<bool>,
    pub opened: Option<std::time::Instant>,
    pub arrived: Option<std::time::Instant>,
    pub opening: Option<PathBuf>,
    pub reduced: bool,
    pub pending: bool,
    pub error: String,
}

pub const FILTERS: [(&str, &str); 6] = [
    ("all", ""),
    ("pdf", "ext:pdf"),
    ("docx", "ext:docx"),
    ("xlsx", "type:sheet"),
    ("pptx", "type:presentation"),
    ("image", "type:image"),
];
pub struct Worker {
    tx: Sender<(u64, Task)>,
    latest: Arc<AtomicU64>,
    pub replies: Receiver<(u64, Result<Output, String>)>,
}

impl Worker {
    pub fn start(timeout: Duration, wake: impl Fn() + Send + 'static) -> Self {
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
                        client = Some(Client::open(timeout)?);
                    }
                    let client = client.as_mut().unwrap();
                    match task {
                        Task::Warm => Ok(Output::Hits(Vec::new())),
                        Task::Find(query, filter) => Ok(Output::Hits(client.search(
                            &query,
                            &filter,
                            || wanted.load(Ordering::Acquire) == id,
                            |hits| {
                                if send.send((id, Ok(Output::Hits(hits.to_vec())))).is_ok() {
                                    wake();
                                }
                            },
                        )?)),
                        Task::Preview { path, query } => {
                            Ok(Output::Preview(client.excerpt(&path, &query, 128)?))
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

struct Client {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    id: u64,
    timeout: Duration,
    last_accented: Option<AccentMatches>,
}

// Chỉ giữ ba đường dẫn trong phiên MCP. Đọc và xác minh lại trước khi hiển thị.
struct AccentMatches {
    key: (String, String),
    files: Vec<(PathBuf, u64)>,
}

fn accent_hint<'a>(previous: &'a (String, String), query: &str, scope: &str) -> Option<&'a str> {
    (scope == previous.1
        && query.is_ascii()
        && query.split_whitespace().nth(1).is_some()
        && query.bytes().all(|b| b.is_ascii_alphabetic() || b == b' ')
        && folded(&previous.0) == folded(query))
    .then_some(previous.0.as_str())
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn known_install_cli_paths(
    local_app_data: Option<PathBuf>,
    program_files: Option<PathBuf>,
    program_files_x86: Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut out = Vec::with_capacity(3);
    if let Some(dir) = local_app_data.filter(|p| p.is_absolute()) {
        out.push(dir.join("Programs").join("Kensaku").join("kensaku-cli.exe"));
    }
    if let Some(dir) = program_files.filter(|p| p.is_absolute()) {
        out.push(dir.join("Kensaku").join("kensaku-cli.exe"));
    }
    if let Some(dir) = program_files_x86.filter(|p| p.is_absolute()) {
        out.push(dir.join("Kensaku").join("kensaku-cli.exe"));
    }
    out
}

fn cli_path() -> Option<PathBuf> {
    env::var_os("KENSAKU_CLI")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .or_else(|| {
            Some(env::current_exe().ok()?.with_file_name("kensaku-cli.exe")).filter(|p| p.is_file())
        })
        .or_else(|| {
            env::split_paths(&env::var_os("PATH")?)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("kensaku-cli.exe"))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            known_install_cli_paths(
                env::var_os("LOCALAPPDATA").map(PathBuf::from),
                env::var_os("ProgramFiles").map(PathBuf::from),
                env::var_os("ProgramFiles(x86)").map(PathBuf::from),
            )
            .into_iter()
            .find(|p| p.is_file())
        })
        .filter(|p| p.is_absolute())
}

pub fn open_kensaku() -> bool {
    cli_path()
        .map(|p| p.with_file_name("kensaku.exe"))
        .filter(|p| p.is_file())
        .is_some_and(|p| std::process::Command::new(p).spawn().is_ok())
}
impl Client {
    fn open(timeout: Duration) -> Result<Self, String> {
        let path = cli_path().ok_or("kensaku-cli.exe · PATH / KENSAKU_CLI")?;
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
            timeout,
            last_accented: None,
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

    fn hits(
        &mut self,
        query: &str,
        scope: &str,
        limit: u8,
        current: &impl Fn() -> bool,
    ) -> Result<Vec<Hit>, String> {
        let mut hits = Vec::new();
        let mut args = json!({"query":format!("{scope} {query}"),"page_size":if scope.is_empty(){50}else{limit}});
        while current() {
            let data = self.call("search", args.clone())?;
            let rows: Vec<Hit> =
                serde_json::from_value(data["results"].clone()).map_err(|e| e.to_string())?;
            for h in rows {
                if h.path.is_absolute()
                    && (!scope.is_empty()
                        || matches!(
                            h.path
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase()
                                .as_str(),
                            "pdf"
                                | "doc"
                                | "docx"
                                | "txt"
                                | "md"
                                | "rtf"
                                | "xls"
                                | "xlsx"
                                | "csv"
                                | "ppt"
                                | "pptx"
                                | "jpg"
                                | "jpeg"
                                | "png"
                                | "bmp"
                                | "gif"
                                | "webp"
                                | "epub"
                                | "odt"
                                | "ods"
                                | "odp"
                        ))
                {
                    hits.push(h);
                    if hits.len() == limit as usize {
                        return Ok(hits);
                    }
                }
            }
            let Some(next) = data["next_cursor"].as_str() else {
                break;
            };
            if args["cursor"] == next {
                break;
            }
            args["cursor"] = json!(next);
        }
        Ok(hits)
    }

    fn excerpt(
        &mut self,
        path: &std::path::Path,
        query: &str,
        budget: u32,
    ) -> Result<String, String> {
        let data = self.call(
            "read_snippet",
            json!({"path":path,"query":query,"max_tokens":budget}),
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
        scope: &str,
        current: impl Fn() -> bool,
        publish: impl Fn(&[Hit]),
    ) -> Result<Vec<Hit>, String> {
        let mut hits = self.hits(query, scope, 6, &current)?;
        let hint = self.last_accented.as_ref().and_then(|p| {
            accent_hint(&p.key, query, scope).map(|q| (q.to_owned(), p.files.clone()))
        });
        if let Some((phrase, files)) = hint {
            // Chừa ít nhất ba vị trí cho kết quả gốc khi cả hai cách viết đều có dữ liệu.
            let mut verified = Vec::new();
            let needle = phrase.to_lowercase();
            for (path, modified) in files {
                if !current() {
                    return Ok(vec![]);
                }
                let snippet = self.excerpt(&path, &phrase, 128).ok();
                if snippet
                    .as_ref()
                    .is_some_and(|s| s.to_lowercase().contains(&needle))
                {
                    verified.push(Hit {
                        path,
                        modified,
                        snippet,
                    });
                }
            }
            hits.retain(|h| !verified.iter().any(|a| a.path == h.path));
            verified.extend(hits.into_iter().take(6 - verified.len()));
            hits = verified;
        }
        if !hits.is_empty() && current() {
            publish(&hits);
        }
        for index in 0..hits.len() {
            let hit = &mut hits[index];
            if !current() {
                return Ok(vec![]);
            }
            if hit.snippet.as_deref().unwrap_or("").is_empty() {
                hit.snippet = self.excerpt(&hit.path, query, 96).ok();
                if current() {
                    publish(&hits);
                }
            }
        }
        if current() && !query.is_ascii() && query.split_whitespace().nth(1).is_some() {
            let needle = query.to_lowercase();
            let files: Vec<_> = hits
                .iter()
                .filter(|h| {
                    h.snippet
                        .as_ref()
                        .is_some_and(|s| s.to_lowercase().contains(&needle))
                })
                .take(3)
                .map(|h| (h.path.clone(), h.modified))
                .collect();
            if !files.is_empty() {
                self.last_accented = Some(AccentMatches {
                    key: (query.to_owned(), scope.to_owned()),
                    files,
                });
            }
        }
        if hits.len() == 6 || !current() {
            return Ok(hits);
        }
        if let Some(pattern) = accent_pattern(&query.to_ascii_lowercase()) {
            // Bound this secondary lookup for interactive typing. Verify the entire
            // accent-folded phrase before inserting any candidate from the token search.
            for mut hit in self.hits(&format!("re:\"{pattern}\""), scope, 6, &current)? {
                if !current() || hits.len() == 6 {
                    break;
                }
                if hits.iter().any(|h| h.path == hit.path) {
                    continue;
                }
                let text = self.excerpt(&hit.path, query, 1024).unwrap_or_default();
                if let Some((start, _)) =
                    highlight(&text, query).filter(|(a, b)| folded(&text[*a..*b]) == folded(query))
                {
                    let from = text[..start]
                        .char_indices()
                        .rev()
                        .nth(32)
                        .map_or(0, |(i, _)| i);
                    hit.snippet = Some(text[from..].chars().take(240).collect());
                    hits.push(hit);
                    publish(&hits);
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
        read_reply(&self.lines, self.id, self.timeout)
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
