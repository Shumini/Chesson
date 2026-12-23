//! Tactics: what a move attacks, and what a line of moves wins (FR-REV-21).
//!
//! Everything here follows from where the pieces stand. Whether a tactic works in the game is for the engine to say.

use serde::Serialize;
use shakmaty::{Bitboard, Board, Chess, Color, Move, Position, Role, Square, attacks};

use crate::{
    CoreError,
    exchange::{recapture_worth, value},
    position::{parse_position, resolve_move},
};

/// A tactical pattern. `docs/spec/tactics.md` says exactly what counts as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Motif {
    /// One piece attacks two or more at once.
    Fork,
    /// A piece can't leave its line, or shouldn't, because a more valuable one stands behind it.
    Pin,
    /// A piece has to leave its line, and one behind it falls.
    Skewer,
    /// A move clears the line of another piece, which attacks something.
    DiscoveredAttack,
    /// A piece without any protection is taken.
    HangingPiece,
    /// A move threatens to mate with the next one.
    MateThreat,
}

impl Motif {
    /// Every motif.
    pub const ALL: [Self; 6] = [
        Self::Fork,
        Self::Pin,
        Self::Skewer,
        Self::DiscoveredAttack,
        Self::HangingPiece,
        Self::MateThreat,
    ];

    /// The name it is stored under.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fork => "fork",
            Self::Pin => "pin",
            Self::Skewer => "skewer",
            Self::DiscoveredAttack => "discovered_attack",
            Self::HangingPiece => "hanging_piece",
            Self::MateThreat => "mate_threat",
        }
    }

    /// The motif with this name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|motif| motif.as_str() == name)
    }
}

/// A piece on its square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placed {
    /// What it is.
    pub role: Role,
    /// Where it stands.
    pub square: Square,
}

/// A motif that a move brings about.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tactic {
    /// Which one.
    pub motif: Motif,
    /// The piece that does it, where it stands after the move. For a mate threat, the piece that would mate.
    pub by: Placed,
    /// The pieces of the other side that it is aimed at. The king comes first and then the most valuable, but a pin and
    /// a skewer name the piece in front before the one behind it. A piece that was taken stands where it was taken.
    pub targets: Vec<Placed>,
    /// Whether the move brings it about. `false` for a pin that was there before, and that the move makes use of.
    pub is_new: bool,
}

/// The tactics that the first of these moves (UCI or SAN) brings about in the position `fen`, for the side that plays it.
/// Those that were there before the move don't count, but for a pin that it makes use of. The other moves are what the
/// engine expects to follow: they show what a skewer or a discovered attack wins.
///
/// # Errors
/// Fails if the FEN is not a legal position, or the first move is not legal in it. The line ends before any other move
/// that is not legal.
pub fn tactics(fen: &str, line: &[impl AsRef<str>]) -> Result<Vec<Tactic>, CoreError> {
    let before = parse_position(fen)?;
    let Some((first, rest)) = line.split_first() else {
        return Ok(Vec::new());
    };
    let m = resolve_move(&before, first.as_ref())?;
    let mut after = before.clone();
    after.play_unchecked(m);
    let scene = Scene {
        us: before.turn(),
        before: before.board(),
        after: after.board(),
        moved: landing(m, before.turn()),
        out_of_reach: out_of_reach(&after),
        taken_later: taken_later(&after, rest),
    };
    let mut found = Vec::new();
    found.extend(scene.hanging(m));
    // Mate ends the game, so nothing else that the move attacks matters.
    if after.is_checkmate() {
        scene.pinned(&mut found);
        return Ok(found);
    }
    found.extend(scene.fork(m));
    scene.pins(&mut found);
    scene.skewers(&mut found);
    scene.pinned(&mut found);
    scene.discovered(m, &mut found);
    found.extend(mate_threat(&before, &after));
    Ok(found)
}

/// Where the piece stands that a move is about. After castling that is the rook: the king attacks nothing new there.
fn landing(m: Move, us: Color) -> Square {
    m.castling_side().map_or(m.to(), |side| side.rook_to(us))
}

/// A move, with the boards around it.
struct Scene<'a> {
    us: Color,
    before: &'a Board,
    after: &'a Board,
    /// Where the piece that moved stands now.
    moved: Square,
    /// What the other side can't take now, because it has to answer a check.
    out_of_reach: Bitboard,
    /// What our pieces take with their next move in the line that follows, from where and on which square.
    taken_later: Vec<(Square, Square)>,
}

/// What the side that has just moved takes in this line: each piece with its next move, if what it takes still stands
/// where it stood. From where and on which square.
fn taken_later(after: &Chess, line: &[impl AsRef<str>]) -> Vec<(Square, Square)> {
    let them = after.turn();
    let mut pos = after.clone();
    let mut has_changed = Bitboard::EMPTY;
    let mut taken = Vec::new();
    for mv in line {
        let Ok(m) = resolve_move(&pos, mv.as_ref()) else {
            break;
        };
        if let Some(from) = m.from().filter(|_| pos.turn() != them && m.is_capture()) {
            let on = taken_on(m);
            if !has_changed.contains(from) && !has_changed.contains(on) {
                taken.push((from, on));
            }
        }
        for (from, to) in shifts(m, pos.turn()) {
            has_changed.add(from);
            has_changed.add(to);
        }
        pos.play_unchecked(m);
    }
    taken
}

/// The pieces that the side to move can't take because it is in check. Without a check there are none.
fn out_of_reach(pos: &Chess) -> Bitboard {
    if !pos.is_check() {
        return Bitboard::EMPTY;
    }
    let theirs = pos.board().by_color(pos.turn().other());
    let taken = pos.capture_moves().into_iter().map(taken_on);
    theirs & !taken.collect::<Bitboard>()
}

