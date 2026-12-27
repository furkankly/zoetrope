# Discovery: how a feeder finds a session

The input side of the provider boundary. [ARCHITECTURE.md](ARCHITECTURE.md) §0 fixed the output side: a provider turns records into `Fact`s and nothing past `src/fact.rs` knows the format. This document fixes the other direction, how a feeder gets from what the user pointed at to a set of files with a stream each, and how a session list gets from the disk to sessions. It was written with two providers in hand, Claude Code and Codex, checked against the storage of the other agents we know of (§7), and has since taken a third and a fourth, pi and omp (pi's fork, which writes pi's format and is still its own provider). The code is `src/provider/mod.rs`.

The rule, one level above the fact rule:

> **A provider states what a file is. The core decides what a session is.**

A provider never assembles a session, never resolves an id, never diffs a rescan, never tails. It answers questions about single paths in its own layout, and one pure function in the core builds sessions out of the answers.

---

## 1. The two operations

Feeders see two operations, both in `src/provider/mod.rs`, both written once:

| Operation | Question | Callers |
|---|---|---|
| `open(target, only) -> Result<Session, OpenError>` | One session: its provider, id, and every file of it known right now | replay, follow, `inspect`, herdr (path or id) |
| `sweep(scope, only) -> Vec<Session>` | Every session under every provider's roots that the scope admits, newest first | `open` by id and by directory, the newer-session auto-switch, and later the rail and `zoe sessions` |

`open` is `sweep` narrowed to one session: both feed paths through the same provider question and the same core assembly. The only difference is which paths go in (§4). `only` forces one provider (`--provider`); `None` reads it off the content.

The browser build has no filesystem and uses neither. It receives every file of a session as `(path, text)` and hands them to `tailer::Bundle`, which classifies each with `Provider::session_file_from` (the same answers as `session_file`, from the path and the first line instead of the disk), keeps one stream per tailed file for later appends, and states each sidecar once. So the page never learns a format either.

---

## 2. Shared types

```rust
// src/provider/mod.rs

pub enum Provider { Claude, Codex, Pi, Omp }

/// What a provider states about one path. The input-side analogue of `Fact`.
pub struct SessionFile {
    pub provider: Provider,
    pub path: PathBuf,
    pub session: String,        // the session it belongs to
    pub role: FileRole,
    pub read: ReadMode,         // Tail (line by line as it grows) or Whole (once it parses)
    pub project_key: String,    // compare with Provider::project_key(cwd), never as a path
    pub modified: SystemTime,
}

pub enum FileRole {
    Root,                       // the session's own transcript: names the session, finding the rest starts here
    Continuation,               // more of the root's own transcript in a file of its own (a rewound Codex thread)
    Agent { parent: String },   // a spawned agent's transcript
    Sidecar,                    // session-level file that is nobody's transcript (meta, ledger)
}

/// What the core assembles. Never produced by a provider.
pub struct Session {
    pub provider: Provider,
    pub id: String,
    pub project_key: String,
    pub root: SessionFile,
    pub files: Vec<SessionFile>, // agents and sidecars, root excluded
    pub last_modified: SystemTime,
}

/// One per-file parser. `push` is the whole reading contract.
pub struct Stream(Parser);
enum Parser { Claude(claude::Stream), Codex(codex::Stream), Pi(Box<pi::Stream>) } // private; pi's and omp's files
impl Stream {
    pub fn push(&mut self, line: &str) -> Option<Statement>;
}

pub enum Target { Path(PathBuf), Id(String), Here(PathBuf) }
pub struct Scope { pub project: Option<PathBuf>, pub since: Option<SystemTime>, pub id_prefix: Option<String> }
```

Enums, not traits. Providers arrive by pull request, never from outside the crate, and an exhaustive `match` makes the compiler list every site a new provider must touch. There is no `dyn` anywhere on this path.

