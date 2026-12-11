#!/bin/sh
# The loop on a made-up workbench: a case closes, and the next analysis is served the rule it found.
#
#   sh ea/demo/loop.sh
#
# Run it from anywhere in the repository; the first run builds ea with cargo. It works on a copy in
# a temporary folder and leaves ea/demo/ as it is: workbench/ holds one pump case, tested and not yet
# closed, and close/ the files that closing it changes (its verdicts, its tags, and the rule the
# engineer approved). EA may name a built ea to run instead of cargo. What it prints is pinned in
# ea/demo/loop.txt, which ea/tests/demo.rs checks.
set -eu
here=$(cd "$(dirname "$0")" && pwd -P)
manifest="$here/../../Cargo.toml"
unset EA_ROOT
work=$(mktemp -d "${TMPDIR:-/tmp}/ea-demo.XXXXXX")
trap 'rm -rf "$work"' EXIT
cp -R "$here/workbench/." "$work"
cd "$work"

ea() {
  printf '$ ea %s\n' "$*"
  if [ -n "${EA:-}" ]; then "$EA" "$@"; else cargo run --quiet --manifest-path "$manifest" --bin ea -- "$@"; fi
  echo
}
say() { printf '# %s\n\n' "$*"; }

say "A made-up workbench: one pump case, tested but not closed. What has the workbench learned?"
ea lessons --machine centrifugal-pump
say "The case closes: its verdicts go in, and the engineer approves the rule it found."
cp -R "$here/close/." "$work"
ea write
ea check
say "The next analysis, on another pump, asks first:"
ea lessons --machine centrifugal-pump
ea like --record pump-b
