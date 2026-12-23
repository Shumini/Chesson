# Task runner: `just <task>`. See https://just.systems

default:
    @just --list

# Install JS dependencies
setup:
    pnpm install

# Run the desktop app with hot reload
dev:
    pnpm dev

# Run the app with the dev-only inspection bridge for the Tauri MCP server (127.0.0.1 only)
dev-inspect:
    pnpm dev:inspect

# Everything CI checks, in the same order
check:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p chesson-desktop --features devtools --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
    cargo test --workspace
    pnpm format:check
    pnpm check
    pnpm lint
    pnpm test
    pnpm --filter @chesson/ui test:storybook
    pnpm req:check
    pnpm crates:check
    pnpm audit
    pnpm deps:age --base origin/main
    pnpm licences:check

# At least 90% of the lines of chess-core, of analysis and of training are tested (needs cargo-llvm-cov)
coverage:
    cargo llvm-cov -p chesson-core --locked --summary-only --fail-under-lines 90
    cargo llvm-cov -p chesson-analysis --locked --summary-only --fail-under-lines 90
    cargo llvm-cov -p chesson-training --locked --summary-only --fail-under-lines 90

# Mutation tests of what this branch changes in chess-core, analysis and training (needs cargo-mutants)
mutants base="origin/main":
    git diff --merge-base {{base}} -- crates/chess-core/src crates/analysis/src crates/training/src > mutants.diff
    cargo mutants --in-diff mutants.diff -- --locked

# Build the desktop app and play in it through WebDriver (Linux, needs tauri-driver and WebKitWebDriver)
e2e:
    pnpm e2e

# Traceability report: which tests verify each requirement, and the Must requirements up to a phase without one
req-report phase="1":
    pnpm req:report --phase {{phase}}

# Browse the UI components and design tokens at http://localhost:6006
storybook:
    pnpm --filter @chesson/ui storybook

# Format Rust and UI code
fmt:
    cargo fmt --all
    pnpm format

# Regenerate the TypeScript bindings from the Rust commands
bindings:
    cargo test -p chesson-desktop export_typescript_bindings

# Build installers for this OS
bundle:
    pnpm build