`session` is known from any file. Every format seen names the root from every file of a session: Claude by directory, Codex by `session_meta.session_id` on a child's first line. So `assemble` groups by `(provider, store, session)` and never walks a parent chain. The store is the provider's folder that holds a session's files (§3a): one id in two stores, a copied folder or one session seen through two accounts, is two sessions. `FileRole::Agent { parent }` keeps the spawner for information; the fact stream states it again with more detail. A `Continuation` joins its session like an agent's file and is read as the root's transcript: everywhere the core looks at a role it asks only whether a file is the root, so a continuation needs nothing of its own there.

---

## 3. The primitives

Each provider implements these in `src/provider/<name>/discovery.rs`, about its own layout only. The core calls them through `impl Provider`, one `match` per method.

| Primitive | Question it answers | Claude Code | Codex | pi and omp (one format, `pi::discovery`) |
|---|---|---|---|---|
| `provider_of(head: &str) -> Option<Provider>` (free function) | Which provider wrote this text? Reads the first record. | a top-level `type` and no `payload` | first record is `type: "session_meta"`, or any record with a `payload` | first record is the `type: "session"` header, with an `id` and a `cwd`; or omp's `type: "title"` line with that header on the next |
| `all_paths(scope) -> Vec<PathBuf>` | Every path that could be a session file, across the provider's roots (§3a). Prunes by the scope where the layout lets it. | `<config>/projects/*/<uuid>.jsonl` for each configuration directory, roots only; a project scope narrows to the project's directory (by the first 200 characters of a longer name), `since` filters by mtime, an id prefix by file stem | `<home>/sessions/YYYY/MM/DD/rollout-*.jsonl` and `<home>/archived_sessions/rollout-*.jsonl` for each home, roots and children, each also as `.jsonl.zst` (a rollout Codex compressed after a week untouched; the plain file wins when both are there, as for Codex); `since` drops whole day directories, an id prefix keeps the rollouts whose name ends in a matching thread id (the root's name carries the session id); a project scope cannot prune, the project is inside the file | for each session directory, the `.jsonl` files (and an omp archive's `.jsonl.gz`) directly in it (a `--session-dir` keeps sessions there) and in each folder directly under it (pi's folder per working directory); an id prefix keeps the names ending in `_<id>`, `since` filters by mtime; a project scope cannot prune, the project is inside the file |
| `session_file(path) -> Option<SessionFile>` | What is this file? Which session, which role, which project, how is it read. | by path: a `.jsonl` in a project directory is `Root`; `<uuid>/subagents/agent-*.jsonl` and `subagents/workflows/<wf>/agent-*.jsonl` are `Agent`; `*.meta.json` is `Sidecar` read `Whole`; `workflows/<wf>/journal.jsonl` is `Sidecar` read `Tail` | by content: the file's own `session_meta`. `thread_source: "user"` is `Root`; `"subagent"` is `Agent { parent: source.subagent.thread_spawn.parent_thread_id }` with `session = session_id`; a root whose name ends in a second id, `<thread>_<rollout>`, is a `Continuation`: a rewound thread's later file, whose first line is the thread's `session_meta` again, so the name is what tells it from the root | by the header and where the file sits: a file whose first line is the header is `Root`, of the session the header names, unless it is inside a session's folder, named after its file's stem (`<ts>_<id>/`) or its id, where extensions and omp's `task` tool keep the files of agents they spawn, out of pi's sight, since pi lists one level only. Such a file is an `Agent` of that session, its parent the agent its header's `parentSession` names (a path or an id), else the main agent. omp writes a title line before the header |
| `related_paths(file) -> Vec<PathBuf>` | Where can the rest of this file's session be, root included when `file` is not it? | the root beside the `<uuid>` directory and everything under `<uuid>/subagents/` | from a root: rollouts between its day and the day of its thread's last write, in the root or a continuation of it (found by name), since a child is spawned while the thread runs and the thread writes after every spawn, and a rewound thread never writes its root again; from a child: every rollout in the tree, the root may be in an earlier day; from an archived rollout: the rest of the archive, since Codex archives a thread with its spawned threads | the root file, and every session file at any depth in the folders named after it (its stem, its id) |
| `project_key(cwd) -> String` | How does this provider name a project? | the directory name under `projects/`: `sanitize_cwd(cwd)`, or `CLAUDE_CODE_PROJECT_DIR_NAME` where Claude Code uses it; its first 200 characters, the part a longer name keeps | the path itself, as `session_meta.cwd` records it | the path itself, as the header's `cwd` records it |
| `stream_for(file) -> Stream` | A parser for a tailed file, with whatever cross-line state the format needs | `claude::Stream` over `Source::Main`, `Sub(agent)`, or `Ledger(wf)`, derived from the path; state: the inherited timestamp, and whether the root has been stated | `codex::Stream`; state: the thread id, the root id, the ordinal below which the file is replayed parent history | `pi::Stream`, for the root as the main agent, for another file as the agent its path inside the session's folder names; state: the working directory, a forked agent's header time (entries before it were copied in), and the agents its spawner's records named by an extension's own id, to join a run record to its call. omp's task records name an agent by its id, the stem of its file in the folder named after the spawner's |
| `sidecar(file, text) -> Option<Statement>` | What does a whole-read sidecar state, once its text parses? | `agent-<id>.meta.json`: the agent's birth, `Stream::meta` | none | none |
| `session_file_from(path, head) -> Option<SessionFile>` | `session_file` without a filesystem: the path a file came with and its first bytes | by path, as `session_file` | by the first line, as `session_file` | by the first line (the first two after omp's title line), as `session_file` |

Three things these answers show:

- **`project_key` is opaque.** Claude stores a lossy sanitized path, Codex the path, other agents a hash. The core never compares a key to a directory; it compares a key to `project_key(cwd)`.
- **`related_paths` may over-include.** A Codex date directory holds every session of that day; `session_file` on each path sorts them out. Over-include on layout, let content decide.
- **`ReadMode` exists because Claude's `meta.json` is one JSON document with no trailing newline.** A line tailer never sees a complete line of it. Whole-read files are read in full each tick until they parse (a mid-write read fails and is retried), then stated once.

### 3a. Where the roots are

A provider's roots come from the machine, read through one seam (`provider/env.rs`) so each rule is a pure function a test can drive. `Provider::homes()` lists them, primary first; the CLI prints them when nothing is found.

- **Claude Code**: the configuration directory Claude Code would use here, decided as it decides: `CLAUDE_CONFIG_DIR` from the file-based managed settings (`managed-settings.json`, then `managed-settings.d/*.json` in name order), else from the user settings (`settings.json` in the directory it starts with), else from the environment, else `~/.claude`. A settings value counts when it is an absolute path; an empty one cancels an exported one; an empty variable is unset. Then each directory in `ZOE_CLAUDE_DIRS`.
- **Codex**: a non-empty `CODEX_HOME`, else `.codex` in the home directory (not `$HOME`, which Windows does not set), as Codex finds it. Then each directory in `ZOE_CODEX_HOMES`.
- **pi**: the session directory pi would write to here, found as pi finds it: a non-empty `PI_CODING_AGENT_SESSION_DIR`, else the `sessionDir` its settings name, else `sessions` in the agent directory, which is a non-empty `PI_CODING_AGENT_DIR` or `.pi/agent` in the home directory (a leading `~` expanded, as pi does). The settings are the agent directory's `settings.json`, and for a project, the project's own `.pi/settings.json` before it, relative to the project. Then each session directory in `ZOE_PI_SESSION_DIRS`.
- **omp**, pi's fork, which writes pi's format and is read by pi's code as a provider of its own: a non-empty `PI_CODING_AGENT_SESSION_DIR`, which it reads as pi does; then `sessions` in each agent directory, a non-empty `PI_CODING_AGENT_DIR` (pi's variable too), `~/.omp/agent` (`PI_CONFIG_DIR` renames `.omp`) and each `~/.omp/profiles/<name>/agent`, and with `XDG_DATA_HOME` set `$XDG_DATA_HOME/omp` and each profile there, each followed by its `archive/sessions`, where `omp gc` moves cold sessions. Then each session directory in `ZOE_OMP_SESSION_DIRS`. A directory pi and omp share holds files of both, and each file is the agent's its first line names: omp writes a title line before the header from 17.0.0 on, so an older omp session reads as pi's: it opens by its path, and neither provider's sweep or id lookup finds it, since pi does not look in omp's directories and omp keeps only what its title line makes its own.

The four `ZOE_` lists are for sessions started under other folders, several accounts say, since every agent uses one folder per launch and never search others. They are separated as `PATH` is (`:`, `;` on Windows), and a folder listed twice counts once. zoe sets none of these; it reads what the agents read.

Each root holds one or more **stores**: Claude's `projects/`, a Codex home's `sessions/` and `archived_sessions/`, pi's or omp's folder for a working directory (or a `--session-dir` itself: the folder a session's root file sits in). `Provider::store(path)` names the one a file is in, by path alone.

---

## 4. The core

Four functions, provider-agnostic, in `src/provider/mod.rs`:

```rust
/// Group files into sessions by (provider, store, session). A group without a root
/// file is not a session and is dropped: an orphan is not something we can show.
pub fn assemble(files: Vec<SessionFile>) -> Vec<Session>

pub fn sweep(scope: &Scope, only: Option<Provider>) -> Vec<Session> {
    // every provider (or `only`): all_paths(scope) → session_file → assemble → scope.admits
}

pub fn open(target: &Target, only: Option<Provider>) -> Result<Session, OpenError> {
    let file = match target {
        Target::Path(path) => {
            // Content first; failing that (an empty, just-created file), the
            // first provider whose layout claims the path.
            let p = only.or_else(|| provider_of(head(path))).or_else(|| layout_claims(path))?;
            p.session_file(path)?          // any file of a session opens the session
        }
        Target::Id(prefix) => return sweep(Scope::id(prefix)).exactly_one(),  // providers prune by name where they can
        Target::Here(cwd)  => return sweep(project(cwd)).first(),
    };
    // related_paths(file) → session_file → keep file.session → assemble → the one session
}

impl Session {
    /// Files that belong to this session and were not known before: the live
    /// tailer's per-tick scan. related_paths(root) → session_file → diff.
    pub fn rescan(&mut self) -> Vec<SessionFile>
}
```

`Scope::project(cwd)` admits a session when `session.project_key == session.provider.project_key(cwd)`. Project mode and workspace mode (P2 and P3 in the multi-session plan) are one sweep with this filter. `since` bounds the auto-switch scan (§5).

What used to be five feeder sites naming `claude::` are these calls. The live tailer's subagent scan is `rescan`. Its newer-session auto-switch is `sweep(project(cwd).since(now - 24h))`: a session newer than the followed one is by definition recent, and the bound keeps a provider that classifies by content from reading every file it ever wrote, every two seconds.

---

## 5. The feeders after this

- **Every feeder reads through `provider::text`**, which decodes a file whose first bytes are zstd's (Codex) or gzip's (an omp archive) and passes any other through, so a provider only ever sees text. Compression is how bytes are stored, not a format: it is told by content, beneath the providers, like the provider itself.
- **Replay and follow** (`tailer/replay.rs`, `tailer/live.rs`): `open`, then one `Stream` per tailed file and one `sidecar` statement per whole-read file. Every tick: read appended bytes through each stream, `rescan` for files that appeared, state sidecars that now parse. `Flow::Switch { target, follow }` carries the working directory being followed, so a re-attach after truncation keeps following and a named file or id stays pinned. A compressed file is finished (Codex makes it plain again before appending): it is read whole once, its offset in decoded bytes, and never again. Its plain form appearing beside it is a reset, and the re-attach opens the plain file.
- **`inspect`** (`main.rs`): `open`, then `tailer::read_session`: the replay's read, folded once. Session-level facts go to the info header whichever record carried them (a Codex root names itself and its app on one line; `Statement::take_session_meta` splits it).
- **The browser** (`web/wasm`): no filesystem. The page reads files (a drop, an upload, or a directory it may keep re-reading) and passes `[{path, text}]` to `zoetrope_load`; `tailer::Bundle` does the rest through `session_file_from`, `stream_for` and `sidecar`, and `zoetrope_append` continues the same streams. The page's own job is finding files: Claude by the `<uuid>.jsonl` and `<uuid>/subagents/` layout, Codex by reading each rollout's first line, which is `session_file`'s logic written a second time in JavaScript because the page cannot call it before the files are read, and pi and omp by their `<time>_<id>.jsonl` roots under a sessions folder (an omp archive's `.jsonl.gz` too), each read through `zoetrope_session_file` to tell the two apart. A file whose first bytes are zstd's or gzip's goes through `zoetrope_inflate`, the native decoder compiled to wasm, before anything reads it.
- **The herdr plugin** (`herdr-plugin/`): asks Herdr which session the focused
  pane is running, hands `zoe` what Herdr knows, and `open` does the rest.
  Claude Code and Codex panes give an id, the case `Target::Id` was written
  for: the id is known, the file is not. pi and omp panes usually give the
  session's file, a `Target::Path`. See [HERDR-PLUGIN.md](HERDR-PLUGIN.md).

---

## 6. The CLI

| Invocation | Resolves to |
|---|---|
| `zoe <file>` | `open(Path)`. Provider by content. Works for any provider's root or agent file. |
| `zoe <id-prefix>` | `open(Id)`. Across every provider's roots; an ambiguous prefix is an error listing each match's id and root file, so one id in two stores reads as two paths. |
| `zoe` | `open(Here)`: newest session in this project, any provider, then followed. |
| `zoe <dir>` | `open(Here(dir))`: the same for another project. |
| `zoe --provider codex ...` | Overrides what `provider_of` reads off a path (between pi and omp the file's first line still decides, since they are one format), or restricts an id or directory lookup to one provider. Never the default route. |
| `zoe inspect <file\|id\|dir>` | `open` of that target rendered as text, the root file named first. |

An id with no session, or `zoe inspect` on a directory with none, is an error that lists the roots searched and the variables that add more. `zoe <dir>` and plain `zoe` follow the project instead and wait for a session to appear.

Later, with the rail: `zoe sessions` as `sweep` rendered as a table.

---

## 7. Scope, and the test for changing it

The agents whose storage we know fall into three classes:

1. **Append-only JSONL per session.** Claude Code, Codex, pi and omp, Copilot CLI, older Goose. This document covers them fully.
2. **One JSON document rewritten per turn.** Gemini CLI, Cline and its forks, Amp. Discovery covers them (`related_paths` is empty or a sibling document, `Sidecar` read `Whole` holds the second document where there is one); reading does not, since there is no line to push. Support would add `Stream::push_document`, diffing against the last document, beside `push`. An addition, not a change.
3. **A database.** OpenCode, Cursor, current Goose. No file per session, nothing to tail. Out of scope. That is a different kind of feeder reading rows, not a wider `SessionFile`.

Aider keeps many sessions in one markdown file per project and fits none of the above. Not designed for.

The abstraction here is over **feeders**, not over agents. The parts shared are the tailer loop, `assemble`, id lookup, rescan diffing and the rail; the parts that differ per agent, the primitives, are not shared and were never going to be. So the test for any future "agent X needs a primitive changed" is: does a feeder actually behave differently for X? If not, the primitive was wrong and should change. If it does, X is a new class and gets a sibling, not a wider interface.
