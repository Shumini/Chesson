//! The review of the game that the player has open (UF-03). It works on a thread of its own.

use std::{
    fmt::{self, Debug, Formatter},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use chesson_analysis::{GameReview, Insight, SCORING_VERSION};
use chesson_core::{CoreError, Opening, ParsedGame, theory};
use chesson_engine::Urgency;
use chesson_store::{Effort, MadeWith, Pass, Search, StoreError, StoredReview};
use tracing::warn;

use crate::{ReviewError, Reviewer, Sheet};

type Save =
    dyn Fn(i64, &MadeWith, &GameReview, &[Insight]) -> Result<bool, StoreError> + Send + Sync;

/// One game at a time, reviewed as soon as it is opened. Clones are the same session.
#[derive(Clone)]
pub struct Session(Arc<Shared>);

struct Shared {
    reviewer: Reviewer,
    save: Box<Save>,
    on_change: Box<dyn Fn() + Send + Sync>,
    open: Mutex<Option<Open>>,
}

struct Open {
    /// With the quick review, whichever is shown.
    opened: Opened,
    deep: Option<Deep>,
    shown: Pass,
    pgn: String,
    sheet: Sheet,
    is_unwanted: Arc<AtomicBool>,
}

/// The deep review of the game that is open.
struct Deep {
    effort: Effort,
    review: GameReview,
    insights: Vec<Insight>,
}

/// The reviews that the library has of a game.
#[derive(Debug, Clone, Default)]
pub struct Stored {
    /// The quick one.
    pub quick: Option<StoredReview>,
    /// The deep one.
    pub deep: Option<StoredReview>,
}

/// The game that is open, and its review as far as it goes.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The game's number in the library.
    pub id: i64,
    /// Its moves.
    pub game: Arc<ParsedGame>,
    /// The opening it reached.
    pub opening: Option<Opening>,
    /// How many of its half-moves are known theory.
    pub known_plies: usize,
    /// Which of its reviews this is.
    pub pass: Pass,
    /// How far the deep review searched, if there is one.
    pub deep: Option<Effort>,
    /// What is known without a gap from the start.
    pub review: GameReview,
    /// What there is to say about these moves, by their half-move.
    pub insights: Vec<Insight>,
    /// How many positions are known.
    pub done: usize,
    /// How many there are.
    pub of: usize,
    /// Whether there is more to come.
    pub status: Status,
}

/// How a review goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// The engines are at work.
    Reviewing,
    /// Every position is known.
    Done,
    /// The engine failed. What was found stays, and [`Session::open`] goes on from there.
    Stopped {
        /// Why.
        reason: String,
        /// The last lines the engine wrote about itself.
        last_words: Vec<String>,
    },
}

impl Opened {
    /// The first half-move that no known opening has, counted from 1. `None` if the game ended before one.
    pub fn leaves_theory_at(&self) -> Option<usize> {
        (self.known_plies < self.game.moves.len()).then_some(self.known_plies + 1)
    }
}

impl Debug for Session {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let opened = self.opened();
        f.debug_struct("Session")
            .field("opened", &opened.map(|opened| (opened.id, opened.status)))
            .finish_non_exhaustive()
    }
}

