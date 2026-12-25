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

## Addition of 25 December 2026: until the launch

Development versions don't have to keep their data (project owner's rule). Until Chesson launches:

- **There is one step, and it is changed in place.** `FIRST_VERSION` in `migrate.rs`, the number of its schema, goes up by
  one with each change.
- **A library with a lower number starts again**, in the same transaction and after the same backup. So the app never
  shows a library that it can't read, and no code for older schemas is kept.

At the launch the first rule turns around: a step that is on `main` never changes, every change of the schema is a new step, and a
test compares the files with their checksums ([#149](https://github.com/Shumini/Chesson/issues/149)).
