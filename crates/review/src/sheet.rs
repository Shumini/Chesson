//! A game and what the engines found in it so far.

use std::collections::{BTreeMap, BTreeSet};

use chesson_analysis::{
    Eval, Found, GameReview, Insight, Line, SCORING_VERSION, SecondLooks, has_one_answer, insights,
    possible_puzzles, review, second_looks,
};
use chesson_core::{CoreError, GameTree, ParsedGame, standing};
use chesson_engine::{Answer, Question, Run, Score, Spent};
use chesson_store::{Draft, Look, MadeWith, Search};

use crate::{Method, method::closer_share};

/// How many half-moves of a line are kept. More than anyone follows in a review, and it adds up in a big library.
const LINE_MOVES: usize = 10;
/// How many positions an engine searches one after another without forgetting. More of them are not judged better, and
/// fewer engines could share a game.
pub(crate) const RUN: usize = 16;

/// A game with a place for every position.
#[derive(Debug, Clone)]
pub struct Sheet {
    game: ParsedGame,
    fens: Vec<String>,
    found: Vec<Option<Found>>,
    /// The positions in which the closest look saw more than one good move.
    ambiguous: BTreeSet<usize>,
    method: Option<Method>,
    /// How many of the closer looks that take long are over, and how many there are. A guess until that is known.
    closer: (usize, usize),
    /// What closer looks found before the app was closed.
    known: BTreeMap<(Look, usize), Vec<Line>>,
    /// Whether some of it was found before the app was closed, and no engine has answered since.
    is_taken_up: bool,
    /// What the looks of a deep review found, one after another, so that it can be kept.
    notes: Vec<Draft>,
    /// Whether nothing is left to find out.
    is_complete: bool,
    engine: String,
    /// What all searches took.
    spent: Spent,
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
            closer: (0, 0),
            known: BTreeMap::new(),
            is_taken_up: false,
            notes: Vec::new(),
            is_complete: false,
            engine: String::new(),
            spent: Spent::default(),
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

    /// How much of the work is done, from 0 to 1.
    pub fn share(&self) -> f64 {
        if self.is_complete {
            return 1.0;
        }
        let part = |(done, of): (usize, usize)| {
            // No game has so many positions that this loses anything.
            #[allow(clippy::cast_precision_loss)]
            let part = done as f64 / of.max(1) as f64;
            part
        };
        let closer_share = self
            .method
            .map_or(0.0, |method| closer_share(method.search));
        part((self.done(), self.positions())) * (1.0 - closer_share)
            + part(self.closer) * closer_share
    }

