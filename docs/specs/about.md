---
requirements: [FR-APP-15, NFR-LEG-01, NFR-LEG-02, NFR-A11Y-02, NFR-A11Y-05]
---

# About Chesson

The last section of Settings says which version of the app, the engine and the scoring this is. It leads to the source
code and shows the licence of everything in the app. It closes [#27](https://github.com/Shumini/Chesson/issues/27).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-15 | App version, engine version, scoring version and a link to the source code | `about.rs`, `about.test.ts`, `about.stories.svelte`, `tools/e2e/test/settings.e2e.ts` in the real app |
| FR-APP-15 | The list of licences is generated when the app is built and matches `THIRD_PARTY.md` | `tools/supply-chain/test/notices.test.ts`; CI finds the list in each installer |
| NFR-LEG-01 | The app offers its source code and carries the text of each licence | As above |
| NFR-A11Y-02, NFR-A11Y-05 | Usable by keyboard, and with text at 200% | `about.stories.svelte`; `large-text.stories.svelte`, "Licences" |

## Flow, screens and states

| The section | The licences |
| --- | --- |
| ![About Chesson](../screenshots/settings-about-light.png) | ![The licences](../screenshots/settings-licences-dark.png) |

- **Versions.** The engine is started to ask for its name, which includes its version, and then closed. If it doesn't
  start, the section gives the reason, and the rest is still there.
- **Source code** opens the repository in the browser. The page names what to open and never an address, so a page that
  was tampered with can't open anything else.
- **Licences** opens a window with a field that finds by name, licence or author. Chesson, the engine, the pieces and the
  sounds come first, then the libraries. Each opens to its authors, its address and the full text of its licence.
- The addresses in the list are text to select, not links.

## Edge cases

- A package with several licence files shows them all. One whose files only name the licences also gets the standard
  text.
- If the list can't be read, the window says why.

## Out of scope

- Phones: the list isn't in their packages yet, and the source code doesn't open there. Phase 4:
  [#108](https://github.com/Shumini/Chesson/issues/108).
- Version and licence of a puzzle pack: they are shown where packs are chosen
  ([#94](https://github.com/Shumini/Chesson/issues/94)).

## Plan

- `tools/supply-chain`: `shipped.ts` finds what ships, for the check and the list; `notices.ts` makes the list
  ([ADR 0025](../adr/0025-licence-list.md)).
- `apps/desktop/src/about.rs`: `app_info`, `open_web_page` and `licences`. `engine_name` is with the engine in
  `analyze.rs`.
- `apps/ui/src/lib/about`: the card, the window and what they show.
