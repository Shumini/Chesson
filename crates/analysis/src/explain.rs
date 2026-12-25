//! What was wrong with a move, and which tactics the players found, missed and allowed (FR-REV-07, FR-REV-21).
//!
//! An explanation says only what the engine's lines and the tactics in them show. `docs/spec/tactics.md` has the rules.

use chesson_core::{
    CoreError, Followed, GameStatus, Motif, ParsedGame, Placed, Tactic, Taken, exchange, follow,
    material, material_won_in_the_end, moved, play,
    shakmaty::{Role, Square},
    tactics, threatens_mate, until_a_gift, value,
};
use serde::Serialize;

use crate::{GameReview, Label, ReviewedPosition, puzzle::puzzles};

/// What a line of the engine wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gain {
    /// A piece, perhaps for a pawn or with one.
    Piece {
        /// What it is.
        role: Role,
        /// Where it stands when the line begins. `None` if a tactic says it, or if other pieces of the same worth are
        /// traded, so that nobody can say which one is lost.
        square: Option<Square>,
    },
    /// A piece for another one that is worth less, such as a rook for a knight.
    Trade {
        /// The better piece.
        won: Role,
        /// What is given for it.
        lost: Role,
    },
    /// So many pawns.
    Pawns(u32),
    /// A pawn promotes.
    Promotion,
    /// Only what the other side has just won.
    Back,
    /// Something else, such as two rooks for a queen.
    Material,
}

/// Why a move was an Inaccuracy, a Mistake or a Blunder. The moves are in UCI notation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Explanation {
    /// The other side can mate.
    AllowsMate {
        /// In so many moves.
        moves: u32,
        /// How it begins.
        reply: String,
        /// The same move threatened to mate before, and nothing was done about it.
        was_threatened: bool,
    },
    /// The player could have mated in so many moves.
    MissesMate {
        /// In so many moves.
        moves: u32,
    },
    /// The game is drawn, because the other side has no move.
    Stalemates,
    /// The answer of the other side wins something.
    Allows {
        /// The answer.
        reply: String,
        /// What it brings about, if that is how it wins.
        tactic: Option<Tactic>,
        /// What it wins.
        gain: Gain,
    },
    /// The best move would have won something.
    Misses {
        /// What it brings about, if that is how it wins.
        tactic: Option<Tactic>,
        /// What it wins.
        gain: Gain,
    },
    /// The engine's lines show nothing that is won or lost, only that the player stands worse.
    Weakens {
        /// How the player stood before the move.
        was: Standing,
        /// How they stand after it, which may still be the same in words.
        is: Standing,
        /// The answer of the other side. `None` if the game is over.
        reply: Option<String>,
    },
}

impl Explanation {
    /// What the better move is an example of, by the names that Lichess gives the themes of its puzzles. Nothing if this
    /// is about the answer of the other side.
    pub fn themes(&self) -> Vec<String> {
        let (tactic, gain) = match self {
            Self::MissesMate { moves } => {
                // Lichess has no name for longer ones.
                let length = (1..=5).contains(moves).then(|| format!("mateIn{moves}"));
                return std::iter::once("mate".to_owned()).chain(length).collect();
            }
            Self::Misses { tactic, gain } => (tactic, gain),
            _ => return Vec::new(),
        };
        let motif = tactic.as_ref().and_then(|tactic| match tactic.motif {
            Motif::Fork => Some("fork"),
            Motif::Pin => Some("pin"),
            Motif::Skewer => Some("skewer"),
            Motif::DiscoveredAttack => Some("discoveredAttack"),
            Motif::HangingPiece => Some("hangingPiece"),
            Motif::MateThreat => None,
        });
        let promotes = matches!(gain, Gain::Promotion).then_some("promotion");
        motif
            .into_iter()
            .chain(promotes)
            .map(str::to_owned)
            .collect()
    }
}

/// How a player stands, in the words that players use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Standing {
    /// About three pawns behind, or more.
    Losing,
    /// Behind by less.
    Worse,
    /// Neither side has much.
    Equal,
    /// Ahead by less than three pawns.
    Better,
    /// About three pawns ahead, or more.
    Winning,
}

impl Standing {
    /// By the player's chance to win, 0 to 100.
    fn of(win: f64) -> Self {
        match win {
            _ if win >= 75.0 => Self::Winning,
            _ if win >= 57.0 => Self::Better,
            _ if win > 43.0 => Self::Equal,
            _ if win > 25.0 => Self::Worse,
            _ => Self::Losing,
        }
    }
}

/// What became of a tactic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// The player played it.
    Found,
    /// The player could have, and played something worse.
    Missed,
    /// The player's move let the other side play it.
    Allowed,
}

impl Outcome {
    /// The name it is stored under.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Found => "found",
            Self::Missed => "missed",
            Self::Allowed => "allowed",
        }
    }
}

/// A tactic in a game, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotifRecord {
    /// The tactic.
    pub tactic: Tactic,
    /// What the player whose move this was made of it.
    pub outcome: Outcome,
}

/// What there is to say about a move beyond its label.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Insight {
    /// What was wrong with it. `None` for a move that is no Inaccuracy, Mistake or Blunder.
    pub explanation: Option<Explanation>,
    /// The tactics in it.
    pub motifs: Vec<MotifRecord>,
    /// The position before it, if the player can be asked to find the better move there (FR-TAC-05).
    pub puzzle: Option<String>,
}

/// So many half-moves back, what was taken still belongs to the same exchange.
const RECENT: usize = 4;

/// What a move must have cost in hundredths of a pawn, for each pawn that an explanation says it cost. A line can win a
/// piece without the engine thinking much of it, because the other side gets something else for it. Then the piece is
/// not the reason.
const LEAST_COST: f64 = 35.0;

/// Looks at every move of a reviewed game. The first entry is that of the start position and empty, so that the others
/// have the numbers of their half-moves.
///
/// # Errors
/// Fails if a move of the game is not legal, which never happens in a game that was read.
pub fn insights(game: &ParsedGame, review: &GameReview) -> Result<Vec<Insight>, CoreError> {
    let fens = game.fens();
    let mut insights = vec![Insight::default(); review.positions.len()];
    let balances = fens
        .iter()
        .map(|fen| material(fen))
        .collect::<Result<Vec<i32>, _>>()?;
    // Where each half-move took something, and what that was worth.
    let mut took: Vec<(Square, i32)> = Vec::new();
    for (from, pair) in review.positions.windows(2).enumerate() {
        let (Some(move_), Some(fen), Some(after)) =
            (game.moves.get(from), fens.get(from), fens.get(from + 1))
        else {
            break;
        };
        let turn = Turn {
            fen,
            after,
            uci: &move_.uci,
            is_white: from.is_multiple_of(2) == review.is_white_first,
            before: &pair[0],
            then: &pair[1],
            took: took.last().copied(),
            won_by_white: balances[from] - balances[lately(from, &took)],
        };
        insights[from + 1] = turn.insight()?;
        let captures = exchange(fen, &move_.uci)?;
        took.push((captures.to, captures.taken));
    }
    for (insight, puzzle) in insights.iter_mut().zip(puzzles(game, &fens, review)) {
        insight.puzzle = puzzle;
    }
    Ok(insights)
}

