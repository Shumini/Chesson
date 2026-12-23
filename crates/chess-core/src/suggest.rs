//! Which moves a half-typed text can mean (FR-ANA-09).

use crate::{CoreError, LegalMove, legal_moves};

/// The legal moves that `text` can be the start of, the likeliest first. `text` is in SAN or UCI, and as people type it:
/// without `x`, `+` or `=`, with small letters, with zeros for castling, or without saying which of two knights is meant.
///
/// One move is all there is when `text` names it completely, even if it also begins a longer one.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn suggest_moves(fen: &str, text: &str) -> Result<Vec<LegalMove>, CoreError> {
    let typed = plain(text);
    if typed.is_empty() {
        return Ok(Vec::new());
    }
    let mut found: Vec<(u8, LegalMove)> = legal_moves(fen)?
        .into_iter()
        .filter_map(|mv| Some((closeness(&typed, &mv)?, mv)))
        .collect();
    found.sort_by(|(a, x), (b, y)| (a, &x.san).cmp(&(b, &y.san)));
    if found
        .first()
        .is_some_and(|(closeness, _)| *closeness == EXACT)
    {
        found.truncate(1);
    }
    Ok(found.into_iter().map(|(_, mv)| mv).collect())
}

const EXACT: u8 = 0;

/// How well the text fits the move, 0 being best. `None` if it doesn't.
fn closeness(typed: &str, mv: &LegalMove) -> Option<u8> {
    let san = plain(&mv.san);
    if typed == san || typed.eq_ignore_ascii_case(&mv.uci) {
        return Some(EXACT);
    }
    let short = undecided(&san, mv);
    let (small, small_san, small_short) = (
        typed.to_ascii_lowercase(),
        san.to_ascii_lowercase(),
        short.to_ascii_lowercase(),
    );
    [
        san.starts_with(typed),
        short.starts_with(typed),
        mv.uci.starts_with(&small),
        small_san.starts_with(&small),
        small_short.starts_with(&small),
    ]
    .iter()
    .position(|&fits| fits)
    .and_then(|rank| u8::try_from(rank + 1).ok())
}

/// The move without what tells it apart from the same move by another piece: `Nbd2` becomes `Nd2`.
fn undecided(san: &str, mv: &LegalMove) -> String {
    match san.chars().next() {
        Some(piece @ ('N' | 'B' | 'R' | 'Q' | 'K')) => format!("{piece}{}", mv.to),
        _ => san.to_owned(),
    }
}

/// Without the signs that people leave out.
fn plain(text: &str) -> String {
    let text: String = text
        .chars()
        .filter(|c| !matches!(c, 'x' | '+' | '#' | '=' | ' ' | '!' | '?' | '.' | ':'))
        .collect();
    if text.starts_with("0-0") || text.starts_with("o-o") {
        text.replace(['0', 'o'], "O")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STARTING_FEN;

    fn sans(fen: &str, text: &str) -> Vec<String> {
        let moves = suggest_moves(fen, text).unwrap();
        moves.into_iter().map(|mv| mv.san).collect()
    }

    // Verifies: FR-ANA-09
    #[test]
    fn a_whole_move_is_the_only_suggestion() {
        for text in ["Nf3", "g1f3", "G1F3", "Nf3!"] {
            assert_eq!(sans(STARTING_FEN, text), ["Nf3"], "{text}");
        }
        assert_eq!(sans(STARTING_FEN, "e4"), ["e4"]);
        // It also begins O-O-O.
        let both_ways = "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1";
        assert_eq!(sans(both_ways, "O-O"), ["O-O"]);
        assert_eq!(sans(both_ways, "O-O-"), ["O-O-O"]);
    }

    // Verifies: FR-ANA-09
    #[test]
    fn an_ambiguous_text_lists_what_it_can_mean() {
        // Knights on b1 and f3 can both go to d2.
        let two_knights = "4k3/8/8/8/8/5N2/8/1N2K3 w - - 0 1";
        assert_eq!(sans(two_knights, "Nd2"), ["Nbd2", "Nfd2"]);
        assert_eq!(sans(two_knights, "Nbd"), ["Nbd2"]);
        assert_eq!(sans(STARTING_FEN, "N"), ["Na3", "Nc3", "Nf3", "Nh3"]);
        assert_eq!(sans(STARTING_FEN, "e2"), ["e3", "e4"]);
        assert_eq!(sans(STARTING_FEN, "nf"), ["Nf3"]);
        assert_eq!(sans(STARTING_FEN, "Qd4"), [""; 0]);
        assert_eq!(sans(STARTING_FEN, ""), [""; 0]);
    }

    #[test]
    fn promotions_captures_and_castling_are_found_as_typed() {
        let promotion = "3rk3/4P3/8/8/8/8/8/4K2R w K - 0 1";
        assert_eq!(
            sans(promotion, "ed8"),
            ["exd8=B", "exd8=N", "exd8=Q+", "exd8=R+"]
        );
        assert_eq!(sans(promotion, "ed8q"), ["exd8=Q+"]);
        assert_eq!(sans(promotion, "0-0"), ["O-O"]);
        // A pawn from the b-file and a bishop: the small letter means the pawn first.
        let pawn_and_bishop = "4k3/8/8/2p5/1P6/8/3B4/4K3 w - - 0 1";
        assert_eq!(sans(pawn_and_bishop, "bc"), ["bxc5", "Bc1", "Bc3"]);
    }
}
