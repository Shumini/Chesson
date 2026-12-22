# ADR 0020: Secrets in the system's keychain, with `keyring-core`

Date: 2026-12-22. Status: accepted.

## Context

A player can add a personal token for Lichess (FR-IMP-03). Later there will be keys for language models (FR-COA-02) and
for sync. They may only be in the system's keychain (NFR-SEC-03, D-12).

## Decision

- `crates/secrets` (`chesson-secrets`) is the only way to a secret that is kept. It uses **`keyring-core`** and
  its stores for the login keychain on macOS, the Credential Manager on Windows and the Secret Service on Linux.
- Without a keychain, nothing is kept and the player reads why. There is no fallback to a file.
- The library notes only that a token exists. The keychain is opened only then, because the system may ask the player to
  unlock it.
- A token has its own type in `crates/net`, which prints nothing of it, goes to one site and is read by no page.

## Alternatives

- `tauri-plugin-stronghold`: an encrypted file with a password of its own, so one more password for the player.
- An encrypted column in the library: its key would have to be kept somewhere, which is the same question again.
- Calling each system's API ourselves: unsafe code, which the workspace forbids, for what these crates do already.
- The `keyring` crate, which chooses the store by itself: it connects once, and if that fails, no secret can be read
  until the app is started again. That happens when the app starts before the desktop's keychain does.

## Consequences

- The store for Linux brings a second version of `zbus`, because it uses version 5 and `notify-rust` version 6.
  That costs build time and some size, until the store moves to version 6 as well.
- The test with the real keychain runs on Windows and macOS in CI. CI's Linux has no desktop, so there it is run by
  hand: `cargo test -p chesson-secrets -- --ignored`.
- macOS ties an entry to the app's signature. An unsigned build may be asked for permission again after each update.
- Phones need other stores: [#90](https://github.com/Shumini/Chesson/issues/90).
