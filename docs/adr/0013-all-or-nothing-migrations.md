# ADR 0013: Run all missing migrations in one transaction

Date: 2026-12-22. Status: accepted.

## Context

A failed migration has to leave the database untouched, and the app makes a backup before it starts (FR-DAT-07).
`rusqlite_migration`, which Phase 0 used, commits after each migration. If the third of three fails, the file stays
at the second, a schema that no version of the app was released with. Putting the backup back instead means
replacing the file and its write-ahead log, which a power cut can interrupt halfway.

## Decision

`chesson-store` applies the missing steps itself (`migrate.rs`), all in one transaction that also checks the foreign
keys and sets SQLite's `user_version`. While it holds the write lock, and before the first step, it copies a database
that holds data to `backups/` beside it with `VACUUM INTO`. If the copy fails, nothing is migrated. `rusqlite_migration` is removed.

## Consequences

- SQLite itself undoes a failed or interrupted upgrade. The backup is a second safety net, not part of the undo.
- A step can't use statements that don't work inside a transaction, such as `VACUUM`.
- Migration 1 sets SQLite's `application_id`. A library from a newer version, or a database of another program, is refused before anything in it changes.
- An upgrade needs free disk space for one copy of the library. One backup is kept per schema version.

## Addition of 25 December 2026

Migration 1 was changed in place after builds of `main` were in use, so libraries with different schemas carried the
same number ([#135](https://github.com/Shumini/Chesson/issues/135)). Two rules follow:

- **A step that is on `main` never changes.** Every change of the schema is a new step. A test compares the files in
  `crates/store/migrations` with their checksums.
- **A step is SQL, or a Rust function** for what SQL can't do, such as adding a column only if it is missing. It runs in
  the same transaction. Step 2 is the first: it completes libraries of version 1
  ([game-library.md](../specs/game-library.md), "Libraries from older versions").

A step that makes a table again needs room for that table on top of the copy.
