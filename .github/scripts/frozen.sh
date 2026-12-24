#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit

if [ "$#" -ne 1 ]; then
  echo "usage: frozen.sh <commit before the change>" >&2
  exit 2
fi

base=$(git merge-base "$1" HEAD)
cd "$(git rev-parse --show-toplevel)"
FRAMES=(crates/proto/tests/proto/vectors.txt crates/proto/tests/proto/tags.txt)
RULES=crates/sim/tests/battle/versions.txt
failures=0

fail() {
  echo "ERROR: $*" >&2
  failures=$((failures + 1))
}

protocol() {
  local text version
  text=$(git show "$1:crates/proto/src/frame.rs")
  version=$(sed -n 's/^pub const PROTO_VERSION: u8 = \([0-9]\{1,3\}\);$/\1/p' <<< "$text")
  [[ $version =~ ^[0-9]+$ ]] || { echo "ERROR: no PROTO_VERSION in $1" >&2; exit 2; }
  echo "$version"
}

changes() {
  local counts
  git cat-file -e "HEAD:$1" || { echo "ERROR: $1 is missing" >&2; exit 2; }
  counts=$(git diff --no-ext-diff --no-renames --numstat "$base" HEAD -- "$1")
  cut -f 1,2 <<< "${counts:-0	0}"
}

before=$(protocol "$base")
after=$(protocol HEAD)
[ "$after" -ge "$before" ] || fail "PROTO_VERSION goes back from $before to $after"
for file in "${FRAMES[@]}"; do
  counts=$(changes "$file")
  if [ "$counts" != "0	0" ] && [ "$after" = "$before" ]; then
    fail "$file changes (${counts/	/ lines added, } removed) while PROTO_VERSION stays $after"
  fi
done
lost=$(changes "$RULES" | cut -f 2)
[ "$lost" = 0 ] || fail "$RULES changes or removes $lost lines, a new version of the rules adds one"
[ "$failures" = 0 ] || exit 1
echo "OK: frames and rules since $base"
