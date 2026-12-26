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
//! omp (`@oh-my-pi/pi-coding-agent`, read at 19.8.14) writes the same
//! format, with a line before the header, `{type:"title", title, pad}`, a
//! fixed-width slot it rewrites in place, and entries of its own: a spawned
//! agent's `session_init`, with the agent's kind and the call that spawned
//! it, and `title_change`.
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
    /// omp's name for the session: its title line, or a `title_change`.
    Title { title: Option<String> },
    /// omp's first entry in a spawned agent's file: what kind of agent it is
    /// and the call that spawned it.
    SessionInit {
        agent: Option<String>,
        parent_tool_call_id: Option<String>,
    },
    /// `compaction`: earlier context replaced by a summary.
    Compaction,
    /// `branch_summary`: the summary of a branch the session came back from.
    BranchSummary,
    /// `context_edit`: an earlier entry's content replaced in the context.
    ContextEdit,
    /// `custom_message`: a message an extension put into the conversation.
    /// `details` is the extension's own, not sent to the model.
    CustomMessage {
        custom_type: Option<String>,
        details: Option<Value>,
    },
    /// `custom`: an extension's own state, kept beside the conversation.
    Custom {
        custom_type: Option<String>,
        data: Option<Value>,
    },
    /// Everything else: `label`, `usage`, and any type newer than this
    /// model. The type is kept.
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
    /// Tool result: what the tool recorded beside its output, its own shape.
    pub details: Option<Value>,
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

/// A spawned agent's run, as the extension that ran it records it, by the
/// session file the agent wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The extension's own id for the agent, when the record gives one.
    pub id: Option<String>,
    pub at: RunAt,
    /// The extension's name for the kind of agent: `scout`, `worker`, ….
    pub agent: Option<String>,
    pub end: Option<RunEnd>,
}

/// Which file a run's agent wrote, as the record names it.
#[derive(Debug, Clone, PartialEq)]
pub enum RunAt {
    /// The file's path.
    File(String),
    /// omp's agent id: the stem of the file, in the folder named after the
    /// file of the agent whose record it is.
    Child(String),
}

/// How a run ended, when the record says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    Completed,
    Failed,
    Stopped,
}

/// The runs a `pi-subagents` tool result records: `details.results[]`, one
/// per agent the call ran in the foreground, with the agent's `sessionFile`
/// and its `exitCode` (`docs/extension-api.md`, 0.91.0: "read the records
/// the session file already holds"). A zero exit is left unstated: the
/// call's own end is the agent's.
pub fn results_runs(details: &Value) -> Vec<Run> {
    let rows = details.get("results").and_then(Value::as_array);
    rows.into_iter()
        .flatten()
        .filter_map(|r| {
            Some(Run {
                id: None,
                at: RunAt::File(r.get("sessionFile")?.as_str()?.to_string()),
                agent: r.get("agent").and_then(Value::as_str).map(str::to_owned),
                end: match r.get("exitCode").and_then(Value::as_i64) {
                    Some(0) | None => None,
                    Some(_) => Some(RunEnd::Failed),
                },
            })
        })
        .collect()
}

/// The runs a `pi-subagents` completion notice records: a `custom_message`
/// of type `subagent-notify`, whose `details.runs[]` has each finished
/// background run's `status`, its `runId` (the launch result's `asyncId`)
/// and, as `sessionValue`, its session file.
pub fn notified_runs(custom_type: Option<&str>, details: &Value) -> Vec<Run> {
    if custom_type != Some("subagent-notify") {
        return Vec::new();
    }
    let rows = details.get("runs").and_then(Value::as_array);
    rows.into_iter()
        .flatten()
        .filter_map(|r| {
            let file = r.get("sessionValue")?.as_str()?;
            Some(Run {
                id: r.get("runId").and_then(Value::as_str).map(str::to_owned),
                at: RunAt::File(file.ends_with(".jsonl").then(|| file.to_string())?),
                agent: r.get("agent").and_then(Value::as_str).map(str::to_owned),
                end: match r.get("status").and_then(Value::as_str)? {
                    "completed" => Some(RunEnd::Completed),
                    "failed" => Some(RunEnd::Failed),
                    "stopped" => Some(RunEnd::Stopped),
                    _ => None,
                },
            })
        })
        .collect()
}

