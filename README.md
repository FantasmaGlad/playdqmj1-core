# playdqmj1-core

Core Rust library for PlayDQMJ1, a reimplementation of Dragon Quest Monsters: Joker. It provides deterministic game formats, save handling, and battle simulation modules shared by the client and tooling.

## Workspace

| Crate | Role |
| :--- | :--- |
| `playdqmj1-nds` | Nintendo DS ROM, NitroFS, overlays, and archives |
| `playdqmj1-formats` | Game tables, text, 3D, 2D, and audio formats |
| `playdqmj1-save` | Nintendo DS save image reader and writer |
| `playdqmj1-sim` | Deterministic `no_std` battle PRNG, damage formulas, and turn engine |
| `playdqmj1-core` | Unified facade crate for core game modules |

## Related

| Repository | Role |
| :--- | :--- |
| [playdqmj1-core](https://github.com/FantasmaGlad/playdqmj1-core) | Core formats, save handling, and deterministic battle simulation |
| [playdqmj1-reverse](https://github.com/FantasmaGlad/playdqmj1-reverse) | ROM extraction, inspection, and differential verification tools |
| [playdqmj1-client](https://github.com/FantasmaGlad/playdqmj1-client) | Native and WebAssembly 3D, audio, and F3 diagnostic client |
| [playdqmj1-server](https://github.com/FantasmaGlad/playdqmj1-server) | Multiplayer server repository |
| [playdqmj1-web](https://github.com/FantasmaGlad/playdqmj1-web) | Static web shell, OPFS storage, and local portal views |

## License

MIT: [LICENSE](LICENSE).
