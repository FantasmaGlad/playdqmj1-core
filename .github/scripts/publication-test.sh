#!/usr/bin/env bash
set -euo pipefail

scripts=$(dirname "$(realpath "$0")")
# shellcheck source=.github/scripts/release-bench.sh
source "$scripts/release-bench.sh" playdqmj1-core
source="$work/source"

create_files() {
  local file
  rm -rf "$work/dist"
  mkdir "$work/dist"
  for file in playdqmj1-core.tar.gz playdqmj1-core.cdx.json; do
    echo "$file" > "$work/dist/$file"
    attest "$work/dist/$file"
  done
}

check_verification() {
  local run=("$scripts/verify-release.sh" "$work/dist" v1.0.0 "$commit")
  create_files
  check "the expected attested files" accepted "${run[@]}"
  check "SHA256SUMS covers the four files" "accepted 4" grep -c . "$work/dist/SHA256SUMS"
  check "SHA256SUMS already present" "not the expected ones" "${run[@]}"
  create_files
  rm "$work/dist/playdqmj1-core.cdx.json"
  check "an absent file" "not the expected ones" "${run[@]}"
  create_files
  echo altered >> "$work/dist/playdqmj1-core.tar.gz"
  check "a file altered after its attestation" "is not attested by $identity" "${run[@]}"
}

create_cargo() {
  cat > "$work/bin/cargo" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
case "$1" in
  cyclonedx)
    root="path+file://$PWD/crates/core"
    serial=fixed
    [ ! -e "$WORK/random" ] || serial=$RANDOM$RANDOM
    jq -n --arg root "$root" --arg serial "$serial" \
      '{serial: $serial, metadata: {component: {"bom-ref": ($root + "#1.0.0")}}, components: []}' > crates/core/library.cdx.json
    ;;
  test)
    [ "$*" = "test --workspace --locked" ] && [ -z "${CARGO_TARGET_DIR:-}" ]
    grep -q '^pub fn' crates/core/lib.rs
    ;;
esac
STUB
  chmod +x "$work/bin/cargo"
}

create_source() {
  mkdir -p "$source/crates/core" "$source/.github"
  cp -r "$scripts" "$source/.github/scripts"
  printf '[workspace.package]\nversion = "1.0.0"\n' > "$source/Cargo.toml"
  echo "pub fn library() {}" > "$source/crates/core/lib.rs"
  git init --quiet --initial-branch=main "$source"
  git -C "$source" config user.name Test
  git -C "$source" config user.email test@example.invalid
  source_commit first
}

source_commit() {
  git -C "$source" add --all
  git -C "$source" commit --quiet -m "$1"
}

pack() {
  tar --create --gzip --file "$work/built/playdqmj1-core.tar.gz" -C "$work/unpacked" playdqmj1-core-1.0.0
}

check_archive() {
  local build=("$source/.github/scripts/build-twice.sh" "$work/built") revision run
  check "an archive built twice" "playdqmj1-core.tar.gz" "${build[@]}"
  revision=$(git -C "$source" rev-parse HEAD)
  run=("$source/.github/scripts/test-archive.sh" "$work/built/playdqmj1-core.tar.gz" 1.0.0 "$revision")
  check "an archive whose tests succeed" "its tests succeed on" "${run[@]}"
  check "another version" "does not hold the sources of $revision under playdqmj1-core-1.0.1" \
    "${run[0]}" "${run[1]}" 1.0.1 "$revision"
  mkdir "$work/unpacked"
  tar --extract --gzip --file "${run[1]}" -C "$work/unpacked"
  echo "pub fn altered() {}" >> "$work/unpacked/playdqmj1-core-1.0.0/crates/core/lib.rs"
  pack
  check "an altered source" "does not hold the sources of $revision" "${run[@]}"
  git -C "$source" show HEAD:crates/core/lib.rs > "$work/unpacked/playdqmj1-core-1.0.0/crates/core/lib.rs"
  touch "$work/unpacked/playdqmj1-core-1.0.0/extra"
  pack
  check "an extra file" "does not hold the sources of $revision" "${run[@]}"
  "${build[@]}" > /dev/null
  echo "fn private() {}" > "$source/crates/core/lib.rs"
  check "a checkout that differs from its commit" "a release is built from a commit only" \
    "$source/.github/scripts/build-archive.sh" "$source" "$work/unused"
  source_commit private
  check "the archive of another commit" "does not hold the sources of" "${run[0]}" "${run[1]}" 1.0.0 "$(git -C "$source" rev-parse HEAD)"
  "${build[@]}" > /dev/null
  check "an archive whose tests fail" "its tests fail" "${run[0]}" "${run[1]}" 1.0.0 "$(git -C "$source" rev-parse HEAD)"
  touch "$work/random"
  check "two builds that differ" "in two directories differ" "${build[@]}"
  rm "$work/random"
}

check_comparison() {
  local archive="$work/rebuilt/playdqmj1-core.tar.gz"
  local run=("$scripts/compare-release.sh" "$work/built" "$work/rebuilt")
  cp -r "$work/built" "$work/rebuilt"
  check "a release rebuilt byte for byte" "accepted rebuilt byte for byte" "${run[@]}"
  gzip --decompress --stdout "$archive" | gzip -1 -n > "$work/fast" && mv "$work/fast" "$archive"
  check "the same sources compressed otherwise" "accepted ::warning::the sources are identical" "${run[@]}"
  echo other | gzip -n > "$archive"
  check "other sources" "ERROR: the archive holds other sources" "${run[@]}"
  echo "not compressed" > "$archive"
  check "a file that is not an archive" "ERROR: the archive holds other sources" "${run[@]}"
  cp "$work/built/playdqmj1-core.tar.gz" "$archive"
  echo '{}' > "$work/rebuilt/playdqmj1-core.cdx.json"
  check "another bill of materials" "ERROR: the bill of materials differs" "${run[@]}"
}

create_cargo
create_source
check_verification
check_archive
check_comparison
[ "$failures" -eq 0 ]
