#!/usr/bin/env bash
set -euo pipefail

scripts=$(dirname "$(realpath "$0")")
root=$(realpath "$scripts/../..")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="node $scripts/wasm-runner.mjs"
export CARGO_PROFILE_DEV_OPT_LEVEL=2

mkdir -p "$work/probe/src"
cp "$root/rust-toolchain.toml" "$work/probe/"
printf '[package]\nname = "probe"\nedition = "2024"\n' > "$work/probe/Cargo.toml"
cat > "$work/probe/src/lib.rs" <<'RUST'
#[test]
fn a_right_size() {
    assert_eq!(size_of::<usize>(), 4);
}

#[test]
fn a_wrong_size() {
    assert_eq!(size_of::<usize>(), 8);
}
RUST
if (cd "$work/probe" && CARGO_TARGET_DIR="$work/target" cargo test --lib --target wasm32-unknown-unknown) > "$work/log" 2>&1; then
  echo "ERROR: a test that fails on WebAssembly passes" >&2
  exit 1
fi
if ! grep -q 'a_wrong_size' "$work/log" || grep -q 'a_right_size' "$work/log"; then
  cat "$work/log" >&2
  echo "ERROR: the runner does not name the test that failed" >&2
  exit 1
fi

(cd "$root" && cargo test --workspace --exclude playdqmj1-core --tests --locked --target wasm32-unknown-unknown)