impl Scene<'_> {
    fn them(&self) -> Bitboard {
        self.after.by_color(self.us.other())
    }

    fn placed(&self, square: Square) -> Option<Placed> {
        let role = self.after.role_at(square)?;
        Some(Placed { role, square })
    }

    /// Whether the piece on `from` would win something by taking the one on `to`. A king counts: it has to move.
    fn threatens(&self, from: Square, to: Square) -> bool {
        self.after.role_at(to) == Some(Role::King)
            || wins(self.after, self.after.occupied(), from, to) > 0
    }

    /// The pieces that are worth a tactic among these squares: not the pawns.
    fn pieces(&self, squares: Bitboard) -> impl Iterator<Item = Placed> + '_ {
        let squares = squares & self.them() & !self.after.pawns();
        squares.into_iter().filter_map(|square| self.placed(square))
    }

    fn hanging(&self, m: Move) -> Option<Tactic> {
        let taken = m.capture().filter(|&role| role != Role::Pawn)?;
        let to = m.to();
        let cover = takers(self.after, to, self.us.other(), self.after.occupied());
        // A king covers nothing that is attacked twice.
        let is_free = cover.is_empty()
            || (cover.without_const(self.after.kings()).is_empty()
                && !takers(self.after, to, self.us, self.after.occupied()).is_empty());
        is_free.then(|| Tactic {
            motif: Motif::HangingPiece,
            by: Placed {
                role: m.promotion().unwrap_or(m.role()),
                square: to,
            },
            targets: vec![Placed {
                role: taken,
                square: to,
            }],
            is_new: true,
        })
    }

    fn fork(&self, m: Move) -> Option<Tactic> {
        let by = self.placed(self.moved)?;
        if !self.out_of_reach.contains(self.moved) && !is_safe(self.after, self.moved) {
            return None;
        }
        let mut targets: Vec<Placed> = self
            .pieces(self.after.attacks_from(self.moved))
            .filter(|target| self.threatens(self.moved, target.square))
            .collect();
        targets.sort_by_key(|target| std::cmp::Reverse(value(target.role)));
        // From where it came it may have attacked the same pieces.
        let was_there = m.from().filter(|_| !m.is_castle()).is_some_and(|from| {
            let mut targets = targets.iter();
            targets.all(|to| wins(self.before, self.before.occupied(), from, to.square) > 0)
        });
        (targets.len() > 1 && !was_there).then_some(Tactic {
            motif: Motif::Fork,
            by,
            targets,
            is_new: true,
        })
    }

    /// Pins: a line piece, one that it attacks, and a better one behind that.
    fn pins(&self, found: &mut Vec<Tactic>) {
        let occupied = self.after.occupied();
        for from in self.after.by_color(self.us) & self.after.sliders() {
            let Some(by) = self.placed(from) else {
                continue;
            };
            for front in self.pieces(self.after.attacks_from(from)) {
                let Some(behind) = self.behind(from, front.square) else {
                    continue;
                };
                // A piece that can't leave can still take the one that holds it. Even so it is lost if it is worth more.
                let holds = behind.role == Role::King && value(front.role) > value(by.role);
                let is_better = value(behind.role) > value(front.role).max(value(by.role));
                let open = occupied.without(front.square);
                if is_better
                    && !self.was_in_line(front.square, behind.square)
                    && (holds || self.out_of_reach.contains(from) || is_safe(self.after, from))
                    && (behind.role == Role::King
                        || wins(self.after, open, from, behind.square) > 0)
                {
                    found.push(Tactic {
                        motif: Motif::Pin,
                        by,
                        targets: vec![front, behind],
                        is_new: true,
                    });
                }
            }
        }
    }

    /// Skewers: a line piece attacks one that leaves, and takes what stood behind it.
    fn skewers(&self, found: &mut Vec<Tactic>) {
        for &(from, on) in &self.taken_later {
            let on_the_way = attacks::between(from, on) & self.after.occupied();
            let front = on_the_way.single_square().and_then(|on| self.placed(on));
            let (Some(by), Some(front), Some(behind)) = (self.placed(from), front, self.placed(on))
            else {
                continue;
            };
            if self.after.sliders().contains(from)
                && self.them().contains(front.square)
                && front.role != Role::Pawn
                && value(front.role) >= value(behind.role)
                && !self.was_in_line(front.square, on)
            {
                found.push(Tactic {
                    motif: Motif::Skewer,
                    by,
                    targets: vec![front, behind],
                    is_new: true,
                });
            }
        }
    }

    /// Pins to the king that the move makes use of: it attacks the piece that can't leave, or goes where only that piece
    /// could take back.
    fn pinned(&self, found: &mut Vec<Tactic>) {
        let (us, them) = (self.us, self.us.other());
        let occupied = self.after.occupied();
        let Some(king) = self.after.king_of(them) else {
            return;
        };
        for from in self.after.by_color(us) & self.after.sliders() {
            let on_the_way = attacks::between(from, king) & occupied;
            let (Some(by), Some(front)) = (self.placed(from), on_the_way.single_square()) else {
                continue;
            };
            let (Some(piece), Some(held)) = (self.after.piece_at(from), self.placed(front)) else {
                continue;
            };
            let is_known = |tactic: &Tactic| {
                tactic.motif == Motif::Pin && tactic.targets.first() == Some(&held)
            };
            if !self.them().contains(front)
                || !attacks::attacks(from, piece, occupied.without(front)).contains(king)
                || found.iter().any(is_known)
            {
                continue;
            }
            if self.attacks_held(from, held) || self.would_take(held, king) {
                found.push(Tactic {
                    motif: Motif::Pin,
                    by,
                    targets: vec![
                        held,
                        Placed {
                            role: Role::King,
                            square: king,
                        },
                    ],
                    is_new: !self.was_in_line(front, king),
                });
            }
        }
    }

    /// Whether the move attacks a piece that the one on `line` holds in place.
    fn attacks_held(&self, line: Square, held: Placed) -> bool {
        held.role != Role::Pawn
            && line != self.moved
            && self.after.attacks_from(self.moved).contains(held.square)
            && self.threatens(self.moved, held.square)
    }

    /// Whether this piece would win something new by taking one of ours, if it were not held in place.
    fn would_take(&self, held: Placed, king: Square) -> bool {
        let could = |board: &Board, to: Square| {
            let Some(role) = board.role_at(to).filter(|&role| role != Role::Pawn) else {
                return false;
            };
            let after_that = board.occupied().without(held.square);
            value(role) > retake(board, to, self.us, after_that, held.role)
        };
        let ours = self.after.attacks_from(held.square) & self.after.by_color(self.us);
        ours.into_iter().any(|to| {
            !attacks::aligned(king, held.square, to)
                && could(self.after, to)
                && (to == self.moved
                    || !self.before.attacks_from(held.square).contains(to)
                    || !could(self.before, to))
                && is_safe(self.after, to)
        })
    }

    /// The piece of the other side that the one on `from` would attack if the one on `front` were gone.
    fn behind(&self, from: Square, front: Square) -> Option<Placed> {
        let occupied = self.after.occupied();
        let seen = self.after.piece_at(from)?;
        let open = attacks::attacks(from, seen, occupied.without(front));
        let more = open & !self.after.attacks_from(from);
        self.pieces(more).next()
    }

    /// Whether a line piece of ours aimed at both of these squares before the move, one behind the other.
    fn was_in_line(&self, front: Square, behind: Square) -> bool {
        let occupied = self.before.occupied();
        let ours = self.before.by_color(self.us) & self.before.sliders();
        ours.into_iter().any(|from| {
            let Some(piece) = self.before.piece_at(from) else {
                return false;
            };
            attacks::attacks(from, piece, occupied).contains(front)
                && attacks::between(from, behind).contains(front)
                && attacks::attacks(from, piece, occupied.without(front)).contains(behind)
        })
    }

    fn discovered(&self, m: Move, found: &mut Vec<Tactic>) {
        let Some(left) = m.from().filter(|_| !m.is_castle()) else {
            return;
        };
        let ours = self.after.by_color(self.us) & self.after.sliders();
        for from in ours.without(self.moved) {
            let Some(by) = self.placed(from) else {
                continue;
            };
            let opened = self.after.attacks_from(from) & !self.before.attacks_from(from);
            let mut targets: Vec<Placed> = self
                .pieces(opened)
                .filter(|target| attacks::between(from, target.square).contains(left))
                .filter(|target| {
                    self.threatens(from, target.square)
                        || self.taken_later.contains(&(from, target.square))
                })
                .collect();
            targets.sort_by_key(|target| std::cmp::Reverse(value(target.role)));
            if !targets.is_empty() {
                found.push(Tactic {
                    motif: Motif::DiscoveredAttack,
                    by,
                    targets,
                    is_new: true,
                });
            }
        }
    }
}

