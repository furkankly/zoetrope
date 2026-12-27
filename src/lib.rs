// The mark, in the docs.rs sidebar and its tab. Absolute URLs because rustdoc
// does not copy local files into the generated output — docs.rs would serve a
// dead link to a path that only exists in this checkout.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/icon.svg",
    html_favicon_url = "https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/icon.svg"
)]
// The README is the crate's front page on docs.rs as well as on crates.io: this
// is an application, so what a reader needs first is what zoetrope does, not the
// module list. Its images use absolute URLs for the same reason the logo above
// does. What follows is the part that only concerns someone depending on the
// library rather than running the binary.
#![doc = include_str!("../README.md")]
//!
//! ## The library
//!
//! The portable core behind both the native frontend
//! (the `zoe` terminal app, `src/main.rs`) and the browser frontend (the
//! `zoetrope-web` crate at `web/wasm/`, which depends on this one with default
//! features off).
//!
//! What it offers: the [`fact`] vocabulary every transcript format is reduced
//! to; the [`provider`]s that do the reducing and find sessions on disk; the
//! session model, its metadata and its text report in [`state`]; and
//! `tailer::read_session`, which reads a whole session and folds it. The
//! languages ([`i18n`]) and themes ([`theme`]) are named here too. Reading from
//! disk is native-only, behind the `native` feature (on by default).
//!
//! The rest is the frontends' plumbing: the app state, the rendering, the live
//! tailer and the terminal loop. It is public because the `zoe` binary and the
//! browser crate are separate crates that link this one, and hidden from these
//! docs: it may change shape in any release.
//!
//! [`examples/facts.rs`](https://github.com/furkankly/zoetrope/blob/main/examples/facts.rs)
//! reads a session both ways: folded into the model, and as the facts its
//! main file states.

pub mod fact;
pub mod i18n;
pub mod provider;
pub mod state;
pub mod tailer;
pub mod theme;
#[doc(hidden)]
pub mod ui;

// The native frontend: terminal loop, crossterm input, the demo autopilot.
#[cfg(feature = "native")]
#[doc(hidden)]
pub mod autopilot;
#[cfg(feature = "native")]
mod handler;
#[cfg(feature = "native")]
#[doc(hidden)]
pub mod tui;
