---
requirements: [NFR-PERF-01, NFR-PERF-03, NFR-PERF-09, FR-DB-01]
---

# Measuring how fast the app is

The budgets for the start, for smooth movement and for the answer to a move are about a computer that a player has. A
computer of CI has no graphics card and shares its processor, so what it measures says little. `pnpm measure` therefore
runs by hand on the reference machine (A-1), before each release.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-PERF-01 | A start takes less than 1 s, timed before each release | `the start` in `tools/e2e/measure/speed.measure.ts` |
| NFR-PERF-09 | From a drop to the new board less than 50 ms | `moves on the board`, there too |
| NFR-PERF-03 | 99 of 100 frames in time for a screen of 60 Hz while pieces are dragged | `moves on the board`, there too |
| NFR-PERF-03, FR-DB-01 | The same while 50,000 games scroll | `the list of 50,000 games`, there too |

## How to run it

On Linux, with what [the end-to-end tests](test-strength.md#end-to-end-tests) need, on mains power and with nothing else
running:

```sh
pnpm measure
```

It builds the app as for a release and uses it through WebDriver, in a window on your screen. Each measurement has an
empty library of its own in a temporary folder, so it never touches yours. It prints every number, and fails for each
one over its budget.

- The start is the time in the log between its first line and the first picture of the page.
- A frame counts as late after 25 ms. On a screen of 60 Hz each frame takes 16.7 ms, a late one 33.3 ms, and the page's
  clock is a little off.
- On a screen with more than 60 pictures a second the frames are shorter, and the budget stays the same.
- WebDriver has no driver for the app on Windows and macOS. There the start is in the log too, which "Report a problem"
  shows, and the rest is on the [beta test list](../beta-test.md).

## What was measured so far

On 26 December 2026, on a cloud computer with 4 shared cores and no graphics card. The reference machine is still to be
measured.

| | As it is | With `WEBKIT_DISABLE_COMPOSITING_MODE=1` |
| --- | --- | --- |
| A start, the slowest of five | 0.73 s | |
| From a drop to the new board, the slowest of five | 630 ms | 27 ms |
| A frame while pieces are dragged, 99 of 100 | | 46 ms |
| A frame while 50,000 games scroll, 99 of 100 | 145 ms | 27 ms |

The first column is what it costs to imitate a graphics card on the processor, which the second one leaves out. The page
itself is quick: after a drop its main thread was never busy for more than 26 ms.
