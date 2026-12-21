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

## Related

| Repository | Role |
| :--- | :--- |
| [playdqmj1-core](https://github.com/FantasmaGlad/playdqmj1-core) | Core formats, save handling, deterministic battle simulation, and binary protocol |
| [playdqmj1-reverse](https://github.com/FantasmaGlad/playdqmj1-reverse) | ROM extraction, inspection, and differential verification tools |
| [playdqmj1-client](https://github.com/FantasmaGlad/playdqmj1-client) | Native and WebAssembly renderer, DS audio synthesizer, and F3 diagnostics |
| [playdqmj1-server](https://github.com/FantasmaGlad/playdqmj1-server) | WebSocket PvP server, ranked results, and public HTTP API |
| [playdqmj1-web](https://github.com/FantasmaGlad/playdqmj1-web) | Game page and public portal for play.dqmj1.wiki |

## License

MIT: [LICENSE](LICENSE).
