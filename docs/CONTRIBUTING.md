# Contributing

The rules are those of PlayDQMJ1: [FantasmaGlad/playdqmj1-client, CONTRIBUTING.md](https://github.com/FantasmaGlad/playdqmj1-client/blob/main/docs/CONTRIBUTING.md). Contributions are accepted under the [MIT license](../LICENSE). Vulnerabilities: [SECURITY.md](SECURITY.md).

The checks a pull request must pass here:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --target wasm32-unknown-unknown --locked \
  -- -D warnings
cargo test --workspace --locked
.github/scripts/test-wasm.sh
cargo deny check
```

`test-wasm.sh` runs the tests on `wasm32-unknown-unknown` with Node.js. The tests of `playdqmj1-core` are left out, they read files. The digests that `sim` expects are the same constants on every target. `fuzz/replay/replay.sh fuzz/corpus` replays there the inputs that `cargo fuzz` kept.

The `consumers` check runs `main` of the repositories listed in [consumers.json](../.github/consumers.json) against the pull request: tests where the list says `test`, compilation where it says `check`. A `run` first writes again a file that a repository derives from the revision it pins. The same check runs here, the folder receives the checkouts. The names of repositories after the folder limit it to them:

```bash
.github/scripts/consumers.sh /tmp/consumers
```

An incompatible change that is wanted sets `accepted_break` of each broken repository, in the same pull request, to the revision of this library that the repository pins. The failed check prints that value. The check then passes with a warning and still lists the errors and the tests that fail. The declaration ends by itself when the repository pins another revision.

The remaining tests need a European ROM of your own, and the teams that the original game accepts. A checkout of [playdqmj1-reverse](https://github.com/FantasmaGlad/playdqmj1-reverse) writes these teams:

```bash
python3 diff-harness/run.py /roms/game.nds roster --export /tmp/cases
```

Then, here, with absolute paths:

```bash
export PLAYDQMJ1_ROM_EUR=/roms/game.nds
export PLAYDQMJ1_TEAM_CASES=/tmp/cases/team_cases.txt
cargo test --workspace --locked --release -- --include-ignored
```

A reader of files or messages also has a fuzz target in `fuzz/`.

The messages between a client and a server are specified in [PROTOCOL.md](PROTOCOL.md). A change to a message updates that page and [protocol-vectors.txt](protocol-vectors.txt).

What the library reads in the texts of the game, and what it leaves to its caller, is described in [TEXTS.md](TEXTS.md).
