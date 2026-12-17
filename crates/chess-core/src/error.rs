use thiserror::Error;

/// Every way a chess input from outside (UI, file, network) can be wrong.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("invalid FEN: {0}")]
    InvalidFen(String),
    #[error("position is not legal: {0}")]
    IllegalPosition(String),
    #[error("invalid move notation: {0}")]
    InvalidMove(String),
    #[error("illegal move {mv} in position {fen}")]
    IllegalMove { mv: String, fen: String },
    #[error("unreadable PGN: {0}")]
    InvalidPgn(String),
}
