//! What a move wins or gives away by plain captures. The review uses it to tell a sacrifice from other moves.

use shakmaty::{CastlingMode, Chess, Position, Role, Square, uci::UciMove};

use crate::{
    CoreError,
    position::{parse_position, resolve_move},
};

/// The material that changes hands around a move, in pawns: a knight or bishop is 3, a rook 5, a queen 9.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    /// What the move takes, or gains by promotion.
    pub taken: i32,
    /// The most that the other side can win by a capture after the move, once both sides have taken what pays off on
    /// that square. Never negative, because nobody has to take.
    pub offered: i32,
    /// The capture that wins it, in UCI notation. `None` if nothing is on offer.
    pub acceptance: Option<String>,
    /// What the other side could have won in the same way if the mover had passed. 0 if the mover was in check.
    pub was_offered: i32,
    /// Whether the move answers a check.
    pub answers_check: bool,
    /// The square the move goes to.
    pub to: Square,
}

impl Exchange {
    /// What the mover ends up with if the other side takes the best that is on offer.
    pub fn balance(&self) -> i32 {
        self.taken - self.offered
    }
}

/// Looks at the captures around `mv` (UCI or SAN) in the position `fen`.
///
/// # Errors
/// Fails if the FEN is not a legal position, or the move is not legal in it.
pub fn exchange(fen: &str, mv: &str) -> Result<Exchange, CoreError> {
    let before = parse_position(fen)?;
    let m = resolve_move(&before, mv)?;
    let mut after = before.clone();
    after.play_unchecked(m);
    let best = best_capture(&after);
    Ok(Exchange {
        taken: gain(m),
        offered: best.map_or(0, |(_, wins)| wins),
        acceptance: best.map(|(m, _)| UciMove::from_move(m, CastlingMode::Standard).to_string()),
        answers_check: before.is_check(),
        was_offered: before
            .swap_turn()
            .ok()
            .and_then(|passed| best_capture(&passed))
            .map_or(0, |(_, wins)| wins),
        to: m.to(),
    })
}

/// How much more material the side to move in `fen` has after `moves` (UCI) than before, measured against the other
/// side. Ends before the first move that is not legal.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn material_won(fen: &str, moves: &[impl AsRef<str>]) -> Result<i32, CoreError> {
    let mut pos = parse_position(fen)?;
    let mut sign = 1;
    let mut won = 0;
    for mv in moves {
        let Ok(m) = resolve_move(&pos, mv.as_ref()) else {
            break;
        };
        won += sign * gain(m);
        sign = -sign;
        pos.play_unchecked(m);
    }
    Ok(won)
}

/// The capture that wins the most, if one wins anything.
fn best_capture(pos: &Chess) -> Option<(shakmaty::Move, i32)> {
    let captures = pos.capture_moves().into_iter();
    captures
        .map(|m| (m, worth(pos, m)))
        .filter(|&(_, wins)| wins > 0)
        .max_by_key(|&(_, wins)| wins)
}

/// What a capture wins if both sides go on taking on its square for as long as that pays off.
fn worth(pos: &Chess, capture: shakmaty::Move) -> i32 {
    let mut after = pos.clone();
    after.play_unchecked(capture);
    let to = capture.to();
    // With the least valuable piece first, as anyone would.
    let reply = after
        .capture_moves()
        .into_iter()
        .filter(|m| m.to() == to)
        .min_by_key(|m| value(m.role()));
    gain(capture) - reply.map_or(0, |reply| worth(&after, reply).max(0))
}

fn gain(m: shakmaty::Move) -> i32 {
    m.capture().map_or(0, value)
        + m.promotion()
            .map_or(0, |role| value(role) - value(Role::Pawn))
}

fn value(role: Role) -> i32 {
    match role {
        Role::Pawn => 1,
        Role::Knight | Role::Bishop => 3,
        Role::Rook => 5,
        Role::Queen => 9,
        // It can take, but is never taken.
        Role::King => 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(fen: &str, mv: &str) -> (i32, i32) {
        let Exchange { taken, offered, .. } = exchange(fen, mv).unwrap();
        (taken, offered)
    }

    #[test]
    fn captures_are_counted_to_their_end() {
        // The Greek gift: the king takes the bishop, which has taken a pawn.
        let greek = "rnbq1rk1/pppnbppp/4p3/3pP3/3P4/2NB1N2/PPP2PPP/R1BQK2R w KQ - 0 1";
        assert_eq!(found(greek, "Bxh7+"), (1, 3));
        // A quiet move that leaves nothing behind.
        assert_eq!(found(greek, "O-O"), (0, 0));
        // The pawn on e5 is covered, so taking it loses a knight for it.
        assert_eq!(found("4k3/8/3p4/4p3/8/5N2/8/4K3 w - - 0 1", "Nxe5"), (1, 3));
        assert_eq!(found("4k3/8/8/4p3/8/5N2/8/4K3 w - - 0 1", "Nxe5"), (1, 0));
        // A rook for a bishop: the exchange.
        assert_eq!(found("4k3/2p5/3b4/8/8/8/8/3RK3 w - - 0 1", "Rxd6"), (3, 5));
        // A piece with cover can be traded, which offers nothing.
        assert_eq!(found("4k3/8/2n5/8/8/4PN2/8/4K3 w - - 0 1", "Nd4"), (0, 0));
        // The queen could be taken before, too. Moving something else leaves her there.
        assert_eq!(found("4k3/8/2p5/3Q4/8/8/P7/4K3 w - - 0 1", "a3"), (0, 9));
        assert_eq!(found("8/P6k/8/8/8/8/8/K7 w - - 0 1", "a8=Q"), (8, 0));
    }

    #[test]
    fn what_was_on_offer_before_is_told_apart() {
        let queen_in_danger = "4k3/8/2p5/3Q4/8/8/P7/4K3 w - - 0 1";
        let stays = exchange(queen_in_danger, "a3").unwrap();
        assert_eq!((stays.was_offered, stays.offered), (9, 9));
        assert_eq!(stays.acceptance.as_deref(), Some("c6d5"));
        let leaves = exchange(queen_in_danger, "Qd2").unwrap();
        assert_eq!((leaves.was_offered, leaves.offered), (9, 0));
        assert_eq!((leaves.acceptance, leaves.answers_check), (None, false));
        let check = "4r1k1/8/8/8/8/8/3P1P2/4K3 w - - 0 1";
        assert!(exchange(check, "Kf1").unwrap().answers_check);
    }

    #[test]
    fn a_line_shows_whether_material_comes_back() {
        // The fork trick: the knight that takes on e4 is lost, and a pawn wins a piece back.
        let fork = "r1bqkb1r/pppp1ppp/2n5/4p3/2B1n3/2N2N2/PPPP1PPP/R1BQK2R w KQkq - 0 5";
        assert_eq!(material_won(fork, &["c3e4"]).unwrap(), 3);
        let line = ["c3e4", "d7d5", "c4d3", "d5e4"];
        assert_eq!(material_won(fork, &line).unwrap(), 0);
        assert_eq!(material_won(fork, &["c3e4", "e1e8"]).unwrap(), 3);
    }

    #[test]
    fn a_pinned_piece_takes_nothing() {
        // The knight on e7 would take on d5, but stands before its king.
        assert_eq!(found("4k3/4n3/8/8/8/2N5/8/K3R3 w - - 0 1", "Nd5"), (0, 0));
        assert!(exchange("4k3/8/8/8/8/8/8/4K3 w - - 0 1", "Nf3").is_err());
    }
}
