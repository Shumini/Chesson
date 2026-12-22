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
