//! What the app is called and where its project is. Nothing else in the code may say so (docs/specs/app-name.md), because
//! the name is not final yet: <https://github.com/Shumini/Chesson/issues/28>.

/// The name that players see: `productName` in `apps/desktop/tauri.conf.json`.
pub const NAME: &str = env!("APP_NAME");

/// What the systems know the app by, as in `org.example.app`: `identifier` in `apps/desktop/tauri.conf.json`. The app's
/// folders are named after it.
pub const IDENTIFIER: &str = env!("APP_IDENTIFIER");

/// The address of the project on GitHub: `repository` in the workspace's `Cargo.toml`.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
