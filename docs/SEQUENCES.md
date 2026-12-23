# Sequences

Reference of what `crates/formats/src/audio/sseq` reads in a sequence of the game, what it writes, and what it refuses.

## Reading and writing

`Script::read` gives the commands with the place where each one starts. `Script::to_bytecode` writes them with the same bytes: the 180 sequences of the European ROM are written back unchanged, file header included.

Jumps, calls and track openings hold a place in the bytecode, not a link to a command. A caller that adds or removes a command computes every place and every target again. `to_bytecode` refuses a command whose recorded place is not where it would be written.

`Sseq::to_bytes` writes the header that the game uses. A file that declares other sizes, or that carries bytes after its data, is read but not written back the same.

## Refused

The driver of the console accepts more than this library. No sequence of the game contains any of these forms:

| Form | Reason |
| :--- | :--- |
| A length that starts with an empty byte, or takes more than four bytes | One value would have several spellings |
| `82` to `92`, `96` to `9F`, `A3` to `AF`, `B7`, `BE`, `BF`, `D6`, `D8` to `DF`, `E2`, `E4` to `FB` | Codes that change nothing |
| A draw or a variable before a command without a value to replace | The prefix has nothing to act on |
| A target where no command starts | The console would read the middle of a command |
| A last command that lets its track run on | The console would read the padding as commands |
| More than 16 MiB | An address has 24 bits |

## Left to the caller

Only the encoding of a value is checked. A track above 15, a variable above 31 or a program above 65,535 is read and written, although the console ignores it.
