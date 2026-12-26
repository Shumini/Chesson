---
requirements: [FR-APP-15, NFR-LEG-05, NFR-SEC-02]
---

# The name of the app, in one place

"Chesson" is a working name ([#28](https://github.com/Shumini/Chesson/issues/28), Q-16). The project owner chooses the
final one before the first public build, because the systems know an installed app by its identifier: its folders, its
entries in the keychain and its updates belong to that. Until then the name is written in one place, so that choosing it
is one small change.

## Where it is set

| What | Where | Used for |
| --- | --- | --- |
| Name | `productName` in `apps/desktop/tauri.conf.json`, and the title of the window beside it | Installers, screens, errors, notifications, the keychain, the User-Agent, the list of licences, the title of a release |
| Identifier | `identifier` in the same file | The app's folders, notifications, the installers |
| Address of the project | `repository` in `Cargo.toml` | User-Agent, source code, downloads, the format of exports |

- **Rust** has them as `NAME`, `IDENTIFIER` and `REPOSITORY` in `crates/identity`, whose build script reads the
  configuration.
- **The page** has `APP_NAME` in `apps/ui/src/lib/app-name.ts`. Messages have the placeholder `{app}`.
- **Tools and workflows** read the configuration themselves.

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| FR-APP-15 | The About screen names the app, its version and its source code | `about.rs`, `about.stories.svelte` |
| NFR-LEG-05, NFR-SEC-02 | The User-Agent still says which app asks, and downloads still come from this project only | `crates/net/src/tests.rs` |

Two tests keep it that way: `crates/identity/tests/one_place.rs` finds the name, the identifier or the address in the
text of the Rust code, and `messages.test.ts` finds the name in a message.

## Choosing the name

1. Change `productName`, the title of the window and `identifier` in `apps/desktop/tauri.conf.json`. If the repository
   gets a new name too, change `repository` in `Cargo.toml`. Do both before
   the first public build: an installed app asks the address that it was built with.
2. Run `just check`. The stories show the new name; the pictures in `docs/screenshots` have the old one.
3. Change README.md, SECURITY.md, CONTRIBUTING.md and the requirements, which speak of the project, and close #28.

## What keeps the old name

Nobody who plays sees these, and changing them later costs nothing or breaks something:

- The names of the crates and packages (`chesson-core`), of the variables of the tests, and of the engine's file.
- "Chesson Regular", which is the name of the set of pieces.
- `ChessonAnalysis`, the mark of an analysis in an exported PGN file, and the text that is signed with the list of puzzle
  packs. Both are parts of a file format.

## Out of scope

- The link scheme `chesson://` (FR-APP-12, Phase 2) and the identifiers of the phone apps (Phase 4).
- The search for trademarks and names in the stores, which comes with the choice.
