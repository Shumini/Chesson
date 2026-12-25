//! Commands the UI calls.
//!
//! Tauri runs a non-async command inline on the main thread, which also
//! drives the window, so only trivial commands (one position at most) stay
//! sync. Anything that scales with input size is an `async fn` that moves its
//! work to the blocking pool with [`run_blocking`].
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use chesson_core::{GameStatus, LegalMove};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_plugin_clipboard_manager::ClipboardExt;

/// Error sent to the UI. Messages are already user-readable.
#[derive(Debug, Serialize, Type)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub(crate) enum AppError {
    InvalidInput(String),
    /// The library could not be read or written.
    Library(String),
    /// A site can't be asked now.
    Online(String),
    /// The system's keychain can't be used.
    Keychain(String),
    /// A bug on our side, such as a panic in a background task.
    Internal(String),
}

impl From<chesson_core::CoreError> for AppError {
    fn from(e: chesson_core::CoreError) -> Self {
        Self::InvalidInput(e.to_string())
    }
}

/// How much bigger than normal the system draws text, or nothing where it doesn't say. From then on the page applies
/// it, not the webview. Sync, because GTK answers on the main thread only.
#[tauri::command]
pub(crate) fn take_over_text_scale<R: tauri::Runtime>(webview: tauri::Webview<R>) -> Option<f64> {
    crate::text_scale::take_over(&webview)
}

/// A colour theme that the player chose instead of the system's.
#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WindowThemeDto {
    Light,
    Dark,
}

/// Gives the frame of the window the colours of the page (FR-UI-09). Without a theme it follows the system again.
#[tauri::command]
pub(crate) fn set_window_theme<R: tauri::Runtime>(
    window: tauri::Window<R>,
    theme: Option<WindowThemeDto>,
) -> Result<(), AppError> {
    let theme = theme.map(|theme| match theme {
        WindowThemeDto::Light => tauri::Theme::Light,
        WindowThemeDto::Dark => tauri::Theme::Dark,
    });
    window
        .set_theme(theme)
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// Puts text on the system's clipboard. The page can't do it itself while an engine runs (ADR 0027).
#[tauri::command]
pub(crate) async fn copy_text<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    text: String,
) -> Result<(), AppError> {
    run_blocking(move || {
        app.clipboard()
            .write_text(text)
            .map_err(|e| AppError::Internal(format!("The text could not be copied: {e}")))
    })
    .await?
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MoveDto {
    pub(crate) uci: String,
    pub(crate) san: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) promotion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StatusDto {
    Ongoing,
    Checkmate,
    Stalemate,
    InsufficientMaterial,
}

impl From<LegalMove> for MoveDto {
    fn from(m: LegalMove) -> Self {
        Self {
            uci: m.uci,
            san: m.san,
            from: m.from,
            to: m.to,
            promotion: m.promotion.map(String::from),
        }
    }
}

impl From<GameStatus> for StatusDto {
    fn from(status: GameStatus) -> Self {
        match status {
            GameStatus::Ongoing => Self::Ongoing,
            GameStatus::Checkmate => Self::Checkmate,
            GameStatus::Stalemate => Self::Stalemate,
            GameStatus::InsufficientMaterial => Self::InsufficientMaterial,
        }
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PgnGameDto {
    pub(crate) white: String,
    pub(crate) black: String,
    pub(crate) result: String,
    pub(crate) plies: u32,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PgnPreviewDto {
    pub(crate) games: Vec<PgnGameDto>,
    pub(crate) errors: Vec<String>,
}

/// Limits untrusted text coming from the UI (pasted PGN can be huge).
const MAX_PGN_BYTES: usize = 20 * 1024 * 1024;

pub(crate) fn check_pgn_size(text: &str) -> Result<(), AppError> {
    if text.len() > MAX_PGN_BYTES {
        return Err(AppError::InvalidInput(
            "PGN is larger than 20 MB; import it as a file instead.".into(),
        ));
    }
    Ok(())
}

/// Run CPU-bound work on the blocking thread pool, so neither the main
/// thread nor the async runtime's workers stall while it runs.
pub(crate) async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(format!("Internal error, please report it: {e}")))
}

/// Opens a folder or an address in the program that the system has for it. Only ever for what the app itself chose, never
/// for what a page sends (ADR 0024).
#[cfg(desktop)]
pub(crate) fn open_outside(what: &std::ffi::OsStr) -> std::io::Result<()> {
    open::that_detached(what)
}

/// Phones have their own ways, which come with Phase 3: <https://github.com/Shumini/Chesson/issues/108>.
#[cfg(mobile)]
pub(crate) fn open_outside(_: &std::ffi::OsStr) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[tauri::command]
pub(crate) fn legal_moves(fen: String) -> Result<Vec<MoveDto>, AppError> {
    let moves = chesson_core::legal_moves(&fen)?;
    Ok(moves.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub(crate) async fn preview_pgn(text: String) -> Result<PgnPreviewDto, AppError> {
    check_pgn_size(&text)?;
    run_blocking(move || pgn_preview(&text)).await
}

fn pgn_preview(text: &str) -> PgnPreviewDto {
    let mut preview = PgnPreviewDto {
        games: Vec::new(),
        errors: Vec::new(),
    };
    // Reading from memory cannot fail.
    for game in chesson_core::PgnGames::new(text.as_bytes()).flatten() {
        match game.parse() {
            Ok(g) => preview.games.push(PgnGameDto {
                white: g.header("White").unwrap_or("?").to_owned(),
                black: g.header("Black").unwrap_or("?").to_owned(),
                result: g.result.clone(),
                plies: u32::try_from(g.moves.len()).unwrap_or(u32::MAX),
            }),
            Err(e) => preview.errors.push(format!("Game {}: {e}", game.number)),
        }
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::async_runtime::block_on;

    #[test]
    fn blocking_work_runs_off_the_calling_thread() {
        let caller = std::thread::current().id();
        let worker = block_on(run_blocking(|| std::thread::current().id())).unwrap();
        assert_ne!(caller, worker);
    }

    #[test]
    fn preview_pgn_lists_games_and_errors() {
        let text =
            "[White \"Alice\"]\n[Black \"Bob\"]\n\n1. e4 e5 1-0\n\n[White \"Carol\"]\n\n1. e5 *\n";
        let preview = block_on(preview_pgn(text.to_owned())).unwrap();
        assert_eq!(preview.games.len(), 1);
        assert_eq!(preview.games[0].white, "Alice");
        assert_eq!(preview.games[0].plies, 2);
        assert_eq!(preview.errors.len(), 1);
        assert!(
            preview.errors[0].starts_with("Game 2: "),
            "{:?}",
            preview.errors
        );
    }

    #[test]
    fn preview_pgn_rejects_oversized_text() {
        let text = " ".repeat(MAX_PGN_BYTES + 1);
        assert!(matches!(
            block_on(preview_pgn(text)),
            Err(AppError::InvalidInput(_))
        ));
    }
}
