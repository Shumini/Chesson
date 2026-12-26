---
requirements:
  - FR-REV-10
  - FR-REV-01
  - FR-REV-09
  - NFR-REL-06
  - NFR-SAFE-01
  - NFR-USE-06
  - UF-03
---

# Deep analysis

A player who wants to know more about a game has it analyzed again, to a depth or for a time that they choose. It happens
in the background, and the quick review stays beside the deep one. This is the first part of slice 7 of Phase 1,
[#92](https://github.com/Shumini/Chesson/issues/92). The second one is analyzing many games at once.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-REV-10 | Both analyses are stored | `crates/store/src/reviews.rs`, `crates/review/src/queue.rs` |
| FR-REV-10 | The review shows the deepest by default, with a switch | `crates/review/src/session.rs`, `review-screen.stories.svelte`, `tools/e2e/test/review.e2e.ts` in the real app |
| FR-REV-10 | At a chosen depth or time, in the background | `crates/engine/tests/pool.rs`, `crates/review/src/method.rs`, `crates/jobs/src/reviews.rs` |
| FR-REV-01, FR-REV-09 | The quick review comes first, and is the same as before | `crates/review/tests/reference_games.rs`, `crates/review/src/queue.rs` |
| NFR-REL-06 | After a forced quit, a deep review goes on, and what was found isn't searched again | `crates/review/src/queue.rs`, `crates/jobs/src/reviews.rs` |
| NFR-SAFE-01 | The engines stay within a quarter of the memory with the larger hash table too | `crates/engine/src/budget.rs` |
| NFR-USE-06, UF-03 | A phone and larger text have room for it, and the player hears when it is ready | `review-screen.stories.svelte`, `large-text.stories.svelte` |

## Flow, screens and states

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
- **The live engine is thinking:** the deep review keeps one engine, and takes longer than was said.

## Out of scope

- Analyzing many games at once (FR-REV-11, UF-11), and less work on a hot computer (NFR-SAFE-01): the second part of this
  slice.
- Only when idle, and keeping the computer awake (FR-REV-12): Phase 2.
- Fewer threads on battery (NFR-PERF-11): Phase 3.
- Marking reviews that an older version made (FR-REV-17): Phase 2.

## Plan

- `crates/engine`: the pool searches to a depth and for a time, stops in the middle of a position, and says what it spent.
- `crates/store`: `reviews` has a pass, `review_queue` holds what the player asked for, and `review_drafts` what an
  unfinished deep review has found.
- `crates/review`: `Method::deep`, `queue.rs` for the queue, `estimate.rs` for the time.
- `crates/jobs`: the job for the newest games now works through the queue as well.
- `apps/desktop`: the commands `deep_review_choices`, `request_deep_review`, `cancel_deep_review` and `show_review`.
- `apps/ui/src/lib/review`: `ReviewDepth`, the button and its menu, and `DeepReviewDialog`.
