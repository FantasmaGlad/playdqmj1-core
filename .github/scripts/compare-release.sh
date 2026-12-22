#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: compare-release.sh <directory of the published files> <directory of the rebuilt files>" >&2
  exit 2
fi

published=$1
rebuilt=$2

fail() {
  echo "ERROR: $1" >&2
  exit 1
}

cmp "$published/playdqmj1-core.cdx.json" "$rebuilt/playdqmj1-core.cdx.json" || fail "the bill of materials differs"
if cmp --silent "$published/playdqmj1-core.tar.gz" "$rebuilt/playdqmj1-core.tar.gz"; then
  echo "rebuilt byte for byte"
  exit 0
fi
cmp <(gzip --decompress --stdout "$published/playdqmj1-core.tar.gz") \
  <(gzip --decompress --stdout "$rebuilt/playdqmj1-core.tar.gz") || fail "the archive holds other sources"
echo "::warning::the sources are identical, their compression differs: $(gzip --version | head -n 1) is not the one of the release"
