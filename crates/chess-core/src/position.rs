use serde::Serialize;
use shakmaty::{
    CastlingMode, Chess, Color, EnPassantMode, KnownOutcome, Outcome, Position, fen::Fen,
    san::SanPlus, uci::UciMove, zobrist::Zobrist64,
};

use crate::CoreError;

/// FEN of the standard starting position.
pub const STARTING_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// A legal move in a position, in the notations the UI needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LegalMove {
    /// Long algebraic notation as used by UCI engines, e.g. `e2e4`, `e7e8q`.
    pub uci: String,
    /// Standard algebraic notation with check suffix, e.g. `Nf3+`.
    pub san: String,
    /// Origin square, e.g. `e2`.
    pub from: String,
    /// Destination square, e.g. `e4`. For castling this is the king's target square.
    pub to: String,
    /// The piece a pawn promotes to, as a lower-case letter (`q`, `r`, `b`, `n`); `None` for other moves.
    pub promotion: Option<char>,
}

/// State of the game after a move. Repetition and the fifty- and
/// seventy-five-move rules are not detected yet:
/// <https://github.com/Shumini/Chesson/issues/35>.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GameStatus {
    /// The side to move has a legal move and at least one side can still mate. Repetition and the
    /// fifty-move rule are not checked.
    Ongoing,
    /// The side to move is in check and has no legal move: it lost.
    Checkmate,
    /// The side to move is not in check and has no legal move: a draw.
    Stalemate,
    /// Neither side can mate (for example king against king and bishop): a draw.
    InsufficientMaterial,
}

/// The castling rules a FEN is read with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    /// Standard chess: castling rights are `KQkq`, rooks start on the a- and h-files.
    #[default]
    Standard,
    /// Chess960 (Fischer random chess): castling rights may name the rook's file
    /// (Shredder-FEN `HAha`, or X-FEN), and the king and rooks may start anywhere on the back rank.
    Chess960,
}

impl Variant {
    fn castling_mode(self) -> CastlingMode {
        match self {
            Variant::Standard => CastlingMode::Standard,
            Variant::Chess960 => CastlingMode::Chess960,
        }
    }
}

/// Result of playing one move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayedMove {
    /// The move in UCI notation, e.g. `g1f3`.
    pub uci: String,
    /// The move in standard algebraic notation with check suffix, e.g. `Nf3` or `Qxf7#`.
    pub san: String,
    /// The position after the move, as FEN.
    pub fen_after: String,
    /// Whether the move gives check.
    pub is_check: bool,
    /// The game's status after the move.
    pub status: GameStatus,
}

pub(crate) fn parse_position(fen: &str) -> Result<Chess, CoreError> {
    parse_position_as(fen, Variant::Standard)
}

pub(crate) fn parse_position_as(fen: &str, variant: Variant) -> Result<Chess, CoreError> {
    let fen: Fen = fen
        .trim()
        .parse()
        .map_err(|e| CoreError::InvalidFen(format!("{e}")))?;
    fen.into_position(variant.castling_mode())
        .map_err(|e| CoreError::IllegalPosition(format!("{e}")))
}

