//! Where Claude Code keeps a session on disk, and how one session's files are
//! found: `<config>/projects/<sanitized-cwd>/<uuid>.jsonl` (the config defaults
//! to `~/.claude`), plus the
//! `<uuid>/subagents/` tree of per-agent transcripts, `meta.json` sidecars and
//! per-workflow `journal.jsonl` ledgers. Pure path logic plus directory scans;
//! nothing here reads a line.

// ---------------------------------------------------------------------------
// Directory discovery / sanitization
// ---------------------------------------------------------------------------

/// Sanitize an absolute cwd into the project-directory name Claude Code uses:
/// every character that is not `[a-zA-Z0-9]` becomes a single `-`, one-to-one
/// (a leading slash becomes a leading dash; `/Users/me/.config` →
/// `-Users-me--config`). This is Claude Code's documented rule — "non-
/// alphanumeric characters replaced by `-`" — so `.`, `_`, and spaces all map
/// to dashes, not just path separators.
///
/// Operates on the string form of the path so it is platform-agnostic and never
/// touches the filesystem. The canonical input is an absolute Unix path.
pub fn sanitize_cwd(cwd: &std::path::Path) -> String {
    cwd.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// The Claude configuration directory, decided as Claude Code decides it:
/// managed settings over user settings over the environment, and `~/.claude`
/// when none says. A settings file sets it in its `env` block; there it must be
/// an absolute path, and an empty value cancels an exported one.
fn config_dir(env: &impl Env, managed: Option<&Path>) -> Option<PathBuf> {
    let default = || Some(env.home()?.join(".claude"));
    let launched = env
        .nonempty("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(default)?;
    let set = managed
        .and_then(managed_setting)
        .or_else(|| setting_in(&launched.join("settings.json")));
    match set {
        Some(Setting::Path(dir)) => Some(dir),
        Some(Setting::Cancelled) => default(),
        None => Some(launched),
    }
}

/// What a settings file says about `CLAUDE_CONFIG_DIR`.
#[derive(Debug, PartialEq)]
enum Setting {
    Path(PathBuf),
    /// Set to the empty string: unset.
    Cancelled,
}

/// `env.CLAUDE_CONFIG_DIR` in one settings file, if it sets it to something
/// Claude Code would use.
fn setting_in(file: &Path) -> Option<Setting> {
    let text = std::fs::read_to_string(file).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let value = json.get("env")?.get("CLAUDE_CONFIG_DIR")?.as_str()?;
    if value.is_empty() {
        return Some(Setting::Cancelled);
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(Setting::Path(path))
}

/// The managed settings' say, from their files in `dir`: `managed-settings.json`
/// first, then every `*.json` in `managed-settings.d/` in name order, a later
/// file overriding an earlier one.
fn managed_setting(dir: &Path) -> Option<Setting> {
    let mut drop_ins: Vec<PathBuf> = std::fs::read_dir(dir.join("managed-settings.d"))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension().is_some_and(|e| e == "json")
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| !n.starts_with('.'))
                })
                .collect()
        })
        .unwrap_or_default();
    drop_ins.sort();
    std::iter::once(dir.join("managed-settings.json"))
        .chain(drop_ins)
        .rev()
        .find_map(|file| setting_in(&file))
}

/// Where Claude Code looks for managed settings files on this platform.
fn managed_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        Some(PathBuf::from("/Library/Application Support/ClaudeCode"))
    } else if cfg!(windows) {
        Some(PathBuf::from(r"C:\Program Files\ClaudeCode"))
    } else if cfg!(unix) {
        Some(PathBuf::from("/etc/claude-code"))
    } else {
        None
    }
}

/// The Claude configuration directories to look in: the one Claude Code
/// would use here, then those listed in `ZOE_CLAUDE_DIRS`, for sessions
/// started with another `CLAUDE_CONFIG_DIR`.
pub fn config_dirs(env: &impl Env, managed: Option<&Path>) -> Vec<PathBuf> {
    distinct(
        config_dir(env, managed)
            .into_iter()
            .chain(env.folders("ZOE_CLAUDE_DIRS")),
    )
}

