//! How much the engine searches for a review. ADR 0028 says why, and `docs/spec/scoring.md` how the numbers were found.

use chesson_engine::Recipe;

/// How a game is reviewed: a first look at every position for its best line, and closer ones at a few of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Method {
    /// Every position, for the evaluation and the best move.
    pub first: Recipe,
    /// Positions whose best move was played and could be Brilliant or Great: is there another good one?
    pub rivals: Recipe,
    /// Those of them where it looks as if there isn't, and the positions before and after a
    /// move that gives up material.
    pub only_moves: Recipe,
    /// Positions before an Inaccuracy, a Mistake, a Miss or a Blunder: what would have been good.
    pub lapses: Recipe,
    /// Those of them that make a puzzle if no other move is as good: is that so?
    pub puzzles: Recipe,
}

/// How a quick review is made. The same on every computer, so that a game has the same review everywhere (FR-REV-01).
pub const QUICK: Method = Method {
    first: Recipe {
        warm_up: 16_000,
        nodes: 32_000,
        lines: 1,
        hash_mb: HASH_MB,
    },
    rivals: closer(2_000, 2),
    only_moves: closer(40_000, 2),
    lapses: closer(15_000, 3),
    puzzles: closer(100_000, 3),
};

const HASH_MB: u32 = 16;

/// A search without a round to warm up.
const fn closer(nodes: u64, lines: u32) -> Recipe {
    Recipe {
        warm_up: 0,
        nodes,
        lines,
        hash_mb: HASH_MB,
    }
}

impl Method {
    /// The same with so many percent of the nodes, for measurements and quick tests.
    #[must_use]
    pub fn with_percent(self, percent: u64) -> Self {
        let part = |recipe: Recipe| Recipe {
            warm_up: recipe.warm_up * percent / 100,
            nodes: recipe.nodes * percent / 100,
            ..recipe
        };
        Self {
            first: part(self.first),
            rivals: part(self.rivals),
            only_moves: part(self.only_moves),
            lapses: part(self.lapses),
            puzzles: part(self.puzzles),
        }
    }

    /// How many nodes each position gets in the first look, both rounds together.
    pub fn nodes(self) -> u64 {
        self.first.warm_up + self.first.nodes
    }

    /// The most lines that a position gets.
    pub fn lines(self) -> u32 {
        self.first
            .lines
            .max(self.rivals.lines)
            .max(self.only_moves.lines)
            .max(self.lapses.lines)
            .max(self.puzzles.lines)
    }
}