/// The run a `subagents:record` entry records: the `custom` entry
/// `@tintinweb/pi-subagents` and `@gotgenes/pi-subagents` append to the
/// spawner's file when an agent's run settles (`agent-record-entry.ts`,
/// 0.27.0; `persisted-record.ts`, 27.0.0). Its `id` is the one the spawning
/// call's result gives as `details.agentId`; its session file is
/// `sessionFile` (tintinweb, whose `outputFile` is a text transcript
/// elsewhere) or `outputFile` (gotgenes: "the run's session JSONL").
pub fn recorded_run(custom_type: Option<&str>, data: &Value) -> Option<Run> {
    if custom_type != Some("subagents:record") {
        return None;
    }
    let file = ["sessionFile", "outputFile"]
        .iter()
        .filter_map(|k| data.get(*k).and_then(Value::as_str))
        .find(|f| f.ends_with(".jsonl"))?;
    Some(Run {
        id: data.get("id").and_then(Value::as_str).map(str::to_owned),
        at: RunAt::File(file.to_string()),
        agent: data.get("type").and_then(Value::as_str).map(str::to_owned),
        end: match data.get("status").and_then(Value::as_str)? {
            "completed" => Some(RunEnd::Completed),
            "error" => Some(RunEnd::Failed),
            "aborted" | "stopped" => Some(RunEnd::Stopped),
            // `queued`, `running`, `steered`: not over.
            _ => None,
        },
    })
}

/// The runs omp's task tool records, by agent id: in the call's result
/// (`TaskToolDetails`, which always carries `projectAgentsDir`, `null` or
/// not), and in the `job_result` record of a call that ran in the
/// background, at its end. `results[]` lists each agent that finished, with
/// its `exitCode` and whether it was `aborted`; `progress[]` each agent the
/// call runs, `pending`, `running`, `completed`, `failed` or `aborted`
/// (`@oh-my-pi/pi-wire` `AgentProgress`, 19.8.14). A result without
/// `projectAgentsDir` is not omp's, and its ids are left alone: they name no
/// file.
pub fn task_runs(details: &Value) -> Vec<Run> {
    if details.get("projectAgentsDir").is_none() {
        return Vec::new();
    }
    let rows = |k: &str| {
        details
            .get(k)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    let row = |r: &Value, end: Option<RunEnd>| {
        Some(Run {
            id: None,
            at: RunAt::Child(
                r.get("id")?
                    .as_str()
                    .filter(|id| !id.is_empty())?
                    .to_string(),
            ),
            agent: r.get("agent").and_then(Value::as_str).map(str::to_owned),
            end,
        })
    };
    let finished = rows("results").filter_map(|r| {
        let failed = r
            .get("exitCode")
            .and_then(Value::as_i64)
            .is_some_and(|c| c != 0)
            || r.get("error")
                .and_then(Value::as_str)
                .is_some_and(|e| !e.is_empty());
        let end = if r.get("aborted").and_then(Value::as_bool) == Some(true) {
            RunEnd::Stopped
        } else if failed {
            RunEnd::Failed
        } else {
            RunEnd::Completed
        };
        row(r, Some(end))
    });
    let progress = rows("progress").filter_map(|r| {
        let end = match r.get("status").and_then(Value::as_str) {
            Some("completed") => Some(RunEnd::Completed),
            Some("failed") => Some(RunEnd::Failed),
            Some("aborted") => Some(RunEnd::Stopped),
            _ => None,
        };
        row(r, end)
    });
    let mut out: Vec<Run> = finished.collect();
    for run in progress {
        if !out.iter().any(|r| r.at == run.at) {
            out.push(run);
        }
    }
    out
}

/// The calls an omp `session_exit` record lists as still running when the
/// process ended (`pendingToolCalls`): cut off, never to finish. omp writes
/// the record into every session the process had open, a finished agent's
/// included, so the list is all it says about the agent.
pub fn calls_cut_off<'a>(custom_type: Option<&str>, data: &'a Value) -> Vec<&'a str> {
    if custom_type != Some("session_exit") {
        return Vec::new();
    }
    data.get("pendingToolCalls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| c.get("toolCallId").and_then(Value::as_str))
        .collect()
}

/// The call and the runs of an omp `job_result` record: a call that ran in
/// the background, its result once its agents settled.
pub fn job_runs<'a>(custom_type: Option<&str>, data: &'a Value) -> Option<(&'a str, Vec<Run>)> {
    if custom_type != Some("job_result") {
        return None;
    }
    let call = data.get("toolCallId")?.as_str()?;
    let details = data.get("result")?.get("details")?;
    Some((call, task_runs(details)))
}

