# ADR 0031: A deep review beside the quick one, and one queue for both

Date: 2026-12-26. Status: accepted. Changes how reviews are kept ([ADR 0026](0026-game-reviews.md)).

## Context

A quick review takes about a second, and no more than a mistake needs to be seen. A player who wants to know more about
one game can wait for minutes (FR-REV-10), and one with hundreds of games lets them run overnight (FR-REV-11). Such work
is stopped in the middle nearly every time: the player closes the app, or the laptop sleeps. Nothing may be searched
twice then, and the engine must not get in the way of anything else (NFR-SAFE-01).

## Decision

- **A game has at most two reviews: a quick one and a deep one.** Every part of the app that shows one review of a game
  takes the deep one if there is one. The view `shown_reviews` says so once. The player can switch on the Review screen;
  the choice lasts until the game is opened again.
- **The deep review is made like the quick one**, with the same looks at the same kinds of positions
  ([ADR 0028](0028-review-in-two-looks.md)). Only the limit differs: a depth, or a time for each position. The closer
  looks go as deep as the first one, because a line that was found with less effort doesn't compare with the others. A
  deep review needs neither the round to warm up nor the closest look for puzzles.
- **It gives up on being the same everywhere.** With a time it can't be, and the player asked for more, not for the same.
  With a depth it is, unless the app was closed in between: then the next run of positions begins with an empty hash
  table in another place.
- **One queue, in the library**, with one row for a game. It holds what the player asked for, and whether they wait for
  it. The newest games, which are reviewed by themselves (FR-REV-01), are not in it, because they follow from the games.
  One job works through both, so there is one place to pause, and no two jobs compete for the engines.
- **What a deep review has found so far is kept with the queue**, look by look and position by position. After a forced
  quit only the positions that were being searched are lost, one for each engine. What another version of the engine
  found is thrown away. A quick review starts again, because it takes a second.
- **The job looks at the queue once a second** if something else has written to the library, and not only between two
  games. So a review stops when its game is deleted or nobody wants it any more, and one of many games gives way to one
  that the player waits for. News that doesn't concern it never stops it.
- **A depth and a time are compared by what they take on this computer.** The app offers only what goes deeper than the
  review that would be replaced.
- **Deep reviews run in the background only**, with half of the engines, and with one while the live engine thinks
  ([ADR 0029](0029-engines-give-way.md)), also if the game is open.
- **The time that is left is worked out, not measured.** Chesson knows how many nodes a search to each depth takes, about
  ([`scoring.md`](../spec/scoring.md#the-deep-review)), and learns from every review how many nodes an engine searches in
  a second on this computer. So it can say how long 500 games take before the first one begins.

## Alternatives

- **One review for each game, which the deep one replaces:** the requirement asks for both, and a player who compares a
  game with others needs reviews that were made in the same way.
- **As many reviews as the player asks for:** a list to look after, for a difference that few would see.
- **A job for each game:** 500 rows in the jobs panel, and an order that every new game would have to change.
- **The first look to the chosen depth, and closer ones with fixed nodes:** a third less work, but the second best line
  would then be compared with a best one that saw much more, and moves would be called Great that are not.
- **Three lines for every position:** simpler, and about 2.5 times the work.

## Consequences

- The schema changes, so libraries of test versions start again (ADR 0013).
- A deep review can disagree with the quick one, and the accuracy in the games list then changes.
- Each engine gets 64 MB for its hash table instead of 16 while it works on a deep review. On a computer with little
  memory fewer engines run.
- How far the estimate is off depends on the game: positions with many open lines take several times as long to a depth
  as quiet ones.