/// The half-move from which on it counts as recent what was won before `now`. It is not in the middle of a trade, or what
/// was only taken back would seem to be won.
fn lately(now: usize, took: &[(Square, i32)]) -> usize {
    let mut from = now.saturating_sub(RECENT);
    while let (Some(before), Some(next)) = (from.checked_sub(1), took.get(from)) {
        // Whoever goes where the other side has just gone takes back.
        let is_taken_back = took[before].0 == next.0 && took[before].1 > 0;
        if !is_taken_back {
            break;
        }
        from = before;
    }
    from
}

/// A move of the game with the positions around it.
struct Turn<'a> {
    fen: &'a str,
    after: &'a str,
    uci: &'a str,
    is_white: bool,
    before: &'a ReviewedPosition,
    then: &'a ReviewedPosition,
    /// Where the other side has just moved, and the worth of what it took there.
    took: Option<(Square, i32)>,
    /// What White has won lately, in pawns.
    won_by_white: i32,
}

/// Something that a line of the engine wins for one side, and how.
struct Win {
    tactics: Vec<Tactic>,
    gain: Gain,
    /// In pawns.
    amount: i32,
}

impl Win {
    /// This win if its side is ahead by so much when the whole line is over, gifts and all, or `None` if it isn't ahead.
    /// What comes back later was not won.
    fn kept(mut self, left: i32) -> Option<Self> {
        if left <= 0 {
            return None;
        }
        self.gain = match self.gain {
            Gain::Pawns(pawns) => Gain::Pawns(pawns.min(left.unsigned_abs())),
            Gain::Back => Gain::Back,
            // Less than two thirds of it is something else.
            _ if 3 * left < 2 * self.amount => Gain::Material,
            gain => gain,
        };
        self.amount = self.amount.min(left);
        Some(self)
    }
}

impl Turn<'_> {
    fn insight(&self) -> Result<Insight, CoreError> {
        let Some(label) = self.then.played.as_ref().map(|played| played.label) else {
            return Ok(Insight::default());
        };
        if label < Label::Inaccuracy {
            let found = tactics(self.fen, &self.played())?.into_iter();
            let found = found.filter(|tactic| !self.takes_back(tactic));
            return Ok(Insight {
                explanation: None,
                motifs: with_outcome(found, Outcome::Found),
                ..Insight::default()
            });
        }
        let missed = self.missed()?;
        let allowed = self.allowed()?;
        let mut motifs = self.quiet_mates()?;
        for (win, outcome) in [(&missed, Outcome::Missed), (&allowed, Outcome::Allowed)] {
            let tactics = win.iter().flat_map(|win| win.tactics.iter().cloned());
            for record in with_outcome(tactics, outcome) {
                if !motifs.contains(&record) {
                    motifs.push(record);
                }
            }
        }
        Ok(Insight {
            explanation: Some(self.explain(missed, allowed)?),
            motifs,
            ..Insight::default()
        })
    }

    /// Whether it only takes a piece that has just taken one of the same worth.
    fn takes_back(&self, tactic: &Tactic) -> bool {
        tactic.motif == Motif::HangingPiece
            && self.took.is_some_and(|(on, worth)| {
                tactic.by.square == on
                    && tactic
                        .targets
                        .iter()
                        .all(|piece| value(piece.role) <= worth)
            })
    }

    /// The threats to mate with which the engine mates by force: they take nothing, so no exchange shows them.
    fn quiet_mates(&self) -> Result<Vec<MotifRecord>, CoreError> {
        let threat = |fen: &str, line: &[String], outcome| {
            let threats = tactics(fen, line)?.into_iter();
            let threats = threats.filter(|tactic| tactic.motif == Motif::MateThreat);
            Ok(with_outcome(threats, outcome))
        };
        let (was, is) = (self.before.found.score, self.then.found.score);
        let mut found = Vec::new();
        if was.mates_in(self.is_white).is_some() && is.mates_in(self.is_white).is_none() {
            found.extend(threat(self.fen, self.best(), Outcome::Missed)?);
        }
        if is.mates_in(!self.is_white).is_some() {
            found.extend(threat(self.after, self.answer(), Outcome::Allowed)?);
        }
        Ok(found)
    }

    /// The engine's best line instead of the move.
    fn best(&self) -> &[String] {
        let line = self.before.found.lines.first();
        line.map_or(&[], |line| &line.moves)
    }

    /// The engine's best line after the move.
    fn answer(&self) -> &[String] {
        let line = self.then.found.lines.first();
        line.map_or(&[], |line| &line.moves)
    }

    /// The move and the engine's best line after it.
    fn played(&self) -> Vec<&str> {
        let answer = self.answer().iter().map(String::as_str);
        std::iter::once(self.uci).chain(answer).collect()
    }

    /// What the exchanges of both lines come to for the player: with the best move, and with the one that was played.
    /// `gives` says whose gifts end them, the player's or those of the other side.
    fn tallies(&self, gives: bool) -> Result<[Tally; 2], CoreError> {
        let best: Vec<&str> = self.best().iter().map(String::as_str).collect();
        let played = self.played();
        let tally = |line: &[&str]| -> Result<Tally, CoreError> {
            let line = until_a_gift(self.fen, line, gives)?;
            Ok(Tally::of(follow(self.fen, line)?))
        };
        Ok([tally(&best)?, tally(&played)?])
    }

    /// What the best move would have won, if the one that was played doesn't win as much.
    fn missed(&self) -> Result<Option<Win>, CoreError> {
        let [best, played] = self.tallies(false)?;
        if best.amount() <= played.amount().max(0) {
            return Ok(None);
        }
        let tactics = tactics(self.fen, self.best())?
            .into_iter()
            .filter(|tactic| !self.takes_back(tactic));
        let win = best
            .without(&played)
            .win(tactics.collect(), |square| square);
        let left = material_won_in_the_end(self.fen, self.best())?;
        let win = win.and_then(|win| self.checked(win, self.is_white));
        Ok(win.and_then(|win| win.kept(left)))
    }

    /// What the other side wins now, if the best move loses less.
    fn allowed(&self) -> Result<Option<Win>, CoreError> {
        let [best, played] = self.tallies(true)?;
        if played.amount() >= best.amount().min(0) {
            return Ok(None);
        }
        // The line begins before the move, where the piece that made it stood elsewhere.
        let moved = moved(self.fen, self.uci)?;
        let now = |origin: Square| {
            let shift = moved.iter().find(|&&(from, _)| from == origin);
            shift.map_or(origin, |&(_, to)| to)
        };
        let tactics = tactics(self.after, self.answer())?;
        let win = played.without(&best).for_the_other_side().win(tactics, now);
        let left = -material_won_in_the_end(self.fen, &self.played())?;
        let win = win.and_then(|win| self.checked(win, !self.is_white));
        Ok(win.and_then(|win| win.kept(left)))
    }

    /// A win that explains what the move cost, or `None`. `for_white` says who wins it.
    fn checked(&self, mut win: Win, for_white: bool) -> Option<Win> {
        let [was, is] = [self.before, self.then].map(|position| position.found.score);
        // Whose turn it is only matters after mate, and no mistake gives that.
        let cost = was.to_cp(self.is_white) - is.to_cp(self.is_white);
        let cost = if self.is_white { cost } else { -cost };
        if cost < LEAST_COST * f64::from(win.amount) {
            return None;
        }
        let lately = if for_white {
            self.won_by_white
        } else {
            -self.won_by_white
        };
        let is_free = win.tactics.first().map(|tactic| tactic.motif) == Some(Motif::HangingPiece);
        if lately <= -win.amount && !is_free {
            win.gain = Gain::Back;
        }
        Some(win)
    }

    fn explain(&self, missed: Option<Win>, allowed: Option<Win>) -> Result<Explanation, CoreError> {
        if play(self.fen, self.uci)?.status == GameStatus::Stalemate {
            return Ok(Explanation::Stalemates);
        }
        let (was, is) = (self.before.found.score, self.then.found.score);
        if let (Some(moves), Some(reply)) = (is.mates_in(!self.is_white), self.answer().first()) {
            return Ok(Explanation::AllowsMate {
                moves,
                reply: reply.clone(),
                was_threatened: moves == 1 && threatens_mate(self.fen, reply)?,
            });
        }
        // A move that keeps the mate as near as it was costs nothing, so after this one it takes longer or is gone.
        if let Some(moves) = was.mates_in(self.is_white) {
            return Ok(Explanation::MissesMate { moves });
        }
        let amount = |win: &Option<Win>| win.as_ref().map_or(0, |win| win.amount);
        // What now happens says more than what didn't, if both are worth the same.
        if amount(&missed) > amount(&allowed)
            && let Some(Win { tactics, gain, .. }) = missed
        {
            let tactic = tactics.into_iter().next();
            return Ok(Explanation::Misses { tactic, gain });
        }
        if let (Some(Win { tactics, gain, .. }), Some(reply)) = (allowed, self.answer().first()) {
            return Ok(Explanation::Allows {
                reply: reply.clone(),
                tactic: tactics.into_iter().next(),
                gain,
            });
        }
        let win = |position: &ReviewedPosition| {
            if self.is_white {
                position.white_win
            } else {
                100.0 - position.white_win
            }
        };
        Ok(Explanation::Weakens {
            was: Standing::of(win(self.before)),
            is: Standing::of(win(self.then)),
            reply: self.answer().first().cloned(),
        })
    }
}

