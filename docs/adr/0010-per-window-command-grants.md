# ADR 0010: App commands are declared to Tauri and granted per window

Date: 2026-12-20. Status: accepted.

## Context

NFR-SEC-01 asks that Tauri capabilities grant each window only the commands it uses. Tauri checks core and
plugin commands against the capabilities. It checks an app's own commands only when the app declares them in an
app manifest. Chesson declared none, so any local window could call `legal_moves`, `play_move`, `preview_pgn` and
`app_info`. The main window's capability granted no core permissions, which made the gap easy to miss.

## Decision

- **Declare every app command.** `apps/desktop/src/command_names.rs` holds the list. `build.rs` includes it and
  passes it to `tauri_build::AppManifest::commands`, which generates an `allow-` and a `deny-` permission per
  command.
- **Grant per window, by use.** Each window's capability lists the `allow-` permissions of the commands that
  window's pages call, and no others. Today `capabilities/default.json` grants the main window `legal_moves`
  and `play_move`. `app_info` and `preview_pgn` stay declared but ungranted until a screen calls them.
- **Keep the generated permission files out of git.** They follow from the list on every build. The list is what
  reviewers read.
- **Test the grants on the mock runtime.** Tests in `src/command_grants.rs` build the app from the real
  configuration and call each command as a page would. They also check the list against the registered
  commands, and the main window's grants against the `commands.<name>` calls in `apps/ui/src`.
  `specta_builder()` is generic over the runtime for this.

## Consequences

- Adding a command takes two more edits: the list, and the capability once the UI calls it. The
  `add-ipc-command` skill and `CLAUDE.md` say so. Forgetting either fails closed, and a test names the gap.
- A new window gets no app command until a capability grants it one.
- `tauri` is a dev dependency with its `test` feature, which adds the mock runtime and no new crates.
  `serde_json` and `tempfile` are dev dependencies too; both were already in the lockfile.
- The grant test reads the UI's calls from its source text. It sees `commands.<name>`, so the UI calls commands
  through that object and does not alias it. Once a second window exists, the test must learn which pages run
  in which window.
- The tests read the command names from a fresh export of the TypeScript bindings, because tauri-specta has no
  public accessor for them. A change to the bindings format fails the test rather than passing it.
