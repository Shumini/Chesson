# ADR 0017: Notifications from Rust, without the Tauri plugin

Date: 2026-12-22. Status: accepted.

## Context

When a job of more than 30 seconds ends while the window is not in front, the system shows one notification, unless the
player turned them off (FR-APP-08). Tauri has an official plugin for that, which uses the `notify-rust` crate on
computers. The plugin also adds an API to the page: it replaces the page's `Notification` object and calls one of its
own commands each time the page loads. No page needs that API, and a page may call only what it uses (NFR-SEC-01).
Without a grant, each start of the app would end in a refused call.

## Decision

- `crates/jobs` decides which job deserves a notice and what it says.
- The shell shows it with **`notify-rust`** directly, from a thread of its own (`apps/desktop/src/notices.rs`). The page
  gets no new permission.
- Phones are left out. They need a permission from the player and native code, which come with Phase 4.

## Alternatives

- The plugin with a grant for its first call: more for the page to call, for no use.
- The web's own `Notification`: not there in WebKit's views on macOS and Linux.

## Consequences

- Each system has its rules, which the plugin would have followed for us. On Windows and macOS the system knows the app
  by its identifier only once it is installed, so a development build shows none on Windows, and one from Terminal on
  macOS. On Linux the connection that sent a message stays open, because GNOME takes the message away with it.
- On Linux the text may be read as markup, so signs such as `<` are written out.
- A click on a notification does nothing beyond what the system does by itself.
