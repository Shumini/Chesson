# ADR 0029: Engines give way to everything else

Date: 2026-12-25. Status: accepted. Changes how many engines review in the background
([ADR 0026](0026-game-reviews.md)).

## Context

On the project owner's laptop everything was slow while Chesson had a position open. Its processor was held at an eighth
of its speed at that moment, for a reason outside Chesson. Stockfish then took 7 of the 8 cores, with the same priority
as the desktop, and 1.9 GB of a memory that was nearly full. NFR-SAFE-01 asks Chesson to protect the computer, and a
free core isn't enough for that when the computer is slow or busy.

## Decision

- **Engines have a lower priority than other programs.** The guard ([ADR 0021](0021-bundled-engine.md)) lowers its own
  before it starts the engine, which inherits it: a niceness of 10 on Linux and macOS, "below normal" on Windows.
- **On Linux they also have a session of their own**, with the same niceness. Most desktops there share the processor
  between sessions first, and compare priorities only within one. Without this, engines would give way to Chesson's own
  window, but not to the rest of the desktop.
- **The live engine takes half of the physical cores** unless the player chooses otherwise, and a thirty-second of the
  memory up to 512 MB. It was all cores but one, and an eighth of the memory up to 2,048 MB (A-12).
- **Reviews in the background use half of the engines** of the pool, and still one while the live engine thinks. A game
  that the player waits for gets all of them.

## What was measured

On a cloud computer with 4 cores:

| | Before | Now |
| --- | --- | --- |
| Four busy programs beside the live engine get, of the processor | 80% | 97% |
| Depth after 28 seconds in a middlegame position, 3 threads, three lines, 2,048 MB and 512 MB | 31 | 31 |
| Memory of the live engine | 2,350 MB | 780 MB |

The 512 MB were 62% full by then. With 128 MB the depth was the same, but the table was full, and players can choose more
than 30 seconds.

## Alternatives

- **The lowest priority:** the engine would nearly stop while anything else is busy, and the player would wait for an
  evaluation without knowing why.
- **`SCHED_IDLE` on Linux:** the same, and it counts only within a session too.
- **A control group of systemd:** not on every Linux, and it needs D-Bus.
- **Measuring how busy the computer is, and using fewer threads then:** the system does that better, and at once.
- **Pausing the background while the player uses the app:** FR-REV-12 has that as a choice, for phase 2.

## Consequences

- With half the threads the live engine gets a little less deep in the same time. Settings offer all cores.
- The newest games are reviewed about half as fast in the background.
- `rustix` lowers the priority without unsafe code. It was in the app on Linux already.
- Engines that players add in phase 2 get the same priority, because they run behind the guard too.
