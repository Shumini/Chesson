# ADR 0024: Open the data folder with the `open` crate, from Rust only

Date: 2026-12-23. Status: accepted.

## Context

Settings has a button that opens the folder with the player's data (FR-DAT-09). Each system has its own way to open a
folder in its file manager. The page may do as little as possible (NFR-SEC-01).

## Decision

- `apps/desktop` opens the folder with **`open`** (MIT), which calls the file manager of Windows, macOS or Linux.
- The command `open_data_folder` takes no path. It opens the library's folder and nothing else, so a page that was
  tampered with can't open or start anything.

## Alternatives

- `tauri-plugin-opener`: uses the same crate, and adds commands that open any path or address. We would have to keep each
  of them from the page.
- Calling `explorer`, `open` and `xdg-open` ourselves: the crate already knows their quirks, such as Linux desktops
  without `xdg-open` and Linux inside Windows.

## Consequences

- Three small crates more: `open`, `is-wsl` and `is-docker`. Phones don't get them, because no app can show its folder there.
- The file manager opens the folder and doesn't point at the file. Pointing at it needs another call on each system, and on
  Linux a D-Bus service that not every desktop has.
