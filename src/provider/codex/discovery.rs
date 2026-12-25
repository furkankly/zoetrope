//! Where Codex keeps its sessions on disk, and how to tell what a rollout is.
//!
//! Every thread, root or spawned, is one file:
//! `~/.codex/sessions/YYYY/MM/DD/rollout-<timestamp>-<thread-id>.jsonl`.
//! Nothing in the path says which session a file belongs to; that is the
//! file's first line, its own `session_meta`, which carries the thread id, the
//! root's id, and for a child the parent's. A child rollout also carries a
//! second `session_meta` further down: its parent's, replayed. Only the first
//! identifies the file.
//!
//! Children of one session land in the root's date directory or a later one,
//! never earlier, which is what bounds the search for a session's files.
//!
//! Rewinding a thread to an earlier prompt (Esc-Esc in the TUI, or the app
//! server's `thread/revert`, since 0.148) leaves the thread's file untouched
//! and continues in a new one, named for the thread and a rollout id of its
//! own: `rollout-<timestamp>-<thread-id>_<rollout-id>.jsonl`, in the day
//! directory of the rewind. Its first line is the thread's `session_meta`
//! again, and its `history_base` points at where the kept history ends in
//! the file before. zoe reads every file of the thread in full, so the turns
//! the rewind abandoned stay on the timeline, in the order they happened, as
//! a Claude Code rewind does in its one file. The first file stays the root;
//! a later one is a [`Continuation`](FileRole::Continuation). The name is
//! what tells them apart: a rewind before the first turn writes no
//! `history_base`, and a fork writes one in a file named like a root.
//!
//! A rollout untouched for a week may be compressed in place, behind Codex's
//! `local_thread_store_compression` feature: `<name>.jsonl` becomes
//! `<name>.jsonl.zst`, the same text as zstd, with the same modification time.
//! Codex makes it plain again before appending, so for a moment both can
//! exist; then the plain one is the rollout, as Codex reads it. Decoding is
//! beneath the provider ([`text`](crate::provider::text)); here a compressed
//! rollout is only a second spelling of the name.

use std::path::{Path, PathBuf};

use super::wire::{Payload, SessionMeta, parse_line};
use crate::provider::env::{Env, System, distinct};
use crate::provider::text;

/// The Codex homes to look in: the one Codex would use here, then those
/// listed in `ZOE_CODEX_HOMES`, for sessions started with another `CODEX_HOME`.
pub fn homes() -> Vec<PathBuf> {
    homes_in(&System)
}

fn homes_in(env: &impl Env) -> Vec<PathBuf> {
    distinct(
        home_in(env)
            .into_iter()
            .chain(env.folders("ZOE_CODEX_HOMES")),
    )
}

/// The Codex home, found the way Codex finds it: a non-empty `CODEX_HOME`,
/// else `.codex` in the home directory. Not `$HOME`: Windows does not set it.
fn home_in(env: &impl Env) -> Option<PathBuf> {
    env.nonempty("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(env.home()?.join(".codex")))
}

/// The sessions root under a Codex home.
pub fn sessions_dir(home: &Path) -> PathBuf {
    home.join("sessions")
}

/// Where Codex moves an archived thread under a Codex home, its spawned
/// threads with it: one flat directory of rollouts.
const ARCHIVED: &str = "archived_sessions";

/// Whether a rollout sits in a Codex home's archive.
fn is_archived(rollout: &Path) -> bool {
    rollout
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == ARCHIVED)
}

/// Every rollout file directly in `dir`, in path order: one per rollout, the
/// plain file when a compressed one of the same name is beside it.
fn rollouts_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_rollout_file(p))
        .collect();
    files.sort();
    let all: std::collections::HashSet<PathBuf> = files.iter().cloned().collect();
    files.retain(|p| text::plain_sibling(p).is_none_or(|plain| !all.contains(&plain)));
    files
}

