---
name: verify-zoe
description: "Verify zoetrope (`zoe`) against real Claude Code, Codex, pi and omp sessions: record fresh sessions from fixed scenarios, prove zoe reads them right through `zoe inspect` and the TUI, and promote a capture to an anonymized fixture with golden files. Use after upgrading Claude Code, Codex, pi or omp, after changing anything in src/provider/, before a release, whenever zoe shows an agent running, a missing tool call or a wrong status and you need to know whether the format moved, or to add a fixture to assets/."
---

# Verify zoe against real agent sessions

zoe reads transcript formats that Claude Code, Codex and pi never document and change every week. This skill is the one pipeline for them:

```
scenario (intent)    ──capture──▶  evidence (scratch)      ──promote──▶  fixture + goldens (frozen)
scenarios/*.json                   target/verify-zoe/<run>/               assets/<provider>/<version>-<name>/
```

- A **scenario** is the only place intent is written: what the agent is asked to do, and what zoe must then show (three subagents, one stopped, no tool left pending, …). A run needs no judgment: it passes or names the expectation that broke.
- **capture** records a new session with the agents installed on this machine and checks it. It catches the *agents* changing.
- **promote** freezes a capture that showed something worth keeping, anonymized, as a fixture with golden files. `cargo test` replays every fixture on every change, so it catches *zoe* changing. It is the only way a session enters `assets/`.

The maintenance loop: after upgrading an agent, capture its scenarios. All pass: nothing to do, clean up. One fails: fix `src/provider/`, recheck the capture, promote it, review the golden files, commit the fix and the fixture together.

A capture drives a real agent and spends real usage, one to three minutes each. Claude Code and Codex captures cost a few cents. pi and omp captures run on the pi login's Claude account, which pi bills as extra usage per token, outside the plan's limits: about $0.20 each, more when the agent wanders. Run the scenarios that cover what you changed, not all of them by reflex, and ask before a batch of pi or omp captures.

Everything below runs from the repo root. The helper is `.claude/skills/verify-zoe/scripts/verify-zoe` (Python 3, standard library only); call it `$V` below:

```bash
V=.claude/skills/verify-zoe/scripts/verify-zoe
```

## Launch

zoe is a short-lived CLI and TUI; there is no server to keep up. Build once, then every drive starts its own process.

```bash
cargo build            # target/debug/zoe, the binary every step uses
$V scenarios           # what can be recorded
```

Ready means `$V doctor` prints `ready`. Teardown is `$V cleanup <run-dir>` (see Cleanup).

## Doctor

```bash
$V doctor
```