/// The mate that the side which has just moved would give next, if it had none before.
fn mate_threat(before: &Chess, after: &Chess) -> Option<Tactic> {
    if after.is_check() || after.is_game_over() || mate_in_one(before).is_some() {
        return None;
    }
    let passed = after.clone().swap_turn().ok()?;
    let m = mate_in_one(&passed)?;
    let king = after.board().king_of(after.turn())?;
    Some(Tactic {
        motif: Motif::MateThreat,
        by: Placed {
            role: m.role(),
            square: m.from()?,
        },
        targets: vec![Placed {
            role: Role::King,
            square: king,
        }],
        is_new: true,
    })
}

fn mate_in_one(pos: &Chess) -> Option<Move> {
    pos.legal_moves().into_iter().find(|&m| {
        let mut after = pos.clone();
        after.play_unchecked(m);
        after.is_checkmate()
    })
}

/// Whether `mv` (UCI or SAN) would mate if it were the other side's turn. Never if the side to move is in check.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn threatens_mate(fen: &str, mv: &str) -> Result<bool, CoreError> {
    let pos = parse_position(fen)?;
    if pos.is_check() {
        return Ok(false);
    }
    let Ok(mut passed) = pos.swap_turn() else {
        return Ok(false);
    };
    let Ok(m) = resolve_move(&passed, mv) else {
        return Ok(false);
    };
    passed.play_unchecked(m);
    Ok(passed.is_checkmate())
}

/// What `side` can take with on this square. A piece that is pinned to its king only takes along the pin.
fn takers(board: &Board, on: Square, side: Color, occupied: Bitboard) -> Bitboard {
    let all = board.attacks_to(on, side, occupied) & occupied;
    let Some(king) = board.king_of(side) else {
        return all;
    };
    all.into_iter()
        .filter(|&from| !is_pinned(board, king, from, on, side, occupied))
        .collect()
}

/// Whether the piece on `from` would open a line to its king by going to `to`.
fn is_pinned(
    board: &Board,
    king: Square,
    from: Square,
    to: Square,
    side: Color,
    occupied: Bitboard,
) -> bool {
    let open = occupied.without(from);
    let lines = board.by_color(side.other()) & board.sliders() & open.without(to);
    lines.into_iter().any(|line| {
        attacks::between(line, king).contains(from)
            && board
                .piece_at(line)
                .is_some_and(|piece| attacks::attacks(line, piece, open).contains(king))
    })
}

/// What the piece on `from` wins by taking the one on `to`, if both sides go on taking there for as long as that pays
/// off. 0 if it can't take.
fn wins(board: &Board, occupied: Bitboard, from: Square, to: Square) -> i32 {
    let (Some(piece), Some(target)) = (board.piece_at(from), board.role_at(to)) else {
        return 0;
    };
    let us = piece.color;
    if !takers(board, to, us, occupied).contains(from) {
        return 0;
    }
    value(target) - retake(board, to, us.other(), occupied.without(from), piece.role)
}