/// A rollout file's name without `.jsonl` or `.jsonl.zst`, if it is shaped
/// like one.
fn rollout_stem(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    let stem = name.strip_suffix(".zst").unwrap_or(name);
    stem.strip_suffix(".jsonl")
        .filter(|s| s.starts_with("rollout-"))
}

/// The ids a rollout name ends in: the thread's, then the rollout's when the
/// file is a rewound thread's continuation (`<thread>_<rollout>`).
fn rollout_ids(path: &Path) -> Option<(&str, Option<&str>)> {
    // rollout-2026-08-26T18-30-09-<uuid>[_<uuid>]
    let ids = rollout_stem(path)?.strip_prefix("rollout-")?.get(20..)?;
    let (thread, rollout) = match ids.split_once('_') {
        Some((t, r)) => (t, Some(r)),
        None => (ids, None),
    };
    let uuid = |s: &str| s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    (uuid(thread) && rollout.is_none_or(uuid)).then_some((thread, rollout.filter(|r| *r != thread)))
}

/// Whether a path is shaped like a rollout file, plain or compressed. Shape
/// only; the first line decides what it is.
pub fn is_rollout_file(path: &Path) -> bool {
    rollout_stem(path).is_some()
}

/// The thread id a rollout file name ends in, if it is shaped like one.
/// Cheaper than reading the file; the file's meta is the truth.
pub fn thread_id_from_path(path: &Path) -> Option<String> {
    rollout_ids(path).map(|(thread, _)| thread.to_string())
}

/// Whether a rollout name carries a rollout id of its own: a rewound
/// thread's later file.
fn is_continuation_name(path: &Path) -> bool {
    rollout_ids(path).is_some_and(|(_, rollout)| rollout.is_some())
}

/// Read a rollout's own `session_meta`: the first line, when it is one.
pub fn read_meta(path: &Path) -> Option<SessionMeta> {
    use std::io::BufRead;
    let mut first = String::new();
    text::reader(path).ok()?.read_line(&mut first).ok()?;
    match parse_line(&first)?.payload {
        Payload::SessionMeta(m) => Some(*m),
        _ => None,
    }
}

/// Every rollout file under `sessions`, in path order. Walks the
/// `YYYY/MM/DD` tree and nothing else.
pub fn all_rollouts(sessions: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut days = Vec::new();
    walk_days(sessions, 0, &mut days);
    days.sort();
    for day in days {
        out.extend(rollouts_in(&day));
    }
    out
}

/// The day directories at depth three (`YYYY/MM/DD`) under `root`.
fn walk_days(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if depth == 2 {
            out.push(path);
        } else {
            walk_days(&path, depth + 1, out);
        }
    }
}

/// The day directory a rollout sits in.
pub fn day_of(rollout: &Path) -> Option<&Path> {
    rollout.parent()
}

/// Rollout files in `root`'s day and every later day under the same
/// sessions tree: where that session's children can be.
pub fn rollouts_from(root: &Path) -> Vec<PathBuf> {
    let Some(day) = day_of(root) else {
        return Vec::new();
    };
    // sessions/YYYY/MM/DD → sessions
    let Some(sessions) = day.ancestors().nth(3) else {
        return Vec::new();
    };
    all_rollouts(sessions)
        .into_iter()
        .filter(|p| day_of(p).is_some_and(|d| d >= day))
        .collect()
}

// ---------------------------------------------------------------------------
// The provider primitives (see `provider/mod.rs` and docs/DISCOVERY.md)
// ---------------------------------------------------------------------------

use std::time::SystemTime;

use crate::provider::{FileRole, Provider, ReadMode, Scope, SessionFile};

/// Every rollout under each Codex home's `sessions/` and `archived_sessions/`,
/// root and child alike. A scope with `since` prunes whole day directories
/// before it; a project scope cannot prune, since the project is inside the
/// file.
pub fn all_paths(scope: &Scope) -> Vec<PathBuf> {
    homes()
        .iter()
        .flat_map(|home| paths_under(home, scope))
        .collect()
}

