# playdqmj1-core

Core Rust library for PlayDQMJ1, a reimplementation of Dragon Quest Monsters: Joker. It provides deterministic game formats, save handling, battle simulation, and binary protocol modules shared by the client, server, and tooling.

## Workspace

| Crate | Role |
| :--- | :--- |
| `playdqmj1-nds` | Nintendo DS ROM, NitroFS, overlays, and archives |
| `playdqmj1-formats` | Game tables, text, 3D, 2D, and audio formats |
| `playdqmj1-save` | Nintendo DS save image reader and writer |
| `playdqmj1-sim` | Deterministic `no_std` battle PRNG, damage formulas, and turn engine |
| `playdqmj1-proto` | Zero-allocation `no_std` binary protocol, Ed25519 identity framing, and PoW |
| `playdqmj1-core` | Unified facade crate for core game modules |

## Build and test

`rust-toolchain.toml` pins the stable toolchain and the `wasm32-unknown-unknown` target.

```sh
cargo build --workspace --locked
cargo check --workspace --target wasm32-unknown-unknown --locked
cargo test --workspace --locked
```

Tests that read game data need a European ROM (game code `AJRP`), which this repository does not provide. They are ignored by default. `PLAYDQMJ1_ROM_EUR` gives the absolute path of the ROM, and these tests fail when it is unset:

```sh
PLAYDQMJ1_ROM_EUR=/path/to/rom.nds cargo test --workspace --release --locked -- --include-ignored
```

## Fuzzing

The targets in `fuzz/fuzz_targets` feed the readers of external data, the battle engine and the protocol decoder. They need `cargo-fuzz` and the nightly toolchain named in `.github/workflows/fuzz.yml`. They build their inputs from the fuzzer bytes and need no game data.

```sh
cargo +nightly-2026-12-20 fuzz list
cargo +nightly-2026-12-20 fuzz run nds_rom -- -max_total_time=60
```

## Related

| Repository | Role |
| :--- | :--- |
| [playdqmj1-reverse](https://github.com/FantasmaGlad/playdqmj1-reverse) | ROM extraction, inspection, and differential verification tools |
| [playdqmj1-client](https://github.com/FantasmaGlad/playdqmj1-client) | Native and WebAssembly renderer, DS audio synthesizer, and F3 diagnostics |
| [playdqmj1-server](https://github.com/FantasmaGlad/playdqmj1-server) | WebSocket PvP server, ranked results, and public HTTP API |
| [playdqmj1-web](https://github.com/FantasmaGlad/playdqmj1-web) | Game page and public portal for play.dqmj1.wiki |

## License

MIT: [LICENSE](LICENSE).
