//! What discovery reads off the machine to know where the agents keep their
//! sessions: environment variables and the home directory. One seam, so each
//! provider's rule for its folders is a pure function of what comes through
//! it, and a test can hand it any machine it likes.

use std::ffi::OsString;
use std::path::PathBuf;

/// The machine as discovery sees it.
pub trait Env {
    fn var(&self, name: &str) -> Option<OsString>;
    /// The user's home directory.
    fn home(&self) -> Option<PathBuf>;

    /// A variable that is set and not empty. Claude Code and Codex both treat
    /// an empty value as unset.
    fn nonempty(&self, name: &str) -> Option<OsString> {
        self.var(name).filter(|v| !v.is_empty())
    }

    /// The folders a variable lists, separated as `PATH` is on this platform
    /// (`:`, or `;` on Windows). Empty entries are skipped.
    fn folders(&self, name: &str) -> Vec<PathBuf> {
        self.var(name)
            .map(|v| {
                std::env::split_paths(&v)
                    .filter(|p| !p.as_os_str().is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// `folders` without repeats, first occurrence kept: two spellings of one
/// folder (a symlink, a trailing separator) count once.
pub fn distinct(folders: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    folders
        .into_iter()
        .filter(|f| seen.insert(std::fs::canonicalize(f).unwrap_or_else(|_| f.clone())))
        .collect()
}

/// The machine zoe runs on.
pub struct System;

impl Env for System {
    fn var(&self, name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }

    fn home(&self) -> Option<PathBuf> {
        #[allow(deprecated)]
        std::env::home_dir()
            .filter(|h| !h.as_os_str().is_empty())
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|h| !h.is_empty())
                    .map(PathBuf::from)
            })
    }
}

#[cfg(test)]
pub use fake::{Fake, scratch};

#[cfg(test)]
mod fake {
    use super::*;
    use std::collections::HashMap;

    /// A machine made up by a test.
    #[derive(Default)]
    pub struct Fake {
        vars: HashMap<String, OsString>,
        home: Option<PathBuf>,
    }

    impl Fake {
        pub fn home(home: impl Into<PathBuf>) -> Fake {
            Fake {
                home: Some(home.into()),
                ..Fake::default()
            }
        }

        pub fn var(mut self, name: &str, value: impl Into<OsString>) -> Fake {
            self.vars.insert(name.to_string(), value.into());
            self
        }
    }

    impl Env for Fake {
        fn var(&self, name: &str) -> Option<OsString> {
            self.vars.get(name).cloned()
        }

        fn home(&self) -> Option<PathBuf> {
            self.home.clone()
        }
    }

    /// A fresh, empty directory for one test.
    pub fn scratch(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "zoetrope-{name}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
