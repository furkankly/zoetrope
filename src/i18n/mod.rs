//! The words the terminal UI shows, one table per language.
//!
//! [`Strs`] holds every word the UI draws. Each language is one `const` of it, so
//! a language missing a word does not compile. A word that carries values (a
//! count, a tool name, a time) is a function, so the compiler also checks what
//! each language does with them, and a language that needs plural forms says so
//! in its own function.
//!
//! What stays out of the table, on purpose:
//! - Spacing and alignment. Padding, gutters and column widths are computed
//!   where the text is drawn, from the display width of the words; a translator
//!   never moves a column.
//! - Keys and glyphs (`q`, `esc`, `●`, `⏱`), where the words around them do not
//!   depend on word order. A phrase whose order differs by language (`? or esc
//!   to close`) keeps its keys inside, so a translation can reorder them.
//! - The CLI. `zoe inspect`, errors and `--help` stay English, as do the docs.
//! - What the session holds: prompts, descriptions, tool names and summaries are
//!   the session's own words.
//!
//! Adding a language: a variant on [`Locale`], a file beside `zh_hans.rs` with a
//! glossary at its top, and an arm in [`Locale::strs`].

mod en;
mod zh_hans;

/// The languages the UI speaks. English is the default and the fallback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Locale {
    #[default]
    En,
    /// Simplified Chinese. Every `zh` tag maps here, Traditional included,
    /// until a Traditional table exists: Simplified reads closer than English.
    ZhHans,
}

impl Locale {
    /// Every language, in the order `L` cycles through them.
    pub const ALL: &'static [Locale] = &[Locale::En, Locale::ZhHans];

