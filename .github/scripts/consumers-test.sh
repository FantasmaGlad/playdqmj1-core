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
folder=
runs=0
failures=0

check() {
  local name=$1 expected=$2 text output status wrong=()
  shift 2
  runs=$((runs + 1))
  output=$(CONSUMERS_URL="file://$origin" "$library/.github/scripts/consumers.sh" "${folder:-$work/run-$runs}" "${chosen[@]}" 2>&1) \
    && status=0 || status=$?
  for text in "$@"; do
    case "$text" in
      "not "*) ! grep -qF -- "${text#not }" <<< "$output" || wrong+=("$text") ;;
      *) grep -qF -- "$text" <<< "$output" || wrong+=("$text") ;;
    esac
  done
  if [ "$status" = "$expected" ] && [ "${#wrong[@]}" = 0 ]; then
    echo "OK $name"
  else
    echo "ERROR $name: status $status, expected $expected"
    printf 'wrong: %s\n' "${wrong[@]}"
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
  printf '%s\n' "$2" > "$library/crates/core/src/lib.rs"
  printf '%s' "${3:-$manifest}" >> "$library/crates/core/Cargo.toml"
}

consumer() {
  local path="$origin/playdqmj1-$1" options=${3:-}
  package "$path" "playdqmj1-$1" 0.1.0
  printf '[dependencies]\nplaydqmj1-core = { version = "0.1.0", git = "file://%s", rev = "%s"%s }\n' \
    "$origin/playdqmj1-core" "$pin" "$options" >> "$path/Cargo.toml"
  printf '%s\n' "$2" > "$path/src/lib.rs"
}

publish() {
  local path="$origin/playdqmj1-$1"
  (cd "$path" && cargo generate-lockfile --quiet)
  commit "$path"
}

entry() {
  jq -n --arg name "playdqmj1-$1" --argjson accepted "$2" --argjson checks "$3" --argjson required "${4:-true}" \
    '{repository: $name, required: $required, accepted_break: $accepted, checks: $checks}'
}

accept() {
  jq -n --arg revision "$1" '{revision: $revision, failures: $ARGS.positional}' --args "${@:2}"
}

write_list() {
  jq -s . <<< "$*" > "$library/.github/consumers.json"
}

create_library() {
  mkdir -p "$library/.github/scripts"
  cp "$scripts/consumers.sh" "$library/.github/scripts/"
  printf '[workspace]\nmembers = ["crates/*"]\nresolver = "3"\n' > "$library/Cargo.toml"
  package "$library/crates/sim" playdqmj1-sim 0.1.0
  mkdir "$library/crates/sim/tests"
  echo 'pub fn scene() -> u8 { 1 }' | tee "$library/crates/sim/tests/scene.rs" > "$library/crates/sim/src/lib.rs"
  write_library 0.1.0 "$intact"
  mkdir "$origin"
  cp -r "$library" "$origin/playdqmj1-core"
  rm -r "$origin/playdqmj1-core/.github"
  commit "$origin/playdqmj1-core"
  pin=$(git -C "$origin/playdqmj1-core" rev-parse HEAD)
}

create_consumers() {
  local name
  for name in server client; do
    consumer "$name" "#[test] fn ${name}_answers_one() { assert_eq!(playdqmj1_core::$name(), 1); }
pub use playdqmj1_core::$name;"
    publish "$name"
  done
}