Read-only. Checks the checkout and its revision, that `target/debug/zoe` exists and is not older than `src/` (else `cargo build`), that `claude`, `codex`, `pi` and `tmux` are on `PATH` and their versions (and `omp`'s, which only the omp scenarios need, so its absence is not a stop), that the three session stores exist, and how many inherited `CLAUDE*`/`REX_*` variables captures will strip. Run it first, and again whenever a step behaves oddly. A `BAD` line is a stop: fix it before capturing.

Why the stripping matters: when this skill runs inside Claude Code, the shell carries `CLAUDE_CODE_CHILD_SESSION`, and a `claude` launched with it **saves no transcript**. Inside a Rex terminal, `REX_*` makes agents spend tool calls renaming Rex sessions, which pollutes the capture. `verify-zoe` strips both for every agent it launches; never launch a capture agent by hand from this shell.

## Drive

One run is a directory of captures. The loop, per scenario:

```bash
$V capture claude-agents --run R1            # records a session and checks it at once (--follow: watch it live)
$V check target/verify-zoe/R1 claude-agents  # rechecks later, e.g. after changing zoe
$V tui target/verify-zoe/R1 codex-mcp        # replays in the TUI, checks what's on screen
$V cleanup target/verify-zoe/R1              # removes what the run created, keeps evidence
```

- `capture <scenario>` makes a scratch project under `$TMPDIR/zoe-verify-<run>/<scenario>/` from the scenario's `seed`, runs the agent there with the stripped environment (`claude -p … --output-format json`, `codex exec --json …`, `pi -p --mode json …`, or `omp -p --mode json …`, which prints the session header first; a scenario with `turns` drives it through its interactive protocol instead, see below), finds the session by the id the agent printed, and copies every file of it into the evidence directory, then **checks it at once** and exits 0 only if every expectation holds. The at-capture check is the one that counts: once a session has been quiet for about two minutes, zoe infers every agent it never saw end as `done` from the clock, so a missed ending only shows in that window. `--baseline <zoe> [--baseline-label L]` also checks with another zoe binary at the same moment, to show a scenario catches what a change fixes (build the base branch with `CARGO_TARGET_DIR=target/verify-baseline cargo build --bin zoe` in a worktree of it).
- `check <run-dir> <scenario> [--zoe <binary> --label L]` runs `zoe inspect` again on the capture's copy under `transcript/` (so it works after cleanup) and evaluates the scenario's `expect` block. Use it after changing zoe; it cannot catch a missed ending (see above). Exit 0 when every expectation holds.
- `tui <run-dir> <scenario> [--speed N] [--keys K …]` replays the capture's copy in zoe inside a private tmux server (`tmux -L zoe-verify-<run>-tui`, 160×45, default `--speed 4`), keeps every distinct screen until it has been still for 3 s, sends any keys and snapshots after each, then checks the scenario's `tui_texts` against every screen seen. The screen keeps only an agent's latest calls, so a single final snapshot would miss earlier ones. Keys are tmux key names: `?` for help, `Tab`, `Escape`, `q`.
- `--follow` (Claude Code, pi and omp scenarios; not Codex) starts `zoe <scratch project>` in a private tmux server **before** the agent runs, snapshots it every 5 s and once at the end. That is the live path: zoe discovering and tailing a session as it is written. The scratch project is under `$TMPDIR`, which on macOS is reached through the `/var` → `/private/var` symlink, so this also proves zoe resolves a folder the way the agents record it. The status bar in `follow-*.txt` should grow from `1 agents · 0 tools` while the agent works; `■ IDLE` during a long command is zoe's liveness, not a lost session.
- Add a scenario by copying a file in `scenarios/` (fields: `agent`, `summary`, `guards`, `notes`, `seed`, `prompt` or `turns`, `allowed_tools`, `codex_config`, `pi_args`, `pi_packages`, `omp_config` or `omp_args`, `timeout_s`, `expect`). A pi scenario's `pi_packages` (`npm:<name>@<version>`) get an agent directory of their own beside the scratch project, with your login and default model copied in and the packages installed by `pi install`; your `~/.pi` is never touched, and cleanup removes it. An `omp` scenario (oh-my-pi, pi's fork, which writes pi's format; zoe reads it with pi's code as its own provider, `omp`) runs `omp` from `PATH` with a home of its own beside the scratch project, its sessions, settings and caches in it, your pi login's access token in `ANTHROPIC_OAUTH_TOKEN` for the run only (omp stores it nowhere), your pi default model, and the scenario's `omp_config` written as a settings overlay (`--config`) and `omp_args` passed on. omp needs bun; to keep it off your global install, `BUN_INSTALL=<dir> bun add -g @oh-my-pi/pi-coding-agent@<version>` and put `<dir>/bin` first in `PATH` for the capture. The fixture is `assets/omp/<version>-<name>/`. A Codex scenario can give `turns` instead of `prompt`: steps `{"say": text}` and `{"revert_before": n}` (the n-th turn said, from 0), run through `codex app-server` because `codex exec` takes one prompt and cannot rewind; the JSON-RPC exchange is kept as `agent.stdout`. With `"interrupt_child_when_calls": tool`, a `say` step sends `turn/interrupt` on a subagent's thread once its own part of its rollout holds a call of that tool (what Esc does with the subagent in view), then on the main thread if it is still waiting, as Codex never tells it. Pi, omp and Claude Code scenarios can give `turns` too, so a capture can interrupt a run, which their print modes can only kill: pi and omp through `--mode rpc`, Claude Code through `claude -p --input-format stream-json`. A `{"say": text}` step prompts and waits for the run to end; with `"abort_when_child_calls": tool` it interrupts instead (pi's and omp's `abort`, Claude Code's `interrupt` control request: what Escape does) once a subagent's transcript holds a call of that tool. A run that ends before any subagent called it fails the capture: the scenario did not happen. `{probe}` in `codex_config` is the bundled MCP test server, `scripts/probe_mcp.py`. Write the expectation from what the scenario makes the agent do, never from what zoe printed: an expectation copied from zoe's output proves nothing.

