#!/usr/bin/env bash
# Pane command: resolve the session of the pane this was opened from, and run
# `zoe` on it. Every failure is printed here and held until you press enter,
# since this terminal is what the user is looking at.
set -euo pipefail

root="${HERDR_PLUGIN_ROOT:-.}"

die() {
  printf '\n  %s\n\n' "$*" >&2
  read -r -p '  press enter to close ' _ || true
  exit 1
}

case "$OSTYPE" in
  msys* | cygwin*) get_zoe="cargo install zoetrope, or the Windows zip from https://github.com/furkankly/zoetrope/releases" ;;
  *) get_zoe="brew install furkankly/tap/zoetrope, or cargo install zoetrope" ;;
esac
command -v zoe >/dev/null 2>&1 || die "zoe is not on PATH ($get_zoe)"

if ! target=$(bash "$root/herdr/resolve.sh" 2>&1); then
  die "$target"
fi

# pi and omp arrived in zoe after the plugin did: a zoe that reads them names
# them in its help, and an older one is told to upgrade, not handed a session
# it cannot open.
case "${target%% *}" in
  pi | omp)
    zoe --help 2>/dev/null | grep -qw omp \
      || die "this zoe predates pi and omp; upgrade it to open this pane ($get_zoe)" ;;
esac

# The pane's agent is running, so ride the live edge; space and the scrubber
# go back.
zoe --provider "${target%% *}" --follow "${target#* }" \
  || die "zoe exited with status $? (zoe --provider ${target%% *} --follow ${target#* })"
