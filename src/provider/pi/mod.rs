//! The pi provider: session file lines in, [`Fact`]s out.
//!
//! One file is one agent's transcript, and every entry in it is by that
//! agent. The root's file is the main agent; the header on its first line
//! names the session. A file in the session's folder is a spawned agent's
//! (see `discovery`), named by where it sits.
//!
//! What this module knows that the model must not:
//!
//! - a `toolResult` message ends the call its `toolCallId` names, and its
//!   `isError` is the outcome, always written;
//! - a turn whose `stopReason` is `error` or `aborted` ran none of the tool
//!   calls it lists: pi's agent loop ends the turn there, before executing
//!   anything (`pi-agent-core` `dist/agent-loop.js`, 1.11.0), so they are not
//!   stated as calls that never finished. An `aborted` one is the agent cut
//!   short (Escape, or an RPC client's `abort`) and is stated as `Interrupted`:
//!   for an extension's subagent it is often the only record of its stop,
//!   since the spawner's error result can name no run;
//! - a `system` message is the prompt pi sends, written by the harness, not
//!   anything the agent did;
//! - `custom` entries, `label`s and `usage` records are what extensions and
//!   the interface keep beside the conversation, not the conversation;
//! - an agent's file that was forked from another starts with a copy of that
//!   conversation, every entry with its first time, before its own header's
//!   (`SessionManager.forkFrom`): what the agent was given, not what it did;
//! - a `user` message in an agent's file is what the spawner sent it, not
//!   anything a person typed: its first is the agent's task;
//! - `pi-subagents`, the extension most sessions with agents use, records
//!   each agent it ran by the agent's session file: in its tool result's
//!   `details.results[]` for one run in the foreground, with its exit code,
//!   and in a `subagent-notify` message's `details.runs[]` for one that ran
//!   in the background, with how it ended. That file names the agent, so the
//!   call that spawned it and its end are stated as recorded;
//! - omp, which writes this format and has agents of its own, names each
//!   agent its `task` tool runs by an id, the stem of the agent's file in
//!   the folder named after the spawner's: in the call's result, and, since
//!   the call runs in the background, in a `job_result` record when its
//!   agents settle, with how each ended. The agent's own file opens with a
//!   `session_init` that names its kind and the call that spawned it;
//! - omp's `session_exit` record is written when an agent's session is
//!   disposed of, minutes after its last turn: not anything it did, except
//!   the calls it lists as pending when the process ended. Those were cut
//!   off, and the agent with them: omp runs its task agents in its own
//!   process, and Escape leaves them running, so quitting omp is how they
//!   stop mid-call;
//!
//! The entries form a tree through `parentId`: a rewind or `/tree` leaves
//! the branch it left in the file. Every entry is read, in the order it was
//! written, so the turns a branch abandoned stay on the timeline, as a
//! Claude Code rewind does in its one file.

pub mod discovery;
pub mod wire;

use serde_json::Value;

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use crate::fact::{AgentKind, AgentStatus, Fact, FactKind, Outcome, Statement};
use crate::provider::summary::{short_path, truncate_summary};
use crate::provider::{FileRole, SessionFile};
use crate::state::session::MAIN_ID;
use wire::{Body, Header, Line, Message, Run, RunAt, RunEnd, ToolCall, parse_line};

/// One session file being read.
#[derive(Debug, Clone, Default)]
pub struct Stream {
    /// The agent that wrote the session, the main agent's name: pi or omp.
    agent: &'static str,
    /// For relativising paths in summaries, from the header.
    cwd: Option<String>,
    /// Whose file this is, when it is not the main agent's.
    spawned: Option<Spawned>,
    /// What the session's folder can be called, and the session's id: how
    /// a recorded path names one of its agents.
    names: Vec<String>,
    root: String,
    /// When each call began, for the spawns its result reveals.
    started: HashMap<String, Option<DateTime<Utc>>>,
    /// The agents this file's agent ran, by the extension's own id, and the
    /// calls whose results named them by it.
    ids: HashMap<String, String>,
    calls: HashMap<String, String>,
    /// Agents whose spawning call is stated, and the calls stated as spawns.
    linked: HashSet<String>,
    spawns: HashSet<String>,
    /// The time of the line being read.
    at: Option<DateTime<Utc>>,
}

/// A spawned agent's file: who it is, who spawned it, and what it has said.
#[derive(Debug, Clone)]
struct Spawned {
    agent: String,
    parent: String,
    /// When its header was written; entries before it were copied in.
    since: Option<DateTime<Utc>>,
    tasked: bool,
}

impl Stream {
    pub fn new() -> Self {
        Stream::default()
    }

