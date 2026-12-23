# The puzzles of TD-7

`puzzles.csv` has 1,967 puzzles of the [Lichess puzzle database](https://database.lichess.org/#puzzles) (CC0-1.0), as
published in December 2026: up to 300 for each of the themes that name one of our motifs, played at least 1,000 times
and with a popularity of 90 or more. The test `puzzles.rs` measures with them how well the tactics of a move are found
(FR-REV-21).

Each row has the puzzle's id, its position, its moves, and for each motif `yes`, `no` or nothing. The first move is the
mistake that the puzzle begins with, and the others are the solution. Nothing means that nobody can say from the
puzzle's data, so the motif isn't counted there.

## Where the answers come from

They don't come from Chesson's code.

- **Fork, skewer, discovered attack:** Lichess's theme of that name (also `discoveredCheck`), in puzzles with the theme
  `short`, where the player finds two moves. Lichess ignores the last move of a solution, so there the theme speaks of
  the first one, which is the one that is looked at. Only a discovered check has its theme at any move, so there both
  are. Longer puzzles have nothing here. Neither has the fork in puzzles
  with a pin, because Lichess doesn't see forks that work only because a piece is pinned.
- **Hanging piece:** Lichess's theme, which is about the first move of the solution.
- **Pin:** Lichess's theme and [python-chess](https://python-chess.readthedocs.io) agree: a move of the solution pins a
  piece to its king that wasn't pinned before, or none does. Where the two disagree there is nothing.
- **Mate threat:** python-chess. After the first move of the solution, the other side passes, and there is a mate in one
  that wasn't there before.

## What the numbers don't say

The rules in `docs/spec/tactics.md` were improved until they did well on these puzzles, so in games they can do a little
worse. Puzzles also have more tactics than games. The content review of NFR-FUNC-05 looks at explanations from games.
