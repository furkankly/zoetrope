//! Where pi keeps its sessions on disk, and how to tell what a file is.
//!
//! pi writes one file per session, named for the moment it began and the
//! session's id, in a folder per working directory:
//! `~/.pi/agent/sessions/--<cwd>--/<ts>_<id>.jsonl`, where `<cwd>` is the
//! resolved working directory with its leading separator dropped and every
//! `/`, `\` and `:` turned into `-`, and `<ts>` is the ISO time with `:` and
//! `.` turned into `-`. `PI_CODING_AGENT_DIR` moves `~/.pi/agent`.
//! `PI_CODING_AGENT_SESSION_DIR` (or `--session-dir`) names a session
//! directory of its own, and pi then writes every session straight into it,
//! with no folder per working directory. (`dist/config.js`, `dist/main.js`
//! and `dist/core/session-manager.js` of `@earendil-works/pi-coding-agent`,
//! read at 1.11.0.)
//!
//! pi itself treats only the files directly in a session directory as
//! sessions: listing, `--continue` and `/resume` read one level and never
//! deeper (`listSessionsFromDir`, `findMostRecentSession`). Extensions that
//! keep a file of their own for a spawned agent put it in a folder named
//! after the session that spawned it, beside that session's file, for that
//! reason: out of pi's sight. pi has no agents of its own; every extension
//! that writes them as session files does this, by the stem of the file
//! (`pi-subagents`, `@gotgenes/pi-subagents`) or by the session's id
//! (`@tintinweb/pi-subagents`). So a file is a session's root when it is not
//! inside the folder of another session; whatever is, is an agent of that
//! session, and its own header says which agent spawned it.
//!
//! omp (`@oh-my-pi/pi-coding-agent`) writes the same files in its own
//! directory, `~/.omp/agent/sessions`, under its own folder names for a
//! working directory (`-<path below home>`, `-tmp-<path below the temp
//! directory>`, else `--<cwd>--`). Its `task` tool keeps each agent's file in
//! the folder named after the spawner's file, by stem, and an agent's own
//! agents in the folder named after its file: the same rule. `omp gc` moves a
//! session untouched for a month to `archive/sessions` beside `sessions`, its
//! own file gzipped (`<stem>.jsonl.gz`) and its folder as it was. (`dirs.ts`
//! of `@oh-my-pi/pi-utils`, `session/session-paths.ts`,
//! `session/sub-sessions.ts` and `cli/gc-cli.ts`, read at 19.8.14.)
//!
//! The file's header names the session and its working directory: its first
//! line, or its second in omp's files, after a title line. Identity comes
//! from there, never from the name. The title line is also what makes a file
//! omp's rather than pi's: the two are one format, read by this one module,
//! and named as the agent that wrote them.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::wire::{Header, header_of};
use crate::provider::env::{Env, System, distinct};
use crate::provider::text;
use crate::provider::{FileRole, Provider, ReadMode, Scope, SessionFile};
use crate::state::session::MAIN_ID;

/// The session directories to look in for `provider`'s sessions. pi: the
/// one pi would write to here, then those listed in `ZOE_PI_SESSION_DIRS`,
/// for sessions written under another agent directory or `--session-dir`.
/// omp: its own (see [`omp_dirs_in`]), then those in `ZOE_OMP_SESSION_DIRS`.
/// The two can share a directory (both read `PI_CODING_AGENT_DIR`); a file
/// is still one agent's, by its first line.
pub fn homes(provider: Provider) -> Vec<PathBuf> {
    homes_in(&System, provider)
}

fn homes_in(env: &impl Env, provider: Provider) -> Vec<PathBuf> {
    match provider {
        Provider::Omp => distinct(
            omp_dirs_in(env)
                .into_iter()
                .chain(env.folders("ZOE_OMP_SESSION_DIRS")),
        ),
        _ => distinct(
            session_dir_in(env)
                .into_iter()
                .chain(env.folders("ZOE_PI_SESSION_DIRS")),
        ),
    }
}

/// Both agents' directories: where a session's folder stops being looked
/// for, going up from a file.
fn all_homes() -> Vec<PathBuf> {
    distinct(homes(Provider::Pi).into_iter().chain(homes(Provider::Omp)))
}

/// omp's session directories, found as omp finds them: a non-empty
/// `PI_CODING_AGENT_SESSION_DIR`, which it reads as pi does; `sessions` in
/// its agent directory, a non-empty `PI_CODING_AGENT_DIR` (pi's variable too)
/// or `~/.omp/agent` (`PI_CONFIG_DIR` renames `.omp`), or in
/// `$XDG_DATA_HOME/omp` once `omp config init-xdg` moved it there; and the
/// same for each profile, `~/.omp/profiles/<name>/agent` or
/// `$XDG_DATA_HOME/omp/profiles/<name>`. Each agent directory's
/// `archive/sessions` follows its `sessions`: where `omp gc` moves the
/// sessions it archives.
fn omp_dirs_in(env: &impl Env) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = env.nonempty("PI_CODING_AGENT_SESSION_DIR") {
        out.push(expand_tilde(env, dir.into()));
    }
    let mut agents = Vec::new();
    if let Some(dir) = env.nonempty("PI_CODING_AGENT_DIR") {
        agents.push(expand_tilde(env, dir.into()));
    }
    let mut roots = Vec::new();
    if let Some(home) = env.home() {
        let name = env
            .nonempty("PI_CONFIG_DIR")
            .unwrap_or_else(|| ".omp".into());
        roots.push((home.join(name), Path::new("agent")));
    }
    if let Some(xdg) = env.nonempty("XDG_DATA_HOME") {
        roots.push((PathBuf::from(xdg).join("omp"), Path::new("")));
    }
    for (root, agent) in roots {
        agents.push(root.join(agent));
        let mut profiles: Vec<PathBuf> = std::fs::read_dir(root.join("profiles"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join(agent))
            .collect();
        profiles.sort();
        agents.extend(profiles);
    }
    for agent in agents {
        out.push(agent.join("sessions"));
        out.push(agent.join("archive").join("sessions"));
    }
    out
}

