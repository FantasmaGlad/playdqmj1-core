#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
  echo "usage: consumers.sh <empty folder> [<repository> ...]" >&2
  exit 2
fi

root=$(realpath "$(dirname "$(realpath "$0")")/../..")
list="$root/.github/consumers.json"
work=$(realpath -m "$1")
shift
if [ -e "$work" ] && [ -n "$(ls -A "$work")" ]; then
  echo "ERROR: $work is not an empty folder" >&2
  exit 2
fi
base=${CONSUMERS_URL:-https://github.com/FantasmaGlad}
library="$base/playdqmj1-core"
snapshot="$work/library/playdqmj1-core"
graph="$work/graph.json"
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
export CARGO_TARGET_DIR="$work/target" GIT_TERMINAL_PROMPT=0
status=0

check_list() {
  if ! jq -e '
    length > 0 and all(.[];
      (.required | type == "boolean") and (.checks | length > 0) and
      all(.checks[]; .command | IN("check", "test", "run", "export")) and
      (.accepted_break | . == null or (
        (.revision | test("^[0-9a-f]{40}$")) and (.failures | length > 0 and all(.[]; type == "string"))
      ))
    )
  ' "$list" > /dev/null; then
    echo "ERROR: $list is malformed" >&2
    exit 2
  fi
}

field() {
  jq -er --arg name "$1" ".[] | select(.repository == \$name) | $2" "$list"
}

take_snapshot() {
  local address revision
  mkdir -p "$snapshot" "$work/revision/.cargo" "$work/pinned"
  cp -R "$root/Cargo.toml" "$root/crates" "$snapshot/"
  git -C "$snapshot" init --quiet
  git -C "$snapshot" add --all
  git -C "$snapshot" -c user.name=consumers -c user.email=consumers@example.org -c commit.gpgsign=false \
    commit --quiet --message snapshot
  address=$(jq -rn --arg path "$snapshot" '"file://" + ($path | split("/") | map(@uri) | join("/"))')
  revision=$(git -C "$snapshot" rev-parse HEAD)
  source="git+$address?rev=$revision#$revision"
  version=$(cargo metadata --no-deps --format-version 1 --manifest-path "$snapshot/Cargo.toml" \
    | jq -er '.packages[] | select(.name == "playdqmj1-core") | .version')
  printf '[patch."%s"]\nplaydqmj1-core = { git = "%s", rev = "%s" }\n' "$library" "$address" "$revision" \
    > "$work/revision/.cargo/config.toml"
}

report() {
  local level=$1 repository=$2 text=$3
  echo "$repository: $text" | tee -a "$summary"
  echo >> "$summary"
  if [ -n "${GITHUB_ACTIONS:-}" ] && [ "$level" != notice ]; then
    echo "::$level title=$repository::$text"
  fi
}

unproved() {
  report error "$1" "$2, nothing is proved"
  [ "$status" != 0 ] || status=3
}

quote() {
  [ -s "$2" ] || return 0
  { echo "$1"; echo '```'; cat "$2"; echo '```'; } | tee -a "$summary"
}

pinned() {
  { grep -F "git+$library?" "$1/Cargo.lock" || true; } | sed -n 's/^.*#\([0-9a-f]\{40\}\)"$/\1/p' | sort -u
}

resolve() {
  local folder=$1 manifest=$2
  if (cd "$folder" && cargo fetch --manifest-path "$manifest") > "$work/log" 2>&1; then
    (cd "$folder" && cargo metadata --offline --format-version 1 --manifest-path "$manifest") > "$graph"
    return
  fi
  cat "$work/log"
  if grep -qE '^error: (failed to select a version|no matching package)' "$work/log"; then
    echo "$manifest: $(sed -n '/^error: /,$p' "$work/log" | tr -s ' \n' ' ')" > "$work/names"
  else
    unreachable=1
  fi
  return 1
}

uses_this_library() {
  local manifest=$1 kept
  if ! jq -e --arg source "$source" 'any(.packages[]; .name == "playdqmj1-core" and .source == $source)' "$graph" > /dev/null; then
    echo "$manifest: the required version refuses the one of this library, $version" | tee "$work/names"
    return 1
  fi
  kept=$(jq -r --arg library "git+$library?" \
    '[.packages[] | select((.source // "") | startswith($library)) | .name] | unique | join(" ")' "$graph")
  if [ -n "$kept" ]; then
    echo "$manifest: the published $kept stays beside this library" | tee "$work/names"
    return 1
  fi
}

write_export() {
  local folder=$1 template=$2 project="$1.export" text crate path
  shift 2
  if [ ! -f "$folder/$template" ]; then
    echo "$template: no such file" | tee "$work/names"
    return 1
  fi
  text=$(< "$folder/$template")
  mkdir -p "$project/src"
  cp "$folder/Cargo.lock" "$project/"
  printf '[package]\nname = "export"\nversion = "0.0.0"\nedition = "2024"\n[workspace]\n[dependencies]\n' > "$project/Cargo.toml"
  for crate in "$@"; do
    if ! path=$(jq -er --arg name "playdqmj1-$crate" \
      '.packages[] | select(.name == $name) | .manifest_path | rtrimstr("/Cargo.toml")' "$graph"); then
      echo "$template: this library has no playdqmj1-$crate" | tee "$work/names"
      return 1
    fi
    printf 'playdqmj1-%s = { path = %s }\n' "$crate" "$(jq -n --arg path "$path" '$path')" >> "$project/Cargo.toml"
    text=${text//"@${crate^^}@"/"$path"}
  done
  printf '%s\n' "$text" > "$project/src/main.rs"
}

run_command() {
  local side=$1 folder=$2 command=$3 manifest=$4 place=$2
  local -a words
  read -ra words <<< "$5"
  resolve "$folder" "$manifest" || return 1
  [ "$side" = pinned ] || uses_this_library "$manifest" || return 1
  case "$command" in
    check) words+=(--keep-going) ;;
    test) words+=(--no-fail-fast) ;;
    export)
      write_export "$folder" "${words[@]}" || return 1
      place="$folder.export" command=check manifest=Cargo.toml words=(--keep-going)
      ;;
  esac
  (cd "$place" && cargo "$command" --offline --message-format short --manifest-path "$manifest" "${words[@]}") \
    < /dev/null 2>&1 | tee "$work/log" && return
  [ "$place" != "$folder" ] || place=$(jq -er .workspace_root "$graph")
  name_failures "$place" < "$work/log" > "$work/names"
  return 1
}

