//! zoe's colour themes: dark, the original look; light; and terminal, which
//! takes the terminal's own colour scheme.
//!
//! A theme is a rataflow [`Palette`] plus the few colours zoe draws outside
//! it: the badges and each agent's spawn mark. Every colour is an index, never
//! 24-bit RGB, so every terminal draws it. Dark and light use the 256-colour
//! table (16 to 255), whose values are standard, so they look alike in every
//! terminal. Terminal uses only the 16 base colours (0 to 15) and the
//! terminal's defaults, whose values the colour scheme sets, so zoe looks like
//! the scheme without knowing what it is. Switching swaps `flow.theme` and
//! nothing else: session, camera, selection and playhead stay as they are.
//!
//! What to start with is a [`ThemeChoice`]. `auto` picks dark or light from
//! the terminal's background ([`Backdrop`]), dark when the terminal does not
//! say.

use rataflow::Palette;
use ratatui::style::{Color, Modifier, Style};

use crate::i18n::Strs;
use crate::provider::Provider;

/// Whether the terminal's own background is dark or light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Backdrop {
    #[default]
    Dark,
    Light,
}

/// A theme zoe draws in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Theme {
    /// Light text on dark, with a gold accent: the original look.
    #[default]
    Dark,
    /// Dark text on light, with a deeper gold that reads on white.
    Light,
    /// The terminal's colour scheme: its background (an image and
    /// translucency included), its text colour, and its base colours for
    /// everything zoe marks, so zoe looks like `ls` or `git diff` do in it.
    Terminal,
    /// No colour at all, for `NO_COLOR`: the terminal's own text on its own
    /// background, with marks, borders and reverse video telling things
    /// apart. Not a name `--theme` takes, and not on `t`'s round, which
    /// leaves it for colour.
    Plain,
}