/// pi's session directory, found the way pi finds it: a non-empty
/// `PI_CODING_AGENT_SESSION_DIR`, else the `sessionDir` its settings name,
/// else `sessions` in the agent directory, a non-empty `PI_CODING_AGENT_DIR`
/// or else `.pi/agent` in the home directory (`main.js`, 1.12.0). The
/// settings are the agent directory's `settings.json`, under a project's
/// own `.pi/settings.json`, which [`all_paths`] reads for a project.
fn session_dir_in(env: &impl Env) -> Option<PathBuf> {
    if let Some(dir) = env.nonempty("PI_CODING_AGENT_SESSION_DIR") {
        return Some(expand_tilde(env, dir.into()));
    }
    let agent = pi_agent_dir_in(env)?;
    session_dir_setting(env, &agent.join("settings.json"), None)
        .or_else(|| Some(agent.join("sessions")))
}

/// pi's agent directory: a non-empty `PI_CODING_AGENT_DIR`, or else
/// `.pi/agent` in the home directory.
fn pi_agent_dir_in(env: &impl Env) -> Option<PathBuf> {
    match env.nonempty("PI_CODING_AGENT_DIR") {
        Some(dir) => Some(expand_tilde(env, dir.into())),
        None => Some(env.home()?.join(".pi").join("agent")),
    }
}

/// The `sessionDir` a pi settings file names, `~` expanded as pi expands it
/// (`settings-manager.js` `getSessionDir`). pi takes a relative one from the
/// directory it started in: a project's (`cwd`), for a project's settings;
/// unknown for the agent directory's, which then names nothing zoe can find.
fn session_dir_setting(env: &impl Env, file: &Path, cwd: Option<&Path>) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let value = json.get("sessionDir")?.as_str().filter(|v| !v.is_empty())?;
    let path = expand_tilde(env, value.into());
    if path.is_absolute() {
        Some(path)
    } else {
        cwd.map(|c| c.join(path))
    }
}

/// The session directory a project's own pi settings name, which pi puts
/// over the agent directory's settings when it starts there; not when
/// `PI_CODING_AGENT_SESSION_DIR` is set, which comes before both.
fn project_session_dir_in(env: &impl Env, project: &Path) -> Option<PathBuf> {
    if env.nonempty("PI_CODING_AGENT_SESSION_DIR").is_some() {
        return None;
    }
    session_dir_setting(
        env,
        &project.join(".pi").join("settings.json"),
        Some(project),
    )
}

/// A leading `~` as pi expands it in these two variables.
fn expand_tilde(env: &impl Env, path: PathBuf) -> PathBuf {
    match (path.strip_prefix("~"), env.home()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path,
    }
}

/// A session file's name without its extension, `.jsonl`, or `.jsonl.gz`
/// for a session omp archived. `None` for any other name.
pub fn session_stem(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    name.strip_suffix(".jsonl")
        .or_else(|| name.strip_suffix(".jsonl.gz"))
        .filter(|s| !s.is_empty())
}

/// Whether a path is a session file's name.
fn is_session_file_name(path: &Path) -> bool {
    session_stem(path).is_some()
}

/// The id in a session file's stem, `<ts>_<id>`, when the stem has that
/// shape. `<ts>` is pi's `2026-12-25T17-27-14-897Z`, 24 characters.
fn id_of_stem(stem: &str) -> Option<&str> {
    let (ts, id) = (stem.get(..24)?, stem.get(25..)?);
    let shaped = stem.as_bytes().get(24) == Some(&b'_')
        && ts.ends_with('Z')
        && ts.as_bytes()[10] == b'T'
        && ts
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 10 | 23) || b == b'-' || b.is_ascii_digit());
    (shaped && !id.is_empty()).then_some(id)
}

/// Whether a name is a uuid, as pi names a session unless told otherwise.
fn is_uuid(name: &str) -> bool {
    name.len() == 36
        && name.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// The session a folder is named after: `<ts>_<id>`, its file's stem, or
/// the bare id when that is a uuid.
fn id_of_folder(name: &str) -> Option<&str> {
    id_of_stem(name).or_else(|| is_uuid(name).then_some(name))
}

/// The folder of a session that `path` sits inside, and that session's id.
/// The outermost one, so an agent's own agents belong to the session too.
/// `None` for a file that is in no session's folder. Stops at pi's folder
/// for a working directory, `--<cwd>--`, and at a session directory zoe
/// looks in: nothing above either is a session's.
///
/// A folder on this disk is a session's when that session's root file is
/// beside it, whatever the folder is called: a session directory named
/// anywhere, under a folder that only looks like one, is not taken for an
/// agent, and a session given its own id (`--session-id`) keeps its agents.
/// A path that is not on this disk, as the browser hands them over, is
/// judged by its folders' names: `<ts>_<id>`, or a uuid.
pub fn session_folder(path: &Path) -> Option<(&Path, &str)> {
    session_folder_below(path, &all_homes())
}

fn session_folder_below<'a>(path: &'a Path, stops: &[PathBuf]) -> Option<(&'a Path, &'a str)> {
    let mut found = None;
    for dir in path.ancestors().skip(1) {
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            break;
        };
        if name.len() > 4 && name.starts_with("--") && name.ends_with("--") {
            break;
        }
        if stops.iter().any(|s| s == dir) {
            break;
        }
        let id = if dir.is_dir() {
            Some(id_of_folder(name).unwrap_or(name))
                .filter(|id| root_file_of(dir, id).is_some_and(|root| root.is_file()))
        } else {
            id_of_folder(name)
        };
        if let Some(id) = id {
            found = Some((dir, id));
        }
    }
    found
}

