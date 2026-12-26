---
requirements: [NFR-REL-07]
---

# Random input for the parsers

PGN files, positions and what an engine writes come from outside. A fuzzer makes up input for them and keeps what
reaches new code, so it finds the broken file that nobody would think of. Decision:
[ADR 0039](../adr/0039-fuzzing.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-REL-07 | PGN, FEN and UCI parsers survive 24 CPU-hours of fuzzing per release with zero panics | `Fuzzing` in `release.yml`: three parsers, four processors, two hours. The draft of a release waits for it |
| NFR-REL-07 | The same for sync parsers | With the sync between devices, which phase 4 builds |

## What is tried

The functions are in `fuzz/src/lib.rs`. A panic is wrong, and so is an input that takes more than 10 seconds or more than
2 GB. Besides, they report a result that can't be right.

| Input | What is done with it | Also wrong |
| --- | --- | --- |
| `pgn` | Cut into games and read as an import does, and opened on the board as a pasted text | A position in a game that can't be read, or other moves after writing the game and reading it again |
| `fen` | Read as a position with a typed move, and all of its problems named | A legal move that can't be played |
| `uci` | Read line by line, with the moves turned into notation | |

## When it finds something

1. The run fails, and the input is in its artifact `broke-pgn`, or under `fuzz/artifacts` after a run by hand.
2. Make it small: `cargo fuzz tmin --sanitizer none pgn <file>`.
3. Fix the parser, and put the small input in `fuzz/seeds/pgn` under a name that says what is wrong with it. `cargo test`
   reads all the seeds.

## Not in this slice

- The answers of Chess.com and Lichess. `serde` reads them into types, and their PGN goes the way of any other.
