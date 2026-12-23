---
requirements: [NFR-LEG-02]
---

# Licence check for everything that ships

`THIRD_PARTY.md` was kept by hand, so nothing caught a new package, font or piece file that it missed, and it
already missed Svelte, SvelteKit and Tauri. This slice checks in CI that every crate, npm package and static file
that ships has an allowed licence and is listed. It closes [#22](https://github.com/Shumini/Chesson/issues/22).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-LEG-02 | Every font, piece set, sound and data file has an allowed licence and is listed; NonCommercial is banned; CI checks the list | `tools/supply-chain/test/licences.test.ts`; the `Licences of shipped code and assets` CI job |

## What ships

- **Rust.** The crates `chesson-desktop` reaches through normal dependencies, with default features, on each
  target Chesson builds for: Linux, Windows and macOS desktop, Android and iOS. `cargo metadata --filter-platform`
  gives the graph and each crate's licence. Build and dev dependencies do not ship.
- **npm.** The production dependencies of `apps/ui`, from `pnpm licenses list --prod`.
- **The UI bundle.** The check builds the UI with source maps and reads which packages its code comes from. Each one
  must be a production dependency, so the two lists above and the SBOM cannot miss bundled code.
- **Imports.** Every package that shipping UI source imports by name, in JavaScript, TypeScript, Svelte or CSS
  (`@import`), must be a production dependency too. This catches stylesheets and fonts, which the source maps do
  not show. Tests and Storybook stories do not ship.
- **Static files.** Every file under `apps/ui/static`.

## Rules

- **Allowed licences.** A crate's licence must be met by the allow list in `deny.toml`, the one source for code
  licences. An npm package or a `THIRD_PARTY.md` row may also use the asset licences that NFR-LEG-02 names:
  CC0-1.0, CC-BY-4.0, CC-BY-SA-4.0, OFL-1.1 and GPL-2.0-or-later. An SPDX `OR` needs one allowed side, an `AND`
  every side.
- **Banned licences.** Anything NonCommercial or NoDerivatives fails, wherever it appears, because the app is sold
  and users may modify it.
- **Listed.** A package that declares no licence needs a `THIRD_PARTY.md` row that names it in backticks. A static
  file needs a row that names its path or a folder above it in backticks. Every other shipped package is in the
  generated list.
- **The generated list.** `pnpm licences:check --out <file>` writes every shipped crate and npm package with its
  version, licence and targets. CI keeps it as the `licences` artifact.
- **Rows.** Each `THIRD_PARTY.md` row's licence cell starts with an SPDX expression; a comment may follow after a
  comma. Rows are checked like packages. Tables under a heading that ends in "(not shipped)", such as test data,
  are not read: nothing in them ships.

`apps/ui/static/robots.txt`, left over from the SvelteKit template, is removed: the desktop app is never served on
the web. `shadcn-svelte` moves to `dependencies`, because `app.css` imports its stylesheet.

## Out of scope

- Full licence texts and an in-app notices screen: [#27](https://github.com/Shumini/Chesson/issues/27). cargo-about,
  which collects licence texts for Rust crates, fits there. This check needs only each crate's SPDX licence, which
  `cargo metadata` gives, and cargo-deny already enforces the Rust licence policy.
- The licence of Chesson's own art. The project owner decided on CC BY-SA 4.0
  ([#42](https://github.com/Shumini/Chesson/issues/42)), and [`design/LICENSE.md`](../../design/LICENSE.md) sets it.
- Packages that a production dependency pulls in only for its stylesheet, if any, are covered by that dependency's
  production closure, which `pnpm licenses list --prod` already includes.
