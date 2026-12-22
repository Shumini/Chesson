---
requirements: [NFR-MNT-04]
---

# Documented public Rust API

The crates documented most public items, but nothing stopped a new one from landing without docs. This slice turns
on the `missing_docs` lint for the whole workspace, documents every public item that lacked a comment, and builds
the API docs in CI with warnings as errors. It closes [#20](https://github.com/Shumini/Chesson/issues/20).

## Requirements covered

| ID | Acceptance criteria this slice meets | Test that proves it |
| --- | --- | --- |
| NFR-MNT-04 | Public Rust APIs documented (missing_docs denied) | The clippy steps of the Rust CI job on all three systems; the `Public API documented` step |

The other two parts of NFR-MNT-04 stay review checklist items (verification by inspection): one ADR per
cross-cutting decision, and one spec per slice. `pnpm req:check` already fails on a spec without requirement IDs.

## Rules

- **Lint.** `missing_docs = "warn"` sits in `[workspace.lints.rust]`, and every crate inherits it. CI sets
  `RUSTFLAGS=-D warnings`, so an undocumented public item fails the build on Windows, macOS and Linux. Locally,
  `just check` passes `-D warnings` to clippy.
- **Scope.** The lint covers each crate root, every public item, and every field and variant of a public type. It
  skips `pub(crate)` items and test targets.
- **Rustdoc.** `cargo doc --workspace --no-deps --all-features` runs with `RUSTDOCFLAGS=-D warnings` on Linux. A
  broken intra-doc link or a bad code block fails CI.
- **Content.** A doc comment states what the item is or does and anything a caller must know: units, ranges,
  where a value comes from, and when an `Option` is `None`.

## Out of scope

- Doc tests as examples for each public function. The crates' unit tests cover behaviour.
- Published API docs. The crates are not published to crates.io.
