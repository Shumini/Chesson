use thiserror::Error;

/// Every way a chess input from outside (UI, file, network) can be wrong.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// The text is not valid FEN.
    #[error("invalid FEN: {0}")]
    InvalidFen(String),
    /// The FEN is well formed but describes a position that cannot arise, such as a side with two kings.
    #[error("position is not legal: {0}")]
    IllegalPosition(String),
    /// The move is neither a legal UCI move nor readable SAN.
    #[error("invalid move notation: {0}")]
    InvalidMove(String),
    /// The notation is readable but the move is not legal in the position.
    #[error("illegal move {mv} in position {fen}")]
    IllegalMove {
        /// The move as given.
        mv: String,
        /// The position, as FEN.
        fen: String,
    },
    /// A game in PGN text could not be read.
    #[error("unreadable PGN: {0}")]
    InvalidPgn(String),
    /// The text holds more than one game where one is wanted.
    #[error("there is more than one game in it")]
    SeveralGames,
    /// A game in PGN text is longer than the reader accepts.
    #[error("the game is longer than {max_bytes} bytes")]
    GameTooLong {
        /// The longest game accepted, in bytes.
        max_bytes: usize,
    },
    /// The tree of moves has no such move, for example because it was deleted.
    #[error("that move is no longer there")]
    NoSuchMove,
    /// A change would delete or replace moves of the game that is reviewed.
    #[error("the moves of the game itself can't be changed")]
    MoveOfTheGame,
    /// The game is not standard chess. Holds the variant's name from the `Variant` tag.
    #[error("{0} games are not supported")]
    UnsupportedVariant(String),
}