fn with_outcome(tactics: impl Iterator<Item = Tactic>, outcome: Outcome) -> Vec<MotifRecord> {
    tactics
        .map(|tactic| MotifRecord { tactic, outcome })
        .collect()
}

/// What both sides take in a line, without what is only traded.
#[derive(Debug, Default)]
struct Tally {
    won: Vec<Placed>,
    lost: Vec<Placed>,
    promoted: Vec<Role>,
    promoted_against: Vec<Role>,
    /// What the pieces were worth that both sides lost.
    traded: Vec<i32>,
}

impl Tally {
    /// For the side that begins the line.
    fn of(line: Followed) -> Self {
        let mut tally = Self::default();
        for Taken {
            piece, by_first, ..
        } in without_retaken(line.taken)
        {
            let (ours, theirs) = if by_first {
                (&mut tally.won, &mut tally.lost)
            } else {
                (&mut tally.lost, &mut tally.won)
            };
            // A piece for one of the same worth is a trade.
            let traded = theirs
                .iter()
                .position(|other| value(other.role) == value(piece.role));
            match traded {
                Some(i) => tally.traded.push(value(theirs.remove(i).role)),
                None => ours.push(piece),
            }
        }
        for (role, by_first) in line.promoted {
            if by_first {
                tally.promoted.push(role);
            } else {
                tally.promoted_against.push(role);
            }
        }
        tally
    }

    /// What this line comes to beyond what the other one does: a piece that falls in both is not what sets them apart.
    fn without(mut self, other: &Self) -> Self {
        fn less<T: PartialEq + Copy>(pieces: &mut Vec<T>, others: &[T]) {
            for other in others {
                if let Some(i) = pieces.iter().position(|piece| piece == other) {
                    pieces.remove(i);
                }
            }
        }
        less(&mut self.won, &other.won);
        less(&mut self.lost, &other.lost);
        less(&mut self.promoted, &other.promoted);
        less(&mut self.promoted_against, &other.promoted_against);
        self
    }

    fn for_the_other_side(self) -> Self {
        Self {
            won: self.lost,
            lost: self.won,
            promoted: self.promoted_against,
            promoted_against: self.promoted,
            traded: self.traded,
        }
    }

    /// In pawns.
    fn amount(&self) -> i32 {
        let worth = |pieces: &[Placed]| pieces.iter().map(|piece| value(piece.role)).sum::<i32>();
        let more = |roles: &[Role]| {
            roles
                .iter()
                .map(|&role| value(role) - value(Role::Pawn))
                .sum::<i32>()
        };
        worth(&self.won) - worth(&self.lost) + more(&self.promoted) - more(&self.promoted_against)
    }

