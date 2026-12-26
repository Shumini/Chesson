---
requirements:
  - FR-APP-02
  - FR-APP-03
  - FR-IMP-01
  - FR-DAT-01
  - FR-TOD-03
  - NFR-A11Y-02
  - NFR-A11Y-05
  - NFR-PRIV-01
  - NFR-USE-01
  - NFR-USE-05
  - UF-01
---

# First start

Who opens Chesson for the first time sees a welcome and two questions: where they play, and how they want to train.
Then Today is there with their first plan, while their games and the puzzles come in the background. This is the second
half of slice 10 of Phase 1, [#92](https://github.com/Shumini/Chesson/issues/92), after [Today](today.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-02 | Who skips all questions reaches Today after 3 screens. Nothing explains the rules, the board or the pieces | `tools/e2e/test/first-start.e2e.ts` in the real app, `first-start.stories.svelte` |
| FR-APP-03 | Today opens at once, and the import and the download show in the jobs panel | `apps/desktop/src/first_start.rs`, `apps/ui/src/lib/first-start/first-start.test.ts` |
| UF-01, FR-IMP-01 | Each name is checked with one request while it is typed. A name that nobody has is named under its field, and Continue stays enabled | `apps/desktop/src/first_start.rs`, `first-start.test.ts`, `first-start.stories.svelte` |
| FR-DAT-01 | The last question says how big the download of the puzzles is, before it begins | `first-start.stories.svelte` |
| NFR-PRIV-01 | A site is asked only for a name that the player types. The downloads begin with the button on the last screen, which says so | `first-start.stories.svelte` |
| NFR-USE-05, NFR-A11Y-05 | One green button a screen, and text twice as large on the smallest phone | `first-start.stories.svelte`, `large-text.stories.svelte` |
| NFR-USE-01 | The newest games are imported and reviewed first, without another click. The two minutes are measured with testers at the gate of Phase 1 | |

## Flow, screens and states

| Welcome | Where do you play? |
| --- | --- |
| ![Three pieces, one sentence on what Chesson does, and Continue](../screenshots/first-start-welcome-light.png) | ![Two fields, one name found and one that nobody has](../screenshots/first-start-names-light.png) |

| How do you want to train? | On a phone |
| --- | --- |
| ![A rating band, the time a day, Skip and Start](../screenshots/first-start-goals-light.png) | ![The same question in the dark](../screenshots/first-start-phone-dark.png) |

| Screen | State | What the player sees | What they can do |
| --- | --- | --- | --- |
| Welcome | Default | What Chesson does, and that games and results stay on the computer | Continue |
| Accounts | Empty | Two fields | Skip, Back |
| Accounts | A name is typed | "Looking for anna…", then a green tick with the name as the site writes it, or "Chess.com has no player named “annna”." | Continue, Back |
| Accounts | A site is out of reach | Why, and that Chesson tries again at the start | Continue, Back |
| Goals | Default | 1200 to 1600 and 30 minutes are chosen, what is downloaded next, and about how big the puzzles are | Start, Skip, Back |
| Goals | The answers can't be saved | Why | Start or Skip again |

Nothing else of the app is there until the questions are done: no navigation, no shortcuts.

## Rules

- **The questions come once**, and again only if Chesson was closed before their end. With a new library they come again.
- **Skip on the goals** leaves 30 minutes, three tasks and a puzzle rating of 1500. The answer of the first question
  stays.
- **The first puzzle rating** is the middle of the rating band: 1000, 1400, 1800 or 2200 (A-8, DI-1). The first rated
  puzzle replaces it.
- **A name that nobody has isn't added.** A name that couldn't be checked is tried once more after the last question. If
  that fails too, a message says why, and Today still has "Add your games".
- **The puzzles** are downloaded unless they are there already. What happens without internet, and after an interruption,
  is the same as for the button on Today ([rated-puzzles.md](rated-puzzles.md)).

## Out of scope

- The language, which is asked for once there is more than one (NFR-I18N-02): Phase 2.

## Plan

- `crates/training`: `Strength`, the rating bands and where they begin.
- `crates/store`: `first_start.rs`, which keeps the answers in the settings of the library.
- `apps/desktop`: `first_start.rs` with `needs_first_start` and `finish_first_start`, and `check_player` in `accounts.rs`.
- `apps/ui/src/lib/first-start`: `FirstStartScreen` and `NameField`, and the classes `FirstStart` and `NameCheck`. The
  root layout shows them in the place of the app. `Segments` in `lib/design` is a question with a few short answers.
- `tools/e2e`: every test skips the questions first, and none can reach the internet.
