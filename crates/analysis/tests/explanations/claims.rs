//! Checks that every explanation and every record is backed by the engine's lines and by the board. It reads nothing but
//! the claim, and works everything else out again with `shakmaty`.

use chesson_analysis::{Eval, Explanation, Gain, GameReview, Insight, Label, Outcome, Standing};
use chesson_core::{
    Motif, ParsedGame, Placed, Tactic,
    shakmaty::{
        CastlingMode, Chess, Color, Move, Position, Role, Square, attacks, fen::Fen, uci::UciMove,
    },
};

/// Panics where something is said that isn't so.
pub(crate) fn check(game: &ParsedGame, review: &GameReview, insights: &[Insight]) {
    let fens = game.fens();
    assert_eq!(insights.len(), review.positions.len());
    assert_eq!(insights[0], Insight::default());
    for (ply, insight) in insights.iter().enumerate().skip(1) {
        let (before, after) = (&review.positions[ply - 1], &review.positions[ply]);
        let label = after.played.as_ref().unwrap().label;
        assert_eq!(insight.explanation.is_some(), label >= Label::Inaccuracy);
        let lines = [before, after].map(|position| {
            let line = position.found.lines.first();
            line.map_or(Vec::new(), |line| line.moves.clone())
        });
        let turn = Turn {
            before: position(&fens[ply - 1]),
            played: game.moves[ply - 1].uci.clone(),
            best: lines[0].clone(),
            answer: lines[1].clone(),
            scores: [before.found.score, after.found.score],
            whites_chance: [before.white_win, after.white_win],
        };
        if let Some(explanation) = &insight.explanation {
            turn.explanation(explanation);
        }
        for record in &insight.motifs {
            let (from, mv) = match record.outcome {
                Outcome::Found => (&turn.before, &turn.played),
                Outcome::Missed => (&turn.before, &turn.best[0]),
                Outcome::Allowed => (&turn.after(), &turn.answer[0]),
            };
            assert_eq!(record.outcome == Outcome::Found, label < Label::Inaccuracy);
            tactic(&record.tactic, from, mv);
        }
        if let Some(
            Explanation::Allows {
                tactic: Some(tactic),
                ..
            }
            | Explanation::Misses {
                tactic: Some(tactic),
                ..
            },
        ) = &insight.explanation
        {
            assert!(insight.motifs.iter().any(|record| record.tactic == *tactic));
        }
    }
}

fn position(fen: &str) -> Chess {
    let fen: Fen = fen.parse().unwrap();
    fen.into_position(CastlingMode::Standard).unwrap()
}

fn after(position: &Chess, uci: &str) -> Chess {
    let uci: UciMove = uci.parse().unwrap();
    position
        .clone()
        .play(uci.to_move(position).unwrap())
        .unwrap()
}

/// What each side has, in pawns.
fn material(position: &Chess, side: Color) -> i32 {
    let count = position.board().material_side(side);
    let worth = [
        (count.queen, 9),
        (count.rook, 5),
        (count.bishop, 3),
        (count.knight, 3),
        (count.pawn, 1),
    ];
    worth
        .iter()
        .map(|&(pieces, value)| i32::from(pieces) * value)
        .sum()
}

/// What the side to move wins by taking on this square for as long as that pays off, the least valuable piece first.
fn taking_on(position: &Chess, square: Square) -> i32 {
    let side = position.turn();
    let ahead = |position: &Chess| material(position, side) - material(position, side.other());
    let moves = position.legal_moves().into_iter();
    let least = moves
        .filter(|m| m.is_capture() && !m.is_en_passant() && m.to() == square)
        .min_by_key(|m| match m.role() {
            Role::Pawn => 1,
            Role::Knight | Role::Bishop => 3,
            Role::Rook => 5,
            Role::Queen => 9,
            Role::King => 100,
        });
    least.map_or(0, |m| {
        let mut next = position.clone();
        next.play_unchecked(m);
        let wins = ahead(&next) - ahead(position) - taking_on(&next, square);
        wins.max(0)
    })
}

struct Turn {
    before: Chess,
    played: String,
    best: Vec<String>,
    answer: Vec<String>,
    scores: [Eval; 2],
    whites_chance: [f64; 2],
}

