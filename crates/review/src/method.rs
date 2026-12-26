//! How much the engine searches for a review. ADR 0028 says why, and `docs/spec/scoring.md` how the numbers were found.
//! The deep review is that of ADR 0031.

use std::ops::RangeInclusive;

use chesson_engine::{Limit, Recipe};
use chesson_store::{Effort, Search};

/// How a game is reviewed: a first look at every position for its best line, and closer ones at a few of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    /// What the review says that it was made with.
    pub search: Search,
    /// Every position, for the evaluation and the best move.
    pub first: Recipe,
    /// Positions whose best move was played and could be Brilliant or Great: is there another good one?
    pub rivals: Recipe,
    /// Those of them where it looks as if there isn't, and the positions before and after a
    /// move that gives up material.
    pub only_moves: Recipe,
    /// Positions before an Inaccuracy, a Mistake, a Miss or a Blunder: what would have been good.
    pub lapses: Recipe,
    /// Those of them that make a puzzle if no other move is as good: is that so? `None` if the look at the lapses is
    /// close enough to tell.
    pub puzzles: Option<Recipe>,
}

/// How a quick review is made. The same on every computer, so that a game has the same review everywhere (FR-REV-01).
pub const QUICK: Method = Method {
    search: Search::Quick {
        nodes: WARM_UP + NODES,
    },
    first: Recipe {
        warm_up: WARM_UP,
        limit: Limit::Nodes(NODES),
        lines: 1,
        hash_mb: HASH_MB,
    },
    rivals: closer(2_000, 2),
    only_moves: closer(40_000, 2),
    lapses: closer(15_000, 3),
    puzzles: Some(closer(100_000, 3)),
};

const WARM_UP: u64 = 16_000;
const NODES: u64 = 32_000;
const HASH_MB: u32 = 16;
/// A deep review sees a hundred times as much. Four times this gets no further.
const DEEP_HASH_MB: u32 = 64;

/// The depths that can be chosen for a deep review. Below, the quick one is as good, and above, a game takes hours.
pub const DEPTHS: RangeInclusive<u32> = 16..=30;
/// The seconds for each position that can be chosen instead.
pub const SECONDS: RangeInclusive<u32> = 1..=60;

/// What the player is offered. Those by depth come first.
pub(crate) const CHOICES: [Effort; 9] = [
    Effort::Depth(18),
    Effort::Depth(20),
    DEFAULT_EFFORT,
    Effort::Depth(24),
    Effort::Depth(26),
    Effort::Seconds(1),
    Effort::Seconds(3),
    Effort::Seconds(10),
    Effort::Seconds(30),
];
/// What they get if they don't choose (A-12).
pub(crate) const DEFAULT_EFFORT: Effort = Effort::Depth(22);

/// A search without a round to warm up.
const fn closer(nodes: u64, lines: u32) -> Recipe {
    Recipe {
        warm_up: 0,
        limit: Limit::Nodes(nodes),
        lines,
        hash_mb: HASH_MB,
    }
}

/// The effort that comes nearest to this one in [`DEPTHS`] or [`SECONDS`].
pub(crate) fn allowed(effort: Effort) -> Effort {
    let within = |value: u32, range: RangeInclusive<u32>| value.clamp(*range.start(), *range.end());
    match effort {
        Effort::Depth(depth) => Effort::Depth(within(depth, DEPTHS)),
        Effort::Seconds(seconds) => Effort::Seconds(within(seconds, SECONDS)),
    }
}

/// How much of the work the closer looks are, about (`docs/spec/scoring.md`). More lines take longer to the same depth, but
/// not for the same time.
pub(crate) fn closer_share(search: Search) -> f64 {
    match search {
        Search::Quick { .. } => 0.15,
        Search::Deep(Effort::Depth(_)) => 0.4,
        Search::Deep(Effort::Seconds(_)) => 0.25,
    }
}

impl Method {
    /// How a deep review is made. Every look that has to weigh moves against each other goes as deep as the first one,
    /// because a line found with less effort would not go together with the others. An effort out of [`DEPTHS`] or
    /// [`SECONDS`] becomes the nearest one in it.
    pub fn deep(effort: Effort) -> Self {
        let effort = allowed(effort);
        let limit = match effort {
            Effort::Depth(depth) => Limit::Depth(depth),
            Effort::Seconds(seconds) => Limit::MoveTimeMs(u64::from(seconds) * 1000),
        };
        let look = |lines| Recipe {
            warm_up: 0,
            limit,
            lines,
            hash_mb: DEEP_HASH_MB,
        };
        Self {
            search: Search::Deep(effort),
            first: look(1),
            rivals: QUICK.rivals,
            only_moves: look(2),
            lapses: look(3),
            puzzles: None,
        }
    }

    /// The quick review with so many percent of the nodes, for measurements and quick tests.
    pub fn quick_with_percent(percent: u64) -> Self {
        let part = |nodes: u64| nodes * percent / 100;
        let part = |recipe: Recipe| Recipe {
            warm_up: part(recipe.warm_up),
            limit: match recipe.limit {
                Limit::Nodes(nodes) => Limit::Nodes(part(nodes)),
                other => other,
            },
            ..recipe
        };
        Self {
            search: Search::Quick {
                nodes: (WARM_UP + NODES) * percent / 100,
            },
            first: part(QUICK.first),
            rivals: part(QUICK.rivals),
            only_moves: part(QUICK.only_moves),
            lapses: part(QUICK.lapses),
            puzzles: QUICK.puzzles.map(part),
        }
    }

    /// The most lines that a position gets.
    pub fn lines(self) -> u32 {
        self.first
            .lines
            .max(self.rivals.lines)
            .max(self.only_moves.lines)
            .max(self.lapses.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-REV-10
    #[test]
    fn a_deep_review_goes_as_far_as_the_player_chose() {
        for (chosen, used, limit) in [
            (Effort::Depth(22), Effort::Depth(22), Limit::Depth(22)),
            (
                Effort::Seconds(3),
                Effort::Seconds(3),
                Limit::MoveTimeMs(3000),
            ),
            (Effort::Depth(99), Effort::Depth(30), Limit::Depth(30)),
            (
                Effort::Seconds(0),
                Effort::Seconds(1),
                Limit::MoveTimeMs(1000),
            ),
        ] {
            let method = Method::deep(chosen);
            assert_eq!(method.search, Search::Deep(used));
            for (look, lines) in [
                (method.first, 1),
                (method.only_moves, 2),
                (method.lapses, 3),
            ] {
                assert_eq!((look.limit, look.lines), (limit, lines));
            }
        }
    }

    #[test]
    fn every_choice_can_be_had() {
        assert_eq!(CHOICES.map(allowed), CHOICES);
    }

    // Verifies: FR-REV-01
    #[test]
    fn a_quick_review_says_how_many_nodes_it_searched() {
        assert_eq!(QUICK.search, Search::Quick { nodes: 48_000 });
        assert_eq!(Method::quick_with_percent(100), QUICK);
    }
}
