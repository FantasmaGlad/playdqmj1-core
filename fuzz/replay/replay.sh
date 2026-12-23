#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: replay.sh <corpus folder>" >&2
  exit 2
fi

here=$(dirname "$(realpath "$0")")
manifest="$here/../Cargo.toml"
corpus=$(realpath "$1")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$here/../Cargo.lock" "$work/Cargo.lock"

metadata=$(cd "$here" && cargo metadata --manifest-path "$manifest" --no-deps --format-version 1)
targets=$(jq -er '.packages[] | select(.name == "playdqmj1-core-fuzz") | .targets[] | select(.kind == ["bin"]) | .name' <<< "$metadata")
folder=$(jq -er .target_directory <<< "$metadata")/wasm32-unknown-unknown/release

options=(
  --manifest-path "$manifest"
  --config "resolver.lockfile-path=\"$work/Cargo.lock\""
  --config "patch.crates-io.libfuzzer-sys.path=\"$here\""
)
(cd "$here" && cargo update "${options[@]}" libfuzzer-sys)
export CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true
(cd "$here" && cargo build "${options[@]}" --locked --release --bins --target wasm32-unknown-unknown)

status=0
while IFS= read -r target; do
  node "$here/replay.mjs" "$folder/$target.wasm" "$corpus/$target" || status=1
done <<< "$targets"
exit "$status"
