# ADR 0034: What the player's data looks like outside of Chesson

Date: 2026-12-26. Status: accepted.

## Context

The player can export games as PGN, statistics as CSV and all data as JSON. The JSON must validate against a published schema,
and the PGN must be imported again without a loss (FR-DAT-05). A library with many thousands of games and their reviews doesn't
fit into memory at once.

## Decision

- **PGN is the text that came in**, not one that is written anew. Chesson keeps it anyway, and each program writes comments
  and spaces its own way.
- **A saved analysis carries its key in a tag**, `ChessonAnalysis`. It has the same players, day and moves as its game, so an
  import would leave one of the two out. PGN lets programs add tags of their own.
- **The columns of the CSV files are in English in every language**, like the names in the JSON file. A formula or script that
  a player writes for one of them goes on working. The files begin with a byte order mark, without which Excel takes UTF-8
  for something else.
- **SQLite writes the JSON**, row by row, as the library is at one moment. Nothing has to be kept in memory, and there are no
  types in Rust that only repeat the tables.
- **The schema is written by hand**, in `docs/spec/export-1.schema.json`, and says what each value means. It refuses what it
  doesn't know. A test validates an export of a library that has something everywhere, and another one fails for each column
  that is in no export.
- **The number in its name goes up when a program that reads the old format would break.** A new value alone doesn't do that.
  Until the launch it stays 1.
- **`boon` validates in the tests.** It knows JSON Schema 2020-12, passes the official test suite, and never goes on the
  network. It is no part of the app.

## Alternatives

- **Writing every game anew from its moves:** one style, but odd files would lose what our reader doesn't keep.
- **A schema made from Rust types** (`schemars`): it would need the types, and say nothing about what the values mean.
- **The `jsonschema` crate:** as good, with more dependencies, among them an HTTP client.
- **A CSV with translated columns and commas:** nicer to look at in one country, and different in each.

## Consequences

- Whoever adds a column to the library decides whether it is exported.
- A change of a label or a tactic changes the values in the files. `docs/spec/scoring.md` and `docs/spec/tactics.md` say what
  they mean, and the JSON names the version of the scoring.
