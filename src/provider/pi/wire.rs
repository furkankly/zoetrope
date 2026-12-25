//! The serde model for pi's session files.
//!
//! A session file is JSONL. The first line is the header,
//! `{type:"session", version, id, timestamp, cwd, parentSession?}`; every
//! line after it is an entry, `{type, id, parentId, timestamp, …}`, and the
//! entries form a tree through `parentId`, since a branch or a rewind leaves
//! the abandoned entries in the file. Written by `SessionManager` in
//! `@earendil-works/pi-coding-agent` (`dist/core/session-manager.js`,
//! `CURRENT_SESSION_VERSION = 3`, read at 1.11.0); the message shapes are
//! `@earendil-works/pi-ai`'s (`dist/types.d.ts`).
//!
//! Each line is read in two steps, as Codex's are: the envelope first, its
//! `type` and `timestamp`, then the body by type. A body that does not parse
//! as its type expects still keeps the line's time, and a type this model
//! does not know is [`Body::Other`]. Every field is optional: a line is
//! never dropped for a field it lacks.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

/// One line of a session file.
#[derive(Debug, Clone)]
pub struct Line {
    /// When the entry was written. Every entry carries one, ISO 8601.
    pub timestamp: Option<DateTime<Utc>>,
    pub body: Body,
}

/// What a line is, by its `type`.
#[derive(Debug, Clone)]
pub enum Body {
    /// The header, line 1.
    Session(Header),
    /// A message: a prompt, a reply, a tool result, the system prompt, ….
    Message(Box<Message>),
    /// `model_change{provider, modelId}`: the model in use from here on.
    ModelChange { model_id: Option<String> },
    /// `thinking_level_change{thinkingLevel}`.
    ThinkingLevelChange { level: Option<String> },
    /// `session_info{name}`: the session's display name, as `/name` sets it.
    SessionInfo { name: Option<String> },
    /// `compaction`: earlier context replaced by a summary.
    Compaction,
    /// `branch_summary`: the summary of a branch the session came back from.
    BranchSummary,
    /// `context_edit`: an earlier entry's content replaced in the context.
    ContextEdit,
    /// `custom_message`: a message an extension put into the conversation.
    CustomMessage,
    /// Everything else: `custom` (an extension's own state), `label`,
    /// `usage`, and any type newer than this model. The type is kept.
    Other(String),
}

/// The header: which session this file is, and where it ran.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    pub version: Option<u32>,
    /// The session id. A uuid unless `--session-id` named it.
    pub id: Option<String>,
    pub timestamp: Option<DateTime<Utc>>,
    /// The working directory, resolved, as pi recorded it.
    pub cwd: Option<String>,
    /// The session this one came from: a file path when pi writes it
    /// (`/fork`, `/clone`, a handoff), an id when some extensions do.
    pub parent_session: Option<String>,
}

/// A `message` entry's message. pi's roles are `user`, `assistant`,
/// `toolResult` and `system`, plus its own `bashExecution`, `custom`,
/// `branchSummary` and `compactionSummary`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub role: Option<String>,
    #[serde(default)]
    pub content: Content,
    /// Assistant: the model that answered.
    pub model: Option<String>,
    /// Assistant: what the turn used.
    pub usage: Option<Usage>,
    /// Assistant: why the turn stopped: `stop`, `toolUse`, `length`,
    /// `error`, `aborted`, ….
    pub stop_reason: Option<String>,
    /// Assistant, when the turn failed: what went wrong.
    pub error_message: Option<String>,
    /// Tool result: the call it answers.
    pub tool_call_id: Option<String>,
    /// Tool result: whether the tool failed. Always written.
    pub is_error: Option<bool>,
}

/// Message content: a string, or a list of blocks.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Content {
    Text(String),
    Blocks(Vec<Block>),
    Other(Value),
}

impl Default for Content {
    fn default() -> Self {
        Content::Blocks(Vec::new())
    }
}

/// One content block.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum Block {
    #[serde(rename = "text")]
    Text {
        #[serde(default)]
        text: String,
    },
    #[serde(rename = "thinking")]
    Thinking {
        #[serde(default)]
        thinking: String,
    },
    #[serde(rename = "toolCall")]
    ToolCall(ToolCall),
    #[serde(other)]
    Other,
}

/// A tool call in an assistant message. `arguments` is a JSON object, not
/// a string as in Codex.
#[derive(Debug, Clone, Deserialize)]
pub struct ToolCall {
    pub id: Option<String>,
    pub name: Option<String>,
    #[serde(default)]
    pub arguments: Value,
}

/// Token usage of one assistant turn.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Usage {
    pub output: Option<u64>,
}

impl Content {
    /// The text blocks, joined; a string content as it is.
    pub fn text(&self) -> String {
        match self {
            Content::Text(s) => s.clone(),
            Content::Blocks(blocks) => blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Content::Other(_) => String::new(),
        }
    }

