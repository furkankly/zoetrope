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
//! keep a file of their own for a spawned agent put it in a folder under its
//! session for that reason, out of pi's sight. So a file is a session's root
//! when it is not inside the folder of another session; whatever is, belongs
//! to that session.
//!
//! The file's first line, its header, names the session and its working
//! directory. Identity comes from there, never from the name.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::wire::{Header, parse_header};
use crate::provider::env::{Env, System, distinct};
use crate::provider::text;
use crate::provider::{FileRole, Provider, ReadMode, Scope, SessionFile};

/// The session directories to look in: the one pi would write to here, then
/// those listed in `ZOE_PI_SESSION_DIRS`, for sessions written under another
/// agent directory or `--session-dir`.
pub fn homes() -> Vec<PathBuf> {
    homes_in(&System)
}

fn homes_in(env: &impl Env) -> Vec<PathBuf> {
    distinct(
        session_dir_in(env)
            .into_iter()
            .chain(env.folders("ZOE_PI_SESSION_DIRS")),
    )
}

/// pi's session directory, found the way pi finds it: a non-empty
/// `PI_CODING_AGENT_SESSION_DIR`, else `sessions` in the agent directory, a
/// non-empty `PI_CODING_AGENT_DIR` or else `.pi/agent` in the home directory.
fn session_dir_in(env: &impl Env) -> Option<PathBuf> {
    if let Some(dir) = env.nonempty("PI_CODING_AGENT_SESSION_DIR") {
        return Some(expand_tilde(env, dir.into()));
    }
    let agent = match env.nonempty("PI_CODING_AGENT_DIR") {
        Some(dir) => expand_tilde(env, dir.into()),
        None => env.home()?.join(".pi").join("agent"),
    };
    Some(agent.join("sessions"))
}

/// A leading `~` as pi expands it in these two variables.
fn expand_tilde(env: &impl Env, path: PathBuf) -> PathBuf {
    match (path.strip_prefix("~"), env.home()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path,
    }
}

/// Whether a path is a session file's name: `.jsonl`.
fn is_session_file_name(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "jsonl")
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

/// The folder of a session that `path` sits inside, and that session's id:
/// a folder named for a session's file, `<ts>_<id>`. The outermost one, so
/// an agent's own agents belong to the session too. `None` for a file that
/// is in no session's folder. Stops at pi's folder for a working directory,
/// `--<cwd>--`: nothing above it is a session's.
pub fn session_folder(path: &Path) -> Option<(&Path, &str)> {
    let mut found = None;
    for dir in path.ancestors().skip(1) {
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            break;
        };
        if name.len() > 4 && name.starts_with("--") && name.ends_with("--") {
            break;
        }
        if let Some(id) = id_of_stem(name) {
            found = Some((dir, id));
        }
    }
    found
}

/// Read a file's header: its first line, when it is one.
pub fn read_header(path: &Path) -> Option<Header> {
    use std::io::BufRead;
    let mut first = String::new();
    text::reader(path).ok()?.read_line(&mut first).ok()?;
    parse_header(&first)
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

/// Every session file directly in each session directory or in a folder
/// under it. An id prefix keeps the files whose name ends in a matching id,
/// `since` those written since; a project scope cannot prune, the working
/// directory is inside the file.
pub fn all_paths(scope: &Scope) -> Vec<PathBuf> {
    homes()
        .iter()
        .flat_map(|dir| paths_under(dir, scope))
        .collect()
}

fn paths_under(dir: &Path, scope: &Scope) -> Vec<PathBuf> {
    let mut out = candidates_in(dir);
    if let Some(prefix) = &scope.id_prefix {
        out.retain(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .and_then(id_of_stem)
                .is_some_and(|id| id.starts_with(prefix.as_str()))
        });
    }
    if let Some(since) = scope.since {
        out.retain(|p| crate::provider::modified(p) >= since);
    }
    out
}

/// What a file is, by its header and where it sits.
pub fn session_file(path: &Path) -> Option<SessionFile> {
    if !is_session_file_name(path) {
        return None;
    }
    let header = read_header(path)?;
    classify(path, &header, crate::provider::modified(path))
}

/// [`session_file`] given the first line already read: the browser's way,
/// where the page reads the head and hands it over.
pub fn classify_head(path: &Path, head: &str, modified: SystemTime) -> Option<SessionFile> {
    if !is_session_file_name(path) {
        return None;
    }
    let first = head.lines().find(|l| !l.trim().is_empty())?;
    classify(path, &parse_header(first)?, modified)
}

fn classify(path: &Path, header: &Header, modified: SystemTime) -> Option<SessionFile> {
    let id = header.id.clone()?;
    // A file in another session's folder is that session's. Not read yet.
    if session_folder(path).is_some() {
        return None;
    }
    Some(SessionFile {
        provider: Provider::Pi,
        path: path.to_path_buf(),
        session: id,
        role: FileRole::Root,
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

/// Where the rest of a file's session can be. A session read so far is its
/// root file alone.
pub fn related_paths(_file: &SessionFile) -> Vec<PathBuf> {
    Vec::new()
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
    fn zoe_pi_session_dirs_adds_dirs_after_pis_own() {
        let home = Path::new("/home/me");
        let env = Fake::home(home).var("ZOE_PI_SESSION_DIRS", "/a/sessions");
        assert_eq!(
            homes_in(&env),
            vec![
                home.join(".pi/agent/sessions"),
                PathBuf::from("/a/sessions")
            ]
        );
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
