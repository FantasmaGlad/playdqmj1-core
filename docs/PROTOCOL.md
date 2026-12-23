# Network protocol

Reference of DQMP version 2, implemented by `crates/proto`. Integers are little-endian. Each message has one form, and a decoder refuses every other. One exception: a `Hello` that offers other algorithms next to Ed25519 is read, although this encoder only offers Ed25519.

Version 2 is frozen by the first published version of this library. Until then its frames may change without a new number, so a client and a server must use the same revision.

## Frame

| Offset | Size | Field |
| :--- | :--- | :--- |
| 0 | 4 | `DQMP` |
| 4 | 1 | version, 2 |
| 5 | 1 | kind |
| 6 | 2 | payload length |
| 8 | length | payload |

Kinds below `0x40` come from a client, kinds from `0x41` from a server. A receiver ignores an unknown kind with bit 7 set and refuses any other unknown kind. One frame of every message is frozen in [`protocol-vectors.txt`](protocol-vectors.txt).

## What a player is told

The rule is `LogEvent::secret_of` in `crates/sim/src/report.rs`. It follows the screen of the original game: damage, poison and lost MP are shown with their amount, a recovery is announced without one, the price of an action is not announced.

| Event | Owner of the monster or item | Opponent and spectators |
| :--- | :--- | :--- |
| MP change of source `Cost` or `Trait` | full event | nothing |
| HP recovery, any source | full event | outline: target and source |
| MP change of zero or more, any other source | full event | outline: target and source |
| Item used | full event | outline: user and item, not whether it was used up |
| Any other event | full event | full event |

`Events::new(log, viewer)` applies the rule, and `Events::iter` yields a `ShownEvent`: `Told` holds a full event, `Outlined` an `Outline`. A new event does not compile until `secret_of` says who may see it. `TurnResolved` is refused with `HiddenEvent`, by the encoder and by the decoder, when an event has the form meant for another viewer.

`Board` gives a player the HP, MP, stats and remaining turns of the monsters of that player only. The other monsters are a `FoeView`: species, standing, tension, stages and effects, without their remaining turns. No frame carries the items, the orders or the learned skill of an opponent.

`crates/core/tests/secrecy` plays battles in pairs. The two battles look alike on screen and differ in the HP, MP, traits, skills, items and unseen orders of the opponent. Both send the same bytes, except the digest described below. A pair is compared until its screens part. The test fails unless one of these differences, which the original game also shows, explains it:

| Difference on screen | Hidden cause |
| :--- | :--- |
| A monster falls in one battle only | it has no HP left there, some in the other |
| HP recovered in one battle only | the HP are full in the other |
| MP recovered in one battle, no effect in the other | the MP are full in the other |
| Fewer MP lost, or none | the target had no more |
| Another target for an action whose target has fallen | the game aims by HP and MP |
| Another outcome for a blow after such an aim | the aim drew another number of dice |

## Events of `TurnResolved`

The payload ends with a `u16` count, 640 at most, and the events. The first byte of an event is `tag << 3 | subject`. The subject is a slot unless stated. Slots 0 to 2 and 4 to 6 hold monsters, 3 and 7 use the items of their side.

| Tag | Event | Bytes after the first |
| :--- | :--- | :--- |
| 0 | action started | `kind << 3 \| target`, then an identifier for a skill or an item; kinds are 0 attack, 1 defend, 2 psyche up, 3 skill, 4 item |
| 1 | action lost | cause |
| 2 | damaged | `u16` amount, source, plus `0x80` if critical |
| 3 | missed | cause |
| 4 | HP recovered | `u16` amount, source |
| 5 | MP changed | `i16` amount, source |
| 6 | reflected | slot that receives the action |
| 7 | effect gained | `level << 5 \| effect` |
| 8 | effect lost | `cause << 5 \| effect` |
| 9 | stage changed | `(level + 2) << 2 \| stat` |
| 10 | tension changed | stage |
| 11 | side effect changed, subject is a side | effect, plus `0x80` if active |
| 12 | item used, subject is an item slot | item, then 1 if used up, 0 if not |
| 13 | scouting attempted | `u16` chance in basis points, plus `0x8000` on success |
| 14 | fainted | none |
| 15 | revived | none |
| 16 | left | none |
| 17 | turn ended, subject is 0 | `u16` turn |
| 18 | battle ended, subject is the winning side or 2 for a draw | none |
| 19 | outline of an HP recovery | source |
| 20 | outline of an MP recovery | source |
| 21 | outline of an item used, subject is an item slot | item |

Sources, causes, effects and stats are numbered from 0 in the order of their enumeration in `crates/sim/src/report.rs`, `effects.rs` and `state.rs`. Players do not scout each other: `resolve_turn` never produces tag 13.

## Seed and digest

A server draws two independent secrets per match, 32 bytes each.

| Secret | Use | Published |
| :--- | :--- | :--- |
| seed | `seed_commitment` in `MatchStarted`, draws of every turn by `seed_turn` | in `SeedPublished`, once no rematch is possible |
| `DigestKey` | `turn_digest` in `TurnResolved` | with the replay only, which also holds both teams |

`turn_digest` is the first 8 bytes of SHA-256 over `playdqmj1-digest-v2`, the key, the match, the turn and `state_digest`. That state holds the HP, MP and items of both sides. The key of the digest is distinct from the seed because the seed becomes public: whoever held both the seed and the digests could try values until a digest matched. A `DigestKey` must not be derived from the seed, sent in a frame or written to a log.

`SeedPublished`, kind `0xCF`, holds the match number as a `u64`, then the seed. `verify_seed` checks both against the commitment of the `MatchStarted` with the same number. With the seed, a player can replay the draws and estimate the attack and the agility of an opponent. A server therefore follows four rules:

1. `MatchEnded` never holds the seed.
2. The seed is published once the server can no longer accept a `Rematch`: the time to ask is over, a player left the room, or the match had no room.
3. When rematches follow each other, the seeds of the whole series are published after the last one, one frame per match.
4. Both players and the spectators are told at the same moment, never one before the others. A cancelled match follows the same rules.

`Rematch`, kind `0x0B`, holds the number of a match that ended in a room. It asks for another match between the same two teams, in the same room. Two players who meet again in another room or through the queue play a new match with its own seed: the rule does not cover it, and each may have estimated the attack and the agility that the other had before.

The kind of `SeedPublished` has bit 7 set, so a client that does not check seeds ignores that message.

## Nickname

`Nickname::parse` in `crates/proto/src/identity.rs` accepts 1 to 16 bytes of UTF-8. It refuses:

| Refused | Example |
| :--- | :--- |
| White space at either end | `U+0020`, `U+3000` |
| A control character, anywhere | `U+000A` |
| A character without a glyph or of private use, anywhere: `is_hidden` | `U+200B`, `U+2800`, `U+3164`, `U+E000` |
| A combining mark at the start: `is_mark` | `U+0301`, `U+3099` |

The rule reads tables written in the library, not those of a compiler: `crates/proto/src/marks.rs` holds the general category M of Unicode 16.0, joined over unassigned characters. A character that a later version of Unicode assigns is accepted. The name therefore shows its first character. A combining mark is accepted after it, as in `Zoe` followed by `U+0301`. Two names that look alike, such as this one and `Zoé`, stay two different names: the `KeyId` of a `PlayerCard` tells two players apart.