/// The agent a file of a session is the transcript of: its path inside the
/// session's folder, without `.jsonl`, `/`-separated. The same name comes
/// out of the paths other files record for it, so a parent and its child
/// agree on it without reading each other.
pub fn agent_of(path: &Path) -> Option<String> {
    let (folder, _) = session_folder(path)?;
    let rel = path.strip_prefix(folder).ok()?.parent()?;
    let parts: Vec<&str> = rel
        .iter()
        .filter_map(|c| c.to_str())
        .chain(session_stem(path))
        .collect();
    Some(parts.join("/"))
}

/// The agent a path recorded in a session names: the main agent for the
/// session's root file, else the agent whose file it is, as [`agent_of`]
/// names it from the part after the session's folder. `names` are what that
/// folder can be called, the root's stem and the session's id; `root` is the
/// session's id. `None` for a path outside the session, or not to a session
/// file. Either separator: a
/// session written on Windows may be read elsewhere.
pub fn agent_at(named: &str, names: &[&str], root: &str) -> Option<String> {
    let parts: Vec<&str> = named.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let (last, _) = parts.split_last()?;
    let stem = last.strip_suffix(".jsonl")?;
    if let Some(at) = parts.iter().rposition(|p| names.contains(p))
        && at + 1 < parts.len()
    {
        let tail = parts[at + 1..].join("/");
        return Some(tail.strip_suffix(".jsonl").unwrap_or(&tail).to_string());
    }
    (names.contains(&stem) || id_of_stem(stem) == Some(root)).then(|| MAIN_ID.to_string())
}

/// The agent that spawned the agent whose file is at `path`, in `folder`,
/// the folder of session `root`, as its header records it: `parentSession`,
/// the path of the spawner's file (`/fork`'s field, which extensions and
/// omp reuse) or its bare id. The main agent when the header names the
/// session itself, the agent itself, or something outside the session.
///
/// A header that names nothing leaves the file's place to say: inside the
/// folder named after an agent's file, beside it on disk, it is that
/// agent's (omp keeps a subagent's advisor at `<Sub>/__advisor.jsonl`);
/// anywhere else, the main agent's.
fn parent_of(path: &Path, folder: &Path, root: &str, header: &Header) -> String {
    let main = || MAIN_ID.to_string();
    let Some(named) = header
        .parent_session
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    else {
        return owner_by_place(path, folder).unwrap_or_else(main);
    };
    if named == root {
        return main();
    }
    let own = path.strip_prefix(folder).ok().map(|rel| {
        let parts: Vec<&str> = rel.iter().filter_map(|c| c.to_str()).collect();
        let joined = parts.join("/");
        joined
            .strip_suffix(".jsonl")
            .or_else(|| joined.strip_suffix(".jsonl.gz"))
            .unwrap_or(&joined)
            .to_string()
    });
    let folder_name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if named.contains(['/', '\\']) || named.ends_with(".jsonl") {
        return agent_at(named, &[folder_name, root], root)
            .filter(|parent| Some(parent) != own.as_ref())
            .unwrap_or_else(main);
    }
    // A bare id: the folder named after it, above this file.
    path.ancestors()
        .skip(1)
        .take_while(|d| *d != folder)
        .find(|d| {
            d.file_name()
                .and_then(|n| n.to_str())
                .and_then(id_of_folder)
                == Some(named)
        })
        .and_then(|d| d.strip_prefix(folder).ok())
        .map(|rel| {
            rel.iter()
                .filter_map(|c| c.to_str())
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_else(main)
}

/// The agent whose file names the folder `path` is in, inside the session's
/// `folder`, when that file is beside the folder on disk.
fn owner_by_place(path: &Path, folder: &Path) -> Option<String> {
    let dir = path.parent()?;
    let rel = dir.strip_prefix(folder).ok()?;
    let name = dir.file_name()?.to_str()?;
    let up = dir.parent()?;
    if rel.as_os_str().is_empty()
        || !(up.join(format!("{name}.jsonl")).is_file()
            || up.join(format!("{name}.jsonl.gz")).is_file())
    {
        return None;
    }
    let parts: Vec<&str> = rel.iter().filter_map(|c| c.to_str()).collect();
    Some(parts.join("/"))
}

/// What the folder of the session `file` belongs to can be called: the
/// root's stem and the session's id. From any file of the session.
pub fn folder_names(file: &SessionFile) -> Vec<String> {
    let mut names = Vec::new();
    match session_folder(&file.path) {
        Some((folder, _)) => names.extend(
            folder
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_owned),
        ),
        None => names.extend(session_stem(&file.path).map(str::to_owned)),
    }
    names.push(file.session.clone());
    names
}

/// The root file of the session whose folder is `folder`: the file of that
/// stem beside it, or the one named for that id; archived, `.jsonl.gz`, when
/// that is what is there.
fn root_file_of(folder: &Path, id: &str) -> Option<PathBuf> {
    let name = folder.file_name()?.to_str()?;
    let parent = folder.parent()?;
    if id_of_stem(name).is_some() {
        let plain = parent.join(format!("{name}.jsonl"));
        let archived = parent.join(format!("{name}.jsonl.gz"));
        return Some(if !plain.exists() && archived.exists() {
            archived
        } else {
            plain
        });
    }
    let mut hits: Vec<PathBuf> = std::fs::read_dir(parent)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            session_stem(p)
                .and_then(id_of_stem)
                .is_some_and(|found| found == id)
        })
        .collect();
    hits.sort();
    hits.pop()
}

