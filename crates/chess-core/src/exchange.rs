//! What a move wins or gives away by plain captures. The review uses it to tell a sacrifice from other moves.

use shakmaty::{CastlingMode, Chess, Move, Position, Role, Square, uci::UciMove};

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
    /// The captures that accept it, in UCI notation: those that win as much, and every other one on the same square
    /// that wins something. Empty if nothing is on offer.
    pub acceptances: Vec<String>,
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
    let captures = captures(&after);
    let best = most_worth(&captures);
    let accepts = |&(m, wins): &(Move, i32)| {
        best.is_some_and(|(best, most)| wins == most || m.to() == best.to())
    };
    Ok(Exchange {
        taken: gain(m),
        offered: best.map_or(0, |(_, wins)| wins),
        acceptances: captures
            .iter()
            .filter(|capture| accepts(capture))
            .map(|&(m, _)| UciMove::from_move(m, CastlingMode::Standard).to_string())
            .collect(),
        answers_check: before.is_check(),
        was_offered: before
            .swap_turn()
            .ok()
            .and_then(|passed| most_worth(&self::captures(&passed)))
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

/// What [`material_won`] comes to once both sides have gone on taking where the last move took something, for as long as
/// that pays off.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn material_won_in_the_end(fen: &str, moves: &[impl AsRef<str>]) -> Result<i32, CoreError> {
    let mut pos = parse_position(fen)?;
    let first = pos.turn();
    let mut left = 0;
    for mv in moves {
        let Ok(m) = resolve_move(&pos, mv.as_ref()) else {
            break;
        };
        pos.play_unchecked(m);
        left = if gain(m) > 0 {
            recapture_worth(&pos, m.to())
        } else {
            0
        };
    }
    let left = if pos.turn() == first { left } else { -left };
    Ok(material_won(fen, moves)? + left)
}

/// The captures that win something, and what they win.
fn captures(pos: &Chess) -> Vec<(Move, i32)> {
    let captures = pos.capture_moves().into_iter();
    captures
        .map(|m| (m, worth(pos, m)))
        .filter(|&(_, wins)| wins > 0)
        .collect()
}

/// The one that wins the most.
fn most_worth(captures: &[(Move, i32)]) -> Option<(Move, i32)> {
    captures.iter().copied().max_by_key(|&(_, wins)| wins)
}

/// What a capture wins if both sides go on taking on its square for as long as that pays off.
fn worth(pos: &Chess, capture: Move) -> i32 {
    let mut after = pos.clone();
    after.play_unchecked(capture);
    gain(capture) - recapture_worth(&after, capture.to())
}

/// What the side to move wins by taking on this square, or 0 if it had better not.
pub(crate) fn recapture_worth(pos: &Chess, on: Square) -> i32 {
    // With the least valuable piece first, as anyone would.
    let reply = pos
        .capture_moves()
        .into_iter()
        .filter(|m| m.to() == on)
        .min_by_key(|m| value(m.role()));
    reply.map_or(0, |reply| worth(pos, reply).max(0))
}

fn gain(m: Move) -> i32 {
    m.capture().map_or(0, value)
        + m.promotion()
            .map_or(0, |role| value(role) - value(Role::Pawn))
}

/// What a piece is worth in pawns.
pub fn value(role: Role) -> i32 {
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
        assert_eq!(stays.acceptances, ["c6d5"]);
        let leaves = exchange(queen_in_danger, "Qd2").unwrap();
        assert_eq!((leaves.was_offered, leaves.offered), (9, 0));
        assert_eq!((leaves.acceptances, leaves.answers_check), (vec![], false));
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
        // The line ends where the pawn can still take back, and where nobody can.
        let in_the_end = |moves: &[&str]| material_won_in_the_end(fork, moves).unwrap();
        assert_eq!(in_the_end(&line), 1);
        assert_eq!(in_the_end(&["c3e4"]), 3);
        assert_eq!(in_the_end(&["c4f7"]), -2);
        assert_eq!(in_the_end(&["c4f7", "e8f7"]), -2);
        assert_eq!(in_the_end(&["c4f7", "e8e7"]), 1);
        // The pawn could take the knight, but nobody has begun to take.
        let quiet = "4k3/8/p7/8/8/2N5/8/4K3 w - - 0 1";
        assert_eq!(material_won_in_the_end(quiet, &["c3b5"]).unwrap(), 0);
    }

    #[test]
    fn a_pinned_piece_takes_nothing() {
        // The knight on e7 would take on d5, but stands before its king.
        assert_eq!(found("4k3/4n3/8/8/8/2N5/8/K3R3 w - - 0 1", "Nd5"), (0, 0));
        assert!(exchange("4k3/8/8/8/8/8/8/4K3 w - - 0 1", "Nf3").is_err());
    }

    #[test]
    fn every_way_to_take_the_piece_accepts_it() {
        let both = exchange("4k3/8/5n2/8/4P3/2N5/3N4/4K3 b - - 0 1", "Nxe4").unwrap();
        assert_eq!((both.taken, both.offered), (1, 3));
        let mut acceptances = both.acceptances;
        acceptances.sort();
        assert_eq!(acceptances, ["c3e4", "d2e4"]);
    }

    #[test]
    fn the_balance_is_what_is_left_after_the_best_answer() {
        let rook_for_bishop = exchange("4k3/2p5/3b4/8/8/8/8/3RK3 w - - 0 1", "Rxd6").unwrap();
        assert_eq!(rook_for_bishop.balance(), -2);
        let free_pawn = exchange("4k3/8/8/4p3/8/5N2/8/4K3 w - - 0 1", "Nxe5").unwrap();
        assert_eq!(free_pawn.balance(), 1);
    }

    #[test]
    fn only_what_wins_as_much_or_takes_the_same_piece_accepts() {
        let accepts = |fen: &str| {
            let Exchange {
                offered,
                mut acceptances,
                ..
            } = exchange(fen, "Kg2").unwrap();
            acceptances.sort();
            (offered, acceptances.join(" "))
        };
        // The pawn wins the rook. The knight would be lost for it, but takes it too. The pawn on a3 is something else.
        let one_rook = "r3k3/8/2n5/2p5/3R4/P3P3/8/6K1 w - - 0 1";
        assert_eq!(accepts(one_rook), (5, "c5d4 c6d4".to_owned()));
        let two_rooks = "r3k2r/8/8/R7/7R/8/8/6K1 w - - 0 1";
        assert_eq!(accepts(two_rooks), (5, "a8a5 h8h4".to_owned()));
    }

    #[test]
    fn a_fair_trade_has_nothing_to_accept() {
        let trade = exchange("4k3/8/2n5/8/8/4PN2/8/4K3 w - - 0 1", "Nd4").unwrap();
        assert_eq!((trade.offered, trade.acceptances), (0, vec![]));
    }
}
