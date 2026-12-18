# ADR 0006: Opt-in, loopback-only inspection bridge for the Tauri MCP server

Date: 2026-12-17. Status: accepted.

## Context

`.mcp.json` registers `@hypothesi/tauri-mcp-server` 0.13.3. It takes screenshots, reads the DOM and calls IPC in the
running app through the Rust crate `tauri-plugin-mcp-bridge` 0.13.3 (MIT). The crate serves an unauthenticated
WebSocket that can run JavaScript and any command in the app. By default it listens on `0.0.0.0`.

## Decision

- **Optional dependency.** `tauri-plugin-mcp-bridge` is pinned to `=0.13.3` behind the non-default cargo feature
  `devtools` of `chesson-desktop`.
- **Debug builds only.** The plugin is registered under `#[cfg(all(feature = "devtools", debug_assertions))]`, so a
  release build never starts it, even with the feature on.
- **Loopback only.** `apps/desktop/src/devtools.rs` binds the bridge to `127.0.0.1`.
- **Runtime grant.** Files in `apps/desktop/capabilities/` are always loaded and would fail to resolve `mcp-bridge:*`
  without the feature. The plugin's `mcp-bridge:default` permission is therefore added in `setup` with
  `Manager::add_capability`, for the `main` window only.
- **One entry point.** `just dev-inspect` and `pnpm dev:inspect` run `tauri dev --features devtools`.
- **Checked in CI.** The Linux `rust` job runs Clippy with `--features devtools`. `deny.toml` checks all features, so
  the crate's licences and advisories are covered.

## Consequences

- `pnpm dev` and every installer stay free of the bridge.
- While `just dev-inspect` runs, any local process can drive the app through the bridge. Use it only on a trusted
  machine.
- Web pages cannot reach it. The plugin refuses any WebSocket handshake that carries an `Origin` (or the legacy
  `Sec-WebSocket-Origin`) header (`validate_origin` in its `websocket.rs`, with tests), and browsers always send
  one. Only non-browser clients on the same machine, such as the MCP server, can connect. Re-check this when the
  plugin is upgraded.
- The runtime grant also includes `core:event:allow-emit`, because the bridge's injected script reports picked
  elements through `plugin:event|emit` and the main window's own capability grants no core permissions.
- `.mcp.json` and `apps/desktop/Cargo.toml` pin the same version, 0.13.3, and are upgraded together.
