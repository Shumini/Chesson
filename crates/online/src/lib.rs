//! Fetches the player's games from Chess.com and Lichess into the library, and later only the new ones.
//!
//! [`Sync::run`] blocks until an account is up to date, waits by itself when a site is busy, and can be cancelled from
//! another thread. What was fetched is remembered in the library, so an interrupted sync goes on where it was. How each
//! site is read is in `docs/specs/online-import.md`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod ask;
mod chesscom;
mod filters;
mod lichess;
mod token;

use std::{
    thread,
    time::{Duration, Instant},
};

use chesson_identity::NAME;
use chesson_import::{Cancel, End, Totals, import_games};
use chesson_net::{Client, NetError, Site};
use chesson_store::{Account, Store, StoreError};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use time::OffsetDateTime;

use filters::Facts;
pub use filters::{DaysError, Filters};
pub use token::{LichessToken, TokenError, TokenState};

/// Why games could not be fetched.
#[derive(Debug, thiserror::Error)]
pub enum OnlineError {
    /// It was cancelled, or the account changed meanwhile.
    #[error("Cancelled.")]
    Cancelled,
    /// The account was removed before the sync began.
    #[error("This account was removed.")]
    NoAccount,
    /// The player has the app offline.
    #[error("{NAME} is set to stay offline. Turn that off in Settings to fetch games.")]
    Offline,
    /// The site knows no player with this name.
    #[error("{} has no player named “{name}”.", site.name())]
    NoSuchPlayer {
        /// The site.
        site: Site,
        /// The name.
        name: String,
    },
    /// The site can't be reached, or answers something else than games.
    #[error("{} can't be read right now: {reason}", site.name())]
    Site {
        /// The site.
        site: Site,
        /// What went wrong.
        reason: String,
    },
    /// The library could not take the games.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl OnlineError {
    fn from_net(site: Site, error: NetError) -> Self {
        match error {
            NetError::Offline => Self::Offline,
            NetError::Stopped => Self::Cancelled,
            NetError::Unreachable { reason, .. } | NetError::Refused { reason, .. } => {
                Self::Site { site, reason }
            }
        }
    }

    fn unreadable(site: Site, error: &serde_json::Error) -> Self {
        Self::Site {
            site,
            reason: format!("its answer has another form than expected ({error})"),
        }
    }
}

/// The time, which tests bring along.
pub trait Clock {
    /// The time now.
    fn now(&self) -> OffsetDateTime;
    /// A point in time that a change of the computer's clock doesn't move.
    fn instant(&self) -> Instant;
    /// Waits, but no longer than until `stop` says so.
    fn wait(&self, time: Duration, stop: &dyn Fn() -> bool);
}

/// The computer's clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn instant(&self) -> Instant {
        Instant::now()
    }

    fn wait(&self, time: Duration, stop: &dyn Fn() -> bool) {
        let started = Instant::now();
        while let Some(left) = time.checked_sub(started.elapsed())
            && !stop()
        {
            thread::sleep(left.min(Duration::from_millis(100)));
        }
    }
}

/// What a sync did so far. Counts only what is remembered as fetched, a month or a page of games at a time. A sync that was interrupted can go on with it, so that the counts are those of both.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    /// What became of the games.
    pub totals: Totals,
    /// Games that the account's filters leave out.
    pub filtered: u64,
    /// Games and months that can't be read, up to [`chesson_import::MAX_LISTED`].
    pub problems: Vec<Problem>,
    /// How much was read: months at Chess.com, games at Lichess. Counts what earlier syncs did, too.
    pub done: u64,
    /// How much there is to read, when known.
    pub of: Option<u64>,
    /// When the sync asks the site again, while it waits for that.
    #[serde(skip)]
    pub waiting: Option<OffsetDateTime>,
}

/// Something that was left out, because it can't be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// The game's address, or the month.
    pub what: String,
    /// What is wrong with it.
    pub reason: String,
}

