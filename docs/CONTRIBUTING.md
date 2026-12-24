# Contributing

The rules are those of PlayDQMJ1: [FantasmaGlad/playdqmj1-client, CONTRIBUTING.md](https://github.com/FantasmaGlad/playdqmj1-client/blob/main/docs/CONTRIBUTING.md). Contributions are accepted under the [MIT license](../LICENSE). Vulnerabilities: [SECURITY.md](SECURITY.md).

## Use

```bash
cargo add --git https://github.com/FantasmaGlad/playdqmj1-core \
  --tag v0.1.0 playdqmj1-core
```

`--tag` takes the name of a [release](https://github.com/FantasmaGlad/playdqmj1-core/releases).

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --target wasm32-unknown-unknown --locked \
  -- -D warnings
cargo test --workspace --locked
.github/scripts/test-wasm.sh
cargo deny check
```

`test-wasm.sh` needs Node.js. A reader of files or messages also has a fuzz target in `fuzz/`. [replay.sh](../fuzz/replay/replay.sh), given the folder `fuzz/corpus`, runs the inputs that `cargo fuzz` kept again in WebAssembly.

A change to a message of the protocol updates [vectors.txt](../crates/proto/tests/proto/vectors.txt), one frame of each message, and [tags.txt](../crates/proto/tests/proto/tags.txt), the tag of each event. Any line added, changed or removed needs a new `PROTO_VERSION`: a client refuses a message that it does not know. A change to [observed.txt](../crates/sim/tests/battle/observed.txt), the course of the test battles, needs a new `RULES_VERSION` and its line in [versions.txt](../crates/sim/tests/battle/versions.txt). A rule that no test battle reaches changes neither: add a battle that shows it. `frozen.sh` compares both with the commit where the branch starts:

```bash
.github/scripts/frozen.sh origin/main
```

The remaining tests need a European ROM and a Japanese ROM of your own, and the teams that the original game accepts. A checkout of [playdqmj1-reverse](https://github.com/FantasmaGlad/playdqmj1-reverse) beside this one writes these teams. The paths of the ROMs and of the teams are absolute:

```bash
python3 ../playdqmj1-reverse/diff-harness/run.py /roms/eur.nds \
  roster --export /tmp/cases
export PLAYDQMJ1_ROM_EUR=/roms/eur.nds
export PLAYDQMJ1_ROM_JPN=/roms/jpn.nds
export PLAYDQMJ1_TEAM_CASES=/tmp/cases/team_cases.txt
cargo test --workspace --locked --release -- --include-ignored
```

## Consumers

The repositories of [consumers.json](../.github/consumers.json) are compiled and tested against each pull request and each commit of `main`, here in an empty folder:

```bash
.github/scripts/consumers.sh /tmp/consumers
```

An incompatible change that is wanted sets `accepted_break` of each broken repository, in the same pull request, to the value that the failed check prints: the revision that the repository pins and the failures that are expected. Any other failure is refused. A package that does not compile hides its tests, which the check cannot report. A failure that the pinned revision also gives cannot be accepted, the repository is repaired first.
