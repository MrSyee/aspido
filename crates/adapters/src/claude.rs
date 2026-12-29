use super::reader::{content_text, excerpt, normalize_whitespace, session_id};
use aspido_core::{Provider, Session, SessionState};
use serde_json::Value;
use std::path::Path;

pub(crate) fn has_boundary(records: &[Value], path: &Path) -> bool {
    let is_subagent = is_subagent_path(path);
    records
        .iter()
        .any(|record| boundary(record, is_subagent).is_some())
}

pub(crate) fn parse(prefix: &[Value], tail: &[Value], path: &Path) -> Option<Session> {
    let is_subagent = is_subagent_path(path);
    let all = || prefix.iter().chain(tail.iter());
    let session_value = all().find_map(|record| record.get("sessionId").and_then(Value::as_str));
    let file_id = path.file_stem()?.to_str()?;
    let agent_id = all().find_map(|record| record.get("agentId").and_then(Value::as_str));
    let native_id = if is_subagent {
        agent_id.unwrap_or(file_id).to_owned()
    } else {
        session_value.unwrap_or(file_id).to_owned()
    };
    let cwd = all()
        .find_map(|record| record.get("cwd").and_then(Value::as_str))?
        .to_owned();
    let parent_id = is_subagent
        .then(|| parent_from_path(path))
        .flatten()
        .map(|parent| session_id(Provider::Claude, &parent));
    let custom = all()
        .filter_map(|record| {
            (record.get("type").and_then(Value::as_str) == Some("custom-title"))
                .then(|| record.get("customTitle").and_then(Value::as_str))
                .flatten()
                .map(normalize_whitespace)
                .filter(|title| !title.is_empty())
        })
        .next_back();
    let first_user = first_human(prefix, is_subagent).or_else(|| first_human(tail, is_subagent));
    let slug = all()
        .filter_map(|record| record.get("slug").and_then(Value::as_str))
        .map(normalize_whitespace)
        .rfind(|slug| !slug.is_empty());
    let title = custom
        .or(first_user)
        .or(slug)
        .unwrap_or_else(|| "제목 없음".to_owned());
    let state = tail
        .iter()
        .filter_map(|record| boundary(record, is_subagent))
        .next_back()
        .unwrap_or(SessionState::Unknown);
    Some(Session {
        id: session_id(Provider::Claude, &native_id),
        provider: Provider::Claude,
        native_id,
        title,
        cwd,
        parent_id,
        is_subagent,
        state,
        last_activity_at: 0,
    })
}

fn boundary(record: &Value, is_subagent: bool) -> Option<SessionState> {
    if record.get("isSidechain").and_then(Value::as_bool) == Some(true) && !is_subagent {
        return None;
    }
    if record.get("interruptedByCancel").and_then(Value::as_bool) == Some(true) {
        return Some(SessionState::Interrupted);
    }
    match record.get("type")?.as_str()? {
        "user" => human_text(record, is_subagent).map(|_| SessionState::Running),
        "assistant" => {
            if record.get("isApiErrorMessage").and_then(Value::as_bool) == Some(true) {
                return Some(SessionState::Failed);
            }
            match record
                .pointer("/message/stop_reason")
                .and_then(Value::as_str)
            {
                Some("end_turn" | "stop_sequence") => Some(SessionState::Idle),
                Some("tool_use") => Some(SessionState::Running),
                None => record
                    .pointer("/message/stop_reason")
                    .is_some_and(Value::is_null)
                    .then_some(SessionState::Running),
                _ => None,
            }
        }
        _ => None,
    }
}

fn first_human(records: &[Value], is_subagent: bool) -> Option<String> {
    records.iter().find_map(|record| {
        (record.get("type").and_then(Value::as_str) == Some("user"))
            .then(|| human_text(record, is_subagent))
            .flatten()
            .and_then(|text| excerpt(&text))
    })
}

fn human_text(record: &Value, is_subagent: bool) -> Option<String> {
    let record = record.as_object()?;
    if record.get("isMeta").and_then(Value::as_bool) == Some(true)
        || record.get("isCompactSummary").and_then(Value::as_bool) == Some(true)
        || record
            .get("isVisibleInTranscriptOnly")
            .and_then(Value::as_bool)
            == Some(true)
        || (record.get("isSidechain").and_then(Value::as_bool) == Some(true) && !is_subagent)
        || record
            .get("toolUseResult")
            .is_some_and(|value| !value.is_null())
    {
        return None;
    }
    let message = record.get("message")?.as_object()?;
    if message.get("role").and_then(Value::as_str) != Some("user") {
        return None;
    }
    let content = message.get("content")?;
    if content.as_array().is_some_and(|blocks| {
        blocks
            .iter()
            .any(|block| block.get("type").and_then(Value::as_str) == Some("tool_result"))
    }) {
        return None;
    }
    let text = content_text(Some(content));
    let trimmed = text.trim_start();
    let lower = trimmed.to_ascii_lowercase();
    let wrapper = lower.starts_with("<command-")
        || lower.starts_with("<local-command-")
        || lower.starts_with("<system-reminder")
        || lower.starts_with("<task-notification")
        || lower.starts_with(
            "caveat: the messages below were generated by the user while running local commands",
        );
    (!wrapper && !normalize_whitespace(trimmed).is_empty()).then_some(trimmed.to_owned())
}

fn is_subagent_path(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == "subagents")
}

fn parent_from_path(path: &Path) -> Option<String> {
    let components: Vec<_> = path.components().collect();
    let index = components
        .iter()
        .rposition(|component| component.as_os_str() == "subagents")?;
    let parent = components.get(index.checked_sub(1)?)?;
    Some(parent.as_os_str().to_str()?.to_owned())
}