impl Session {
    /// `save` keeps a finished review. `on_change` is called whenever [`Self::opened`] has something new.
    pub fn new(
        reviewer: Reviewer,
        save: impl Fn(i64, &MadeWith, &GameReview, &[Insight]) -> Result<bool, StoreError>
        + Send
        + Sync
        + 'static,
        on_change: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(Shared {
            reviewer,
            save: Box::new(save),
            on_change: Box::new(on_change),
            open: Mutex::default(),
        }))
    }

    /// Opens a game, with its deep review if it has one, or else the quick one. Without a quick one, that starts, before
    /// those in the background. If the game is open already, everything stays as it is, but a review that stopped goes
    /// on, and a new deep one is shown.
    ///
    /// # Errors
    /// Fails if the PGN isn't one game of standard chess.
    pub fn open(&self, id: i64, pgn: &str, stored: Stored) -> Result<(), ReviewError> {
        let mut open = self.0.open();
        let same = open.take_if(|open| open.opened.id == id && open.pgn == pgn);
        let next = if let Some(mut same) = same {
            same.take_deep(stored.deep)?;
            if !matches!(same.opened.status, Status::Stopped { .. }) {
                *open = Some(same);
                drop(open);
                (self.0.on_change)();
                return Ok(());
            }
            Open {
                opened: Opened {
                    status: Status::Reviewing,
                    ..same.opened
                },
                is_unwanted: Arc::default(),
                ..same
            }
        } else {
            Open::new(id, pgn, stored)?
        };
        if let Some(before) = open.replace(next) {
            before.is_unwanted.store(true, Ordering::Relaxed);
        }
        if let Some(open) = &*open
            && open.opened.status == Status::Reviewing
        {
            let (shared, sheet) = (Arc::clone(&self.0), open.sheet.clone());
            let is_unwanted = Arc::clone(&open.is_unwanted);
            thread::spawn(move || shared.work(id, sheet, &is_unwanted));
        }
        drop(open);
        (self.0.on_change)();
        Ok(())
    }

    /// The game that is open, with the review that is shown.
    pub fn opened(&self) -> Option<Opened> {
        self.0.open().as_ref().map(Open::shown)
    }

    /// Shows this review of the game that is open from now on. Without a deep one, it stays the quick one.
    pub fn show(&self, pass: Pass) {
        if let Some(open) = &mut *self.0.open() {
            open.shown = pass;
        }
        (self.0.on_change)();
    }

    /// Shows a deep review that was made in the background, if its game is still open. Doesn't call `on_change`.
    ///
    /// # Errors
    /// Fails if it isn't one of that game.
    pub fn take_deep(&self, id: i64, deep: StoredReview) -> Result<(), ReviewError> {
        if let Some(open) = &mut *self.0.open()
            && open.opened.id == id
        {
            open.take_deep(Some(deep))?;
        }
        Ok(())
    }
}

impl Open {
    /// A game that was opened. A review by another version of the scoring doesn't count.
    fn new(id: i64, pgn: &str, stored: Stored) -> Result<Self, ReviewError> {
        let sheet = Sheet::new(pgn)?;
        let game = sheet.game();
        let theory = theory(game.keys());
        let of = sheet.positions();
        let (review, done, status) = match stored.quick.filter(|quick| counts(quick, of)) {
            Some(quick) => (quick.review, of, Status::Done),
            None => (sheet.review()?, sheet.done(), Status::Reviewing),
        };
        let mut open = Self {
            opened: Opened {
                id,
                known_plies: theory.known_plies,
                opening: theory.opening,
                game: Arc::new(game.clone()),
                pass: Pass::Quick,
                deep: None,
                insights: sheet.insights(&review)?,
                review,
                done,
                of,
                status,
            },
            deep: None,
            shown: Pass::Quick,
            pgn: pgn.to_owned(),
            sheet,
            is_unwanted: Arc::default(),
        };
        open.take_deep(stored.deep)?;
        Ok(open)
    }

    /// Shows this deep review, unless it is the one that is there already.
    fn take_deep(&mut self, stored: Option<StoredReview>) -> Result<(), ReviewError> {
        let Some(StoredReview { made_with, review }) =
            stored.filter(|deep| counts(deep, self.opened.of))
        else {
            return Ok(());
        };
        let Search::Deep(effort) = made_with.search else {
            return Ok(());
        };
        let known = self.deep.as_ref();
        if known.is_none_or(|deep| (deep.effort, &deep.review) != (effort, &review)) {
            let insights = self.sheet.insights(&review)?;
            self.deep = Some(Deep {
                effort,
                review,
                insights,
            });
            self.shown = Pass::Deep;
        }
        Ok(())
    }

    fn shown(&self) -> Opened {
        let quick = Opened {
            deep: self.deep.as_ref().map(|deep| deep.effort),
            ..self.opened.clone()
        };
        match &self.deep {
            Some(deep) if self.shown == Pass::Deep => Opened {
                pass: Pass::Deep,
                review: deep.review.clone(),
                insights: deep.insights.clone(),
                done: quick.of,
                status: Status::Done,
                ..quick
            },
            _ => quick,
        }
    }
}

impl Shared {
    fn open(&self) -> MutexGuard<'_, Option<Open>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts a review in the library. If that fails, the player can look at it all the same, and the next time it is made
    /// again.
    fn keep(&self, id: i64, made_with: &MadeWith, review: &GameReview, insights: &[Insight]) {
        if let Err(e) = (self.save)(id, made_with, review, insights) {
            warn!("the review of game {id} is not kept: {e}");
        }
    }