impl Theme {
    /// The name `--theme` and `ZOE_THEME` take.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Terminal => "terminal",
            Self::Plain => "plain",
        }
    }

    /// The theme's name in the UI's language, for the help overlay.
    pub const fn label(self, strs: &Strs) -> &'static str {
        match self {
            Self::Dark => strs.theme_dark,
            Self::Light => strs.theme_light,
            Self::Terminal => strs.theme_terminal,
            Self::Plain => strs.theme_plain,
        }
    }

    /// The themes `t` steps through, in order. `terminal` only in a terminal:
    /// the browser has no colour scheme to take.
    pub fn cycle(in_terminal: bool) -> Vec<Self> {
        let mut all = vec![Self::Dark, Self::Light];
        if in_terminal {
            all.push(Self::Terminal);
        }
        all
    }

    /// The theme after this one: what `t` switches to.
    pub fn next(self, in_terminal: bool) -> Self {
        let all = Self::cycle(in_terminal);
        let at = all.iter().position(|&t| t == self);
        all[at.map_or(0, |i| (i + 1) % all.len())]
    }

    /// The eight colours every surface draws from.
    pub(crate) const fn palette(self) -> Palette {
        match self {
            // rataflow's dark palette, its accent gold: selection, done marks,
            // the play badge. Green stays "alive" and red "failed".
            Self::Dark => Palette {
                accent: Color::Indexed(178),
                ..Palette::DARK
            },
            // rataflow's light palette with two changes. Its accent is a grey;
            // here it is a deeper gold, 3.3:1 on white where 178 is 2.1:1. And
            // its `subtle` is meant for faint background marks, but zoe also
            // writes dim text in it, which at 252 vanishes on white (1.5:1);
            // 245 is 3.5:1, about as dim against white as dark's 240 is
            // against black.
            Self::Light => Palette {
                accent: Color::Indexed(136),
                subtle: Color::Indexed(245),
                ..Palette::LIGHT
            },
            // The canvas, the panels and the text are the terminal's (`Reset`
            // is its default); with no fill of its own a panel stands apart
            // from the canvas by its border alone. The rest name base colours
            // by their role, as `git diff` names green for added lines, and
            // the scheme decides the shade: yellow for zoe's accent, green
            // alive, red failed, and bright black, which schemes make their
            // muted grey, for borders, edges and dim text.
            Self::Terminal => Palette {
                canvas_bg: Color::Reset,
                surface: Color::Reset,
                muted: Color::DarkGray,
                subtle: Color::DarkGray,
                accent: Color::Yellow,
                text: Color::Reset,
                success: Color::Green,
                error: Color::Red,
            },
            // Every slot the terminal's default, so nothing zoe draws carries
            // a colour. What colour told apart is marked otherwise: badges in
            // reverse video, the selected card by a thick border, status by
            // its glyph and word.
            Self::Plain => Palette {
                canvas_bg: Color::Reset,
                surface: Color::Reset,
                muted: Color::Reset,
                subtle: Color::Reset,
                accent: Color::Reset,
                text: Color::Reset,
                success: Color::Reset,
                error: Color::Reset,
            },
        }
    }

    /// A filled badge (the wordmark, the transport badge) in `fill`. Dark and
    /// light write near-black on it: the fills are gold, green and grey, and
    /// light ink on the light theme's deeper gold is only 3.3:1. Terminal
    /// can't know its fill's shade, so it swaps the colours instead: the fill
    /// is drawn as the background and the text in the terminal's own
    /// background colour, which the scheme picked to read against its own
    /// base colours. Plain's fill is the default text colour, so its badges
    /// are plain reverse video.
    pub(crate) fn badge(self, fill: Color) -> Style {
        match self {
            Self::Terminal | Self::Plain => Style::default()
                .fg(fill)
                .bg(Color::Reset)
                .add_modifier(Modifier::REVERSED),
            Self::Dark | Self::Light => Style::default().bg(fill).fg(INK),
        }
    }

    /// The spawn mark on the scrubber strip and in the narration line: the
    /// session's agent's own emblem, in its own colour. Claude's sunburst in
    /// coral, Codex's circled star in green, pi's letter in blue (pi has no
    /// emblem; the letter is in every font), omega in violet for omp (pi's
    /// fork: a Greek letter beside pi's), and a plain star in a neutral for a
    /// session whose root has not been stated yet. Two columns wide, like the
    /// other marks. Dingbats on purpose: every terminal and the browser's font
    /// atlas render them. The browser's atlas drops the colour and shows the
    /// glyph alone, which still tells the agents apart.
    ///
    /// Light takes a darker shade of each hue: dark's are all near 2.5:1 on
    /// white and would fade out. Terminal takes the scheme's nearest base
    /// colour; there is no orange among them, so Claude's is bright red.
    /// Plain has the glyph alone, which tells the agents apart.
    pub(crate) const fn spawn_mark(self, provider: Option<Provider>) -> (&'static str, Color) {
        let (glyph, on_dark, on_light, base) = match provider {
            Some(Provider::Claude) => ("❋ ", 173, 166, Color::LightRed),
            Some(Provider::Codex) => ("❂ ", 36, 30, Color::Cyan),
            Some(Provider::Pi) => ("π ", 110, 67, Color::Blue),
            Some(Provider::Omp) => ("ω ", 140, 97, Color::Magenta),
            None => ("✦ ", 252, 244, Color::DarkGray),
        };
        let colour = match self {
            Self::Dark => Color::Indexed(on_dark),
            Self::Light => Color::Indexed(on_light),
            Self::Terminal => base,
            Self::Plain => Color::Reset,
        };
        (glyph, colour)
    }

    /// The fill of the minimap's viewport box, where the palette's `subtle`
    /// doesn't suit it. rataflow fills that box with `subtle`, which zoe also
    /// writes dim text in; terminal's `subtle` is the scheme's bright black, a
    /// grey loud enough for text and so far too loud as a fill. A quiet fill is
    /// the base colour nearest the background: black on a dark one, white on a
    /// light one, which is why `terminal` asks the terminal's `backdrop` too.
    /// Plain has no fill to give, so its box doesn't show; the nodes, drawn
    /// as glyphs, still do.
    pub(crate) const fn minimap_viewport(self, backdrop: Backdrop) -> Option<Color> {
        match (self, backdrop) {
            (Self::Terminal, Backdrop::Dark) => Some(Color::Black),
            (Self::Terminal, Backdrop::Light) => Some(Color::White),
            (Self::Dark | Self::Light | Self::Plain, _) => None,
        }
    }

    /// The canvas background as RGB, for a host that paints around the grid
    /// (the browser's padding strip): the xterm value of `palette().canvas_bg`.
    /// `terminal` and `plain` are never drawn in the browser and answer with
    /// dark's.
    #[doc(hidden)]
    pub const fn canvas_rgb(self) -> [u8; 3] {
        match self {
            Self::Dark | Self::Terminal | Self::Plain => [0x12, 0x12, 0x12], // 233
            Self::Light => [0xe4, 0xe4, 0xe4],                               // 254
        }
    }
}

/// The text on dark's and light's badges.
const INK: Color = Color::Indexed(233);

/// What the user asked to start with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ThemeChoice {
    /// Dark or light, after the terminal's background; dark when it can't be
    /// seen.
    #[default]
    Auto,
    Dark,
    Light,
    /// The terminal's own colour scheme.
    Terminal,
}

impl ThemeChoice {
    /// The names [`parse`](Self::parse) takes, for an error message.
    pub const NAMES: &'static str = "auto, dark, light, terminal";

