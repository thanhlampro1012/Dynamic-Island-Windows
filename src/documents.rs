pub use crate::search_core::highlight;
use crate::search_core::{accent_pattern, folded, read_reply_while};
// One read-only Kensaku MCP session per open search panel.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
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
    Copies(Vec<PathBuf>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicates_are_limited_to_the_selected_group_and_type() {
        let main = r"C:\Docs\report.pdf";
        let other = r"C:\Docs\report (1).pdf";
        let data = json!({"results": [
            {"path": "C:/other.pdf", "group_paths": ["C:/not-related.pdf"]},
            {"path": main, "group_paths": [other, main, other, "C:/bad.exe", "relative.pdf"]}
        ]});
        assert_eq!(group_paths(&data, Path::new(main)), [PathBuf::from(other)]);
        assert_eq!(group_paths(&data, Path::new(other)), [PathBuf::from(main)]);
    }

    #[test]
    fn exact_name_beats_frequency_then_recency_breaks_ties() {
        let mut panel = Panel { query: "db".into(), ..Default::default() };
        let hits = ["db-old.pdf", "db-new.pdf", "db-used.pdf", "db.pdf"].map(|file| Hit {
            path: file.into(), snippet: None, modified: 0,
        });
        let recent = ["db-new.pdf".into(), "db-used.pdf".into()];
        let opens = std::collections::HashMap::from([("db-used.pdf".into(), 3)]);
        panel.accept_hits(hits.to_vec(), &recent, &opens);
        let names: Vec<_> = panel.hits.iter().map(|h| h.path.to_str().unwrap()).collect();
        assert_eq!(names, ["db.pdf", "db-used.pdf", "db-new.pdf", "db-old.pdf"]);
    }

    #[test]
    fn document_results_rank_names_and_preserve_the_browsed_file() {
        let hit = |path: &str| Hit {
            path: PathBuf::from(path),
            snippet: Some("cơ sở".into()),
            modified: 0,
        };
        let a = hit("Term 1/DB/Lecture.pdf");
        let b = hit("Project/DB/Lecture.pdf");
        let exact = hit("Notes/Cơ sở.pdf");
        let partial = hit("Notes/Ôn cơ sở.pdf");
        let mut panel = Panel {
            query: "co so".into(),
            ..Default::default()
        };
        panel.accept_hits(vec![a.clone(), b.clone(), partial.clone()], &[], &Default::default());
        panel.selected = 2;
        panel.browsing = true;
        panel.accept_hits(vec![exact.clone(), partial, b, a.clone()], &[], &Default::default());
        assert_eq!(panel.hits[0].path, exact.path);
        assert_eq!(
            panel.hits[panel.selected].path,
            PathBuf::from("Project/DB/Lecture.pdf")
        );
        assert_eq!(
            PathBuf::from(panel.folder_label(3)),
            PathBuf::from("Term 1/DB")
        );
        assert_eq!(
            PathBuf::from(panel.folder_label(2)),
            PathBuf::from("Project/DB")
        );
    }

    #[test]
    fn first_page_only_for_plain_mixed_tokens() {
        for q in ["fp hw1", "FP-HW2.pdf", "bài lab12"] {
            assert!(needs_first_page(q), "{q}");
        }
        for q in [
            "", "2026", "fp hw", "fp hw 1", "re:hw1", "in:dir1", "\"hw1\"",
        ] {
            assert!(!needs_first_page(q), "{q}");
        }
        assert_eq!(SearchPass::FirstPage.page_size("ext:pdf"), 6);
        assert_eq!(SearchPass::Ranked.page_size("ext:pdf"), 18);
        assert_eq!(SearchPass::FirstPage.page_size(""), 10);
        assert_eq!(SearchPass::Ranked.page_size(""), 50);
    }

    #[test]
    fn refinement_cannot_replace_the_selected_file() {
        let hit = |path: &str| Hit {
            path: path.into(),
            snippet: None,
            modified: 0,
        };
        let mut panel = Panel {
            query: "hw1".into(),
            hits: vec![hit("old.pdf")],
            browsing: true,
            ..Default::default()
        };
        panel.accept_hits(vec![hit("hw1.pdf")], &[], &Default::default());
        assert_eq!(panel.hits[panel.selected].path, Path::new("old.pdf"));
        assert_eq!(panel.hits.len(), 2);
        panel.stale = true;
        panel.accept_hits(vec![hit("new.pdf")], &[], &Default::default());
        assert_eq!(panel.hits, [hit("new.pdf")]);
    }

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
    fn rapid_filter_changes_return_the_latest_pdf() {
        let pdf = PathBuf::from(env::var_os("DOCUMENT_SEARCH_TEST_PDF").unwrap());
        let worker = Worker::start(None, Duration::from_secs(8), || {});
        let soak = env::var("ISLAND_SOAK_SECONDS").ok().map(|value| {
            let secs = value.parse::<u64>().expect("invalid soak duration");
            assert!((1..=14_400).contains(&secs));
            Duration::from_secs(secs)
        });
        let start = std::time::Instant::now();
        let mut samples = Vec::new();
        for round in 0.. {
            let id = round * 4;
            worker.request(id, Task::Find("co".into(), "ext:docx".into()));
            worker.request(id + 1, Task::Find("co so".into(), "type:image".into()));
            worker.invalidate(id + 2);
            let started = std::time::Instant::now();
            worker.request(id + 3, Task::Find("cơ sở dữ liệu".into(), "ext:pdf".into()));
            loop {
                let left = Duration::from_secs(12).saturating_sub(started.elapsed());
                let (generation, response) = worker.replies.recv_timeout(left).unwrap();
                if generation != id + 3 {
                    continue;
                }
                let Output::Hits(rows) = response.unwrap() else {
                    panic!("expected hits")
                };
                assert!(rows.iter().any(|hit| hit.path == pdf));
                assert!(rows.iter().all(|hit| hit
                    .path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))));
                samples.push(started.elapsed());
                break;
            }
            if let Some(duration) = soak {
                if start.elapsed() >= duration {
                    break;
                }
                thread::sleep(duration.saturating_sub(start.elapsed()).min(Duration::from_secs(5)));
            } else if samples.len() == 20 {
                break;
            }
        }
        samples.sort_unstable();
        let n = samples.len();
        eprintln!(
            "{n} bursts, worker first PDF p50 {:?}, p95 {:?}, max {:?}",
            samples[(n - 1) / 2], samples[(n * 95).div_ceil(100) - 1], samples[n - 1]
        );
    }

    #[test]
    #[ignore = "requires a local Kensaku index with the sample PDF"]
    fn indexed_pdf_via_stdio() {
        let path = PathBuf::from(env::var_os("DOCUMENT_SEARCH_TEST_PDF").unwrap());
        assert!(matches!(
            check_setup(None, Duration::from_secs(8)),
            Setup::Index(_, IndexState { files: 1.., .. })
        ));
        let mut c = Client::open(Duration::from_secs(8), &cli_path(None).unwrap()).unwrap();
        for query in [
            "cơ sở dữ liệu",
            "co so du lieu",
            "co  so du lieu",
            "co\u{31b} so\u{31b}\u{309} du\u{31b}\u{303} lie\u{302}\u{323}u",
        ] {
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

pub struct HoverPreview {
    pub path: PathBuf,
    pub due: Option<std::time::Instant>,
}

#[derive(Default)]
pub struct Panel {
    pub query: String,
    pub hits: Vec<Hit>,
    pub unavailable: std::collections::HashSet<PathBuf>,
    pub copied: Option<PathBuf>,
    pub confirm_clear: bool,
    pub source_truncated: bool,
    pub native_menu: bool,
    pub selected: usize,
    pub browsing: bool,
    pub preview: Option<String>,
    pub copies: Vec<PathBuf>,
    pub thumbnail: Option<crate::renderer::DecodedArt>,
    pub hover: Option<HoverPreview>,
    pub pressed_pin: Option<PathBuf>,
    pub filter: String,
    pub stale: bool,
    pub pressed: Option<(PathBuf, f32, f32)>,
    pub dragging: bool,
    pub input_paint_started:Option<std::time::Instant>,
    pub search_started: Option<std::time::Instant>,
    pub help: Option<bool>,
    pub opened: Option<std::time::Instant>,
    pub arrived: Option<std::time::Instant>,
    pub opening: Option<PathBuf>,
    pub reduced: bool,
    pub pending: bool,
    pub error: String,
}

// In Kensaku, fetching a large page for tokens like HW1 can be much
// slower than fetching the visible rows. Leave advanced query syntax alone.
fn needs_first_page(query: &str) -> bool {
    query
        .chars()
        .all(|c| c.is_alphanumeric() || c.is_whitespace() || matches!(c, '-' | '_' | '.'))
        && query
            .as_bytes()
            .windows(2)
            .any(|pair| pair[0].is_ascii_alphabetic() && pair[1].is_ascii_digit())
}

#[derive(Clone, Copy, PartialEq)]
enum SearchPass {
    FirstPage,
    Ranked,
}

impl SearchPass {
    fn page_size(self, scope: &str) -> u8 {
        match (self, scope.is_empty()) {
            (Self::FirstPage, true) => 10,
            (Self::FirstPage, false) => 6,
            (Self::Ranked, true) => 50,
            (Self::Ranked, false) => 18,
        }
    }
}

fn rank_by_name(hits: &mut [Hit], query: &str) {
    let query = folded(query.trim());
    hits.sort_by_cached_key(|h| {
        let name = folded(&h.path.file_name().unwrap_or_default().to_string_lossy());
        let stem = folded(&h.path.file_stem().unwrap_or_default().to_string_lossy());
        if name == query || stem == query {
            0
        } else if name.starts_with(&query) {
            1
        } else if name.contains(&query) {
            2
        } else {
            3
        }
    });
}

impl Panel {
    pub fn show_guide(&self) -> bool {
        self.hits.is_empty() && self.query.is_empty() && self.filter == "all"
            && !self.pending && self.error.is_empty() && self.preview.is_none()
    }

    pub fn layout(&self, compact: bool, scale: f32, font_scale: f32) -> (usize, f32) {
        if self.preview.is_some() {
            (1, 61.0)
        } else if compact {
            (3, 44.0)
        } else if scale > 1.12 || font_scale > 1.15 {
            (3, 61.0)
        } else {
            (4, 61.0)
        }
    }

    pub fn results_current(&self, input: &str, filter: &str) -> bool {
        !self.stale && self.query == input.trim() && self.filter == filter
    }

    pub fn preview_path(&self) -> Option<&Path> {
        if self.stale || self.native_menu || self.dragging || self.pressed.is_some() {
            return None;
        }
        if self.preview.is_some() {
            return self.hits.get(self.selected).map(|h| h.path.as_path());
        }
        self.hover
            .as_ref()
            .filter(|h| h.due.is_none())
            .map(|h| h.path.as_path())
    }

    pub fn hover_text(&self) -> Option<&str> {
        let hover = self.hover.as_ref()?;
        if hover.due.is_some() || self.stale || self.preview.is_some() || self.native_menu {
            return None;
        }
        let hit = self.hits.iter().find(|hit| hit.path == hover.path)?;
        hit.snippet.as_deref().filter(|s| !s.trim().is_empty()).or_else(|| hit.path.to_str())
    }

    pub fn accept_hits(&mut self, mut hits: Vec<Hit>, recent: &[PathBuf], opens: &std::collections::HashMap<PathBuf, u32>) {
        // Stable name ranking keeps usage as a tie-breaker only.
        hits.sort_by_key(|hit| {
            let pos = recent.iter().position(|path| *path == hit.path);
            let count = pos.and_then(|_| opens.get(&hit.path)).copied().unwrap_or(0);
            (std::cmp::Reverse(count), pos.unwrap_or(usize::MAX))
        });
        rank_by_name(&mut hits, &self.query);
        // A larger page can reorder candidates. Never retarget Enter or
        // mouse release if an actively browsed hit falls outside the top six.
        self.selected = match self.hits.get(self.selected) {
            Some(old) if self.browsing && !self.stale => hits
                .iter()
                .position(|h| h.path == old.path)
                .unwrap_or_else(|| {
                    let index = self.selected.min(hits.len());
                    hits.insert(index, old.clone());
                    index
                }),
            _ => 0,
        };
        if self.stale
            || !self
                .hits
                .iter()
                .map(|h| &h.path)
                .eq(hits.iter().map(|h| &h.path))
        {
            self.hover = None;
            self.pressed_pin = None;
            self.arrived = Some(std::time::Instant::now());
        }
        self.hits = hits;
        self.stale = false;
    }

    pub fn folder_label(&self, index: usize) -> String {
        let path = &self.hits[index].path;
        let Some(parent) = path.parent() else {
            return String::new();
        };
        let mut suffix = PathBuf::new();
        for component in parent.components().rev() {
            suffix = Path::new(component.as_os_str()).join(suffix);
            if !self.hits.iter().enumerate().any(|(i, h)| {
                i != index
                    && h.path.file_name() == path.file_name()
                    && h.path.parent().is_some_and(|p| p.ends_with(&suffix))
            }) {
                break;
            }
        }
        suffix
            .to_string_lossy()
            .trim_end_matches(['/', '\\'])
            .to_owned()
    }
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
    pub fn start(
        configured: Option<PathBuf>,
        timeout: Duration,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (tx, requests) = mpsc::channel();
        let (send, replies) = mpsc::channel();
        let latest = Arc::new(AtomicU64::new(0));
        let wanted = latest.clone();
        thread::spawn(move || {
            let mut client = None;
            let mut queued = None;
            while let Some(mut request) = queued.take().or_else(|| requests.recv().ok()) {
                // Collapse queued keystrokes while the previous request was running.
                while let Ok(newer) = requests.try_recv() {
                    request = newer;
                }
                let (id, task) = request;
                if wanted.load(Ordering::Acquire) != id {
                    continue;
                }
                let result = (|| {
                    if client.is_none() {
                        let path = cli_path(configured.as_deref())
                            .ok_or("kensaku-cli.exe · PATH / KENSAKU_CLI")?;
                        client = Some(Client::open(timeout, &path)?);
                    }
                    let client = client.as_mut().unwrap();
                    match task {
                        Task::Warm => Ok(Output::Hits(Vec::new())),
                        Task::Find(query, filter) => {
                            let current = || wanted.load(Ordering::Acquire) == id;
                            let publish = |hits: &[Hit]| {
                                if current()
                                    && send.send((id, Ok(Output::Hits(hits.to_vec())))).is_ok()
                                {
                                    wake();
                                }
                            };
                            if needs_first_page(&query) {
                                let first = client.hits(
                                    &query,
                                    &filter,
                                    SearchPass::FirstPage,
                                    &current,
                                )?;
                                if !first.is_empty() && current() {
                                    publish(&first);
                                    // Give typing and Quick Look priority over the larger
                                    // ranked request. Reuse the same read-only MCP session.
                                    match requests.recv_timeout(Duration::from_millis(300)) {
                                        Ok(next) => queued = Some(next),
                                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                                            return Ok(Output::Hits(first))
                                        }
                                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                                    }
                                }
                            }
                            Ok(Output::Hits(
                                client.search(&query, &filter, current, publish)?,
                            ))
                        }
                        Task::Preview { path, query } => {
                            let text = client.excerpt(&path, &query, 256).unwrap_or_default();
                            if send.send((id, Ok(Output::Preview(text)))).is_err() {
                                return Ok(Output::Copies(Vec::new()));
                            }
                            wake();
                            if wanted.load(Ordering::Acquire) != id {
                                return Ok(Output::Copies(Vec::new()));
                            }
                            Ok(Output::Copies(
                                cli_path(configured.as_deref())
                                    .and_then(|cli| {
                                        copies_for(&cli, &path, || {
                                            wanted.load(Ordering::Acquire) == id
                                        })
                                    })
                                    .unwrap_or_default(),
                            ))
                        }
                    }
                })();
                if result.is_err() {
                    client = None;
                }
                if wanted.load(Ordering::Acquire) != id {
                    continue;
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

// MCP omits group_paths. Use the local CLI only for explicit Quick Look, never per keystroke.
fn copies_for(cli: &Path, path: &Path, current: impl Fn() -> bool) -> Option<Vec<PathBuf>> {
    let name = path.file_name()?.to_str()?;
    if name.starts_with('-') {
        return None;
    }
    let mut child = Command::new(cli)
        .args(["search", name, "--limit", "8", "--json"])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let output = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        output.take(1024 * 1024).read_to_end(&mut bytes).ok()?;
        serde_json::from_slice::<Value>(&bytes).ok()
    });
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if current() && start.elapsed() < Duration::from_millis(1500) => {
                thread::sleep(Duration::from_millis(15));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let result = reader.join().ok()??;
    Some(group_paths(&result, path))
}

fn group_paths(result: &Value, path: &Path) -> Vec<PathBuf> {
    let mut copies = Vec::new();
    for row in result["results"].as_array().into_iter().flatten() {
        let Some(primary) = row["path"].as_str() else {
            continue;
        };
        let paths = std::iter::once(primary)
            .chain(
                row["group_paths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            )
            .map(Path::new);
        if !paths.clone().any(|p| p == path) {
            continue;
        }
        for p in paths {
            if p != path
                && p.is_absolute()
                && p.extension() == path.extension()
                && !copies.iter().any(|v| v == p)
            {
                copies.push(p.to_owned());
            }
            if copies.len() == 10 {
                break;
            }
        }
        break;
    }
    copies
}

struct Client {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    id: u64,
    timeout: Duration,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub const CLI_NAMES: [&str; 2] = [
    "kensaku-cli.exe",
    if cfg!(target_arch = "aarch64") {
        "kensaku-cli-windows-aarch64.exe"
    } else {
        "kensaku-cli-windows-x86_64.exe"
    },
];

fn install_dirs() -> impl Iterator<Item = PathBuf> {
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    [
        local.as_ref().map(|p| p.join("Programs").join("Kensaku")),
        local.map(|p| p.join("Kensaku")),
        env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join("Kensaku")),
    ]
    .into_iter()
    .flatten()
    .filter(|dir| dir.is_absolute())
}

fn cli_path(configured: Option<&Path>) -> Option<PathBuf> {
    let explicit = configured.map(Path::to_owned).into_iter()
        .chain(env::var_os("KENSAKU_CLI").map(PathBuf::from));
    let adjacent = env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned));
    let path = env::var_os("PATH").unwrap_or_default();
    let dirs = adjacent.into_iter().chain(env::split_paths(&path)).chain(install_dirs());
    explicit.chain(dirs.filter(|dir| dir.is_absolute()).flat_map(|dir| {
        CLI_NAMES.map(|name| dir.join(name))
    })).find(|p| p.is_absolute() && p.is_file())
}

#[derive(Deserialize)]
pub struct IndexState {
    pub files: u64,
    pub roots: Option<Vec<String>>,
}

pub enum Setup {
    MissingCli,
    MissingIndex(PathBuf),
    Index(PathBuf, IndexState),
    Error(PathBuf, String),
}

pub fn check_setup(configured: Option<&Path>, timeout: Duration) -> Setup {
    let Some(path) = cli_path(configured) else {
        return Setup::MissingCli;
    };
    let result = Client::open(timeout, &path)
        .and_then(|mut c| c.call("index_state", json!({})))
        .and_then(|state| serde_json::from_value(state).map_err(|e| e.to_string()));
    match result {
        Ok(state) => Setup::Index(path, state),
        Err(e) if e.to_ascii_lowercase().contains("no kensaku index") => Setup::MissingIndex(path),
        Err(e) => Setup::Error(path, e),
    }
}
pub fn kensaku_paths(configured: Option<&Path>) -> impl Iterator<Item = PathBuf> {
    cli_path(configured)
        .map(|p| p.with_file_name("kensaku.exe"))
        .into_iter()
        .chain(install_dirs().map(|dir| dir.join("kensaku.exe")))
}

pub fn open_kensaku(configured: Option<&Path>) -> bool {
    kensaku_paths(configured).any(|p| p.is_file() && Command::new(p).spawn().is_ok())
}
impl Client {
    fn open(timeout: Duration, path: &Path) -> Result<Self, String> {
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
        };
        client.rpc("initialize", json!({"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"DynamicIsland","version":"1"}}), || true)?;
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
        pass: SearchPass,
        current: &impl Fn() -> bool,
    ) -> Result<Vec<Hit>, String> {
        let mut hits = Vec::new();
        let mut args = json!({"query":format!("{scope} {query}"),"page_size":pass.page_size(scope)});
        while current() {
            let mut data = self.call_while("search", args.clone(), current)?;
            if !current() {
                return Ok(Vec::new());
            }
            let rows: Vec<Hit> = serde_json::from_value(
                data.get_mut("results")
                    .ok_or("Missing search results")?
                    .take(),
            )
            .map_err(|e| e.to_string())?;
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
                }
            }
            rank_by_name(&mut hits, query);
            if pass == SearchPass::FirstPage || hits.len() >= 6 {
                hits.truncate(6);
                return Ok(hits);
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
        let mut hits = self.hits(query, scope, SearchPass::Ranked, &current)?;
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
        if hits.len() == 6 || !current() {
            return Ok(hits);
        }
        let normalized = folded(query);
        if let Some(pattern) = accent_pattern(&normalized) {
            // Bound this secondary lookup for interactive typing. Verify the entire
            // accent-folded phrase before inserting any candidate from the token search.
            for mut hit in self.hits(
                &format!("re:\"{pattern}\""),
                scope,
                SearchPass::Ranked,
                &current,
            )? {
                if !current() || hits.len() == 6 {
                    break;
                }
                if hits.iter().any(|h| h.path == hit.path) {
                    continue;
                }
                let text = self.excerpt(&hit.path, query, 1024).unwrap_or_default();
                if let Some((start, _)) =
                    highlight(&text, query).filter(|(a, b)| folded(&text[*a..*b]) == normalized)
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

    fn rpc(
        &mut self,
        method: &str,
        params: Value,
        current: impl Fn() -> bool,
    ) -> Result<Value, String> {
        self.id += 1;
        writeln!(
            self.input,
            "{}",
            json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params})
        )
        .map_err(|e| e.to_string())?;
        self.input.flush().map_err(|e| e.to_string())?;
        read_reply_while(&self.lines, self.id, self.timeout, current)
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        self.call_while(name, args, || true)
    }

    fn call_while(
        &mut self,
        name: &str,
        args: Value,
        current: impl Fn() -> bool,
    ) -> Result<Value, String> {
        let result = self.rpc("tools/call", json!({"name":name,"arguments":args}), current)?;
        let text = result["content"][0]["text"]
            .as_str()
            .ok_or("Invalid Kensaku response")?;
        if result["isError"] == true {
            return Err(text.chars().take(240).collect());
        }
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}