fn paths_under(home: &Path, scope: &Scope) -> Vec<PathBuf> {
    let mut out = all_rollouts(&sessions_dir(home));
    out.extend(rollouts_in(&home.join(ARCHIVED)));
    if let Some(since) = scope.since {
        let day_floor = day_dir_floor(since);
        out.retain(|p| {
            is_archived(p) || day_of(p).and_then(day_key).is_none_or(|d| d >= day_floor)
        });
    }
    // A rollout's name ends in its thread id, and a session's id is its
    // root's thread id: the root can be found by name without reading. The
    // children, whose names carry their own ids, are found from the root.
    if let Some(prefix) = &scope.id_prefix {
        out.retain(|p| thread_id_from_path(p).is_some_and(|id| id.starts_with(prefix.as_str())));
    }
    out
}

/// `(year, month, day)` of a `YYYY/MM/DD` day directory.
fn day_key(day: &Path) -> Option<(u32, u32, u32)> {
    let mut parts = day
        .iter()
        .rev()
        .take(3)
        .map(|s| s.to_str()?.parse::<u32>().ok());
    let d = parts.next()??;
    let m = parts.next()??;
    let y = parts.next()??;
    Some((y, m, d))
}

/// The day directory a time falls in. Codex names the directories by the
/// local date (a rollout written at 16:25 local sits under that local day,
/// and its file name carries the same local time), so the floor is local too.
fn day_dir_floor(t: SystemTime) -> (u32, u32, u32) {
    use chrono::Datelike;
    let dt: chrono::DateTime<chrono::Local> = t.into();
    (dt.year() as u32, dt.month(), dt.day())
}

/// What a rollout is, by its own first line.
pub fn session_file(path: &Path) -> Option<SessionFile> {
    if !is_rollout_file(path) {
        return None;
    }
    let meta = read_meta(path)?;
    from_meta(path, &meta, crate::provider::modified(path))
}

/// [`session_file`] given the first line already parsed: the browser's way,
/// where the page reads the head and hands it over.
pub fn classify_head(path: &Path, head: &str, modified: SystemTime) -> Option<SessionFile> {
    let first = head.lines().find(|l| !l.trim().is_empty())?;
    match parse_line(first)?.payload {
        Payload::SessionMeta(meta) => from_meta(path, &meta, modified),
        _ => None,
    }
}

fn from_meta(path: &Path, meta: &SessionMeta, modified: SystemTime) -> Option<SessionFile> {
    let id = meta.id.clone()?;
    let (session, role) = if meta.is_root() {
        // A rewound root's later file is the root's transcript continued. A
        // rewound child's needs nothing: it is the same agent's file either way.
        let role = if is_continuation_name(path) {
            FileRole::Continuation
        } else {
            FileRole::Root
        };
        (id, role)
    } else {
        let session = meta
            .session_id
            .clone()
            .or_else(|| meta.parent().map(str::to_owned))?;
        let parent = meta
            .parent()
            .map(str::to_owned)
            .unwrap_or_else(|| session.clone());
        (session, FileRole::Agent { parent })
    };
    Some(SessionFile {
        provider: Provider::Codex,
        path: path.to_path_buf(),
        session,
        role,
        read: ReadMode::Tail,
        project_key: meta.cwd.clone().unwrap_or_default(),
        modified,
    })
}

/// The store a rollout is in: its home's archive, or the `sessions/` above its
/// `YYYY/MM/DD`.
pub fn store_of(rollout: &Path) -> PathBuf {
    let Some(dir) = rollout.parent() else {
        return PathBuf::new();
    };
    let store = if is_archived(rollout) {
        dir
    } else {
        dir.ancestors().nth(3).unwrap_or(dir)
    };
    store.to_path_buf()
}