    /// A choice by name, as `--theme` and `ZOE_THEME` take it.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            "terminal" => Some(Self::Terminal),
            _ => None,
        }
    }

    /// `ZOE_THEME`, when it names a choice. Anything else is ignored, as an
    /// unknown `ZOE_LANG` is: a stale setting should not stop zoe starting.
    pub fn from_env() -> Option<Self> {
        Self::parse(std::env::var("ZOE_THEME").ok()?.trim())
    }

    /// Whether starting with this choice needs the terminal's background:
    /// `auto` to pick dark or light, `terminal` for its minimap fill. Naming
    /// dark or light skips the query.
    pub const fn asks(self) -> bool {
        matches!(self, Self::Auto | Self::Terminal)
    }

    /// The theme to start with, given the terminal's background (`seen`,
    /// `None` when it was not asked or did not say, taken as dark).
    pub const fn resolve(self, seen: Option<Backdrop>) -> Theme {
        match self {
            Self::Dark => Theme::Dark,
            Self::Light => Theme::Light,
            Self::Terminal => Theme::Terminal,
            Self::Auto => match seen {
                Some(Backdrop::Light) => Theme::Light,
                _ => Theme::Dark,
            },
        }
    }
}

/// The terminal's own background, asked for with OSC 11 before the TUI takes
/// the screen: dark or light, or `None` when it can't be told or zoe is not
/// in a terminal at all.
///
/// The query is followed by one every terminal answers, so one that ignores
/// the colour query is found out at once, and the timeout only matters on a
/// slow link (ssh). It is the crate's default, 1 s, as in bat, delta and atuin,
/// and not shorter: a reply that comes after it reaches the TUI as typing, and
/// `]11;rgb:…` holds `r`, `g` and `f`, which are zoe's keys.
///
/// A terminal that doesn't answer may still say in `COLORFGBG` (rxvt, Konsole
/// and others set it). It comes second because few terminals set it, and one
/// carried over by tmux or an ssh login can describe another terminal.
#[cfg(feature = "native")]
pub fn terminal_backdrop() -> Option<Backdrop> {
    use std::io::IsTerminal;
    use terminal_colorsaurus::{QueryOptions, ThemeMode, theme_mode};
    if !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() {
        return None;
    }
    match theme_mode(QueryOptions::default()) {
        Ok(ThemeMode::Light) => Some(Backdrop::Light),
        Ok(ThemeMode::Dark) => Some(Backdrop::Dark),
        Err(_) => Backdrop::from_colorfgbg(&std::env::var("COLORFGBG").ok()?),
    }
}

impl Backdrop {
    /// The background a `COLORFGBG` value gives: "fg;bg" or "fg;default;bg"
    /// in the 16 base colours, of which 7 and 15 are white. Any other last
    /// field (`default`, a 256-colour index) says nothing.
    pub fn from_colorfgbg(value: &str) -> Option<Self> {
        match value.trim().rsplit(';').next()?.parse::<u8>().ok()? {
            7 | 15 => Some(Self::Light),
            0..=15 => Some(Self::Dark),
            _ => None,
        }
    }
}

