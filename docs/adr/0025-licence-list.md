# ADR 0025: Our own tool writes the list of licences in the app

Date: 2026-12-23. Status: accepted.

## Context

The app has to show the licences of everything in it, with their full texts (FR-APP-15). Most licences ask for their text
and copyright line to go with every copy. There are about 360 Rust crates, 23 npm packages, and what no package manager
knows: pieces, sounds, Stockfish and the Rust standard library.

FR-APP-15 used to name cargo-about and pnpm's licence report for this, before the licence check
([licences.md](../specs/licences.md)) existed. That check already knows every crate and npm package that ships, and it
reads `THIRD_PARTY.md`.

## Decision

- `pnpm notices`, in `tools/supply-chain`, writes `apps/desktop/licences/third-party.json` from the same lists as the
  licence check. It takes the licence files out of each package's folder, also those of code that the package holds in
  folders below, and keeps each text once.
- Every row of `THIRD_PARTY.md` is in the list, as the package that it names or as an entry of its own.
- A package without a licence file gets the standard text of its licence with its authors' names. About 30 crates need
  that. The texts are in `tools/supply-chain/licence-texts`, from the npm package `spdx-license-list`.
- The build stops when a package has no licence, or neither a file nor a standard text.
- `pnpm build` makes the list for the system it builds for and puts it into the installers. It isn't committed.

## Alternatives

- **cargo-about** covers only the crates. We would still need our own code for the npm packages, for `THIRD_PARTY.md` and
  for joining the lists, and every build would install one more program. It recognises licences from their texts, which
  we don't need, because cargo-deny checks the licence that each crate declares.
- **`pnpm licenses list`** names the licences but doesn't give their texts.
- **A web page** with the licences: the app works offline, and a copy of the app has to have them with it.

## Consequences

- One list of what ships serves the check and the app, so they can't disagree.
- The installers grow by about 0.8 MB before compression.
- We keep about 250 lines of TypeScript with tests.
- A licence file with an unusual name isn't found. The standard text then takes its place.
