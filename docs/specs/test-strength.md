---
requirements: [NFR-MNT-02, FR-APP-05, FR-APP-11, FR-APP-16, FR-ANA-01, FR-ANA-02, FR-ANA-09, FR-ACC-01, FR-ACC-02, FR-TAC-01, FR-TAC-02, FR-TAC-04, FR-TAC-10, FR-TAC-12, FR-REV-19, FR-DAT-08, NFR-A11Y-02, NFR-A11Y-04, NFR-SAFE-04, NFR-PRIV-01, NFR-REL-05]
---

# Test strength

Three CI jobs ask whether the tests would notice a mistake: line coverage and mutation tests for the rules of chess, the
scoring and the training, and end-to-end tests of the desktop app. This closes
[#24](https://github.com/Shumini/Chesson/issues/24) and [#14](https://github.com/Shumini/Chesson/issues/14).
ADR 0022 records the choice of tools.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-MNT-02 | Line coverage 90% or more in `chess-core`, `analysis` and `training` | The `Line coverage of chess-core, analysis and training` CI job |
| NFR-MNT-02 | No surviving mutants in changed code | The `No surviving mutants in changed code` CI job |
| NFR-FLEX-01, NFR-A11Y-01 | Every story passes in all four themes in WebKit too, which draws the app on Macs and Linux | The `Every screen in WebKit` CI job |
| FR-APP-16 | Drag and drop, click-click and keyboard moves, promotion and flipping, in the real app | `tools/e2e/test/board.e2e.ts` |
| FR-ANA-09, FR-ACC-01 | A typed move is played, or refused with the reason, in the real app | `tools/e2e/test/board.e2e.ts` |
| FR-ANA-01 | Stockfish analyses the position on the board, and the evaluation bar is as big as it says, in the real app | `tools/e2e/test/board.e2e.ts` |
| FR-APP-11, FR-APP-05 | After a restart the analysis is there again, from the side that a shortcut turned it to, in the real app | `tools/e2e/test/board.e2e.ts` |
| FR-REV-01, FR-REV-04, FR-REV-06, FR-REV-07 | A pasted game is reviewed by Stockfish with the worst mistake in words, and the review is there again after a restart, in the real app | `tools/e2e/test/review.e2e.ts` |
| FR-TAC-01, FR-TAC-02, FR-TAC-04, FR-TAC-10, FR-TAC-12 | A puzzle is solved, failed and done with a hint, the rating changes with each and is there again after a restart, in the real app | `tools/e2e/test/puzzles.e2e.ts` |
| FR-TAC-07, FR-TAC-12 | A rush ends with the third mistake, and its best score is there after a restart, in the real app | `tools/e2e/test/puzzles.e2e.ts` |
| FR-TAC-05, FR-TAC-12 | A mistake in a pasted game becomes a puzzle once the player's name is known, and stays solved after a restart, in the real app | `tools/e2e/test/review.e2e.ts` |
| FR-APP-02, FR-APP-03, UF-01 | Who skips every question is at Today after three screens and isn't asked again, and the answers set the first plan and the puzzle rating, in the real app | `tools/e2e/test/first-start.e2e.ts` |
| FR-TOD-01, FR-TOD-03, FR-TOD-04, FR-TOD-05 | A task of the day is left midway and gone on with after a restart, another one is swapped, and a rush finishes the third, in the real app | `tools/e2e/test/today.e2e.ts` |
| FR-TOD-08 | The puzzle of the day is solved, and is still solved after a restart, in the real app | `tools/e2e/test/today.e2e.ts` |
| FR-TOD-02, FR-TOD-03, FR-TOD-07 | The first game becomes a task and the latest game on Today, with its accuracy, in the real app | `tools/e2e/test/today.e2e.ts` |
| FR-ANA-02 | A piece dragged in the position editor moves no other piece, in the real app | `tools/e2e/test/board.e2e.ts` |
| FR-ACC-02, NFR-A11Y-02 | A move is played with the keyboard alone, in the real app | `tools/e2e/test/board.e2e.ts` |
| FR-REV-19 | A game is opened and played through with the keyboard alone, with a variation, in the real app | `tools/e2e/test/review.e2e.ts` |
| FR-DAT-08, NFR-REL-05 | With Stay offline on, the app asks no site for anything, from any screen and after a restart, and everything on this computer works | `tools/e2e/test/network.e2e.ts` |
| NFR-PRIV-01 | The app asks only the sites that the player had it ask | Every end-to-end test: see below |
| NFR-A11Y-04 | The evaluation bar and the arrows stay apart with each kind of colour blindness, and every kind of move has its own sign | `apps/ui/src/lib/design/contrast.test.ts` |
| NFR-SAFE-04 | No animation that repeats is faster than three times a second | `apps/ui/src/lib/design/flashes.test.ts` |
| NFR-SAFE-04 | Nothing flashes in recordings of UF-01 to UF-05 | By hand, on 26 December 2026: recordings of the end-to-end tests of these flows, 30 pictures a second, measured for changes of 10% in luminance. Nothing changed more than three times in a second, except where the test itself went through four screens in that time |

The component tests check the other criteria of the board.

## Coverage

Each crate has to reach 90% by itself, because a total can hide one that falls. `cargo llvm-cov` counts the test modules
inside the source files too, which adds a few points at most.

## Mutation tests

`cargo mutants` makes small mistakes in the code, one at a time, and runs the tests of the crate. A mutant survives when
every test still passes. On a pull request it changes only the lines that the pull request changes in `chess-core`,
`analysis` and `training`. When there are none, the job ends before it installs anything.

- A mutant that never ends counts as noticed.
- A survivor needs a better test. If the mutant does the same as the code, it goes in `exclude_re` in
  `.cargo/mutants.toml` with the reason.
- Code that was there before is not checked until someone changes it. A run of everything takes about 15 minutes.

## End-to-end tests

`pnpm e2e` fetches Stockfish, builds the UI and a debug build of the app that contains it, then plays in the app's window
as a player would.
`tauri-driver` passes the commands on to WebKit. The page, the IPC and Rust are the real ones, so these tests find what
the component tests cannot: a command without a grant, or a type that does not match.

- Each test starts the app with an empty home folder of its own. A test that needs puzzles gets a pack of four, which
  `pnpm e2e` writes with `crates/puzzles/examples/test_pack.rs`.
- The app gets no way out to the internet: a small proxy in the test notes each site that it asks for and answers none.
  A test fails when that is a site it didn't expect. Without puzzles the app asks GitHub for some, as the last question
  for a new player says.
- It gets no message bus of a desktop either, so a test depends on nothing outside. Without a desktop, each start of the app would wait 30 seconds for a portal that never answers.
- Tests find things by role and by their text in `apps/ui/messages/en.json`, not by class.
- Tests wait for what a player would see, for up to 10 seconds, and never for a fixed time.
- When a test fails, a picture of the window goes to `tools/e2e/failures`. CI keeps it for 7 days as `e2e-failures`.

To run them on Ubuntu or Debian:

```sh
sudo apt-get install webkit2gtk-driver xvfb
cargo install tauri-driver --version 2.2.0 --locked
xvfb-run -a -s "-screen 0 1440x1000x24 -noreset" pnpm e2e
```

`xvfb-run` gives the app a screen that nobody sees. Without it, the windows open on yours. `-noreset` keeps that
screen as it is when the app closes: otherwise it starts over, and refuses an app that starts at that moment, as the
tests of a restart do.

## Not in this slice

- Windows and macOS. Windows would need a driver for its own browser engine, and macOS has none for WebKit in an app.
  The component tests and the Rust tests run there.
- The clipboard is checked by pasting, because the app gives no page the right to read it.