    /// What this side wins, with those of the tactics that win it. `now` says where a piece that stood on this square when
    /// the line began stands when the tactics come about.
    fn win(self, tactics: Vec<Tactic>, now: impl Fn(Square) -> Square) -> Option<Win> {
        let gain = self.gain()?;
        let falls = |target: &&Placed| {
            let mut won = self.won.iter();
            won.any(|piece| now(piece.square) == target.square)
        };
        let falling = |tactic: &Tactic| {
            let fallen = tactic.targets.iter().filter(falls);
            fallen
                .map(|target| target.role)
                .max_by_key(|&role| value(role))
        };
        let mut paying: Vec<(Option<Role>, Tactic)> = tactics
            .into_iter()
            .map(|tactic| (falling(&tactic), tactic))
            .filter(|(role, tactic)| match tactic.motif {
                // The other side has to answer the threat, and what it leaves falls.
                Motif::MateThreat => true,
                // A piece that takes something else on its last square was not left there by mistake.
                Motif::HangingPiece => role.is_some() && matches!(gain, Gain::Piece { .. }),
                _ => role.is_some(),
            })
            .collect();
        // What is taken at once needs no other reason. Then the one that wins the most.
        paying.sort_by_key(|(role, tactic)| {
            let worth = role.map_or(0, value);
            (tactic.motif != Motif::HangingPiece, -worth, tactic.motif)
        });
        // If the tactic wins one piece and the line another one later, the tactic's is the one to name.
        let gain = match (gain, paying.first()) {
            (Gain::Piece { .. }, Some(&(Some(role), _))) => Gain::Piece { role, square: None },
            (Gain::Piece { role, square }, _) => Gain::Piece {
                role,
                square: square.map(now),
            },
            _ => gain,
        };
        Some(Win {
            amount: self.amount(),
            tactics: paying.into_iter().map(|(_, tactic)| tactic).collect(),
            gain,
        })
    }

    /// A piece that is won, with its square if there is only one that can be meant.
    fn piece(&self, role: Role) -> Gain {
        let mut alike = (self.won.iter()).filter(|piece| value(piece.role) == value(role));
        let only = alike.next().filter(|_| alike.next().is_none());
        Gain::Piece {
            role,
            square: only
                .filter(|_| !self.traded.contains(&value(role)))
                .map(|piece| piece.square),
        }
    }

    fn gain(&self) -> Option<Gain> {
        let amount = self.amount();
        if amount <= 0 {
            return None;
        }
        let largest = |pieces: &[Placed]| pieces.iter().map(|p| p.role).max_by_key(|&r| value(r));
        let (won, lost) = (largest(&self.won), largest(&self.lost));
        Some(match (won, lost) {
            _ if !self.promoted_against.is_empty() => Gain::Material,
            (None | Some(Role::Pawn), None | Some(Role::Pawn)) if !self.promoted.is_empty() => {
                Gain::Promotion
            }
            (Some(Role::Pawn), None) => Gain::Pawns(amount.unsigned_abs()),
            (Some(role), None) => self.piece(role),
            // For a pawn or two. For more it is something else.
            (Some(role), Some(Role::Pawn)) if value(role) - amount <= 2 => self.piece(role),
            // With a pawn more or less.
            (Some(won), Some(lost)) if (value(won) - value(lost) - amount).abs() <= 1 => {
                Gain::Trade { won, lost }
            }
            _ => Gain::Material,
        })
    }
}

