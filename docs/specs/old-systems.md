---
requirements: [NFR-FLEX-04, NFR-FLEX-01]
---

# Systems that are too old

On a system that can't show the app as it should look, the player reads what is missing and how to get it, instead of a
broken window.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-FLEX-04 | The oldest version that works and how to update, instead of a broken layout | `old_system.rs`; for macOS `lib.rs`, "mac_app_asks_for_the_oldest_supported_macos" |

## Flow, screens and states

| System | Needs | Who says so |
| --- | --- | --- |
| Windows | Windows 10 22H2 (build 19045) | Chesson, before it opens its window |
| Windows | WebView2 111 | Chesson, also if there is none |
| Linux | WebKitGTK 2.40. The AppImage brings its own | Chesson |
| macOS | 13.3, which has the web view that the app needs | macOS, which doesn't open the app |

The message is a window of the system, because the web view is what may not work. After OK the app ends. Nothing else has
happened by then: the library isn't open yet.

A version that can't be read doesn't stop the app.

## Out of scope

- Phones: the stores only offer the app to systems that can run it.

## Plan

- `apps/desktop/src/old_system.rs`, with `rfd` for the window. The dialog plugin already brings `rfd` for the system's file
  windows, so it is no new code in the app.
