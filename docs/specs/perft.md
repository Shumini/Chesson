---
requirements: [NFR-FUNC-01]
---

# Perft: prove move generation in CI

Every review, puzzle and drill rests on legal move generation. This slice proves it against the published
perft counts for standard chess and Chess960, through `chesson-core`'s own API, on every pull request.
It closes [#18](https://github.com/Shumini/Chesson/issues/18).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-FUNC-01 | 100% of standard perft suites to depth 6 pass in CI | `crates/chess-core/tests/perft.rs`, run deep by the `Perft` CI job: the standard suite to depth 6, the tricky suite in full, the Chess960 suite to depth 5 |

The standard suite meets the criterion's depth 6. Chess960, which the requirement also covers, is checked by the
tricky suite in full and by all 960 Chess960 starting positions to depth 5, about 17 billion nodes. The Chess960
suite stops at depth 5 because depth 6 is about 500 billion nodes: the `Perft` job would grow from about a minute
to about fifteen minutes on CI's four cores, on every pull request.

## Suites and depths

| Suite | Positions | Read as | `cargo test` | `Perft` job (`CHESSON_PERFT=deep`, release) |
| --- | --- | --- | --- | --- |
| `standard.perft` | The six Chess Programming Wiki positions, plus position 4 mirrored | Standard | Counts up to 100,000 nodes | Depth 6 (about 19 billion nodes) |
| `tricky.perft` | 26 edge cases: en passant pins, castling, promotions, double checks | Chess960 (some use X-FEN) | Counts up to 100,000 nodes | Every count |
| `chess960.perft` | All 960 starting positions after a few moves | Chess960 | Counts up to 100,000 nodes | Depth 5 (about 17 billion nodes) |

Ten tricky positions cannot arise in a game, for example a check that no last move could give. Chesson refuses them
as illegal, as it would refuse them in a FEN the user types, and a test pins that list.

A second test walks the tree through the string API the app uses, `legal_moves` and then `play` with each move's
UCI and with its SAN, to depth 3. Both notations must lead to the same FEN, and the walk must reach the
perft count. This covers SAN and UCI output, notation parsing and FEN output.

## API added

- `chesson_core::perft(fen, variant, depth)`: the count, through the same FEN reader the app uses.
- `chesson_core::Variant` (`Standard`, `Chess960`): which castling rules a FEN is read with. `legal_moves` and
  `play` stay standard-only. Chess960 games in the app are FR-IMP-14, in phase 2.

## Out of scope

- Depth 6 of the Chess960 suite: about 500 billion nodes.
- shakmaty's `random.perft` (6,838 positions from random games). Its header reserves all rights to its author,
  so it is not copied here.
- The tricky positions that cannot arise in a game, listed above.
