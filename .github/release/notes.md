## Files

| File | Content |
| :--- | :--- |
| `playdqmj1-core.tar.gz` | Sources of the tagged commit |
| `playdqmj1-core.cdx.json` | CycloneDX bill of materials of the library |
| `*.sigstore.json` | Provenance attestation of the archive and of the bill of materials |
| `SHA256SUMS`, `SHA256SUMS.asc` | Checksums and their signature by the release key |

No game data is part of the release.

## Installation

```bash
cargo add --git https://github.com/@REPOSITORY@ --tag v@VERSION@ playdqmj1-core
```

From the archive, verified as below:

```bash
tar --extract --gzip --file playdqmj1-core.tar.gz
cargo add --path playdqmj1-core-@VERSION@/crates/core
```

## Verification

The primary fingerprint of the release key is `7AF3AFFCF7102D5D244F1D6F73F4573A6E278260`.

```bash
base=https://github.com/@REPOSITORY@/releases/download/v@VERSION@
archive=playdqmj1-core.tar.gz
curl -fsSLO "$base/$archive" -O "$base/$archive.sigstore.json" -O "$base/SHA256SUMS" -O "$base/SHA256SUMS.asc"
curl -fsSL https://raw.githubusercontent.com/@REPOSITORY@/main/.github/release/playdqmj1-release-key.asc | gpg --import
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify "$archive" --bundle "$archive.sigstore.json" --repo @REPOSITORY@ \
  --cert-identity "https://github.com/@REPOSITORY@/.github/workflows/release.yml@refs/tags/v@VERSION@"
```

`gpg --verify` must print `Good signature` and the fingerprint above.
