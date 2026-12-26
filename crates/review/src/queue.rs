//! Reviews the games of the library that wait for it: the newest ones by themselves (FR-REV-01), and those that the
//! player asked for (FR-REV-10, FR-REV-11).

use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

use chesson_engine::Urgency;
use chesson_store::{Effort, OpenReview, Pass, Selection, Store, StoreError, StoredGame};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{Method, QUICK, ReviewError, Reviewer, Sheet, estimate::Speed, method::allowed};

/// The name of the setting. Its value is how many of the newest games are reviewed, or 0 for none.
const SETTING: &str = "automatic_reviews";
const DEFAULT: u32 = 20;
/// The name of another one. Its value is the last game that was added before the player cancelled the reviews.
const CANCELLED_AFTER: &str = "reviews_cancelled_after";
/// How often the reviews look whether the library has changed.
const LOOK: Duration = Duration::from_secs(1);

/// How many of the newest games are reviewed without being asked for. 0 turns it off.
///
/// # Errors
/// Fails on database errors.
pub fn automatic_reviews(store: &Store) -> Result<u32, StoreError> {
    let games = store.setting(SETTING)?.and_then(|games| games.parse().ok());
    Ok(games.unwrap_or(DEFAULT))
}

/// Changes [`automatic_reviews`], and forgets that the player cancelled them.
///
/// # Errors
/// Fails on database errors.
pub fn set_automatic_reviews(store: &mut Store, games: u32) -> Result<(), StoreError> {
    store.set_setting(CANCELLED_AFTER, "")?;
    store.set_setting(SETTING, &games.to_string())
}

/// All that is to be reviewed, in this order: the games whose deep review the player asked for, and the newest ones,
/// unless the player cancelled those.
///
/// # Errors
/// Fails on database errors.
pub fn open_reviews(store: &Store) -> Result<Vec<OpenReview>, StoreError> {
    let is_cancelled = store
        .setting(CANCELLED_AFTER)?
        .is_some_and(|last| !last.is_empty());
    let newest = if is_cancelled {
        0
    } else {
        automatic_reviews(store)?
    };
    store.open_reviews(newest)
}

/// Lets everything be that is to be reviewed now, until [`take_up_reviews`]. The newest games are reviewed again once
/// [others come in](take_up_new_games).
///
/// # Errors
/// Fails on database errors.
pub fn leave_reviews(store: &mut Store) -> Result<(), StoreError> {
    store.leave_reviews()?;
    let open = store.unreviewed(automatic_reviews(store)?)?;
    if let Some(last) = open.iter().max() {
        store.set_setting(CANCELLED_AFTER, &last.to_string())?;
    }
    Ok(())
}

/// Goes back on [`leave_reviews`].
///
/// # Errors
/// Fails on database errors.
pub fn take_up_reviews(store: &mut Store) -> Result<(), StoreError> {
    store.take_up_reviews()?;
    store.set_setting(CANCELLED_AFTER, "")
}

/// If the library has games that came after [`leave_reviews`], has them reviewed, and what is left of the newest others
/// with them.
///
/// # Errors
/// Fails on database errors.
pub fn take_up_new_games(store: &mut Store) -> Result<(), StoreError> {
    let last = store.setting(CANCELLED_AFTER)?;
    let Some(last) = last.and_then(|last| last.parse::<i64>().ok()) else {
        return Ok(());
    };
    // A new game has a larger id, unless the last ones were deleted for good.
    let newest = store.unreviewed(automatic_reviews(store)?)?;
    if newest.into_iter().any(|game| game > last) {
        store.set_setting(CANCELLED_AFTER, "")?;
    }
    Ok(())
}