Expectations (`expect`) are counted from `zoe inspect` over the scenario's agents:

| Key | Holds when |
| :- | :- |
| `subagents` | exactly this many `[subagent]` rows |
| `statuses_min` | at least N subagents with each status word (`done`, `stopped`, `failed`, …) |
| `forbid_statuses` | no subagent with any of these statuses (`running` after the agent exited means zoe missed an ending) |
| `pending_max` | at most N tool calls ⏳ across all agents |
| `errors_min` / `tools_min` | at least N tool calls ✗ / in total |
| `tui_texts` | each string is on the `tui` screen |

### The scenarios

- **`claude-agents`**: `counter` in the foreground, `quick` and `sleeper` in the background; the main agent sleeps 20 s so `quick` ends mid-turn (its result reaches the session only as a `queued_command` attachment), TaskStops `sleeper` (`killed`), and fails `cat missing.txt`. Read `agent.stdout` if `status stopped` fails: if the stop came after `sleeper` had already ended, the scenario did not happen.
- **`codex-agents`**: two spawned children waited on in parallel, one failing a command. If `multi_agent` stops being on by default (`codex features list`), nothing spawns and `subagents` fails without zoe being wrong. Read `agent.stdout` if `errors` fails: a `cat missing.txt` joined to another command exits with the last one's status, so nothing failed and the scenario did not happen.
- **`codex-rewind`**: one thread rewound twice through `thread/revert`, what Esc-Esc does in the TUI. Each rewind continues in a new file, `rollout-<ts>-<thread>_<rollout>.jsonl`; zoe reads them all as the main agent, so the abandoned turn (`bravo.txt`) and the later ones (`delta.txt`, `foxtrot.txt`) are all on screen, and four command turns count 8 calls (Codex's `exec` and the command inside it). zoe without the fix reads the first file only: 4 calls.
- **`pi-tools`**: every built-in pi tool once (`read`, `grep`, `find`, `ls`, `edit`, `write`, `bash` twice), the last `bash` failing. pi keeps every session in one file; each `toolCall` is a call, ended by the `toolResult` that names it, whose `isError` is the outcome. The summaries are only in the agent's panel, so check the TUI with `--keys Tab`.
- **`pi-subagents`**, **`pi-subagents-async`**, **`pi-tintinweb`**, **`pi-gotgenes`**: pi has no agents of its own, so each runs one extension that spawns them, installed for the capture alone (`pi_packages`). Each keeps a spawned agent's file in a folder named after the spawner's (by stem; tintinweb by id), which is how zoe finds them; how it learns the spawning call and the end differs: `pi-subagents` records the file in its tool result (`details.results[]`) or, for a background run, in a `subagent-notify` message; tintinweb and gotgenes write a `subagents:record` entry and give the agent's id in the call's result. tintinweb never writes a nested agent's file, so no scenario nests.
- **`pi-interrupt`**: a pi-subagents foreground child aborted while its `sleep 90` runs, through pi's RPC `abort`. The parent's error result has empty `details` and names no run; only the child's own transcript ends in an `aborted` turn, which zoe reads as the child stopped. zoe without that reads it running, then done once quiet.
- **`claude-interrupt`**: a foreground `Agent` subagent interrupted while its `sleep 90` runs. Claude Code writes `[Request interrupted by user for tool use]` into the subagent's own file, just after the parent's `Agent` call fails with `User rejected tool use`; that line is the only record of the stop, and zoe reads it as the subagent stopped. zoe without it reads the subagent running: its last activity comes after the failed call, so the call reads as a background launch.
- **`codex-interrupt`**: one spawned subagent interrupted on its own thread while its `sleep 90` runs, then the main turn, which was still in `wait_agent`. The child's own rollout ends in `turn_aborted` with `reason: "interrupted"`, which zoe reads as the child stopped. Its copy of the parent's history holds another `turn_aborted`, which says nothing about the child. Interrupting the main turn alone would leave the child running: Codex sends Esc to one thread.
- **`omp-interrupt`**: omp's `task` agent caught mid-command. omp's `abort` stops only the main turn and leaves its background task agents running, so the stop is the process ending: the agent's file gets a `session_exit` record that lists its `bash` call under `pendingToolCalls`, which zoe ends as failed and reads as the agent stopped. zoe without that reads the agent running with the call pending.
- **`omp-agents`**: omp's own `task` tool: two agents in parallel, one failing a command, then one that spawns a nested agent. omp runs task calls in the background: the call's result names the agents by id (the stem of each file, in the folder named after the spawner's), a `job_result` record says how each ended, and each agent's `session_init` names the call that spawned it. omp refuses a subagent's own task call at the default `task.maxRecursionDepth` of 1, and the refused agent then spends minutes reading omp's source to get around it, so the scenario raises the limit; `--wait-async` keeps print mode up until the background runs settle.
- **`codex-mcp`**: the probe server's four MCP outcomes, plus `tui_texts` for their `server.tool` names. Codex runs MCP calls from inside its `exec` program, so the `exec` call and each call inside it count: `tools` is a floor, not an exact count. If `probe`'s calls are refused like `locked`'s, the approval config stopped working.

## Evidence

Everything lands in `target/verify-zoe/<run>/<scenario>/` (ignored by git, survives cleanup):

- `manifest.json`: agent and version, zoe revision, session id, the session files in the agent's store, scratch paths, tmux sockets.
- `command.json`, `agent.stdout`, `agent.stderr`: exactly what the agent was asked and said.
- `transcript/`: a copy of every session file, laid out as in the agent's store (`<project>/<id>.jsonl` and `<id>/subagents/…` for Claude Code, `YYYY/MM/DD/rollout-*.jsonl` for Codex, `--<cwd>--/<ts>_<id>.jsonl` and the folder named after it for pi and omp). Promote reads this copy, so it works after cleanup.
- `inspect-at-capture.txt`, `check-at-capture.json`: zoe's reading the moment the agent exited, and the verdict per expectation. A baseline's carry its label (`inspect-<label>-at-capture.txt`); a later `check` writes `inspect.txt` and `check.json`.
- `tui-replay-NNN.txt`, `tui-key-NN.txt`, `follow-NN.txt`: screen snapshots in order.

Proof standards:

- The proof is zoe's own output on a session the agent wrote, through a user path (`zoe inspect`, the TUI). Never hand-edit a transcript, and never feed zoe a fixture to prove a format the agent writes today.
- A FAIL is a finding, not a flake to rerun away. First read `agent.stdout`: if the agent skipped a step (it did not stop `sleeper`, it retried a failing call), the scenario did not happen and the run says nothing about zoe; say so and rerun once. If the agent did what was asked and zoe disagrees, open the transcript and find the record zoe misread. That is a format change to fix in `src/provider/`.
- Report the agent versions from `manifest.json` with every verdict. A pass on Claude Code 2.1.352 says nothing about 2.1.360.

## Promote

```bash
$V promote target/verify-zoe/R1 claude-agents   # → assets/claude/2.1.352-agents/ + its two golden files
```

Promote a capture only when it shows something no fixture shows yet, which in practice means a format change you just fixed: the capture that failed, rechecked green after the fix. A capture that passed on a zoe that already handled it adds nothing.

What it does, refusing and leaving `assets/` untouched if any step fails:

1. Copies only the files zoe reads (no `model-calls/`, no prompt prefixes) into `assets/<provider>/<version>-<name>/`, laid out as the agent's store so discovery finds it as a live session. An existing fixture is never overwritten: fixtures are frozen. Pass `--name` for a second one of the same version.
2. Anonymizes by text replacement: your instruction files first (`CLAUDE.md`, `AGENTS.md`, rules), before anything else could change their text; then the scratch path becomes `/Users/demo/work/<scenario>`, home becomes `/Users/demo`, and host name, git name, email addresses, account and organization ids (plain or inside an escaped JSON string) and the time zone are replaced.
3. Cuts the setup the agents copy into every session. Claude Code: whole records of the types in `TRIM` (installed skills, plugins, MCP servers, connectors, whole API requests; 1.2 MB → 140 KB), plus the content of instruction files and Stop hook commands. Codex keeps every record, so values are cut instead, as the hand captures on `main` were: `world_state` is null, `additional_tools` empty, a skills or tools developer message its first line and "…". Only changed lines are re-serialized, so every other record keeps its bytes. It requires `zoe inspect` to print the same for the trimmed and the untrimmed session.
4. Scans the result for anything left that identifies the machine (home, user, host, name, email, time zone, the ids it replaced, lines of the instruction files, the names of the skills in `~/.codex/skills`, `~/.agents/skills` and `~/.claude/skills`, the MCP servers in Codex's `config.toml`, plugin and connector markers) and refuses on any hit, naming file and value. Teach `anonymizer()` or the trim the value; never hand-edit a fixture. The scan only knows what it is told: read the fixture's text before committing it.
5. Writes `scenario.json` beside the session: the scenario that produced it and the agent version. That is the fixture's description; there is no table to update.
6. Requires `zoe inspect` on the fixture to still meet the scenario's expectations, then writes its golden files with `UPDATE_GOLDEN=1`.

Then review: `git status assets/` must show only the new fixture and its two golden files, and the golden files must read as the scenario says (`stopped` where an agent was stopped, ✗ where a call failed). Before committing, confirm the goldens catch the bug: undo the fix, `cargo test captures_conform` must fail, redo it.

Fixtures are retired by deleting their folder and goldens, once no one can still have sessions in that format.

## Cleanup

```bash
$V cleanup target/verify-zoe/R1
```

Derives every path from the run id and scenario names, never from a manifest's paths: it kills the run's two tmux servers (`zoe-verify-<run>`, `zoe-verify-<run>-tui`), deletes the scratch projects, the Claude Code project and temp folders named after them, the Codex rollouts whose recorded cwd is exactly a scratch project, pi's folder for a scratch project (in a `--session-dir`, the sessions whose header names it) and the agent directory a pi capture installed its packages into, and an omp capture's own home, sessions and all, so the runs don't clutter `claude --resume`, `codex resume` and `pi --resume`. That includes a rollout Codex compressed to `.jsonl.zst` after a week, read through the `zstd` command; without it, cleanup says how many it could not check and leaves them. Codex also indexes threads in `~/.codex/state_5.sqlite`; cleanup leaves those rows alone (they point at deleted files). The copies under `transcript/` stay. Never kill tmux or zoe by name, and never delete from the stores by hand.

Run cleanup after every run, failed ones included, once you have read the evidence.

## Helpers

- `scripts/verify-zoe`: the CLI above (`doctor`, `scenarios`, `capture`, `check`, `tui`, `promote`, `cleanup`). `$V --help` and `$V <cmd> --help` list every flag.
- `scripts/probe_mcp.py`: a stdio MCP server with three tools: `echo` (returns its text), `explode` (returns `isError: true`) and `crash` (fails with a JSON-RPC error). Scenarios mount it twice: as `probe` with `default_tools_approval_mode="approve"`, and as `locked` without, so `codex exec` refuses `locked`'s calls. That gives all four MCP outcomes in one session.
