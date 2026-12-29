use crate::{claude, codex};
use aspido_core::{Provider, Session, SessionList, SessionState, Timestamp};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

const FOURTEEN_DAYS_MS: Timestamp = 14 * 24 * 60 * 60 * 1000;
const STALE_AFTER_MS: Timestamp = 20 * 60 * 1000;
const PREFIX_BYTES: u64 = 2 * 1024 * 1024;
const INITIAL_TAIL_BYTES: u64 = 256 * 1024;

/// 이 Mac에서 읽을 두 기록 폴더예요.
#[derive(Debug, Clone)]
pub struct SessionRoots {
    pub codex_dir: PathBuf,
    pub claude_dir: PathBuf,
}

impl SessionRoots {
    pub fn under(home: &Path) -> Self {
        Self {
            codex_dir: home.join(".codex"),
            claude_dir: home.join(".claude"),
        }
    }

    pub fn local() -> Option<Self> {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| Self::under(&home))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileSignature {
    length: u64,
    modified_ns: u128,
}

enum CachedResult {
    Session(Session),
    Unreadable,
}

struct CachedFile {
    signature: FileSignature,
    result: CachedResult,
}

/// 최근 세션 목록을 만들고 바뀌지 않은 파일은 메모리에서 다시 사용해요.
pub struct SessionReader {
    roots: SessionRoots,
    cache: HashMap<PathBuf, CachedFile>,
    codex_title_signature: Option<FileSignature>,
    codex_titles: HashMap<String, String>,
    #[cfg(test)]
    parsed_files: usize,
}

impl SessionReader {
    pub fn new(roots: SessionRoots) -> Self {
        Self {
            roots,
            cache: HashMap::new(),
            codex_title_signature: None,
            codex_titles: HashMap::new(),
            #[cfg(test)]
            parsed_files: 0,
        }
    }

    pub fn list(&mut self, now: Timestamp) -> SessionList {
        self.refresh_codex_titles();
        let mut paths = Vec::new();
        collect_jsonl(&self.roots.codex_dir.join("sessions"), &mut paths);
        collect_jsonl(&self.roots.claude_dir.join("projects"), &mut paths);
        let present: HashSet<_> = paths.iter().cloned().collect();
        self.cache.retain(|path, _| present.contains(path));

        let mut unreadable_files = 0;
        let mut sessions = Vec::new();
        for path in paths {
            let metadata = match fs::metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) => {
                    unreadable_files += 1;
                    continue;
                }
            };
            let signature = file_signature(&metadata);
            let reusable = self
                .cache
                .get(&path)
                .filter(|entry| entry.signature == signature);
            if let Some(entry) = reusable {
                match &entry.result {
                    CachedResult::Session(session) => {
                        sessions.push(self.apply_codex_title(session.clone()))
                    }
                    CachedResult::Unreadable => unreadable_files += 1,
                }
                continue;
            }

            let is_codex = path.starts_with(&self.roots.codex_dir);
            #[cfg(test)]
            {
                self.parsed_files += 1;
            }
            let parsed = inspect_file(&path, metadata.len(), is_codex);
            let result = match parsed {
                Ok(session) => CachedResult::Session(session),
                Err(()) => {
                    unreadable_files += 1;
                    CachedResult::Unreadable
                }
            };
            if matches!(result, CachedResult::Session(_)) {
                if let CachedResult::Session(session) = &result {
                    sessions.push(self.apply_codex_title(session.clone()));
                }
            }
            self.cache.insert(path, CachedFile { signature, result });
        }

        let cutoff = now.saturating_sub(FOURTEEN_DAYS_MS);
        let mut by_id: HashMap<String, Session> = HashMap::new();
        for mut session in sessions {
            if session.last_activity_at < cutoff {
                continue;
            }
            if session.state == SessionState::Running
                && now.saturating_sub(session.last_activity_at) >= STALE_AFTER_MS
            {
                session.state = SessionState::NoRecentActivity;
            }
            match by_id.get(&session.id) {
                Some(existing) if existing.last_activity_at > session.last_activity_at => {}
                _ => {
                    by_id.insert(session.id.clone(), session);
                }
            }
        }
        let mut sessions: Vec<_> = by_id.into_values().collect();
        sessions.sort_by(|a, b| {
            b.last_activity_at
                .cmp(&a.last_activity_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        SessionList {
            sessions,
            unreadable_files,
        }
    }

    fn refresh_codex_titles(&mut self) {
        let path = self.roots.codex_dir.join("session_index.jsonl");
        let signature = fs::metadata(&path)
            .ok()
            .map(|metadata| file_signature(&metadata));
        if signature == self.codex_title_signature {
            return;
        }
        self.codex_titles.clear();
        if let Ok(file) = File::open(&path) {
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let id = value.get("id").and_then(Value::as_str);
                let title = value.get("thread_name").and_then(Value::as_str);
                if let (Some(id), Some(title)) = (id, title) {
                    let title = normalize_whitespace(title);
                    if !title.is_empty() {
                        self.codex_titles.insert(id.to_owned(), title);
                    }
                }
            }
        }
        self.codex_title_signature = signature;
    }

    fn apply_codex_title(&self, mut session: Session) -> Session {
        if session.provider == Provider::Codex {
            if let Some(title) = self.codex_titles.get(&session.native_id) {
                session.title = title.clone();
            }
        }
        session
    }

    #[cfg(test)]
    fn parsed_files(&self) -> usize {
        self.parsed_files
    }
}

fn collect_jsonl(directory: &Path, output: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            collect_jsonl(&path, output);
        } else if file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "jsonl")
        {
            output.push(path);
        }
    }
}

