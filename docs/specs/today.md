---
requirements:
  - FR-TOD-01
  - FR-TOD-02
  - FR-TOD-03
  - FR-TOD-04
  - FR-TOD-05
  - FR-TOD-06
  - FR-TOD-07
  - FR-TOD-08
  - FR-APP-06
  - FR-ACC-01
  - FR-ACC-02
  - NFR-A11Y-02
  - NFR-A11Y-05
  - NFR-SAFE-03
  - NFR-USE-05
  - NFR-USE-06
  - UF-03
  - UF-04
---

# Today

The player opens Chesson and sees what to do: a few tasks that fit the time they have, each with the reason for it. They
start one, and only that task is on the screen until it is done. Their latest game and the puzzle of the
day stand beside the tasks. This is the first half of slice 10 of Phase 1,
[#92](https://github.com/Shumini/Chesson/issues/92). The second half is the [first start for new users](first-start.md).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-TOD-01 | For 15, 30 and 45 minutes and 2 to 5 tasks, the estimates add up to the budget ±20%, also after a task is replaced | `crates/training/src/plan.rs`, with any settings and any situation |
| FR-TOD-02 | Every kind of task has a reason with a number | `crates/store/src/plans/tests.rs`, `apps/ui/src/lib/today/format.test.ts` |
| FR-TOD-03 | Without games the plan has only puzzles. With the first game, a review comes in | `crates/training/src/plan.rs`, `crates/store/src/plans/tests.rs`, `tools/e2e/test/today.e2e.ts` in the real app |
| FR-TOD-04 | The same day shows the same plan, 04:00 brings a new one, and one task a day can be replaced | `crates/store/src/plans/tests.rs`, `tools/e2e/test/today.e2e.ts` |
| FR-TOD-05 | A task that is completed is marked as done, and the day's progress changes at once | `apps/desktop/src/training/plan.rs`, `today.stories.svelte`, `tools/e2e/test/today.e2e.ts` |
| FR-TOD-06, NFR-SAFE-03 | One quiet line counts the days that are done. No text speaks of a streak, a loss or a day that was missed, and there are no notifications | Review of the texts in `apps/ui/messages/en.json` |
| FR-TOD-07 | The latest game has its result, accuracy and one key moment, and they appear as soon as its review is done | `crates/review/src/lesson.rs`, `tools/e2e/test/today.e2e.ts` |
| FR-TOD-08 | The same date and pack give the same puzzle | `crates/puzzles/src/choose.rs`, `apps/desktop/src/training/plan.rs`, `tools/e2e/test/today.e2e.ts` |
| UF-04 | Start, leave midway, go on, replace, finish, and go on with the next one | `today.stories.svelte`, `tools/e2e/test/today.e2e.ts` |
| NFR-USE-05, NFR-USE-06, NFR-A11Y-05 | One green button a screen, windows from 360 × 640, and text twice as large | `today.stories.svelte`, `large-text.stories.svelte` |

## The rules

`chesson_training::plan` knows them.

- **What comes first.** The newest game that no plan has had yet, then the player's own mistakes, puzzles near their
  rating, the theme that needs it most, a rush, and further themes. The plan takes as many as the player wants tasks.
- **Own mistakes stand for the due cards** of FR-TOD-03. Repetition by schedule (FR-TAC-06) is Phase 2.
- **The theme that needs it most** is the one with the smallest share of solved puzzles, if that is under 60% in at least
  10 attempts. Otherwise it is the one with the fewest attempts, in a fixed order of themes that decide most games.
- **How long it takes.** One minute for a puzzle, a third of the budget for a review, and 5 minutes for a rush, or 3 if the
  player has only 15. Puzzles fill the time that is left.
- **Games.** Only finished games of the player count, and only the 20 newest, which are reviewed by themselves. Each game is
  a task once.
- **The day** begins at 04:00 local time (A-7). Its plan is made when Today first asks for it.
- **The plan stays as it is all day**, with two exceptions. While nothing is begun or replaced, other settings or the
  player's first games make a new one. An import brings those in any order, so the plan of that day follows the newest. And a task that can't be done any more, such as one whose game was deleted, makes room for another
  one. That doesn't use up the player's own replacement.
- **The number in a reason** is always the current one.

## The puzzle of the day

- **Which one.** The date chooses it among the puzzles rated 1350 to 1650 in the installed pack, so it needs no internet and
  is the same on every device with this version of the pack. No puzzle comes again before all of them had their day. It
  can't follow the player's rating, because then it would differ from one device to the other.
- **It is no part of the plan** and counts for no task. It is played in Train and changes the puzzle rating like any other
  puzzle. Train says "Puzzle of the day" in the place of the themes that the player chose, because these don't fit it.
- **A puzzle that the player hadn't finished in Train** comes after it. Nobody gets rid of a hard one that way.
- **Once it is tried**, the card says how that went. A puzzle that the player has met before counts as tried.

## What counts for a task

What the player does counts while they are at the task, from its Start or Continue until they leave or finish it.

| Task | Done with |
| --- | --- |
| Puzzles, a theme, own mistakes | The last puzzle, solved or not |
| Rush | A run of its kind that ends by itself, with the time or the third mistake. Ending it early doesn't count |
| Review | "Finish task", because only the player knows when they have seen enough |

The time of a review runs only while the player looks at it, not on another screen.

A theme from a task isn't kept as the player's own choice in Train.

## Flow, screens and states

| Today | On a phone |
| --- | --- |
| ![Three tasks, with the latest game and the puzzle of the day beside them](../screenshots/today-light.png) | ![The day's progress and the first tasks, in the dark](../screenshots/today-phone-dark.png) |

| At a task | Task done |
| --- | --- |
| ![A strip with the task, 6 of 10 done and Exit stands above the puzzle, in the place of the navigation](../screenshots/today-task-light.png) | ![Solved, time, puzzle rating and the way to the next task](../screenshots/today-task-done-light.png) |

| Screen | State | What the player sees | What they can do |
| --- | --- | --- | --- |
| Today | Default | Progress of the day, the tasks with minutes and reason, the latest game | Start the next task (the green button) or another one, Swap one, Open the review, Change time and tasks |
| Today | A task was left midway | "6 of 10 done" on it | Continue |
| Today | No games | A plan of puzzles, and "Add your games to get a plan built on your own mistakes" | Add your games |
| Today | Games, but none known to be the player's | "Your games name no player that is you", and that their name is missing | Open your profile |
| Today | No puzzle pack | "Needs a 22 MB download" on the first task that needs it, with the progress of the download later on. A task that can begin comes first for the green button | Download, or Swap |
| Today | No puzzle pack, offline | That puzzles need the download, and that the app is offline | Swap |
| Today | Puzzle of the day | A small board and who moves, or Solved or Not solved once it is tried. Without a pack it isn't there | Solve it |
| Today | Day done | "Your plan for today is done", and the count of days | Everything else in the app |
| Today | A game was played today and there is no room beside the tasks | The latest game above the tasks | |
| Today | The library can't be read | Why | Try again |
| Task | Any | The strip with the task, how far they are, and Exit. Train shows only what the task is about | Exit, which keeps the progress; Finish task, in a review |
| Task done | Any | Solved or accuracy, time, change of the puzzle rating, "2 of 3 done" | Next task, Back to Today |

The settings for time and tasks are the card "Daily plan" in Settings > Profile.

## Edge cases

- **The player opens another screen from the task**, such as Analyze from a puzzle: the navigation is back there. The task
  goes on when they return, and ends its count when they open Today.
- **Chesson closes during a task**: every finished puzzle is kept. A run that was going on isn't.
- **The day changes while the player is at a task**: what they do still counts for the day before. The navigation comes back
  with the next puzzle, and Today has the new plan.
- **The computer slept past 04:00**: Today reads the plan again when the window comes back to the front.
- **A copy of a game is merged into another one**: the task moves to the game that is kept.
- **The pack has too few puzzles for a theme**: puzzles are shown again, as in Train.

## Out of scope

- Weaknesses from the report, and a plan that learns from skipped tasks (FR-TOD-01, FR-TOD-10): Phase 2.
- Reminders (FR-TOD-09): Phase 2.

## Plan

- `crates/training`: `plan.rs`, the rules above without any I/O.
- `crates/store`: the tables `plans` and `plan_tasks`, the column `puzzle_attempts.task`, and `plans.rs`. How far a task is
  comes from its attempts, so the two can't disagree.
- `crates/puzzles`: `Pack::daily`, the puzzle of a day.
- `crates/review`: the key moment of a game: the player's worst mistake, or their opponent's if they made none.
- `apps/desktop`: `training/plan.rs`, with the commands `open_today`, `start_task`, `leave_task`, `finish_review_task`,
  `look_at_task`, `replace_task`, `open_daily_puzzle`, `latest_game`, `plan_settings` and `set_plan_settings`. It remembers the task that the player is at.
- `apps/ui/src/lib/today`: `TodayScreen`, `TaskCard`, `LatestGame`, `DailyPuzzle`, `FocusStrip`, `TaskDone`, `PlanCard`, and the class
  `Today`.
