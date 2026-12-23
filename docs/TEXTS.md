# Texts

Reference of what `crates/formats/src/text` reads in a message of the game, and of what it leaves to its caller.

## Composition

This library does not compose sentences. `TextInsert` names what each `0xD0` code stands for, and `Choice::split` cuts the text of a choice into its branches. A caller that shows a message to a player still has to:

1. evaluate each `Condition` and keep one branch;
2. write the names, with the article, the number and the case of their `NameForm`;
3. write the ending that each `WordEnding` selects;
4. write the amounts, and raise the first letter that follows `CapitalNext`.

These rules depend on the language. The original game takes them from tables of its own code, none of which is read or copied here:

| Rule | What a caller must know |
| :--- | :--- |
| `EndsWithS` | German also counts S, X, Z, x, z and ß |
| `StartsWithVowel` | 56 signs count as vowels, in every language |
| `GenderOf`, `ItemIsPlural` | one byte per language in the record of the species or of the item |
| `WordEnding` | two tables of German endings |

## Two names for one monster

`ReadyName` is the name that the game has composed for display, with its article. `BareName` is the name alone. `EndsWithS` tests a ready name. `StartsWithVowel` tests a bare name, because it chooses the word that stands before a name not yet composed.

`BareName::Next` is the first name that follows the choice. Only the inserts `0x20`, `0x40`, `0x50` and `0x64` and the commands `0xF0` and `0xF5` count. The game skips the others, items and actors included.

## Open choices

A choice whose last mark is missing gives the branches that are closed, the rest of the text, and the missing mark in `Branches::missing_mark`. The rest then takes the place of the branch that has no end. The original game searches for the mark past the end of the message, which this library never does.