/// The configuration directories zoe looks in on this machine.
pub fn homes() -> Vec<PathBuf> {
    config_dirs(&System, managed_dir().as_deref())
}

/// The `projects/` directories of the given configuration directories.
fn projects_dirs(config_dirs: &[PathBuf]) -> Vec<PathBuf> {
    config_dirs.iter().map(|dir| dir.join("projects")).collect()
}

/// Whether a filename stem is a canonical lowercase UUID (8-4-4-4-12 hex).
///
/// Transcript files are exactly `<uuid>.jsonl`; this filter rejects sidecars
/// like `skill-injections.jsonl` and metadata like `sessions-index.json`.
fn is_uuid(stem: &str) -> bool {
    const GROUPS: [usize; 5] = [8, 4, 4, 4, 12];
    let mut parts = stem.split('-');
    for &len in &GROUPS {
        match parts.next() {
            Some(p) if p.len() == len && p.bytes().all(|b| b.is_ascii_hexdigit()) => {}
            _ => return false,
        }
    }
    parts.next().is_none()
}

/// Whether a path is a `<uuid>.jsonl` transcript file (UUID stem + `.jsonl`).
pub fn is_session_file(path: &std::path::Path) -> bool {
    if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
        return false;
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(is_uuid)
}

// ---------------------------------------------------------------------------
// Subagent directory scanning
// ---------------------------------------------------------------------------

/// A discovered subagent file pair inside a `subagents/` directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubagentFile {
    /// The 17-hex `agentId` parsed from the `agent-<id>.jsonl` filename.
    pub agent_id: String,
    /// Absolute path to the `agent-<id>.jsonl` transcript.
    pub transcript: std::path::PathBuf,
    /// Absolute path to the `agent-<id>.meta.json` sidecar (may not exist yet).
    pub meta: std::path::PathBuf,
    /// `Some(wf_id)` when this lives under `subagents/workflows/<wf-id>/`.
    pub workflow: Option<String>,
}

/// The `subagents/` directory for a session transcript path.
///
/// `<dir>/<uuid>.jsonl` → `<dir>/<uuid>/subagents`.
pub fn subagents_dir(session_file: &std::path::Path) -> Option<std::path::PathBuf> {
    let parent = session_file.parent()?;
    let stem = session_file.file_stem()?.to_str()?;
    Some(parent.join(stem).join("subagents"))
}

/// Extract the `agentId` from an `agent-<id>.jsonl` filename, if it matches.
fn agent_id_from_filename(path: &std::path::Path) -> Option<String> {
    if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    stem.strip_prefix("agent-")
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

/// Scan a single `subagents/` (or `subagents/workflows/<wf-id>/`) directory for
/// `agent-*.jsonl` files, pairing each with its `.meta.json` sidecar.
///
/// `workflow` tags the discovered files; missing directories yield an empty
/// vec (subagent dirs are created lazily — that is expected, never an error).
pub fn scan_subagent_files(dir: &std::path::Path, workflow: Option<&str>) -> Vec<SubagentFile> {
    let mut out = Vec::new();
    let Ok(read) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let Some(agent_id) = agent_id_from_filename(&path) else {
            continue;
        };
        let meta = dir.join(format!("agent-{agent_id}.meta.json"));
        out.push(SubagentFile {
            agent_id,
            transcript: path,
            meta,
            workflow: workflow.map(str::to_owned),
        });
    }
    out.sort_by(|a, b| a.agent_id.cmp(&b.agent_id));
    out
}

/// List workflow ids found under `subagents/workflows/` (each is a directory
/// containing a `journal.jsonl` plus its own `agent-*.jsonl` files).
pub fn scan_workflow_ids(subagents_dir: &std::path::Path) -> Vec<String> {
    let workflows = subagents_dir.join("workflows");
    let mut out = Vec::new();
    let Ok(read) = std::fs::read_dir(&workflows) else {
        return out;
    };
    for entry in read.flatten() {
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false)
            && let Some(name) = entry.file_name().to_str()
        {
            out.push(name.to_owned());
        }
    }
    out.sort();
    out
}