/// Every session file in a session's folder, at any depth.
fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut dirs = vec![folder.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if is_session_file_name(&path) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Read a file's header: its first line, or its second after omp's title
/// line, when it is one; and whether it was.
pub fn read_header(path: &Path) -> Option<(Header, bool)> {
    use std::io::BufRead;
    let mut reader = text::reader(path).ok()?;
    let mut head = String::new();
    reader.read_line(&mut head).ok()?;
    // The second line only after a title: in pi's files it can be the whole
    // system prompt.
    if head.contains(r#""type":"title""#) {
        reader.read_line(&mut head).ok()?;
    }
    header_of(head.lines())
}

/// Every candidate file in a session directory: the files directly in it
/// (a `--session-dir` keeps sessions there) and in each folder directly
/// under it (pi's folder per working directory). In path order.
fn candidates_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Ok(inner) = std::fs::read_dir(&path) {
                out.extend(
                    inner
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| is_session_file_name(p) && p.is_file()),
                );
            }
        } else if is_session_file_name(&path) {
            out.push(path);
        }
    }
    out.sort();
    out
}

// ---------------------------------------------------------------------------
// The provider primitives (see `provider/mod.rs` and docs/DISCOVERY.md)
// ---------------------------------------------------------------------------

/// Every session file directly in each of `provider`'s session directories
/// or in a folder under it. An id prefix keeps the files whose name ends in
/// a matching id, `since` those written since; a project scope cannot prune,
/// the working directory is inside the file.
pub fn all_paths(provider: Provider, scope: &Scope) -> Vec<PathBuf> {
    let project = match (provider, &scope.project) {
        (Provider::Pi, Some(project)) => project_session_dir_in(&System, project),
        _ => None,
    };
    distinct(project.into_iter().chain(homes(provider)))
        .iter()
        .flat_map(|dir| paths_under(dir, scope))
        .collect()
}

fn paths_under(dir: &Path, scope: &Scope) -> Vec<PathBuf> {
    let mut out = candidates_in(dir);
    if let Some(prefix) = &scope.id_prefix {
        out.retain(|p| {
            session_stem(p)
                .and_then(id_of_stem)
                .is_some_and(|id| id.starts_with(prefix.as_str()))
        });
    }
    if let Some(since) = scope.since {
        out.retain(|p| crate::provider::modified(p) >= since);
    }
    out
}

/// What a file is, by its header and where it sits, and whose: omp's when
/// its title line comes before the header, else pi's.
pub fn session_file(path: &Path) -> Option<SessionFile> {
    if !is_session_file_name(path) {
        return None;
    }
    let (header, titled) = read_header(path)?;
    classify(path, &header, titled, crate::provider::modified(path))
}

/// [`session_file`] given the head already read: the browser's way, where
/// the page reads the head and hands it over.
pub fn classify_head(path: &Path, head: &str, modified: SystemTime) -> Option<SessionFile> {
    if !is_session_file_name(path) {
        return None;
    }
    let (header, titled) = header_of(head.lines())?;
    classify(path, &header, titled, modified)
}

fn classify(
    path: &Path,
    header: &Header,
    titled: bool,
    modified: SystemTime,
) -> Option<SessionFile> {
    let id = header.id.clone()?;
    // A file in another session's folder is an agent of that session.
    let (session, role) = match session_folder(path) {
        Some((folder, root)) => (
            root.to_string(),
            FileRole::Agent {
                parent: parent_of(path, folder, root, header),
            },
        ),
        None => (id, FileRole::Root),
    };
    Some(SessionFile {
        provider: if titled { Provider::Omp } else { Provider::Pi },
        path: path.to_path_buf(),
        session,
        role,
        read: ReadMode::Tail,
        project_key: header.cwd.clone().unwrap_or_default(),
        modified,
    })
}