manifest='[dependencies]
playdqmj1-sim = { path = "../sim" }
[features]
extra = []
'
intact='pub fn server() -> u8 { 1 }
pub fn client() -> u8 { 1 }
pub fn both() -> u8 { playdqmj1_sim::scene() }'
broken=${intact/pub fn server/fn server}
changed=${intact/server() -> u8 { 1/server() -> u8 { 2}
usual='[{"command": "check", "manifest": "Cargo.toml", "arguments": "--workspace"}, {"command": "test", "manifest": "Cargo.toml", "arguments": "--workspace"}]'
testing='[{"command": "test", "manifest": "Cargo.toml", "arguments": ""}]'
running='[{"command": "run", "manifest": "Cargo.toml", "arguments": ""}]'
passes='playdqmj1-server: passes against this revision'
refused='playdqmj1-server: fails against this revision, to accept the break'
chosen=()
create_library
create_consumers
client=$(entry client null "$usual")

check_verdicts() {
  local use="src/lib.rs: error[E0603]: function \`server\` is private: private function: pub use playdqmj1_core::server;"
  write_list "$(entry server null "$usual")" "$client"
  check "a compatible library passes" 0 "$passes" "playdqmj1-client: passes against this revision"
  write_library 0.1.0 "$broken"
  check "a break is refused, named and does not hide the others" \
    1 "$refused" "$use" "\"revision\": \"$pin\"" "playdqmj1-client: passes against this revision"
  write_library 0.1.0 "$changed"
  check "a change that only a test sees is refused and names the test" 1 "$refused" "playdqmj1_server src/lib.rs: test server_answers_one"
  write_library 0.2.0 "$intact"
  check "a version that the consumers refuse is not taken for a success" 1 "$refused" "refuses the one of this library, 0.2.0"
  write_library 0.1.0 "$intact"
}

check_accepted_breaks() {
  local test='playdqmj1_server src/lib.rs: test server_answers_one' other
  other=$(printf '0%.0s' {1..40})
  write_library 0.1.0 "$changed"
  write_list "$(entry server "$(accept "$pin" "$test" 'target: --lib')" "$usual")" "$client"
  check "the accepted failures pass and are recalled" 0 "$test" "playdqmj1-server: fails against this revision, the break is accepted until it leaves $pin"
  write_list "$(entry server "$(accept "$pin" "$test" 'target: --lib' gone)" "$usual")"
  check "an accepted failure that is over is recalled" 0 "some accepted failures are over" "gone"
  write_list "$(entry server "$(accept "$other" "$test" 'target: --lib')" "$usual")"
  check "a break accepted for another pin is refused" 1 "$refused"
  write_list "$(entry server "$(accept "$pin" "$test")" "$usual")"
  check "a failure beside the accepted one is refused" 1 "$refused" 'target: --lib'
  write_library 0.1.0 "$broken"
  write_list "$(entry server "$(accept "$pin" "$test" 'target: --lib')" "$usual")"
  check "another break than the accepted one is refused" 1 "$refused" "error[E0603]"
  write_library 0.1.0 "$intact"
  check "a break that is over is recalled" 0 "$passes" "the accepted break is over, set accepted_break to null"
  write_list "$(entry server "$(jq -n --arg pin "$pin" '$pin')" "$usual")"
  check "a break that names no failure is refused" 2 "consumers.json is malformed"
  write_list "$(entry server "$(accept "$pin")" "$usual")"
  check "an empty list of failures is refused" 2 "consumers.json is malformed"
}

check_commands() {
  consumer runner ''
  echo 'fn main() { assert_eq!(playdqmj1_core::server(), 1); }' > "$origin/playdqmj1-runner/src/main.rs"
  publish runner
  write_library 0.1.0 "$changed"
  write_list "$(entry runner null "$running")"
  check "a program that panics is refused with the end of its log" 1 \
    "playdqmj1-runner, end of the log:" "cargo run Cargo.toml : fails" "playdqmj1-runner: fails against this revision, to accept"
  write_list "$(entry runner "$(accept "$pin" "cargo run Cargo.toml : fails")" "$running")"
  check "a program that panics can be accepted" 0 "playdqmj1-runner: fails against this revision, the break is accepted"
  write_list "$(entry runner null '[{"command": "walk", "manifest": "Cargo.toml", "arguments": ""}]')"
  check "an unknown command is refused" 2 "consumers.json is malformed"
  write_list "$(entry runner null '[]')"
  check "a consumer without check is refused" 2 "consumers.json is malformed"
  write_list "$(entry server null "$(jq -c 'reverse' <<< "$usual")")"
  check "a failure of the first check outlives the next one" 1 "$refused"
  write_list "$(entry server null "$usual")"
  check "a failure of the last check is seen" 1 "$refused"
  consumer reader '#[test] fn server() { assert_eq!(playdqmj1_core::server(), 1); }'
  echo 'fn main() { std::io::read_to_string(std::io::stdin()).unwrap(); }' > "$origin/playdqmj1-reader/src/main.rs"
  publish reader
  write_list "$(entry reader null "$(jq -s add <<< "$running $testing")")"
  check "a program that reads its input does not hide the next check" 1 "playdqmj1_reader src/lib.rs: test server"
}

check_every_failure() {
  local many="$origin/playdqmj1-many"
  local both=("apart/src/lib.rs: error[E0603]" "beside/src/lib.rs: error[E0603]: function \`server\` is private: private function: playdqmj1_core::server()")
  consumer many '#[test] fn dies() { if playdqmj1_core::server() == 2 { std::process::abort() } }'
  mkdir "$many/tests"
  echo '#[test] fn same() { assert_eq!(playdqmj1_core::server(), 1); }' | tee "$many/tests/first.rs" > "$many/tests/second.rs"
  package "$many/apart" apart 0.1.0
  printf '[dependencies]\nplaydqmj1-core = { git = "file://%s", rev = "%s" }\n' "$origin/playdqmj1-core" "$pin" >> "$many/apart/Cargo.toml"
  echo 'pub use playdqmj1_core::server;' > "$many/apart/src/lib.rs"
  package "$many/beside" beside 0.1.0
  tail -n 2 "$many/apart/Cargo.toml" >> "$many/beside/Cargo.toml"
  printf 'pub fn one() -> u8 {\n    playdqmj1_core::server()\n}\n' > "$many/beside/src/lib.rs"
  printf '[workspace]\nmembers = ["apart", "beside"]\n' >> "$many/Cargo.toml"
  publish many
  write_list "$(entry many null "$testing")"
  check "every target that fails is named" 1 "playdqmj1_many src/lib.rs: (signal: 6, SIGABRT: process abort signal)" \
    "first tests/first.rs: test same" "second tests/second.rs: test same" 'target: --test second'
  write_library 0.1.0 "$broken"
  write_list "$(entry many null "$(jq -c 'map(select(.command == "check"))' <<< "$usual")")"
  CARGO_BUILD_JOBS=1 check "every package that does not compile is named" 1 "${both[@]}"
  write_list "$(entry many null "$(jq -c '[.[0], .[0]] | .[0].arguments = "-p apart" | .[1].arguments = "-p beside"' <<< "$usual")")"
  check "the failures of every check are named" 1 "${both[@]}"
  write_library 0.1.0 "$intact"
}

check_resolution() {
  consumer feature 'pub use playdqmj1_core::server;' ', features = ["extra"]'
  publish feature
  write_library 0.1.0 "$intact" "${manifest/extra = \[\]/}"
  write_list "$(entry feature null "$testing")" "$client"
  check "a feature that is gone is a break and does not stop the others" 1 \
    "playdqmj1-feature: fails against this revision, to accept" "does not have that feature" "playdqmj1-client: passes"
  write_library 0.1.0 "$intact"
  consumer direct 'pub use playdqmj1_core::server; pub use playdqmj1_sim::scene;'
  printf 'playdqmj1-sim = { git = "file://%s", rev = "%s" }\n' "$origin/playdqmj1-core" "$pin" >> "$origin/playdqmj1-direct/Cargo.toml"
  publish direct
  write_list "$(entry direct null "$testing")"
  check "a published crate that stays in the graph is refused" 1 "the published playdqmj1-sim stays beside this library"
}

check_own_failures() {
  consumer already '#[test] fn never() { assert_eq!(playdqmj1_core::client(), 3); }
#[test] fn server() { assert_eq!(playdqmj1_core::server(), 1); }'
  publish already
  write_list "$(entry already null "$testing")"
  check "a consumer that fails by itself is refused and told apart" 1 "playdqmj1-already: already fails with $pin" "not to accept the break"
  write_list "$(entry already "$(accept "$pin" 'playdqmj1_already src/lib.rs: test never' 'target: --lib')" "$testing")"
  check "a consumer that fails by itself cannot be accepted" 1 "playdqmj1-already: already fails with $pin"
  write_library 0.1.0 "$changed"
  write_list "$(entry already null "$testing")"
  check "a break is told apart from the failures of the consumer" 1 "already fails with $pin" \
    "playdqmj1-already: fails against this revision, to accept" "$(printf '"failures": [\n    "playdqmj1_already src/lib.rs: test server"\n  ]')"
  write_library 0.1.0 "$intact"
}

check_reach() {
  local lost="$origin/lost" locked other
  other=$(printf '1%.0s' {1..40})
  package "$lost" lost 0.1.0
  echo 'pub fn lost() {}' > "$lost/src/lib.rs"
  commit "$lost"
  consumer remote 'pub use playdqmj1_core::server;'
  printf 'lost = { git = "file://%s" }\n' "$lost" >> "$origin/playdqmj1-remote/Cargo.toml"
  publish remote
  rm -rf "$lost" "$CARGO_HOME/git"
  write_list "$(entry remote null "$testing")" "$client"
  check "a download that fails is neither a break nor a success" 3 \
    "playdqmj1-remote: cargo cannot download what it needs, nothing is proved" "not to accept the break" "playdqmj1-client: passes"
  write_list "$(entry studio null "$testing" false)" "$client"
  check "an optional repository that cannot be read is an error" 3 \
    "playdqmj1-studio: the repository cannot be read, nothing is proved" "playdqmj1-client: passes"
  git init --quiet --initial-branch main "$origin/playdqmj1-studio"
  check "an optional repository without main is skipped" 0 "playdqmj1-studio: has no main branch yet, nothing to check"
  write_list "$(entry studio null "$testing")" "$client"
  check "a required repository without main is an error" 3 "playdqmj1-studio: it has no main branch, nothing is proved"
  consumer studio '#[test] fn studio() { assert_eq!(playdqmj1_core::server(), 1); }'
  publish studio
  write_library 0.1.0 "$changed"
  write_list "$(entry studio null "$testing" false)"
  check "an optional repository with main is checked" 1 "playdqmj1-studio: fails against this revision"
  write_library 0.1.0 "$intact"
  write_list "$(entry studio null "$testing" '"no"')"
  check "a list that does not say whether a repository is required is refused" 2 "consumers.json is malformed"
  consumer twice 'pub use playdqmj1_core::server;'
  publish twice
  locked=$(< "$origin/playdqmj1-twice/Cargo.lock")
  echo "${locked//"$pin"/"$other"}" >> "$origin/playdqmj1-twice/Cargo.lock"
  commit "$origin/playdqmj1-twice"
  write_list "$(entry twice null "$testing")" "$client"
  check "two pinned revisions are refused" 3 "playdqmj1-twice: it does not pin one revision of this library: " "$pin" "$other" "playdqmj1-client: passes"
}

check_export() {
  local template="$origin/playdqmj1-writer/tools/scene.rs" sim="$library/crates/sim"
  local exporting='[{"command": "export", "manifest": "Cargo.toml", "arguments": "tools/scene.rs sim"}]'
  consumer writer 'pub use playdqmj1_core::server;'
  mkdir "${template%/*}"
  printf '#[path = "@SIM@/tests/scene.rs"]\nmod fixture;\nfn main() {\n    assert_eq!(fixture::scene(), playdqmj1_sim::scene());\n}\n' > "$template"
  publish writer
  write_list "$(entry writer null "$exporting")"
  check "a source that includes the tests of this library compiles" 0 "playdqmj1-writer: passes against this revision"
  echo 'pub fn renamed() -> u8 { 1 }' > "$sim/tests/scene.rs"
  check "a test helper that such a source needs is refused when it goes" 1 "playdqmj1-writer: fails against this revision, to accept" \
    "src/main.rs: error[E0425]: cannot find function \`scene\` in module \`fixture\`"
  cp "$sim/src/lib.rs" "$sim/tests/scene.rs"
  write_list "$(entry writer null "${exporting/scene.rs/gone.rs}")"
  check "such a source that is absent is a failure of the consumer" 1 "tools/gone.rs: no such file" "already fails with $pin"
  write_list "$(entry writer null "${exporting/ sim/ save}")"
  check "a crate that such a source needs and that is absent is refused" 1 "tools/scene.rs: this library has no playdqmj1-save"
}

check_folder() {
  write_list "$(entry server null "$usual")" "$client"
  folder="$work/with a space & more"
  check "a folder with a space is accepted" 0 "$passes"
  check "a folder that is not empty is refused" 2 "is not an empty folder"
  folder=
  chosen=(playdqmj1-client)
  check "one consumer is checked alone" 0 "playdqmj1-client: passes against this revision" "not playdqmj1-server"
  chosen=(playdqmj1-client playdqmj1-server)
  check "every named consumer is checked" 0 "playdqmj1-client: passes against this revision" "$passes"
  chosen=(playdqmj1-other)
  check "a consumer that is not listed is refused" 2 "playdqmj1-other is not in"
  chosen=()
}

check_annotations() {
  local text output
  write_library 0.1.0 "$changed"
  write_list "$(entry server null "$usual")" "$client"
  export GITHUB_ACTIONS=true GITHUB_STEP_SUMMARY="$work/summary"
  check "a break is an annotation, a success is not" 1 "::error title=playdqmj1-server::fails against this revision" "not ::notice"
  output=$(< "$GITHUB_STEP_SUMMARY")
  unset GITHUB_ACTIONS GITHUB_STEP_SUMMARY
  for text in "$refused" "test server_answers_one" "\"revision\": \"$pin\"" "playdqmj1-client: passes against this revision"; do
    runs=$((runs + 1))
    if grep -qF -- "$text" <<< "$output"; then
      echo "OK the summary holds: $text"
    else
      echo "ERROR the summary does not hold: $text"
      failures=$((failures + 1))
    fi
  done
  write_library 0.1.0 "$intact"
}

check_verdicts
check_accepted_breaks
check_commands
check_every_failure
check_resolution
check_own_failures
check_reach
check_export
check_folder
check_annotations
echo "$runs checks, $failures failures"
exit "$((failures > 0))"