/// The `journal.jsonl` ledger path for a workflow inside a `subagents/` dir.
pub fn workflow_journal(subagents_dir: &std::path::Path, wf_id: &str) -> std::path::PathBuf {
    subagents_dir
        .join("workflows")
        .join(wf_id)
        .join("journal.jsonl")
}

/// The `subagents/workflows/<wf-id>` directory that holds a workflow's agents.
pub fn workflow_dir(subagents_dir: &std::path::Path, wf_id: &str) -> std::path::PathBuf {
    subagents_dir.join("workflows").join(wf_id)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// The provider primitives (see `provider/mod.rs` and docs/DISCOVERY.md)
// ---------------------------------------------------------------------------

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::provider::env::{Env, System, distinct};
use crate::provider::{FileRole, Provider, ReadMode, Scope, SessionFile};

/// Every `<uuid>.jsonl` under each `projects/*/`, or under the one project
/// directory when the scope names a working directory. Only roots: a
/// session's other files are found from its root.
pub fn all_paths(scope: &Scope) -> Vec<PathBuf> {
    let projects = projects_dirs(&homes());
    let project = scope
        .project
        .as_deref()
        .map(|cwd| project_name(&System, cwd));
    paths_under(&projects, scope, project.as_deref())
}

/// [`all_paths`] over the given `projects/` directories, `project` naming the
/// scope's project directory.
fn paths_under(projects: &[PathBuf], scope: &Scope, project: Option<&str>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for root in projects {
        match project {
            Some(name) => dirs.extend(project_dirs_in(root, name)),
            None => {
                if let Ok(rd) = std::fs::read_dir(root) {
                    dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
                }
            }
        }
    }
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if !is_session_file(&path) {
                continue;
            }
            if let Some(since) = scope.since
                && crate::provider::modified(&path) < since
            {
                continue;
            }
            // The session id is the file stem: prune without reading.
            if let Some(prefix) = &scope.id_prefix
                && !path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.starts_with(prefix.as_str()))
            {
                continue;
            }
            out.push(path);
        }
    }
    out.sort();
    out
}

/// What a path is, by where it sits in the project layout:
///
/// - `<key>/<uuid>.jsonl` is the root;
/// - `<key>/<uuid>/subagents/agent-<id>.jsonl` and
///   `<key>/<uuid>/subagents/workflows/<wf>/agent-<id>.jsonl` are agents;
/// - their `.meta.json` sidecars and a workflow's `journal.jsonl` are sidecars,
///   the meta read whole (one JSON document, no trailing newline), the
///   journal tailed.
pub fn session_file(path: &Path) -> Option<SessionFile> {
    classify_path(path, crate::provider::modified(path))
}

/// [`session_file`] without the filesystem: pure path logic, so the browser
/// can classify a dropped file by the path it came with. Scans keep to
/// `<uuid>.jsonl` (see `all_paths`); a path handed over explicitly may be a
/// fixture with any name, and the content already said it is Claude's.
pub fn classify_path(path: &Path, modified: SystemTime) -> Option<SessionFile> {
    let file = |session: &str, role, read, key: &str| SessionFile {
        provider: Provider::Claude,
        path: path.to_path_buf(),
        session: session.to_string(),
        role,
        read,
        project_key: key.to_string(),
        modified,
    };
    let dir_name = |p: &Path| p.file_name().and_then(|n| n.to_str()).map(str::to_owned);
    // A transcript directly in a project directory is a root.
    let under_subagents = path
        .ancestors()
        .skip(1)
        .any(|d| d.file_name().is_some_and(|n| n == "subagents"));
    if path.extension().is_some_and(|e| e == "jsonl") && !under_subagents {
        let session = path.file_stem()?.to_str()?;
        let key = path.parent().and_then(dir_name).unwrap_or_default();
        let key = project_name_prefix(&key);
        return Some(file(session, FileRole::Root, ReadMode::Tail, key));
    }
    // Walk up to a `subagents` directory whose parent is the session's
    // `<uuid>` directory, inside the project directory.
    let mut cursor = path.parent();
    let mut subagents: Option<&Path> = None;
    while let Some(dir) = cursor {
        if dir.file_name().is_some_and(|n| n == "subagents") {
            subagents = Some(dir);
            break;
        }
        cursor = dir.parent();
    }
    let subagents = subagents?;
    let session_dir = subagents.parent()?;
    let session = session_dir.file_name()?.to_str()?;
    let key = session_dir.parent().and_then(dir_name).unwrap_or_default();
    let key = project_name_prefix(&key);
    let name = path.file_name()?.to_str()?;
    if name == "journal.jsonl" {
        return Some(file(session, FileRole::Sidecar, ReadMode::Tail, key));
    }
    if let Some(agent) = name.strip_prefix("agent-") {
        if agent.ends_with(".meta.json") {
            return Some(file(session, FileRole::Sidecar, ReadMode::Whole, key));
        }
        if agent.ends_with(".jsonl") {
            return Some(file(
                session,
                FileRole::Agent {
                    parent: session.to_string(),
                },
                ReadMode::Tail,
                key,
            ));
        }
    }
    None
}

