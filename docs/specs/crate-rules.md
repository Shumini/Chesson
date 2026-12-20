---
requirements: [NFR-MNT-01]
---

# Crate dependency rules in CI

The layering in ADR 0001 held by convention only. This slice writes the rules down once, in the root
`Cargo.toml`, and fails CI when a crate breaks them. It closes [#19](https://github.com/Shumini/Chesson/issues/19).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-MNT-01 | Crate dependency rules are enforced in CI | `tools/crate-rules/test/rules.test.ts`; the `Crate dependency rules` step of the Rust CI job |

The other half of NFR-MNT-01, "Tauri commands and UI hold no business logic", stays a review checklist item
(verification by inspection).

## Rules

| Crate | May use | Pure (no I/O) |
| --- | --- | --- |
| `chesson-core` | no Chesson crate | Yes |
| `chesson-analysis` | `chesson-core` | Yes |
| `chesson-engine` | `chesson-core` | No |
| `chesson-store` | `chesson-core`, `chesson-analysis` | No |
| `chesson-desktop` (the shell) | all of the above | No |

- **May use** covers normal, build and dev dependencies.
- **Shell only.** No other crate may compile Tauri, wry, tao or specta: not as a normal, build or dev
  dependency, and not through another crate's normal or build dependencies.
- **Pure.** A pure crate has no I/O crate (tokio, rusqlite, an HTTP client and the like) anywhere in its normal
  dependency tree, and no `std::fs`, `net`, `process`, `thread` or `env` in its `src/`, whether written out or in a
  `use std::{...}` group. Comments and string literals do not count. Tests that need files go in the crate's
  `tests/` folder.
- **Complete.** Every workspace crate needs an entry, so a new crate cannot skip the rules.
- **UI.** The UI calls Rust only through the generated `bindings.ts`. ESLint rejects an `invoke` import anywhere else.

## How it works

`pnpm crates:check` (`tools/crate-rules`) runs `cargo metadata --all-features`. That output holds both the
resolved dependency graph and the `[workspace.metadata.crate-rules]` table. The check names the full path to each
banned crate, for example `chesson-analysis -> chesson-engine -> tokio`.

## Out of scope

- Business logic in Tauri commands and Svelte components: review checklist, as NFR-MNT-01 says.