/// Puts a deep review of this game before all others. Returns whether there is something to do: not if the game has one
/// that goes as deep, or can't be reviewed.
///
/// # Errors
/// Fails on database errors.
pub fn queue_deep_review(store: &mut Store, game: i64, effort: Effort) -> Result<bool, StoreError> {
    // The queue must ask for a review that is made, or it would never be done with it.
    let effort = allowed(effort);
    let speed = Speed::of(store)?;
    // One that waits for another review gets this one instead.
    let candidates = store.candidates(&Selection::Games(vec![game]))?;
    let mut candidates = candidates.iter();
    let is_wanted = candidates.any(|game| speed.goes_deeper(effort, game.deep));
    Ok(is_wanted && store.queue_reviews(&[game], Some(effort), true)? > 0)
}

/// Has these games reviewed, with this effort or without one only quickly, except those that have or wait for a review
/// that is as good. Returns how many those are that get one.
///
/// # Errors
/// Fails on database errors.
pub fn queue_reviews(
    store: &mut Store,
    selection: &Selection,
    effort: Option<Effort>,
) -> Result<usize, StoreError> {
    let effort = effort.map(allowed);
    let speed = Speed::of(store)?;
    let mut games = store.candidates(selection)?;
    games.retain(|game| speed.is_wanted(game, effort));
    let games: Vec<_> = games.iter().map(|game| game.game).collect();
    store.queue_reviews(&games, effort, false)
}

/// How far the reviews in the background are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueReport {
    /// Games that were reviewed.
    pub done: u64,
    /// Those and the ones that are still to come.
    pub of: u64,
    /// How long one engine was expected to take for the games that are done. Games differ a lot in that, so this tells
    /// better than their number how much of the work is done.
    pub spent: Duration,
    /// The same for those that are still to come.
    pub left: Duration,
    /// The game that is reviewed now.
    pub now: Option<Now>,
}

/// How far the review of one game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Now {
    /// The game.
    pub game: i64,
    /// Which of its reviews is made.
    pub pass: Pass,
    /// How much of that is done, in percent.
    pub percent: u8,
    /// How much of `left` is done.
    pub spent: Duration,
}

/// Reviews what is [open](open_reviews), one game after another, and looks what that is again after each one. Every review
/// is kept as soon as it is made, so nothing is done twice (NFR-REL-06). A deep one, which can take many minutes, is kept
/// position by position, and gives way to one that the player waits for.
///
/// # Errors
/// Fails if it is cancelled, the engine fails, or the library can't be read or written.
pub fn review_queue(
    reviewer: &Reviewer,
    store: &mut Store,
    report: &mut QueueReport,
    is_cancelled: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(&QueueReport),
) -> Result<(), ReviewError> {
    let mut unreadable = Vec::new();
    loop {
        // Asked first, so that nothing is missed that is written from now on.
        let writes = store.writes_of_others()?;
        let mut open = open_reviews(store)?;
        open.retain(|open| !unreadable.contains(&open.game));
        let speed = Speed::of(store)?;
        report.expect(&open, speed);
        report.now = None;
        // Asked first, because the player cancels what is open together with the job.
        if is_cancelled() {
            return Err(ReviewError::Cancelled);
        }
        let Some(&next) = open.first() else {
            on_progress(report);
            return Ok(());
        };
        // It may have been deleted a moment ago. Then it isn't in the next list.
        let Some(game) = store.game(next.game)? else {
            continue;
        };
        let work = Work {
            reviewer,
            next,
            speed,
            is_cancelled,
            seen: Cell::new((Instant::now(), writes)),
            others: Cell::default(),
            store: RefCell::new(&mut *store),
        };
        let end = work.review(&game, &mut |now, others| {
            if let Some(mut others) = others {
                others.retain(|open| !unreadable.contains(&open.game));
                // The game itself counts as it was, because `now` does too.
                others.push(next);
                report.expect(&others, speed);
            }
            report.now = Some(now);
            on_progress(report);
        });
        match end {
            Ok(End::Kept) => {
                report.done += 1;
                report.spent += speed.time_for(&next);
            }
            Ok(End::Outdated) => {}
            // A game that changed meanwhile is tried again as it is now.
            Ok(End::Refused) if store.game(next.game)?.is_none_or(|now| now != game) => {}
            // The stored text and the stored moves of a game don't agree, or the text can't be read. Trying again
            // wouldn't change that.
            Ok(End::Refused) | Err(ReviewError::Game(_)) => {
                warn!(game = next.game, "can't be reviewed");
                store.unqueue_review(next.game)?;
                unreadable.push(next.game);
            }
            // How far it got stays in the report, because it goes on there.
            Err(e) => return Err(e),
        }
    }
}

