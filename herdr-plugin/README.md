# zoetrope in Herdr

[Herdr](https://herdr.dev) runs coding agents in panes and knows which session
each pane is running. This plugin asks it, then opens that session in `zoe` as
a live flow graph, without you naming a file or an id. Claude Code, Codex, pi
and omp panes work; pi and omp need a zoe that reads them.

## Installation

```bash
herdr integration install claude          # and/or: codex, pi, omp
herdr plugin install furkankly/zoetrope/herdr-plugin
herdr plugin action invoke setup-keys --plugin furkankly.zoetrope
```

**The integration** is what makes the rest possible. It adds a `SessionStart`
hook to Claude Code and Codex, and an extension to pi and omp, so Herdr learns
which session runs in a pane: its id, or for pi and omp usually its file.
Without it Herdr knows a pane holds Claude Code but not which session,
and the plugin has nothing to open. An agent already running when you install
it never reports one, so start it again. `herdr integration status` lists what
is installed.

**The plugin install** checks that a `zoe` new enough to open a session by id
is on `PATH`, and installs one with Homebrew or cargo when it is missing. An
older `zoe` is reported with the upgrade commands, never replaced. It checks
for `jq` too, which the scripts read Herdr's JSON with, and gives the command
to install it when it is missing (macOS ships it from 15 on).

**On Windows** the scripts run under the bash that ships with
[Git for Windows](https://git-scm.com/download/win) (`winget install Git.Git`),
found through its installer or the `git` on `PATH`. WSL's `bash` is not used.
`jq` and `zoe` go on the Windows `PATH`. There is no Homebrew, so the install
step uses cargo, or take the Windows zip from the
[releases](https://github.com/furkankly/zoetrope/releases). The key step writes
to `%APPDATA%\herdr\config.toml`, the config Herdr reads there.

**The key step** writes one marked block into your Herdr config, since plugins
cannot ship keys in their manifest. It backs the file up first, never takes a
key you already use, and reloads Herdr. `remove-keys` deletes the block again.

## Usage

Focus an agent pane and press `prefix+shift+z`, where `prefix` is `ctrl+b`
unless you changed it. The graph opens over the pane and follows the session
live. Press `q` in the graph to close it, or the same key again, so one key
both opens and puts away.

Where it opens is a preference you make once, so `setup-keys` binds one key and
writes the other two placements into the same block as comments:

| Placement | Bound to | Use it when |
| --- | --- | --- |
| overlay | `prefix+shift+z` | a glance. Takes the tab, restores your focus and zoom on close |
| split | commented | both on screen. Splits the agent pane, so the graph gets half of it |
| tab | commented | keeping it open. Full area, one tab switch from the agent |

To switch, uncomment one in your Herdr config, or point the live binding at
`open-split` or `open-tab`, then run `herdr server reload-config`. To use your
own keys instead, skip `setup-keys` and bind the actions yourself:

```toml
[[keys.command]]
key = "prefix+shift+z"
type = "plugin_action"
command = "furkankly.zoetrope.open"
description = "zoetrope: session graph (overlay)"
```

The actions also run from the command line, with or without a key:

```bash
herdr plugin action invoke open --plugin furkankly.zoetrope
herdr plugin action invoke open-split --plugin furkankly.zoetrope
herdr plugin action invoke open-tab --plugin furkankly.zoetrope
```

## When it cannot open a session

The pane says why and waits for you to press enter, rather than closing on you:

| Herdr reports | What you see |
| --- | --- |
| an id for a `claude` or `codex` pane, or an id or file for a `pi` or `omp` pane | the graph |
| a `pi` or `omp` pane, with a zoe from before pi support | that zoe needs upgrading, and how |
| an agent but no session | how to install the integration, and why the agent has to be restarted |
| no agent in the pane | a line saying to focus an agent pane |
| an agent zoetrope does not read | the same, naming the agent |
| an id whose transcript is in none of zoe's folders | zoe's error, naming the folders it searched |
| something other than an id or a file | a line naming what Herdr reported |

There is no fallback through the working directory. Herdr knows the session, so
the plugin uses it or says what it got instead.

## Sessions in other folders

The plugin hands `zoe` what Herdr reports. A file opens as it is; an id is
looked for in the same folders `zoe` always searches: `CLAUDE_CONFIG_DIR` or
`~/.claude`, `CODEX_HOME` or `~/.codex`, pi's and omp's session folders, and any
listed in `ZOE_CLAUDE_DIRS`, `ZOE_CODEX_HOMES`, `ZOE_PI_SESSION_DIRS` and
`ZOE_OMP_SESSION_DIRS`. The graph
pane gets Herdr's environment, so set them where you start Herdr, for example in
your shell profile, and restart Herdr's server to pick them up. The zoetrope
README has the details: [sessions in other folders](../README.md#sessions-in-other-folders).

Herdr learns a session from the hook it installs into the agent's folder, so an
agent with its own folder needs the integration there too:
`CLAUDE_CONFIG_DIR=~/.claude-work herdr integration install claude`, or
`CODEX_HOME=... herdr integration install codex`.

## Keys inside the graph

Herdr sees the prefix chord first and everything else reaches the pane, in
every placement. So zoetrope keeps its own keys (`q`, `?`, `space`, arrows,
`hjkl`, `+` and `-`, `[` and `]`, `g` and `G`) and Herdr keeps `prefix+...`.
Press `?` in the graph for the full map.

---

How the bridge is built, why it is versioned the way it is, and the Herdr API
it reads: [`docs/HERDR-PLUGIN.md`](../docs/HERDR-PLUGIN.md).