impl Turn {
    fn after(&self) -> Chess {
        after(&self.before, &self.played)
    }

    fn explanation(&self, explanation: &Explanation) {
        let mover = self.before.turn();
        let mates = |score: Eval, side: Color, moves: u32| {
            let sign = if side.is_white() { 1 } else { -1 };
            assert_eq!(score, Eval::Mate(sign * i32::try_from(moves).unwrap()));
        };
        match explanation {
            Explanation::AllowsMate {
                moves,
                reply,
                was_threatened,
            } => {
                mates(self.scores[1], mover.other(), *moves);
                assert_eq!(reply, &self.answer[0]);
                if *was_threatened {
                    let passed = self.before.clone().swap_turn().unwrap();
                    assert!(after(&passed, reply).is_checkmate());
                }
            }
            Explanation::MissesMate { moves } => mates(self.scores[0], mover, *moves),
            Explanation::Stalemates => assert!(self.after().is_stalemate()),
            Explanation::Allows {
                reply,
                tactic: how,
                gain,
            } => {
                assert_eq!(reply, &self.answer[0]);
                let mut line = vec![self.played.clone()];
                line.extend(self.answer.iter().cloned());
                self.gain(*gain, &line, mover.other());
                named(*gain, &self.after(), &self.answer, mover.other());
                if let Some(how) = how {
                    tactic(how, &self.after(), reply);
                }
            }
            Explanation::Misses { tactic: how, gain } => {
                self.gain(*gain, &self.best, mover);
                named(*gain, &self.before, &self.best, mover);
                if let Some(how) = how {
                    tactic(how, &self.before, &self.best[0]);
                }
            }
            Explanation::Weakens { reply, was, is } => {
                assert_eq!(reply.as_ref(), self.answer.first());
                let of_mover = |white: f64| {
                    if mover.is_white() {
                        white
                    } else {
                        100.0 - white
                    }
                };
                let chances = self.whites_chance.map(of_mover);
                assert!(chances[1] < chances[0]);
                for (chance, standing) in chances.into_iter().zip([was, is]) {
                    let (from, to) = match standing {
                        Standing::Losing => (0.0, 25.0),
                        Standing::Worse => (25.0, 43.0),
                        Standing::Equal => (43.0, 57.0),
                        Standing::Better => (57.0, 75.0),
                        Standing::Winning => (75.0, 100.0),
                    };
                    assert!((from..=to).contains(&chance), "{chance} {standing:?}");
                }
            }
        }
    }

    /// Whether `side` wins this in the line.
    fn gain(&self, gain: Gain, line: &[String], side: Color) {
        let mut position = self.before.clone();
        let (mut taken, mut lost, mut promotes) = (Vec::new(), Vec::new(), 0);
        let mut last_taken_on = None;
        let balance =
            |position: &Chess| material(position, side) - material(position, side.other());
        let begins = balance(&position);
        // Where the pieces stand that were pawns when the line began. One that is taken is lost as a pawn,
        // though it may be named as what it is by then.
        let mut pawns: Vec<Square> = Vec::new();
        for uci in line {
            let m = uci.parse::<UciMove>().unwrap().to_move(&position).unwrap();
            let is_ours = position.turn() == side;
            if let Some(role) = m.capture() {
                let theirs = if is_ours { &mut taken } else { &mut lost };
                theirs.push(role);
                if let Some(i) = pawns.iter().position(|&square| square == m.to()) {
                    pawns.swap_remove(i);
                    theirs.push(Role::Pawn);
                }
            }
            if let Some(pawn) = pawns.iter_mut().find(|square| m.from() == Some(**square)) {
                *pawn = m.to();
            }
            if m.is_promotion() {
                pawns.push(m.to());
            }
            promotes += u32::from(is_ours && m.is_promotion());
            last_taken_on = (m.is_capture() || m.is_promotion()).then_some(m.to());
            position.play_unchecked(m);
        }
        // What was won is still there when the line is over and the last exchange too.
        let rest = last_taken_on.map_or(0, |square| taking_on(&position, square));
        let rest = if position.turn() == side { rest } else { -rest };
        let won = balance(&position) + rest - begins;
        assert!(won > 0, "{gain:?} in {line:?}");
        match gain {
            Gain::Piece { role, .. } => assert!(taken.contains(&role), "{gain:?} in {line:?}"),
            Gain::Trade { won, lost: given } => {
                assert!(
                    taken.contains(&won) && lost.contains(&given),
                    "{gain:?} in {line:?}"
                );
            }
            Gain::Pawns(pawns) => {
                let taken = taken.iter().filter(|&&role| role == Role::Pawn).count();
                assert!(taken >= pawns as usize, "{gain:?} in {line:?}");
                assert!(won >= i32::try_from(pawns).unwrap(), "{gain:?} in {line:?}");
            }
            Gain::Promotion => assert!(promotes > 0),
            Gain::Back | Gain::Material => {}
        }
    }
}

