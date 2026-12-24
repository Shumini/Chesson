//! Where the opening of a game ends, and where its endgame begins.

use shakmaty::{Chess, Color, Position, Rank, uci::UciMove};

use crate::{CoreError, ParsedGame, position::parse_position};

/// With so many pieces besides kings and pawns, the middlegame has begun.
const MIDDLEGAME_PIECES: usize = 10;
/// With so many, the endgame has.
const ENDGAME_PIECES: usize = 6;
/// With fewer pieces than this on its first rank, a side is developed, and the middlegame has begun.
const BACK_RANK_PIECES: usize = 4;

/// The first position of each phase, counted in half-moves. `None` if the game didn't get there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Phases {
    /// The first position that is no longer the opening. `None` too if the game went straight to an endgame.
    pub middlegame: Option<u32>,
    /// The first position of the endgame.
    pub endgame: Option<u32>,
}

/// Divides a game into phases, by the rules in `docs/spec/scoring.md`. A game never goes back to an earlier phase.
///
/// # Errors
/// Fails if the game has a position or move that is not legal, which a game that was read never has.
pub fn phases(game: &ParsedGame) -> Result<Phases, CoreError> {
    let mut pos: Chess = parse_position(&game.start_fen)?;
    let mut phases = Phases::default();
    let moves = game.moves.iter().map(|played| Some(&played.uci));
    for (ply, mv) in (0..).zip(std::iter::once(None).chain(moves)) {
        if let Some(mv) = mv {
            let illegal = || CoreError::InvalidMove(mv.clone());
            let uci: UciMove = mv.parse().map_err(|_| illegal())?;
            pos.play_unchecked(uci.to_move(&pos).map_err(|_| illegal())?);
        }
        let board = pos.board();
        let pieces = (board.occupied() ^ board.pawns() ^ board.kings()).count();
        if pieces <= ENDGAME_PIECES {
            phases.endgame = Some(ply);
            break;
        }
        let is_developed = Color::ALL.into_iter().any(|color| {
            (board.by_color(color) & color.fold_wb(Rank::First, Rank::Eighth)).count()
                < BACK_RANK_PIECES
        });
        if phases.middlegame.is_none() && (pieces <= MIDDLEGAME_PIECES || is_developed) {
            phases.middlegame = Some(ply);
        }
    }
    Ok(phases)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameTree;

    fn phases_of(text: &str) -> Phases {
        phases(&GameTree::from_text(text).unwrap().tree.to_game().unwrap().1).unwrap()
    }

    // Verifies: FR-REV-05
    #[test]
    fn a_game_goes_through_its_phases() {
        // Both sides have castled, and still have five pieces or more on their first rank.
        let opening = "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. O-O Nf6 5. d3 O-O";
        assert_eq!(phases_of(opening), Phases::default());
        // Then White's queen leaves only the king and the rooks there.
        let middlegame = format!("{opening} 6. Bg5 d6 7. Nc3 h6 8. Qd2");
        assert_eq!(
            phases_of(&middlegame),
            Phases {
                middlegame: Some(15),
                endgame: None
            }
        );
    }

    #[test]
    fn a_study_can_start_in_the_endgame() {
        let text = "[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n\n1. e4 *";
        assert_eq!(
            phases_of(text),
            Phases {
                middlegame: None,
                endgame: Some(0)
            }
        );
    }

    // Verifies: FR-REV-05
    #[test]
    fn pawns_and_kings_are_no_pieces() {
        let start = |black: &str, white: &str| {
            let fen = format!("{black}/pppppppp/8/8/8/8/PPPPPPPP/{white} w - - 0 1");
            phases_of(&format!("[SetUp \"1\"]\n[FEN \"{fen}\"]\n\n1. a3 *"))
        };
        let middlegame = Phases {
            middlegame: Some(0),
            endgame: None,
        };
        // Both sides have four pieces or more on their first rank, so only the number of all pieces counts.
        assert_eq!(start("r1bqkb1r", "RNBQKB1R"), Phases::default(), "eleven");
        assert_eq!(start("r1bqkb1r", "R1BQKB1R"), middlegame, "ten");
        assert_eq!(start("r2qk2r", "R2QKB1R"), middlegame, "seven");
        assert_eq!(
            start("r2qk2r", "R2QK2R"),
            Phases {
                middlegame: None,
                endgame: Some(0)
            },
            "six"
        );
    }
}