/// What `side` wins by taking the piece that stands on `to` now, or 0 if it had better not.
fn retake(board: &Board, to: Square, side: Color, occupied: Bitboard, standing: Role) -> i32 {
    let takers = self::takers(board, to, side, occupied);
    let least = takers
        .into_iter()
        .filter_map(|from| Some((from, board.role_at(from)?)))
        .min_by_key(|&(_, role)| value(role));
    let Some((from, role)) = least else {
        return 0;
    };
    let left = occupied.without(from);
    if role == Role::King && !self::takers(board, to, side.other(), left).is_empty() {
        return 0;
    }
    (value(standing) - retake(board, to, side.other(), left, role)).max(0)
}

/// Whether nobody wins anything by taking the piece on this square.
fn is_safe(board: &Board, square: Square) -> bool {
    board.piece_at(square).is_some_and(|piece| {
        let side = piece.color.other();
        retake(board, square, side, board.occupied(), piece.role) == 0
    })
}

/// A piece that is taken in a line of moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken {
    /// What it was, and where it stood when the line began.
    pub piece: Placed,
    /// Where the other piece went to take it. En passant, that is not where the pawn stood.
    pub on: Square,
    /// Whether the side that begins the line took it.
    pub by_first: bool,
}

/// What a line of moves comes to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Followed {
    /// What was taken, in order. A pawn that promotes in the line and is taken after that is the pawn that it was.
    pub taken: Vec<Taken>,
    /// What the pawns became that weren't taken, and whether they were those of the side that begins.
    pub promoted: Vec<(Role, bool)>,
}

/// The part of a line of moves (UCI) before one side gives something up that was not in danger. That is a choice, and
/// nothing that the other side wins by force. `is_first` says whether it is the side that begins the line. The first
/// move doesn't count: it is what the line is about.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn until_a_gift<'a, T: AsRef<str>>(
    fen: &str,
    moves: &'a [T],
    is_first: bool,
) -> Result<&'a [T], CoreError> {
    let mut pos = parse_position(fen)?;
    for (i, mv) in moves.iter().enumerate() {
        let Ok(m) = resolve_move(&pos, mv.as_ref()) else {
            break;
        };
        if i > 0 && i.is_multiple_of(2) == is_first && gives_up(&pos, m) {
            return Ok(&moves[..i]);
        }
        pos.play_unchecked(m);
    }
    Ok(moves)
}

/// Whether the move puts a piece where it is lost for less, though it was safe and there was no check to answer.
fn gives_up(before: &Chess, m: Move) -> bool {
    let Some(from) = m.from().filter(|_| !before.is_check() && !m.is_castle()) else {
        return false;
    };
    let mut after = before.clone();
    after.play_unchecked(m);
    let taken = m.capture().map_or(0, value);
    recapture_worth(&after, m.to()) > taken && is_safe(before.board(), from)
}

/// Where the pieces go that a move moves, from and to. Castling moves two.
fn shifts(m: Move, us: Color) -> Vec<(Square, Square)> {
    match (m, m.castling_side()) {
        (Move::Castle { king, rook }, Some(side)) => {
            vec![(king, side.king_to(us)), (rook, side.rook_to(us))]
        }
        _ => m.from().map(|from| (from, m.to())).into_iter().collect(),
    }
}

/// Where the pieces go that `mv` (UCI or SAN) moves, from and to. Castling moves two.
///
/// # Errors
/// Fails if the FEN is not a legal position, or the move is not legal in it.
pub fn moved(fen: &str, mv: &str) -> Result<Vec<(Square, Square)>, CoreError> {
    let pos = parse_position(fen)?;
    Ok(shifts(resolve_move(&pos, mv)?, pos.turn()))
}

/// What White has more than Black, in pawns.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn material(fen: &str) -> Result<i32, CoreError> {
    let pos = parse_position(fen)?;
    let of = |side: Color| {
        let pieces = pos.board().by_color(side).into_iter();
        let roles = pieces.filter_map(|square| pos.board().role_at(square));
        let worth = roles.filter(|&role| role != Role::King).map(value);
        worth.sum::<i32>()
    };
    Ok(of(Color::White) - of(Color::Black))
}

/// Plays `moves` (UCI) from `fen` and says what was taken. Ends before the first move that is not legal, and leaves out
/// the captures one after another at the end if they would go on: nobody knows yet what comes of them.
///
/// # Errors
/// Fails if the FEN is not a legal position.
pub fn follow(fen: &str, moves: &[impl AsRef<str>]) -> Result<Followed, CoreError> {
    let mut pos = parse_position(fen)?;
    let first = pos.turn();
    let mut so_far = Followed::default();
    // As it was before the captures that come one after another, and whether the last of them settles things.
    let mut quiet = so_far.clone();
    let mut is_settled = true;
    // Where the pieces that have moved came from.
    let mut origins: Vec<(Square, Square)> = Vec::new();
    // Where the pawns stood that have promoted, and whose they are, in the order of `Followed::promoted`.
    let mut promoted: Vec<(Square, bool)> = Vec::new();
    for mv in moves {
        let Ok(m) = resolve_move(&pos, mv.as_ref()) else {
            break;
        };
        let by_first = pos.turn() == first;
        let changes = m.is_capture() || m.is_promotion();
        if !changes {
            quiet.clone_from(&so_far);
        }
        if let Some(role) = m.capture() {
            let on = taken_on(m);
            let gone = origins.iter().position(|&(now, _)| now == on);
            let square = gone.map_or(on, |i| origins.swap_remove(i).1);
            // It is a pawn that promoted on the way, so nothing comes of that.
            let was_pawn = promoted
                .iter()
                .position(|&pawn| pawn == (square, !by_first));
            let role = was_pawn.map_or(role, |i| {
                promoted.remove(i);
                so_far.promoted.remove(i);
                Role::Pawn
            });
            so_far.taken.push(Taken {
                piece: Placed { role, square },
                on: m.to(),
                by_first,
            });
        }
        for (from, to) in shifts(m, pos.turn()) {
            let known = origins.iter().position(|&(now, _)| now == from);
            let origin = known.map_or(from, |i| origins.swap_remove(i).1);
            origins.push((to, origin));
        }
        if let Some(role) = m.promotion() {
            so_far.promoted.push((role, by_first));
            let origin = origins.last().map_or(m.to(), |&(_, origin)| origin);
            promoted.push((origin, by_first));
        }
        pos.play_unchecked(m);
        is_settled = !changes || recapture_worth(&pos, m.to()) == 0;
    }
    Ok(if is_settled { so_far } else { quiet })
}

