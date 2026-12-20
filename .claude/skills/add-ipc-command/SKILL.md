---
name: add-ipc-command
description: Add or change a Tauri command that the UI calls. Use whenever the UI needs new data or an action from Rust.
---
# Add an IPC command

1. Put the logic in the right crate under `crates/` with unit tests. The command must not contain chess or business logic.
   Tag each test that checks an acceptance criterion with `// Verifies: <ID>` (see the `implement-requirement` skill).
2. In `apps/desktop/src/commands.rs`, add a `#[tauri::command]` + `#[specta::specta]` function that validates input,
   calls the crate, and maps the result into a `pub(crate)` DTO deriving `serde::Serialize` and `specta::Type`.
   Errors map to `AppError`; never return a raw string error.
3. Register it in `specta_builder()` in `apps/desktop/src/lib.rs`.
4. Declare it (NFR-SEC-01, ADR 0010): add its IPC name to `COMMAND_NAMES` in `apps/desktop/src/command_names.rs`.
   `build.rs` then generates `allow-<name>`, with underscores as hyphens.
5. Run `just bindings` and commit the regenerated `apps/ui/src/lib/bindings.ts`.
6. If the command touches files, network or processes, add the narrowest scope or core permission it needs to the
   same capability, nothing broader.
7. Call it from the UI through `commands.<name>` from `#lib/bindings.ts` (never an alias of `commands`), handling the
   thrown error with a user-facing message. In the same change, grant `allow-<name>` in the capability of each window
   whose pages call it, and in no other: `capabilities/default.json` for the main window. Tauri refuses an ungranted
   command, and the tests in `apps/desktop/src/command_grants.rs` fail on a missing or an unused grant.
8. `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p chesson-desktop`, `pnpm check`, `pnpm req:check`.
