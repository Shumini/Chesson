#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use serde::Serialize;
use specta::Type;

/// Error sent to the UI. Messages are already user-readable.
#[derive(Debug, Serialize, Type)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub(crate) enum AppError {
    InvalidInput(String),
}

impl From<chesson_core::CoreError> for AppError {
    fn from(e: chesson_core::CoreError) -> Self {
        Self::InvalidInput(e.to_string())
    }
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppInfo {
    pub(crate) version: String,
    pub(crate) starting_fen: String,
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

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StatusDto {
    Ongoing,
    Checkmate,
    Stalemate,
    InsufficientMaterial,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlayedDto {
    pub(crate) uci: String,
    pub(crate) san: String,
    pub(crate) fen_after: String,
    pub(crate) is_check: bool,
    pub(crate) status: StatusDto,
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

#[tauri::command]
pub(crate) fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        starting_fen: chesson_core::STARTING_FEN.to_owned(),
    }
}

#[tauri::command]
pub(crate) fn legal_moves(fen: String) -> Result<Vec<MoveDto>, AppError> {
    Ok(chesson_core::legal_moves(&fen)?
        .into_iter()
        .map(|m| MoveDto {
            uci: m.uci,
            san: m.san,
            from: m.from,
            to: m.to,
            promotion: m.promotion.map(String::from),
        })
        .collect())
}

#[tauri::command]
pub(crate) fn play_move(fen: String, mv: String) -> Result<PlayedDto, AppError> {
    use chesson_core::GameStatus as S;
    let p = chesson_core::play(&fen, &mv)?;
    let status = match p.status {
        S::Ongoing => StatusDto::Ongoing,
        S::Checkmate => StatusDto::Checkmate,
        S::Stalemate => StatusDto::Stalemate,
        S::InsufficientMaterial => StatusDto::InsufficientMaterial,
    };
    Ok(PlayedDto {
        uci: p.uci,
        san: p.san,
        fen_after: p.fen_after,
        is_check: p.is_check,
        status,
    })
}

#[tauri::command]
pub(crate) fn preview_pgn(text: String) -> Result<PgnPreviewDto, AppError> {
    if text.len() > MAX_PGN_BYTES {
        return Err(AppError::InvalidInput(
            "PGN is larger than 20 MB; import it as a file instead.".into(),
        ));
    }
    let mut preview = PgnPreviewDto {
        games: Vec::new(),
        errors: Vec::new(),
    };
    for (i, game) in chesson_core::parse_pgn(&text).into_iter().enumerate() {
        match game {
            Ok(g) => preview.games.push(PgnGameDto {
                white: g.header("White").unwrap_or("?").to_owned(),
                black: g.header("Black").unwrap_or("?").to_owned(),
                result: g.result.clone(),
                plies: u32::try_from(g.moves.len()).unwrap_or(u32::MAX),
            }),
            Err(e) => preview.errors.push(format!("Game {}: {e}", i + 1)),
        }
    }
    Ok(preview)
}
