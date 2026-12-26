---
requirements:
  - FR-REV-10
  - FR-REV-11
  - FR-REV-01
  - FR-REV-09
  - NFR-REL-06
  - NFR-SAFE-01
  - NFR-SAFE-02
  - NFR-USE-06
  - UF-03
  - UF-11
---

# Deep analysis

A player who wants to know more about a game has it analyzed again, to a depth or for a time that they choose. It happens
in the background, and the quick review stays beside the deep one. They can also choose many games and have all of them
reviewed at once. This is slice 7 of Phase 1, [#92](https://github.com/Shumini/Chesson/issues/92).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-REV-10 | Both analyses are stored | `crates/store/src/reviews.rs`, `crates/review/src/queue.rs` |
| FR-REV-10 | The review shows the deepest by default, with a switch | `crates/review/src/session.rs`, `review-screen.stories.svelte`, `tools/e2e/test/review.e2e.ts` in the real app |
| FR-REV-10 | At a chosen depth or time, in the background | `crates/engine/tests/pool.rs`, `crates/review/src/method.rs`, `crates/jobs/src/reviews.rs` |
| FR-REV-11 | The player chooses games by filter or one by one, and sees how long it takes | `crates/store/src/review_queue.rs`, `crates/review/src/estimate.rs`, `games-screen.stories.svelte` |
| FR-REV-11 | The newest game comes first, and only what a game lacks is made | `crates/review/src/queue.rs` |
| FR-REV-11, NFR-REL-06 | 500 games go on after a forced quit, and none is analyzed twice | `crates/jobs/tests/killed.rs` kills the process three times |
| UF-11 | Choosing, starting and going on after a restart in the real app | `tools/e2e/test/review.e2e.ts` |
| UF-11 | The app asks after a large import | `import-dialog.stories.svelte`, `accounts.stories.svelte` |
| NFR-SAFE-02, UF-11 | A full disk stops the queue with a clear message, and it goes on later | `crates/jobs/src/reviews.rs` |
| FR-REV-01, FR-REV-09 | The quick review comes first, and is the same as before | `crates/review/tests/reference_games.rs`, `crates/review/src/queue.rs` |
| NFR-REL-06 | After a forced quit, a deep review goes on, and what was found isn't searched again | `crates/review/src/queue.rs`, `crates/jobs/src/reviews.rs` |
| NFR-SAFE-01 | The engines stay within a quarter of the memory with the larger hash table too | `crates/engine/src/budget.rs` |
| NFR-SAFE-01 | The engines do less while the system says that the computer is hot | `crates/engine/src/heat.rs`, `crates/engine/src/pool.rs`, `crates/engine/tests/live.rs` |
| NFR-USE-06, UF-03 | A phone and larger text have room for it, and the player hears when it is ready | `review-screen.stories.svelte`, `large-text.stories.svelte` |

## Flow, screens and states

### One game

1. Beside the names of the players, a button says which review is shown: "Quick review", "Depth 22" or "10 seconds per
   position". Its menu switches between the two and has "Analyze deeper…".
2. That opens a window with five depths and four times. Behind each stands how long it takes for this game on this
   computer. Depth 22 is chosen.
3. The deep review comes before all other games in the background. The button says how far it is, and its menu leads to
   the jobs, where it can be paused, and cancels it. The player can go on with the quick review, open another game or
   close the app.
4. When it is done, the Review screen shows it, with a message. If the player looks at another game, it is there when
   they come back.

| The menu | The window |
| --- | --- |
| ![Which review is shown, and the way to a deeper one](../screenshots/review-depth-menu-dark.png) | ![How deep, and how long that takes](../screenshots/review-deeper-light.png) |

| State | What the button says | What the menu has |
| --- | --- | --- |
| The quick review runs | Quick review | "Analyze deeper…" can't be pressed yet |
| Reviewed | Quick review, or how deep it went | Both reviews, and "Analyze deeper…" |
| Asked for | Deeper, waiting | "Show jobs", "Cancel deeper analysis" |
| Running | Deeper, 34% | The same |
| Paused, or stopped by an error | Deeper, paused, or Deeper, stopped | The same. The jobs say why, and have Try again |

### Many games

1. "Select" in History shows a check box on every game. A press on a game chooses it, and doesn't open it. "Select all
   1,156" chooses every game that matches the filters, also those that the list hasn't read yet. A press then leaves one
   out. Escape and "Cancel" end it.
2. "Analyze…" opens the same window as for one game, with "Quick review" as well. Behind each choice stands how many of the
   games it is for and how long they take. A game that has that review, or a deeper one, isn't counted.
3. The games wait for the engine, the newest first. The jobs panel shows how far it is and how long it still takes, and
   pauses, resumes or cancels it. One message at the end says that it is done.
4. After an import or a sync with more than 20 new games, its window and its message have "Analyze all games…", because
   only the newest 20 are reviewed by themselves.

| Choosing games | How deep, and how long that takes |
| --- | --- |
| ![Games with check boxes, and above them how many are chosen](../screenshots/history-select-dark.png) | ![The quick review, five depths and four times, each with the number of games](../screenshots/review-many-light.png) |

![The window after a large import](../screenshots/import-finished-many-light.png)

What the engine does and what it costs is in [`scoring.md`](../spec/scoring.md#the-deep-review), and how it is kept in
[ADR 0031](../adr/0031-deep-reviews.md).

## Edge cases

- **A game has a deep review and the player asks for another one:** the new one takes its place when it is done. The
  window offers only what takes longer than the one that is there. After 30 seconds for each position there is nothing,
  and the window says so.
- **The app is closed or crashes:** the deep review goes on after the next start, with the positions that are missing. If
  the engine has another version then, it starts again.
- **The game gets more moves:** both reviews go, and a deep one that was asked for begins again.
- **The game is deleted:** nothing is searched while it is gone. If it is restored, the review goes on.
- **The scoring rules change:** both reviews are of no use. The quick one is made again when the game is opened.
- **Cancelled:** what was found is thrown away. If the player cancels the whole job in the jobs panel, "Try again" there
  goes on where it was, unless the player has asked for another one since.
- **Games are chosen one by one and then the filters change:** they stay chosen. "Select all" doesn't, because it meant
  other games.
- **A game that the player waits for:** it goes before the many.
- **A game got its review in another way in the meantime,** because it was opened: it leaves the queue.
- **The disk is full:** the job stops and says so. "Try again" goes on with the same game.
- **The computer gets hot:** one engine goes on until a minute after the system has last said so
  ([ADR 0032](../adr/0032-less-work-when-hot.md)).
- **There is nothing to do for the chosen games:** the window says so, and has nothing to start.
- **The live engine is thinking:** the deep review keeps one engine, and takes longer than was said.

## Out of scope

- New statistics after the last game (UF-11 step 4): Phase 2, with the statistics.
- Only when idle, and keeping the computer awake (FR-REV-12): Phase 2.
- Fewer threads on battery (NFR-PERF-11): Phase 3.
- Marking reviews that an older version made (FR-REV-17): Phase 2.

## Plan

- `crates/engine`: the pool searches to a depth and for a time, stops in the middle of a position, and says what it spent.
  `Heat` knows whether the computer is hot.
- `crates/store`: `reviews` has a pass, `review_queue` holds what the player asked for, and `review_drafts` what an
  unfinished deep review has found. `Selection` is what the player chose, a filter or a list of games.
- `crates/review`: `Method::deep`, `queue.rs` for the queue, `estimate.rs` for the time.
- `crates/jobs`: the job for the newest games now works through the queue as well.
- `apps/desktop`: the commands `deep_review_choices`, `request_deep_review`, `cancel_deep_review` and `show_review`, and
  for many games `offered_reviews` and `request_reviews`.
- `apps/ui/src/lib/review`: `ReviewDepth`, the button and its menu, and `ReviewDialog`, the window for one game or many.
- `apps/ui/src/lib/library`: `GameSelection`, and the check boxes on the cards.
