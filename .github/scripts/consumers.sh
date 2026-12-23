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
base=${CONSUMERS_URL:-https://github.com/FantasmaGlad}
library="$base/playdqmj1-core"
snapshot="$work/library/playdqmj1-core"
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
export CARGO_TARGET_DIR="$work/target" GIT_TERMINAL_PROMPT=0
status=0

take_snapshot() {
  mkdir -p "$snapshot" "$work/.cargo"
  cp -R "$root/Cargo.toml" "$root/crates" "$snapshot/"
  git -C "$snapshot" init --quiet
  git -C "$snapshot" add --all
  git -C "$snapshot" -c user.name=consumers -c user.email=consumers@example.org -c commit.gpgsign=false \
    commit --quiet --message snapshot
  revision=$(git -C "$snapshot" rev-parse HEAD)
  printf '[patch."%s"]\nplaydqmj1-core = { git = "file://%s", rev = "%s" }\n' "$library" "$snapshot" "$revision" \
    > "$work/.cargo/config.toml"
}

report() {
  local level=$1 repository=$2 text=$3
  echo "$repository: $text" | tee -a "$summary"
  echo >> "$summary"
  if [ -n "${GITHUB_ACTIONS:-}" ] && [ "$level" != notice ]; then
    echo "::$level title=$repository::$text"
  fi
}

field() {
  jq -er --arg name "$1" ".[] | select(.repository == \$name) | $2" "$list"
}

pinned() {
  { grep -F "git+$library?" "$work/$1/Cargo.lock" || true; } | sed -n 's/^.*#\([0-9a-f]\{40\}\)"$/\1/p' | sort -u
}

uses_this_library() {
  local folder=$1 manifest=$2 log=$3
  (cd "$folder" && cargo metadata --offline --format-version 1 --manifest-path "$manifest") \
    > "$log.json" 2>> "$log"
  if ! jq -e --arg source "git+file://$snapshot?rev=$revision#$revision" \
    '[.packages[] | select(.name == "playdqmj1-core") | .source] == [$source]' "$log.json" > /dev/null; then
    echo "$manifest: error: the required version refuses the one of this library" >> "$log"
    return 1
  fi
}

passes() {
  local name=$1 log=$2 command manifest arguments good=0 rows
  local -a words
  rows=$(field "$name" '.checks[] | [.command, .manifest, .arguments] | @tsv')
  while IFS=$'\t' read -r command manifest arguments; do
    read -ra words <<< "$arguments"
    case "$command" in
      check) words+=(--keep-going) ;;
      test) words+=(--no-fail-fast) ;;
      run) ;;
      *) echo "ERROR: $name: unknown command $command" >&2; exit 2 ;;
    esac
    (cd "$work/$name" && cargo fetch --manifest-path "$manifest") || exit 3
    uses_this_library "$work/$name" "$manifest" "$log" || { good=1; continue; }
    (cd "$work/$name" && cargo "$command" --offline --message-format short \
      --manifest-path "$manifest" "${words[@]}") 2>&1 | tee -a "$log" || good=1
  done <<< "$rows"
  return "$good"
}

judge() {
  local name=$1 accepted pin log="$work/$1.log"
  accepted=$(field "$name" '.accepted_break // "none"')
  pin=$(pinned "$name")
  if [[ ! $pin =~ ^[0-9a-f]{40}$ ]]; then
    echo "ERROR: $name does not pin one revision of this library: ${pin:-none}" >&2
    exit 1
  fi
  : > "$log"
  if passes "$name" "$log"; then
    report notice "$name" "passes against this revision"
    if [ "$accepted" != none ]; then
      report warning "$name" "the accepted break is over, set accepted_break to null in .github/consumers.json"
    fi
    return
  fi
  { echo '```'; grep -E '(^|: )error(\[|:)|^test .* FAILED$' "$log" | sed "s|^$work/$name/||" | sort -u; echo '```'; } | tee -a "$summary"
  if [ "$accepted" = "$pin" ]; then
    report warning "$name" "fails against this revision, the break is accepted until it leaves $pin"
    return
  fi
  report error "$name" "fails against this revision, to accept the break set accepted_break to \"$pin\" in .github/consumers.json"
  status=1
}

mkdir -p "$work"
take_snapshot
if [ "$#" = 0 ]; then
  listed=$(jq -er '.[].repository' "$list")
  mapfile -t names <<< "$listed"
else
  names=("$@")
fi
for name in "${names[@]}"; do
  field "$name" .checks > /dev/null || { echo "ERROR: $name is not in $list" >&2; exit 2; }
  if ! field "$name" .required > /dev/null && ! git ls-remote --exit-code "$base/$name" refs/heads/main > /dev/null; then
    report notice "$name" "is not public, nothing to check"
    continue
  fi
  git clone --quiet --depth 1 --branch main "$base/$name" "$work/$name"
  judge "$name"
done
exit "$status"
