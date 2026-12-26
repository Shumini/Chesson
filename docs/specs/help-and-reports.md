---
requirements: [FR-APP-13, NFR-USE-08, NFR-PRIV-03, NFR-PRIV-01, FR-DAT-08, NFR-A11Y-02, NFR-A11Y-05, NFR-REL-08]
---

# Help, privacy and reports of problems

The app explains itself, says what it sends to whom, and helps a tester to report what doesn't work. Nothing in it sends
anything.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-USE-08 | Each screen links to its help page, and scoring is explained in plain words | `help.test.ts`, `help.stories.svelte` "Pages", `tools/e2e/test/settings.e2e.ts` |
| FR-APP-13 | The report lists everything in it; closing it sends and saves nothing | `report.rs`, `help.test.ts`, `help.stories.svelte` "Report", the same end-to-end test |
| NFR-PRIV-03 | The policy is in the app, and lists every host and what is sent | `crates/net/src/tests.rs`, `help.stories.svelte` "Privacy" |
| NFR-A11Y-02, NFR-A11Y-05 | Usable by keyboard, and with text at 200% | `help.stories.svelte`, `large-text.stories.svelte` |

## Flow, screens and states

| How moves are judged | Report a problem |
| --- | --- |
| ![The help page about the kinds of moves](../screenshots/help-moves-light.png) | ![What is in the report](../screenshots/report-problem-light.png) |

**Help** stands above Settings in the navigation, and F1 opens it too. It begins with the page of the open screen. The other
pages are beside it, and also "How moves are judged" and "Privacy". In narrow windows the navigation is a bar without room
for Help. There F1, the command palette and Settings > About Chesson lead to it.

**Privacy** has the hosts from `chesson_net::CONTACTS`, so a new host shows up by itself. What each is sent goes by its
`Purpose`, and a new purpose doesn't compile without a text. [`PRIVACY.md`](../../PRIVACY.md) says the same for readers on
the web, and a test fails if a host is missing there.

**Report a problem** is in the help, in Settings > About Chesson, in the command palette, and on the screen for a library
that can't be opened.

1. The window lists the parts of the report. Each opens to its full text: the versions of the app, the system, the web view,
   the engine and the scoring, and the newest 500 kB of the log.
2. **Save report…** writes exactly what the window shows to a file that the player chooses.
3. **Write on GitHub** opens a new issue in the browser. It carries nothing over: the player attaches the file.

| State | What the player sees |
| --- | --- |
| Being put together | Grey lines, because the engine is asked for its version |
| Engine doesn't start | The reason in the place of its version |
| Log can't be read | The reason in the place of the log |
| Saved | "Report saved." |
| Not saved | The reason. The report is still there |

## Edge cases

- The player cancels the system's window for saving: nothing is written, and the report stays open.
- The log grows after the window opened: the file has what the window showed.
- The report is in English in every language, for those who read it.

## Out of scope

- A website with the policy: the page on GitHub is the website until there is one.
- Answers inside the app. The player writes on GitHub.

## Plan

- `crates/logs/src/newest.rs`: the end of the log. `apps/desktop/src/report.rs`: `look_at_report` and `save_report`.
- `crates/net`: `Contact::purpose` is a kind now, no longer an English sentence.
- `apps/ui/src/lib/help`: the pages, the two windows and their place in the root layout.
