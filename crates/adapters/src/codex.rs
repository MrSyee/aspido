use super::reader::{content_text, excerpt, normalize_whitespace, session_id};
use aspido_core::{Provider, Session, SessionState};
use serde_json::Value;
use std::io::BufRead;

pub(crate) fn native_id_from_prefix(path: &std::path::Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = std::io::BufReader::new(file);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let value: Value = serde_json::from_str(&line).ok()?;
    (value.get("type").and_then(Value::as_str) == Some("session_meta"))
        .then(|| {
            value
                .pointer("/payload/id")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .flatten()
}

pub(crate) fn has_boundary(records: &[Value]) -> bool {
    records.iter().any(|record| boundary(record).is_some())
}

pub(crate) fn parse(
    prefix: &[Value],
    tail: &[Value],
    index_title: Option<&str>,
) -> Option<Session> {
    let meta = prefix
        .iter()
        .find(|record| record.get("type").and_then(Value::as_str) == Some("session_meta"))?;
    let payload = meta.get("payload")?;
    let native_id = payload.get("id")?.as_str()?.to_owned();
    let cwd = payload.get("cwd")?.as_str()?.to_owned();
    let is_subagent = payload.get("source").is_some_and(Value::is_object)
        && payload
            .get("source")
            .and_then(|source| source.get("subagent"))
            .is_some();
    let parent_id = payload
        .get("parent_thread_id")
        .and_then(Value::as_str)
        .map(|parent| session_id(Provider::Codex, parent));
    let nickname = payload
        .get("agent_nickname")
        .and_then(Value::as_str)
        .map(normalize_whitespace)
        .filter(|title| !title.is_empty());
    let first_user = first_user_title(prefix).or_else(|| first_user_title(tail));
    let title = index_title
        .map(normalize_whitespace)
        .filter(|title| !title.is_empty())
        .or(nickname)
        .or(first_user)
        .unwrap_or_else(|| "제목 없음".to_owned());
    let state = tail
        .iter()
        .filter_map(boundary)
        .next_back()
        .unwrap_or(SessionState::Unknown);
    Some(Session {
        id: session_id(Provider::Codex, &native_id),
        provider: Provider::Codex,
        native_id,
        title,
        cwd,
        parent_id,
        is_subagent,
        state,
        last_activity_at: 0,
    })
}

fn boundary(record: &Value) -> Option<SessionState> {
    if record.get("type")?.as_str()? != "event_msg" {
        return None;
    }
    let payload = record.get("payload")?;
    match payload.get("type")?.as_str()? {
        "task_started" => Some(SessionState::Running),
        "task_complete" => Some(
            if payload.get("error").is_some_and(|error| !error.is_null()) {
                SessionState::Failed
            } else {
                SessionState::Idle
            },
        ),
        "turn_aborted" => Some(SessionState::Interrupted),
        _ => None,
    }
}

fn first_user_title(records: &[Value]) -> Option<String> {
    records.iter().find_map(|record| {
        let record_type = record.get("type")?.as_str()?;
        let payload = record.get("payload")?;
        let payload_type = payload.get("type")?.as_str()?;
        let text = match (record_type, payload_type) {
            ("response_item", "message")
                if payload.get("role").and_then(Value::as_str) == Some("user") =>
            {
                content_text(payload.get("content"))
            }
            ("event_msg", "user_message") => payload
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            ("event_msg", "item_completed")
                if payload.pointer("/item/type").and_then(Value::as_str) == Some("UserMessage") =>
            {
                content_text(payload.pointer("/item/content"))
            }
            _ => return None,
        };
        human_excerpt(&text)
    })
}

fn human_excerpt(text: &str) -> Option<String> {
    let request = text
        .rsplit_once("## My request:")
        .map_or(text, |(_, request)| request);
    let trimmed = request.trim_start();
    let lower = trimmed.to_ascii_lowercase();
    let injected = lower.starts_with("# agents.md instructions")
        || lower.starts_with("<environment_context")
        || lower.starts_with("<instructions")
        || lower.starts_with("<skills_instructions")
        || lower.starts_with("## skills")
        || lower.starts_with("# skills")
        || lower.starts_with("## skill")
        || lower.starts_with("<skill");
    (!injected).then(|| excerpt(trimmed)).flatten()
}