    /// The stream for one file of a session: the main agent's for its root,
    /// else the agent's whose transcript it is.
    pub fn for_file(file: &SessionFile) -> Self {
        let spawned = match &file.role {
            FileRole::Agent { parent } => discovery::agent_of(&file.path).map(|agent| Spawned {
                agent,
                parent: parent.clone(),
                since: None,
                tasked: false,
            }),
            _ => None,
        };
        Stream {
            agent: file.provider.name(),
            spawned,
            names: discovery::folder_names(file),
            root: file.session.clone(),
            ..Stream::default()
        }
    }

    fn owner(&self) -> &str {
        self.spawned.as_ref().map_or(MAIN_ID, |s| s.agent.as_str())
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
        if let (Some(since), Some(at)) = (self.spawned.as_ref().and_then(|s| s.since), ts)
            && at < since
            && !matches!(line.body, Body::Session(_))
        {
            return None;
        }
        self.at = ts;
        let mut facts = match &line.body {
            Body::Session(header) => self.header(header),
            body => self.facts(body),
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

    /// The header: the main agent, and where the session ran; or the agent
    /// whose file this is.
    fn header(&mut self, header: &Header) -> Vec<Fact> {
        self.cwd = header.cwd.clone();
        if let Some(s) = &mut self.spawned {
            s.since = header.timestamp;
            return vec![Fact {
                agent: Some(s.agent.clone()),
                ts: header.timestamp,
                kind: FactKind::Agent {
                    kind: AgentKind::Subagent,
                    parent: Some(s.parent.clone()),
                    agent_type: None,
                    description: None,
                    spawned_by: None,
                    interactive: false,
                },
            }];
        }
        let mut out = vec![Fact {
            agent: Some(MAIN_ID.to_string()),
            ts: header.timestamp,
            kind: FactKind::Agent {
                kind: AgentKind::Main,
                parent: None,
                agent_type: Some(
                    if self.agent.is_empty() {
                        "pi"
                    } else {
                        self.agent
                    }
                    .into(),
                ),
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

    /// Facts stated by one entry of this file's agent.
    fn facts(&mut self, body: &Body) -> Vec<Fact> {
        let owner = self.owner().to_string();
        let owner = owner.as_str();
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
                if let Some(level) = level.as_ref().filter(|_| self.spawned.is_none()) {
                    out.push(session_row("thinking", level));
                }
            }
            Body::SessionInfo { name } => {
                // An agent's file is named by the extension, for its own
                // listing; its task says more.
                if let Some(name) = name.as_deref().map(str::trim).filter(|n| !n.is_empty())
                    && self.spawned.is_none()
                {
                    out.push(meta(FactKind::Title(name.to_string())));
                }
            }
            Body::Title { title } => {
                if let Some(title) = title.as_deref().map(str::trim).filter(|t| !t.is_empty())
                    && self.spawned.is_none()
                {
                    out.push(meta(FactKind::Title(title.to_string())));
                }
            }
            Body::SessionInit {
                agent,
                parent_tool_call_id,
            } => {
                if let Some(s) = &mut self.spawned {
                    out.push(by(FactKind::Agent {
                        kind: AgentKind::Subagent,
                        parent: Some(s.parent.clone()),
                        agent_type: agent.clone(),
                        description: None,
                        spawned_by: parent_tool_call_id.clone(),
                        interactive: false,
                    }));
                    // omp sends every agent its assignment inside the same
                    // template ("Complete assignment thoroughly: # Target …"),
                    // so its first message tells agents apart by nothing. The
                    // name its spawner gave it does: the file's stem, after
                    // the spawner's own name for a nested agent (`Nester.Leaf`).
                    s.tasked = true;
                    let stem = s.agent.rsplit('/').next().unwrap_or(&s.agent);
                    let spawner = s.parent.rsplit('/').next().unwrap_or(&s.parent);
                    let name = stem
                        .strip_prefix(spawner)
                        .and_then(|n| n.strip_prefix('.'))
                        .filter(|n| !n.is_empty())
                        .unwrap_or(stem);
                    out.push(by(FactKind::Label {
                        agent_type: None,
                        description: Some(name.to_string()),
                    }));
                }
            }
            Body::Compaction => {
                out.push(meta(FactKind::Tally("compactions".into())));
                out.push(by(FactKind::Activity));
            }
            Body::CustomMessage {
                custom_type,
                details,
            } => {
                if let Some(details) = details {
                    let mut runs = wire::notified_runs(custom_type.as_deref(), details);
                    runs.extend(wire::job_report_runs(custom_type.as_deref(), details));
                    self.runs(owner, None, runs, &mut out);
                }
                out.push(by(FactKind::Activity));
            }
            Body::BranchSummary | Body::ContextEdit => {
                out.push(by(FactKind::Activity));
            }
            // Written beside the conversation, by extensions or the
            // interface: nothing the agent did.
            Body::Custom { custom_type, data } => {
                let Some(data) = data else { return out };
                if let Some(run) = wire::recorded_run(custom_type.as_deref(), data) {
                    self.runs(owner, None, vec![run], &mut out);
                }
                if let Some((call, runs)) = wire::job_runs(custom_type.as_deref(), data) {
                    let call = call.to_string();
                    self.runs(owner, Some(&call), runs, &mut out);
                }
                let cut = wire::calls_cut_off(custom_type.as_deref(), data);
                if !cut.is_empty() {
                    for call in cut {
                        out.push(by(FactKind::ToolEnd {
                            call: call.to_string(),
                            outcome: Outcome::Err,
                        }));
                    }
                    out.push(by(FactKind::Interrupted));
                }
            }
            Body::Session(_) | Body::Other(_) => {}
        }
        out
    }

    /// Facts stated by one message.
    fn message(&mut self, owner: &str, m: &Message, out: &mut Vec<Fact>) {
        let by = |kind| Fact {
            agent: Some(owner.to_string()),
            ts: None,
            kind,
        };
        match m.role.as_deref() {
            Some("user") => {
                let text = m.content.text();
                match &mut self.spawned {
                    _ if text.trim().is_empty() => {}
                    None => out.push(by(FactKind::Prompt(text.trim_end().to_string()))),
                    Some(s) if !s.tasked => {
                        s.tasked = true;
                        out.push(by(FactKind::Label {
                            agent_type: None,
                            description: Some(truncate_summary(text.trim())),
                        }));
                    }
                    Some(_) => {}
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
                // A failed or aborted turn executed none of its calls. An
                // aborted one is the agent cut short, as Escape cuts it.
                match m.stop_reason.as_deref() {
                    Some("error") => out.push(meta(FactKind::Tally("errored turns".into()))),
                    Some("aborted") => {
                        out.push(meta(FactKind::Tally("aborted turns".into())));
                        out.push(by(FactKind::Interrupted));
                    }
                    _ => {
                        for call in m.content.tool_calls() {
                            let Some(id) = &call.id else { continue };
                            self.started.insert(id.clone(), self.at);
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
                if let (Some(details), Some(call)) = (&m.details, &m.tool_call_id) {
                    let mut runs = wire::results_runs(details);
                    runs.extend(wire::task_runs(details));
                    self.runs(owner, Some(call), runs, out);
                    // A report of jobs ends agents; it spawned none of them.
                    let reported = wire::job_report_runs(None, details);
                    self.runs(owner, None, reported, out);
                    if let Some(id) = wire::result_agent_id(details) {
                        self.named(owner, call, id, out);
                    }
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

impl Stream {
    /// What a record of agents' runs states: for a spawning call's result,
    /// that the call spawned each, and of what kind; for any record, how
    /// each ended when it says. A run is named by its session file, so one
    /// whose file is outside this session states nothing.
    fn runs(&mut self, owner: &str, call: Option<&str>, runs: Vec<Run>, out: &mut Vec<Fact>) {
        for run in runs {
            let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
            let agent = match &run.at {
                RunAt::File(file) => discovery::agent_at(file, &names, &self.root),
                RunAt::Child(id) if owner == MAIN_ID => Some(id.clone()),
                RunAt::Child(id) => Some(format!("{owner}/{id}")),
            };
            let Some(agent) = agent.filter(|a| a != owner && a != MAIN_ID) else {
                continue;
            };
            // The call that spawned it: this one, or the one whose result
            // named it by the extension's id, whichever was read first.
            let spawner = call.map(str::to_owned).or_else(|| {
                let id = run.id.as_ref()?;
                self.ids.insert(id.clone(), agent.clone());
                self.calls.get(id).cloned()
            });
            let linked =
                spawner.is_some_and(|c| self.link(owner, &c, &agent, run.agent.clone(), out));
            if !linked && run.agent.is_some() {
                out.push(about(
                    &agent,
                    FactKind::Label {
                        agent_type: run.agent.clone(),
                        description: None,
                    },
                ));
            }
            if let Some(end) = run.end {
                out.push(about(
                    &agent,
                    FactKind::Ended(match end {
                        RunEnd::Completed => AgentStatus::Done,
                        RunEnd::Failed => AgentStatus::Failed,
                        RunEnd::Stopped => AgentStatus::Stopped,
                    }),
                ));
            }
        }
    }

    /// A call's result names an agent by the extension's own id: the
    /// agent's run record, read before or after, says which file is its.
    fn named(&mut self, owner: &str, call: &str, id: &str, out: &mut Vec<Fact>) {
        self.calls.insert(id.to_string(), call.to_string());
        if let Some(agent) = self.ids.get(id).cloned() {
            self.link(owner, call, &agent, None, out);
        }
    }

    /// State that `call` spawned `agent`, once per agent: the spawn and the
    /// join, dated when the call began, where they belong rather than at the
    /// result. Whether it was stated now.
    fn link(
        &mut self,
        owner: &str,
        call: &str,
        agent: &str,
        kind: Option<String>,
        out: &mut Vec<Fact>,
    ) -> bool {
        if !self.linked.insert(agent.to_string()) {
            return false;
        }
        let began = self.started.get(call).copied().flatten();
        if self.spawns.insert(call.to_string()) {
            out.push(Fact {
                agent: Some(owner.to_string()),
                ts: began,
                kind: FactKind::Spawn { call: call.into() },
            });
        }
        out.push(Fact {
            ts: began,
            ..about(
                agent,
                FactKind::Agent {
                    kind: AgentKind::Subagent,
                    parent: Some(owner.to_string()),
                    agent_type: kind,
                    description: None,
                    spawned_by: Some(call.into()),
                    interactive: false,
                },
            )
        });
        true
    }
}

/// A fact about `agent`, dated by its record.
fn about(agent: &str, kind: FactKind) -> Fact {
    Fact {
        agent: Some(agent.to_string()),
        ts: None,
        kind,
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
        // pi's and omp's, one format read by this one module.
        for provider in [
            crate::provider::Provider::Pi,
            crate::provider::Provider::Omp,
        ] {
            conform_fixtures(provider);
        }
    }

    fn conform_fixtures(provider: crate::provider::Provider) {
        for (name, fixture) in fixtures(provider) {
            // A fixture is laid out as a `--session-dir` holds a session: the
            // root file directly in it.
            let root = std::fs::read_dir(&fixture)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|p| discovery::session_file(p).is_some())
                .unwrap_or_else(|| panic!("{name}: no root"));
            conform_root(provider, root, &name);
        }
    }

    /// `omp gc` archives a session as its own file gzipped and its folder as
    /// it was: read from there, every omp capture says what it says plain.
    #[test]
    fn archived_omp_captures_conform_to_the_same_goldens() {
        use crate::provider::Provider;
        for (name, fixture) in fixtures(Provider::Omp) {
            let copy = crate::provider::env::scratch("omp-archive-conform").join("-work-x");
            let mut root = None;
            let mut dirs = vec![fixture.clone()];
            while let Some(dir) = dirs.pop() {
                for path in std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()) {
                    if path.is_dir() {
                        dirs.push(path);
                        continue;
                    }
                    let to = copy.join(path.strip_prefix(&fixture).unwrap());
                    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                    let bytes = std::fs::read(&path).unwrap();
                    if dir == fixture && path.extension().is_some_and(|e| e == "jsonl") {
                        let gz = to.with_extension("jsonl.gz");
                        std::fs::write(&gz, crate::provider::text::gzip(&bytes)).unwrap();
                        root = Some(gz);
                    } else {
                        std::fs::write(&to, bytes).unwrap();
                    }
                }
            }
            let root = root.unwrap_or_else(|| panic!("{name}: no root"));
            conform_root(Provider::Omp, root, &name);
            std::fs::remove_dir_all(copy.parent().unwrap()).unwrap();
        }
    }

    /// pi and omp are one format: asked for either, a session opens as the
    /// agent its first line says wrote it.
    #[test]
    fn a_forced_pi_or_omp_opens_as_whoever_wrote_it() {
        use crate::provider::{Provider, Target, open};
        for (written, asked) in [(Provider::Omp, Provider::Pi), (Provider::Pi, Provider::Omp)] {
            for (name, fixture) in fixtures(written) {
                let root = std::fs::read_dir(&fixture)
                    .unwrap()
                    .flatten()
                    .map(|e| e.path())
                    .find(|p| discovery::session_file(p).is_some())
                    .unwrap();
                let s = open(&Target::Path(root), Some(asked))
                    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
                assert_eq!(s.provider, written, "{name}");
            }
        }
    }

    /// The fixture folders of `provider`, by name, in name order.
    fn fixtures(provider: crate::provider::Provider) -> Vec<(String, std::path::PathBuf)> {
        let Some(dir) = crate::provider::harness::fixture_dir(provider.name()) else {
            return Vec::new();
        };
        let mut fixtures: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        fixtures.sort();
        assert!(!fixtures.is_empty(), "no fixtures under {}", dir.display());
        fixtures
            .into_iter()
            .map(|f| (f.file_name().unwrap().to_str().unwrap().to_string(), f))
            .collect()
    }

    /// The session `root` opens, read the way zoe reads it, through the
    /// conformance check against `name`'s goldens.
    fn conform_root(provider: crate::provider::Provider, root: std::path::PathBuf, name: &str) {
        let session = crate::provider::open(&crate::provider::Target::Path(root), None)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(session.provider, provider, "{name}");
        // Each file read by its own stream, as zoe reads it: the root's
        // as the main agent, the rest as the agents they are.
        let files: Vec<crate::provider::SessionFile> = session.every_file().cloned().collect();
        let streams = move || -> Vec<Vec<Statement>> {
            files
                .iter()
                .map(|file| {
                    let text = crate::provider::text::read_to_string(&file.path).unwrap();
                    let mut s = Stream::for_file(file);
                    text.lines().filter_map(|l| s.push(l)).collect()
                })
                .collect()
        };
        crate::provider::harness::conform(provider.name(), name, streams);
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

    const STEM: &str = "2026-12-25T17-27-14-897Z_s";

    fn file(rel: &str, role: FileRole) -> SessionFile {
        SessionFile {
            provider: crate::provider::Provider::Pi,
            path: format!("/h/--w-p--/{rel}").into(),
            session: "s".into(),
            role,
            read: crate::provider::ReadMode::Tail,
            project_key: "/w/p".into(),
            modified: std::time::SystemTime::UNIX_EPOCH,
        }
    }

    fn agents_of(st: &Statement) -> Vec<Option<&str>> {
        st.facts.iter().map(|f| f.agent.as_deref()).collect()
    }

    /// An agent's file states the agent, not the session: its spawner from
    /// discovery, its task as what it is for, and none of what it was
    /// handed as a fork's copy of its spawner's conversation.
    #[test]
    fn an_agents_file_states_the_agent() {
        let f = file(
            &format!("{STEM}/r1/run-0/session.jsonl"),
            FileRole::Agent {
                parent: "main".into(),
            },
        );
        let mut s = Stream::for_file(&f);
        let st = s.push(r#"{"type":"session","version":3,"id":"c","timestamp":"2026-12-25T18:00:00.000Z","cwd":"/w/p","parentSession":"/h/--w-p--/x.jsonl"}"#).unwrap();
        assert_eq!(kinds(&st), ["Agent"]);
        assert_eq!(agents_of(&st), [Some("r1/run-0/session")]);
        assert!(matches!(
            &st.facts[0].kind,
            FactKind::Agent { kind: AgentKind::Subagent, parent: Some(p), interactive: false, .. } if p == "main"
        ));
        // Copied in before its header: not its own.
        assert!(s.push(r#"{"type":"message","timestamp":"2026-12-25T17:59:00.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"old","name":"read","arguments":{"path":"a"}}],"stopReason":"toolUse"}}"#).is_none());
        // The extension's name for its listing states nothing; the task does.
        assert!(s.push(r#"{"type":"session_info","timestamp":"2026-12-25T18:00:00.100Z","name":"subagent-scout-1"}"#).is_none());
        let task = s.push(r#"{"type":"message","timestamp":"2026-12-25T18:00:00.200Z","message":{"role":"user","content":[{"type":"text","text":"Task: read it"}]}}"#).unwrap();
        assert!(
            matches!(&task.facts[0].kind, FactKind::Label { description: Some(d), .. } if d == "Task: read it")
        );
        let steer = s.push(r#"{"type":"message","timestamp":"2026-12-25T18:00:01.000Z","message":{"role":"user","content":[{"type":"text","text":"also this"}]}}"#).unwrap();
        assert_eq!(kinds(&steer), ["Activity"]);
        let call = s.push(r#"{"type":"message","timestamp":"2026-12-25T18:00:02.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"c1","name":"read","arguments":{"path":"a"}}],"stopReason":"toolUse"}}"#).unwrap();
        assert_eq!(agents_of(&call), [Some("r1/run-0/session")]);
    }

    const CALL: &str = r#"{"type":"message","timestamp":"2026-12-25T17:28:00.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"c1","name":"subagent","arguments":{}}],"stopReason":"toolUse"}}"#;

    fn spawns(st: &Statement) -> Vec<(String, Option<String>, Option<String>)> {
        st.facts
            .iter()
            .filter_map(|f| match &f.kind {
                FactKind::Agent {
                    spawned_by,
                    agent_type,
                    ..
                } => Some((f.agent.clone()?, spawned_by.clone(), agent_type.clone())),
                _ => None,
            })
            .collect()
    }

    /// `pi-subagents`' result names each agent it ran by its file, wherever
    /// the session was when it was written: the call spawned them, dated
    /// when it began, and one that exited non-zero failed.
    #[test]
    fn a_result_names_the_agents_its_call_ran() {
        let mut s = Stream::for_file(&file(&format!("{STEM}.jsonl"), FileRole::Root));
        s.push(HEADER);
        s.push(CALL);
        let result = format!(
            r#"{{"type":"message","timestamp":"2026-12-25T17:29:00.000Z","message":{{"role":"toolResult","toolCallId":"c1","isError":false,"content":[],"details":{{"results":[{{"agent":"scout","sessionFile":"/old/--w-p--/{STEM}/r1/run-0/session.jsonl","exitCode":0}},{{"agent":"worker","sessionFile":"/old/--w-p--/{STEM}/r2/run-0/session.jsonl","exitCode":1}},{{"agent":"x","sessionFile":"/elsewhere/2026-12-25T00-00-00-000Z_o.jsonl","exitCode":0}}]}}}}}}"#
        );
        let st = s.push(&result).unwrap();
        assert_eq!(kinds(&st), ["ToolEnd", "Spawn", "Agent", "Agent", "Ended"]);
        assert_eq!(
            spawns(&st),
            [
                (
                    "r1/run-0/session".into(),
                    Some("c1".into()),
                    Some("scout".into())
                ),
                (
                    "r2/run-0/session".into(),
                    Some("c1".into()),
                    Some("worker".into())
                ),
            ]
        );
        let began = parse_line(CALL).unwrap().timestamp;
        assert!(st.facts[1..4].iter().all(|f| f.ts == began));
        assert!(matches!(
            st.facts[4].kind,
            FactKind::Ended(AgentStatus::Failed)
        ));
        assert_eq!(st.facts[4].agent.as_deref(), Some("r2/run-0/session"));
    }

    /// tintinweb and gotgenes name an agent by their own id in the call's
    /// result, and by its file in a run record; either may be read first.
    #[test]
    fn a_record_and_a_result_join_in_either_order() {
        let result = r#"{"type":"message","timestamp":"2026-12-25T17:29:00.000Z","message":{"role":"toolResult","toolCallId":"c1","isError":false,"content":[],"details":{"agentId":"a1","status":"completed"}}}"#;
        let record = format!(
            r#"{{"type":"custom","timestamp":"2026-12-25T17:28:59.000Z","customType":"subagents:record","data":{{"id":"a1","type":"Explore","status":"completed","outputFile":"/old/--w-p--/{STEM}/tasks/2026-12-25T17-28-01-000Z_c.jsonl"}}}}"#
        );
        let agent = "tasks/2026-12-25T17-28-01-000Z_c";
        for first_record in [true, false] {
            let mut s = Stream::for_file(&file(&format!("{STEM}.jsonl"), FileRole::Root));
            s.push(HEADER);
            s.push(CALL);
            let (a, b) = if first_record {
                (record.as_str(), result)
            } else {
                (result, record.as_str())
            };
            let mut facts: Vec<Fact> = s
                .push(a)
                .into_iter()
                .chain(s.push(b))
                .flat_map(|st| st.facts)
                .collect();
            facts.retain(|f| f.agent.as_deref() == Some(agent));
            let joined: Vec<_> = facts
                .iter()
                .filter_map(|f| match &f.kind {
                    FactKind::Agent { spawned_by, .. } => spawned_by.as_deref(),
                    _ => None,
                })
                .collect();
            assert_eq!(joined, ["c1"], "record first: {first_record}");
            assert!(
                facts
                    .iter()
                    .any(|f| matches!(f.kind, FactKind::Ended(AgentStatus::Done)))
            );
        }
    }

    /// A background run of `pi-subagents`: launched by a call whose result
    /// gives only its id, ended by the notice that names its file.
    #[test]
    fn a_notice_ends_the_run_its_launch_named() {
        let mut s = Stream::for_file(&file(&format!("{STEM}.jsonl"), FileRole::Root));
        s.push(HEADER);
        s.push(CALL);
        let launch = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:28:01.000Z","message":{"role":"toolResult","toolCallId":"c1","isError":false,"content":[],"details":{"results":[],"asyncId":"r9"}}}"#).unwrap();
        assert_eq!(kinds(&launch), ["ToolEnd"]);
        let notice = format!(
            r#"{{"type":"custom_message","timestamp":"2026-12-25T17:30:00.000Z","customType":"subagent-notify","content":"done","details":{{"runs":[{{"agent":"scout","status":"completed","runId":"r9","sessionLabel":"Session file","sessionValue":"/old/--w-p--/{STEM}/r9/run-0/session.jsonl"}}]}}}}"#
        );
        let st = s.push(&notice).unwrap();
        assert_eq!(kinds(&st), ["Spawn", "Agent", "Ended", "Activity"]);
        assert_eq!(
            spawns(&st),
            [(
                "r9/run-0/session".into(),
                Some("c1".into()),
                Some("scout".into())
            )]
        );
        assert!(matches!(
            st.facts[2].kind,
            FactKind::Ended(AgentStatus::Done)
        ));
    }

    /// A failed turn ran nothing: its calls are not stated, so none is left
    /// pending forever. An aborted one also says the agent was cut short.
    #[test]
    fn a_failed_turn_runs_no_calls() {
        let mut s = Stream::new();
        s.push(HEADER);
        let st = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:27:19.002Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"c1","name":"bash","arguments":{"command":"ls"}}],"model":"m","usage":{"output":0},"stopReason":"aborted"}}"#).unwrap();
        assert_eq!(kinds(&st), ["Model", "Tally", "Interrupted"]);
        assert_eq!(st.facts[2].agent.as_deref(), Some("main"));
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

    const TITLE: &str =
        r#"{"type":"title","v":1,"title":"","updatedAt":"2026-12-25T17:27:14.897Z","pad":"   "}"#;

    fn ended(st: &Statement) -> Vec<(String, AgentStatus)> {
        st.facts
            .iter()
            .filter_map(|f| match &f.kind {
                FactKind::Ended(status) => Some((f.agent.clone()?, *status)),
                _ => None,
            })
            .collect()
    }

    /// omp's task call names the agents it runs by id in its result, and
    /// since they run in the background, says how each ended in a
    /// `job_result` record once they settle.
    #[test]
    fn omp_names_its_agents_by_id_and_ends_them_by_job() {
        let mut s = Stream::for_file(&file(&format!("{STEM}.jsonl"), FileRole::Root));
        assert!(s.push(TITLE).is_none());
        s.push(HEADER);
        s.push(CALL);
        let result = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:28:01.000Z","message":{"role":"toolResult","toolCallId":"c1","toolName":"task","isError":false,"content":[],"details":{"projectAgentsDir":null,"results":[],"totalDurationMs":2,"progress":[{"index":0,"id":"ReadNotes","agent":"scout","status":"pending","task":"read"},{"index":1,"id":"CatMissing","agent":"task","status":"pending","task":"cat"}]}}}"#).unwrap();
        assert_eq!(kinds(&result), ["ToolEnd", "Spawn", "Agent", "Agent"]);
        assert_eq!(
            spawns(&result),
            [
                ("ReadNotes".into(), Some("c1".into()), Some("scout".into())),
                ("CatMissing".into(), Some("c1".into()), Some("task".into())),
            ]
        );
        // Dated when the call began, not at its result.
        assert_eq!(result.facts[1].ts, s.started["c1"]);
        let job = s.push(r#"{"type":"custom","customType":"job_result","timestamp":"2026-12-25T17:29:00.000Z","data":{"toolCallId":"c1","toolName":"task","result":{"content":[],"details":{"projectAgentsDir":null,"results":[],"progress":[{"index":0,"id":"ReadNotes","agent":"scout","status":"completed"},{"index":1,"id":"CatMissing","agent":"task","status":"aborted"}]}}}}"#).unwrap();
        assert_eq!(
            ended(&job),
            [
                ("ReadNotes".into(), AgentStatus::Done),
                ("CatMissing".into(), AgentStatus::Stopped),
            ]
        );
        // Written when the session is disposed of: nothing anyone did.
        assert!(s.push(r#"{"type":"custom","customType":"session_exit","timestamp":"2026-12-25T17:40:00.000Z","data":{"reason":"dispose","kind":"normal"}}"#).is_none());
        // Unless the process ended with a call still running: cut off, with
        // the agent running it.
        let exit = s.push(r#"{"type":"custom","customType":"session_exit","timestamp":"2026-12-25T17:41:00.000Z","data":{"reason":"sigterm","kind":"signal","pendingToolCalls":[{"toolName":"bash","toolCallId":"c9"}]}}"#).unwrap();
        assert_eq!(kinds(&exit), ["ToolEnd", "Interrupted"]);
        assert!(
            matches!(&exit.facts[0].kind, FactKind::ToolEnd { call, outcome: Outcome::Err } if call == "c9")
        );
    }

    /// A foreground task call's result lists each agent that finished, with
    /// its exit; a result without omp's `projectAgentsDir` names nobody by id.
    #[test]
    fn omp_results_end_the_agents_they_list() {
        let mut s = Stream::for_file(&file(&format!("{STEM}.jsonl"), FileRole::Root));
        s.push(HEADER);
        s.push(CALL);
        let st = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:28:30.000Z","message":{"role":"toolResult","toolCallId":"c1","isError":false,"content":[],"details":{"projectAgentsDir":"/w/p/.omp/agents","results":[{"index":0,"id":"A","agent":"task","exitCode":0},{"index":1,"id":"B","agent":"task","exitCode":1},{"index":2,"id":"C","agent":"task","exitCode":0,"aborted":true}]}}}"#).unwrap();
        assert_eq!(
            ended(&st),
            [
                ("A".into(), AgentStatus::Done),
                ("B".into(), AgentStatus::Failed),
                ("C".into(), AgentStatus::Stopped),
            ]
        );
        let mut s = Stream::for_file(&file(&format!("{STEM}.jsonl"), FileRole::Root));
        s.push(HEADER);
        s.push(CALL);
        let st = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:28:30.000Z","message":{"role":"toolResult","toolCallId":"c1","isError":false,"content":[],"details":{"results":[{"id":"A","exitCode":0}]}}}"#).unwrap();
        assert_eq!(kinds(&st), ["ToolEnd"]);
    }

    /// An agent's own agents are in the folder named after its file, so an id
    /// in its records names one below it; and an omp agent's file says which
    /// call spawned it, and its kind, in its `session_init`.
    #[test]
    fn an_omp_agent_names_its_spawning_call_and_its_own_agents() {
        let f = file(
            &format!("{STEM}/Nester/Nester.Leaf.jsonl"),
            FileRole::Agent {
                parent: "Nester".into(),
            },
        );
        let mut s = Stream::for_file(&f);
        assert!(s.push(TITLE).is_none());
        let header = s.push(r#"{"type":"session","version":3,"id":"l","timestamp":"2026-12-25T17:28:02.000Z","cwd":"/w/p","parentSession":"/h/-w-p/2026-12-25T17-27-14-897Z_s/Nester.jsonl","forkTrigger":"task"}"#).unwrap();
        assert_eq!(agents_of(&header), [Some("Nester/Nester.Leaf")]);
        let init = s.push(r#"{"type":"session_init","id":"i","parentId":"h","timestamp":"2026-12-25T17:28:02.100Z","systemPrompt":["…"],"task":"write nested.txt","agent":"task","parentToolCallId":"c9"}"#).unwrap();
        assert_eq!(
            spawns(&init),
            [(
                "Nester/Nester.Leaf".into(),
                Some("c9".into()),
                Some("task".into())
            )]
        );
        assert!(matches!(
            &init.facts[0].kind,
            FactKind::Agent { parent: Some(p), .. } if p == "Nester"
        ));
        // Named as its spawner named it, not by omp's assignment template.
        assert!(init.facts.iter().any(|f| matches!(
            &f.kind,
            FactKind::Label { description: Some(d), .. } if d == "Leaf"
        )));
        let task = s.push(r#"{"type":"message","timestamp":"2026-12-25T17:28:02.200Z","message":{"role":"user","content":"Complete assignment thoroughly:\n\n# Target\nnested.txt"}}"#).unwrap();
        assert_eq!(kinds(&task), ["Activity"]);

        let mut s = Stream::for_file(&file(
            &format!("{STEM}/Nester.jsonl"),
            FileRole::Agent {
                parent: "main".into(),
            },
        ));
        s.push(HEADER);
        s.push(CALL);
        let job = s.push(r#"{"type":"custom","customType":"job_result","timestamp":"2026-12-25T17:29:00.000Z","data":{"toolCallId":"c1","result":{"details":{"projectAgentsDir":null,"results":[],"progress":[{"index":0,"id":"Nester.Leaf","agent":"task","status":"failed"}]}}}}"#).unwrap();
        assert_eq!(spawns(&job)[0].0, "Nester/Nester.Leaf");
        assert_eq!(
            ended(&job),
            [("Nester/Nester.Leaf".into(), AgentStatus::Failed)]
        );
    }

    /// omp's title names the root's session; omp's `model_change` names the
    /// model as `<provider>/<id>`.
    #[test]
    fn omp_titles_and_models() {
        let mut s = Stream::for_file(&file(&format!("{STEM}.jsonl"), FileRole::Root));
        s.push(HEADER);
        let st = s.push(r#"{"type":"title_change","id":"t","timestamp":"2026-12-25T17:27:20.000Z","title":"Fix the parser","source":"auto"}"#).unwrap();
        assert!(matches!(&st.facts[0].kind, FactKind::Title(t) if t == "Fix the parser"));
        let st = s.push(r#"{"type":"model_change","id":"m","timestamp":"2026-12-25T17:27:21.000Z","model":"anthropic/claude-opus-4-8"}"#).unwrap();
        assert!(matches!(&st.facts[0].kind, FactKind::Model(m) if m == "claude-opus-4-8"));
    }
}
