# ADR 0039: Fuzzing with cargo-fuzz

Date: 2026-12-26. Status: accepted.

## Context

NFR-REL-07 asks that the parsers of PGN, FEN and UCI survive 24 CPU-hours of fuzzing for each release. The property
tests make up input too, but they don't look at which code it reaches, so they rarely get deep into a parser.

## Decision

- **`cargo-fuzz`** with libFuzzer, in the crate `fuzz` of the workspace. CI installs it at a fixed version, and it
  never ships.
- It runs without a sanitizer, so the stable compiler of the project is enough. Sanitizers find mistakes in unsafe code,
  which our crates forbid. Checks for overflow stay on.
- libFuzzer is C++. Only `cargo fuzz` builds it: the crate depends on `libfuzzer-sys` under `cfg(fuzzing)`. Any other
  build of the workspace, on any system, has the plain functions and tests them on the seeds.
- The 24 hours run for a release tag, next to CI. A pull request that changes a parser gets a minute for each.

## Alternatives

- AFL++: as good at finding, but it needs a compiler plugin that follows nightly.
- A crate outside the workspace, as `cargo fuzz init` makes: its own lockfile would escape the age, licence and advisory
  checks.
- Running each night: it would find the same things earlier, but these parsers change little.

## Consequences

- A release takes at least two hours.
- libFuzzer gets no new features from its authors, only fixes. The functions don't depend on it, so another fuzzer can
  take them over.
