# ADR 0028: Reviews search in runs, for one line first and for more only where it matters

Date: 2026-12-25. Status: accepted. Replaces the first part of the decision in [ADR 0026](0026-game-reviews.md), that
each position is searched on its own.

## Context

A review searched every position of a game from an empty hash table, for three lines, with 200,000 nodes. The project
owner asked for reviews that are far more efficient at the same quality, with one line on every move and three only
where the player made a mistake ([#119](https://github.com/Shumini/Chesson/issues/119)). A review must still be the same
on every computer (NFR-FUNC-04).

With one line and a tenth of the nodes the engine gets as deep as before. The evaluations are less steady, though, and a
label is the difference of two of them. Great needs a second line, and so does Brilliant.

## Decision

- **Runs of 16 positions.** One engine searches them one after another and keeps its hash table meanwhile. Neighbours in
  a game share most of their search, so their evaluations fit together. The runs begin at fixed places in the game and
  each starts from an empty hash table, so it still makes no difference which engine takes which run, or how many there
  are.
- **Two rounds.** The first one goes from the end of the run to its start, the second one from the start to the end, and
  only that one counts. So each position is judged with what came before it and what came after.
- **Closer looks** come after that, in runs of their own: two lines where the move could be the only good one
  and around a sacrifice, and three before each mistake. `crates/analysis` says where, `crates/review` asks for them.
- **The closest look** comes last, where a mistake may make a puzzle: three lines with 100,000 nodes. A puzzle with two
  solutions would teach the wrong thing, and without this look one in 32 nearly had two. It adds about 2.5% to the work.
- **After a crash, a run starts again,** because its answers depend on what the engine remembers. It fails if the next
  crash comes before it got any further.
- **The database stays as it is.** A review holds the nodes of the first look and the most lines of a position. The
  scoring version stands for the rest.

[`scoring.md`](../spec/scoring.md) has the numbers, how they were measured, and what fewer nodes would cost.

## Alternatives

- **One line for each position on its own, with fewer nodes:** at 50,000 nodes the labels are clearly worse than before.
- **More nodes only where the evaluation still moves:** no better than the same work spread evenly, and harder to
  explain.
- **Moving the lines of a closer look by as much as the two searches differ on the best move:** finds fewer of the Great
  moves that a much deeper search finds.
- **A whole game as one run:** no better, and several engines could not share a game that the player waits for.
- **Evaluations of known openings that come with the app,** or of positions from other games: saves at most a tenth, and
  the answers would depend on what was reviewed before.

## Consequences

- A review takes about a quarter of the work. A hundred times less isn't possible at this quality.
- If a review stops in the middle, up to 16 positions are searched again.
- A new Stockfish needs the measurement again, not only new reference reviews.