/// The folder that holds a file's whole session: the one its session's
/// root file is in.
pub fn store_of(path: &Path) -> PathBuf {
    let anchor = session_folder(path).map_or(path, |(dir, _)| dir);
    anchor.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// Where the rest of a file's session can be: its root file, and every
/// session file in the folders named after it, at any depth.
pub fn related_paths(file: &SessionFile) -> Vec<PathBuf> {
    let root = match session_folder(&file.path) {
        Some((folder, id)) => root_file_of(folder, id),
        None => Some(file.path.clone()),
    };
    let Some(root) = root else {
        return Vec::new();
    };
    let mut folders: Vec<PathBuf> = root
        .parent()
        .zip(session_stem(&root))
        .map(|(dir, stem)| dir.join(stem))
        .into_iter()
        .collect();
    // The folder named after the session's id, as tintinweb keeps its
    // agents: a uuid, or the id the session was given.
    if let Some(parent) = root.parent() {
        let by_id = parent.join(&file.session);
        if !folders.contains(&by_id) {
            folders.push(by_id);
        }
    }
    let found: Vec<PathBuf> = folders.iter().flat_map(|f| files_in(f)).collect();
    std::iter::once(root).chain(found).collect()
}

/// pi records the working directory as it resolved it.
pub fn project_key(cwd: &Path) -> String {
    cwd.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::env::Fake;

    #[test]
    fn session_dir_is_found_as_pi_finds_it() {
        let home = Path::new("/home/me");
        assert_eq!(
            session_dir_in(&Fake::home(home)),
            Some(home.join(".pi/agent/sessions"))
        );
        assert_eq!(
            session_dir_in(&Fake::home(home).var("PI_CODING_AGENT_DIR", "/srv/pi")),
            Some(PathBuf::from("/srv/pi/sessions"))
        );
        assert_eq!(
            session_dir_in(&Fake::home(home).var("PI_CODING_AGENT_DIR", "~/pi-work")),
            Some(home.join("pi-work/sessions"))
        );
        // The session directory wins over the agent directory.
        assert_eq!(
            session_dir_in(
                &Fake::home(home)
                    .var("PI_CODING_AGENT_DIR", "/srv/pi")
                    .var("PI_CODING_AGENT_SESSION_DIR", "/srv/sessions")
            ),
            Some(PathBuf::from("/srv/sessions"))
        );
        // Empty is unset.
        assert_eq!(
            session_dir_in(&Fake::home(home).var("PI_CODING_AGENT_DIR", "")),
            Some(home.join(".pi/agent/sessions"))
        );
    }

    #[test]
    fn each_agents_listed_dirs_follow_its_own() {
        let home = Path::new("/home/me");
        let env = Fake::home(home)
            .var("ZOE_PI_SESSION_DIRS", "/a/sessions")
            .var("ZOE_OMP_SESSION_DIRS", "/b/sessions");
        assert_eq!(
            homes_in(&env, Provider::Pi),
            vec![
                home.join(".pi/agent/sessions"),
                PathBuf::from("/a/sessions")
            ]
        );
        assert_eq!(
            homes_in(&env, Provider::Omp),
            vec![
                home.join(".omp/agent/sessions"),
                home.join(".omp/agent/archive/sessions"),
                PathBuf::from("/b/sessions")
            ]
        );
    }

    /// omp's directory, renamed by `PI_CONFIG_DIR`, its XDG one, and every
    /// profile's, each with its archive; and pi's variables, which omp reads
    /// too.
    #[test]
    fn omps_directories_and_its_profiles() {
        let home = crate::provider::env::scratch("omp-homes");
        for p in ["work", "play"] {
            std::fs::create_dir_all(home.join(".omp/profiles").join(p)).unwrap();
        }
        assert_eq!(
            omp_dirs_in(&Fake::home(&home)),
            [
                home.join(".omp/agent/sessions"),
                home.join(".omp/agent/archive/sessions"),
                home.join(".omp/profiles/play/agent/sessions"),
                home.join(".omp/profiles/play/agent/archive/sessions"),
                home.join(".omp/profiles/work/agent/sessions"),
                home.join(".omp/profiles/work/agent/archive/sessions"),
            ]
        );
        assert_eq!(
            omp_dirs_in(
                &Fake::home("/h")
                    .var("PI_CONFIG_DIR", ".omp-dev")
                    .var("XDG_DATA_HOME", "/x")
            ),
            [
                PathBuf::from("/h/.omp-dev/agent/sessions"),
                PathBuf::from("/h/.omp-dev/agent/archive/sessions"),
                PathBuf::from("/x/omp/sessions"),
                PathBuf::from("/x/omp/archive/sessions"),
            ]
        );
        assert_eq!(
            omp_dirs_in(
                &Fake::home("/h")
                    .var("PI_CODING_AGENT_SESSION_DIR", "/s")
                    .var("PI_CODING_AGENT_DIR", "~/agent")
            )[..4],
            [
                PathBuf::from("/s"),
                PathBuf::from("/h/agent/sessions"),
                PathBuf::from("/h/agent/archive/sessions"),
                PathBuf::from("/h/.omp/agent/sessions"),
            ]
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// omp writes a title line before the header; the header is read past it,
    /// and a pi file's second line is not read at all.
    #[test]
    fn a_header_after_omps_title_line() {
        let dir = crate::provider::env::scratch("omp-title");
        let title = r#"{"type":"title","v":1,"title":"","updatedAt":"2026-12-25T18:00:00.000Z","pad":"    "}"#;
        let path = dir.join(format!("{STEM}.jsonl"));
        std::fs::write(&path, format!("{title}\n{}\n", head(None))).unwrap();
        let (header, titled) = read_header(&path).unwrap();
        assert_eq!((header.id.as_deref(), titled), (Some("child"), true));
        let f = classify_head(
            &path,
            &format!("{title}\n{}", head(None)),
            SystemTime::UNIX_EPOCH,
        )
        .unwrap();
        assert_eq!((f.role, f.provider), (FileRole::Root, Provider::Omp));
        // Without the title line, the same file is pi's.
        let f = classify_head(&path, &head(None), SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(f.provider, Provider::Pi);
        std::fs::write(&path, format!("{title}\n{title}\n")).unwrap();
        assert!(read_header(&path).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `omp gc` gzips an archived session's own file and moves its folder
    /// beside it as it was: the file is the session's root, found from its
    /// agents, and finds them.
    #[test]
    fn an_archived_session_is_its_gzipped_root_and_its_folder() {
        let dir = crate::provider::env::scratch("omp-archive").join("-work-p");
        let title = r#"{"type":"title","v":1,"title":"","updatedAt":"2026-12-25T18:00:00.000Z","pad":"    "}"#;
        let root_header = format!(
            r#"{{"type":"session","version":3,"id":"{ROOT_ID}","timestamp":"2026-12-25T17:27:14.897Z","cwd":"/w/p"}}"#
        );
        let root = dir.join(format!("{STEM}.jsonl.gz"));
        std::fs::create_dir_all(dir.join(STEM)).unwrap();
        std::fs::write(
            &root,
            crate::provider::text::gzip(format!("{title}\n{root_header}\n").as_bytes()),
        )
        .unwrap();
        let child = dir.join(STEM).join("Reader.jsonl");
        std::fs::write(&child, format!("{title}\n{}\n", head(None))).unwrap();
        // Text that is no session: omp keeps more in the folder.
        std::fs::write(dir.join(STEM).join("Reader.md"), "done").unwrap();

        let r = session_file(&root).unwrap();
        assert_eq!(
            (r.session.as_str(), &r.role, r.provider),
            (ROOT_ID, &FileRole::Root, Provider::Omp)
        );
        assert_eq!(folder_names(&r)[0], STEM);
        let c = session_file(&child).unwrap();
        assert_eq!(c.session, ROOT_ID);
        assert_eq!(agent_of(&child).as_deref(), Some("Reader"));
        assert_eq!(related_paths(&c), [root.clone(), child.clone()]);
        assert_eq!(related_paths(&r), [root.clone(), child]);
        assert_eq!(paths_under(&dir, &Scope::id(&ROOT_ID[..8])), [root]);
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    /// pi's `sessionDir` setting, after `PI_CODING_AGENT_SESSION_DIR` and
    /// before the agent directory's `sessions`; a project's own settings
    /// over the agent directory's.
    #[test]
    fn pis_settings_can_move_its_session_directory() {
        let home = crate::provider::env::scratch("pi-settings");
        let set = |file: &Path, value: &str| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let json = serde_json::json!({ "sessionDir": value });
            std::fs::write(file, json.to_string()).unwrap();
        };
        let global = home.join(".pi/agent/settings.json");
        set(&global, "~/pi-sessions");
        let env = Fake::home(&home);
        assert_eq!(session_dir_in(&env), Some(home.join("pi-sessions")));
        assert_eq!(
            session_dir_in(&Fake::home(&home).var("PI_CODING_AGENT_SESSION_DIR", "/srv/s")),
            Some(PathBuf::from("/srv/s"))
        );
        // Relative to wherever pi started: nothing zoe can find.
        set(&global, "elsewhere");
        assert_eq!(session_dir_in(&env), Some(home.join(".pi/agent/sessions")));
        // A project's, relative to the project.
        let project = home.join("work/p");
        set(&project.join(".pi/settings.json"), "local-sessions");
        assert_eq!(
            project_session_dir_in(&env, &project),
            Some(project.join("local-sessions"))
        );
        assert_eq!(
            project_session_dir_in(
                &Fake::home(&home).var("PI_CODING_AGENT_SESSION_DIR", "/srv/s"),
                &project
            ),
            None
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// On disk, a folder is a session's only when that session's root is
    /// beside it: a session directory under a uuid-named folder keeps its
    /// roots roots, and a session given its own id keeps its agents.
    #[test]
    fn a_folder_on_disk_is_a_sessions_when_its_root_is_beside_it() {
        let base = crate::provider::env::scratch("pi-folders");
        let root_header = |id: &str| {
            format!(
                r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-12-25T17:27:14.897Z","cwd":"/w/p"}}"#
            )
        };
        // `--session-dir` under a folder named like a session.
        let dir = base.join("b7e64345-de00-4850-b94c-d38b313a56c1/sessions");
        std::fs::create_dir_all(dir.join(STEM)).unwrap();
        let root = dir.join(format!("{STEM}.jsonl"));
        std::fs::write(&root, format!("{}\n", root_header(ROOT_ID))).unwrap();
        let r = session_file(&root).unwrap();
        assert_eq!((r.session.as_str(), &r.role), (ROOT_ID, &FileRole::Root));
        let child = dir.join(STEM).join("Reader.jsonl");
        std::fs::write(&child, format!("{}\n", head(None))).unwrap();
        assert_eq!(session_file(&child).unwrap().session, ROOT_ID);

        // tintinweb's folder for a session started with `--session-id mine`.
        let cwd = base.join("--w-p--");
        let mine = cwd.join("2026-12-25T17-27-14-897Z_mine.jsonl");
        std::fs::create_dir_all(cwd.join("mine")).unwrap();
        std::fs::write(&mine, format!("{}\n", root_header("mine"))).unwrap();
        let agent = cwd.join("mine/2026-12-25T18-00-00-000Z_c1.jsonl");
        let parent = serde_json::to_string(mine.to_str().unwrap()).unwrap();
        std::fs::write(
            &agent,
            format!("{}\n", head(Some(&parent[1..parent.len() - 1]))),
        )
        .unwrap();
        let a = session_file(&agent).unwrap();
        assert_eq!(
            (a.session.as_str(), &a.role),
            (
                "mine",
                &FileRole::Agent {
                    parent: MAIN_ID.into()
                }
            )
        );
        let m = session_file(&mine).unwrap();
        assert_eq!(related_paths(&m), [mine.clone(), agent]);
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// A header that names no parent: the file's place says whose it is.
    /// omp writes each agent's advisor beside the agent's own transcript,
    /// `<session>/__advisor.jsonl` and `<session>/<Sub>/__advisor.jsonl`
    /// (`advisor/transcript-recorder.ts`, 19.8.14). A header that names the
    /// agent's own file names no parent either.
    #[test]
    fn a_parentless_file_belongs_to_the_agent_whose_folder_holds_it() {
        let dir = crate::provider::env::scratch("omp-advisor").join("-work-p");
        let title = r#"{"type":"title","v":1,"title":"","updatedAt":"2026-12-25T18:00:00.000Z","pad":"    "}"#;
        let root_header = format!(
            r#"{{"type":"session","version":3,"id":"{ROOT_ID}","timestamp":"2026-12-25T17:27:14.897Z","cwd":"/w/p"}}"#
        );
        let root = dir.join(format!("{STEM}.jsonl"));
        std::fs::create_dir_all(dir.join(STEM).join("Sub")).unwrap();
        std::fs::write(&root, format!("{title}\n{root_header}\n")).unwrap();
        let quoted = |p: &Path| serde_json::to_string(p.to_str().unwrap()).unwrap();
        let sub = dir.join(STEM).join("Sub.jsonl");
        std::fs::write(
            &sub,
            format!(
                "{title}\n{}\n",
                head(Some(&quoted(&root)[1..quoted(&root).len() - 1]))
            ),
        )
        .unwrap();
        let parent = |p: &Path| match session_file(p).unwrap().role {
            FileRole::Agent { parent } => parent,
            role => panic!("{role:?}"),
        };
        let advisor = dir.join(STEM).join("__advisor.jsonl");
        std::fs::write(&advisor, format!("{title}\n{}\n", head(None))).unwrap();
        assert_eq!(parent(&advisor), MAIN_ID);
        let sub_advisor = dir.join(STEM).join("Sub").join("__advisor.jsonl");
        std::fs::write(&sub_advisor, format!("{title}\n{}\n", head(None))).unwrap();
        assert_eq!(parent(&sub_advisor), "Sub");
        // A folder no agent's file names: the main agent's.
        std::fs::create_dir_all(dir.join(STEM).join("tasks")).unwrap();
        let loose = dir.join(STEM).join("tasks").join("x.jsonl");
        std::fs::write(&loose, format!("{title}\n{}\n", head(None))).unwrap();
        assert_eq!(parent(&loose), MAIN_ID);
        // Its own file.
        std::fs::write(
            &sub,
            format!(
                "{title}\n{}\n",
                head(Some(&quoted(&sub)[1..quoted(&sub).len() - 1]))
            ),
        )
        .unwrap();
        assert_eq!(parent(&sub), MAIN_ID);
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_stem_names_its_id() {
        assert_eq!(
            id_of_stem("2026-12-25T17-27-14-897Z_01a2ae3e-18d0-7058-a7c1-442ec824f456"),
            Some("01a2ae3e-18d0-7058-a7c1-442ec824f456")
        );
        // `--session-id` names any id.
        assert_eq!(id_of_stem("2026-12-25T17-27-14-897Z_mine"), Some("mine"));
        assert_eq!(id_of_stem("2026-12-25T17-27-14-897Z_"), None);
        assert_eq!(id_of_stem("session"), None);
        assert_eq!(id_of_stem("2026-12-25X17-27-14-897Z_a"), None);
        assert_eq!(id_of_stem("--Users-me-p--"), None);
    }

    #[test]
    fn a_file_in_a_sessions_folder_is_that_sessions() {
        let stem = "2026-12-25T17-27-14-897Z_01a2ae3e-18d0-7058-a7c1-442ec824f456";
        let root = format!("/h/sessions/--w-p--/{stem}.jsonl");
        assert_eq!(session_folder(Path::new(&root)), None);
        let child = format!("/h/sessions/--w-p--/{stem}/run/run-0/session.jsonl");
        let (dir, id) = session_folder(Path::new(&child)).unwrap();
        assert_eq!(dir, Path::new(&format!("/h/sessions/--w-p--/{stem}")));
        assert_eq!(id, "01a2ae3e-18d0-7058-a7c1-442ec824f456");
        // The outermost folder: a forked agent's own agents are the session's.
        let deep =
            format!("/h/sessions/--w-p--/{stem}/forks/r/2026-12-25T18-00-00-000Z_other/x.jsonl");
        assert_eq!(
            session_folder(Path::new(&deep)).unwrap().1,
            "01a2ae3e-18d0-7058-a7c1-442ec824f456"
        );
        // Nothing above the working directory's folder counts.
        let odd = format!("/x/{stem}/sessions/--w-p--/2026-12-25T18-00-00-000Z_b.jsonl");
        assert_eq!(session_folder(Path::new(&odd)), None);
        // Store: the folder the root sits in, from any file of the session.
        assert_eq!(store_of(Path::new(&root)), Path::new("/h/sessions/--w-p--"));
        assert_eq!(
            store_of(Path::new(&child)),
            Path::new("/h/sessions/--w-p--")
        );
    }

    #[test]
    fn a_root_is_classified_by_its_header() {
        let path = Path::new("/h/sessions/--w-p--/2026-12-25T17-27-14-897Z_abc.jsonl");
        let head = r#"{"type":"session","version":3,"id":"abc","timestamp":"2026-12-25T17:27:14.897Z","cwd":"/w/p"}"#;
        let f = classify_head(path, head, SystemTime::UNIX_EPOCH).unwrap();
        assert_eq!(f.session, "abc");
        assert_eq!(f.role, FileRole::Root);
        assert_eq!(f.project_key, project_key(Path::new("/w/p")));
        // Not a header, or not a session file's name: not ours.
        assert!(classify_head(path, r#"{"type":"message"}"#, SystemTime::UNIX_EPOCH).is_none());
        assert!(
            classify_head(&path.with_extension("json"), head, SystemTime::UNIX_EPOCH).is_none()
        );
    }

    const STEM: &str = "2026-12-25T17-27-14-897Z_01a2ae3e-18d0-7058-a7c1-442ec824f456";
    const ROOT_ID: &str = "01a2ae3e-18d0-7058-a7c1-442ec824f456";

    /// A recorded path names an agent by where it is in the session's
    /// folder, wherever the session was when it was recorded.
    #[test]
    fn a_recorded_path_names_an_agent() {
        let names = [STEM, ROOT_ID];
        let at = |p: &str| agent_at(p, &names, ROOT_ID);
        assert_eq!(
            at(&format!("/old/--w-p--/{STEM}.jsonl")).as_deref(),
            Some("main")
        );
        assert_eq!(
            at(&format!("/old/--w-p--/{STEM}/r1/run-0/session.jsonl")).as_deref(),
            Some("r1/run-0/session")
        );
        // Named by the session's id (tintinweb), on Windows.
        assert_eq!(
            at(&format!(
                r"C:\s\--w-p--\{ROOT_ID}\2026-12-25T18-00-00-000Z_c.jsonl"
            ))
            .as_deref(),
            Some("2026-12-25T18-00-00-000Z_c")
        );
        // The root's file in a folder named by id: its stem names the session.
        assert_eq!(
            at(&format!(
                "/old/--w-p--/2026-12-25T17-27-14-897Z_{ROOT_ID}.jsonl"
            ))
            .as_deref(),
            Some("main")
        );
        // Not a session file, or outside the session.
        assert_eq!(at(&format!("/tmp/x/{ROOT_ID}/tasks/a.output")), None);
        assert_eq!(
            at("/old/--w-p--/2026-12-25T18-00-00-000Z_other.jsonl"),
            None
        );
    }

    fn head(parent: Option<&str>) -> String {
        let parent = parent.map_or(String::new(), |p| format!(",\"parentSession\":{p:?}"));
        format!(
            r#"{{"type":"session","version":3,"id":"child","timestamp":"2026-12-25T18:00:00.000Z","cwd":"/w/p"{parent}}}"#
        )
    }

    /// A file in a session's folder is an agent of that session, spawned by
    /// whoever its header names.
    #[test]
    fn an_agents_file_names_its_spawner() {
        let parent = |path: &str, named: Option<&str>| {
            let f = classify_head(Path::new(path), &head(named), SystemTime::UNIX_EPOCH).unwrap();
            assert_eq!(f.session, ROOT_ID);
            match f.role {
                FileRole::Agent { parent } => parent,
                r => panic!("{r:?}"),
            }
        };
        let child = format!("/h/--w-p--/{STEM}/r2/run-0/session.jsonl");
        // pi-subagents: the spawner's file, the root's or another agent's.
        assert_eq!(
            parent(&child, Some(&format!("/else/--w-p--/{STEM}.jsonl"))),
            "main"
        );
        assert_eq!(
            parent(
                &child,
                Some(&format!("/else/--w-p--/{STEM}/r1/run-0/session.jsonl"))
            ),
            "r1/run-0/session"
        );
        // gotgenes: the spawner's bare id, the root's or the folder above.
        let nested = format!(
            "/h/--w-p--/{STEM}/tasks/2026-12-25T18-00-00-000Z_c1/tasks/2026-12-25T18-01-00-000Z_c2.jsonl"
        );
        assert_eq!(parent(&nested, Some(ROOT_ID)), "main");
        assert_eq!(
            parent(&nested, Some("c1")),
            "tasks/2026-12-25T18-00-00-000Z_c1"
        );
        // Named by nothing, or by a file elsewhere: the main agent.
        assert_eq!(parent(&child, None), "main");
        assert_eq!(
            parent(&child, Some("/else/2026-12-25T18-00-00-000Z_x.jsonl")),
            "main"
        );
        // tintinweb: the folder is named by the session's id.
        let by_id = format!("/h/--w-p--/{ROOT_ID}/2026-12-25T18-00-00-000Z_c.jsonl");
        assert_eq!(
            parent(
                &by_id,
                Some(&format!(
                    "/else/--w-p--/2026-12-25T17-27-14-897Z_{ROOT_ID}.jsonl"
                ))
            ),
            "main"
        );
        assert_eq!(
            agent_of(Path::new(&by_id)).as_deref(),
            Some("2026-12-25T18-00-00-000Z_c")
        );
    }

    /// Nothing above a session directory zoe looks in is a session's folder,
    /// however it is named.
    #[test]
    fn the_walk_stops_at_a_session_directory() {
        let path = format!("/tmp/{ROOT_ID}/sessions/2026-12-25T18-00-00-000Z_b.jsonl");
        assert!(session_folder_below(Path::new(&path), &[]).is_some());
        let stops = [PathBuf::from(format!("/tmp/{ROOT_ID}/sessions"))];
        assert_eq!(session_folder_below(Path::new(&path), &stops), None);
    }

    /// From any file of a session: its root, and every file in the folders
    /// named after it.
    #[test]
    fn a_session_is_its_root_and_its_folders() {
        let dir = crate::provider::env::scratch("pi-related");
        let cwd = dir.join("--w-p--");
        let write = |rel: &str| {
            let p = cwd.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, head(None) + "\n").unwrap();
            p
        };
        let root = write(&format!("{STEM}.jsonl"));
        std::fs::write(
            &root,
            head(None).replace("\"child\"", &format!("{ROOT_ID:?}")) + "\n",
        )
        .unwrap();
        let fresh = write(&format!("{STEM}/r1/run-0/session.jsonl"));
        let fork = write(&format!("{STEM}/forks/r2/2026-12-25T18-00-00-000Z_f.jsonl"));
        let by_id = write(&format!("{ROOT_ID}/2026-12-25T18-00-00-000Z_t.jsonl"));
        let other = write("2026-12-25T19-00-00-000Z_other.jsonl");
        let mut want = vec![root.clone(), fresh.clone(), fork.clone(), by_id.clone()];
        want.sort();
        for from in [&root, &fresh, &by_id] {
            let f = session_file(from).unwrap();
            assert_eq!(f.session, ROOT_ID, "{from:?}");
            let mut got = related_paths(&f);
            got.sort();
            assert_eq!(got, want, "from {from:?}");
        }
        assert!(session_file(&other).is_some_and(|f| f.role == FileRole::Root));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Sessions in pi's folders and in a `--session-dir` are found; an id
    /// prefix finds a session by its name alone.
    #[test]
    fn sessions_are_found_in_both_layouts() {
        let dir = crate::provider::env::scratch("pi-layouts");
        let write = |rel: &str, id: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(
                &p,
                format!(
                    "{{\"type\":\"session\",\"version\":3,\"id\":\"{id}\",\"timestamp\":\"2026-12-25T17:27:14.897Z\",\"cwd\":\"/w/p\"}}\n"
                ),
            )
            .unwrap();
            p
        };
        let a = write("--w-p--/2026-12-25T17-27-14-897Z_aaaa.jsonl", "aaaa");
        let b = write("2026-12-25T18-00-00-000Z_bbbb.jsonl", "bbbb");
        let paths = paths_under(&dir, &Scope::ALL);
        assert_eq!(paths, vec![a.clone(), b.clone()]);
        assert_eq!(paths_under(&dir, &Scope::id("aa")), vec![a.clone()]);
        assert!(session_file(&a).is_some_and(|f| f.session == "aaaa"));
        assert!(session_file(&b).is_some_and(|f| f.session == "bbbb"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
