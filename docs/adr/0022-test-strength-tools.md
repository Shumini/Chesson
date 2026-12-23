# ADR 0022: Tools for coverage, mutation and end-to-end tests

Date: 2026-12-22. Status: accepted.

## Context

NFR-MNT-02 asks for 90% line coverage and no surviving mutants in changed code. No test used the whole desktop app: the
component tests replace the commands, and the Rust tests have no page.

## Decision

- **`cargo-llvm-cov`** measures coverage, with the compiler's own instrumentation.
- **`cargo-mutants`** runs the mutation tests, on pull requests and only for the lines they change (`--in-diff`).
- **`tauri-driver`**, Tauri's own WebDriver server, drives the desktop app on Linux through WebKit's driver.
- `tools/e2e` has its own small WebDriver client, on `fetch` and Node's test runner.
- CI installs the three programs at a fixed version with `cargo install --locked`. None of them ships.

## Alternatives

- WebdriverIO, which Tauri's guide uses, or Selenium: many packages to keep up to date, for the dozen commands that these
  tests need.
- Playwright: it cannot connect to WebKitGTK inside an app. Against the UI in a browser it would not reach Rust.
- The inspection bridge of ADR 0006: it adds code to the app that no release has.
- `cargo-tarpaulin`: it does the same job. `cargo-llvm-cov` uses what the Rust compiler already offers, on every system.
- Mutation tests of all the code each night: they would report old survivors that nobody is working on.

## Consequences

- Nobody else maintains the WebDriver client. It follows the W3C standard, which changes little.
- The versions in `ci.yml` are bumped by hand, like the one of `cargo-cyclonedx`: Dependabot does not see them.
- Only Linux has end-to-end tests.
