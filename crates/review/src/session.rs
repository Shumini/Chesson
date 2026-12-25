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
use chesson_store::{MadeWith, StoreError, StoredReview};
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
    opened: Opened,
    pgn: String,
    sheet: Sheet,
    is_unwanted: Arc<AtomicBool>,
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

    /// Opens a game, with its review if it has one. Otherwise the review starts, before those in the background. If the
    /// game is open already, everything stays as it is, but a review that stopped goes on.
    ///
    /// # Errors
    /// Fails if the PGN isn't one game of standard chess.
    pub fn open(
        &self,
        id: i64,
        pgn: &str,
        stored: Option<StoredReview>,
    ) -> Result<(), ReviewError> {
        let mut open = self.0.open();
        let same = open.take_if(|open| open.opened.id == id && open.pgn == pgn);
        let next = if let Some(same) = same {
            if !matches!(same.opened.status, Status::Stopped { .. }) {
                *open = Some(same);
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
            let (next, judged_again) = Open::new(id, pgn, stored)?;
            if let Some(made_with) = judged_again {
                self.0
                    .keep(id, &made_with, &next.opened.review, &next.opened.insights);
            }
            next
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

    /// The game that is open.
    pub fn opened(&self) -> Option<Opened> {
        self.0.open().as_ref().map(|open| open.opened.clone())
    }
}

impl Open {
    /// A game that was opened. If the rules for the labels have changed since its review was made, the moves are judged
    /// again by what the engine found then, and what the review is now made with comes along, so that it can be kept.
    fn new(
        id: i64,
        pgn: &str,
        stored: Option<StoredReview>,
    ) -> Result<(Self, Option<MadeWith>), ReviewError> {
        let sheet = Sheet::new(pgn)?;
        let game = sheet.game();
        let theory = theory(game.keys());
        let of = sheet.positions();
        let mut judged_again = None;
        let (review, done, status) = match stored {
            Some(StoredReview { made_with, review }) if review.positions.len() == of => {
                let review = if made_with.scoring_version == SCORING_VERSION {
                    review
                } else {
                    judged_again = Some(MadeWith {
                        scoring_version: SCORING_VERSION,
                        ..made_with
                    });
                    let found = review.positions.into_iter().map(|position| position.found);
                    chesson_analysis::review(game, &found.collect::<Vec<_>>())?
                };
                (review, of, Status::Done)
            }
            _ => (sheet.review()?, sheet.done(), Status::Reviewing),
        };
        let open = Self {
            opened: Opened {
                id,
                known_plies: theory.known_plies,
                opening: theory.opening,
                game: Arc::new(game.clone()),
                insights: sheet.insights(&review)?,
                review,
                done,
                of,
                status,
            },
            pgn: pgn.to_owned(),
            sheet,
            is_unwanted: Arc::default(),
        };
        Ok((open, judged_again))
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
        start_with(searcher, |_| {})
    }

    /// The same, with what it does with the tactics it keeps.
    fn start_with(
        searcher: Scripted,
        on_insights: impl Fn(&[Insight]) + Send + Sync + 'static,
    ) -> (Session, mpsc::Receiver<(i64, GameReview)>) {
        let (sender, kept) = mpsc::channel();
        let save = move |game, _: &MadeWith, review: &GameReview, insights: &[Insight]| {
            on_insights(insights);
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
            nodes: method.nodes(),
            lines: method.lines(),
            hash_mb: method.first.hash_mb,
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
        session.open(7, PGN, None).unwrap();
        gate.open(2);
        let half = wait_for(&session, |opened| opened.done == 2);
        assert_eq!(half.leaves_theory_at(), Some(4));
        assert_eq!((half.of, half.status), (6, Status::Reviewing));
        assert_eq!(half.review.positions.len(), 2);
        assert_eq!(half.opening.unwrap().eco, "C40");

        // Opening it again doesn't start again.
        session.open(7, PGN, None).unwrap();
        gate.open(99);
        let done = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(done.review.positions.len(), 6);
        let (id, review) = kept.recv_timeout(Duration::from_secs(9)).unwrap();
        assert_eq!((id, &review), (7, &done.review));
        assert_eq!(asked.lock().unwrap().len(), 6);

        // With a review from the library there is nothing to do, unless the game goes on by now.
        let stored = StoredReview {
            made_with: made_with(),
            review,
        };
        session.open(8, PGN, Some(stored.clone())).unwrap();
        assert_eq!(session.opened().unwrap().status, Status::Done);
        assert_eq!(asked.lock().unwrap().len(), 6);
        session.open(8, "1. e4 e5 *", Some(stored)).unwrap();
        let shorter = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(shorter.of, 3);
    }

    // Verifies: FR-REV-01
    #[test]
    fn another_game_takes_the_place_of_the_first() {
        let gate = Arc::new(Gate::default());
        let (session, kept) = start(Scripted::behind(&gate));
        session.open(1, PGN, None).unwrap();
        gate.open(1);
        wait_for(&session, |opened| opened.done == 1);
        session.open(2, "1. d4 *", None).unwrap();
        gate.open(99);
        let done = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!((done.id, done.of), (2, 2));
        assert_eq!(kept.recv_timeout(Duration::from_secs(9)).unwrap().0, 2);
        assert!(session.open(3, "1. e5 *", None).is_err());
    }

    // Verifies: FR-REV-03, FR-REV-21
    #[test]
    fn a_review_by_older_rules_is_judged_again() {
        let searcher = Scripted::default();
        let asked = searcher.asked();
        let (sender, tactics) = mpsc::channel();
        let (session, kept) = start_with(searcher, move |insights| {
            sender.send(insights.to_vec()).unwrap();
        });
        session.open(1, PGN, None).unwrap();
        let first = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(tactics.recv().unwrap(), first.insights);
        let (_, review) = kept.recv_timeout(Duration::from_secs(9)).unwrap();
        let mut old = StoredReview {
            made_with: made_with(),
            review: review.clone(),
        };
        old.review.positions[1].played.as_mut().unwrap().label = Label::Brilliant;
        let questions = asked.lock().unwrap().len();

        // By the same rules, it stays as it is.
        session.open(2, PGN, Some(old.clone())).unwrap();
        assert_eq!(session.opened().unwrap().review, old.review);
        old.made_with.scoring_version -= 1;
        session.open(3, PGN, Some(old)).unwrap();
        let opened = session.opened().unwrap();
        assert_eq!((opened.status, &opened.review), (Status::Done, &review));
        assert_eq!(
            kept.recv_timeout(Duration::from_secs(9)).unwrap(),
            (3, review)
        );
        // The tactics come with it, also for a library from before they were kept.
        assert_eq!(opened.insights, first.insights);
        assert_eq!(tactics.recv().unwrap(), first.insights);
        // What the engine found is still right.
        assert_eq!(asked.lock().unwrap().len(), questions);
    }

    // Verifies: FR-REV-07
    #[test]
    fn what_there_is_to_say_grows_with_the_review() {
        let gate = Arc::new(Gate::default());
        let (session, _kept) = start(Scripted::behind(&gate));
        session.open(1, PGN, None).unwrap();
        gate.open(3);
        let some = wait_for(&session, |opened| opened.done == 3);
        assert_eq!(some.insights.len(), some.review.positions.len());
        gate.open(99);
        let done = wait_for(&session, |opened| opened.status == Status::Done);
        assert_eq!(done.insights.len(), 6);
        // The same comes out for a review from the library.
        let stored = StoredReview {
            made_with: made_with(),
            review: done.review.clone(),
        };
        session.open(2, PGN, None).unwrap();
        session.open(1, PGN, Some(stored)).unwrap();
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
        session.open(1, pgn, None).unwrap();
        let stopped = |opened: &Opened| matches!(opened.status, Status::Stopped { .. });
        let half = wait_for(&session, stopped);
        assert_eq!((half.done, half.review.positions.len()), (18, 18));
        let Status::Stopped { last_words, .. } = half.status else {
            unreachable!();
        };
        assert_eq!(last_words, ["out of ideas"]);
        assert!(kept.try_recv().is_err());

        session.open(1, pgn, None).unwrap();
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
        session.open(1, pgn, None).unwrap();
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