fn file_signature(metadata: &fs::Metadata) -> FileSignature {
    let modified_ns = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_nanos());
    FileSignature {
        length: metadata.len(),
        modified_ns,
    }
}

fn inspect_file(path: &Path, length: u64, is_codex: bool) -> Result<Session, ()> {
    let prefix = read_prefix(path).map_err(|_| ())?;
    let mut window = length.min(INITIAL_TAIL_BYTES);
    let tail = loop {
        let records = read_tail(path, length, window).map_err(|_| ())?;
        let has_boundary = if is_codex {
            codex::has_boundary(&records)
        } else {
            claude::has_boundary(&records, path)
        };
        if has_boundary || window >= length {
            break records;
        }
        window = window.saturating_mul(2).max(1).min(length);
    };
    let last_activity_at = latest_timestamp(prefix.iter().chain(tail.iter())).ok_or(())?;
    let mut session = if is_codex {
        codex::parse(&prefix, &tail, None).ok_or(())?
    } else {
        claude::parse(&prefix, &tail, path).ok_or(())?
    };
    session.last_activity_at = last_activity_at;
    Ok(session)
}

fn read_prefix(path: &Path) -> std::io::Result<Vec<Value>> {
    let file = File::open(path)?;
    let limited = file.take(PREFIX_BYTES);
    let mut reader = BufReader::new(limited);
    let mut records = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        if read == 0 {
            break;
        }
        if let Ok(value) = serde_json::from_slice(&line) {
            records.push(value);
        }
    }
    Ok(records)
}

fn read_tail(path: &Path, length: u64, window: u64) -> std::io::Result<Vec<Value>> {
    let mut file = File::open(path)?;
    let start = length.saturating_sub(window);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let body = if start == 0 {
        bytes.as_slice()
    } else if let Some(newline) = bytes.iter().position(|byte| *byte == b'\n') {
        &bytes[newline + 1..]
    } else {
        &[][..]
    };
    Ok(body
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .filter_map(|line| serde_json::from_slice(line).ok())
        .collect())
}

fn latest_timestamp<'a>(records: impl Iterator<Item = &'a Value>) -> Option<Timestamp> {
    records.filter_map(record_timestamp).max()
}

pub(crate) fn record_timestamp(record: &Value) -> Option<Timestamp> {
    let value = record.get("timestamp")?.as_str()?;
    let time = OffsetDateTime::parse(value, &Rfc3339).ok()?;
    i64::try_from(time.unix_timestamp_nanos() / 1_000_000).ok()
}

pub(crate) fn normalize_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn excerpt(value: &str) -> Option<String> {
    let normalized = normalize_whitespace(value);
    if normalized.is_empty() {
        return None;
    }
    let mut chars = normalized.chars();
    let prefix: String = chars.by_ref().take(120).collect();
    Some(if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    })
}

pub(crate) fn content_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|block| {
                let kind = block.get("type").and_then(Value::as_str)?;
                (kind == "text" || kind == "input_text")
                    .then(|| block.get("text").and_then(Value::as_str))
                    .flatten()
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

pub(crate) fn session_id(provider: Provider, native_id: &str) -> String {
    let prefix = match provider {
        Provider::Codex => "codex",
        Provider::Claude => "claude",
    };
    format!("{prefix}:{native_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excerpt_truncates_after_whitespace_normalization() {
        let text = format!("one\n two {}", "x".repeat(130));
        let value = excerpt(&text).expect("excerpt");
        assert!(value.starts_with("one two "));
        assert!(value.ends_with('…'));
        assert_eq!(value.chars().count(), 121);
    }

    #[test]
    fn session_index_change_keeps_session_cache_and_updates_title() {
        let home =
            std::env::temp_dir().join(format!("aspido-title-cache-test-{}", std::process::id()));
        let session = home.join(".codex/sessions/2026/12/29/rollout-cache.jsonl");
        std::fs::create_dir_all(session.parent().expect("session parent")).expect("create dirs");
        let stamp = "2026-12-29T12:00:00Z";
        let records = [
            serde_json::json!({"timestamp": stamp, "type": "session_meta", "payload": {
                "id": "cache-fixture", "cwd": "/fixture/project"
            }}),
            serde_json::json!({"timestamp": stamp, "type": "event_msg", "payload": {
                "type": "task_complete"
            }}),
        ];
        let body = records
            .iter()
            .map(|record| serde_json::to_string(record).expect("record"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        std::fs::write(&session, body).expect("write session");
        let index = home.join(".codex/session_index.jsonl");
        std::fs::write(
            &index,
            "{\"id\":\"cache-fixture\",\"thread_name\":\"First fixture title\"}\n",
        )
        .expect("write first title");

        let mut reader = SessionReader::new(SessionRoots::under(&home));
        let first = reader.list(1_798_545_600_000);
        assert_eq!(first.sessions[0].title, "First fixture title");

        std::fs::write(
            &index,
            "{\"id\":\"cache-fixture\",\"thread_name\":\"A longer updated fixture title\"}\n",
        )
        .expect("write updated title");
        let second = reader.list(1_798_545_600_000);
        assert_eq!(second.sessions[0].title, "A longer updated fixture title");
        assert_eq!(reader.parsed_files(), 1);
        assert_eq!(reader.cache.len(), 1);
        std::fs::remove_dir_all(home).expect("clean test home");
    }
}