    /// The table of words for this language.
    pub fn strs(self) -> &'static Strs {
        match self {
            Locale::En => &en::EN,
            Locale::ZhHans => &zh_hans::ZH_HANS,
        }
    }

    /// The language's name in itself, which is how a language picker reads to
    /// someone who can't read the current one.
    pub fn native_name(self) -> &'static str {
        match self {
            Locale::En => "English",
            Locale::ZhHans => "简体中文",
        }
    }

    /// The language's BCP 47 tag, as `<html lang>` takes it. [`Locale::from_tag`]
    /// reads it back.
    pub fn tag(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::ZhHans => "zh-CN",
        }
    }

    /// The next language in the `L` cycle.
    pub fn next(self) -> Locale {
        let i = Self::ALL.iter().position(|&l| l == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Read a language tag: `en`, `zh`, `zh-CN`, a POSIX locale such as
    /// `zh_CN.UTF-8`, or a browser's `zh-Hans-CN`. Only the primary subtag
    /// counts. `None` for a language without a table, and for `C` and `POSIX`.
    pub fn from_tag(tag: &str) -> Option<Locale> {
        let primary = tag.split(['-', '_', '.', '@']).next()?.trim();
        match primary.to_ascii_lowercase().as_str() {
            "en" => Some(Locale::En),
            "zh" => Some(Locale::ZhHans),
            _ => None,
        }
    }

    /// The language from the environment: `ZOE_LANG` when it names a language
    /// zoe has, else the system's, decided the way POSIX decides which locale
    /// messages use: the first of `LC_ALL`, `LC_MESSAGES`, `LANG` that is set
    /// wins, even when it names a language zoe doesn't have (then English).
    pub fn from_env() -> Locale {
        Self::from_vars(|key| std::env::var(key).ok())
    }

    fn from_vars(var: impl Fn(&str) -> Option<String>) -> Locale {
        let set = |key: &str| var(key).filter(|v| !v.trim().is_empty());
        if let Some(chosen) = set("ZOE_LANG").and_then(|v| Self::from_tag(&v)) {
            return chosen;
        }
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(set)
            .and_then(|v| Self::from_tag(&v))
            .unwrap_or_default()
    }
}

/// Declares [`Strs`]: the plain words, then the words that carry values. The
/// plain words are also listed by name, so a test can compare each language's
/// against English.
macro_rules! strs {
    (
        words { $( $(#[$wm:meta])* $word:ident, )* }
        with_values { $( $(#[$fm:meta])* $func:ident: $ty:ty, )* }
    ) => {
        /// Every word the terminal UI draws, in one language.
        #[non_exhaustive]
        pub struct Strs {
            $( $(#[$wm])* pub $word: &'static str, )*
            $( $(#[$fm])* pub $func: $ty, )*
        }

        impl Strs {
            /// The plain words, by field name.
            #[cfg(test)]
            pub(crate) fn words(&self) -> Vec<(&'static str, &'static str)> {
                vec![ $( (stringify!($word), self.$word), )* ]
            }
        }
    };
}

strs! {
    words {
        /// An interactive agent with recent entries: we know it's there, not
        /// that a task is executing.
        status_active,
        /// A spawned agent whose task hasn't finished.
        status_running,
        status_idle,
        status_done,
        status_failed,
        status_stopped,

        /// A card's title when the session gives the agent no type.
        kind_main,
        kind_subagent,
        kind_group,

        /// The status bar's transport badge. English shouts these.
        badge_live,
        badge_play,
        badge_pause,
        badge_past,
        badge_idle,
        /// The same states, as the timeline's tag beside the clock.
        tag_live,
        tag_play,
        tag_paused,
        tag_history,
        tag_end,
        /// `chrono` format of the timeline's clock.
        clock_format,

        /// The status bar's title when the session has neither a title nor a
        /// first prompt.
        untitled,
        camera_overview,
        camera_follow,
        /// Status-bar hints, after their key: `q quit`, `? help`, `space pause`.
        hint_quit,
        hint_help,
        hint_pause,

        /// The help dialog's title, after `zoetrope — `.
        help_title,
        help_close,
        sec_camera,
        sec_layout,
        sec_navigate,
        sec_viewport,
        sec_panel,
        sec_timeline,
        sec_pacing,
        sec_info,
        sec_replay,
        sec_language,
        sec_theme,
        sec_quit,
        sec_status,
        help_camera,
        help_layout,
        help_navigate,
        help_viewport,
        help_panel,
        /// The second panel line: resizing and hiding it.
        help_panel_size,
        /// The timeline row, before and after the `◆` it draws in colour.
        help_timeline_a,
        help_timeline_b,
        help_pacing,
        help_info,
        help_replay,
        /// After `L`, which then lists the languages by their own names.
        help_language,
        /// After `t`, which then lists the themes by name.
        help_theme,
        theme_dark,
        theme_light,
        theme_terminal,
        /// The theme `NO_COLOR` gives, off `t`'s round.
        theme_plain,
        /// How to quit in a browser, where `q` can't close the tab.
        help_quit_web,
        help_edges,

        /// The session dialog.
        info_title,
        info_close,
        info_row_title,
        info_row_count,

        /// The detail panel.
        panel_tail,
        panel_no_detail,
        panel_triggered_by,
        panel_prompt,
        panel_thought,
        panel_tool_calls,
        panel_no_tool_calls,
        /// The unit after a token count, on cards and the panel.
        tok,
    }
    with_values {
        /// The status bar's counts: agents, tools.
        counts: fn(usize, usize) -> String,
        /// A card's tool count when it has no last tool to show.
        card_tools: fn(usize) -> String,
        /// The panel's counts: tools, then the token count (before `tok`).
        panel_counts: fn(usize, u64) -> String,
        /// How long an agent ran, in seconds.
        duration: fn(i64) -> String,
        /// When an agent started, given as a clock time.
        started: fn(&str) -> String,
        /// A spawn call with no summary, by its tool's name.
        log_spawned: fn(&str) -> String,
        /// A failed tool call: its name, and its summary when it has one.
        log_failed: fn(&str, Option<&str>) -> String,
        /// A label the session states for its dialog (`mode`, `cwd`, a count's
        /// noun such as `file edits`), in this language. `None` shows it as
        /// stated, which is also what happens to a label a provider adds later.
        session_label: fn(&str) -> Option<&'static str>,
    }
}

impl Strs {
    /// The status word: interactive agents say "active", spawned ones "running".
    pub fn status_word(
        &self,
        status: crate::state::session::AgentStatus,
        interactive: bool,
    ) -> &'static str {
        use crate::state::session::AgentStatus;
        match status {
            AgentStatus::Running if interactive => self.status_active,
            AgentStatus::Running => self.status_running,
            AgentStatus::Idle => self.status_idle,
            AgentStatus::Done => self.status_done,
            AgentStatus::Failed => self.status_failed,
            AgentStatus::Stopped => self.status_stopped,
        }
    }

    /// A card's title when the session gives the agent no type.
    pub fn kind_label(&self, kind: crate::fact::AgentKind) -> &'static str {
        use crate::fact::AgentKind;
        match kind {
            AgentKind::Main => self.kind_main,
            AgentKind::Subagent => self.kind_subagent,
            AgentKind::Group => self.kind_group,
        }
    }

    /// A session label in this language, or as stated.
    pub fn session_label<'a>(&self, label: &'a str) -> &'a str {
        (self.session_label)(label).unwrap_or(label)
    }
}

/// The labels providers state for the session dialog today. Not a contract:
/// a label missing here just shows as stated. It's what the tests hold every
/// language's `session_label` to.
#[cfg(test)]
pub(crate) const SESSION_LABELS: &[&str] = &[
    "mode",
    "permission",
    "last prompt",
    "app",
    "version",
    "cwd",
    "queued",
    "file edits",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            set.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn reads_tags_from_posix_and_browsers() {
        for tag in [
            "zh",
            "zh-CN",
            "zh_CN.UTF-8",
            "zh-Hans-CN",
            "ZH_tw",
            "zh_CN@pinyin",
        ] {
            assert_eq!(Locale::from_tag(tag), Some(Locale::ZhHans), "{tag}");
        }
        for tag in ["en", "en_US.UTF-8", "en-GB"] {
            assert_eq!(Locale::from_tag(tag), Some(Locale::En), "{tag}");
        }
        for tag in ["C", "C.UTF-8", "POSIX", "fr_FR.UTF-8", ""] {
            assert_eq!(Locale::from_tag(tag), None, "{tag}");
        }
    }

    #[test]
    fn the_first_system_variable_set_decides() {
        let pick = |set: &[(&str, &str)]| Locale::from_vars(vars(set));
        assert_eq!(pick(&[]), Locale::En);
        assert_eq!(pick(&[("LANG", "zh_CN.UTF-8")]), Locale::ZhHans);
        // LC_ALL outranks LANG even when it names no language zoe has.
        assert_eq!(
            pick(&[("LC_ALL", "C"), ("LANG", "zh_CN.UTF-8")]),
            Locale::En
        );
        assert_eq!(
            pick(&[("LC_MESSAGES", "zh_CN.UTF-8"), ("LANG", "en_US.UTF-8")]),
            Locale::ZhHans
        );
        // An empty variable counts as unset.
        assert_eq!(
            pick(&[("LC_ALL", ""), ("LANG", "zh_CN.UTF-8")]),
            Locale::ZhHans
        );
    }

    #[test]
    fn zoe_lang_overrides_the_system_when_zoe_has_it() {
        let pick = |set: &[(&str, &str)]| Locale::from_vars(vars(set));
        assert_eq!(
            pick(&[("ZOE_LANG", "en"), ("LANG", "zh_CN.UTF-8")]),
            Locale::En
        );
        assert_eq!(pick(&[("ZOE_LANG", "zh"), ("LC_ALL", "C")]), Locale::ZhHans);
        assert_eq!(
            pick(&[("ZOE_LANG", "fr"), ("LANG", "zh_CN.UTF-8")]),
            Locale::ZhHans
        );
    }

    #[test]
    fn every_tag_reads_back_as_its_language() {
        for &locale in Locale::ALL {
            assert_eq!(Locale::from_tag(locale.tag()), Some(locale));
        }
    }

    #[test]
    fn l_cycles_through_every_language() {
        let mut seen = vec![Locale::En];
        let mut l = Locale::En.next();
        while l != Locale::En {
            seen.push(l);
            l = l.next();
        }
        assert_eq!(seen, Locale::ALL);
    }

    #[test]
    fn every_word_is_written() {
        for &locale in Locale::ALL {
            for (name, word) in locale.strs().words() {
                assert!(!word.trim().is_empty(), "{locale:?}.{name} is empty");
            }
        }
    }

    /// A word identical to English is either the same on purpose or waiting
    /// for its translation, and the language's file says which. A word on
    /// neither list was forgotten; a pending word that's been translated is a
    /// stale list.
    #[test]
    fn no_word_is_left_in_english_by_accident() {
        let en: std::collections::HashMap<_, _> = Locale::En.strs().words().into_iter().collect();
        let languages: [(Locale, &[&str], &[&str]); 1] =
            [(Locale::ZhHans, zh_hans::SAME_AS_ENGLISH, zh_hans::PENDING)];
        for (locale, same, pending) in languages {
            for (name, word) in locale.strs().words() {
                let english = word == en[name];
                let listed = same.contains(&name) || pending.contains(&name);
                assert!(
                    !english || listed,
                    "{locale:?}.{name} is still English: {word:?}"
                );
                assert!(
                    english || !pending.contains(&name),
                    "{locale:?}.{name} is translated but still listed as pending"
                );
            }
        }
    }

    /// `zoe inspect` words agents with the core's English; the UI's English
    /// must say the same.
    #[test]
    fn english_matches_the_cores_words() {
        use crate::fact::AgentKind;
        use crate::state::session::AgentStatus;
        let en = Locale::En.strs();
        for kind in [AgentKind::Main, AgentKind::Subagent, AgentKind::Group] {
            assert_eq!(en.kind_label(kind), kind.default_label());
        }
        assert_eq!(en.status_word(AgentStatus::Running, true), "active");
        assert_eq!(en.status_word(AgentStatus::Running, false), "running");
    }

    /// Makes one text from a table, given sample values.
    type Sample = fn(&Strs) -> String;

    /// Every text a table makes, as (where, English, this language): the plain
    /// words, the functions given sample values, and the session labels. The
    /// sample values are no glossary term, so a check sees only the table's words.
    fn texts(locale: Locale) -> Vec<(String, String, String)> {
        let (en, strs) = (Locale::En.strs(), locale.strs());
        let mut out: Vec<(String, String, String)> = en
            .words()
            .into_iter()
            .zip(strs.words())
            .map(|((name, e), (_, t))| (name.to_string(), e.to_string(), t.to_string()))
            .collect();
        let samples: [(&str, Sample); 7] = [
            ("counts", |s| (s.counts)(2, 3)),
            ("card_tools", |s| (s.card_tools)(3)),
            ("panel_counts", |s| (s.panel_counts)(3, 220)),
            ("duration", |s| (s.duration)(75)),
            ("started", |s| (s.started)("13:02:34")),
            ("log_spawned", |s| (s.log_spawned)("Task")),
            ("log_failed", |s| (s.log_failed)("Bash", Some("cargo test"))),
        ];
        for (name, make) in samples {
            out.push((name.to_string(), make(en), make(strs)));
        }
        for label in SESSION_LABELS {
            out.push((
                format!("session_label({label:?})"),
                label.to_string(),
                strs.session_label(label).to_string(),
            ));
        }
        out
    }

    /// Whether English `text` says `term`, as whole words, a plural included.
    fn says(text: &str, term: &str) -> bool {
        let words: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect();
        let term: Vec<&str> = term.split(' ').collect();
        words.windows(term.len()).any(|window| {
            window
                .iter()
                .zip(&term)
                .all(|(w, t)| w == t || *w == format!("{t}s"))
        })
    }

    /// One glossary entry: an English term, the word a language uses for it,
    /// and words that language must not use for it.
    #[derive(serde::Deserialize)]
    struct Term {
        en: String,
        zh: String,
        #[serde(default)]
        avoid: Vec<String>,
        /// English phrases where the term means something else (`live in`).
        #[serde(default)]
        unless: Vec<String>,
    }

    /// The Chinese glossary, shared with the browser app's tests.
    fn glossary_zh() -> Vec<Term> {
        serde_json::from_str(include_str!("glossary.zh.json")).expect("glossary.zh.json parses")
    }

    #[test]
    fn every_language_keeps_its_glossary() {
        let glossaries = [(Locale::ZhHans, glossary_zh())];
        for (locale, glossary) in glossaries {
            let texts = texts(locale);
            for term in &glossary {
                let says_term = |en: &str| {
                    let mut en = en.to_lowercase();
                    for phrase in &term.unless {
                        en = en.replace(phrase.as_str(), " ");
                    }
                    says(&en, &term.en)
                };
                for (name, en, text) in texts.iter().filter(|(_, en, _)| says_term(en)) {
                    assert!(
                        text.contains(&term.zh),
                        "{locale:?} {name}: the English {en:?} says {:?}, so it should use {:?}, not {text:?}",
                        term.en,
                        term.zh
                    );
                }
                for (name, _, text) in &texts {
                    for avoid in &term.avoid {
                        assert!(
                            !text.contains(avoid.as_str()),
                            "{locale:?} {name}: {text:?} uses {avoid:?}; the glossary says {:?} for {:?}",
                            term.zh,
                            term.en
                        );
                    }
                }
            }
        }
    }

    /// A half-width space between Chinese and a Latin word: `该 agent`, not
    /// `该agent`. The clock's format is exempt: `%m月` is a directive.
    #[test]
    fn chinese_spaces_latin_words() {
        let cjk = |c: char| matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}');
        for (name, _, text) in texts(Locale::ZhHans) {
            if name == "clock_format" {
                continue;
            }
            let chars: Vec<char> = text.chars().collect();
            for pair in chars.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(
                    !(cjk(a) && b.is_ascii_alphabetic() || a.is_ascii_alphabetic() && cjk(b)),
                    "ZhHans {name}: no space between {a:?} and {b:?} in {text:?}"
                );
            }
        }
    }

    #[test]
    fn every_language_names_every_session_label() {
        for &locale in Locale::ALL.iter().filter(|&&l| l != Locale::En) {
            for label in SESSION_LABELS {
                assert!(
                    (locale.strs().session_label)(label).is_some(),
                    "{locale:?} has no word for the session label {label:?}"
                );
            }
        }
    }
}
