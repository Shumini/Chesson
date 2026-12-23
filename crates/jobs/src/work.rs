//! What the app does in the background.

use chesson_import::{Cancel, End, Source, import};
use chesson_net::{Client, Site};
use chesson_online::{OnlineError, Sync, SyncReport, SystemClock};
use chesson_store::{Account, Store};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{Finish, Progress, Task};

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
}

impl Work {
    /// Brings this account up to date.
    pub fn sync(account: &Account) -> Self {
        Self::Sync {
            account: account.id,
            site: account.site.clone(),
        }
    }
}

impl Task for Work {
    type Report = WorkReport;
    type Tools = Client;

    fn lane(&self) -> &'static str {
        match self {
            Self::Import { .. } => "import",
            // A site gets one request at a time, so its accounts take turns.
            Self::Sync { site, .. } => Site::from_id(site).map_or("unknown site", Site::id),
        }
    }

    /// Nothing is fetched while the player has the app offline.
    fn is_possible(&self, client: &Client) -> bool {
        matches!(self, Self::Import { .. }) || !client.is_offline()
    }

    fn progress(&self, report: &WorkReport) -> Option<Progress> {
        let (done, of) = match (self, report) {
            (Self::Import { games, .. }, WorkReport::Import(report)) => {
                (report.totals.read, *games)
            }
            (Self::Import { games, .. }, _) => (0, *games),
            (Self::Sync { .. }, WorkReport::Sync(report)) => (report.done, report.of?),
            (Self::Sync { .. }, _) => return None,
        };
        // There can be more by now than were counted.
        (of > 0).then(|| Progress {
            done: done.min(of),
            of,
        })
    }

    fn run(
        &self,
        client: &Client,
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
                    client,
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
        }
    }
}

#[cfg(test)]
mod tests;