/// Without the pieces that were taken where they had just taken one of the same worth: those are only traded.
fn without_retaken(taken: Vec<Taken>) -> Vec<Taken> {
    let mut left: Vec<Taken> = Vec::with_capacity(taken.len());
    for next in taken {
        let is_retaken = |last: &mut Taken| {
            last.on == next.on
                && last.by_first != next.by_first
                && value(last.piece.role) == value(next.piece.role)
        };
        if left.pop_if(is_retaken).is_none() {
            left.push(next);
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use chesson_core::{GameTree, standing};

    use super::*;
    use crate::{Eval, Found, Line, review};

    /// A line of the engine: its score for White, and the moves.
    type Known<'a> = (Eval, &'a str);

    fn found((score, moves): Known<'_>) -> Found {
        let moves = moves.split_whitespace().map(str::to_owned).collect();
        Found::from_lines(vec![Line { score, moves }]).unwrap()
    }

    /// What there is to say about the last move of `moves`, played from `fen`. `best` was the engine's line before it,
    /// and `answer` is the one after it. The moves before that were as good as any.
    fn insight(fen: &str, moves: &str, best: Known<'_>, answer: Known<'_>) -> Insight {
        let pgn = format!("[SetUp \"1\"]\n[FEN \"{fen}\"]\n\n{moves} *");
        let game = GameTree::from_pgn(&pgn).unwrap().tree.to_game().unwrap().1;
        let last = game.moves.len();
        let end = standing(&game.fens()[last], &[""; 0]).unwrap().status;
        let positions = (0..=last).map(|ply| match ply {
            _ if ply == last => Found::at_the_end(end).unwrap_or_else(|| found(answer)),
            _ if ply == last - 1 => found(best),
            _ => found((best.0, &game.moves[ply].uci)),
        });
        let review = review(&game, &positions.collect::<Vec<_>>()).unwrap();
        insights(&game, &review).unwrap().pop().unwrap()
    }

    // Verifies: FR-REV-07
    #[test]
    fn the_standings_are_the_same_for_both_sides() {
        use Standing::{Better, Equal, Losing, Winning, Worse};
        let chances = [0.0, 25.0, 25.1, 43.0, 43.1, 56.9, 57.0, 74.9, 75.0, 100.0];
        assert_eq!(
            chances.map(Standing::of),
            [
                Losing, Losing, Worse, Worse, Equal, Equal, Better, Better, Winning, Winning
            ]
        );
    }

    fn placed(role: Role, square: &str) -> Placed {
        Placed {
            role,
            square: square.parse().unwrap(),
        }
    }

    fn said(insight: &Insight) -> &Explanation {
        insight.explanation.as_ref().unwrap()
    }

    fn outcomes(insight: &Insight) -> Vec<(Motif, Outcome)> {
        let records = insight.motifs.iter();
        records.map(|r| (r.tactic.motif, r.outcome)).collect()
    }

    const FORK: &str = "r3k3/8/8/1N6/8/8/6PP/6K1 w - - 0 1";

    // Verifies: FR-REV-07, FR-REV-21
    #[test]
    fn a_tactic_that_was_not_played_is_missed() {
        let line = (Eval::Cp(600), "b5c7 e8d7 c7a8");
        let missed = insight(FORK, "1. h3", line, (Eval::Cp(-200), "a8b8 b5d4"));
        let tactic = Tactic {
            motif: Motif::Fork,
            by: placed(Role::Knight, "c7"),
            targets: vec![placed(Role::King, "e8"), placed(Role::Rook, "a8")],
            is_new: true,
        };
        assert_eq!(
            said(&missed),
            &Explanation::Misses {
                tactic: Some(tactic),
                gain: Gain::Piece {
                    role: Role::Rook,
                    square: None
                },
            }
        );
        assert_eq!(outcomes(&missed), [(Motif::Fork, Outcome::Missed)]);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_tactic_that_was_played_is_found() {
        let line = (Eval::Cp(600), "b5c7 e8d7 c7a8");
        let found = insight(FORK, "1. Nc7+", line, (Eval::Cp(600), "e8d7 c7a8"));
        assert_eq!(found.explanation, None);
        assert_eq!(outcomes(&found), [(Motif::Fork, Outcome::Found)]);
    }

    // Verifies: FR-REV-07, FR-REV-21
    #[test]
    fn a_tactic_of_the_other_side_is_allowed() {
        let fen = "r2k4/8/8/1N6/8/8/6PP/6K1 b - - 0 1";
        let quiet = (Eval::Cp(-200), "a8a5 b5c3 d8c7");
        let allowed = insight(fen, "1... Ke8", quiet, (Eval::Cp(300), "b5c7 e8d7 c7a8"));
        let Explanation::Allows {
            reply,
            tactic: Some(tactic),
            gain,
        } = said(&allowed)
        else {
            panic!("{allowed:?}");
        };
        assert_eq!((reply.as_str(), tactic.motif), ("b5c7", Motif::Fork));
        assert_eq!(
            gain,
            &Gain::Piece {
                role: Role::Rook,
                square: None
            }
        );
        assert_eq!(outcomes(&allowed), [(Motif::Fork, Outcome::Allowed)]);
    }

    // Verifies: FR-REV-07, FR-REV-21
    #[test]
    fn a_piece_that_moves_into_danger_hangs() {
        let fen = "4k3/8/2n5/8/8/8/6PP/3Q2K1 b - - 0 1";
        let quiet = (Eval::Cp(300), "c6e7 d1d4");
        let hangs = insight(fen, "1... Nd4", quiet, (Eval::Cp(900), "d1d4 e8e7"));
        let tactic = Tactic {
            motif: Motif::HangingPiece,
            by: placed(Role::Queen, "d4"),
            targets: vec![placed(Role::Knight, "d4")],
            is_new: true,
        };
        assert_eq!(
            said(&hangs),
            &Explanation::Allows {
                reply: "d1d4".to_owned(),
                tactic: Some(tactic),
                gain: Gain::Piece {
                    role: Role::Knight,
                    square: None
                },
            }
        );
    }

    // Verifies: FR-REV-07
    #[test]
    fn mates_that_are_allowed_missed_and_overlooked() {
        let fen = "6k1/5ppp/8/8/8/8/r4PPP/3R2K1 w - - 0 1";
        let missed = insight(
            fen,
            "1. h3",
            (Eval::Mate(1), "d1d8"),
            (Eval::Cp(0), "g7g6 d1d8"),
        );
        assert_eq!(said(&missed), &Explanation::MissesMate { moves: 1 });

        // The threat was there, and nothing was done about it.
        let fen = "6k1/5ppp/8/8/8/8/r4PPP/3R2K1 b - - 0 1";
        let quiet = (Eval::Cp(-300), "a2a8 g1f1");
        let overlooked = insight(fen, "1... Rb2", quiet, (Eval::Mate(1), "d1d8"));
        let Explanation::AllowsMate { was_threatened, .. } = said(&overlooked) else {
            panic!("{overlooked:?}");
        };
        assert!(was_threatened);
        // The move itself takes the guard away.
        let fen = "r5k1/5ppp/8/8/8/8/5PPP/3R2K1 b - - 0 1";
        let quiet = (Eval::Cp(0), "h7h6 h2h3");
        let allowed = insight(fen, "1... Ra2", quiet, (Eval::Mate(1), "d1d8"));
        assert_eq!(
            said(&allowed),
            &Explanation::AllowsMate {
                moves: 1,
                reply: "d1d8".to_owned(),
                was_threatened: false,
            }
        );
    }

    // Verifies: FR-REV-07
    #[test]
    fn a_move_that_only_makes_things_worse_says_what_changes() {
        use Standing::{Better, Equal, Losing, Winning, Worse};
        let standings = |best: i32, now: i32| {
            let fen = "4k3/pppp4/8/8/8/8/4PPPP/4K3 w - - 0 1";
            let best = (Eval::Cp(best), "e1d2 e8e7");
            match said(&insight(fen, "1. h4", best, (Eval::Cp(now), "e8f7 h4h5"))) {
                Explanation::Weakens { was, is, reply } => {
                    assert_eq!(reply.as_deref(), Some("e8f7"));
                    (*was, *is)
                }
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(standings(600, 50), (Winning, Equal));
        assert_eq!(standings(310, 200), (Winning, Better));
        assert_eq!(standings(290, 80), (Better, Better));
        assert_eq!(standings(70, -70), (Equal, Equal));
        assert_eq!(standings(0, -500), (Equal, Losing));
        assert_eq!(standings(-80, -290), (Worse, Worse));
        let fen = "4k3/pppp4/8/8/8/8/4PPPP/4K3 b - - 0 1";
        let best = (Eval::Cp(-600), "e8d8 e1d2");
        let black = insight(fen, "1... a5", best, (Eval::Cp(-50), "h2h4 a5a4"));
        assert_eq!(
            said(&black),
            &Explanation::Weakens {
                was: Winning,
                is: Equal,
                reply: Some("h2h4".to_owned()),
            }
        );
    }

    // Verifies: FR-REV-07
    #[test]
    fn a_stalemate_gives_the_win_away() {
        let fen = "7k/8/5K2/6Q1/8/8/8/8 w - - 0 1";
        let best = (Eval::Mate(1), "g5g7");
        let drawn = insight(fen, "1. Qg6", best, (Eval::Cp(0), ""));
        assert_eq!(said(&drawn), &Explanation::Stalemates);
    }

    // Verifies: FR-REV-07
    #[test]
    fn a_win_is_named_after_what_it_wins() {
        let gain = |fen: &str, line: &str, cp: i32| {
            let quiet = (Eval::Cp(-200), "e8e7");
            match said(&insight(fen, "1. Kh1", (Eval::Cp(cp), line), quiet)).clone() {
                Explanation::Misses { gain, .. } => Some(gain),
                _ => None,
            }
        };
        let two = "4k3/8/8/pp6/8/8/6PP/R5K1 w - - 0 1";
        assert_eq!(gain(two, "a1a5 e8d7 a5b5", 300), Some(Gain::Pawns(2)));
        let rook = "4k3/7p/6r1/8/4B3/8/6PP/6K1 w - - 0 1";
        assert_eq!(
            gain(rook, "e4g6 h7g6", 300),
            Some(Gain::Trade {
                won: Role::Rook,
                lost: Role::Bishop,
            })
        );
        let pawn = "4k3/P7/8/8/8/8/6PP/6K1 w - - 0 1";
        assert_eq!(gain(pawn, "a7a8q", 900), Some(Gain::Promotion));
        // The engine thinks little of the knight, so it is not the reason.
        let knight = "4k3/8/2p5/3n4/8/8/6PP/3Q2K1 w - - 0 1";
        assert_eq!(gain(knight, "d1a4 e8d7 a4a7 d5e3", 300), None);
        let free = "4k3/8/8/3n4/8/8/6PP/3Q2K1 w - - 0 1";
        assert_eq!(
            gain(free, "d1d5", 700),
            Some(Gain::Piece {
                role: Role::Knight,
                square: None
            })
        );
        assert_eq!(gain(free, "d1d5", -140), None);
        // Where the knight stands says which one is meant. It falls later, on another square.
        assert_eq!(
            gain(free, "d1d4 d5f6 d4f6", 700),
            Some(Gain::Piece {
                role: Role::Knight,
                square: Some(Square::D5),
            })
        );
        // Here it isn't won, it is given away.
        assert_eq!(gain(free, "d1f3 d5e7 g2g3 e7f5 f3f5", 700), None);
    }

    // Verifies: FR-REV-07
    #[test]
    fn what_was_just_lost_is_won_back() {
        let fen = "4k3/8/2p5/3n4/8/4N3/6PP/3R2K1 b - - 0 1";
        let best = (Eval::Cp(0), "c6d5 d1d5");
        let left = insight(
            fen,
            "1... Kf7 2. Nxd5 Ke6",
            best,
            (Eval::Cp(500), "d5c7 e6e7"),
        );
        assert_eq!(
            said(&left),
            &Explanation::Misses {
                tactic: None,
                gain: Gain::Back,
            }
        );
        // To take back is no tactic.
        assert_eq!(outcomes(&left), []);
        // White has just won a knight, and now loses one.
        let fen = "1r2k3/8/8/3n4/8/8/5PPP/1N1Q2K1 w - - 0 1";
        let best = (Eval::Cp(1000), "b1c3 b8b2");
        let answer = (Eval::Cp(600), "e7f8 g1h2 b8b1");
        let back = insight(fen, "1. Qxd5 Ke7 2. h3", best, answer);
        assert_eq!(
            said(&back),
            &Explanation::Allows {
                reply: "e7f8".to_owned(),
                tactic: None,
                gain: Gain::Back,
            }
        );
    }

    // Verifies: FR-REV-07
    #[test]
    fn a_gift_in_the_best_line_hides_no_piece_that_hangs() {
        let fen = "4k3/8/4p2p/8/8/2N2N2/8/6K1 w - - 0 1";
        let best = (Eval::Cp(300), "g1h1 e8e7 c3d5 e6d5");
        let hangs = insight(fen, "1. Ng5", best, (Eval::Cp(-100), "h6g5 g1h1"));
        assert_eq!(outcomes(&hangs), [(Motif::HangingPiece, Outcome::Allowed)]);
    }

    // Verifies: FR-REV-07, NFR-FUNC-05
    #[test]
    fn what_comes_back_before_the_line_is_over_was_not_won() {
        // The rook is taken for a knight, and then White gives a knight that wins the rook back.
        let rook = insight(
            "1k1r1b2/pp1b1N2/3Np1p1/P1ppn2r/1q6/7P/2P2PP1/R1BQR1K1 w - - 0 22",
            "22. Rxe5",
            (
                Eval::Cp(394),
                "d6b7 b8b7 f7e5 h5e5 e1e5 f8d6 c1d2 b4d4 e5e3 b7c7",
            ),
            (
                Eval::Cp(284),
                "h5e5 c1d2 b4h4 d6b7 b8b7 f7e5 b7c8 d1f1 c5c4 e5g6",
            ),
        );
        let weakens = |insight: &Insight| matches!(said(insight), Explanation::Weakens { .. });
        assert!(weakens(&rook), "{rook:?}");
        // A pawn for a pawn.
        let pawn = insight(
            "2r1r1k1/1p3pp1/2p2n1p/1PP2n2/3P3P/3R1BP1/1Q3PK1/8 b - - 0 32",
            "32... Rcd8",
            (Eval::Cp(450), "h6h5 d3a3 e8d8"),
            (
                Eval::Cp(597),
                "b5c6 b7c6 f3c6 f5h4 g2f1 e8e6 c6b7 d8b8 d3b3 h4f5",
            ),
        );
        assert!(weakens(&pawn), "{pawn:?}");
        // White takes a bishop with the last move, so Black wins less than the knight on f7.
        let knight = insight(
            "1k1r1b2/pp1b1N2/2nNp1p1/P1ppP2r/1q6/7P/2P2PP1/R1BQR1K1 b - - 0 21",
            "21... Nxe5",
            (
                Eval::Cp(168),
                "f8d6 f7d6 c6e5 c1e3 d7c6 d6b7 c6b7 a5a6 b4c4 a6b7",
            ),
            (
                Eval::Cp(394),
                "d6b7 b8b7 f7e5 h5e5 e1e5 f8d6 c1d2 b4d4 e5e3 b7c7",
            ),
        );
        assert!(
            matches!(
                said(&knight),
                Explanation::Misses {
                    gain: Gain::Material,
                    ..
                }
            ),
            "{knight:?}"
        );
    }

    #[test]
    fn a_win_is_named_after_what_is_left_of_it() {
        let win = |gain, amount| Win {
            tactics: Vec::new(),
            gain,
            amount,
        };
        let rook = Gain::Piece {
            role: Role::Rook,
            square: None,
        };
        let left = |gain, amount, left| win(gain, amount).kept(left).map(|win| win.gain);
        assert_eq!(left(rook, 5, 7), Some(rook));
        assert_eq!(left(rook, 5, 4), Some(rook));
        assert_eq!(left(rook, 5, 3), Some(Gain::Material));
        assert_eq!(left(rook, 5, 0), None);
        let knight = Gain::Piece {
            role: Role::Knight,
            square: None,
        };
        assert_eq!(left(knight, 3, 2), Some(knight));
        assert_eq!(left(Gain::Pawns(2), 2, 1), Some(Gain::Pawns(1)));
        assert_eq!(left(Gain::Pawns(1), 1, 3), Some(Gain::Pawns(1)));
        // What is left of it is still won back.
        assert_eq!(left(Gain::Back, 5, 1), Some(Gain::Back));
    }

    #[test]
    fn a_win_is_named_after_what_both_sides_take() {
        use Role::{Bishop, Knight, Pawn, Queen, Rook};
        let pieces = |roles: &[Role]| -> Vec<Placed> {
            let squares = Square::ALL.into_iter();
            let placed = roles.iter().zip(squares);
            placed
                .map(|(&role, square)| Placed { role, square })
                .collect()
        };
        let tally = |won: &[Role], lost: &[Role]| Tally {
            won: pieces(won),
            lost: pieces(lost),
            ..Tally::default()
        };
        let gain = |won: &[Role], lost: &[Role]| tally(won, lost).gain();
        let piece = |role| {
            Some(Gain::Piece {
                role,
                square: Some(Square::A1),
            })
        };
        let trade = |won, lost| Some(Gain::Trade { won, lost });
        let material = Some(Gain::Material);
        assert_eq!(gain(&[Pawn, Pawn], &[]), Some(Gain::Pawns(2)));
        assert_eq!(gain(&[], &[]), None);
        // A rook is won for one pawn or two, but not for three.
        assert_eq!(gain(&[Rook], &[Pawn]), piece(Rook));
        assert_eq!(gain(&[Rook], &[Pawn, Pawn]), piece(Rook));
        assert_eq!(gain(&[Rook], &[Pawn, Pawn, Pawn]), material);
        // A pawn more or less doesn't matter in a trade, but two do.
        assert_eq!(gain(&[Queen], &[Rook]), trade(Queen, Rook));
        assert_eq!(gain(&[Queen], &[Rook, Pawn]), trade(Queen, Rook));
        assert_eq!(gain(&[Queen, Pawn], &[Rook]), trade(Queen, Rook));
        assert_eq!(gain(&[Queen], &[Rook, Pawn, Pawn]), material);
        assert_eq!(gain(&[Queen, Pawn, Pawn], &[Rook]), material);
        // Two pieces for a rook, and two for a queen.
        assert_eq!(gain(&[Knight, Bishop], &[Rook]), material);
        assert_eq!(gain(&[Queen], &[Knight, Bishop]), material);
        assert_eq!(tally(&[Rook], &[Bishop]).amount(), 2);

        let promoted = |won: &[Role], ours: &[Role], theirs: &[Role]| Tally {
            promoted: ours.to_vec(),
            promoted_against: theirs.to_vec(),
            ..tally(won, &[])
        };
        assert_eq!(promoted(&[], &[Queen], &[]).gain(), Some(Gain::Promotion));
        assert_eq!(
            promoted(&[Pawn], &[Queen], &[]).gain(),
            Some(Gain::Promotion)
        );
        assert_eq!(promoted(&[], &[Queen], &[Queen]).amount(), 0);
        assert_eq!(promoted(&[Queen], &[], &[Knight]).amount(), 7);
        assert_eq!(promoted(&[Queen], &[], &[Knight]).gain(), material);
    }

    #[test]
    fn the_tactic_that_wins_the_most_comes_first() {
        let knight = placed(Role::Knight, "d5");
        let rook = placed(Role::Rook, "a8");
        let queen = placed(Role::Queen, "d8");
        let tactic = |motif, targets: &[Placed]| Tactic {
            motif,
            by: placed(Role::Bishop, "b2"),
            targets: targets.to_vec(),
            is_new: true,
        };
        let named = |won: &[Placed], lost: &[Placed], tactics: &[Tactic]| {
            let tally = Tally {
                won: won.to_vec(),
                lost: lost.to_vec(),
                ..Tally::default()
            };
            let win = tally.win(tactics.to_vec(), |square| square).unwrap();
            let motifs = win.tactics.iter().map(|tactic| tactic.motif);
            (motifs.collect::<Vec<_>>(), win.gain)
        };
        let piece = |role, square: Option<&str>| Gain::Piece {
            role,
            square: square.map(|square| square.parse().unwrap()),
        };
        let fork = tactic(Motif::Fork, &[rook, knight]);
        let hanging = tactic(Motif::HangingPiece, &[knight]);
        let skewer = tactic(Motif::Skewer, &[queen, rook]);
        let threat = tactic(Motif::MateThreat, &[placed(Role::King, "g8")]);
        let pin = tactic(Motif::Pin, &[knight, placed(Role::King, "g8")]);
        // What is taken at once comes before what wins more, and that before what wins less.
        assert_eq!(
            named(&[knight, rook], &[], &[pin.clone(), fork, hanging.clone()]),
            (
                vec![Motif::HangingPiece, Motif::Fork, Motif::Pin],
                piece(Role::Knight, None)
            )
        );
        // The queen gets away, and nothing else is aimed at what falls.
        assert_eq!(
            named(&[rook], &[], &[skewer, pin.clone()]),
            (vec![Motif::Skewer], piece(Role::Rook, None))
        );
        // A threat to mate wins what falls elsewhere.
        assert_eq!(
            named(&[rook], &[], &[threat]),
            (vec![Motif::MateThreat], piece(Role::Rook, Some("a8")))
        );
        // The knight was taken by a rook that was lost for it, and a queen fell. It was not left hanging.
        let traded = named(&[queen, knight], &[rook], &[hanging.clone(), pin.clone()]);
        assert_eq!(traded, (vec![Motif::Pin], Gain::Material));
        // It is not among what fell.
        assert_eq!(
            named(&[rook], &[], &[hanging]),
            (vec![], piece(Role::Rook, Some("a8")))
        );
    }

    #[test]
    fn a_mate_belongs_to_one_side() {
        assert_eq!(Eval::Mate(3).mates_in(true), Some(3));
        assert_eq!(Eval::Mate(3).mates_in(false), None);
        assert_eq!(Eval::Mate(-2).mates_in(false), Some(2));
        assert_eq!(Eval::Mate(-2).mates_in(true), None);
        // The game is over.
        assert_eq!(Eval::Mate(0).mates_in(true), None);
        assert_eq!(Eval::Cp(900).mates_in(true), None);
    }

    #[test]
    fn outcomes_have_the_names_that_are_stored() {
        let names = [Outcome::Found, Outcome::Missed, Outcome::Allowed].map(Outcome::as_str);
        assert_eq!(names, ["found", "missed", "allowed"]);
    }

    // Verifies: FR-REV-21
    #[test]
    fn a_quiet_threat_to_mate_counts_if_the_engine_mates() {
        // The queen goes to h6 and mates on g7.
        let white = "r5k1/5p1p/8/8/8/2B5/3Q1PPP/6K1 w - - 0 1";
        let line = "d2h6 a8a1 c3a1 f7f6 a1f6";
        let threat = |outcome| vec![(Motif::MateThreat, outcome)];
        let after = (Eval::Cp(300), "a8a5 c3a5");
        let missed = insight(white, "1. h3", (Eval::Mate(3), line), after);
        assert_eq!(outcomes(&missed), threat(Outcome::Missed));
        assert_eq!(said(&missed), &Explanation::MissesMate { moves: 3 });
        let black = "r5k1/5p1p/8/8/8/2B5/3Q1PPP/6K1 b - - 0 1";
        let before = (Eval::Cp(300), "f7f6 c3f6");
        let allowed = insight(black, "1... h5", before, (Eval::Mate(2), "d2h6 a8e8 h6g7"));
        assert_eq!(outcomes(&allowed), threat(Outcome::Allowed));
        // Without a forced mate, and nothing won, the threat comes to nothing.
        let quiet = "d2h6 f7f6 h6d2";
        let nothing = insight(white, "1. h3", (Eval::Cp(900), quiet), after);
        assert_eq!(outcomes(&nothing), []);
    }

    // Verifies: FR-REV-21
    #[test]
    fn to_take_back_is_no_tactic_unless_it_wins_more() {
        let quiet = "d1d5 e8e7";
        let even = (Eval::Cp(0), quiet);
        // The knight has taken a bishop on d5, and nothing covers it there.
        let bishop = "4k3/8/5n2/3B4/8/8/6PP/3Q2K1 b - - 0 1";
        let back = insight(bishop, "1... Nxd5 2. Qxd5", even, even);
        assert_eq!(outcomes(&back), []);
        let pawn = "4k3/8/5n2/3P4/8/8/6PP/3Q2K1 b - - 0 1";
        let wins = insight(pawn, "1... Nxd5 2. Qxd5", even, even);
        assert_eq!(outcomes(&wins), [(Motif::HangingPiece, Outcome::Found)]);
        // It takes back and forks the king and the rook.
        let fork = "r5k1/8/5n2/3B4/8/8/6PP/3Q2K1 b - - 0 1";
        let forks = insight(fork, "1... Nxd5 2. Qxd5+", even, even);
        assert_eq!(outcomes(&forks), [(Motif::Fork, Outcome::Found)]);
    }

    // Verifies: FR-REV-07
    #[test]
    fn a_piece_is_the_reason_only_if_the_move_cost_enough() {
        let fen = "4k3/8/8/r7/8/8/6PP/R5K1 w - - 0 1";
        let misses = |now: i32| {
            let best = (Eval::Cp(100), "a1a5 e8e7");
            let after = (Eval::Cp(now), "a5b5 g1f2");
            matches!(
                said(&insight(fen, "1. h3", best, after)),
                Explanation::Misses { .. }
            )
        };
        // 0.35 for each of the five pawns that a rook is worth.
        assert!(misses(-75));
        assert!(!misses(-74));
    }

    // Verifies: FR-REV-07
    #[test]
    fn what_happens_comes_before_what_could_have() {
        // A pawn on either side of the board.
        let fen = "1r2k3/8/8/p7/8/8/1P4PP/R5K1 w - - 0 1";
        let best = (Eval::Cp(200), "a1a5 e8e7");
        let both = insight(fen, "1. h3", best, (Eval::Cp(0), "b8b2 g1h1"));
        let Explanation::Allows { reply, gain, .. } = said(&both) else {
            panic!("{both:?}");
        };
        assert_eq!((reply.as_str(), gain), ("b8b2", &Gain::Pawns(1)));
    }

    // Verifies: FR-REV-07
    #[test]
    fn what_falls_in_both_lines_is_not_the_reason() {
        let tally = |lost: &[Placed]| Tally {
            lost: lost.to_vec(),
            ..Tally::default()
        };
        let (knight, pawn) = (placed(Role::Knight, "a5"), placed(Role::Pawn, "b2"));
        let more = tally(&[knight, pawn]).without(&tally(&[knight]));
        assert_eq!(more.for_the_other_side().gain(), Some(Gain::Pawns(1)));
    }

    #[test]
    fn what_was_won_lately_does_not_begin_in_a_trade() {
        let quiet = |square| (square, 0);
        let mut took = vec![(Square::C3, 3), (Square::C3, 3)];
        took.extend([quiet(Square::A6), quiet(Square::A3), quiet(Square::B6)]);
        assert_eq!(lately(5, &took), 0);
        // Here the two captures have nothing to do with each other.
        took[0] = (Square::F6, 3);
        assert_eq!(lately(5, &took), 1);
        // The knight only went to c3, and was taken there.
        took[0] = (Square::C3, 0);
        assert_eq!(lately(5, &took), 1);
        assert_eq!(lately(0, &[]), 0);
    }

    // Verifies: FR-TAC-12
    #[test]
    fn a_better_move_has_the_themes_of_a_puzzle() {
        let misses = |motif: Option<Motif>, gain| Explanation::Misses {
            tactic: motif.map(|motif| Tactic {
                motif,
                by: placed(Role::Knight, "e5"),
                targets: Vec::new(),
                is_new: true,
            }),
            gain,
        };
        for (explanation, themes) in [
            (misses(Some(Motif::Fork), Gain::Back), &["fork"][..]),
            (misses(Some(Motif::Pin), Gain::Pawns(1)), &["pin"]),
            (misses(Some(Motif::Skewer), Gain::Back), &["skewer"]),
            (
                misses(Some(Motif::DiscoveredAttack), Gain::Promotion),
                &["discoveredAttack", "promotion"],
            ),
            (
                misses(Some(Motif::HangingPiece), Gain::Back),
                &["hangingPiece"],
            ),
            (misses(Some(Motif::MateThreat), Gain::Back), &[]),
            (misses(None, Gain::Promotion), &["promotion"]),
            (misses(None, Gain::Back), &[]),
            (Explanation::MissesMate { moves: 1 }, &["mate", "mateIn1"]),
            (Explanation::MissesMate { moves: 5 }, &["mate", "mateIn5"]),
            (Explanation::MissesMate { moves: 6 }, &["mate"]),
            (Explanation::Stalemates, &[]),
        ] {
            assert_eq!(explanation.themes(), themes, "{explanation:?}");
        }
    }

    #[test]
    fn a_trade_wins_nothing() {
        let taken = |role, on: &str, by_first| Taken {
            piece: placed(role, on),
            on: on.parse().unwrap(),
            by_first,
        };
        let tally = Tally::of(Followed {
            taken: vec![
                taken(Role::Knight, "c5", true),
                taken(Role::Bishop, "g2", false),
                // It was taken where it had just taken a bishop, so the knight is what was won.
                taken(Role::Bishop, "g2", true),
            ],
            promoted: Vec::new(),
        });
        assert_eq!(tally.won, [placed(Role::Knight, "c5")]);
        assert_eq!(tally.lost, []);
        assert_eq!(
            tally.gain(),
            Some(Gain::Piece {
                role: Role::Knight,
                square: Some(Square::C5)
            })
        );
    }
}
