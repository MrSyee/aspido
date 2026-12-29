use aspido_adapters::{SessionReader, SessionRoots};
use aspido_core::{Provider, SessionState, Timestamp};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

const NOW: Timestamp = 1_798_545_600_000;
const STAMP: &str = "2026-12-29T12:00:00Z";
const LATER_STAMP: &str = "2026-12-29T12:01:00Z";
static NEXT: AtomicU64 = AtomicU64::new(1);

fn home() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "aspido-reader-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).expect("create test home");
    path
}

fn write_jsonl(path: &Path, records: &[Value]) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create records directory");
    let mut file = File::create(path).expect("create record file");
    for record in records {
        serde_json::to_writer(&mut file, record).expect("write record");
        file.write_all(b"\n").expect("write newline");
    }
}

fn codex_records(id: &str, title_message: &str, event: Value) -> Vec<Value> {
    vec![
        json!({"timestamp": STAMP, "type": "session_meta", "payload": {
            "id": id, "cwd": "/fixture/project"
        }}),
        json!({"timestamp": STAMP, "type": "response_item", "payload": {
            "type": "message", "role": "user", "content": [{"type": "input_text", "text": title_message}]
        }}),
        event,
    ]
}

fn read(home: &Path, now: Timestamp) -> aspido_core::SessionList {
    SessionReader::new(SessionRoots::under(home)).list(now)
}

#[test]
fn codex_title_ignores_injected_messages() {
    let home = home();
    let records = vec![
        json!({"timestamp": STAMP, "type": "session_meta", "payload": {
            "id": "codex-title", "cwd": "/fixture/project"
        }}),
        json!({"timestamp": STAMP, "type": "response_item", "payload": {
            "type": "message", "role": "user", "content": [{"type": "input_text", "text": "# AGENTS.md instructions for /fixture"}]
        }}),
        json!({"timestamp": STAMP, "type": "response_item", "payload": {
            "type": "message", "role": "user", "content": [{"type": "input_text", "text": "<environment_context>fixture</environment_context>"}]
        }}),
        json!({"timestamp": STAMP, "type": "response_item", "payload": {
            "type": "message", "role": "user", "content": [{"type": "input_text", "text": "## Skills\n### Available skills\n- fixture"}]
        }}),
        json!({"timestamp": STAMP, "type": "response_item", "payload": {
            "type": "message", "role": "user", "content": [{"type": "input_text", "text": "## My request:\nShow the fixture sessions"}]
        }}),
        json!({"timestamp": STAMP, "type": "event_msg", "payload": {"type": "task_started"}}),
    ];
    write_jsonl(
        &home.join(".codex/sessions/2026/12/29/rollout-test.jsonl"),
        &records,
    );

    let list = read(&home, NOW);
    assert_eq!(list.sessions[0].title, "Show the fixture sessions");
}

#[test]
fn claude_title_priority_ignores_meta_commands_and_prefers_human_input() {
    let home = home();
    let root = home.join(".claude/projects/fixture");
    let message = |session: &str, text: &str| {
        json!({"type": "user", "sessionId": session, "cwd": "/fixture/project", "timestamp": STAMP,
            "message": {"role": "user", "content": [{"type": "text", "text": text}]}})
    };
    write_jsonl(
        &root.join("custom.jsonl"),
        &[
            json!({"type": "custom-title", "sessionId": "custom", "customTitle": "Custom fixture title"}),
            message("custom", "Human request"),
            json!({"type": "assistant", "sessionId": "custom", "cwd": "/fixture/project", "slug": "fallback-slug", "timestamp": STAMP,
                "message": {"role": "assistant", "content": [], "stop_reason": "end_turn"}}),
        ],
    );
    write_jsonl(
        &root.join("human.jsonl"),
        &[
            json!({"type": "user", "sessionId": "human", "isMeta": true, "cwd": "/fixture/project", "timestamp": STAMP,
                "message": {"role": "user", "content": [{"type": "text", "text": "Injected meta"}]}}),
            message("human", "<command-name>/review</command-name>"),
            message("human", "Review the fixture"),
            json!({"type": "assistant", "sessionId": "human", "cwd": "/fixture/project", "slug": "fallback-slug", "timestamp": STAMP,
                "message": {"role": "assistant", "content": [], "stop_reason": "end_turn"}}),
        ],
    );
    write_jsonl(
        &root.join("slug.jsonl"),
        &[
            json!({"type": "user", "sessionId": "slug", "isMeta": true, "cwd": "/fixture/project", "timestamp": STAMP,
                "message": {"role": "user", "content": [{"type": "text", "text": "Injected meta"}]}}),
            json!({"type": "assistant", "sessionId": "slug", "cwd": "/fixture/project", "slug": "fallback-slug", "timestamp": STAMP,
                "message": {"role": "assistant", "content": [], "stop_reason": "end_turn"}}),
        ],
    );

    let list = read(&home, NOW);
    let title = |id: &str| {
        list.sessions
            .iter()
            .find(|session| session.native_id == id)
            .expect(id)
            .title
            .clone()
    };
    assert_eq!(title("custom"), "Custom fixture title");
    assert_eq!(title("human"), "Review the fixture");
    assert_eq!(title("slug"), "fallback-slug");
}