/// The square that a capture empties. En passant, that is not where the pawn goes.
fn taken_on(m: Move) -> Square {
    match m.from() {
        Some(from) if m.is_en_passant() => Square::from_coords(m.to().file(), from.rank()),
        _ => m.to(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n:c7 -> k:e8 r:a8`, with the motif before it. `line` is the move, perhaps with what follows.
    fn found(fen: &str, line: &str) -> Vec<String> {
        let line: Vec<&str> = line.split(' ').collect();
        let named = |piece: &Placed| format!("{}:{}", piece.role.char(), piece.square);
        let tactics = tactics(fen, &line).unwrap().into_iter().map(|tactic| {
            let targets: Vec<String> = tactic.targets.iter().map(named).collect();
            let (motif, by) = (tactic.motif.as_str(), named(&tactic.by));
            format!("{motif} {by} -> {}", targets.join(" "))
        });
        tactics.collect()
    }

    const NOTHING: [&str; 0] = [];

    // Verifies: FR-REV-21
    #[test]
    fn a_fork_attacks_two_pieces_that_can_be_won() {
        let family = found("r3k3/8/8/1N6/8/8/8/4K3 w - - 0 1", "Nc7+");
        assert_eq!(family, ["fork n:c7 -> k:e8 r:a8"]);
        // The pawn attacks a knight and a bishop.
        let pawn = found("4k3/8/2n1b3/8/3PP3/8/8/4K3 w - - 0 1", "d5");
        assert_eq!(pawn, ["fork p:d5 -> n:c6 b:e6"]);
        // The knight could be taken for nothing.
        let taken = found("r2qk3/8/8/1N6/8/8/8/4K3 w - - 0 1", "Nc7+");
        assert_eq!(taken, NOTHING);
        // Both bishops are protected, so the queen wins neither.
        let guarded = found("4k3/pp4pp/1b4b1/8/8/8/3Q4/4K3 w - - 0 1", "Qd6");
        assert_eq!(guarded, NOTHING);
        // A check from the rook keeps the pawn from taking the knight.
        let checked = found("1r1qk3/1p6/8/4N3/8/8/8/4RK2 w - - 0 1", "Nc6+");
        assert_eq!(checked[0], "fork n:c6 -> q:d8 r:b8");
        // The black king covers the queen's square, so the white one couldn't take back.
        let kings = found("2q5/3Q4/8/7K/8/5k2/8/8 w - - 0 1", "Qg4+");
        assert_eq!(kings, NOTHING);
        let rooks = found("8/1k6/8/r7/8/8/1B1K4/r7 w - - 0 1", "Bc3");
        assert_eq!(rooks, ["fork b:c3 -> r:a1 r:a5"]);
        // The rook attacked both of them before.
        let old = found("6k1/8/8/8/n2R3n/8/8/6K1 w - - 0 1", "Re4");
        assert_eq!(old, NOTHING);
        // Mate ends the game.
        let mate = found("r5rk/5p1p/8/4N3/8/8/8/4K1R1 w - - 0 1", "Nxf7#");
        assert_eq!(mate, NOTHING);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_pin_holds_a_piece_before_a_better_one() {
        let king = found("4k3/8/2n5/8/8/8/8/4KB2 w - - 0 1", "Bb5");
        assert_eq!(king, ["pin b:b5 -> n:c6 k:e8"]);
        let queen = found("k2q4/8/5n2/8/8/8/8/2B1K3 w - - 0 1", "Bg5");
        assert_eq!(queen, ["pin b:g5 -> n:f6 q:d8"]);
        // Two rooks: the one behind is worth no more than the queen that attacks.
        let rook = found("k3r3/8/4n3/8/8/8/8/3QK3 w - - 0 1", "Qe2");
        assert_eq!(rook, NOTHING);
        // It was pinned before.
        let old = found("4k3/8/2n5/1B6/8/8/8/4K3 w - - 0 1", "Kd1");
        assert_eq!(old, NOTHING);
        // The rook could take the one that holds it.
        let even = found("8/8/8/8/4K3/8/3R4/kr6 w - - 0 1", "Rd1");
        assert_eq!(even, NOTHING);
        // Rooks again, with a knight before the one behind.
        let knight = found("8/8/8/6r1/1k1K4/6n1/4R3/8 w - - 0 1", "Rg2");
        assert_eq!(knight, NOTHING);
        // The bishop is pinned itself, so it doesn't attack the queen.
        let bishop = "1k2r3/8/1q6/8/3n4/8/5P2/2B1K3 w - - 0 1";
        assert_eq!(found(bishop, "Be3"), NOTHING);
        let covered = found("4b3/kq6/6K1/8/8/5R2/8/5R2 w - - 0 1", "Rf7");
        assert_eq!(covered, ["pin r:f7 -> q:b7 k:a7"]);
        // The queen attacked the knight before, but not with the king behind it.
        let aims = found("1K6/8/3n1Q2/8/1k6/8/8/8 w - - 0 1", "Qe7+");
        assert_eq!(aims, ["pin q:e7 -> n:d6 k:b4"]);
        // The queen that is taken stood in the same line, but she was not White's.
        let theirs = found("8/8/8/3k4/3b4/8/K7/R2q4 w - - 0 1", "Rxd1");
        let expected = ["hanging_piece r:d1 -> q:d1", "pin r:d1 -> b:d4 k:d5"];
        assert_eq!(theirs, expected);
        // The queen can take the rook, but is lost all the same.
        let lost = found("4k3/8/8/4q3/8/8/3P4/1K5R w - - 0 1", "Re1");
        assert_eq!(lost, ["pin r:e1 -> q:e5 k:e8"]);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_move_can_make_use_of_a_pin() {
        // A pawn attacks the knight that can't leave.
        let attacked = found("4k3/8/2n5/1B6/3P4/8/8/4K3 w - - 0 1", "d5");
        assert_eq!(attacked, ["pin b:b5 -> n:c6 k:e8"]);
        // The pawn on f7 can't take the knight.
        let goes = found("6k1/5p2/7p/8/3B1N2/1B6/8/6K1 w - - 0 1", "Ng6");
        assert_eq!(goes, ["pin b:b3 -> p:f7 k:g8"]);
        let is_new = |fen: &str, mv: &str| tactics(fen, &[mv]).unwrap()[0].is_new;
        assert!(!is_new("4k3/8/2n5/1B6/3P4/8/8/4K3 w - - 0 1", "d5"));
        // Castling and a piece that clears the line make new ones.
        assert!(is_new("3k4/3n4/8/8/8/8/8/R3K3 w Q - 0 1", "O-O-O"));
        assert!(is_new("3k4/3n4/8/8/3N4/8/8/3RK3 w - - 0 1", "Nb3"));
        // The king stood between the rook and the knight.
        assert!(is_new("8/8/8/8/k3K1nR/8/8/8 w - - 0 1", "Kf3"));
        // The king leaves the bishop on b3, which the one on f7 could take.
        let left = found("5R2/5b2/8/8/K7/1B6/8/5k2 w - - 0 1", "Ka5");
        assert_eq!(left, ["pin r:f8 -> b:f7 k:f1"]);
        // The king leaves the rook on b4, which the queen could take.
        let rook = found("8/k7/8/qK6/1R6/8/8/R7 w - - 0 1", "Kc6");
        let expected = ["pin r:a1 -> q:a5 k:a7", "mate_threat r:a1 -> k:a7"];
        assert_eq!(rook, expected);
        // The king opens the way to the knight on c4.
        let knight = found("8/8/8/4b1k1/2N1K1q1/6Q1/8/8 w - - 0 1", "Kxe5");
        let expected = ["hanging_piece k:e5 -> b:e5", "pin q:g3 -> q:g4 k:g5"];
        assert_eq!(knight, expected);
        // Each is said once, and a fork of the same piece is something else.
        let once = found("8/8/8/1RK1n1k1/8/8/8/8 w - - 0 1", "Kd6");
        let expected = ["pin r:b5 -> n:e5 k:g5", "discovered_attack r:b5 -> n:e5"];
        assert_eq!(once, expected);
        let fork = found("8/8/R7/K7/b1b5/8/k7/8 w - - 0 1", "Kb4");
        let expected = [
            "fork k:b4 -> b:a4 b:c4",
            "pin r:a6 -> b:a4 k:a2",
            "discovered_attack r:a6 -> b:a4",
        ];
        assert_eq!(fork, expected);
        // Without the bishop on b3, the pawn could take the knight.
        let nothing = found("6k1/5p2/7p/8/3B1N2/8/8/6K1 w - - 0 1", "Ng6");
        assert_eq!(nothing, NOTHING);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_pin_that_the_move_does_not_use_does_not_count() {
        // The queen holds nothing of her own side.
        let own = found("8/8/1kr2q2/8/8/1N6/8/1K6 w - - 0 1", "Nd4");
        assert_eq!(own, NOTHING);
        // Nor does the rook hold its own king, or the bishop a knight in a file.
        let king = found("8/R7/2R5/8/8/2K5/8/2k5 w - - 0 1", "Ra3");
        assert_eq!(king, NOTHING);
        let file = found("3k4/8/3n4/1K1B4/8/8/8/8 w - - 0 1", "Kc5");
        assert_eq!(file, NOTHING);
        // The rook on b8 can take the queen that aims at it.
        let queen = found("1r2k3/8/8/8/8/8/Q6K/8 w - - 0 1", "Qa8");
        assert_eq!(queen, NOTHING);
        // The rook on c3 can still go along the file, and take there.
        let along = found("8/8/8/2R5/1K6/2r5/2k5/8 w - - 0 1", "Rc4");
        assert_eq!(along, NOTHING);
        // The bishops would have taken the same pieces before.
        let knight = found("8/8/8/1Q1N3K/2b5/3k4/8/8 w - - 0 1", "Kg5");
        assert_eq!(knight, NOTHING);
        let bishop = found("6k1/1K4b1/8/8/8/8/1B6/6Q1 w - - 0 1", "Qg4");
        assert_eq!(bishop, NOTHING);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_skewer_wins_what_stands_behind() {
        let king = "7r/8/8/4k3/8/8/8/2B1K3 w - - 0 1";
        let rook = found(king, "Bb2+ Kd5 Bxh8");
        assert_eq!(rook, ["skewer b:b2 -> k:e5 r:h8"]);
        let queen = found("k3r3/8/8/8/4q3/8/8/3K1RR1 w - - 0 1", "Re1 Qb7 Rxe8+");
        assert_eq!(queen, ["skewer r:e1 -> q:e4 r:e8"]);
        // Whether it wins anything is for the line to say: here the queen can take the bishop.
        let guarded = "6kr/8/8/4q3/8/8/8/K1B5 w - - 0 1";
        assert_eq!(found(guarded, "Bb2 Qxb2+ Kxb2 Rh2+"), NOTHING);
        let falls = found(guarded, "Bb2 Qb8 Bxh8");
        assert_eq!(falls, ["skewer b:b2 -> q:e5 r:h8"]);
        // A pawn can stand behind a king.
        let pawn = found("8/6p1/5k2/8/7K/4B3/8/8 w - - 0 1", "Bd4+ Kf7 Bxg7");
        assert_eq!(pawn, ["skewer b:d4 -> k:f6 p:g7"]);
        // The rook gets away.
        assert_eq!(found(king, "Bb2+ Kd6 Kd2 Rh2+ Kc3"), NOTHING);
        // The rook aimed at both knights before.
        let old = "8/8/5K2/7k/3R4/8/3n4/3n4 w - - 0 1";
        assert_eq!(found(old, "Ke7 Nf3 Rxd1"), NOTHING);
        // The rook that was attacked is what falls in the end, and not the pawn behind it.
        let front = "8/8/6P1/8/8/6r1/1R6/K6k w - - 0 1";
        assert_eq!(found(front, "Rg2 Rxg6 Rxg6"), NOTHING);
        // It is the other side that takes.
        let theirs = "8/2P5/8/4k3/5b2/5K2/8/8 w - - 0 1";
        assert_eq!(found(theirs, "Ke2 Kd4 Kf1 Bxc7"), NOTHING);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_discovered_attack_clears_a_line() {
        let queen = found("3q2k1/8/8/8/3N4/8/8/3RK3 w - - 0 1", "Nb3");
        assert_eq!(queen, ["discovered_attack r:d1 -> q:d8"]);
        let check = found("4k3/8/8/8/4N3/8/8/4RK2 w - - 0 1", "Nc3+");
        assert_eq!(check, ["discovered_attack r:e1 -> k:e8"]);
        // The rook on d8 is protected, and one for the other wins nothing.
        let guarded = found("3r2k1/4b3/8/8/3N4/8/8/3RK3 w - - 0 1", "Nb3");
        assert_eq!(guarded, NOTHING);
        // So is the bishop on b7, but the line goes on to take it.
        let bishops = "6k1/1bq5/8/8/8/5N2/6B1/6K1 w - - 0 1";
        assert_eq!(found(bishops, "Ng5 Qc3 Kh2"), NOTHING);
        let taken = found(bishops, "Ng5 Qg7 Bxb7");
        assert_eq!(taken, ["discovered_attack b:g2 -> b:b7"]);
        // A king who leaves opens the line of the other side, or none at all.
        let theirs = found("8/8/3r4/8/3K4/8/8/3k4 w - - 0 1", "Ke3");
        assert_eq!(theirs, NOTHING);
        let none = found("R7/8/2K5/8/8/5k2/8/8 w - - 0 1", "Kc5");
        assert_eq!(none, NOTHING);
        // It has moved, so it is not what the move attacked.
        assert_eq!(found(bishops, "Ng5 Ba8 Bxa8"), NOTHING);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_hanging_piece_has_no_protection() {
        let knight = found("4k3/8/8/3n4/8/8/8/3QK3 w - - 0 1", "Qxd5");
        assert_eq!(knight, ["hanging_piece q:d5 -> n:d5"]);
        let guarded = found("4k3/8/2p5/3n4/8/8/8/3QK3 w - - 0 1", "Qxd5");
        assert_eq!(guarded, NOTHING);
        // A pawn is no piece.
        let pawn = found("4k3/8/8/3p4/8/8/8/3QK3 w - - 0 1", "Qxd5");
        assert_eq!(pawn, NOTHING);
        // The king can't protect it, because the rook would take him.
        let king = found("8/4k3/3n4/8/8/8/3Q4/3RK3 w - - 0 1", "Qxd6+");
        assert_eq!(king, ["hanging_piece q:d6 -> n:d6"]);
        // Here he can.
        let covered = found("8/1K6/8/8/3k4/4r3/5B2/8 w - - 0 1", "Bxe3+");
        assert_eq!(covered, NOTHING);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_mate_threat_is_new_and_quiet() {
        let queen = found("6k1/5ppp/8/8/8/8/5PPP/3Q2K1 w - - 0 1", "h3");
        assert_eq!(queen, NOTHING, "it was there before");
        let new = found("6k1/5ppp/8/8/8/8/4QPPP/6K1 w - - 0 1", "Qd2");
        assert_eq!(new, NOTHING, "the king has no way out before either");
        let bishop = found("r5k1/5p1p/8/8/8/2B5/3Q1PPP/6K1 w - - 0 1", "Qh6");
        assert_eq!(bishop, ["mate_threat q:h6 -> k:g8"]);
        let stalemate = found("5Q2/8/8/8/8/8/7k/5K2 w - - 0 1", "Qf3");
        assert_eq!(stalemate, NOTHING);
        let threat = "6k1/5ppp/8/8/8/8/5PPP/3RR1K1 b - - 0 1";
        // There are two ways to mate, and each of them counts.
        for mv in ["d1d8", "e1e8"] {
            assert!(threatens_mate(threat, mv).unwrap(), "{mv}");
        }
        assert!(!threatens_mate(threat, "d1d7").unwrap());
        // It is no move at all.
        assert!(!threatens_mate(threat, "d1a4").unwrap());
        // In check there is nothing to threaten.
        assert!(!threatens_mate("4k3/8/8/8/8/8/4R3/4K3 b - - 0 1", "e2e7").unwrap());
    }

    #[test]
    fn a_line_says_what_was_taken_and_from_where() {
        let taken = |fen: &str, moves: &[&str]| -> Vec<String> {
            let line = follow(fen, moves).unwrap();
            let named = |taken: &Taken| {
                let sign = if taken.by_first { '+' } else { '-' };
                format!("{sign}{}{}", taken.piece.role.char(), taken.piece.square)
            };
            line.taken.iter().map(named).collect()
        };
        let fen = "4k3/8/2p5/3n4/8/8/3P4/3QK3 w - - 0 1";
        assert_eq!(taken(fen, &["d1a4", "d5b6", "a4b3", "b6c4"]), NOTHING);
        // The knight stood on d5 when the line began.
        assert_eq!(
            taken(fen, &["d1a4", "d5b6", "a4b3", "e8e7", "b3b6"]),
            ["+nd5"]
        );
        // Nobody knows yet whether the queen is taken back.
        assert_eq!(taken(fen, &["d1f3", "e8e7", "f3d5"]), NOTHING);
        assert_eq!(
            taken(fen, &["d1f3", "e8e7", "f3d5", "c6d5"]),
            ["+nd5", "-qd1"]
        );
        // The knight takes back, and could be taken itself. So nothing is known about the pawn either.
        let open = "3r2k1/8/8/4p3/3P4/5N2/8/6K1 b - - 0 1";
        assert_eq!(taken(open, &["e5d4"]), ["+pd4"]);
        assert_eq!(taken(open, &["e5d4", "f3d4"]), NOTHING);
        assert_eq!(taken(open, &["e5d4", "f3d4", "g8h8"]), ["+pd4", "-pe5"]);
        // En passant, the pawn goes behind the one that it takes.
        let passing = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1";
        let line = follow(passing, &["e5d6"]).unwrap();
        assert_eq!(line.taken[0].piece.square, Square::D5);
        assert_eq!(line.taken[0].on, Square::D6);
        // The rook stood on h1 before it castled.
        let castled = "4k3/r7/8/8/8/8/7P/4K2R w K - 0 1";
        assert_eq!(
            taken(castled, &["e1g1", "a7f7", "h2h3", "f7f1", "g1f1"]),
            ["-rh1", "+ra7"]
        );
        // An illegal move ends it.
        assert_eq!(taken(fen, &["d1d5", "a1a8"]), NOTHING);
        let promoted = follow("4k3/P7/8/8/8/8/8/4K3 w - - 0 1", &["a7a8q"]).unwrap();
        assert_eq!(promoted.promoted, [(Role::Queen, true)]);
        // The new queen is taken at once. That costs a pawn.
        let fen = "4k3/P6r/8/8/8/8/8/4K3 w - - 0 1";
        let line = [
            "a7a8q", "e8e7", "e1e2", "h7h8", "a8a1", "h8a8", "e2e3", "a8a1",
        ];
        let taken = follow(fen, &line).unwrap();
        let pawn = Placed {
            role: Role::Pawn,
            square: Square::A7,
        };
        assert_eq!(taken.taken[0].piece, pawn);
        assert_eq!(taken.promoted, []);
    }

    #[test]
    fn a_gift_ends_what_a_line_wins_by_force() {
        // The knight goes where a pawn takes it.
        let fen = "4k3/2p4p/8/8/8/2N5/7P/4K3 b - - 0 1";
        let line = ["h7h5", "c3b5", "h5h4", "b5d6", "c7d6"];
        assert_eq!(until_a_gift(fen, &line, false).unwrap(), &line[..3]);
        assert_eq!(until_a_gift(fen, &line, true).unwrap(), line);
        // It was in danger already.
        let attacked = "4k3/2p4p/8/1p6/8/2N5/7P/4K3 b - - 0 1";
        let line = ["b5b4", "c3d5", "h7h5", "d5c7"];
        assert_eq!(until_a_gift(attacked, &line, false).unwrap(), line);
        let desperate = ["b5b4", "c3b5", "h7h5", "b5d6", "c7d6"];
        assert_eq!(
            until_a_gift(attacked, &desperate, false).unwrap(),
            &desperate[..3]
        );
        let taken = ["b5b4", "c3b5", "b4b3", "b5c7"];
        assert_eq!(until_a_gift(attacked, &taken, false).unwrap(), taken);
        // The king attacks the pawn, so it is lost anyway.
        let pawn = "8/8/8/8/k2p4/3K4/8/8 w - - 0 1";
        let line = ["d3c4", "d4d3"];
        assert_eq!(until_a_gift(pawn, &line, false).unwrap(), line);
        // There is a check to answer, and the first move is what the line is about.
        let check = "4k3/7p/8/8/7b/8/3N4/4K1R1 w - - 0 1";
        assert_eq!(
            until_a_gift(check, &["g1g3", "h4g3"], true).unwrap().len(),
            2
        );
        let later = "8/P1K5/8/8/8/1b3k2/8/8 w - - 0 1";
        let line = ["a7a8b", "b3d5"];
        assert_eq!(until_a_gift(later, &line, false).unwrap(), line);
        let first = "4k3/2p5/8/1N6/8/8/8/4K3 w - - 0 1";
        assert_eq!(
            until_a_gift(first, &["b5d6", "c7d6"], true).unwrap().len(),
            2
        );
    }

    #[test]
    fn castling_moves_two_pieces() {
        let fen = "4k3/8/8/8/8/8/8/4K2R w K - 0 1";
        assert_eq!(moved(fen, "e1e2").unwrap(), [(Square::E1, Square::E2)]);
        assert_eq!(
            moved(fen, "e1g1").unwrap(),
            [(Square::E1, Square::G1), (Square::H1, Square::F1)]
        );
    }

    #[test]
    fn material_is_counted_for_white() {
        assert_eq!(material("4k3/8/8/8/8/8/P7/R3K3 w - - 0 1").unwrap(), 6);
        assert_eq!(material("q3k3/8/8/8/8/8/8/R3K3 b - - 0 1").unwrap(), -4);
        assert!(material("nonsense").is_err());
    }

    #[test]
    fn motifs_keep_their_names() {
        for motif in Motif::ALL {
            assert_eq!(Motif::from_name(motif.as_str()), Some(motif));
        }
        assert_eq!(Motif::from_name("zwischenzug"), None);
    }
}
