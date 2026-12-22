#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "usage: test-archive.sh <archive> <version> <commit>" >&2
  exit 2
fi

scripts=$(dirname "$(realpath "$0")")
repository=$(git -C "$scripts" rev-parse --show-toplevel)
archive=$1
version=$2
commit=$3
name="playdqmj1-core-$version"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() {
  echo "ERROR: $archive: $1" >&2
  exit 1
}

cmp <("$scripts/source-tar.sh" "$repository" "$commit" "$version") <(gzip --decompress --stdout "$archive") \
  || fail "it does not hold the sources of $commit under $name"
tar --extract --gzip --file "$archive" --directory "$work"
(cd "$work/$name" && env -u CARGO_TARGET_DIR cargo test --workspace --locked) || fail "its tests fail"
echo "$name: the sources of $commit, its tests succeed on $(uname -m)"