impl QueueReport {
    /// These games are still to come.
    fn expect(&mut self, open: &[OpenReview], speed: Speed) {
        self.of = self.done + open.len() as u64;
        self.left = open.iter().map(|open| speed.time_for(open)).sum();
    }
}

/// How the review of a game ended.
enum End {
    /// The library has it.
    Kept,
    /// The library didn't take it, because the game is another one than the text says.
    Refused,
    /// It is no longer what is to be done next.
    Outdated,
}

/// Is told how far a game is, and which other games are open if that has changed.
type OnProgress<'a> = dyn FnMut(Now, Option<Vec<OpenReview>>) + 'a;

/// The review of one game.
struct Work<'a> {
    reviewer: &'a Reviewer,
    next: OpenReview,
    speed: Speed,
    is_cancelled: &'a dyn Fn() -> bool,
    /// When it looked at the library the last time, and what [`Store::writes_of_others`] said then.
    seen: Cell<(Instant, i64)>,
    /// The other games that are open, if that has changed since the last progress.
    others: Cell<Option<Vec<OpenReview>>>,
    store: RefCell<&'a mut Store>,
}

impl Work<'_> {
    /// Makes what is open.
    fn review(
        &self,
        game: &StoredGame,
        on_progress: &mut OnProgress<'_>,
    ) -> Result<End, ReviewError> {
        let mut sheet = Sheet::new(&game.pgn)?;
        // The quick one comes first, also when only the deep one is asked for: it says something within seconds, and both
        // are kept beside each other.
        if self.next.needs_quick {
            let end = self.make(QUICK, &mut sheet, Duration::ZERO, on_progress)?;
            if !matches!(end, End::Kept) {
                return Ok(end);
            }
            // Meanwhile the player may have changed their mind about the deep one.
            let deep = self.store.borrow().queued_deep_review(self.next.game)?;
            if deep != self.next.deep {
                return Ok(deep.map_or(End::Kept, |_| End::Outdated));
            }
        }
        let Some(effort) = self.next.deep else {
            if !self.next.needs_quick {
                // It got its review elsewhere in the moment in which the player asked for it here.
                self.store.borrow_mut().unqueue_review(self.next.game)?;
            }
            return Ok(End::Kept);
        };
        let without = OpenReview {
            deep: None,
            ..self.next
        };
        let before = self.speed.time_for(&without);
        let method = Method::deep(effort);
        let drafts = self.store.borrow().drafts(self.next.game)?;
        sheet.take_up(method, drafts);
        self.make(method, &mut sheet, before, on_progress)
    }

    /// Makes a review and keeps it. `before` is what this game took already.
    fn make(
        &self,
        method: Method,
        sheet: &mut Sheet,
        before: Duration,
        on_progress: &mut OnProgress<'_>,
    ) -> Result<End, ReviewError> {
        let game = self.next.game;
        let pass = method.search.pass();
        let expected = self.speed.time(self.next.plies, method.search);
        let mut tell = |sheet: &Sheet| {
            let share = sheet.share();
            let now = Now {
                game,
                pass,
                percent: percent(share),
                spent: before + expected.mul_f64(share),
            };
            on_progress(now, self.others.take());
        };
        // What was taken up is no work of now.
        tell(sheet);
        let is_outdated = Cell::new(false);
        let is_over = || {
            if !is_outdated.get() {
                is_outdated.set(self.is_outdated(pass));
            }
            is_outdated.get() || (self.is_cancelled)()
        };
        let mut kept = 0;
        let reviewer = self.reviewer.clone().with(method);
        let end = reviewer.fill(sheet, Urgency::Later, &is_over, &mut |sheet| {
            // There are fewer if the sheet had to start again.
            let new = sheet.notes().get(kept..).unwrap_or(sheet.notes());
            // Without it, more is searched again if the app is closed now. The review itself is still to be kept.
            if !new.is_empty()
                && let Err(e) = self.store.borrow_mut().keep_drafts(game, new)
            {
                warn!(game, "a part of the review is not kept: {e}");
            }
            kept = sheet.notes().len();
            tell(sheet);
        });
        match end {
            Err(ReviewError::Cancelled) if is_outdated.get() => return Ok(End::Outdated),
            end => end?,
        }
        let review = sheet.review()?;
        let Some(made_with) = sheet.made_with() else {
            return Ok(End::Refused);
        };
        let mut store = self.store.borrow_mut();
        let is_kept = store.save_review(game, &made_with, &review, &sheet.insights(&review)?)?;
        if let Err(e) = Speed::learn(&mut store, sheet.spent()) {
            warn!("the speed of the engine is not kept: {e}");
        }
        Ok(if is_kept { End::Kept } else { End::Refused })
    }

    /// Whether this review is no longer what is to be done next, by what others have written to the library: the player
    /// has deleted the game, no longer wants the review, or waits for another one. Asked many times a second, it looks
    /// only now and then.
    fn is_outdated(&self, pass: Pass) -> bool {
        let (last, writes) = self.seen.get();
        if last.elapsed() < LOOK {
            return false;
        }
        let store = self.store.borrow();
        // If that can't be read, the review itself says why once it is to be kept.
        let now = store.writes_of_others().unwrap_or(writes);
        self.seen.set((Instant::now(), now));
        if now == writes {
            return false;
        }
        let Ok(mut open) = open_reviews(&store) else {
            return false;
        };
        let next = &self.next;
        let is_first = open.first().is_some_and(|first| first.game == next.game);
        let gives_way = !is_first && !next.is_first && open.iter().any(|open| open.is_first);
        let place = open.iter().position(|open| open.game == next.game);
        let is_wanted = place.is_some_and(|place| {
            let now = open.remove(place);
            now.plies == next.plies
                && match pass {
                    Pass::Quick => now.needs_quick,
                    Pass::Deep => now.deep == next.deep,
                }
        });
        self.others.set(Some(open));
        gives_way || !is_wanted
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to 100"
)]
fn percent(share: f64) -> u8 {
    (share.clamp(0.0, 1.0) * 100.0) as u8
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, mpsc},
        thread,
    };

    use chesson_core::PgnGames;
    use chesson_store::{GameFilter, Inserted, NewGame, Search};

    use super::*;
    use crate::{
        Offer, offered_reviews,
        testing::{Gate, Scripted},
    };

    fn insert(store: &mut Store, day: u32) -> i64 {
        let pgn = format!("[Date \"2026.12.{day:02}\"]\n\n1. e4 e5 2. Nf3 Nc6 *");
        insert_pgn(store, &pgn)
    }

    fn insert_pgn(store: &mut Store, pgn: &str) -> i64 {
        insert_as(store, pgn, pgn)
    }

    /// Puts a game with this text into the library, and with the moves of the other one.
    fn insert_as(store: &mut Store, moves: &str, pgn: &str) -> i64 {
        let game = PgnGames::new(moves.as_bytes()).next().unwrap().unwrap();
        let game = NewGame {
            source: "pgn",
            pgn,
            parsed: &game.parse().unwrap(),
        };
        match store.insert_games(&[game]).unwrap()[0] {
            Inserted::New(id) => id,
            other => panic!("{other:?}"),
        }
    }

    // Verifies: FR-REV-01
    #[test]
    fn the_newest_games_are_reviewed_and_no_more() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(automatic_reviews(&store).unwrap(), 20);
        let games: Vec<i64> = (1..=25).map(|day| insert(&mut store, day)).collect();
        let reviewer = Reviewer::new(Scripted::default());
        let mut report = QueueReport::default();
        let mut seen = Vec::new();
        let whole = Cell::new(Duration::ZERO);
        let run = review_queue(&reviewer, &mut store, &mut report, &|| false, &mut |r| {
            seen.push((r.done, r.of));
            // What is done and what is left stay the same together.
            let is_same = (r.spent + r.left).abs_diff(whole.get()) < Duration::from_millis(1);
            assert!(seen.len() == 1 || is_same, "{r:?}");
            whole.set(r.spent + r.left);
        });
        run.unwrap();
        assert_eq!((report.done, report.of), (20, 20));
        assert_eq!((report.left, report.now), (Duration::ZERO, None));
        assert!(report.spent > Duration::ZERO);
        seen.dedup();
        assert_eq!((seen[0], seen[7]), ((0, 20), (7, 20)));
        for (i, &game) in games.iter().enumerate() {
            let accuracy = store.summary(game).unwrap().unwrap().accuracy;
            assert_eq!(accuracy.white.is_some(), i >= 5, "game {i}");
        }

        set_automatic_reviews(&mut store, 0).unwrap();
        insert(&mut store, 30);
        let mut report = QueueReport::default();
        review_queue(&reviewer, &mut store, &mut report, &|| false, &mut |_| {}).unwrap();
        assert_eq!(report, QueueReport::default());
    }

    // Verifies: NFR-REL-06
    #[test]
    fn no_game_is_reviewed_twice() {
        let mut store = Store::open_in_memory().unwrap();
        for day in 1..=4 {
            insert(&mut store, day);
        }
        let searcher = Scripted::default();
        let asked = searcher.asked();
        let reviewer = Reviewer::new(searcher);
        let mut report = QueueReport::default();
        // The app is closed in the middle of the third game.
        let looks = Cell::new(0);
        let is_closing = || {
            looks.set(looks.get() + 1);
            looks.get() > 15
        };
        let run = review_queue(&reviewer, &mut store, &mut report, &is_closing, &mut |_| {});
        assert!(matches!(run, Err(ReviewError::Cancelled)), "{run:?}");
        assert_eq!(report.done, 2);
        let before = asked.lock().unwrap().len();
        assert!((11..15).contains(&before), "{before}");

        review_queue(&reviewer, &mut store, &mut report, &|| false, &mut |_| {}).unwrap();
        assert_eq!((report.done, report.of), (4, 4));
        // Five positions for each of the other two.
        assert_eq!(asked.lock().unwrap().len(), before + 10);
    }

    // Verifies: NFR-REL-02
    #[test]
    fn an_engine_that_stops_ends_it_with_a_reason() {
        let mut store = Store::open_in_memory().unwrap();
        insert(&mut store, 1);
        let reviewer = Reviewer::new(Scripted::stopping_after(3));
        let mut report = QueueReport::default();
        let run = review_queue(&reviewer, &mut store, &mut report, &|| false, &mut |_| {});
        assert_eq!(run.unwrap_err().to_string(), "the engine stopped twice");
        assert_eq!(store.unreviewed(9).unwrap().len(), 1);
    }

    // Verifies: FR-REV-11
    #[test]
    fn a_game_that_cannot_be_reviewed_leaves_the_queue() {
        let mut store = Store::open_in_memory().unwrap();
        set_automatic_reviews(&mut store, 0).unwrap();
        let fine = insert(&mut store, 1);
        // Its text and its moves don't agree.
        let damaged = insert_as(&mut store, "1. d4 d5 *", "1. d4 *");
        for game in [fine, damaged] {
            // An effort that nobody can choose becomes one that can be done.
            assert!(queue_deep_review(&mut store, game, Effort::Seconds(0)).unwrap());
            let allowed = Some(Effort::Seconds(1));
            assert_eq!(store.queued_deep_review(game).unwrap(), allowed);
        }
        let reviewer = Reviewer::new(Scripted::default());
        let mut report = QueueReport::default();
        review_queue(&reviewer, &mut store, &mut report, &|| false, &mut |_| {}).unwrap();
        assert_eq!((report.done, report.of), (1, 1));
        assert!(!store.has_queued_reviews().unwrap());
        assert!(store.review(fine, Pass::Deep).unwrap().is_some());
        assert_eq!(store.shown_review(damaged).unwrap(), None);
    }

    /// A game of 40 half-moves, which has three runs of positions.
    const LONG: &str = "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8 \
        10. d4 Nbd7 11. Nbd2 Bb7 12. Bc2 Re8 13. Nf1 Bf8 14. Ng3 g6 15. a4 c5 16. d5 c4 17. Bg5 h6 18. Be3 Nc5 \
        19. Qd2 h5 20. Bg5 Be7 *";
    const DEEP: Effort = Effort::Depth(22);

    fn with_a_long_game() -> (Store, i64) {
        let mut store = Store::open_in_memory().unwrap();
        let game = insert_long(&mut store);
        (store, game)
    }

    /// A long game that has a quick review and waits for a deep one.
    fn insert_long(store: &mut Store) -> i64 {
        let game = insert_pgn(store, LONG);
        let reviewer = Reviewer::new(Scripted::default());
        let mut report = QueueReport::default();
        review_queue(&reviewer, store, &mut report, &|| false, &mut |_| {}).unwrap();
        assert!(queue_deep_review(store, game, DEEP).unwrap());
        game
    }

    /// Goes on until the engine gave so many answers. Returns the half-moves that it was asked about, and what is left to
    /// do by then.
    fn run_for(
        store: &mut Store,
        engine: &str,
        answers: usize,
    ) -> (Vec<usize>, Result<(), ReviewError>, Option<Now>) {
        let searcher = Scripted::named(engine);
        let asked = searcher.asked();
        let is_closing = || asked.lock().unwrap().len() >= answers;
        let mut first = None;
        let end = review_queue(
            &Reviewer::new(searcher),
            store,
            &mut QueueReport::default(),
            &is_closing,
            &mut |report| {
                first = first.or(report.now);
            },
        );
        let asked = asked.lock().unwrap();
        let plies = asked.iter().map(|question| question.moves.len());
        (plies.collect(), end, first)
    }

    // Verifies: FR-REV-10, NFR-REL-06
    #[test]
    fn a_deep_review_goes_on_where_it_was_and_is_kept_beside_the_quick_one() {
        let (mut store, game) = with_a_long_game();
        let quick = store.review(game, Pass::Quick).unwrap().unwrap();
        assert_eq!(quick.made_with.search, QUICK.search);

        // The app is closed in the middle of the second run.
        let (plies, end, first) = run_for(&mut store, "Scripted 1", 20);
        assert!(matches!(end, Err(ReviewError::Cancelled)), "{end:?}");
        assert_eq!(plies, (0..20).collect::<Vec<_>>());
        assert_eq!(first.unwrap().percent, 0);
        assert_eq!(store.review(game, Pass::Deep).unwrap(), None);
        assert_eq!(store.drafts(game).unwrap().len(), 20);

        // The next time in the middle of the closer looks. Those at the rivals are quick, and not kept.
        let mut sheet = Sheet::new(LONG).unwrap();
        let searcher = Scripted::default();
        let asked = searcher.asked();
        let reviewer = Reviewer::new(searcher).with(Method::deep(DEEP));
        let fill = |sheet: &mut Sheet| reviewer.fill(sheet, Urgency::Later, &|| false, &mut |_| {});
        fill(&mut sheet).unwrap();
        let rivals = sheet.second_looks().unwrap().rivals.len();
        let closer = asked.lock().unwrap().len() - 41 - rivals;
        assert!(closer > 4, "{closer}");
        let (plies, _, first) = run_for(&mut store, "Scripted 1", 21 + rivals + 4);
        assert_eq!(plies[..21], (20..41).collect::<Vec<_>>());
        // What is taken up counts from the start, so that nobody takes it for work of this run.
        assert_eq!(first.unwrap().percent, 29, "20 of 41 positions");
        assert_eq!(store.drafts(game).unwrap().len(), 41 + 4);

        let (plies, end, first) = run_for(&mut store, "Scripted 1", usize::MAX);
        end.unwrap();
        assert_eq!(plies.len(), rivals + closer - 4);
        assert!((60..90).contains(&first.unwrap().percent), "{first:?}");
        // The same as in one go.
        let deep = store.review(game, Pass::Deep).unwrap().unwrap();
        assert_eq!(deep.made_with.search, Search::Deep(DEEP));
        assert_eq!(deep.review, sheet.review().unwrap());
        assert_eq!(store.review(game, Pass::Quick).unwrap(), Some(quick));
        assert!(!store.has_queued_reviews().unwrap());
    }

    // Verifies: FR-REV-10
    #[test]
    fn what_another_engine_found_is_not_used() {
        for before in [20, 50] {
            let (mut store, game) = with_a_long_game();
            let (plies, _, _) = run_for(&mut store, "Scripted 1", before);
            assert_eq!(plies.len(), before);
            // It has a new version after an update of the app, and starts again.
            let (plies, _, _) = run_for(&mut store, "Scripted 2", 9);
            assert_eq!(plies[1..], (0..8).collect::<Vec<_>>());
            let drafts = store.drafts(game).unwrap();
            assert_eq!(drafts.len(), 8);
            assert!(drafts.iter().all(|draft| draft.engine == "Scripted 2"));
            run_for(&mut store, "Scripted 2", usize::MAX).1.unwrap();
            let deep = store.review(game, Pass::Deep).unwrap().unwrap();
            assert_eq!(deep.made_with.engine, "Scripted 2");
        }
    }

    // Verifies: FR-REV-10
    #[test]
    fn a_game_is_not_searched_again_for_less() {
        let (mut store, game) = with_a_long_game();
        run_for(&mut store, "Scripted 1", usize::MAX).1.unwrap();
        for (effort, is_deeper) in [
            (Effort::Depth(20), false),
            (DEEP, false),
            (Effort::Seconds(1), false),
            (Effort::Depth(24), true),
            (Effort::Seconds(10), true),
        ] {
            let is_queued = queue_deep_review(&mut store, game, effort).unwrap();
            assert_eq!(is_queued, is_deeper, "{effort:?}");
        }
    }

    // Verifies: FR-REV-10, FR-REV-11
    #[test]
    fn a_running_review_sees_what_the_player_changes() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("library.sqlite");
        let mut store = Store::open(&path).unwrap();
        let old = insert_long(&mut store);
        set_automatic_reviews(&mut store, 0).unwrap();
        let [new, newest] = [1, 2].map(|day| insert(&mut store, day));
        let gate = Arc::new(Gate::default());
        let reviewer = Reviewer::new(Scripted::behind(&gate));
        let (sender, reports) = mpsc::channel();
        let worker = thread::spawn(move || {
            let mut store = Store::open(&path).unwrap();
            let mut report = QueueReport::default();
            let on_progress = &mut |report: &QueueReport| sender.send(*report).unwrap();
            review_queue(&reviewer, &mut store, &mut report, &|| false, on_progress).unwrap();
        });
        let wait_for = |is_so: &dyn Fn(&QueueReport) -> bool| {
            let mut reports = reports.iter();
            reports.find(is_so).unwrap()
        };
        let is_at = |game, pass| {
            move |report: &QueueReport| {
                report
                    .now
                    .is_some_and(|now| (now.game, now.pass) == (game, pass))
            }
        };
        wait_for(&is_at(old, Pass::Deep));

        // Another game joins the queue, and the first one goes on.
        queue_deep_review(&mut store, new, DEEP).unwrap();
        thread::sleep(LOOK + Duration::from_millis(200));
        gate.open(1);
        let report = wait_for(&|report| report.of == 2);
        assert!(is_at(old, Pass::Deep)(&report), "{report:?}");

        // It is deleted, so the next one begins although the engine is still busy with the first.
        store.delete_game(old).unwrap();
        let report = wait_for(&is_at(new, Pass::Quick));
        assert_eq!((report.done, report.of), (0, 1));

        // The player goes back on that one too, and nothing is left.
        store.unqueue_review(new).unwrap();
        worker.join().unwrap();
        assert!(store.review(new, Pass::Quick).unwrap().is_none());
        assert!(store.review(newest, Pass::Quick).unwrap().is_none());
    }

    // Verifies: FR-REV-11, UF-11
    #[test]
    fn many_games_get_only_the_reviews_that_they_lack() {
        let (mut store, deep) = with_a_long_game();
        run_for(&mut store, "Scripted 1", usize::MAX).1.unwrap();
        set_automatic_reviews(&mut store, 0).unwrap();
        let games: Vec<i64> = (1..=3).map(|day| insert(&mut store, day)).collect();
        let all = Selection::Matching {
            filter: GameFilter::default(),
            except: Vec::new(),
        };
        let offers = |store: &Store, selection: &Selection| {
            let offers = offered_reviews(store, selection, 1).unwrap();
            assert!(offers.iter().filter(|offer| offer.is_default).count() <= 1);
            offers
        };
        let of =
            |offers: &[Offer], effort| offers.iter().find(|offer| offer.effort == effort).copied();
        let offered = offers(&store, &all);
        let quick = of(&offered, None).unwrap();
        assert_eq!((quick.games, quick.is_default), (3, true));
        assert_eq!(of(&offered, Some(DEEP)).unwrap().games, 3, "one has it");
        let deeper = of(&offered, Some(Effort::Depth(24))).unwrap();
        assert_eq!(deeper.games, 4);
        // Twice as many games take twice as long.
        let one = offers(&store, &Selection::Games(vec![games[0]]));
        let two = offers(&store, &Selection::Games(games[..2].into()));
        assert_eq!(
            of(&two, Some(DEEP)).unwrap().time,
            of(&one, Some(DEEP)).unwrap().time * 2
        );

        assert_eq!(queue_reviews(&mut store, &all, None).unwrap(), 3);
        // Those that wait for one count as if they had it.
        let offered = offers(&store, &all);
        assert_eq!(of(&offered, None), None);
        assert!(of(&offered, Some(DEEP)).unwrap().is_default);
        assert_eq!(queue_reviews(&mut store, &all, Some(DEEP)).unwrap(), 3);
        assert_eq!(
            queue_reviews(&mut store, &all, Some(Effort::Depth(20))).unwrap(),
            0
        );
        let open = open_reviews(&store).unwrap();
        let order: Vec<_> = open.iter().map(|open| open.game).collect();
        assert_eq!(order, [games[2], games[1], games[0]]);

        run_for(&mut store, "Scripted 1", usize::MAX).1.unwrap();
        for game in games.into_iter().chain([deep]) {
            let made = store.review(game, Pass::Deep).unwrap().unwrap().made_with;
            assert_eq!(made.search, Search::Deep(DEEP));
            assert!(store.review(game, Pass::Quick).unwrap().is_some());
        }
        let deepest = Some(Effort::Seconds(30));
        assert_eq!(queue_reviews(&mut store, &all, deepest).unwrap(), 4);
        assert_eq!(offers(&store, &all), []);
    }

    #[test]
    fn a_game_that_got_its_review_elsewhere_leaves_the_queue() {
        let (mut store, game) = with_a_long_game();
        // Asked for in the moment in which the review screen has kept it.
        store.queue_reviews(&[game], None, false).unwrap();
        let (asked, end, _) = run_for(&mut store, "Scripted 1", usize::MAX);
        end.unwrap();
        assert_eq!(asked, [0_usize; 0]);
        assert!(!store.has_queued_reviews().unwrap());
    }
}