pub(crate) fn to_fen(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

pub(crate) fn status_of(pos: &Chess) -> GameStatus {
    if pos.is_checkmate() {
        GameStatus::Checkmate
    } else if pos.is_stalemate() {
        GameStatus::Stalemate
    } else if pos.is_insufficient_material() {
        GameStatus::InsufficientMaterial
    } else {
        GameStatus::Ongoing
    }
}

/// All legal moves in the position given as FEN.
///
/// # Errors
/// Returns an error if the FEN cannot be parsed or describes an illegal position.
pub fn legal_moves(fen: &str) -> Result<Vec<LegalMove>, CoreError> {
    let pos = parse_position(fen)?;
    Ok(pos
        .legal_moves()
        .into_iter()
        .map(|m| {
            let uci = UciMove::from_move(m, CastlingMode::Standard);
            let uci_text = uci.to_string();
            let san = SanPlus::from_move(pos.clone(), m).to_string();
            let (from, to, promotion) = split_uci(&uci_text);
            LegalMove {
                uci: uci_text,
                san,
                from,
                to,
                promotion,
            }
        })
        .collect())
}

fn split_uci(uci: &str) -> (String, String, Option<char>) {
    let from = uci.get(0..2).unwrap_or_default().to_owned();
    let to = uci.get(2..4).unwrap_or_default().to_owned();
    let promotion = uci.chars().nth(4);
    (from, to, promotion)
}

/// Play `mv` (UCI like `e2e4`, or SAN like `Nf3`) in the position `fen`.
///
/// # Errors
/// Returns an error if the FEN is invalid, the notation cannot be parsed,
/// or the move is illegal in that position.
pub fn play(fen: &str, mv: &str) -> Result<PlayedMove, CoreError> {
    let pos = parse_position(fen)?;
    let m = resolve_move(&pos, mv)?;
    let san = SanPlus::from_move(pos.clone(), m).to_string();
    let uci = UciMove::from_move(m, CastlingMode::Standard).to_string();
    let after = pos.play(m).map_err(|_| CoreError::IllegalMove {
        mv: mv.to_owned(),
        fen: fen.to_owned(),
    })?;
    Ok(PlayedMove {
        uci,
        san,
        fen_after: to_fen(&after),
        is_check: after.is_check(),
        status: status_of(&after),
    })
}

pub(crate) fn resolve_move(pos: &Chess, mv: &str) -> Result<shakmaty::Move, CoreError> {
    let mv = mv.trim();
    let illegal = || CoreError::IllegalMove {
        mv: mv.to_owned(),
        fen: to_fen(pos),
    };
    if let Ok(uci) = mv.parse::<UciMove>()
        && let Ok(m) = uci.to_move(pos)
    {
        return Ok(m);
    }
    let san: SanPlus = mv
        .parse()
        .map_err(|_| CoreError::InvalidMove(mv.to_owned()))?;
    san.san.to_move(pos).map_err(|_| illegal())
}

/// A 64-bit Zobrist key identifying the position, independent of move counters.
/// Used to find games that reach the same position.
///
/// # Errors
/// Returns an error if the FEN is invalid.
pub fn position_key(fen: &str) -> Result<u64, CoreError> {
    let pos = parse_position(fen)?;
    Ok(key_of(&pos))
}

pub(crate) fn key_of(pos: &Chess) -> u64 {
    let Zobrist64(key) = pos.zobrist_hash(EnPassantMode::Legal);
    key
}

pub(crate) fn outcome_text(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Known(KnownOutcome::Decisive {
            winner: Color::White,
        }) => "1-0",
        Outcome::Known(KnownOutcome::Decisive {
            winner: Color::Black,
        }) => "0-1",
        Outcome::Known(KnownOutcome::Draw) => "1/2-1/2",
        Outcome::Unknown => "*",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_position_has_twenty_moves() {
        let moves = legal_moves(STARTING_FEN).unwrap();
        assert_eq!(moves.len(), 20);
        assert!(moves.iter().any(|m| m.uci == "e2e4" && m.san == "e4"));
    }

    #[test]
    fn plays_uci_and_san() {
        let a = play(STARTING_FEN, "g1f3").unwrap();
        let b = play(STARTING_FEN, "Nf3").unwrap();
        assert_eq!(a, b);
        assert_eq!(a.san, "Nf3");
    }

    #[test]
    fn detects_mate() {
        // Fool's mate, final move.
        let fen = "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq - 0 2";
        let r = play(fen, "Qh4#").unwrap();
        assert_eq!(r.status, GameStatus::Checkmate);
        assert!(r.is_check);
        assert_eq!(r.san, "Qh4#");
    }

    #[test]
    fn castling_uses_king_target_square() {
        let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        let r = play(fen, "O-O").unwrap();
        assert_eq!(r.uci, "e1g1");
    }

    #[test]
    fn rejects_illegal_and_garbage() {
        assert!(matches!(
            play(STARTING_FEN, "e2e5"),
            Err(CoreError::IllegalMove { .. } | CoreError::InvalidMove(_))
        ));
        assert!(matches!(
            play(STARTING_FEN, "hello"),
            Err(CoreError::InvalidMove(_))
        ));
        assert!(matches!(
            legal_moves("not a fen"),
            Err(CoreError::InvalidFen(_))
        ));
    }

    #[test]
    fn moves_name_their_squares_and_promotion() {
        let moves = legal_moves("8/4P3/8/8/8/7k/8/R3K3 w Q - 0 1").unwrap();
        let squares = |uci: &str| {
            let m = moves.iter().find(|m| m.uci == uci).unwrap();
            (m.from.as_str(), m.to.as_str(), m.promotion)
        };
        assert_eq!(squares("e7e8q"), ("e7", "e8", Some('q')));
        assert_eq!(squares("e7e8n"), ("e7", "e8", Some('n')));
        assert_eq!(squares("e1c1"), ("e1", "c1", None));
    }

    /// Keys are kept in the player's library, so an update of shakmaty must not change them. These two are from the
    /// Polyglot book format, which many programs use.
    #[test]
    fn keys_stay_the_same() {
        assert_eq!(position_key(STARTING_FEN).unwrap(), 0x463b_9618_1691_fc9c);
        let after_e4 = play(STARTING_FEN, "e4").unwrap().fen_after;
        assert_eq!(position_key(&after_e4).unwrap(), 0x823c_9b50_fd11_4196);
    }

    #[test]
    fn transpositions_share_a_key() {
        let a = play(&play(STARTING_FEN, "Nf3").unwrap().fen_after, "Nf6").unwrap();
        let a = play(&play(&a.fen_after, "Nc3").unwrap().fen_after, "Nc6").unwrap();
        let b = play(&play(STARTING_FEN, "Nc3").unwrap().fen_after, "Nc6").unwrap();
        let b = play(&play(&b.fen_after, "Nf3").unwrap().fen_after, "Nf6").unwrap();
        assert_eq!(
            position_key(&a.fen_after).unwrap(),
            position_key(&b.fen_after).unwrap()
        );
    }
}