name_failures() {
  local place=$1 line path text section=run
  local -a tests=()
  local running='^ +Running (unittests )?([^ ]+) \(.*/([^/]+)-[0-9a-f]+\)$' documentation='^ +Doc-tests (.+)$'
  local located='^(.+):([0-9]+):[0-9]+: (error.*)$' ended="process didn't exit successfully: .* (\\([^\`]+\\))\$"
  local target="^    \`(-.*)\`\$" listed='^    ([^ ].*)$' failed='^error(\[|:)'
  local cargo_summary='^error: (could not compile |[0-9]+ targets? failed:|(doc)?test failed, to rerun |aborting due to )'
  while IFS= read -r line; do
    if [[ $line =~ $running ]]; then
      section="${BASH_REMATCH[3]} ${BASH_REMATCH[2]}"
    elif [[ $line =~ $documentation ]]; then
      section="${BASH_REMATCH[1]} documentation"
    elif [[ $line =~ $located ]]; then
      path=${BASH_REMATCH[1]} text="${BASH_REMATCH[1]}: ${BASH_REMATCH[3]}"
      [[ $path = /* ]] || path="$place/$path"
      echo "$text: $(sed -n "${BASH_REMATCH[2]}s/^[[:space:]]*//p" "$path")"
    elif [[ $line =~ $ended ]]; then
      echo "$section: ${BASH_REMATCH[1]}"
    elif [[ $line =~ $target ]]; then
      echo "target: ${BASH_REMATCH[1]}"
    elif [ "$line" = failures: ]; then
      tests=()
    elif [[ $line =~ $listed ]]; then
      tests+=("$section: test ${BASH_REMATCH[1]}")
    elif [[ $line = "test result: FAILED."* ]]; then
      printf '%s\n' "${tests[@]}"
    elif [[ $line =~ $failed && ! $line =~ $cargo_summary ]]; then
      echo "$line"
    fi
  done
}

run_checks() {
  local side=$1 folder="$work/$1/$2" command manifest arguments rows line sources
  rows=$(field "$2" '.checks[] | [.command, .manifest, .arguments] | @tsv')
  unreachable=0
  : > "$work/$side.names"
  : > "$work/$side.end"
  while IFS=$'\t' read -r command manifest arguments; do
    : > "$work/names"
    echo '{"packages": []}' > "$graph"
    if run_command "$side" "$folder" "$command" "$manifest" "$arguments" || [ "$unreachable" != 0 ]; then
      continue
    fi
    if [ ! -s "$work/names" ]; then
      echo "cargo $command $manifest $arguments: fails" > "$work/names"
      tail -n 20 "$work/log" >> "$work/$side.end"
    fi
    sources=$(jq -r '.packages[] | select(.name == "playdqmj1-core") | .manifest_path | rtrimstr("crates/core/Cargo.toml")' "$graph")
    while IFS= read -r line; do
      line=${line//"$folder"/.}
      echo "${line//"${sources:-$folder}"/library/}"
    done < "$work/names" >> "$work/$side.names"
  done <<< "$rows"
  LC_ALL=C sort -u -o "$work/$side.names" "$work/$side.names"
}

compare() {
  local name=$1 pin=$2 accepted=$3
  git -C "$work/revision/$name" worktree add --quiet --detach "$work/pinned/$name"
  run_checks pinned "$name"
  if [ "$unreachable" != 0 ]; then
    unproved "$name" "cargo cannot download what the pinned revision needs"
    : > "$work/pinned.names"
  fi
  LC_ALL=C comm -12 "$work/revision.names" "$work/pinned.names" > "$work/own"
  LC_ALL=C comm -23 "$work/revision.names" "$work/pinned.names" > "$work/caused"
  LC_ALL=C comm -23 "$work/caused" "$accepted" > "$work/refused"
  quote "$name, end of the log:" "$work/revision.end"
  quote "$name, failures with this revision and with the pinned one:" "$work/own"
  quote "$name, failures with this revision only:" "$work/caused"
  if [ -s "$work/own" ]; then
    report error "$name" "already fails with $pin, the revision it pins, which no accepted_break covers"
    status=1
  fi
  if [ -s "$work/refused" ]; then
    jq -nR --arg revision "$pin" '{revision: $revision, failures: [inputs]}' "$work/caused" > "$work/value"
    quote "$name, value of accepted_break that accepts these failures:" "$work/value"
    report error "$name" "fails against this revision, to accept the break set accepted_break in .github/consumers.json"
    status=1
  elif [ -s "$work/caused" ]; then
    report warning "$name" "fails against this revision, the break is accepted until it leaves $pin"
  fi
}

judge() {
  local name=$1 accepted pin
  pin=$(pinned "$work/revision/$name")
  if [[ ! $pin =~ ^[0-9a-f]{40}$ ]]; then
    unproved "$name" "it does not pin one revision of this library: ${pin//$'\n'/ }"
    return
  fi
  jq -r --arg name "$name" --arg pin "$pin" \
    '.[] | select(.repository == $name) | .accepted_break | select(.revision == $pin) | .failures[]' "$list" \
    | LC_ALL=C sort -u > "$work/accepted"
  run_checks revision "$name"
  if [ "$unreachable" != 0 ]; then
    unproved "$name" "cargo cannot download what it needs"
    return
  fi
  if [ -s "$work/revision.names" ]; then
    compare "$name" "$pin" "$work/accepted"
  else
    report notice "$name" "passes against this revision"
  fi
  accepted=$(field "$name" '.accepted_break | tojson')
  LC_ALL=C comm -13 "$work/revision.names" "$work/accepted" > "$work/over"
  if [ "$accepted" != null ] && [ ! -s "$work/revision.names" ]; then
    report warning "$name" "the accepted break is over, set accepted_break to null in .github/consumers.json"
  elif [ -s "$work/over" ]; then
    quote "$name, accepted failures that are over:" "$work/over"
    report warning "$name" "some accepted failures are over, remove them from accepted_break in .github/consumers.json"
  fi
}

check_list
mkdir -p "$work"
take_snapshot
if [ "$#" = 0 ]; then
  listed=$(jq -er '.[].repository' "$list")
  mapfile -t names <<< "$listed"
else
  names=("$@")
fi
for name in "${names[@]}"; do
  required=$(field "$name" '.required | tostring') || { echo "ERROR: $name is not in $list" >&2; exit 2; }
  git ls-remote --exit-code "$base/$name" refs/heads/main > /dev/null && reached=0 || reached=$?
  if [ "$reached" = 2 ] && [ "$required" = false ]; then
    report notice "$name" "has no main branch yet, nothing to check"
  elif [ "$reached" = 2 ]; then
    unproved "$name" "it has no main branch"
  elif [ "$reached" != 0 ] || ! git clone --quiet --depth 1 --branch main "$base/$name" "$work/revision/$name"; then
    unproved "$name" "the repository cannot be read"
  else
    judge "$name"
  fi
done
exit "$status"
