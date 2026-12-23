//! Lines of moves: from a start position to where they lead, and into notation.

use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Position, san::SanPlus, uci::UciMove};

use crate::{
    CoreError, GameStatus,
    position::{parse_position, resolve_move, status_of, to_fen},
};

/// Where a line of moves leads, with all of it checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// The position the line starts from, as FEN.
    pub start_fen: String,
    /// The moves in UCI notation.
    pub moves: Vec<String>,
    /// The position after the last move, as FEN.
    pub fen: String,
    /// Whether White is to move there.
    pub is_white_to_move: bool,
    /// How many moves the side to move has.
    pub legal_moves: usize,
    /// Whether the game can go on.
    pub status: GameStatus,
}

/// Plays `moves` (UCI or SAN) from `start_fen`.
///
/// # Errors
/// Fails if the FEN is not a legal position, or a move is not legal where it is played.
pub fn standing(start_fen: &str, moves: &[impl AsRef<str>]) -> Result<Standing, CoreError> {
    let start = parse_position(start_fen)?;
    let mut pos = start.clone();
    let mut played = Vec::with_capacity(moves.len());
    for mv in moves {
        let m = resolve_move(&pos, mv.as_ref())?;
        played.push(UciMove::from_move(m, CastlingMode::Standard).to_string());
        pos.play_unchecked(m);
    }
    Ok(Standing {
        start_fen: to_fen(&start),
        moves: played,
        fen: to_fen(&pos),
        is_white_to_move: pos.turn() == Color::White,
        legal_moves: pos.legal_moves().len(),
        status: status_of(&pos),
    })
}

/// The moves of a line in standard algebraic notation. Ends before the first one that is not legal: the text comes from
/// an engine.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn san_line(fen: &str, moves: &[impl AsRef<str>]) -> Result<Vec<String>, CoreError> {
    let mut pos = parse_position(fen)?;
    let mut line = Vec::with_capacity(moves.len());
    for mv in moves {
        let Ok(m) = resolve_move(&pos, mv.as_ref()) else {
            break;
        };
        line.push(SanPlus::from_move_and_play_unchecked(&mut pos, m).to_string());
    }
    Ok(line)
}

/// The same position with the other side to move, as FEN. What that side would play is the threat.
///
/// `None` when the side to move is in check, because nobody can pass then.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn passed(fen: &str) -> Result<Option<String>, CoreError> {
    let pos: Chess = parse_position(fen)?;
    if pos.is_check() {
        return Ok(None);
    }
    Ok(pos
        .swap_turn()
        .ok()
        .map(|pos| shakmaty::fen::Fen::from_position(&pos, EnPassantMode::Legal).to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STARTING_FEN;

    #[test]
    fn a_line_leads_to_its_last_position() {
        let end = standing(STARTING_FEN, &["e2e4", "e5", "g1f3"]).unwrap();
        assert_eq!(end.moves, ["e2e4", "e7e5", "g1f3"]);
        assert_eq!(
            end.fen,
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2"
        );
        assert!(!end.is_white_to_move);
        assert_eq!(end.legal_moves, 29);
        assert!(standing(STARTING_FEN, &["e2e4", "e2e4"]).is_err());
    }

    #[test]
    fn mate_ends_a_line() {
        let end = standing(STARTING_FEN, &["f3", "e5", "g4", "Qh4"]).unwrap();
        assert_eq!((end.status, end.legal_moves), (GameStatus::Checkmate, 0));
    }

    // An engine may crash on any of these, so none may get through.
    #[test]
    fn positions_that_cannot_arise_are_refused() {
        for fen in [
            "8/8/8/8/8/8/8/8 w - - 0 1",
            "4k3/8/8/8/8/8/8/3KK3 w - - 0 1",
            "4k3/8/8/8/8/8/8/4RK2 w - - 0 1",
            "P3k3/8/8/8/8/8/8/4K3 w - - 0 1",
            "4k3/8/8/8/8/8/PPPPPPPP/PNBQKBNR w - - 0 1",
            "4k3/QQQQQQQQ/QQQQQQQQ/8/8/8/8/4K3 w - - 0 1",
        ] {
            assert!(
                matches!(
                    standing(fen, &[] as &[&str]),
                    Err(CoreError::IllegalPosition(_))
                ),
                "{fen}"
            );
        }
    }

    #[test]
    fn engine_lines_become_notation_until_they_go_wrong() {
        let line = san_line(STARTING_FEN, &["e2e4", "e7e5", "g1f3", "a1a8", "b8c6"]).unwrap();
        assert_eq!(line, ["e4", "e5", "Nf3"]);
    }

    #[test]
    fn passing_gives_the_move_to_the_other_side() {
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
        let passed_once = passed(after_e4).unwrap().unwrap();
        assert!(passed_once.starts_with("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR w"));
        let in_check = "4k3/8/8/8/8/8/8/4RK2 b - - 0 1";
        assert_eq!(passed(in_check).unwrap(), None);
    }
}
