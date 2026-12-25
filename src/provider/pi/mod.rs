//! The pi provider: session file lines in, [`Fact`]s out.
//!
//! One file is one agent's transcript, and every entry in it is by that
//! agent. The root's file is the main agent; the header on its first line
//! names the session.
//!
//! What this module knows that the model must not:
//!
//! - a `toolResult` message ends the call its `toolCallId` names, and its
//!   `isError` is the outcome, always written;
//! - a turn whose `stopReason` is `error` or `aborted` ran none of the tool
//!   calls it lists: pi's agent loop ends the turn there, before executing
//!   anything (`pi-agent-core` `dist/agent-loop.js`, 1.11.0), so they are not
//!   stated as calls that never finished;
//! - a `system` message is the prompt pi sends, written by the harness, not
//!   anything the agent did;
//! - `custom` entries, `label`s and `usage` records are what extensions and
//!   the interface keep beside the conversation, not the conversation.
//!
//! The entries form a tree through `parentId`: a rewind or `/tree` leaves
//! the branch it left in the file. Every entry is read, in the order it was
//! written, so the turns a branch abandoned stay on the timeline, as a
//! Claude Code rewind does in its one file.

pub mod discovery;
pub mod wire;

use serde_json::Value;

use crate::fact::{AgentKind, Fact, FactKind, Outcome, Statement};
use crate::provider::summary::{short_path, truncate_summary};
use crate::state::session::MAIN_ID;
use wire::{Body, Header, Line, Message, ToolCall, parse_line};

/// One session file being read.
#[derive(Debug, Clone, Default)]
pub struct Stream {
    /// For relativising paths in summaries, from the header.
    cwd: Option<String>,
}

impl Stream {
    pub fn new() -> Self {
        Stream::default()
    }

    /// Parse one line and state what it says. `None` for a blank or
    /// unparsable line, or one that states nothing.
    pub fn push(&mut self, line: &str) -> Option<Statement> {
        let line = parse_line(line)?;
        self.push_line(&line)
    }

    /// State what an already-parsed line says.
    pub fn push_line(&mut self, line: &Line) -> Option<Statement> {
        let ts = line.timestamp;
        let mut facts = match &line.body {
            Body::Session(header) => self.header(header),
            body => self.facts(MAIN_ID, body),
        };
        if facts.is_empty() {
            return None;
        }
        for f in &mut facts {
            if f.ts.is_none() && f.agent.is_some() {
                f.ts = ts;
            }
        }
        Some(Statement { at: ts, facts })
    }

    /// The header: the main agent, and where the session ran.
    fn header(&mut self, header: &Header) -> Vec<Fact> {
        self.cwd = header.cwd.clone();
        let mut out = vec![Fact {
            agent: Some(MAIN_ID.to_string()),
            ts: header.timestamp,
            kind: FactKind::Agent {
                kind: AgentKind::Main,
                parent: None,
                agent_type: Some("pi".into()),
                description: None,
                spawned_by: None,
                interactive: true,
            },
        }];
        if let Some(cwd) = &header.cwd {
            out.push(session_row("cwd", cwd));
        }
        out
    }

