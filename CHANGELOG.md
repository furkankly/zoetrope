<img src="https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope.svg" width="300" />

[**zoetrope**](https://zoetrope.furkankly.dev): Watch a Claude Code, Codex or pi session as a live flow graph, in your terminal — or your browser.

## 0.3.0 - 2026-12-27

### 🚀 Features

- *(api)* Read a whole session, folded, in one call by @furkankly in [#66](https://github.com/furkankly/zoetrope/pull/66)
- *(panel)* Resize and hide the detail panel by @furkankly in [#65](https://github.com/furkankly/zoetrope/pull/65)
- Add themes, picked to match the terminal by @furkankly in [#63](https://github.com/furkankly/zoetrope/pull/63)
- *(provider)* Read pi and omp sessions by @furkankly in [#58](https://github.com/furkankly/zoetrope/pull/58)
- *(web)* Speak simplified chinese across the site by @furkankly in [#53](https://github.com/furkankly/zoetrope/pull/53)
- *(ui)* Speak simplified chinese in the terminal ui by @furkankly in [#52](https://github.com/furkankly/zoetrope/pull/52)
- *(provider)* Summarize a Skill call by the skill it loads by @pvbhanuteja in [#31](https://github.com/furkankly/zoetrope/pull/31)
- *(api)* Mark OpenError non-exhaustive by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(cli)* Show the session's file in inspect by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(cli)* Name the folders searched when no session is found by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(provider)* Keep a session to the folder it was found in by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(provider)* Search the folders listed in ZOE_CLAUDE_DIRS and ZOE_CODEX_HOMES by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(provider)* Find archived Codex sessions by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(provider)* Honor CLAUDE_CODE_PROJECT_DIR_NAME by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(provider)* Read CLAUDE_CONFIG_DIR from Claude's settings files by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)

### 🐛 Bug Fixes

- Show an interrupted subagent stopped for every agent by @furkankly in [#60](https://github.com/furkankly/zoetrope/pull/60)
- *(provider)* Read every file of a rewound codex thread by @furkankly in [#57](https://github.com/furkankly/zoetrope/pull/57)
- *(state)* Keep an agent's calls and the root's prompts in time order by @furkankly in [#57](https://github.com/furkankly/zoetrope/pull/57)
- *(provider)* Read codex rollouts compressed to .jsonl.zst by @furkankly in [#55](https://github.com/furkankly/zoetrope/pull/55)
- *(provider)* Match a long Claude project name on the part Claude keeps by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(provider)* Find the Codex home where Codex does by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(provider)* Honor CLAUDE_CONFIG_DIR during discovery in [#40](https://github.com/furkankly/zoetrope/pull/40)
- *(cli)* Resolve a project folder before looking for its sessions by @furkankly in [#48](https://github.com/furkankly/zoetrope/pull/48)
- *(provider)* State the MCP calls Codex makes inside exec by @furkankly in [#48](https://github.com/furkankly/zoetrope/pull/48)
- *(provider)* Read input absorbed mid-turn from its attachment by @furkankly in [#48](https://github.com/furkankly/zoetrope/pull/48)
- *(provider)* Read a stopped agent's killed status by @furkankly in [#48](https://github.com/furkankly/zoetrope/pull/48)

### 🚜 Refactor

- *(api)* [**breaking**] Let one line state several statements by @furkankly in [#67](https://github.com/furkankly/zoetrope/pull/67)
- *(api)* [**breaking**] Settle what the library promises by @furkankly in [#66](https://github.com/furkankly/zoetrope/pull/66)
- *(provider)* Drop the wire fields zoe never reads by @furkankly in [#66](https://github.com/furkankly/zoetrope/pull/66)
- *(provider)* Read the machine through one seam during discovery by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)

### 📚 Documentation

- *(api)* Show reading a session through the library in an example by @furkankly in [#66](https://github.com/furkankly/zoetrope/pull/66)
- Bring the docs in line with the code by @furkankly in [#62](https://github.com/furkankly/zoetrope/pull/62)
- Name pi in zoetrope's definition by @furkankly in [#61](https://github.com/furkankly/zoetrope/pull/61)
- Trim the readme's pi, folders and localization sections by @furkankly in [#59](https://github.com/furkankly/zoetrope/pull/59)
- Translate the readme into simplified chinese by @furkankly in [#53](https://github.com/furkankly/zoetrope/pull/53)
- Say where zoe looks for sessions and how to add folders by @furkankly in [#50](https://github.com/furkankly/zoetrope/pull/50)
- *(assets)* Record the plugin inside herdr by @furkankly

### 🧪 Testing

- *(state)* Pass the timestamp parser by value by @furkankly in [#48](https://github.com/furkankly/zoetrope/pull/48)
- *(provider)* Run every Claude Code capture through the conformance check by @furkankly in [#48](https://github.com/furkankly/zoetrope/pull/48)


**Full Changelog**: https://github.com/furkankly/zoetrope/compare/0.2.0...0.3.0

<!-- generated by git-cliff -->
## 0.2.0 - 2026-09-10

### 🚀 Features

- *(herdr)* Open the focused agent pane's session  by @furkankly in [#21](https://github.com/furkankly/zoetrope/pull/21)
- *(provider)* Read Codex sessions  by @furkankly in [#19](https://github.com/furkankly/zoetrope/pull/19)

### 🚜 Refactor

- *(api)* Decide what the crate exposes  by @furkankly in [#20](https://github.com/furkankly/zoetrope/pull/20)
- Put a provider boundary between the transcript and the model  by @furkankly in [#18](https://github.com/furkankly/zoetrope/pull/18)

### 📚 Documentation

- Document the homebrew and prebuilt binary installs by @furkankly

### ⚡ Performance

- *(state)* Seek backward from a snapshot ladder instead of item zero by @FoamScience in [#17](https://github.com/furkankly/zoetrope/pull/17)

### 🧪 Testing

- *(bench)* Price the ladder by dropping it instead of seeking through it by @furkankly


**Full Changelog**: https://github.com/furkankly/zoetrope/compare/0.1.0...0.2.0

<!-- generated by git-cliff -->
<img src="https://raw.githubusercontent.com/furkankly/zoetrope/main/assets/zoetrope.svg" width="300" />

[**zoetrope**](https://zoetrope.furkankly.dev): Watch a Claude Code session as a live flow graph, in your terminal — or your browser.

## 0.1.0 - 2026-08-18

First release.

Claude Code writes a JSONL transcript for every session under `~/.claude/projects/`. zoetrope reads it and draws the session as a graph in your terminal: the main agent, the subagents and workflows it spawns, and the tools each one runs. Point it at a finished run and it replays, paced by the session's own timestamps. Point it at a running one and it follows along.

One scrubbable timeline covers both. Seek backwards and the graph shows what was true at that moment: agents un-finish, tool counts fall. It's read-only, and nothing leaves your machine.

`cargo install zoetrope` puts the binary on your path as `zoe`. The same engine runs in the browser at [zoetrope.furkankly.dev/app](https://zoetrope.furkankly.dev/app): drop a transcript on the page and get the same graph.

<!-- generated by git-cliff -->
