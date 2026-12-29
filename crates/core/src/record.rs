//! 화면과 저장소가 함께 쓰는 세션 기록 타입이에요.

use serde::{Deserialize, Serialize};

/// UTC Unix milliseconds예요.
pub type Timestamp = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Codex,
    Claude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Running,
    WaitingForInput,
    Idle,
    Interrupted,
    Failed,
    NoRecentActivity,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnState {
    Running,
    Completed,
    Interrupted,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Thinking,
    Tool,
    Response,
    Waiting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// 한 JSONL 줄에서 읽을 바이트 범위예요. 글자 수가 아니에요.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineSpan {
    pub offset_bytes: u64,
    pub length_bytes: u64,
}

/// 도구 입력과 출력처럼 서로 다른 줄에 있는 원문을 가리켜요.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub start: LineSpan,
    pub end: Option<LineSpan>,
    pub block: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub cached_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub provider: Provider,
    pub native_id: String,
    pub title: String,
    pub cwd: String,
    pub parent_id: Option<String>,
    pub is_subagent: bool,
    pub state: SessionState,
    pub last_activity_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionList {
    pub sessions: Vec<Session>,
    pub unreadable_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub id: String,
    pub session_id: String,
    pub ordinal: u32,
    pub state: TurnState,
    pub prompt_span: Option<LineSpan>,
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub turn_id: String,
    pub ordinal: u32,
    pub kind: StepKind,
    pub name: String,
    pub state: StepState,
    pub model_call_id: Option<String>,
    pub span: Option<SourceSpan>,
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelCall {
    pub id: String,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub model: String,
    pub effort: Option<String>,
    pub parent_turn_id: Option<String>,
    pub usage: TokenUsage,
    pub estimated_usd: Option<f64>,
    pub created_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_call_can_be_outside_a_turn() {
        let call = ModelCall {
            id: "call-1".into(),
            session_id: "codex:session-1".into(),
            turn_id: None,
            model: "fixture-model".into(),
            effort: Some("medium".into()),
            parent_turn_id: Some("parent-turn".into()),
            usage: TokenUsage {
                input_tokens: 10,
                cached_tokens: 2,
                cache_write_tokens: 0,
                output_tokens: 3,
            },
            estimated_usd: None,
            created_at: 1,
        };

        let json = serde_json::to_value(call).expect("serialize model call");
        assert_eq!(json["turn_id"], serde_json::Value::Null);
        assert_eq!(json["effort"], "medium");
        assert_eq!(json["parent_turn_id"], "parent-turn");
    }

    #[test]
    fn source_span_keeps_separate_lines_and_block() {
        let span = SourceSpan {
            start: LineSpan {
                offset_bytes: 10,
                length_bytes: 20,
            },
            end: Some(LineSpan {
                offset_bytes: 40,
                length_bytes: 30,
            }),
            block: Some(2),
        };

        assert_ne!(span.start.offset_bytes, span.end.expect("end").offset_bytes);
        assert_eq!(span.block, Some(2));
    }
}
