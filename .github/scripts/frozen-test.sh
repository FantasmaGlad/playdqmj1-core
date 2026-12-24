#!/usr/bin/env bash
set -euo pipefail

script="$(dirname "$(realpath "$0")")/frozen.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.org GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.org
cd "$work"
failures=0
frames=crates/proto/tests/proto
rules=crates/sim/tests/battle/versions.txt
source=crates/proto/src/frame.rs

write_version() {
  printf 'use core::fmt;\npub const PROTO_VERSION: u8 = %s;\n' "$1" > "$source"
}

check() {
  local name=$1 expected=$2 text=$3 change=$4 output status
  git reset --quiet --hard start
  "$change"
  git add --all
  git commit --quiet --allow-empty --message "$name"
  output=$("$script" HEAD^ 2>&1) && status=0 || status=$?
  if [ "$status" = "$expected" ] && grep -qF -- "$text" <<< "$output"; then
    echo "OK $name"
  else
    echo "ERROR $name: status $status, expected $expected and $text"
    echo "$output"
    failures=$((failures + 1))
  fi
}

nothing() { :; }
add_lines() { echo "server C 03" >> "$frames/vectors.txt"; echo "2 third" >> "$frames/tags.txt"; echo "2 bb" >> "$rules"; }
change_vector() { sed -i 's/02/ff/' "$frames/vectors.txt"; }
remove_vector() { sed -i 1d "$frames/vectors.txt"; }
change_tag() { sed -i 's/second/other/' "$frames/tags.txt"; }
change_vector_and_version() { change_vector; write_version 3; }
go_back() { change_vector; write_version 1; }
change_rules() { sed -i 's/aa/bb/' "$rules"; }
rename_vectors() { git mv "$frames/vectors.txt" "$frames/other.txt"; }
hide_version() { echo "pub const PROTO_VERSION: u8 = NEXT;" > "$source"; }

git init --quiet --initial-branch main
mkdir -p "$frames" "$(dirname "$rules")" "$(dirname "$source")"
printf 'client A 01\nserver B 02\n' > "$frames/vectors.txt"
printf '0 first\n1 second\n' > "$frames/tags.txt"
echo "1 aa" > "$rules"
write_version 2
git add --all
git commit --quiet --message start
git tag start

check "nothing changes" 0 "OK: frames and rules" nothing
check "lines are added" 0 "OK: frames and rules" add_lines
check "a frame changes alone" 1 "vectors.txt changes or removes 1 lines while PROTO_VERSION stays 2" change_vector
check "a frame leaves alone" 1 "vectors.txt changes or removes 1 lines" remove_vector
check "an event tag changes alone" 1 "tags.txt changes or removes 1 lines" change_tag
check "a frame changes with the version" 0 "OK: frames and rules" change_vector_and_version
check "the version goes back" 1 "PROTO_VERSION goes back from 2 to 1" go_back
check "a recorded version of the rules changes" 1 "versions.txt changes or removes 1 lines" change_rules
check "the frames move" 2 "vectors.txt is missing" rename_vectors
check "the version cannot be read" 2 "no PROTO_VERSION" hide_version
[ "$failures" = 0 ] || { echo "ERROR: $failures checks failed" >&2; exit 1; }