#[test]
fn open_turn_becomes_no_recent_activity_without_changing_the_file() {
    let home = home();
    let path = home.join(".codex/sessions/2026/12/29/rollout-running.jsonl");
    write_jsonl(
        &path,
        &codex_records(
            "running",
            "Fixture request",
            json!({"timestamp": STAMP, "type": "event_msg", "payload": {"type": "task_started"}}),
        ),
    );
    let modified = SystemTime::UNIX_EPOCH + Duration::from_millis(1);
    File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(modified)
        .expect("mtime");
    let mut reader = SessionReader::new(SessionRoots::under(&home));

    assert_eq!(
        reader.list(NOW + 1_199_000).sessions[0].state,
        SessionState::Running
    );
    assert_eq!(
        reader.list(NOW + 1_200_000).sessions[0].state,
        SessionState::NoRecentActivity
    );
}

#[test]
fn recent_filter_uses_activity_and_mtime_only_for_cache_candidates() {
    let old_mtime_home = home();
    let recent = old_mtime_home.join(".codex/sessions/2026/12/29/rollout-recent.jsonl");
    write_jsonl(
        &recent,
        &codex_records(
            "recent",
            "Recent fixture",
            json!({"timestamp": STAMP, "type": "event_msg", "payload": {"type": "task_complete"}}),
        ),
    );
    File::options()
        .write(true)
        .open(&recent)
        .expect("open")
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1))
        .expect("old mtime");
    assert_eq!(
        read(&old_mtime_home, NOW + 5 * 86_400_000).sessions.len(),
        1
    );

    let new_mtime_home = home();
    let old = new_mtime_home.join(".codex/sessions/2026/12/29/rollout-old.jsonl");
    write_jsonl(
        &old,
        &codex_records(
            "old",
            "Old fixture",
            json!({"timestamp": STAMP, "type": "event_msg", "payload": {"type": "task_complete"}}),
        ),
    );
    File::options()
        .write(true)
        .open(&old)
        .expect("open")
        .set_modified(SystemTime::now())
        .expect("new mtime");
    assert!(read(&new_mtime_home, NOW + 15 * 86_400_000)
        .sessions
        .is_empty());
}

#[test]
fn reads_states_subagents_deduplication_and_unreadable_files() {
    let home = home();
    let codex = home.join(".codex/sessions/2026/12/29");
    let records = |id: &str, stamp: &str, payload: Value| {
        vec![
            json!({"timestamp": stamp, "type": "session_meta", "payload": {
                "id": id, "cwd": "/fixture/project", "source": {"subagent": {}}, "parent_thread_id": "parent", "agent_nickname": "Fixture helper"
            }}),
            json!({"timestamp": stamp, "type": "event_msg", "payload": payload}),
        ]
    };
    write_jsonl(
        &codex.join("one.jsonl"),
        &records("duplicate", STAMP, json!({"type": "task_complete"})),
    );
    write_jsonl(
        &codex.join("two.jsonl"),
        &records("duplicate", LATER_STAMP, json!({"type": "turn_aborted"})),
    );
    write_jsonl(
        &codex.join("failed.jsonl"),
        &[
            json!({"timestamp": STAMP, "type": "session_meta", "payload": {"id": "failed", "cwd": "/fixture/project"}}),
            json!({"timestamp": STAMP, "type": "event_msg", "payload": {"type": "task_complete", "error": {"message": "fixture"}}}),
        ],
    );
    let mut broken = File::create(codex.join("broken-but-valid.jsonl")).expect("broken file");
    writeln!(broken, "{}", json!({"timestamp": STAMP, "type": "session_meta", "payload": {"id": "broken", "cwd": "/fixture/project"}})).expect("header");
    writeln!(broken, "{{not json").expect("broken line");
    writeln!(
        broken,
        "{}",
        json!({"timestamp": STAMP, "type": "event_msg", "payload": {"type": "task_complete"}})
    )
    .expect("tail");
    fs::create_dir_all(&codex).expect("codex directory");
    fs::write(codex.join("unreadable.jsonl"), "{not json\n").expect("invalid file");

    let claude = home.join(".claude/projects/fixture/parent-session/subagents");
    write_jsonl(
        &claude.join("agent-helper.jsonl"),
        &[
            json!({"type": "user", "sessionId": "parent-session", "cwd": "/fixture/project", "isSidechain": true,
            "agentId": "helper", "timestamp": STAMP, "message": {"role": "user", "content": [{"type": "text", "text": "Inspect the fixture"}]}}),
        ],
    );

    let list = read(&home, NOW);
    assert_eq!(list.unreadable_files, 1);
    assert_eq!(
        list.sessions
            .iter()
            .filter(|session| session.native_id == "duplicate")
            .count(),
        1
    );
    let duplicate = list
        .sessions
        .iter()
        .find(|session| session.native_id == "duplicate")
        .expect("duplicate");
    assert!(duplicate.is_subagent);
    assert_eq!(duplicate.parent_id.as_deref(), Some("codex:parent"));
    assert_eq!(duplicate.state, SessionState::Interrupted);
    assert_eq!(
        list.sessions
            .iter()
            .find(|session| session.native_id == "failed")
            .expect("failed")
            .state,
        SessionState::Failed
    );
    assert_eq!(
        list.sessions
            .iter()
            .find(|session| session.native_id == "broken")
            .expect("broken")
            .state,
        SessionState::Idle
    );
    let helper = list
        .sessions
        .iter()
        .find(|session| session.provider == Provider::Claude)
        .expect("claude subagent");
    assert_eq!(helper.native_id, "helper");
    assert_eq!(helper.parent_id.as_deref(), Some("claude:parent-session"));
    assert!(helper.is_subagent);
}
