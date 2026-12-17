# Task runner: `just <task>`. See https://just.systems

default:
    @just --list

# Install JS dependencies
setup:
    pnpm install

# Run the desktop app with hot reload
dev:
    pnpm dev

# Everything CI checks, in the same order
check:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    pnpm format:check
    pnpm check
    pnpm lint
    pnpm test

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
