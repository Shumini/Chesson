//! What the player is told when long work ends while they do something else (FR-APP-08).

use std::time::Duration;

use chesson_import::Totals;
use chesson_net::Site;
use chesson_store::{Store, StoreError};

use crate::{Job, State, Work, WorkReport};

const SETTING: &str = "notifications";
/// The player may still be looking when a shorter job ends.
const LONG: Duration = Duration::from_secs(30);

/// A message for the system to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// What has ended.
    pub title: String,
    /// What came of it.
    pub body: String,
}

impl Notice {
    /// The message about this job, if it has just ended after a long run.
    pub fn of(job: &Job<Work>) -> Option<Self> {
        if job.took? <= LONG {
            return None;
        }
        let failed = match &job.state {
            State::Done => None,
            State::Failed(reason) => Some(reason),
            _ => return None,
        };
        let title = match (&*job.task, failed) {
            (Work::Import { .. }, None) => "Import finished".to_owned(),
            (Work::Import { .. }, Some(_)) => "Import stopped".to_owned(),
            (Work::Sync { site, .. }, None) => format!("Games from {} fetched", site_name(site)),
            (Work::Sync { site, .. }, Some(_)) => {
                format!("Games from {} not fetched", site_name(site))
            }
            (Work::Review, None) => "Games reviewed".to_owned(),
            (Work::Review, Some(_)) => "Reviews stopped".to_owned(),
            (Work::Download { .. }, None) => "Puzzles downloaded".to_owned(),
            (Work::Download { .. }, Some(_)) => "Puzzles not downloaded".to_owned(),
        };
        let body = failed.cloned().unwrap_or_else(|| match &job.report {
            WorkReport::Import(report) => added(report.totals),
            WorkReport::Sync(report) => added(report.totals),
            WorkReport::Review(report) => reviewed(report.done),
            WorkReport::Download(_) => "They are ready in Train.".to_owned(),
            WorkReport::Nothing => added(Totals::default()),
        });
        Some(Self { title, body })
    }
}

fn site_name(id: &str) -> &str {
    match Site::from_id(id) {
        Some(site) => site.name(),
        None => id,
    }
}

fn added(totals: Totals) -> String {
    match totals.stored + totals.continued {
        0 => "No new games.".to_owned(),
        1 => "1 new game in your library.".to_owned(),
        games => format!("{} new games in your library.", grouped(games)),
    }
}

fn reviewed(games: u64) -> String {
    match games {
        1 => "1 game is ready to look at.".to_owned(),
        games => format!("{} games are ready to look at.", grouped(games)),
    }
}

/// The number with a comma after every three digits, as the app writes numbers.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// Whether the player wants these messages. They do until they turn them off.
///
/// # Errors
/// Fails on database errors.
pub fn wants_notices(store: &Store) -> Result<bool, StoreError> {
    Ok(store.setting(SETTING)?.as_deref() != Some("0"))
}

/// Changes [`wants_notices`].
///
/// # Errors
/// Fails on database errors.
pub fn set_wants_notices(store: &mut Store, wants: bool) -> Result<(), StoreError> {
    store.set_setting(SETTING, if wants { "1" } else { "0" })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chesson_online::SyncReport;
    use chesson_puzzles::{Download, PackName};

    use super::*;

    fn job(state: State, seconds: Option<u64>) -> Job<Work> {
        let mut report = SyncReport::default();
        report.totals.stored = 1_234_567;
        Job {
            id: 1,
            task: Arc::new(Work::Sync {
                account: 1,
                site: "chesscom".to_owned(),
            }),
            state,
            report: WorkReport::Sync(report),
            ended: None,
            took: seconds.map(Duration::from_secs),
            left: None,
        }
    }

    // Verifies: FR-APP-08
    #[test]
    fn only_long_work_that_has_ended_is_told() {
        let told = |state, seconds| Notice::of(&job(state, seconds));
        let notice = |title: &str, body: &str| {
            Some(Notice {
                title: title.to_owned(),
                body: body.to_owned(),
            })
        };
        assert_eq!(told(State::Done, Some(30)), None);
        assert_eq!(
            told(State::Done, Some(31)),
            notice(
                "Games from Chess.com fetched",
                "1,234,567 new games in your library."
            )
        );
        assert_eq!(
            told(State::Failed("The disk is full.".to_owned()), Some(31)),
            notice("Games from Chess.com not fetched", "The disk is full.")
        );
        // The player did these, or it is not over yet.
        for state in [
            State::Cancelled,
            State::Paused,
            State::Queued,
            State::Running,
        ] {
            assert_eq!(told(state, Some(31)), None);
        }
        let reviews = |state, done| {
            let report = chesson_review::QueueReport {
                done,
                of: 20,
                ..Default::default()
            };
            Notice::of(&Job {
                task: Arc::new(Work::Review),
                report: WorkReport::Review(report),
                ..job(state, Some(31))
            })
        };
        let ready = notice("Games reviewed", "20 games are ready to look at.");
        assert_eq!(reviews(State::Done, 20), ready);
        let ready = notice("Games reviewed", "1 game is ready to look at.");
        assert_eq!(reviews(State::Done, 1), ready);
        let reason = "No engine.".to_owned();
        assert_eq!(
            reviews(State::Failed(reason), 1),
            notice("Reviews stopped", "No engine.")
        );
        let download = |state| {
            Notice::of(&Job {
                task: Arc::new(Work::Download {
                    pack: PackName::Starter,
                }),
                report: WorkReport::Download(Download::default()),
                ..job(state, Some(31))
            })
        };
        let ready = notice("Puzzles downloaded", "They are ready in Train.");
        assert_eq!(download(State::Done), ready);
        assert_eq!(
            download(State::Failed("No room.".to_owned())),
            notice("Puzzles not downloaded", "No room.")
        );
        // It failed before the app was started.
        assert_eq!(told(State::Failed("No.".to_owned()), None), None);
    }

    #[test]
    fn the_games_are_counted_in_words() {
        let words = |stored| {
            added(Totals {
                stored,
                ..Totals::default()
            })
        };
        assert_eq!(words(0), "No new games.");
        assert_eq!(words(1), "1 new game in your library.");
        assert_eq!(words(999), "999 new games in your library.");
        assert_eq!(words(1_240), "1,240 new games in your library.");
    }

    // Verifies: FR-APP-08
    #[test]
    fn the_player_can_turn_them_off() {
        let mut store = Store::open_in_memory().unwrap();
        assert!(wants_notices(&store).unwrap());
        set_wants_notices(&mut store, false).unwrap();
        assert!(!wants_notices(&store).unwrap());
    }
}