/// The root transcript beside a `<uuid>` session directory, if there is one.
/// Lets a fixture whose session id is not a uuid (`demo`) classify its files.
fn session_file_of_dir(session_dir: &Path) -> Option<PathBuf> {
    let stem = session_dir.file_name()?.to_str()?;
    let root = session_dir.parent()?.join(format!("{stem}.jsonl"));
    root.is_file().then_some(root)
}

/// Where the rest of a file's session is: the root beside the `<uuid>`
/// directory, and everything under its `subagents/`: agent transcripts and
/// metas, workflow journals and their agents.
pub fn related_paths(file: &SessionFile) -> Vec<PathBuf> {
    let root = match file.role {
        FileRole::Root => file.path.clone(),
        _ => match root_of(&file.path) {
            Some(r) => r,
            None => return Vec::new(),
        },
    };
    let Some(subs) = subagents_dir(&root) else {
        return Vec::new();
    };
    let mut out = vec![root];
    for f in scan_subagent_files(&subs, None) {
        out.push(f.transcript);
        out.push(f.meta);
    }
    for wf in scan_workflow_ids(&subs) {
        out.push(workflow_journal(&subs, &wf));
        for f in scan_subagent_files(&workflow_dir(&subs, &wf), Some(&wf)) {
            out.push(f.transcript);
            out.push(f.meta);
        }
    }
    out.retain(|p| p.is_file());
    out
}

/// Claude names a project by its directory under `projects/` ([`project_name`]),
/// compared on the first [`PROJECT_NAME_MAX`] characters, the part a long name
/// keeps.
pub fn project_key(cwd: &Path) -> String {
    project_name_prefix(&project_name(&System, cwd)).to_string()
}

/// The directory name Claude Code stores the project at `cwd` under: its
/// sanitized path, or `CLAUDE_CODE_PROJECT_DIR_NAME` when Claude Code would
/// use it. That is read only from the environment, only beside a
/// `CLAUDE_CONFIG_DIR`, and only when it is 1 to 64 letters, digits, `-` or
/// `_`.
fn project_name(env: &impl Env, cwd: &Path) -> String {
    env.nonempty("CLAUDE_CONFIG_DIR")
        .and(env.var("CLAUDE_CODE_PROJECT_DIR_NAME"))
        .and_then(|name| name.into_string().ok())
        .filter(|name| is_project_dir_name(name))
        .unwrap_or_else(|| sanitize_cwd(cwd))
}

fn is_project_dir_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Claude Code cuts a project directory name longer than this and appends a
/// hash of the full path, which is Claude's to compute. A long name is matched
/// on the part it keeps.
const PROJECT_NAME_MAX: usize = 200;

fn project_name_prefix(name: &str) -> &str {
    name.get(..PROJECT_NAME_MAX).unwrap_or(name)
}