/// The runs omp's report of its background jobs records: the result of a
/// call that manages them, `wait` or `cancel` (`details.op`, and `jobs[]`, a
/// `JobSnapshot` each, `async/job-control.ts`), and the `async-result`
/// message that delivers the jobs the model did not collect itself
/// (`details.jobs[]`, with `jobId` and `agentId`), 19.8.14. An agent's job
/// is of `type` `task`, its id the agent's, and its `status` `running`,
/// `completed`, `failed` or `cancelled`. A job a task call started also
/// gets a `job_result` record at its end; one started another way, by a
/// `task` call made from `eval`, ends only here.
pub fn job_report_runs(custom_type: Option<&str>, details: &Value) -> Vec<Run> {
    let id_key: &[&str] = match custom_type {
        None if details.get("op").and_then(Value::as_str).is_some() => &["id"],
        Some("async-result") => &["agentId", "jobId"],
        _ => return Vec::new(),
    };
    details
        .get("jobs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|j| j.get("type").and_then(Value::as_str) == Some("task"))
        .filter_map(|j| {
            let id = id_key
                .iter()
                .find_map(|k| j.get(*k).and_then(Value::as_str))
                .filter(|id| !id.is_empty())?;
            let end = match j.get("status").and_then(Value::as_str) {
                Some("completed") => Some(RunEnd::Completed),
                Some("failed") => Some(RunEnd::Failed),
                Some("cancelled") => Some(RunEnd::Stopped),
                _ => None,
            };
            Some(Run {
                id: None,
                at: RunAt::Child(id.to_string()),
                agent: None,
                end,
            })
        })
        .collect()
}

/// The agent a spawning call's result names by the extension's own id,
/// for one that runs on after the call returns or whose file the result
/// does not give: `details.agentId` (tintinweb, gotgenes), `details.asyncId`
/// (`pi-subagents`, a background run).
pub fn result_agent_id(details: &Value) -> Option<&str> {
    ["agentId", "asyncId"]
        .iter()
        .find_map(|k| details.get(*k).and_then(Value::as_str))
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
        // omp writes `model`, `<provider>/<id>`.
        "model_change" => Body::ModelChange {
            model_id: str_field("modelId").or_else(|| {
                str_field("model")
                    .map(|m| m.rsplit_once('/').map_or(m.clone(), |(_, id)| id.into()))
            }),
        },
        "thinking_level_change" => Body::ThinkingLevelChange {
            level: str_field("thinkingLevel"),
        },
        "session_info" => Body::SessionInfo {
            name: str_field("name"),
        },
        "title" | "title_change" => Body::Title {
            title: str_field("title"),
        },
        "session_init" => Body::SessionInit {
            agent: str_field("agent"),
            parent_tool_call_id: str_field("parentToolCallId"),
        },
        "compaction" => Body::Compaction,
        "branch_summary" => Body::BranchSummary,
        "context_edit" => Body::ContextEdit,
        "custom" => Body::Custom {
            custom_type: str_field("customType"),
            data: obj.get("data").cloned(),
        },
        "custom_message" => Body::CustomMessage {
            custom_type: str_field("customType"),
            details: obj.get("details").cloned(),
        },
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

/// The header among a file's first lines: the first, or the second after
/// omp's title line; and whether that line came first, which only omp
/// writes.
pub fn header_of<'a>(mut lines: impl Iterator<Item = &'a str>) -> Option<(Header, bool)> {
    let mut first = lines.by_ref().find(|l| !l.trim().is_empty())?;
    let titled = matches!(parse_line(first)?.body, Body::Title { .. });
    if titled {
        first = lines.find(|l| !l.trim().is_empty())?;
    }
    Some((parse_header(first)?, titled))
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

    // omp 19.8.14: agents started by a `task` call made from `eval`, whose
    // ends only omp's job reports record.
    #[test]
    fn omps_job_reports_end_the_agents_they_name() {
        let ends = |runs: Vec<Run>| -> Vec<(RunAt, Option<RunEnd>)> {
            runs.into_iter().map(|r| (r.at, r.end)).collect()
        };
        let wait: Value = serde_json::from_str(r#"{"op":"wait","meta":{"source":{"type":"report","value":"background jobs snapshot"}},"jobs":[{"id":"ReadNotes","type":"task","status":"completed","label":"ReadNotes","durationMs":3237,"settledAtMs":1798238873234},{"id":"Nester","type":"task","status":"running","label":"Nester"},{"id":"Leaf","type":"task","status":"failed"},{"id":"Gone","type":"task","status":"cancelled"},{"id":"build","type":"bash","status":"completed"}]}"#).unwrap();
        assert_eq!(
            ends(job_report_runs(None, &wait)),
            vec![
                (RunAt::Child("ReadNotes".into()), Some(RunEnd::Completed)),
                (RunAt::Child("Nester".into()), None),
                (RunAt::Child("Leaf".into()), Some(RunEnd::Failed)),
                (RunAt::Child("Gone".into()), Some(RunEnd::Stopped)),
            ]
        );
        let delivered: Value = serde_json::from_str(r#"{"meta":{"source":{"type":"report","value":"background job delivery"}},"jobs":[{"jobId":"CatMissing","type":"task","status":"completed","agentId":"CatMissing","label":"CatMissing","durationMs":3604}]}"#).unwrap();
        assert_eq!(
            ends(job_report_runs(Some("async-result"), &delivered)),
            vec![(RunAt::Child("CatMissing".into()), Some(RunEnd::Completed))]
        );
        // Another tool's result, or another message, names no job.
        assert!(job_report_runs(None, &delivered).is_empty());
        assert!(job_report_runs(Some("subagent-notify"), &delivered).is_empty());
    }
}