/// Whether the piece that `side` wins stands where the explanation says, and falls in the line, wherever it goes.
fn named(gain: Gain, from: &Chess, line: &[String], side: Color) {
    let Gain::Piece {
        role,
        square: Some(mut square),
    } = gain
    else {
        return;
    };
    let stands = from.board().piece_at(square);
    assert_eq!(
        stands,
        Some(role.of(side.other())),
        "{gain:?} {} {line:?}",
        from.board()
    );
    let mut position = from.clone();
    for uci in line {
        let m = uci.parse::<UciMove>().unwrap().to_move(&position).unwrap();
        if position.turn() == side {
            if m.is_capture() && m.to() == square {
                return;
            }
        } else if let (Move::Castle { rook, .. }, Some(wing)) = (m, m.castling_side()) {
            if rook == square {
                square = wing.rook_to(side.other());
            }
        } else if m.from() == Some(square) {
            square = m.to();
        }
        position.play_unchecked(m);
    }
    panic!("{gain:?} in {line:?}");
}

/// Whether `mv` brings this about in the position `from`.
fn tactic(tactic: &Tactic, from: &Chess, mv: &str) {
    let now = after(from, mv);
    let (us, them) = (from.turn(), now.turn());
    let (board, occupied) = (now.board(), now.board().occupied());
    let stands =
        |piece: &Placed, side: Color| board.piece_at(piece.square) == Some(piece.role.of(side));
    let (by, targets) = (tactic.by, &tactic.targets);
    let context = format!("{tactic:?} after {mv}");
    if tactic.motif == Motif::HangingPiece {
        let taken = from.board().piece_at(targets[0].square);
        assert_eq!(taken, Some(targets[0].role.of(them)), "{context}");
        assert!(
            stands(&by, us) && by.square == targets[0].square,
            "{context}"
        );
        // Whoever could take back would leave its king in check.
        let takes_back = now.legal_moves().into_iter().any(|m| m.to() == by.square);
        assert!(!takes_back, "{context}");
        return;
    }
    assert!(stands(&by, us), "{context}");
    assert!(
        targets.iter().all(|target| stands(target, them)),
        "{context}"
    );
    let attacked = board.attacks_from(by.square);
    match tactic.motif {
        Motif::Fork => {
            assert!(targets.len() > 1, "{context}");
            assert!(
                targets.iter().all(|t| attacked.contains(t.square)),
                "{context}"
            );
        }
        Motif::Pin | Motif::Skewer => {
            let [front, behind] = targets[..] else {
                panic!("{context}")
            };
            assert!(attacked.contains(front.square), "{context}");
            assert!(
                attacks::between(by.square, behind.square).contains(front.square),
                "{context}"
            );
            let piece = board.piece_at(by.square).unwrap();
            let without = attacks::attacks(by.square, piece, occupied.without(front.square));
            assert!(without.contains(behind.square), "{context}");
        }
        Motif::DiscoveredAttack => {
            let before = from.board().attacks_from(by.square);
            for target in targets {
                assert!(attacked.contains(target.square), "{context}");
                assert!(!before.contains(target.square), "{context}");
            }
        }
        Motif::MateThreat => {
            let passed = now.swap_turn().unwrap();
            let mates = passed.legal_moves().into_iter().any(|m| {
                let mut next = passed.clone();
                next.play_unchecked(m);
                m.from() == Some(by.square) && next.is_checkmate()
            });
            assert!(mates, "{context}");
        }
        Motif::HangingPiece => unreachable!(),
    }
}