/// The directories under one `projects/` that hold the project `name`: the
/// one by that name, or for a long name, those that keep its first
/// [`PROJECT_NAME_MAX`] characters.
fn project_dirs_in(projects: &Path, name: &str) -> Vec<PathBuf> {
    if name.len() <= PROJECT_NAME_MAX {
        return vec![projects.join(name)];
    }
    let prefix = project_name_prefix(name);
    std::fs::read_dir(projects)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    e.file_name()
                        .to_str()
                        .is_some_and(|n| n.starts_with(prefix))
                })
                .map(|e| e.path())
                .collect()
        })
        .unwrap_or_default()
}

/// The stream for one of the session's tailed files: which [`Source`](super::Source) it is
/// comes off the path.
pub fn stream_for(file: &SessionFile) -> super::Stream {
    use super::{Source, Stream};
    let source = match &file.role {
        FileRole::Root | FileRole::Continuation => Source::Main,
        FileRole::Agent { .. } => {
            Source::Sub(agent_id_from_filename(&file.path).unwrap_or_else(|| file.session.clone()))
        }
        FileRole::Sidecar => Source::Ledger(workflow_of(&file.path).unwrap_or_default()),
    };
    Stream::new(source)
}

/// What a `meta.json` states, once it parses.
pub fn sidecar(file: &SessionFile, text: &str) -> Option<crate::fact::Statement> {
    let name = file.path.file_name()?.to_str()?;
    let agent = name
        .strip_prefix("agent-")?
        .strip_suffix(".meta.json")?
        .to_string();
    let meta = super::wire::parse_meta(text)?;
    Some(super::Stream::meta(
        &agent,
        workflow_of(&file.path).as_deref(),
        &meta,
    ))
}

/// The workflow id a path sits under (`subagents/workflows/<wf>/...`), if any.
fn workflow_of(path: &Path) -> Option<String> {
    let mut cursor = path.parent();
    while let Some(dir) = cursor {
        let parent = dir.parent()?;
        if parent.file_name().is_some_and(|n| n == "workflows")
            && parent
                .parent()
                .is_some_and(|s| s.file_name().is_some_and(|n| n == "subagents"))
        {
            return dir.file_name()?.to_str().map(str::to_owned);
        }
        cursor = Some(parent);
    }
    None
}

