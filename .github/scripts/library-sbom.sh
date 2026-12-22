#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: library-sbom.sh <checkout> <output directory>" >&2
  exit 2
fi

checkout=$(realpath "$1")
out=$(realpath -m "$2")
revision=$(git -C "$checkout" rev-parse HEAD)
file="$out/playdqmj1-core.cdx.json"
trap 'rm -f "$checkout"/crates/*/library.cdx.json' EXIT

SOURCE_DATE_EPOCH=$(git -C "$checkout" log -1 --format=%ct)
export SOURCE_DATE_EPOCH
(cd "$checkout" && cargo cyclonedx --quiet --format json --target all \
  --spec-version 1.5 --override-filename library.cdx)

mkdir -p "$out"
jq --arg root "path+file://$checkout/" --arg revision "$revision" '
  def located:
    if ."bom-ref" | startswith("crates/")
    then .purl = "pkg:github/fantasmaglad/playdqmj1-core@\($revision)#\(."bom-ref" | split("#")[0])"
    else . end;
  walk(if type == "string" then split($root) | join("") else . end)
  | del(.metadata.component.components)
  | .metadata.component |= located
  | .components |= map(located)
' "$checkout/crates/core/library.cdx.json" > "$file"
if grep -nF -e "$checkout" -e "$HOME" -e file:// "$file"; then
  echo "ERROR: $file names a local path" >&2
  exit 1
fi
echo "$file"