    /// Facts stated by one entry of `owner`'s transcript.
    fn facts(&self, owner: &str, body: &Body) -> Vec<Fact> {
        let by = |kind| Fact {
            agent: Some(owner.to_string()),
            ts: None,
            kind,
        };
        let mut out = Vec::new();
        match body {
            Body::Message(m) => self.message(owner, m, &mut out),
            Body::ModelChange { model_id } => {
                if let Some(model) = model_id {
                    out.push(by(FactKind::Model(model.clone())));
                }
            }
            Body::ThinkingLevelChange { level } => {
                if let Some(level) = level {
                    out.push(session_row("thinking", level));
                }
            }
            Body::SessionInfo { name } => {
                if let Some(name) = name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                    out.push(meta(FactKind::Title(name.to_string())));
                }
            }
            Body::Compaction => {
                out.push(meta(FactKind::Tally("compactions".into())));
                out.push(by(FactKind::Activity));
            }
            Body::BranchSummary | Body::ContextEdit | Body::CustomMessage => {
                out.push(by(FactKind::Activity));
            }
            // Written beside the conversation, by extensions or the
            // interface: nothing the agent did.
            Body::Session(_) | Body::Other(_) => {}
        }
        out
    }

    /// Facts stated by one message.
    fn message(&self, owner: &str, m: &Message, out: &mut Vec<Fact>) {
        let by = |kind| Fact {
            agent: Some(owner.to_string()),
            ts: None,
            kind,
        };
        match m.role.as_deref() {
            Some("user") => {
                let text = m.content.text();
                let text = text.trim_end();
                if !text.trim().is_empty() {
                    out.push(by(FactKind::Prompt(text.to_string())));
                } else {
                    out.push(by(FactKind::Activity));
                }
            }
            Some("assistant") => {
                if let Some(model) = &m.model {
                    out.push(by(FactKind::Model(model.clone())));
                }
                let text = m.content.text();
                let said = if text.trim().is_empty() {
                    m.content.thinking()
                } else {
                    text
                };
                if !said.trim().is_empty() {
                    out.push(by(FactKind::Reasoning(said)));
                }
                // A failed or aborted turn executed none of its calls.
                match m.stop_reason.as_deref() {
                    Some("error") => out.push(meta(FactKind::Tally("errored turns".into()))),
                    Some("aborted") => out.push(meta(FactKind::Tally("aborted turns".into()))),
                    _ => {
                        for call in m.content.tool_calls() {
                            let Some(id) = &call.id else { continue };
                            let name = call.name.clone().unwrap_or_default();
                            out.push(by(FactKind::ToolStart {
                                call: id.clone(),
                                summary: summarize(&name, call, self.cwd.as_deref()),
                                name,
                            }));
                        }
                    }
                }
                if let Some(output) = m.usage.as_ref().and_then(|u| u.output).filter(|&o| o > 0) {
                    out.push(by(FactKind::Tokens {
                        output,
                        dedup: None,
                    }));
                }
            }
            Some("toolResult") => {
                if let (Some(call), Some(is_error)) = (&m.tool_call_id, m.is_error) {
                    out.push(by(FactKind::ToolEnd {
                        call: call.clone(),
                        outcome: if is_error { Outcome::Err } else { Outcome::Ok },
                    }));
                }
            }
            // The prompt and tools the harness sends.
            Some("system") => {}
            // A command the person ran with `!`, a message an extension
            // added, a summary pi wrote: the conversation moved.
            _ => {}
        }
        if !out.iter().any(|f| f.agent.as_deref() == Some(owner))
            && m.role.as_deref() != Some("system")
        {
            out.push(by(FactKind::Activity));
        }
    }
}

/// Session metadata, about no agent.
fn meta(kind: FactKind) -> Fact {
    Fact {
        agent: None,
        ts: None,
        kind,
    }
}

fn session_row(label: &str, value: &str) -> Fact {
    meta(FactKind::Session {
        label: label.into(),
        value: value.into(),
    })
}

// ---------------------------------------------------------------------------
// Tool summaries: pi's tool vocabulary
// ---------------------------------------------------------------------------