/// Where the rest of a file's session is. From a root: rollouts between its
/// day and the day of its thread's last write, in the root or a continuation
/// of it, since a child is spawned while the thread runs and the thread
/// writes after every spawn. From a child: every
/// rollout in the tree, since the root may be in an earlier day. From an
/// archived rollout: the rest of the archive, where its session was moved.
/// A continuation searches like a child: its root is in an earlier day or
/// the same one.
pub fn related_paths(file: &SessionFile) -> Vec<PathBuf> {
    let paths = match file.role {
        _ if is_archived(&file.path) => file.path.parent().map(rollouts_in).unwrap_or_default(),
        FileRole::Root => {
            let candidates = rollouts_from(&file.path);
            // A rewound thread writes on in its continuations and never in
            // the root again: the thread's last write is the latest of them.
            let thread = thread_id_from_path(&file.path);
            let last = candidates
                .iter()
                .filter(|p| is_continuation_name(p) && thread_id_from_path(p) == thread)
                .map(|p| crate::provider::modified(p))
                .fold(file.modified, std::cmp::max);
            let last = day_dir_floor(last);
            candidates
                .into_iter()
                .filter(|p| day_of(p).and_then(day_key).is_none_or(|d| d <= last))
                .collect()
        }
        _ => file
            .path
            .parent()
            .and_then(|day| day.ancestors().nth(3))
            .map(all_rollouts)
            .unwrap_or_default(),
    };
    paths.into_iter().filter(|p| *p != file.path).collect()
}

