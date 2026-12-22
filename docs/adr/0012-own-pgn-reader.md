# ADR 0012: Read PGN with our own lexer

Date: 2026-12-22. Status: accepted.

## Context

Import has to report every game it can't read, with a reason, and never let one broken game affect the others
(FR-IMP-07, NFR-REL-07). `pgn-reader`, which Phase 0 used, is made for well-formed files such as the Lichess database:

- It skips text it doesn't know, and everything after a variation that never closes, without saying so. A damaged
  game is read as a shorter one.
- It ends a game at any blank line in the moves, and merges the tags of games without moves.
- It moves its whole buffer for each token once a comment may be longer than what is left, so a long game costs time
  that grows with the square of its length.

Checking the text before handing it over needs a second set of rules for what a token is. In review, every place where
the two sets differed was a bug.

## Decision

`chess-core` has one small lexer (`pgn_lexer.rs`). Cutting a file into games and reading one game both use it.
`shakmaty` still reads each move and checks it against the position. `pgn-reader` is removed.

## Consequences

- One place decides what is a tag, a comment, a move or damage, and unknown text is always an error with a reason.
- Reading takes time in proportion to the size of the file. Tests cover a 100,000-game file and very long games.
- We maintain about 300 lines of parsing code, covered by unit and property tests.
- The dependency list in the requirements (D-2) still names `pgn-reader`. It is corrected with the next version of
  the requirements ([#66](https://github.com/Shumini/Chesson/issues/66)).
