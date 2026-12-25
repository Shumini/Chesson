//! A game and what the engines found in it so far.

use std::collections::BTreeSet;

use chesson_analysis::{
    Eval, Found, GameReview, Insight, Line, SCORING_VERSION, SecondLooks, has_one_answer, insights,
    possible_puzzles, review, second_looks,
};
use chesson_core::{CoreError, GameTree, ParsedGame, standing};
use chesson_engine::{Answer, Question, Run, Score};
use chesson_store::MadeWith;

use crate::Method;

/// How many half-moves of a line are kept. More than anyone follows in a review, and it adds up in a big library.
const LINE_MOVES: usize = 10;
/// How many positions an engine searches one after another without forgetting. More of them are not judged better, and
/// fewer engines could share a game.
const RUN: usize = 16;

/// A game with a place for every position.
#[derive(Debug, Clone)]
pub struct Sheet {
    game: ParsedGame,
    fens: Vec<String>,
    found: Vec<Option<Found>>,
    /// The positions in which the closest look saw more than one good move.
    ambiguous: BTreeSet<usize>,
    method: Option<Method>,
    /// Whether the closer looks are over as well.
    is_complete: bool,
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
            ambiguous: BTreeSet::new(),
            method: None,
            is_complete: false,
            engine: String::new(),
        })
    }

    /// The game it is about.
    pub fn game(&self) -> &ParsedGame {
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
        let mut insights = insights(&self.game, review)?;
        for ply in &self.ambiguous {
            // The insight is that of the move after the position.
            if let Some(insight) = insights.get_mut(ply + 1) {
                insight.puzzle = None;
            }
        }
        Ok(insights)
    }

    /// What the review was made with. `None` until nothing is left to find out.
    pub fn made_with(&self) -> Option<MadeWith> {
        let method = self.method?;
        self.is_complete.then(|| MadeWith {
            scoring_version: SCORING_VERSION,
            engine: self.engine.clone(),
            nodes: method.nodes(),
            lines: method.lines(),
            hash_mb: method.first.hash_mb,
        })
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.is_complete
    }

    /// Nothing is left to find out.
    pub(crate) fn complete(&mut self) {
        self.is_complete = true;
    }

    /// Answers to another method don't go together with those there are.
    pub(crate) fn use_method(&mut self, method: Method) {
        if self.method.is_some_and(|before| before != method) {
            for found in &mut self.found {
                // What is known without an engine stays.
                found.take_if(|found| !found.lines.is_empty());
            }
            self.ambiguous.clear();
            self.is_complete = false;
        }
        self.method = Some(method);
    }

    /// The runs in which a position is still open. All of a run is searched again, because what the engine finds in a
    /// position depends on the others.
    pub(crate) fn open_runs(&self) -> Vec<Run> {
        let plies: Vec<usize> = (0..self.found.len()).collect();
        plies
            .chunks(RUN)
            .filter(|run| run.iter().any(|&ply| self.found[ply].is_none()))
            .map(|run| {
                let is_over = |ply: usize| {
                    let found = self.found[ply].as_ref();
                    found.is_some_and(|found| found.lines.is_empty())
                };
                let plies = run.iter().filter(|&&ply| !is_over(ply));
                plies.map(|&ply| (ply, self.question(ply))).collect()
            })
            .collect()
    }

    /// Runs with only these positions, each from its end to its start. `plies` are in order.
    pub(crate) fn runs_of(&self, plies: &[usize]) -> Vec<Run> {
        plies
            .chunk_by(|a, b| a / RUN == b / RUN)
            .map(|run| {
                let plies = run.iter().rev();
                plies.map(|&ply| (ply, self.question(ply))).collect()
            })
            .collect()
    }

    /// The position after so many half-moves, with the moves before it, so that the engine sees a repetition.
    fn question(&self, ply: usize) -> Question {
        let moves = &self.game.moves[..ply];
        Question {
            start_fen: self.game.start_fen.clone(),
            moves: moves.iter().map(|played| played.uci.clone()).collect(),
        }
    }

    /// Where the best line alone is not enough.
    pub(crate) fn second_looks(&self) -> Result<SecondLooks, CoreError> {
        let known: Vec<Found> = self.found.iter().map_while(Clone::clone).collect();
        second_looks(&self.game, &known)
    }

    /// The positions that need more than a glance: those that seem to have a single good move, and those around a move that
    /// gives up material.
    pub(crate) fn only_moves(&self, looks: &SecondLooks) -> Vec<usize> {
        let mut plies = looks.rivals.clone();
        plies.retain(|&ply| {
            let found = self.found[ply].as_ref();
            found.is_some_and(|found| found.may_have_one_good_move(self.is_white_to_move(ply)))
        });
        plies.extend(&looks.sacrifices);
        plies.sort_unstable();
        plies.dedup();
        plies
    }

    /// The positions before a mistake where one other move seems to be the only right one.
    pub(crate) fn possible_puzzles(&self) -> Result<Vec<usize>, CoreError> {
        let known: Vec<Found> = self.found.iter().map_while(Clone::clone).collect();
        possible_puzzles(&self.game, &known)
    }

    fn is_white_to_move(&self, ply: usize) -> bool {
        self.fens[ply].contains(" w ")
    }

    /// What the first look found in a position.
    pub(crate) fn fill(&mut self, ply: usize, answer: Answer) {
        self.engine.clone_from(&answer.engine);
        self.found[ply] = Found::from_lines(self.lines(ply, answer));
    }

    /// What a closer look found beside the best line.
    pub(crate) fn add_others(&mut self, ply: usize, answer: Answer) {
        let lines = self.lines(ply, answer);
        self.put_behind(ply, lines);
    }

    /// What the closest look found where there may be a puzzle.
    pub(crate) fn check_puzzle(&mut self, ply: usize, answer: Answer) {
        let lines = self.lines(ply, answer);
        if has_one_answer(&lines, self.is_white_to_move(ply)) {
            self.ambiguous.remove(&ply);
        } else {
            self.ambiguous.insert(ply);
        }
        self.put_behind(ply, lines);
    }

    fn put_behind(&mut self, ply: usize, others: Vec<Line>) {
        let is_white_to_move = self.is_white_to_move(ply);
        if let Some(found) = &mut self.found[ply] {
            found.add_others(others, is_white_to_move);
        }
    }

    fn lines(&self, ply: usize, answer: Answer) -> Vec<Line> {
        let fen = &self.fens[ply];
        let is_white_to_move = self.is_white_to_move(ply);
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
        lines.collect()
    }
}
