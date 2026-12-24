# ADR 0027: Copy text with Tauri's clipboard plugin, from Rust only

Date: 2026-12-24. Status: accepted.

## Context

The page copied with `navigator.clipboard.writeText`. The web view allows that only shortly after a key or mouse button
went down. On Linux, every message that Rust sends to the page takes this right away again: Tauri sends messages as
scripts, and WebKitGTK treats each one as an action of the user that is used up when the script ends. Stockfish sends up
to ten messages a second. When one came between pressing and letting go of the button, copying was refused
([#133](https://github.com/Shumini/Chesson/issues/133)). With the button held for 0.4 seconds, it was refused every time.

The page may do as little as possible (NFR-SEC-01).

## Decision

- **`tauri-plugin-clipboard-manager`** (MIT or Apache-2.0) puts the text on the clipboard. It is Tauri's own plugin and
  works on all five systems.
- Only Rust uses it. The page calls our command `copy_text`, and no page is granted a command of the plugin, so none can
  read the clipboard.

## Alternatives

- **Letting the page use the clipboard at any time**, a setting of Tauri's windows for Linux and Windows: the page could
  then read the clipboard too.
- **GTK's own clipboard on Linux**, and the page everywhere else: no new crate, but two ways to copy, of which the tests
  on Linux see only one.
- **`arboard` without its support for pictures:** the plugin uses the same crate on computers. We would save the crates
  for pictures, and need another way for phones.
- `document.execCommand('copy')`: deprecated, and it can't wait for a PGN that Rust writes.

## Consequences

- A page that was tampered with can put text on the clipboard without a click. It still can't read what is there.
- 29 more crates in the lockfile. Most are for Linux with Wayland or for pictures, which the plugin can copy too.
- On Linux with X11, what was copied is gone when the app closes, unless the desktop keeps it.
