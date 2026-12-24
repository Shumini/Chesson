//! An engine that isn't one: it answers at once, always the same, for tests.
#![allow(clippy::unwrap_used, reason = "only for tests")]

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use chesson_core::{legal_moves, position_key};
use chesson_engine::{
    Answer, Failure, Line, PoolError, Question, Recipe, Score, Searcher, Urgency,
};

/// Answers with the first legal moves of each position, and an evaluation that depends on nothing but the position.
#[derive(Debug, Default)]
pub struct Scripted {
    asked: Arc<Mutex<Vec<Question>>>,
    /// After how many answers it stops, each time it is asked.
    stops_after: Option<usize>,
    gate: Option<Arc<Gate>>,
}

/// Holds the answers of a [`Scripted`] engine back until a test lets them through.
#[derive(Debug, Default)]
pub struct Gate(AtomicUsize);

impl Gate {
    /// Lets so many more answers through.
    pub fn open(&self, answers: usize) {
        self.0.fetch_add(answers, Ordering::Relaxed);
    }

    /// Whether there is one that may pass.
    fn pass(&self) -> bool {
        let one_less = |open: usize| open.checked_sub(1);
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, one_less)
            .is_ok()
    }
}

impl Scripted {
    /// Gives so many answers each time it is asked, and then fails as an engine does that has crashed twice.
    pub fn stopping_after(answers: usize) -> Self {
        Self {
            stops_after: Some(answers),
            ..Self::default()
        }
    }

    /// Answers only as often as the gate lets it.
    pub fn behind(gate: &Arc<Gate>) -> Self {
        Self {
            gate: Some(Arc::clone(gate)),
            ..Self::default()
        }
    }

    /// What it was asked so far.
    pub fn asked(&self) -> Arc<Mutex<Vec<Question>>> {
        Arc::clone(&self.asked)
    }
}

impl Searcher for Scripted {
    fn search(
        &self,
        questions: Vec<(usize, Question)>,
        recipe: Recipe,
        _: Urgency,
        is_cancelled: &dyn Fn() -> bool,
        on_answer: &mut dyn FnMut(usize, Answer),
    ) -> Result<(), PoolError> {
        for (given, (index, question)) in questions.into_iter().enumerate() {
            while !self.gate.as_ref().is_none_or(|gate| gate.pass()) {
                if is_cancelled() {
                    return Err(PoolError::Cancelled);
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            if is_cancelled() {
                return Err(PoolError::Cancelled);
            }
            if self.stops_after == Some(given) {
                return Err(PoolError::Failed {
                    failure: Failure::Crashed,
                    last_words: vec!["out of ideas".to_owned()],
                });
            }
            let fen = question.standing().unwrap().fen;
            let best = i32::try_from(position_key(&fen).unwrap() % 400).unwrap() - 200;
            let moves = legal_moves(&fen).unwrap();
            let lines = (0..)
                .zip(moves)
                .take(recipe.lines as usize)
                .map(|(rank, mv)| Line {
                    score: Score::Cp(best - rank * 60),
                    depth: 12,
                    moves: vec![mv.uci],
                });
            let answer = Answer {
                lines: lines.collect(),
                engine: "Scripted 1".to_owned(),
            };
            self.asked.lock().unwrap().push(question);
            on_answer(index, answer);
        }
        Ok(())
    }

    fn hold_back(&self, _: bool) {}
}