/// A one-line rendering of a call's arguments. pi's own tools
/// (`dist/core/tools/`, 1.11.0) take a `command` (`bash`, `powershell`), a
/// `path` (`read`, `write`, `edit`, `ls`), or a `pattern` with an optional
/// `path` (`find`, `grep`). Any other tool, an extension's or an MCP
/// server's, is shown by the first of those fields it has, else by its
/// arguments as written.
fn summarize(name: &str, call: &ToolCall, cwd: Option<&str>) -> Option<String> {
    let args = call.arguments.as_object()?;
    let field = |k: &str| {
        args.get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    };
    let path = |k: &str| field(k).map(|p| short_path(p, cwd));
    match name {
        "find" | "grep" => {
            let pattern = field("pattern")?;
            Some(truncate_summary(&match path("path") {
                Some(p) => format!("{pattern} in {p}"),
                None => pattern.to_string(),
            }))
        }
        _ => field("command")
            .map(truncate_summary)
            .or_else(|| path("path"))
            .or_else(|| {
                field("pattern")
                    .or_else(|| field("query"))
                    .or_else(|| field("url"))
                    .map(truncate_summary)
            })
            .or_else(|| (!args.is_empty()).then(|| truncate_summary(&call.arguments.to_string()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every capture under `assets/pi/`, each a real session as pi wrote it
    /// (promoted by verify-zoe), opened the way `zoe <file>` opens it and
    /// run through the whole conformance check.
    #[test]
    fn captures_conform() {
        let Some(dir) = crate::provider::harness::fixture_dir("pi") else {
            return;
        };
        let mut fixtures: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        fixtures.sort();
        assert!(!fixtures.is_empty(), "no fixtures under {}", dir.display());
        for fixture in fixtures {
            let name = fixture.file_name().unwrap().to_str().unwrap().to_string();
            // A fixture is laid out as a `--session-dir` holds a session: the
            // root file directly in it.
            let root = std::fs::read_dir(&fixture)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|p| discovery::session_file(p).is_some())
                .unwrap_or_else(|| panic!("{name}: no root"));
            let session = crate::provider::open(&crate::provider::Target::Path(root), None)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(session.provider, crate::provider::Provider::Pi);
            let paths: Vec<std::path::PathBuf> =
                session.every_file().map(|f| f.path.clone()).collect();
            let streams = move || -> Vec<Vec<Statement>> {
                paths
                    .iter()
                    .map(|path| {
                        let text = crate::provider::text::read_to_string(path).unwrap();
                        let mut s = Stream::new();
                        text.lines().filter_map(|l| s.push(l)).collect()
                    })
                    .collect()
            };
            crate::provider::harness::conform("pi", &name, streams);
        }
    }

    fn kinds(st: &Statement) -> Vec<&'static str> {
        st.facts.iter().map(|f| f.kind.name()).collect()
    }

    const HEADER: &str = r#"{"type":"session","version":3,"id":"s","timestamp":"2026-12-25T17:27:14.897Z","cwd":"/w/p"}"#;

    #[test]
    fn header_states_main_and_cwd() {
        let mut s = Stream::new();
        let st = s.push(HEADER).unwrap();
        assert_eq!(kinds(&st), ["Agent", "Session"]);
        assert!(matches!(
            st.facts[0].kind,
            FactKind::Agent {
                kind: AgentKind::Main,
                interactive: true,
                ..
            }
        ));
        assert!(st.at.is_some());
    }

    #[test]
    fn a_turn_states_its_calls_and_their_outcomes() {
        let mut s = Stream::new();
        s.push(HEADER);
        let st = s.push(r#"{"type":"message","id":"a","parentId":"u","timestamp":"2026-12-25T17:27:19.002Z","message":{"role":"assistant","content":[{"type":"text","text":"Reading."},{"type":"toolCall","id":"c1","name":"read","arguments":{"path":"/w/p/notes.txt"}},{"type":"toolCall","id":"c2","name":"bash","arguments":{"command":"cat missing.txt"}}],"model":"claude-opus-4-8","usage":{"output":245},"stopReason":"toolUse"}}"#).unwrap();
        assert_eq!(
            kinds(&st),
            ["Model", "Reasoning", "ToolStart", "ToolStart", "Tokens"]
        );
        let summaries: Vec<_> = st
            .facts
            .iter()
            .filter_map(|f| match &f.kind {
                FactKind::ToolStart { summary, .. } => summary.clone(),
                _ => None,
            })
            .collect();
        assert_eq!(summaries, ["notes.txt", "cat missing.txt"]);

        let end = |line: &str| match &s.clone().push(line).unwrap().facts[0].kind {
            FactKind::ToolEnd { outcome, .. } => *outcome,
            k => panic!("{k:?}"),
        };
        assert_eq!(
            end(
                r#"{"type":"message","timestamp":"2026-12-25T17:27:19.040Z","message":{"role":"toolResult","toolCallId":"c2","toolName":"bash","content":[],"isError":true}}"#
            ),
            Outcome::Err
        );
        assert_eq!(
            end(
                r#"{"type":"message","timestamp":"2026-12-25T17:27:19.040Z","message":{"role":"toolResult","toolCallId":"c1","toolName":"read","content":[],"isError":false}}"#
            ),
            Outcome::Ok
        );
    }

    /// A failed turn ran nothing: its calls are not stated, so none is left
    /// pending forever.
    #[test]
    fn a_failed_turn_runs_no_calls() {
        let mut s = Stream::new();
        s.push(HEADER);
        let st = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:27:19.002Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"c1","name":"bash","arguments":{"command":"ls"}}],"model":"m","usage":{"output":0},"stopReason":"aborted"}}"#).unwrap();
        assert_eq!(kinds(&st), ["Model", "Tally"]);
        let st = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:27:19.002Z","message":{"role":"assistant","content":[],"model":"m","usage":{"output":0},"stopReason":"error","errorMessage":"OAuth refresh failed"}}"#).unwrap();
        assert_eq!(kinds(&st), ["Model", "Tally"]);
    }

    #[test]
    fn prompts_names_and_settings() {
        let mut s = Stream::new();
        s.push(HEADER);
        let st = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:27:15.000Z","message":{"role":"user","content":"Read notes.txt\n"}}"#).unwrap();
        assert!(matches!(&st.facts[0].kind, FactKind::Prompt(p) if p == "Read notes.txt"));
        let st = s.push(r#"{"type":"session_info","id":"i","parentId":"a","timestamp":"2026-12-25T17:27:15.000Z","name":"notes check"}"#).unwrap();
        assert!(st.is_session_meta());
        assert!(matches!(&st.facts[0].kind, FactKind::Title(t) if t == "notes check"));
        let st = s.push(r#"{"type":"thinking_level_change","id":"t","parentId":null,"timestamp":"2026-12-25T17:27:15.000Z","thinkingLevel":"medium"}"#).unwrap();
        assert!(st.is_session_meta());
        let st = s.push(r#"{"type":"model_change","id":"m","parentId":null,"timestamp":"2026-12-25T17:27:15.000Z","provider":"anthropic","modelId":"claude-opus-4-8"}"#).unwrap();
        assert!(matches!(&st.facts[0].kind, FactKind::Model(m) if m == "claude-opus-4-8"));
        // The system prompt, an extension's state, a label: nothing.
        assert!(s.push(r#"{"type":"message","timestamp":"2026-12-25T17:27:15.000Z","message":{"role":"system","content":"…"}}"#).is_none());
        assert!(s.push(r#"{"type":"custom","id":"c","parentId":null,"timestamp":"2026-12-25T17:27:15.000Z","customType":"x","data":{}}"#).is_none());
        assert!(s.push(r#"{"type":"label","id":"l","parentId":null,"timestamp":"2026-12-25T17:27:15.000Z","targetId":"a","label":"x"}"#).is_none());
    }

    #[test]
    fn summaries_follow_pis_tools() {
        let call = |name: &str, args: &str| ToolCall {
            id: Some("c".into()),
            name: Some(name.into()),
            arguments: serde_json::from_str(args).unwrap(),
        };
        let s = |name, args| summarize(name, &call(name, args), Some("/w/p"));
        assert_eq!(
            s("grep", r#"{"pattern":"TODO","path":"/w/p/src"}"#).as_deref(),
            Some("TODO in src")
        );
        assert_eq!(s("find", r#"{"pattern":"*.rs"}"#).as_deref(), Some("*.rs"));
        assert_eq!(
            s("edit", r#"{"path":"/w/p/a.rs","edits":[]}"#).as_deref(),
            Some("a.rs")
        );
        assert_eq!(
            s("web_fetch", r#"{"url":"https://x"}"#).as_deref(),
            Some("https://x")
        );
        assert_eq!(s("mystery", r#"{"n":1}"#).as_deref(), Some(r#"{"n":1}"#));
        assert_eq!(s("mystery", "{}"), None);
    }
}
