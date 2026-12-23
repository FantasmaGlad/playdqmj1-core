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
export CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true

mkdir -p "$work/probe/src" "$work/inputs"
cp "$here/../../rust-toolchain.toml" "$work/probe/"
printf '[package]\nname = "probe"\nedition = "2024"\n[dependencies]\nlibfuzzer-sys = { path = "%s" }\n' "$here" > "$work/probe/Cargo.toml"
cat > "$work/probe/src/main.rs" <<'RUST'
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    assert!(data != b"refused");
    let _ = std::hint::black_box(data[0]) + 128;
});
RUST
printf accepted > "$work/inputs/accepted"
printf refused > "$work/inputs/refused"
printf '\377' > "$work/inputs/overflow"
(cd "$work/probe" && CARGO_TARGET_DIR="$work/target" cargo build --quiet --release --target wasm32-unknown-unknown)
if node "$here/replay.mjs" "$work/target/wasm32-unknown-unknown/release/probe.wasm" "$work/inputs" > "$work/log" 2>&1 \
  || ! grep -q '/refused: ' "$work/log" || ! grep -q '/overflow: ' "$work/log" || ! grep -q ': 3 inputs, 2 failures$' "$work/log"; then
  cat "$work/log" >&2
  echo "ERROR: the replay does not refuse the inputs that fail" >&2
  exit 1
fi

metadata=$(cd "$here" && cargo metadata --manifest-path "$manifest" --no-deps --format-version 1)
targets=$(jq -er '.packages[] | select(.name == "playdqmj1-core-fuzz") | .targets[] | select(.kind == ["bin"]) | .name' <<< "$metadata")
folder=$(jq -er .target_directory <<< "$metadata")/wasm32-unknown-unknown/release

options=(
  --manifest-path "$manifest"
  --config "resolver.lockfile-path=\"$work/Cargo.lock\""
  --config "patch.crates-io.libfuzzer-sys.path=\"$here\""
)
(cd "$here" && cargo update "${options[@]}" libfuzzer-sys)
(cd "$here" && cargo build "${options[@]}" --locked --release --bins --target wasm32-unknown-unknown)

status=0
while IFS= read -r target; do
  node "$here/replay.mjs" "$folder/$target.wasm" "$corpus/$target" || status=1
done <<< "$targets"
exit "$status"
