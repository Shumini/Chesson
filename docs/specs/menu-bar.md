---
requirements: [FR-APP-17, FR-APP-04, FR-APP-05]
---

# The menu bar of a Mac

On a Mac, everything the app can do is in the menu bar too, where people look for it, search it through Help and hear it
from VoiceOver. It closes [#80](https://github.com/Shumini/Chesson/issues/80).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-17 | Settings… and Import games… with their keys, the five tabs in View, the keyboard shortcuts in Help | `menu-bar.test.ts`; on a Mac, `tools/installers/src/menu-bar.ts` in the job `Bundle (macos-latest)` |
| FR-APP-17 | Every action of the command palette, with the same name and shortcut | `menu-bar.test.ts` |
| FR-APP-17 | What can't be used now is greyed out | `action-center.stories.svelte`, "Menu bar" |
| FR-APP-17 | A shortcut runs its action once | See "Shortcuts"; by hand on the [beta test list](../beta-test.md) |

## Flow, screens and states

| Menu | What is in it |
| --- | --- |
| Chesson | About, Settings…, the sections of Settings, and what every Mac app has there |
| File | Import games…, accounts, Save the analysis, Close Window |
| Edit | The standard items, for text |
| View | The five tabs, the background jobs, the command palette, Enter Full Screen |
| Moves, Board and analysis, Puzzles | The actions of these groups |
| Window | The standard items. macOS adds the windows |
| Help | Help for this screen, privacy, Report a problem, the keyboard shortcuts. macOS adds the search |

- The page sends the menus to Rust, because it has the actions, their names in the player's language and the shortcuts that
  the player chose. Rust makes the menus of macOS from them, and tells the page what was chosen.
- When only what can be used changes, the items are greyed out in place, so that an open menu stays open.
- While a window lies on top of the screen, such as the import, none of the actions can be used, as with the shortcuts.

**Shortcuts.** The web view gives a key press to the page first. macOS looks for it in the menu bar only if the page made no
use of it. So a shortcut never runs twice. The menu bar listens only for keys that work everywhere, such as Cmd+O. Single
keys and those that text fields need, such as F or Cmd+Z on the board, stand in the name of the item, "Flip the board (F)".
As real keys of the menu, they would take the letter F away from every text field.

## Out of scope

- Windows and Linux: the app has no menu bar there. The command palette has the same actions.

## Plan

- `apps/ui/src/lib/actions/menu-bar.ts` says what is where, `MenuBar.svelte` keeps it up to date.
- `apps/desktop/src/menu_bar.rs`: `show_menu_bar` and `watch_menu_bar`.