    /// The thinking blocks, joined.
    pub fn thinking(&self) -> String {
        match self {
            Content::Blocks(blocks) => blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Thinking { thinking } => Some(thinking.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        }
    }

    /// The tool calls, in the order the message lists them.
    pub fn tool_calls(&self) -> impl Iterator<Item = &ToolCall> {
        let blocks: &[Block] = match self {
            Content::Blocks(b) => b,
            _ => &[],
        };
        blocks.iter().filter_map(|b| match b {
            Block::ToolCall(tc) => Some(tc),
            _ => None,
        })
    }
}

/// Parse one line. `None` for a blank line or one that is not a JSON object
/// with a `type`.
pub fn parse_line(line: &str) -> Option<Line> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut v: Value = serde_json::from_str(trimmed).ok()?;
    let obj = v.as_object_mut()?;
    let kind = obj.get("type")?.as_str()?.to_string();
    let timestamp = obj
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.with_timezone(&Utc));
    let str_field = |name: &str| obj.get(name).and_then(Value::as_str).map(str::to_owned);
    let body = match kind.as_str() {
        "session" => Body::Session(serde_json::from_value(v.clone()).unwrap_or_default()),
        "message" => match obj.remove("message").map(serde_json::from_value) {
            Some(Ok(m)) => Body::Message(Box::new(m)),
            _ => Body::Other(kind),
        },
        "model_change" => Body::ModelChange {
            model_id: str_field("modelId"),
        },
        "thinking_level_change" => Body::ThinkingLevelChange {
            level: str_field("thinkingLevel"),
        },
        "session_info" => Body::SessionInfo {
            name: str_field("name"),
        },
        "compaction" => Body::Compaction,
        "branch_summary" => Body::BranchSummary,
        "context_edit" => Body::ContextEdit,
        "custom_message" => Body::CustomMessage,
        _ => Body::Other(kind),
    };
    Some(Line { timestamp, body })
}

/// The header, if `line` is one.
pub fn parse_header(line: &str) -> Option<Header> {
    match parse_line(line)?.body {
        Body::Session(h) => Some(h),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Lines below are from a pi 1.11.0 capture, trimmed to the fields read.

    #[test]
    fn header_and_entry_envelope() {
        let h = parse_header(r#"{"type":"session","version":3,"id":"01a2ae3e-18d0-7058-a7c1-442ec824f456","timestamp":"2026-12-25T17:27:14.897Z","cwd":"/w/p"}"#).unwrap();
        assert_eq!(h.version, Some(3));
        assert_eq!(
            h.id.as_deref(),
            Some("01a2ae3e-18d0-7058-a7c1-442ec824f456")
        );
        assert_eq!(h.cwd.as_deref(), Some("/w/p"));
        assert!(h.parent_session.is_none());

        let l = parse_line(r#"{"type":"model_change","id":"0ec51fe1","parentId":null,"timestamp":"2026-12-25T17:27:14.902Z","provider":"anthropic","modelId":"claude-opus-4-8"}"#).unwrap();
        assert!(l.timestamp.is_some());
        assert!(
            matches!(l.body, Body::ModelChange { model_id: Some(ref m) } if m == "claude-opus-4-8")
        );
    }

    #[test]
    fn assistant_tool_calls_and_results() {
        let l = parse_line(r#"{"type":"message","id":"839a72fa","parentId":"ab5d6f1c","timestamp":"2026-12-25T17:27:19.002Z","message":{"role":"assistant","content":[{"type":"text","text":"I'll do these in sequence."},{"type":"toolCall","id":"toolu_01","name":"bash","arguments":{"command":"wc -l notes.txt","timeout":null}}],"api":"anthropic-messages","provider":"anthropic","model":"claude-opus-4-8","usage":{"input":3,"output":245,"cacheRead":0,"cacheWrite":0,"totalTokens":248,"cost":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"total":0}},"stopReason":"toolUse","timestamp":1798219635649,"durationMs":3353,"thinkingLevel":"medium"}}"#).unwrap();
        let Body::Message(m) = l.body else { panic!() };
        assert_eq!(m.role.as_deref(), Some("assistant"));
        assert_eq!(m.usage.unwrap().output, Some(245));
        assert_eq!(m.content.text(), "I'll do these in sequence.");
        let calls: Vec<_> = m.content.tool_calls().collect();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].arguments["command"], "wc -l notes.txt");

        let l = parse_line(r#"{"type":"message","id":"6ee786a1","parentId":"5b5ef49c","timestamp":"2026-12-25T17:27:19.040Z","message":{"role":"toolResult","toolCallId":"toolu_01","toolName":"bash","content":[{"type":"text","text":"cat: missing.txt: No such file or directory"}],"isError":true,"timestamp":1798219639040,"durationMs":13}}"#).unwrap();
        let Body::Message(m) = l.body else { panic!() };
        assert_eq!(m.tool_call_id.as_deref(), Some("toolu_01"));
        assert_eq!(m.is_error, Some(true));
    }

    #[test]
    fn user_content_is_a_string_or_blocks() {
        let text = |line: &str| match parse_line(line).unwrap().body {
            Body::Message(m) => m.content.text(),
            _ => panic!(),
        };
        assert_eq!(
            text(
                r#"{"type":"message","timestamp":"2026-12-25T17:27:15.000Z","message":{"role":"user","content":"hi"}}"#
            ),
            "hi"
        );
        assert_eq!(
            text(
                r#"{"type":"message","timestamp":"2026-12-25T17:27:15.000Z","message":{"role":"user","content":[{"type":"text","text":"hi"},{"type":"image","data":"…","mimeType":"image/png"}]}}"#
            ),
            "hi"
        );
    }

    #[test]
    fn unknown_types_keep_their_time() {
        let l = parse_line(
            r#"{"type":"label","id":"a","parentId":"b","timestamp":"2026-12-25T17:27:15.000Z","targetId":"b","label":"x"}"#,
        )
        .unwrap();
        assert!(l.timestamp.is_some());
        assert!(matches!(l.body, Body::Other(ref t) if t == "label"));
        // A message whose body is not a message object.
        let l =
            parse_line(r#"{"type":"message","timestamp":"2026-12-25T17:27:15.000Z","message":7}"#)
                .unwrap();
        assert!(matches!(l.body, Body::Other(_)));
        assert!(parse_line("not json").is_none());
        assert!(parse_line(r#"{"no":"type"}"#).is_none());
    }
}
