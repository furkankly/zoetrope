#!/usr/bin/env bash
# Print "<agent> <session>" for the pane the plugin was invoked from, the
# session as an id or a path to its file, or exit non-zero with the reason on
# stderr.
#
# The pane id comes from `focused_pane_id` in HERDR_PLUGIN_CONTEXT_JSON, never
# from HERDR_PANE_ID: in a pane command HERDR_PANE_ID is the plugin's own new
# pane, and asking Herdr about that one returns a pane with no agent. The
# context names the pane that was focused when the plugin was invoked, and it
# is the same field for an action and for a pane command.
#
# Herdr's Claude Code and Codex integrations report the native session id from
# a SessionStart hook (`pane.report_agent_session`), so `pane.get` carries
# `agent_session: {source, agent, kind: "id", value}` for both. Its pi and omp
# integrations, extensions inside the agent, report the session's file instead
# (`kind: "path"`), or its id when the session has no file yet. Agent and id
# or path are all zoe needs. Nothing is guessed from the working directory;
# when Herdr has neither, the caller says so.
set -euo pipefail

herdr="${HERDR_BIN_PATH:-herdr}"
ctx="${HERDR_PLUGIN_CONTEXT_JSON:-{\}}"

command -v jq >/dev/null 2>&1 || { echo "jq is not on PATH, and the plugin reads Herdr's JSON with it" >&2; exit 1; }
# A native jq.exe, the one Git for Windows' bash finds, ends every line in CRLF
# unless told not to, and the CR would ride along into the session id.
case "$OSTYPE" in msys* | cygwin*) jq() { command jq -b "$@"; } ;; esac

pane_id=$(printf '%s' "$ctx" | jq -r '.focused_pane_id // empty')
[ -n "$pane_id" ] || { echo "no focused pane in the invocation context" >&2; exit 1; }

resp=$("$herdr" pane get "$pane_id" 2>&1) || { echo "herdr pane get failed: $resp" >&2; exit 1; }
err=$(printf '%s' "$resp" | jq -r '.error.message // empty' 2>/dev/null || true)
[ -z "$err" ] || { echo "herdr: $err" >&2; exit 1; }

# `pane.get` answers `{"result": {"pane": {...}, "type": "pane_info"}}`: the
# record is under `.result.pane`, not `.result` itself.
pane=$(printf '%s' "$resp" | jq '.result.pane // .result')
agent=$(printf '%s' "$pane" | jq -r '.agent_session.agent // .agent // empty')
kind=$(printf  '%s' "$pane" | jq -r '.agent_session.kind  // empty')
value=$(printf '%s' "$pane" | jq -r '.agent_session.value // empty')

case "$agent" in
  claude | codex | pi | omp) ;;
  "") echo "pane $pane_id has no agent: focus a Claude Code, Codex, pi or omp pane" >&2; exit 1 ;;
  *)  echo "agent '$agent' in pane $pane_id is not one zoe reads (Claude Code, Codex, pi and omp)" >&2; exit 1 ;;
esac

case "$kind" in
  id | path) ;;
  "") cat >&2 <<MSG
Herdr has no session for this $agent pane.

  The integration reports it when a session begins. So: install the
  integration if it is missing, then start the agent in that pane again. A
  session that was already running when the integration was installed never
  reports one.

    herdr integration install $agent    (herdr integration status lists them)
MSG
     exit 1 ;;
  *)  echo "Herdr reports a $kind for this $agent pane, and the plugin expects an id or a path" >&2; exit 1 ;;
esac

printf '%s %s\n' "$agent" "$value"
