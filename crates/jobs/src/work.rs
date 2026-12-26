//! What the app does in the background.

use std::time::Duration;

use chesson_import::{Cancel, End, Source, import};
use chesson_net::{Client, Site};
use chesson_online::{OnlineError, Sync, SyncReport, SystemClock};
use chesson_puzzles::{Download, PackError, PackName, Packs};
use chesson_review::{QueueReport, ReviewError, Reviewer, review_queue};
use chesson_store::{Account, Store};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{Finish, Progress, Task};

/// What the work needs, besides the library.
#[derive(Debug, Clone)]
pub struct Tools {
    /// Fetches games.
    pub client: Client,
    /// Reviews them.
    pub reviewer: Reviewer,
    /// Where puzzle packs are installed.
    pub packs: Packs,
}

/// Something the app does in the background.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Work {
    /// Imports PGN files or pasted text.
    Import {
        /// What to read, in this order.
        sources: Vec<Source>,
        /// How many games there were when they were counted.
        games: u64,
    },
    /// Brings an account up to date.
    Sync {
        /// The account's id in the library.
        account: i64,
        /// Its site, by [`Site::id`].
        site: String,
    },
    /// Reviews the newest games that have no review yet, and those that the player asked for.
    Review,
    /// Downloads the newest version of a puzzle pack and installs it.
    Download {
        /// Which pack.
        pack: PackName,
    },
}

/// What was done so far.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkReport {
    /// Nothing yet.
    #[default]
    Nothing,
    /// Of an import.
    Import(chesson_import::Report),
    /// Of a sync.
    Sync(SyncReport),
    /// Of the reviews.
    Review(QueueReport),
    /// Of a download.
    Download(Download),
}

fn milliseconds(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

impl Work {
    /// Brings this account up to date.
    pub fn sync(account: &Account) -> Self {
        Self::Sync {
            account: account.id,
            site: account.site.clone(),
        }
    }

    /// Whether it can't be done offline.
    pub(crate) fn needs_network(&self) -> bool {
        matches!(self, Self::Sync { .. } | Self::Download { .. })
    }
}

impl WorkReport {
    /// Whether the library has games, or moves of games, that it didn't have before.
    pub fn has_new_games(&self) -> bool {
        let totals = match self {
            Self::Import(report) => report.totals,
            Self::Sync(report) => report.totals,
            Self::Review(_) | Self::Download(_) | Self::Nothing => return false,
        };
        totals.stored > 0 || totals.continued > 0
    }
}

impl Task for Work {
    type Report = WorkReport;
    type Tools = Tools;

    fn lane(&self) -> &'static str {
        match self {
            Self::Import { .. } => "import",
            // A site gets one request at a time, so its accounts take turns.
            Self::Sync { site, .. } => Site::from_id(site).map_or("unknown site", Site::id),
            Self::Review => "review",
            Self::Download { .. } => "download",
        }
    }

    /// Nothing is fetched while the player has the app offline.
    fn is_possible(&self, tools: &Tools) -> bool {
        !self.needs_network() || !tools.client.is_offline()
    }

    fn progress(&self, report: &WorkReport) -> Option<Progress> {
        let (done, of) = match (self, report) {
            (Self::Import { games, .. }, WorkReport::Import(report)) => {
                (report.totals.read, *games)
            }
            (Self::Import { games, .. }, _) => (0, *games),
            (Self::Sync { .. }, WorkReport::Sync(report)) => (report.done, report.of?),
            (Self::Review, WorkReport::Review(report)) => {
                let now = report.now.map_or(Duration::ZERO, |now| now.spent);
                let whole = report.spent + report.left;
                (milliseconds(report.spent + now), milliseconds(whole))
            }
            (Self::Download { .. }, WorkReport::Download(report)) => (report.done, report.of),
            (Self::Sync { .. } | Self::Review | Self::Download { .. }, _) => return None,
        };
        // There can be more by now than were counted.
        (of > 0).then(|| Progress {
            done: done.min(of),
            of,
        })
    }

    fn run(
        &self,
        tools: &Tools,
        store: &mut Store,
        report: &mut WorkReport,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(&WorkReport),
    ) -> Finish {
        match self {
            Self::Import { sources, .. } => {
                let mut import_report = match std::mem::take(report) {
                    WorkReport::Import(report) => report,
                    _ => chesson_import::Report::default(),
                };
                let end = import(store, sources, &mut import_report, cancel, |so_far| {
                    on_progress(&WorkReport::Import(so_far.clone()));
                });
                *report = WorkReport::Import(import_report);
                match end {
                    End::Finished => Finish::Done,
                    End::Cancelled => Finish::Stopped,
                    End::Failed(e) => {
                        warn!("import: {e}");
                        Finish::Failed(e.to_string())
                    }
                }
            }
            Self::Sync { account, .. } => {
                let mut sync_report = match std::mem::take(report) {
                    WorkReport::Sync(report) => report,
                    _ => SyncReport::default(),
                };
                let sync = Sync {
                    client: &tools.client,
                    store,
                    cancel,
                    clock: &SystemClock,
                    report: &mut sync_report,
                    on_progress: &mut |so_far| on_progress(&WorkReport::Sync(so_far.clone())),
                };
                let end = sync.run(*account);
                *report = WorkReport::Sync(sync_report);
                match end {
                    Ok(()) | Err(OnlineError::NoAccount) => Finish::Done,
                    Err(OnlineError::Cancelled | OnlineError::Offline) => Finish::Stopped,
                    Err(e) => {
                        match &e {
                            OnlineError::NoSuchPlayer { site, .. } => {
                                warn!("sync: {} doesn't know the player", site.name());
                            }
                            e => warn!("sync: {e}"),
                        }
                        Finish::Failed(e.to_string())
                    }
                }
            }
            Self::Review => {
                let mut queue = match report {
                    WorkReport::Review(report) => *report,
                    _ => QueueReport::default(),
                };
                let end = review_queue(
                    &tools.reviewer,
                    store,
                    &mut queue,
                    &|| cancel.is_cancelled(),
                    &mut |so_far| on_progress(&WorkReport::Review(*so_far)),
                );
                *report = WorkReport::Review(queue);
                match end {
                    Ok(()) => Finish::Done,
                    Err(ReviewError::Cancelled) => Finish::Stopped,
                    Err(e) => {
                        warn!("reviews: {e}");
                        Finish::Failed(e.to_string())
                    }
                }
            }
            Self::Download { pack } => {
                let mut download = Download::default();
                let end = tools.packs.install(
                    *pack,
                    &tools.client,
                    &mut download,
                    &|| cancel.is_cancelled(),
                    &mut |so_far| on_progress(&WorkReport::Download(*so_far)),
                );
                *report = WorkReport::Download(download);
                match end {
                    Ok(()) => Finish::Done,
                    Err(PackError::Stopped | PackError::Offline) => Finish::Stopped,
                    Err(e) => {
                        warn!("download: {e}");
                        Finish::Failed(e.to_string())
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
