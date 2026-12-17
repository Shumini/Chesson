//! Dev-only inspection bridge for the Tauri MCP server registered in `.mcp.json`.
//!
//! This module is compiled only with the opt-in `devtools` cargo feature in debug
//! builds, so a release build never starts the bridge. The bridge's WebSocket is
//! unauthenticated, so it listens on loopback only, not the plugin's `0.0.0.0`.

use tauri::{App, Manager, Runtime, ipc::CapabilityBuilder, plugin::TauriPlugin};

/// Loopback only: other machines on the network must not reach the bridge.
const BIND_ADDRESS: &str = "127.0.0.1";

/// Label of the window created from `tauri.conf.json` (Tauri's default label).
const MAIN_WINDOW: &str = "main";

/// The bridge plugin, bound to [`BIND_ADDRESS`].
pub(crate) fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_mcp_bridge::Builder::new()
        .bind_address(BIND_ADDRESS)
        .build()
}

/// Grants the bridge's commands to the main window.
///
/// The grant is added at runtime rather than in `capabilities/`, because those
/// files are always loaded and would fail to resolve `mcp-bridge:*` permissions
/// in builds without the `devtools` feature.
///
/// The main window's own capability grants no core permissions, but the bridge's
/// injected script reports picked elements with `plugin:event|emit`, so this
/// dev-only capability adds `core:event:allow-emit` and nothing else from core.
pub(crate) fn grant_permissions<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    app.add_capability(
        CapabilityBuilder::new("devtools-mcp-bridge")
            .window(MAIN_WINDOW)
            .permission("mcp-bridge:default")
            .permission("core:event:allow-emit"),
    )
}