/// The `projects/` a file of a session is in: above the project directory
/// that holds `<uuid>.jsonl` and `<uuid>/subagents/`.
pub fn store_of(path: &Path) -> PathBuf {
    let session_dir = path
        .ancestors()
        .find(|d| d.file_name().is_some_and(|n| n == "subagents"))
        .and_then(Path::parent);
    let key_dir = match session_dir {
        Some(dir) => dir.parent(),
        None => path.parent(),
    };
    key_dir
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

/// The root transcript of the session a non-root file belongs to:
/// `<key>/<uuid>.jsonl` for anything under `<key>/<uuid>/subagents/`.
fn root_of(path: &Path) -> Option<PathBuf> {
    let mut cursor = path.parent();
    while let Some(dir) = cursor {
        if dir.file_name().is_some_and(|n| n == "subagents") {
            return session_file_of_dir(dir.parent()?);
        }
        cursor = dir.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    // --- Where the sessions are -------------------------------------------

    use crate::provider::env::{Fake, scratch};

    const DEFAULT_ID: &str = "0e599cbe-23c4-460b-b097-cbd1d6bc0e3d";
    const CUSTOM_ID: &str = "55badaf6-c5d2-4b85-af5b-f41f42b3a8a7";

    /// A session `id` of the project at `cwd`, under the config dir `config`.
    fn plant(config: &Path, cwd: &Path, id: &str) -> PathBuf {
        let dir = config.join("projects").join(sanitize_cwd(cwd));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{id}.jsonl"));
        std::fs::write(&path, "{\"type\":\"user\"}\n").unwrap();
        path
    }

    #[test]
    fn config_dir_is_claude_config_dir_else_home() {
        let home = Path::new("/home/me");
        assert_eq!(
            config_dir(&Fake::home(home), None),
            Some(home.join(".claude"))
        );
        let custom = "/srv/profile with spaces \u{3a9}";
        assert_eq!(
            config_dir(&Fake::home(home).var("CLAUDE_CONFIG_DIR", custom), None),
            Some(PathBuf::from(custom))
        );
        // Empty is unset, as Claude Code reads it.
        assert_eq!(
            config_dir(&Fake::home(home).var("CLAUDE_CONFIG_DIR", ""), None),
            Some(home.join(".claude"))
        );
        assert_eq!(config_dir(&Fake::default(), None), None);
        assert_eq!(
            config_dir(&Fake::default().var("CLAUDE_CONFIG_DIR", "/w"), None),
            Some(PathBuf::from("/w"))
        );
    }

    #[test]
    fn settings_files_set_the_config_dir_over_the_environment() {
        let tmp = scratch("claude-settings");
        let set = |file: &Path, value: &str| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let json = serde_json::json!({ "env": { "CLAUDE_CONFIG_DIR": value } });
            std::fs::write(file, json.to_string()).unwrap();
        };
        let path = |p: &Path| p.to_str().unwrap().to_string();
        let (default, work, launched) =
            (tmp.join(".claude"), tmp.join("work"), tmp.join("launched"));
        let managed = tmp.join("managed");
        let home = Fake::home(&tmp);
        let exported = || Fake::home(&tmp).var("CLAUDE_CONFIG_DIR", &launched);

        // User settings move it, read from the directory Claude Code starts in.
        set(&default.join("settings.json"), &path(&work));
        assert_eq!(config_dir(&home, Some(&managed)), Some(work.clone()));
        assert_eq!(
            config_dir(&exported(), Some(&managed)),
            Some(launched.clone())
        );
        set(&launched.join("settings.json"), &path(&work));
        assert_eq!(config_dir(&exported(), Some(&managed)), Some(work.clone()));
        // An empty value cancels the exported one; a path that is not
        // absolute is not used.
        set(&launched.join("settings.json"), "");
        assert_eq!(
            config_dir(&exported(), Some(&managed)),
            Some(default.clone())
        );
        set(&default.join("settings.json"), "~/.claude-work");
        assert_eq!(config_dir(&home, Some(&managed)), Some(default.clone()));

        // Managed settings win, a later drop-in over an earlier file.
        let corp = tmp.join("corp");
        set(&managed.join("managed-settings.json"), &path(&work));
        set(
            &managed.join("managed-settings.d/10-dirs.json"),
            &path(&corp),
        );
        set(&managed.join("managed-settings.d/.20-hidden.json"), "");
        std::fs::write(managed.join("managed-settings.d/30-notes.txt"), "").unwrap();
        assert_eq!(config_dir(&exported(), Some(&managed)), Some(corp));
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn zoe_claude_dirs_adds_config_dirs_after_claudes_own() {
        let tmp = scratch("claude-dirs");
        let (work, play) = (tmp.join("work"), tmp.join("play"));
        std::fs::create_dir_all(&work).unwrap();
        let listed = std::env::join_paths([&work, &play, &tmp.join("work/"), &tmp.join(".claude")]);
        let env = Fake::home(&tmp).var("ZOE_CLAUDE_DIRS", listed.unwrap());
        assert_eq!(
            config_dirs(&env, None),
            vec![tmp.join(".claude"), work, play]
        );
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn sessions_are_found_under_the_configured_projects() {
        let tmp = scratch("claude-config");
        let cwd = tmp.join("work");
        let default = plant(&tmp.join(".claude"), &cwd, DEFAULT_ID);
        let custom_dir = tmp.join("profile with spaces \u{3a9}");
        let custom = plant(&custom_dir, &cwd, CUSTOM_ID);
        let empty = tmp.join("empty profile");
        std::fs::create_dir_all(empty.join("projects")).unwrap();
        let config = |dir: &Path| Fake::home(&tmp).var("CLAUDE_CONFIG_DIR", dir);
        for (env, expected) in [
            (Fake::home(&tmp), vec![default.clone()]),
            (Fake::home(&tmp).var("CLAUDE_CONFIG_DIR", ""), vec![default]),
            (config(&custom_dir), vec![custom]),
            (config(&tmp.join("missing profile")), vec![]),
            (config(&empty), vec![]),
        ] {
            let projects = projects_dirs(&config_dirs(&env, None));
            for scope in [Scope::ALL, Scope::project(&cwd)] {
                let project = scope.project.as_deref().map(sanitize_cwd);
                assert_eq!(paths_under(&projects, &scope, project.as_deref()), expected);
            }
        }
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn a_long_project_name_is_matched_on_the_part_claude_keeps() {
        let tmp = scratch("claude-long");
        let cwd = PathBuf::from(format!("/{}", "deep/".repeat(50)));
        let name = sanitize_cwd(&cwd);
        assert!(name.len() > PROJECT_NAME_MAX);
        let dir = tmp.join(format!("{}-1a2b3c", &name[..PROJECT_NAME_MAX]));
        std::fs::create_dir_all(&dir).unwrap();
        let session = dir.join(format!("{DEFAULT_ID}.jsonl"));
        std::fs::write(&session, "{}\n").unwrap();
        let found = paths_under(
            std::slice::from_ref(&tmp),
            &Scope::project(&cwd),
            Some(&name),
        );
        assert_eq!(found, vec![session.clone()]);
        let file = classify_path(&session, SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(file.project_key, project_key(&cwd));
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn project_dir_name_counts_only_where_claude_reads_it() {
        let cwd = Path::new("/work/app");
        let named = |name: &str| {
            Fake::home("/h")
                .var("CLAUDE_CONFIG_DIR", "/c")
                .var("CLAUDE_CODE_PROJECT_DIR_NAME", name)
        };
        assert_eq!(project_name(&named("tenant_a-1"), cwd), "tenant_a-1");
        // Not beside a CLAUDE_CONFIG_DIR, or not a name Claude Code takes.
        let alone = Fake::home("/h").var("CLAUDE_CODE_PROJECT_DIR_NAME", "work");
        for env in [
            alone,
            named(""),
            named("a/b"),
            named("x".repeat(65).as_str()),
        ] {
            assert_eq!(project_name(&env, cwd), "-work-app");
        }
    }

    // --- Sanitization ------------------------------------------------------

    #[test]
    fn sanitize_cwd_rule() {
        assert_eq!(
            sanitize_cwd(Path::new("/Users/furkan/personal/projects/flyradar")),
            "-Users-furkan-personal-projects-flyradar"
        );
        // Leading slash → leading dash; root stays a single dash.
        assert_eq!(sanitize_cwd(Path::new("/")), "-");
        assert_eq!(sanitize_cwd(Path::new("/a")), "-a");
        // Every non-alphanumeric char maps to a dash, one-to-one: a dotfile dir
        // yields a double dash (slash + dot), and `_`/spaces become dashes too.
        assert_eq!(
            sanitize_cwd(Path::new("/Users/me/.config/foo")),
            "-Users-me--config-foo"
        );
        assert_eq!(
            sanitize_cwd(Path::new("/Users/me/my_project v2")),
            "-Users-me-my-project-v2"
        );
    }

    // --- UUID filename filter ---------------------------------------------

    #[test]
    fn uuid_filename_filter() {
        assert!(is_uuid("0e599cbe-23c4-460b-b097-cbd1d6bc0e3d"));
        assert!(is_uuid("55badaf6-c5d2-4b85-af5b-f41f42b3a8a7"));
        // Wrong group lengths / shapes.
        assert!(!is_uuid("0e599cbe-23c4-460b-b097-cbd1d6bc0e3"));
        assert!(!is_uuid("0e599cbe23c4460bb097cbd1d6bc0e3d"));
        assert!(!is_uuid("skill-injections"));
        assert!(!is_uuid("sessions-index"));
        // Non-hex characters rejected.
        assert!(!is_uuid("zzzzzzzz-23c4-460b-b097-cbd1d6bc0e3d"));
        // Trailing group rejected.
        assert!(!is_uuid("0e599cbe-23c4-460b-b097-cbd1d6bc0e3d-extra"));
    }

    #[test]
    fn is_session_file_only_uuid_jsonl() {
        assert!(is_session_file(Path::new(
            "/p/0e599cbe-23c4-460b-b097-cbd1d6bc0e3d.jsonl"
        )));
        // Rejected: known non-transcript sidecars and wrong extensions.
        assert!(!is_session_file(Path::new("/p/skill-injections.jsonl")));
        assert!(!is_session_file(Path::new("/p/sessions-index.json")));
        assert!(!is_session_file(Path::new("/p/journal.jsonl")));
        assert!(!is_session_file(Path::new(
            "/p/0e599cbe-23c4-460b-b097-cbd1d6bc0e3d.json"
        )));
    }

    // --- Subagent path helpers --------------------------------------------

    #[test]
    fn subagents_dir_derivation() {
        let session = Path::new("/root/-proj/0e599cbe-23c4-460b-b097-cbd1d6bc0e3d.jsonl");
        let dir = subagents_dir(session).expect("derivable");
        assert_eq!(
            dir,
            Path::new("/root/-proj/0e599cbe-23c4-460b-b097-cbd1d6bc0e3d/subagents")
        );
    }

    #[test]
    fn agent_id_from_filename_parsing() {
        assert_eq!(
            agent_id_from_filename(Path::new("/x/agent-a5301c73ab04591b2.jsonl")).as_deref(),
            Some("a5301c73ab04591b2")
        );
        // meta.json is not a transcript file.
        assert!(
            agent_id_from_filename(Path::new("/x/agent-a5301c73ab04591b2.meta.json")).is_none()
        );
        // No agent- prefix.
        assert!(agent_id_from_filename(Path::new("/x/journal.jsonl")).is_none());
        // Empty id rejected.
        assert!(agent_id_from_filename(Path::new("/x/agent-.jsonl")).is_none());
    }

    #[test]
    fn workflow_path_helpers() {
        let sub = Path::new("/s/subagents");
        assert_eq!(
            workflow_journal(sub, "wf_6e734a65-3c6"),
            Path::new("/s/subagents/workflows/wf_6e734a65-3c6/journal.jsonl")
        );
        assert_eq!(
            workflow_dir(sub, "wf_6e734a65-3c6"),
            Path::new("/s/subagents/workflows/wf_6e734a65-3c6")
        );
    }

    #[test]
    fn scan_missing_dir_is_empty_not_error() {
        // Lazily-created dirs: scanning a nonexistent path is a no-op.
        let missing = Path::new("/definitely/not/a/real/zoetrope/subagents/xyz");
        assert!(scan_subagent_files(missing, None).is_empty());
        assert!(scan_workflow_ids(missing).is_empty());
    }

    #[test]
    fn scan_subagent_files_pairs_transcript_and_meta() {
        let tmp = std::env::temp_dir().join(format!(
            "zoetrope-scan-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&tmp).expect("mkdir");
        std::fs::write(tmp.join("agent-a5301c73ab04591b2.jsonl"), b"{}\n").unwrap();
        std::fs::write(tmp.join("agent-a5301c73ab04591b2.meta.json"), b"{}").unwrap();
        std::fs::write(tmp.join("agent-a9dd56e1137830d9d.jsonl"), b"{}\n").unwrap();
        // Noise that must be ignored.
        std::fs::write(tmp.join("journal.jsonl"), b"{}\n").unwrap();
        std::fs::write(tmp.join("readme.txt"), b"x").unwrap();

        let found = scan_subagent_files(&tmp, Some("wf_x"));
        assert_eq!(found.len(), 2, "two agent transcripts, noise ignored");
        // Sorted by agent_id.
        assert_eq!(found[0].agent_id, "a5301c73ab04591b2");
        assert_eq!(found[1].agent_id, "a9dd56e1137830d9d");
        assert_eq!(found[0].workflow.as_deref(), Some("wf_x"));
        assert_eq!(found[0].meta, tmp.join("agent-a5301c73ab04591b2.meta.json"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