    /// Reviews the game until it is done, the engine fails or another game is opened.
    fn work(&self, id: i64, mut sheet: Sheet, is_unwanted: &AtomicBool) {
        let result = self.reviewer.fill(
            &mut sheet,
            Urgency::Now,
            &|| is_unwanted.load(Ordering::Relaxed),
            &mut |sheet| self.note(sheet, is_unwanted, Status::Reviewing),
        );
        let status = match result {
            Ok(()) => Status::Done,
            Err(ReviewError::Cancelled) => return,
            Err(e) => {
                warn!("review of game {id}: {e}");
                let reason = e.to_string();
                let last_words = match e {
                    ReviewError::EngineStopped { last_words } => last_words,
                    _ => Vec::new(),
                };
                Status::Stopped { reason, last_words }
            }
        };
        if status == Status::Done
            && let (Some(made_with), Ok((review, insights))) = (sheet.made_with(), judged(&sheet))
        {
            self.keep(id, &made_with, &review, &insights);
        }
        self.note(&sheet, is_unwanted, status);
    }

    fn note(&self, sheet: &Sheet, is_unwanted: &AtomicBool, status: Status) {
        let Ok((review, insights)) = judged(sheet) else {
            return;
        };
        {
            let mut open = self.open();
            // Asked with the lock held, so that it can't be about another game.
            let Some(open) = open
                .as_mut()
                .filter(|_| !is_unwanted.load(Ordering::Relaxed))
            else {
                return;
            };
            open.opened.review = review;
            open.opened.insights = insights;
            open.opened.done = sheet.done();
            open.opened.status = status;
            open.sheet = sheet.clone();
        }
        (self.on_change)();
    }
}

/// Whether this review is one of a game with so many positions, by the present rules.
fn counts(stored: &StoredReview, positions: usize) -> bool {
    stored.made_with.scoring_version == SCORING_VERSION
        && stored.review.positions.len() == positions
}

