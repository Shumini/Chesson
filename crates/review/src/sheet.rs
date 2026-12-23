//! A game and what the engines found in it so far.

use chesson_analysis::{Eval, Found, GameReview, Insight, Line, SCORING_VERSION, insights, review};
use chesson_core::{CoreError, GameTree, ParsedGame, standing};
use chesson_engine::{Answer, Question, Recipe, Score};
use chesson_store::MadeWith;

/// How many half-moves of a line are kept. More than anyone follows in a review, and it adds up in a big library.
const LINE_MOVES: usize = 10;

/// A game with a place for every position.
#[derive(Debug, Clone)]
pub struct Sheet {
    game: ParsedGame,
    fens: Vec<String>,
    found: Vec<Option<Found>>,
    recipe: Option<Recipe>,
    engine: String,
}

impl Sheet {
    /// An empty sheet for this game.
    ///
    /// # Errors
    /// Fails if the text isn't one game of standard chess.
    pub fn new(pgn: &str) -> Result<Self, CoreError> {
        let (_, game) = GameTree::from_pgn(pgn)?.tree.to_game()?;
        let fens = game.fens();
        let mut found = vec![None; fens.len()];
        // Where the game is over there is nothing to search. That can only be the last position.
        if let (Some(fen), Some(last)) = (fens.last(), found.last_mut()) {
            *last = Found::at_the_end(standing(fen, &[""; 0])?.status);
        }
        Ok(Self {
            game,
            fens,
            found,
            recipe: None,
            engine: String::new(),
        })
    }

    /// The game it is about.
    pub(crate) fn game(&self) -> &ParsedGame {
        &self.game
    }

    /// How many positions the game has.
    pub fn positions(&self) -> usize {
        self.found.len()
    }

    /// How many of them are known.
    pub fn done(&self) -> usize {
        self.found.iter().flatten().count()
    }

    /// The review as far as it goes without a gap from the start position.
    ///
    /// # Errors
    /// Never fails for a game that was read.
    pub fn review(&self) -> Result<GameReview, CoreError> {
        let known: Vec<Found> = self.found.iter().map_while(Clone::clone).collect();
        review(&self.game, &known)
    }

    /// What there is to say about the moves of its review, by their half-move.
    ///
    /// # Errors
    /// Never fails for a game that was read.
    pub fn insights(&self, review: &GameReview) -> Result<Vec<Insight>, CoreError> {
        insights(&self.game, review)
    }

    /// What the review was made with. `None` until every position is known.
    pub fn made_with(&self) -> Option<MadeWith> {
        let recipe = self.recipe?;
        (self.done() == self.positions()).then(|| MadeWith {
            scoring_version: SCORING_VERSION,
            engine: self.engine.clone(),
            nodes: recipe.nodes,
            lines: recipe.lines,
            hash_mb: recipe.hash_mb,
        })
    }

    /// Answers to another recipe don't go together with those there are.
    pub(crate) fn use_recipe(&mut self, recipe: Recipe) {
        if self.recipe.is_some_and(|before| before != recipe) {
            for found in &mut self.found {
                // What is known without an engine stays.
                found.take_if(|found| !found.lines.is_empty());
            }
        }
        self.recipe = Some(recipe);
    }

    /// The positions that are still open, by their half-move.
    pub(crate) fn questions(&self) -> Vec<(usize, Question)> {
        let open = self.found.iter().enumerate().filter(|(_, f)| f.is_none());
        open.map(|(ply, _)| {
            // With the moves before it, so that the engine sees a repetition.
            let moves = &self.game.moves[..ply];
            let question = Question {
                start_fen: self.game.start_fen.clone(),
                moves: moves.iter().map(|played| played.uci.clone()).collect(),
            };
            (ply, question)
        })
        .collect()
    }

    pub(crate) fn fill(&mut self, ply: usize, answer: Answer) {
        let (Some(fen), Some(found)) = (self.fens.get(ply), self.found.get_mut(ply)) else {
            return;
        };
        let is_white_to_move = fen.contains(" w ");
        let lines = answer.lines.into_iter().filter_map(|line| {
            let mut moves = line.moves;
            moves.truncate(LINE_MOVES);
            // The text comes from an engine, so only what can be played counts.
            moves.truncate(chesson_core::san_line(fen, &moves).ok()?.len());
            (!moves.is_empty()).then(|| Line {
                score: match line.score.for_white(is_white_to_move) {
                    Score::Cp(value) => Eval::Cp(value),
                    Score::Mate(value) => Eval::Mate(value),
                },
                moves,
            })
        });
        *found = Found::from_lines(lines.collect());
        self.engine = answer.engine;
    }
}
