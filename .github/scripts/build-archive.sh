#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: build-archive.sh <checkout> <output directory>" >&2
  exit 2
fi

scripts=$(dirname "$(realpath "$0")")
checkout=$(realpath "$1")
out=$(realpath -m "$2")
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$checkout/Cargo.toml" | head -n 1)

changes=$(git -C "$checkout" status --porcelain --untracked-files=all)
if [ -n "$changes" ]; then
  echo "ERROR: $checkout differs from its commit, a release is built from a commit only:" >&2
  echo "$changes" >&2
  exit 1
fi

mkdir -p "$out"
"$scripts/source-tar.sh" "$checkout" HEAD "$version" | gzip -9 -n > "$out/playdqmj1-core.tar.gz"
echo "$out/playdqmj1-core.tar.gz"
"$scripts/library-sbom.sh" "$checkout" "$out"