/// The name of a player as the site writes it. Asks the site once.
///
/// # Errors
/// Fails if there is no such player or the site can't be reached.
pub fn find_player(
    client: &Client,
    site: Site,
    name: &str,
    cancel: &Cancel,
) -> Result<String, OnlineError> {
    let name = name.trim();
    let found = match site {
        _ if !is_name(name) => None,
        Site::ChessCom => chesscom::find_player(client, name, cancel)?,
        Site::Lichess => lichess::find_player(client, name, cancel)?,
    };
    found.ok_or_else(|| OnlineError::NoSuchPlayer {
        site,
        name: name.to_owned(),
    })
}

/// Whether a site can have a player with this name. Any other would change the address that is asked.
fn is_name(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    (1..=50).contains(&name.len()) && name.bytes().all(allowed)
}

/// Adds the account of a player that [`find_player`] found. The name counts as the player's own from now on. Returns
/// the account's id, or `None` if it was added before, which keeps its filters.
///
/// # Errors
/// Fails if the library can't be written.
pub fn link(
    store: &mut Store,
    site: Site,
    name: &str,
    filters: &Filters,
) -> Result<Option<i64>, StoreError> {
    store.add_account(site.id(), name, &filters.to_json())
}

/// Gives an account another name, which [`find_player`] found, or other filters. If anything is different, the next
/// sync reads all of its games again. Returns whether the account is there, and no other one has this name.
///
/// # Errors
/// Fails if the library can't be written.
pub fn change(
    store: &mut Store,
    account: i64,
    name: &str,
    filters: &Filters,
) -> Result<bool, StoreError> {
    store.change_account(account, name, &filters.to_json())
}

/// Brings one account up to date.
#[allow(
    missing_debug_implementations,
    reason = "a function and a clock have nothing to show"
)]
pub struct Sync<'a> {
    /// Sends the requests.
    pub client: &'a Client,
    /// Takes the games.
    pub store: &'a mut Store,
    /// Stops the sync, within a second or so.
    pub cancel: &'a Cancel,
    /// Tells the time.
    pub clock: &'a dyn Clock,
    /// What the sync did before it was interrupted, or an empty report. An account that is read from the start, such as
    /// one with new filters, counts from zero in any case.
    pub report: &'a mut SyncReport,
    /// Is told how far the sync has come, after every month or page of games and whenever it waits.
    pub on_progress: &'a mut dyn FnMut(&SyncReport),
}

impl Sync<'_> {
    /// Fetches the games of the account with this id that aren't in the library yet.
    ///
    /// # Errors
    /// Fails if a site or the library does. The games that the report counts are in the library all the same.
    pub fn run(self, account: i64) -> Result<(), OnlineError> {
        let account = self.store.account(account)?;
        let account = account.ok_or(OnlineError::NoAccount)?;
        if account.is_unread() {
            *self.report = SyncReport::default();
        }
        let mut run = Run {
            client: self.client,
            store: self.store,
            cancel: self.cancel,
            clock: self.clock,
            report: self.report.clone(),
            told: self.report,
            on_progress: self.on_progress,
        };
        run.account(&account)
    }
}

/// A sync under way.
struct Run<'a> {
    client: &'a Client,
    store: &'a mut Store,
    cancel: &'a Cancel,
    clock: &'a dyn Clock,
    /// Runs ahead of `told` while a month or a page is being stored. If that is interrupted, it is read again, and
    /// must not count twice.
    report: SyncReport,
    told: &'a mut SyncReport,
    on_progress: &'a mut dyn FnMut(&SyncReport),
}

