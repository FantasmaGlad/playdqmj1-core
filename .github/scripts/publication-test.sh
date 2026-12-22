#!/usr/bin/env bash
set -euo pipefail

scripts=$(dirname "$(realpath "$0")")
work=$(mktemp -d)
source="$work/source"
trap 'rm -rf "$work"' EXIT
export WORK="$work" GITHUB_REPOSITORY=owner/playdqmj1-core PATH="$work/bin:$PATH"
identity=https://github.com/owner/playdqmj1-core/.github/workflows/release.yml@refs/tags/v1.0.0
commit=0123456789abcdef0123456789abcdef01234567
failures=0

check() {
  local name=$1 expected=$2 outcome
  shift 2
  if outcome=$("$@" 2>&1); then
    outcome="accepted $outcome"
  fi
  if [[ "$outcome" == *"$expected"* ]]; then
    echo "OK $name"
  else
    echo "ERROR $name: $outcome, expected $expected"
    failures=$((failures + 1))
  fi
}

create_gh() {
  mkdir "$work/bin"
  cat > "$work/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
echo "$*" >> "$WORK/calls"
case "$1 $2" in
  "attestation verify")
    [ "$6" = --repo ] && [ "$8" = --cert-identity ] && [ "${10}" = --source-ref ] && [ "${12}" = --source-digest ]
    [ "$(cat "$5")" = "$7 $9 ${11} ${13} $(sha256sum "$3" | cut -d ' ' -f 1)" ]
    ;;
  "release create") ;;
  "api --paginate") cat "$WORK/releases" ;;
  "api --method")
    case "$3 $4" in
      DELETE*) ;;
      POST*) echo "## Generated list" ;;
      GET*) cat "$WORK/runs" ;;
    esac
    ;;
esac
STUB
  chmod +x "$work/bin/gh"
}

attest() {
  echo "owner/playdqmj1-core ${2:-$identity} refs/tags/v1.0.0 $commit $(sha256sum "$1" | cut -d ' ' -f 1)" > "$1.sigstore.json"
}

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
  local archive="$work/dist/playdqmj1-core.tar.gz"
  local run=("$scripts/verify-release.sh" "$work/dist" v1.0.0 "$commit")
  create_files
  check "the expected attested files" accepted "${run[@]}"
  check "SHA256SUMS covers the four files" "accepted 4" grep -c . "$work/dist/SHA256SUMS"
  check "SHA256SUMS already present" "not the expected ones" "${run[@]}"
  create_files
  rm "$work/dist/playdqmj1-core.cdx.json"
  check "an absent file" "not the expected ones" "${run[@]}"
  create_files
  touch "$work/dist/extra"
  check "an extra file" "not the expected ones" "${run[@]}"
  create_files
  : > "$archive"
  check "an empty file" "empty or not a regular file" "${run[@]}"
  create_files
  mv "$archive" "$work/moved"
  ln -s "$work/moved" "$archive"
  check "a link" "empty or not a regular file" "${run[@]}"
  create_files
  echo altered >> "$archive"
  check "a file altered after its attestation" "is not attested by $identity" "${run[@]}"
  create_files
  attest "$archive" "${identity/release.yml/ci.yml}"
  check "an attestation of another workflow" "is not attested by $identity" "${run[@]}"
  attest "$archive" "${identity/v1.0.0/v0.9.0}"
  check "an attestation of another tag" "is not attested by $identity" "${run[@]}"
}

check_notes() {
  local notes="$scripts/../release/notes.md" fingerprint
  fingerprint=$(gpg --batch --quiet --show-keys --with-colons "$scripts/../release/playdqmj1-release-key.asc" | awk -F: '$1 == "fpr" {print $10; exit}')
  check "the notes give the fingerprint of the release key" accepted grep -qxF "\`$fingerprint\`" <(tr -d ' ' < "$notes")
  check "the notes accept a signature of this key only" accepted grep -qF 'gpgv --keyring ./release.gpg SHA256SUMS.asc SHA256SUMS &&' "$notes"
}

check_draft() {
  local run verified
  create_files
  "$scripts/verify-release.sh" "$work/dist" v1.0.0 "$commit" > /dev/null
  verified=$(sha256sum < "$work/dist/SHA256SUMS" | cut -d ' ' -f 1)
  run=("$scripts/draft-release.sh" "$work/dist" v1.0.0 "$scripts/../release/notes.md" "$verified")
  : > "$work/calls"
  : > "$work/releases"
  check "a first draft" "draft created" "${run[@]}"
  check "the release is only a draft" accepted grep -E '^release create v1\.0\.0 .*--draft --verify-tag ' "$work/calls"
  check "nothing publishes the release" accepted test -z "$(grep -E 'release edit|--draft=false|PATCH' "$work/calls" || true)"
  echo "41 true" > "$work/releases"
  check "a former draft is replaced" "removed the former draft 41" "${run[@]}"
  echo "42 false" > "$work/releases"
  : > "$work/calls"
  check "a published release" "already published" "${run[@]}"
  check "a published release is left alone" accepted test -z "$(grep -E 'DELETE|release create' "$work/calls" || true)"
  echo extra > "$work/dist/extra"
  check "a file added after verification" "the files to publish are not the verified ones" "${run[@]}"
  rm "$work/dist/extra"
  echo altered >> "$work/dist/playdqmj1-core.tar.gz"
  check "a file altered after verification" "the files changed after verification" "${run[@]}"
  verified=$(cd "$work/dist" && find . -type f ! -name SHA256SUMS -printf '%P\n' | sort | xargs sha256sum --)
  echo "$verified" > "$work/dist/SHA256SUMS"
  check "a file altered with its checksum" "is not the one that the verification wrote" "${run[@]}"
}

runs() {
  jq -n --arg commit "$commit" --argjson app "$2" --arg status "$3" --arg conclusion "$4" --argjson count "$1" \
    '{check_runs: [range($count) | {head_sha: $commit, app: {id: $app}, status: $status, conclusion: $conclusion, html_url: "url"}]}' \
    > "$work/runs"
}

check_ci() {
  local run=("$scripts/require-ci.sh" "$commit")
  runs 2 15368 completed success
  check "a commit whose checks succeeded" "accepted \"ci result\" succeeded" "${run[@]}"
  runs 0 15368 completed success
  check "a commit without check" "did not succeed" "${run[@]}"
  runs 1 15368 completed failure
  check "a failed check" "did not succeed" "${run[@]}"
  runs 1 15368 in_progress ""
  check "a check that is not finished" "did not succeed" "${run[@]}"
  runs 1 99 completed success
  check "a check written by another application" "did not succeed" "${run[@]}"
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

create_gh
create_cargo
create_source
check_verification
check_notes
check_draft
check_ci
check_archive
check_comparison
[ "$failures" -eq 0 ]