    /// What the engines did for it.
    pub fn spent(&self) -> Spent {
        self.spent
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
            search: method.search,
            lines: method.lines(),
            hash_mb: method.first.hash_mb,
        })
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.is_complete
    }

    /// So many closer looks that take long are to come.
    pub(crate) fn expect_closer(&mut self, looks: usize) {
        self.closer = (0, looks);
    }

    /// Nothing is left to find out.
    pub(crate) fn complete(&mut self) {
        self.is_complete = true;
    }

    /// Answers to another method don't go together with those there are.
    pub(crate) fn use_method(&mut self, method: Method) {
        if self.method.is_some_and(|before| before != method) {
            self.start_again();
        }
        self.method = Some(method);
    }

    /// Forgets what engines have found.
    fn start_again(&mut self) {
        for found in &mut self.found {
            // What is known without an engine stays.
            found.take_if(|found| !found.lines.is_empty());
        }
        self.ambiguous.clear();
        self.closer = (0, 0);
        self.known.clear();
        self.is_taken_up = false;
        self.notes.clear();
        self.is_complete = false;
    }

    /// Whether a review can go on in the middle of a run. A quick one can't, because it is to be the same everywhere.
    fn is_deep(&self) -> bool {
        self.method
            .is_some_and(|method| matches!(method.search, Search::Deep(_)))
    }

    /// What was found for a deep review since it was begun or taken up.
    pub(crate) fn notes(&self) -> &[Draft] {
        &self.notes
    }

    /// Takes up what was found for a deep review with this method before.
    pub(crate) fn take_up(&mut self, method: Method, drafts: Vec<Draft>) {
        self.use_method(method);
        for draft in drafts {
            self.engine = draft.engine;
            self.is_taken_up = true;
            if draft.look != Look::First {
                self.known.insert((draft.look, draft.ply), draft.lines);
            } else if let Some(place) = self.found.get_mut(draft.ply)
                && place.is_none()
            {
                *place = Found::from_lines(draft.lines);
            }
        }
        // The first look says how many there are, and until all of it is known a third of the positions is a good guess.
        let looks = self.known.len();
        self.closer = (looks, looks.max(self.found.len() / 3));
    }

    /// What this look found in a position before the app was closed.
    pub(crate) fn known(&self, look: Look, ply: usize) -> Option<Vec<Line>> {
        self.known.get(&(look, ply)).cloned()
    }

    /// Reads what an engine answered. `None` if another engine has found what there is so far, such as before an update
    /// of the app. Their scores don't compare, so all of that is forgotten.
    pub(crate) fn read(
        &mut self,
        look: Option<Look>,
        ply: usize,
        answer: Answer,
    ) -> Option<Vec<Line>> {
        self.spent += answer.spent;
        if std::mem::take(&mut self.is_taken_up) && self.engine != answer.engine {
            self.start_again();
            return None;
        }
        self.engine.clone_from(&answer.engine);
        let lines = self.playable(ply, answer);
        if let Some(look) = look.filter(|_| self.is_deep()) {
            self.notes.push(Draft {
                look,
                ply,
                engine: self.engine.clone(),
                lines: lines.clone(),
            });
        }
        Some(lines)
    }

    /// The positions that are still open, in runs. In a quick review, all of a run is searched again, because what the
    /// engine finds in a position depends on the others.
    pub(crate) fn open_runs(&self) -> Vec<Run> {
        let is_deep = self.is_deep();
        let plies: Vec<usize> = (0..self.found.len()).collect();
        plies
            .chunks(RUN)
            .filter(|run| run.iter().any(|&ply| self.found[ply].is_none()))
            .map(|run| {
                let is_asked = |ply: usize| match &self.found[ply] {
                    None => true,
                    // Where the game is over, there is nothing to ask.
                    Some(found) => !is_deep && !found.lines.is_empty(),
                };
                let plies = run.iter().filter(|&&ply| is_asked(ply));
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
    pub(crate) fn fill(&mut self, ply: usize, lines: Vec<Line>) {
        self.found[ply] = Found::from_lines(lines);
    }

    /// What a closer look that takes long found beside the best line.
    pub(crate) fn add_searched(&mut self, ply: usize, lines: Vec<Line>) {
        self.closer.0 += 1;
        self.add_others(ply, lines);
    }

    /// What the closest look found where there may be a puzzle.
    pub(crate) fn check_puzzle(&mut self, ply: usize, lines: Vec<Line>) {
        // The quick review expects no such look, and they are few.
        self.closer.0 = (self.closer.0 + 1).min(self.closer.1);
        if has_one_answer(&lines, self.is_white_to_move(ply)) {
            self.ambiguous.remove(&ply);
        } else {
            self.ambiguous.insert(ply);
        }
        self.add_others(ply, lines);
    }

    /// What a closer look found beside the best line.
    pub(crate) fn add_others(&mut self, ply: usize, others: Vec<Line>) {
        let is_white_to_move = self.is_white_to_move(ply);
        if let Some(found) = &mut self.found[ply] {
            found.add_others(others, is_white_to_move);
        }
    }

    /// The lines as far as they can be played, scored for White.
    fn playable(&self, ply: usize, answer: Answer) -> Vec<Line> {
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