/// Codex records the working directory as it is.
pub fn project_key(cwd: &Path) -> String {
    cwd.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A root's children are looked for only up to the day of its last
    /// write: a child is spawned while the root runs, and the root writes
    /// after every spawn.
    #[test]
    fn related_paths_stop_at_the_roots_last_write() {
        let Some(dir) = crate::provider::harness::fixture_dir("codex") else {
            return;
        };
        let day = dir.join("desktop-0.150.0/2026/08/26");
        let root_path = std::fs::read_dir(&day)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| read_meta(p).is_some_and(|m| m.is_root()))
            .unwrap();
        let mut root = session_file(&root_path).unwrap();
        // Last written on its own day: the day's other rollouts are candidates.
        root.modified = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_787_760_000);
        let near = related_paths(&root);
        assert_eq!(near.len(), 6, "the six children share the root's day");
        assert!(near.iter().all(|p| p.parent() == Some(day.as_path())));
        // Last written before its own day (impossible, but the bound is the
        // point): nothing after that day is looked at.
        root.modified = std::time::UNIX_EPOCH;
        assert!(related_paths(&root).is_empty());
    }

    #[test]
    fn home_is_codex_home_else_dot_codex() {
        use crate::provider::env::Fake;
        let home = Path::new("/home/me");
        assert_eq!(home_in(&Fake::home(home)), Some(home.join(".codex")));
        assert_eq!(
            home_in(&Fake::home(home).var("CODEX_HOME", "/srv/codex")),
            Some(PathBuf::from("/srv/codex"))
        );
        // Empty is unset, as Codex reads it.
        assert_eq!(
            home_in(&Fake::home(home).var("CODEX_HOME", "")),
            Some(home.join(".codex"))
        );
    }

    /// Archiving moves a session's rollouts, root and children, into one flat
    /// directory: they are found there, and found from each other.
    #[test]
    fn archived_sessions_are_found_and_hold_together() {
        let Some(dir) = crate::provider::harness::fixture_dir("codex") else {
            return;
        };
        let day = dir.join("desktop-0.150.0/2026/08/26");
        let home = crate::provider::env::scratch("codex-archive");
        std::fs::create_dir_all(home.join(ARCHIVED)).unwrap();
        for rollout in rollouts_in(&day) {
            let to = home.join(ARCHIVED).join(rollout.file_name().unwrap());
            std::fs::copy(&rollout, to).unwrap();
        }
        let found = paths_under(&home, &Scope::ALL);
        assert_eq!(found.len(), 7);
        let root = found
            .iter()
            .filter_map(|p| session_file(p))
            .find(|f| f.role == FileRole::Root)
            .unwrap();
        assert_eq!(related_paths(&root).len(), 6);
        let since = Scope::ALL.since(std::time::SystemTime::now());
        assert_eq!(
            paths_under(&home, &since).len(),
            7,
            "the archive has no days"
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn zoe_codex_homes_adds_homes_after_codexs_own() {
        use crate::provider::env::Fake;
        let listed = std::env::join_paths(["/srv/a", "", "/home/me/.codex", "/srv/b"]);
        let env = Fake::home("/home/me").var("ZOE_CODEX_HOMES", listed.unwrap());
        let homes: Vec<PathBuf> = ["/home/me/.codex", "/srv/a", "/srv/b"]
            .iter()
            .map(PathBuf::from)
            .collect();
        assert_eq!(homes_in(&env), homes);
    }

    #[test]
    fn thread_id_is_the_tail_of_the_stem() {
        let p = Path::new(
            "/x/sessions/2026/08/26/rollout-2026-08-26T18-30-09-01a03eb1-6b82-78e3-87e0-2578e88e80cf.jsonl",
        );
        assert!(is_rollout_file(p));
        assert_eq!(
            thread_id_from_path(p).as_deref(),
            Some("01a03eb1-6b82-78e3-87e0-2578e88e80cf")
        );
        assert!(!is_rollout_file(Path::new("/x/notes.jsonl")));
        assert_eq!(
            thread_id_from_path(Path::new("/x/rollout-short.jsonl")),
            None
        );
        // Compressed, the same rollout by the same id.
        let zst = p.with_extension("jsonl.zst");
        assert!(is_rollout_file(&zst));
        assert_eq!(thread_id_from_path(&zst), thread_id_from_path(p));
        // Codex's own temporary files are not rollouts.
        assert!(!is_rollout_file(Path::new(
            "/x/rollout-compress-locked-a1b2.tmp"
        )));
        assert!(!is_rollout_file(Path::new("/x/rollout-x.jsonl.zst.tmp")));
        // A rewound thread's later file: the thread's id, then the rollout's.
        let cont = Path::new(
            "/x/rollout-2026-12-25T19-15-57-01a2adfc-ad65-7900-92e8-26136f99cdbe_01a2adfc-d343-7f73-85fe-35ac9d3a2703.jsonl",
        );
        assert!(is_rollout_file(cont));
        assert_eq!(
            thread_id_from_path(cont).as_deref(),
            Some("01a2adfc-ad65-7900-92e8-26136f99cdbe")
        );
        assert!(is_continuation_name(cont));
        assert!(is_continuation_name(&cont.with_extension("jsonl.zst")));
        assert!(!is_continuation_name(p));
        // A second part that is not an id is not a rollout name.
        assert_eq!(
            thread_id_from_path(Path::new(
                "/x/rollout-2026-12-25T19-15-57-01a2adfc-ad65-7900-92e8-26136f99cdbe_copy.jsonl"
            )),
            None
        );
    }

    /// A rewound thread is one session over all its files: the first is the
    /// root, each later one a continuation of it, wherever its day is. An id
    /// lookup finds them all by name.
    #[test]
    fn a_rewound_thread_is_one_session_over_its_files() {
        const THREAD: &str = "01a2adfc-ad65-7900-92e8-26136f99cdbe";
        let home = crate::provider::env::scratch("codex-rewound");
        let meta = |base: Option<(&str, u64)>| {
            let base = base.map_or(String::new(), |(of, end)| {
                format!(r#","history_base":{{"thread_id":"{of}","end_ordinal_exclusive":{end},"end_byte_offset":1}}"#)
            });
            format!(
                r#"{{"timestamp":"2026-12-25T16:15:48Z","ordinal":0,"type":"session_meta","payload":{{"id":"{THREAD}","session_id":"{THREAD}","cwd":"/w","thread_source":"user"{base}}}}}"#
            ) + "\n"
        };
        let first = home.join(format!(
            "sessions/2026/12/24/rollout-2026-12-24T23-59-00-{THREAD}.jsonl"
        ));
        let r1 = "01a2adfc-d343-7f73-85fe-35ac9d3a2703";
        let r2 = "01a2adfc-e7a0-7e01-bfff-f807b061ee0a";
        let second = home.join(format!(
            "sessions/2026/12/25/rollout-2026-12-25T19-15-57-{THREAD}_{r1}.jsonl"
        ));
        let third = home.join(format!(
            "sessions/2026/12/25/rollout-2026-12-25T19-16-02-{THREAD}_{r2}.jsonl"
        ));
        for (path, text) in [
            (&first, meta(None)),
            (&second, meta(Some((THREAD, 23)))),
            (&third, meta(Some((r1, 40)))),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        // Dated as a rewind the next day leaves them: the first file is
        // never written again, so its last write is on its own day.
        let at = |d: u32, h: u32| {
            use chrono::TimeZone;
            let t = chrono::Local
                .with_ymd_and_hms(2026, 12, d, h, 0, 0)
                .unwrap();
            std::time::SystemTime::from(t)
        };
        for (path, t) in [
            (&first, at(24, 23)),
            (&second, at(25, 19)),
            (&third, at(25, 20)),
        ] {
            let f = std::fs::File::options().write(true).open(path).unwrap();
            f.set_modified(t).unwrap();
        }
        assert_eq!(session_file(&first).unwrap().role, FileRole::Root);
        for later in [&second, &third] {
            let f = session_file(later).unwrap();
            assert_eq!(f.role, FileRole::Continuation);
            assert_eq!(f.session, THREAD);
        }
        // Opened from any of its files, the session is the root plus both.
        for from in [&first, &second, &third] {
            let session =
                crate::provider::open(&crate::provider::Target::Path(from.clone()), None).unwrap();
            assert_eq!(session.root.path, first);
            let mut later: Vec<_> = session.files.iter().map(|f| f.path.clone()).collect();
            later.sort();
            assert_eq!(later, vec![second.clone(), third.clone()]);
        }
        let by_id = paths_under(&home, &Scope::id("01a2adfc-ad65"));
        assert_eq!(by_id.len(), 3);
        std::fs::remove_dir_all(&home).unwrap();
    }

    /// A rollout made plain again while its compressed copy is still there
    /// (Codex publishes the one, then removes the other) is one rollout: the
    /// plain one, as Codex reads it. A compressed rollout alone is found, and
    /// opens its session like a plain one.
    #[test]
    fn a_plain_rollout_hides_its_compressed_copy() {
        let Some(dir) = crate::provider::harness::fixture_dir("codex") else {
            return;
        };
        let day = dir.join("cli-0.153.4/2026/09/07");
        let home = crate::provider::env::scratch("codex-siblings");
        let copy = home.join("sessions/2026/09/07");
        std::fs::create_dir_all(&copy).unwrap();
        let plain = rollouts_in(&day);
        for rollout in &plain {
            let bytes = std::fs::read(rollout).unwrap();
            let to = copy.join(rollout.file_name().unwrap());
            std::fs::write(to.with_extension("jsonl.zst"), text::compress(&bytes)).unwrap();
        }
        // Every rollout compressed: all found, and the root's session whole.
        let found = rollouts_in(&copy);
        assert_eq!(found.len(), plain.len());
        assert!(found.iter().all(|p| text::plain_sibling(p).is_some()));
        let root = found
            .iter()
            .filter_map(|p| session_file(p))
            .find(|f| f.role == FileRole::Root)
            .unwrap();
        let session =
            crate::provider::open(&crate::provider::Target::Path(root.path), None).unwrap();
        assert_eq!(session.files.len(), plain.len() - 1);
        // One made plain again beside its compressed copy: the plain one counts.
        std::fs::copy(&plain[1], copy.join(plain[1].file_name().unwrap())).unwrap();
        let found = rollouts_in(&copy);
        assert_eq!(found.len(), plain.len());
        assert!(found.contains(&copy.join(plain[1].file_name().unwrap())));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
