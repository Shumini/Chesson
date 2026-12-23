//! A review written into the game's PGN, for other programs (FR-REV-20).

use chesson_analysis::{Eval, GameReview, Label};
use chesson_core::{CoreError, GameTree};

/// How many half-moves of the better line are written beside a mistake.
const BETTER_LINE: usize = 6;

/// Writes the mark and the evaluation of every reviewed move into the tree, and beside each Inaccuracy, Mistake and
/// Blunder the line that was better. The moves of the game stay as they are.
///
/// # Errors
/// Never fails for the tree of the game that was reviewed.
pub fn annotate(tree: &mut GameTree, review: &GameReview) -> Result<(), CoreError> {
    let game = tree.main_line();
    for (ply, position) in review.positions.iter().enumerate().skip(1) {
        let (Some(played), Some(&at), Some(&before)) =
            (&position.played, game.get(ply), game.get(ply - 1))
        else {
            break;
        };
        // PGN writes the evaluation as pawns, or as the moves to mate. In a mate there is nothing to say.
        match position.found.score {
            Eval::Cp(value) => {
                tree.note(at, "eval", &format!("{:.2}", f64::from(value) / 100.0))?;
            }
            Eval::Mate(0) => {}
            Eval::Mate(moves) => tree.note(at, "eval", &format!("#{moves}"))?,
        }
        if let Some(glyph) = played.label.glyph() {
            tree.judge(at, glyph)?;
        }
        let is_lapse = matches!(
            played.label,
            Label::Inaccuracy | Label::Mistake | Label::Blunder
        );
        if is_lapse && let Some(better) = review.positions[ply - 1].found.lines.first() {
            let mut end = before;
            for mv in better.moves.iter().take(BETTER_LINE) {
                end = tree.play(end, mv)?;
            }
        }
    }
    Ok(())
}
