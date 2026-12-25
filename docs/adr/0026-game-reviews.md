# ADR 0026: Reviews search each position on its own, in a pool of engines, and are stored whole

Date: 2026-12-23. Status: accepted. How positions are searched has changed since
([ADR 0028](0028-review-in-two-looks.md)), and how many engines the background gets ([ADR 0029](0029-engines-give-way.md)).

## Context

A review needs the engine's opinion on every position of a game: within 4 seconds on 8 cores (NFR-PERF-02), the same on
every computer (NFR-FUNC-04), going on after a crash or a restart (NFR-REL-02, NFR-REL-06), and without slowing down the
computer (NFR-SAFE-01). Its results must stay comparable when the scoring model or the engine changes (FR-REV-03,
FR-REV-17).

## Decision

- **A pool of engines with one thread each**, in `crates/engine`. Every position is searched on its own, from an empty
  hash table, with a fixed number of nodes. There are as many engines as physical cores but one, at most
  eight, and only as many as fit into a quarter of the memory. The game that is open goes before the games in the background, and while the
  live engine thinks, the background keeps to one.
- **`crates/review` ties it together.** It asks the pool about the positions of a game, has `crates/analysis` judge
  them, and stores the result. `crates/analysis` stays pure: it is given what the engine found, and returns labels,
  accuracy, rating, phases and moments.
- **One row for each review and one for each position**, in the tables `reviews` and `review_positions`. The review holds
  the scoring version, the engine and how it searched. A position holds the score, the engine's lines as text, and the
  label of the move that led there. What was judged is stored, not worked out again, so an old review shows what it
  always did.
- **A review belongs to one game.** A new one takes its place. It goes when the game does, or when the game gets more
  moves.
- **The names of the openings are compiled into the app**, from the Lichess openings (CC0), and found by position. So a
  transposition gets its name too, and nothing has to be downloaded.

## Alternatives

- One engine with many threads, from the first move to the last: it reuses its hash table and gets a little deeper in the
  same time, but two runs never give the same result.
- A fixed time or depth instead of nodes: a slower computer would give another review, or need much longer.
- Storing a review as one block of JSON: simpler to write, but the games list, statistics and later the training from
  mistakes need single values out of it.
- Storing only the scores and judging again when a game is opened: old games would silently change with every new
  version of the model.

## Consequences

- A review of a long game takes a few seconds longer than a search that reuses its hash table.
- Each engine needs about 60 MB, the first one about 270 MB.
- About 200 bytes are stored for each position. So 10,000 reviewed games of 40 moves need about 170 MB.
- A change to the scoring model needs a new `SCORING_VERSION`. Reviews with an older one can be found and offered again
  (FR-REV-17, Phase 2).