/// Whether `NO_COLOR` asks for no colour: set, to anything but empty
/// (no-color.org). `--theme` and `ZOE_THEME` override it, as the convention
/// has a tool's own settings do.
pub fn no_color() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Theme; 4] = [Theme::Dark, Theme::Light, Theme::Terminal, Theme::Plain];

    #[test]
    fn names_parse_exactly() {
        assert_eq!(ThemeChoice::parse("auto"), Some(ThemeChoice::Auto));
        assert_eq!(ThemeChoice::parse("dark"), Some(ThemeChoice::Dark));
        assert_eq!(ThemeChoice::parse("light"), Some(ThemeChoice::Light));
        assert_eq!(ThemeChoice::parse("terminal"), Some(ThemeChoice::Terminal));
        assert_eq!(ThemeChoice::parse("Dark"), None, "names are exact");
        assert_eq!(ThemeChoice::parse("gold"), None);
        assert_eq!(ThemeChoice::default(), ThemeChoice::Auto);
        // Every theme `t` reaches has a name; plain is reached by NO_COLOR.
        for t in Theme::cycle(true) {
            assert!(ThemeChoice::NAMES.contains(t.name()));
        }
        assert_eq!(ThemeChoice::parse("plain"), None);
    }

    #[test]
    fn colorfgbg_gives_the_background() {
        assert_eq!(Backdrop::from_colorfgbg("15;0"), Some(Backdrop::Dark));
        assert_eq!(Backdrop::from_colorfgbg("0;15"), Some(Backdrop::Light));
        assert_eq!(Backdrop::from_colorfgbg("0;7"), Some(Backdrop::Light));
        assert_eq!(
            Backdrop::from_colorfgbg("15;default;0"),
            Some(Backdrop::Dark)
        );
        assert_eq!(
            Backdrop::from_colorfgbg("0;default;15"),
            Some(Backdrop::Light)
        );
        assert_eq!(Backdrop::from_colorfgbg("7;default"), None);
        assert_eq!(Backdrop::from_colorfgbg("0;234"), None);
        assert_eq!(Backdrop::from_colorfgbg(""), None);
    }

    #[test]
    fn t_leaves_plain_for_colour() {
        assert!(!Theme::cycle(true).contains(&Theme::Plain));
        assert_eq!(Theme::Plain.next(true), Theme::Dark);
    }

    #[test]
    fn auto_follows_the_backdrop_and_falls_back_to_dark() {
        assert_eq!(
            ThemeChoice::Auto.resolve(Some(Backdrop::Light)),
            Theme::Light
        );
        assert_eq!(ThemeChoice::Auto.resolve(Some(Backdrop::Dark)), Theme::Dark);
        assert_eq!(ThemeChoice::Auto.resolve(None), Theme::Dark);
        for (choice, theme) in [
            (ThemeChoice::Dark, Theme::Dark),
            (ThemeChoice::Light, Theme::Light),
            (ThemeChoice::Terminal, Theme::Terminal),
        ] {
            assert_eq!(choice.resolve(Some(Backdrop::Light)), theme);
        }
        // Only a named dark or light skips the query.
        assert!(ThemeChoice::Auto.asks() && ThemeChoice::Terminal.asks());
        assert!(!ThemeChoice::Dark.asks() && !ThemeChoice::Light.asks());
    }

    #[test]
    fn t_steps_through_terminal_only_in_a_terminal() {
        assert_eq!(Theme::Dark.next(true), Theme::Light);
        assert_eq!(Theme::Light.next(true), Theme::Terminal);
        assert_eq!(Theme::Terminal.next(true), Theme::Dark);
        // The browser.
        assert_eq!(Theme::Light.next(false), Theme::Dark);
        assert_eq!(Theme::Terminal.next(false), Theme::Dark);
    }

    /// Every colour is an index, so every terminal draws it. Dark and light
    /// take the 256-colour table, whose values are fixed, and their badges
    /// fill; terminal takes only the 16 base colours and the terminal's
    /// defaults, which its scheme sets, and its badges swap. The browser's
    /// padding strip matches the canvas.
    #[test]
    fn dark_and_light_are_fixed_terminal_is_the_schemes_and_plain_has_none() {
        let xterm = |i: u8| -> [u8; 3] {
            if i >= 232 {
                let v = 8 + 10 * (i - 232);
                return [v, v, v];
            }
            let level = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
            let n = i - 16;
            [level(n / 36), level((n / 6) % 6), level(n % 6)]
        };
        let base = |c: Color| {
            matches!(
                c,
                Color::Reset
                    | Color::Black
                    | Color::Red
                    | Color::Green
                    | Color::Yellow
                    | Color::Blue
                    | Color::Magenta
                    | Color::Cyan
                    | Color::Gray
                    | Color::DarkGray
                    | Color::LightRed
                    | Color::LightGreen
                    | Color::LightYellow
                    | Color::LightBlue
                    | Color::LightMagenta
                    | Color::LightCyan
                    | Color::White
            )
        };
        let marks = [
            None,
            Some(Provider::Claude),
            Some(Provider::Codex),
            Some(Provider::Pi),
            Some(Provider::Omp),
        ];
        for t in ALL {
            let p = t.palette();
            let colours = [
                p.canvas_bg,
                p.surface,
                p.muted,
                p.subtle,
                p.accent,
                p.text,
                p.success,
                p.error,
            ]
            .into_iter()
            .chain(marks.map(|m| t.spawn_mark(m).1))
            .chain(t.minimap_viewport(Backdrop::Dark))
            .chain(t.minimap_viewport(Backdrop::Light));
            let badge = t.badge(p.accent);
            if t == Theme::Plain {
                for c in colours {
                    assert_eq!(c, Color::Reset, "plain");
                }
                assert!(badge.add_modifier.contains(Modifier::REVERSED));
            } else if t == Theme::Terminal {
                for c in colours {
                    assert!(base(c), "terminal: {c:?}");
                }
                assert!(badge.add_modifier.contains(Modifier::REVERSED));
            } else {
                for c in colours.chain([INK]) {
                    assert!(matches!(c, Color::Indexed(16..)), "{}: {c:?}", t.name());
                }
                assert!(!badge.add_modifier.contains(Modifier::REVERSED));
                let Color::Indexed(bg) = p.canvas_bg else {
                    unreachable!()
                };
                assert_eq!(t.canvas_rgb(), xterm(bg), "{}", t.name());
            }
        }
    }
}
