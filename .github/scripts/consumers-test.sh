#!/usr/bin/env bash
set -euo pipefail

scripts=$(dirname "$(realpath "$0")")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.org GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.org
export CARGO_HOME="$work/cargo" RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
unset GITHUB_ACTIONS GITHUB_STEP_SUMMARY
origin="$work/origin"
library="$work/library"
runs=0
failures=0

check() {
  local name=$1 expected=$2 text output status missing=0
  shift 2
  runs=$((runs + 1))
  output=$(CONSUMERS_URL="file://$origin" "$library/.github/scripts/consumers.sh" "$work/run-$runs" "${chosen[@]}" 2>&1) && status=0 || status=$?
  for text in "$@"; do
    grep -qF -- "$text" <<< "$output" || missing=$((missing + 1))
  done
  if [ "$status" = "$expected" ] && [ "$missing" = 0 ]; then
    echo "OK $name"
  else
    echo "ERROR $name: status $status, $missing expected lines missing"
    echo "$output"
    failures=$((failures + 1))
  fi
}

package() {
  mkdir -p "$1/src"
  printf '[package]\nname = "%s"\nversion = "%s"\nedition = "2024"\n' "$2" "$3" > "$1/Cargo.toml"
}

commit() {
  git -C "$1" init --quiet --initial-branch main
  git -C "$1" add --all
  git -C "$1" commit --quiet --message test
}

write_library() {
  package "$library/crates/core" playdqmj1-core "$1"
  echo "$2" > "$library/crates/core/src/lib.rs"
}

write_list() {
  jq -n --argjson pin "$1" --argjson required "$2" '
    ["server", "client"] + (if $required == null then [] else ["studio"] end)
    | map({
        repository: "playdqmj1-\(.)",
        required: (. != "studio" or $required),
        accepted_break: (if . == "server" then $pin else null end),
        checks: [
          { command: "check", manifest: "Cargo.toml", arguments: "--workspace" },
          { command: "test", manifest: "Cargo.toml", arguments: "--workspace" }
        ]
      })
  ' > "$library/.github/consumers.json"
}

create_repositories() {
  local name
  mkdir -p "$library/.github/scripts"
  cp "$scripts/consumers.sh" "$library/.github/scripts/"
  printf '[workspace]\nmembers = ["crates/core"]\nresolver = "3"\n' > "$library/Cargo.toml"
  package "$origin/playdqmj1-core" playdqmj1-core 0.1.0
  echo "$intact" > "$origin/playdqmj1-core/src/lib.rs"
  commit "$origin/playdqmj1-core"
  pin=$(git -C "$origin/playdqmj1-core" rev-parse HEAD)
  for name in server client; do
    package "$origin/playdqmj1-$name" "playdqmj1-$name" 0.1.0
    printf '[dependencies]\nplaydqmj1-core = { version = "0.1.0", git = "file://%s", rev = "%s" }\n' \
      "$origin/playdqmj1-core" "$pin" >> "$origin/playdqmj1-$name/Cargo.toml"
    printf '#[test]\nfn %s_answers_one() {\n    assert_eq!(playdqmj1_core::%s(), 1);\n}\npub use playdqmj1_core::%s;\n' \
      "$name" "$name" "$name" > "$origin/playdqmj1-$name/src/lib.rs"
    (cd "$origin/playdqmj1-$name" && cargo generate-lockfile --quiet)
    commit "$origin/playdqmj1-$name"
  done
}

intact='pub fn server() -> u8 { 1 } pub fn client() -> u8 { 1 }'
broken='pub fn client() -> u8 { 1 }'
changed='pub fn server() -> u8 { 2 } pub fn client() -> u8 { 1 }'
passes='playdqmj1-server: passes against this revision'
fails='playdqmj1-server: fails against this revision'
chosen=()
create_repositories

write_library 0.1.0 "$intact"
write_list null null
check "a compatible library passes" 0 "$passes" "playdqmj1-client: passes against this revision"
write_library 0.1.0 "$broken"
check "a break is refused, named and does not hide the others" \
  1 "$fails" "src/lib.rs:5:" "set accepted_break to \"$pin\"" "playdqmj1-client: passes against this revision"
write_library 0.1.0 "$changed"
check "a change that only a test sees is refused and names the test" 1 "$fails" "test server_answers_one ... FAILED"
write_list "\"$pin\"" null
check "an accepted test failure passes and names the test" \
  0 "$fails, the break is accepted until it leaves $pin" "test server_answers_one ... FAILED"
write_library 0.1.0 "$broken"
check "an accepted break passes and is recalled" 0 "$fails, the break is accepted until it leaves $pin"
write_list "\"$(printf '0%.0s' {1..40})\"" null
check "a break accepted for another pin is refused" 1 "$fails"
write_library 0.1.0 "$intact"
write_list "\"$pin\"" null
check "a break that is over is recalled" 0 "$passes" "the accepted break is over"
write_library 0.2.0 "$intact"
write_list null null
check "a version that the consumers refuse is not taken for a success" 1 "$fails" "refuses the one of this library"
write_library 0.1.0 "$intact"
write_list null false
check "a consumer that is not public is skipped" 0 "playdqmj1-studio: is not public"
write_list null true
check "a required consumer that is missing is refused" 128 "playdqmj1-studio"
chosen=(playdqmj1-client)
check "one consumer is checked alone" 0 "playdqmj1-client: passes against this revision"
chosen=(playdqmj1-other)
check "a consumer that is not listed is refused" 2 "playdqmj1-other is not in"
exit "$((failures > 0))"
