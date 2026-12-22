//! Perft: the number of leaf nodes in the tree of legal moves to a fixed depth.
//!
//! Perft counts are published for standard test positions, so comparing against them proves that
//! FEN reading, move generation and move application agree with every other correct move generator
//! (NFR-FUNC-01). The suites live in `tests/perft.rs`.

use shakmaty::{Chess, Position};

use crate::{
    CoreError,
    position::{Variant, parse_position_as},
};

/// Counts the positions reachable from `fen` in exactly `depth` legal moves (plies).
///
/// Depth 0 counts the position itself. The FEN is read with the castling rules of `variant`.
///
/// # Errors
/// Returns an error if the FEN cannot be parsed or describes an illegal position.
pub fn perft(fen: &str, variant: Variant, depth: u32) -> Result<u64, CoreError> {
    let position = parse_position_as(fen, variant)?;
    Ok(count(&position, depth))
}

fn count(position: &Chess, depth: u32) -> u64 {
    let moves = position.legal_moves();
    match depth {
        0 => 1,
        // Bulk counting: at the last ply the number of legal moves is the number of leaves.
        1 => moves.len() as u64,
        _ => moves
            .iter()
            .map(|m| {
                let mut next = position.clone();
                next.play_unchecked(*m);
                count(&next, depth - 1)
            })
            .sum(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STARTING_FEN;

    #[test]
    fn depth_zero_counts_the_position_itself() {
        assert_eq!(perft(STARTING_FEN, Variant::Standard, 0).unwrap(), 1);
    }

    #[test]
    fn checkmate_has_no_children() {
        let mated = "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3";
        assert_eq!(perft(mated, Variant::Standard, 1).unwrap(), 0);
        assert_eq!(perft(mated, Variant::Standard, 3).unwrap(), 0);
    }

    #[test]
    fn invalid_input_is_an_error() {
        assert!(matches!(
            perft("not a fen", Variant::Standard, 1),
            Err(CoreError::InvalidFen(_))
        ));
        assert!(matches!(
            perft("8/8/8/8/8/8/8/8 w - - 0 1", Variant::Standard, 1),
            Err(CoreError::IllegalPosition(_))
        ));
    }

    #[test]
    fn shredder_castling_rights_need_chess960() {
        // Kings on f1/f8, rooks on b and h: only valid as Chess960.
        let fen = "1r3kr1/8/8/8/8/8/8/1R3KR1 w GBgb - 0 1";
        assert!(perft(fen, Variant::Standard, 1).is_err());
        assert!(perft(fen, Variant::Chess960, 1).is_ok());
    }
}