fn judged(sheet: &Sheet) -> Result<(GameReview, Vec<Insight>), CoreError> {
    let review = sheet.review()?;
    let insights = sheet.insights(&review)?;
    Ok((review, insights))
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use chesson_analysis::{Eval, Label};

    use super::*;
    use crate::testing::{Gate, Scripted};

    const PGN: &str = "1. e4 e5 2. Nf3 a5 3. Bc4 *";

    /// A session, and what it kept.
    fn start(searcher: Scripted) -> (Session, mpsc::Receiver<(i64, GameReview)>) {
        let (sender, kept) = mpsc::channel();
        let save = move |game, _: &MadeWith, review: &GameReview, _: &[Insight]| {
            sender.send((game, review.clone())).unwrap();
            Ok(true)
        };
        (Session::new(Reviewer::new(searcher), save, || {}), kept)
    }

    fn made_with() -> MadeWith {
        let method = crate::QUICK;
        MadeWith {
            scoring_version: SCORING_VERSION,
            engine: String::new(),
            search: method.search,
            lines: method.lines(),
            hash_mb: method.first.hash_mb,
        }
    }

    fn deep(effort: Effort) -> MadeWith {
        MadeWith {
            search: Search::Deep(effort),
            ..made_with()
        }
    }

    fn quick(review: GameReview) -> Stored {
        Stored {
            quick: Some(StoredReview {
                made_with: made_with(),
                review,
            }),
            deep: None,
        }
    }

    fn wait_for(session: &Session, is_so: impl Fn(&Opened) -> bool) -> Opened {
        for _ in 0..4000 {
            if let Some(opened) = session.opened().filter(&is_so) {
                return opened;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("never: {:?}", session.opened());
    }

    // Verifies: FR-REV-01, FR-REV-13
    #[test]
    fn a_game_is_reviewed_when_it_is_opened() {
        let gate = Arc::new(Gate::default());
        let searcher = Scripted::behind(&gate);
        let asked = searcher.asked();
        let (session, kept) = start(searcher);
        session.open(7, PGN, Stored::default()).unwrap();
        gate.open(2);
        let half = wait_for(&session, |opened| opened.done == 2);
        assert_eq!(half.leaves_theory_at(), Some(4));
        assert_eq!((half.of, half.status), (6, Status::Reviewing));
        assert_eq!(half.review.positions.len(), 2);
        assert_eq!(half.opening.unwrap().eco, "C40");

        // Opening it again doesn't start again.
        session.open(7, PGN, Stored::default()).unwrap();
        gate.open(99);
        let done = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(done.review.positions.len(), 6);
        let (id, review) = kept.recv_timeout(Duration::from_secs(9)).unwrap();
        assert_eq!((id, &review), (7, &done.review));
        assert_eq!(asked.lock().unwrap().len(), 6);

        // With a review from the library there is nothing to do, unless the game goes on by now.
        let stored = quick(review);
        session.open(8, PGN, stored.clone()).unwrap();
        assert_eq!(session.opened().unwrap().status, Status::Done);
        assert_eq!(asked.lock().unwrap().len(), 6);
        session.open(8, "1. e4 e5 *", stored).unwrap();
        let shorter = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(shorter.of, 3);
    }

    // Verifies: FR-REV-01
    #[test]
    fn another_game_takes_the_place_of_the_first() {
        let gate = Arc::new(Gate::default());
        let (session, kept) = start(Scripted::behind(&gate));
        session.open(1, PGN, Stored::default()).unwrap();
        gate.open(1);
        wait_for(&session, |opened| opened.done == 1);
        session.open(2, "1. d4 *", Stored::default()).unwrap();
        gate.open(99);
        let done = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!((done.id, done.of), (2, 2));
        assert_eq!(kept.recv_timeout(Duration::from_secs(9)).unwrap().0, 2);
        assert!(session.open(3, "1. e5 *", Stored::default()).is_err());
    }

    // Verifies: FR-REV-03
    #[test]
    fn a_review_by_other_rules_is_made_again() {
        let (session, kept) = start(Scripted::default());
        session.open(1, PGN, Stored::default()).unwrap();
        let (_, review) = kept.recv_timeout(Duration::from_secs(9)).unwrap();
        let mut stored = quick(review.clone());
        let by_same_rules = stored.quick.as_mut().unwrap();
        by_same_rules.review.positions[1]
            .played
            .as_mut()
            .unwrap()
            .label = Label::Brilliant;

        // By the same rules, it stays as it is.
        session.open(2, PGN, stored.clone()).unwrap();
        let mut by_other_rules = stored.quick.unwrap();
        assert_eq!(session.opened().unwrap().review, by_other_rules.review);
        by_other_rules.made_with.scoring_version -= 1;
        let deep = Some(StoredReview {
            made_with: deep(Effort::Depth(22)),
            ..by_other_rules.clone()
        });
        let stored = Stored {
            quick: Some(by_other_rules),
            deep,
        };
        session.open(3, PGN, stored).unwrap();
        let again = kept.recv_timeout(Duration::from_secs(9)).unwrap();
        assert_eq!(again, (3, review));
    }

    // Verifies: FR-REV-10
    #[test]
    fn the_deepest_review_is_shown_until_the_player_switches() {
        let gate = Arc::new(Gate::default());
        let (session, _kept) = start(Scripted::behind(&gate));
        session.open(1, PGN, Stored::default()).unwrap();
        gate.open(99);
        let first = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!((first.pass, first.deep), (Pass::Quick, None));
        // There is no other one yet.
        session.show(Pass::Deep);
        assert_eq!(session.opened().unwrap().pass, Pass::Quick);
        session.show(Pass::Quick);

        let mut better = first.review.clone();
        better.positions[1].white_win += 1.0;
        let deeper = |effort| StoredReview {
            made_with: deep(effort),
            review: better.clone(),
        };
        let effort = Effort::Depth(22);
        session.take_deep(2, deeper(effort)).unwrap();
        assert_eq!(session.opened().unwrap().deep, None, "of another game");
        session.take_deep(1, deeper(effort)).unwrap();
        let opened = session.opened().unwrap();
        assert_eq!((opened.pass, opened.deep), (Pass::Deep, Some(effort)));
        assert_eq!(opened.review, better);
        assert_eq!(opened.insights.len(), 6);

        session.show(Pass::Quick);
        // The game is opened again, and the player's choice stays.
        let stored = Stored {
            deep: Some(deeper(effort)),
            ..quick(first.review.clone())
        };
        session.open(1, PGN, stored.clone()).unwrap();
        let opened = session.opened().unwrap();
        assert_eq!((opened.pass, opened.deep), (Pass::Quick, Some(effort)));
        assert_eq!(opened.review, first.review);

        // From the library, it is the deep one again, also while the quick one is made.
        gate.close();
        session.open(2, PGN, stored.clone()).unwrap();
        assert_eq!(session.opened().unwrap().pass, Pass::Deep);
        let without_quick = Stored {
            quick: None,
            ..stored
        };
        session.open(3, PGN, without_quick).unwrap();
        let opened = session.opened().unwrap();
        assert_eq!((opened.pass, opened.status), (Pass::Deep, Status::Done));
        session.show(Pass::Quick);
        assert_eq!(session.opened().unwrap().status, Status::Reviewing);
    }

    // Verifies: FR-REV-07
    #[test]
    fn what_there_is_to_say_grows_with_the_review() {
        let gate = Arc::new(Gate::default());
        let (session, _kept) = start(Scripted::behind(&gate));
        session.open(1, PGN, Stored::default()).unwrap();
        gate.open(3);
        let some = wait_for(&session, |opened| opened.done == 3);
        assert_eq!(some.insights.len(), some.review.positions.len());
        gate.open(99);
        let done = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(done.insights.len(), 6);
        // The same comes out for a review from the library.
        let stored = quick(done.review.clone());
        session.open(2, PGN, Stored::default()).unwrap();
        session.open(1, PGN, stored).unwrap();
        assert_eq!(session.opened().unwrap().insights, done.insights);
    }

    // Verifies: NFR-REL-02, UF-03
    #[test]
    fn a_review_that_stopped_goes_on_where_it_was() {
        // The second run of positions begins after 16 of them.
        let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 *";
        let searcher = Scripted::stopping_after(18);
        let asked = searcher.asked();
        let (session, kept) = start(searcher);
        session.open(1, pgn, Stored::default()).unwrap();
        let stopped = |opened: &Opened| matches!(opened.status, Status::Stopped { .. });
        let half = wait_for(&session, stopped);
        assert_eq!((half.done, half.review.positions.len()), (18, 18));
        let Status::Stopped { last_words, .. } = half.status else {
            unreachable!();
        };
        assert_eq!(last_words, ["out of ideas"]);
        assert!(kept.try_recv().is_err());

        session.open(1, pgn, Stored::default()).unwrap();
        let done = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(done.done, 20);
        // It goes on with the whole second run, and not with the first one.
        let asked = asked.lock().unwrap();
        let plies = asked[18..22].iter().map(|question| question.moves.len());
        assert_eq!(plies.collect::<Vec<_>>(), [16, 17, 18, 19]);
        assert!(asked[22..].iter().all(|question| question.moves.len() < 19));
    }

    // Verifies: FR-REV-20
    #[test]
    fn the_review_is_written_beside_the_moves() {
        use chesson_core::GameTree;

        let (session, _kept) = start(Scripted::default());
        let pgn =
            "[White \"Ann\"]\n\n1. e4 { [%clk 0:05:00] Best by test } e5 (1... c5) 2. Nf3 a5 *";
        session.open(1, pgn, Stored::default()).unwrap();
        let mut review = wait_for(&session, |opened| opened.status == Status::Done).review;
        let mut judge = |ply: usize, label| {
            let position = &mut review.positions[ply];
            position.played.as_mut().unwrap().label = label;
        };
        judge(1, Label::Best);
        judge(2, Label::Good);
        judge(3, Label::Brilliant);
        judge(4, Label::Blunder);
        for (position, score) in review.positions[1..].iter_mut().zip([
            Eval::Cp(35),
            Eval::Cp(-7),
            Eval::Mate(-3),
            Eval::Mate(2),
        ]) {
            position.found.score = score;
        }
        review.positions[3].found.lines[0].moves = vec!["b8c6".to_owned(), "f1b5".to_owned()];

        let before = GameTree::from_pgn(pgn).unwrap().tree;
        let mut tree = before.clone();
        crate::annotate(&mut tree, &review).unwrap();
        let written = tree.to_pgn();
        let moves = written.split("\n\n").nth(1).unwrap();
        assert_eq!(
            moves.split_whitespace().collect::<Vec<_>>().join(" "),
            "1. e4 { [%clk 0:05:00] [%eval 0.35] Best by test } 1... e5 { [%eval -0.07] } (1... c5) \
             2. Nf3 $3 { [%eval #-3] } 2... a5 $4 { [%eval #2] } (2... Nc6 3. Bb5) *"
        );
        // Written twice, it is the same. Read again, it is the same game.
        let mut again = GameTree::from_pgn(&written).unwrap().tree;
        let game = |tree: &GameTree| tree.to_game().unwrap().1;
        assert_eq!(game(&again), game(&tree));
        assert_eq!(game(&before).moves, game(&again).moves);
        crate::annotate(&mut again, &review).unwrap();
        assert_eq!(again.to_pgn(), written);
    }
}