impl Run<'_> {
    fn account(&mut self, account: &Account) -> Result<(), OnlineError> {
        let filters = Filters::from_json(&account.filters);
        match Site::from_id(&account.site) {
            Some(site) if !is_name(&account.name) => {
                let name = account.name.clone();
                return Err(OnlineError::NoSuchPlayer { site, name });
            }
            Some(Site::ChessCom) => self.chesscom(account, &filters)?,
            Some(Site::Lichess) => self.lichess(account, &filters)?,
            // A site that a newer version of the app knows.
            None => return Ok(()),
        }
        let now = self.clock.now().unix_timestamp();
        still(self.store.set_account_synced(account, now)?)
    }

    /// Tells how far the sync has come. What the report counts must be remembered by now.
    fn tell(&mut self) {
        self.told.clone_from(&self.report);
        (self.on_progress)(self.told);
    }

    fn problem(&mut self, what: String, reason: String) {
        if self.report.problems.len() < chesson_import::MAX_LISTED {
            self.report.problems.push(Problem { what, reason });
        }
    }

    /// Remembers what was fetched, once it is stored.
    fn save(&mut self, account: &Account, progress: &impl Serialize) -> Result<(), OnlineError> {
        // Structs of strings and numbers can always be written as JSON.
        let json = serde_json::to_string(progress).unwrap_or_default();
        still(self.store.set_account_progress(account, &json)?)
    }

    /// Reads the games of an answer one by one, so that one in another form than expected doesn't cost the others. But
    /// if that holds for all of them, it is the site that has changed.
    fn read_games<T: DeserializeOwned>(
        &mut self,
        site: Site,
        games: Vec<Value>,
        link: impl Fn(&Value) -> Option<String>,
    ) -> Result<Vec<T>, OnlineError> {
        let mut good = Vec::with_capacity(games.len());
        let mut bad = Vec::new();
        for game in games {
            match T::deserialize(&game) {
                Ok(game) => good.push(game),
                Err(e) => bad.push((link(&game).unwrap_or_default(), e)),
            }
        }
        if good.is_empty()
            && let Some((_, e)) = bad.first()
        {
            return Err(OnlineError::unreadable(site, e));
        }
        for (link, e) in bad {
            self.report.totals.read += 1;
            self.report.totals.broken += 1;
            self.problem(link, OnlineError::unreadable(site, &e).to_string());
        }
        Ok(good)
    }

    /// Stores the games that the filters let through.
    fn store(
        &mut self,
        site: Site,
        filters: &Filters,
        games: Vec<Fetched>,
    ) -> Result<(), OnlineError> {
        let mut links = Vec::new();
        let mut texts = Vec::new();
        for game in games {
            if game.variant {
                self.report.totals.read += 1;
                self.report.totals.variants += 1;
            } else if !filters.allow(&game.facts) {
                self.report.filtered += 1;
            } else if let Some(pgn) = game.pgn {
                links.push(game.link);
                texts.push(pgn);
            } else {
                self.report.totals.read += 1;
                self.report.totals.broken += 1;
                self.problem(game.link, format!("{} sent no moves for it", site.name()));
            }
        }
        let mut stored = chesson_import::Report::default();
        let end = import_games(self.store, site.id(), texts, &mut stored, self.cancel);
        self.report.totals += stored.totals;
        for broken in stored.broken {
            let index = usize::try_from(broken.number - 1).unwrap_or(usize::MAX);
            if let Some(link) = links.get(index) {
                self.problem(link.clone(), broken.reason);
            }
        }
        match end {
            End::Finished => Ok(()),
            End::Cancelled => Err(OnlineError::Cancelled),
            End::Failed(e) => Err(e.into()),
        }
    }
}

/// Ends a sync whose account was removed or changed.
fn still(matters: bool) -> Result<(), OnlineError> {
    if matters {
        Ok(())
    } else {
        Err(OnlineError::Cancelled)
    }
}

/// A game as a site sends it.
struct Fetched {
    /// Its address, for the player.
    link: String,
    /// `None` when the site sends none.
    pgn: Option<String>,
    /// Whether it is a chess variant.
    variant: bool,
    facts: Facts,
}

/// What was fetched so far. What can't be read is fetched again.
fn progress_of<T: DeserializeOwned + Default>(account: &Account) -> T {
    serde_json::from_str(&account.progress).unwrap_or_default()
}

#[cfg(test)]
mod tests;
