//! The commands of the player's accounts at Chess.com and Lichess.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use chesson_identity::NAME;
use chesson_import::Cancel;
use chesson_jobs::{
    Job, Jobs, Schedule, State as JobState, Work, WorkReport, set_sync_every, sync_every,
};
use chesson_net::{Client, Site};
use chesson_online::{Filters, LichessToken, OnlineError, SyncReport, TokenError, TokenState};
use chesson_store::Account;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{State, ipc::Channel};
use time::OffsetDateTime;

use crate::{
    commands::{AppError, run_blocking},
    library::{Library, SpeedDto, TotalsDto, capitalized, count},
    store::SharedStore,
    watch::{Page, Waker, lock},
};

/// How often to see whether the accounts are due. The syncs themselves are hours apart.
const CHECK_EVERY: Duration = Duration::from_mins(1);
/// The most hours between two syncs that the page may choose.
const MAX_HOURS: u32 = 24 * 7;

/// The accounts, and what their syncs do.
pub(crate) struct Accounts {
    pub(crate) store: SharedStore,
    pub(crate) jobs: Jobs<Work>,
    pub(crate) client: Client,
    pub(crate) page: Page<AccountsDto>,
    pub(crate) changed: Waker,
    /// Stops the request for a name or a token that is under way.
    pub(crate) lookup: Mutex<Cancel>,
    /// Stops the check of a name on the first start, one for each site.
    pub(crate) checks: [Mutex<Cancel>; 2],
    pub(crate) token: LichessToken,
}

impl Accounts {
    /// Reads them all for the page.
    fn list(&self) -> Result<AccountsDto, AppError> {
        // The jobs first: a sync that is done by then has already noted that in the account.
        let jobs = self.jobs.list();
        let (accounts, every) = self
            .store
            .with(|store| Ok((store.accounts()?, sync_every(store)?)))?;
        let accounts = accounts.iter().filter_map(|account| {
            let work = Work::sync(account);
            let job = jobs.iter().find(|job| *job.task == work);
            AccountDto::of(account, job)
        });
        Ok(AccountsDto {
            accounts: accounts.collect(),
            sync_every_hours: every,
            lichess_token: self.token.state().into(),
        })
    }

    pub(crate) fn tell(&self) {
        // If the library can't be read, the page learns that from the commands that it calls.
        if let Ok(accounts) = self.list() {
            self.page.tell(accounts);
        }
    }

    /// Starts a sync that the player asked for, also of an account whose sync is paused.
    fn sync(&self, account: &Account) -> Result<(), AppError> {
        let id = self.jobs.add(Work::sync(account), WorkReport::Nothing)?;
        self.jobs.resume(id);
        Ok(())
    }

    fn account(&self, id: AccountId) -> Result<Account, AppError> {
        let account = self.store.with(|store| store.account(id.0))?;
        account.ok_or_else(|| AppError::InvalidInput("This account was removed.".to_owned()))
    }

    /// Asks a site about what the player typed in this place. Nobody waits any longer for what they typed there before.
    fn look_up<T, E: Into<AppError>>(
        place: &Mutex<Cancel>,
        ask: impl FnOnce(&Cancel) -> Result<T, E>,
    ) -> Result<T, AppError> {
        let cancel = Cancel::default();
        std::mem::replace(&mut *lock(place), cancel.clone()).cancel();
        let found = ask(&cancel).map_err(Into::into)?;
        if cancel.is_cancelled() {
            return Err(OnlineError::Cancelled.into());
        }
        Ok(found)
    }

    /// The name as the site writes it.
    fn find(&self, site: Site, name: &str) -> Result<String, AppError> {
        Self::look_up(&self.lookup, |cancel| {
            chesson_online::find_player(&self.client, site, name, cancel)
        })
    }

    /// The same for a name that is still being typed. Each site has a field of its own there.
    fn check(&self, site: Site, name: &str) -> Result<String, AppError> {
        let [chesscom, lichess] = &self.checks;
        let place = match site {
            Site::ChessCom => chesscom,
            Site::Lichess => lichess,
        };
        Self::look_up(place, |cancel| {
            chesson_online::find_player(&self.client, site, name, cancel)
        })
    }

    fn set_token(&self, text: &str) -> Result<(), AppError> {
        Self::look_up(&self.lookup, |cancel| {
            let token = self.token.check(text, cancel)?;
            let note = |is_there| self.store.with(|store| LichessToken::note(store, is_there));
            let had_one = self.store.with(|store| LichessToken::is_noted(store))?;
            note(true)?;
            let kept = self.token.keep(token, cancel);
            if kept.is_err() {
                note(had_one)?;
            }
            Ok::<_, AppError>(kept?)
        })
    }

    fn remove_token(&self) -> Result<(), AppError> {
        let removed = self.token.remove();
        self.store.with(|store| LichessToken::note(store, false))?;
        removed.map_err(|e| {
            let reason = format!("{NAME} no longer uses the token, but could not delete it. {e}");
            AppError::Keychain(reason)
        })
    }

    fn add(&self, site: Site, name: &str, filters: &Filters) -> Result<AccountId, AppError> {
        let name = self.find(site, name)?;
        let id = self
            .store
            .with(|store| chesson_online::link(store, site, &name, filters))?;
        let id = AccountId(id.ok_or_else(|| in_list(&name))?);
        self.sync(&self.account(id)?)?;
        Ok(id)
    }

    /// Returns whether that started a sync.
    fn change(&self, id: AccountId, name: &str, filters: &Filters) -> Result<bool, AppError> {
        let before = self.account(id)?;
        let name = match Site::from_id(&before.site) {
            Some(site) if name.trim() != before.name => self.find(site, name)?,
            _ => before.name.clone(),
        };
        let changed = self
            .store
            .with(|store| chesson_online::change(store, id.0, &name, filters))?;
        if !changed {
            return Err(in_list(&name));
        }
        let after = self.account(id)?;
        if (&after.name, &after.filters) == (&before.name, &before.filters) {
            return Ok(false);
        }
        // One that is under way still asks for the games as they were chosen before.
        let job = self.jobs.add(Work::sync(&after), WorkReport::Nothing)?;
        self.jobs.restart(job);
        Ok(true)
    }

    fn remove(&self, id: AccountId) -> Result<(), AppError> {
        let account = self.account(id)?;
        self.store.with(|store| store.remove_account(id.0))?;
        // Its games stay, and a sync that is under way stops.
        let work = Work::sync(&account);
        for job in self.jobs.list().iter().filter(|job| *job.task == work) {
            self.jobs.remove(job.id);
        }
        Ok(())
    }
}

fn in_list(name: &str) -> AppError {
    AppError::InvalidInput(format!("{name} is in your list already."))
}

/// Gets the token for Lichess from the system's keychain, if the player gave one. The system may ask them to unlock it,
/// so nothing else waits for this. Until then the games come without the token.
pub(crate) fn load_token(accounts: Arc<Accounts>) {
    thread::spawn(move || {
        if let Ok(true) = accounts.store.with(|store| LichessToken::is_noted(store)) {
            accounts.token.load();
            accounts.changed.wake();
        }
    });
}

/// Syncs the accounts by themselves, for as long as the app runs (FR-IMP-04).
pub(crate) fn keep_current(accounts: Arc<Accounts>) {
    thread::spawn(move || {
        let mut schedule = Schedule::default();
        loop {
            // If the library can't be read now, the next round tries again.
            let _ = accounts.store.with(|store| {
                // Only an open library knows whether the player has the app offline.
                if accounts.client.is_offline() {
                    return Ok(());
                }
                schedule.check(store, &accounts.jobs, OffsetDateTime::now_utc())
            });
            thread::sleep(CHECK_EVERY);
        }
    });
}

impl From<OnlineError> for AppError {
    fn from(e: OnlineError) -> Self {
        match e {
            OnlineError::NoSuchPlayer { .. } => Self::InvalidInput(e.to_string()),
            OnlineError::Store(e) => e.into(),
            e => Self::Online(e.to_string()),
        }
    }
}

impl From<TokenError> for AppError {
    fn from(e: TokenError) -> Self {
        match e {
            TokenError::Unknown => Self::InvalidInput(e.to_string()),
            TokenError::Online(e) => e.into(),
            TokenError::Keychain(e) => Self::Keychain(e.to_string()),
        }
    }
}

/// The number of an account in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub(crate) struct AccountId(#[specta(type = specta_typescript::Number)] pub(crate) i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub(crate) enum SiteDto {
    #[serde(rename = "chesscom")]
    ChessCom,
    #[serde(rename = "lichess")]
    Lichess,
}

impl From<SiteDto> for Site {
    fn from(site: SiteDto) -> Self {
        match site {
            SiteDto::ChessCom => Self::ChessCom,
            SiteDto::Lichess => Self::Lichess,
        }
    }
}

impl From<Site> for SiteDto {
    fn from(site: Site) -> Self {
        match site {
            Site::ChessCom => Self::ChessCom,
            Site::Lichess => Self::Lichess,
        }
    }
}

/// Which games to fetch.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FiltersDto {
    /// Empty for all.
    pub(crate) speeds: Vec<SpeedDto>,
    pub(crate) rated: Option<bool>,
    /// The first day, such as `2026-12-01`.
    pub(crate) from: Option<String>,
    /// The last day.
    pub(crate) to: Option<String>,
}

impl From<Filters> for FiltersDto {
    fn from(filters: Filters) -> Self {
        Self {
            speeds: filters.speeds.into_iter().map(Into::into).collect(),
            rated: filters.rated,
            from: filters.from.map(|day| day.to_string()),
            to: filters.to.map(|day| day.to_string()),
        }
    }
}

impl TryFrom<FiltersDto> for Filters {
    type Error = AppError;

    fn try_from(filters: FiltersDto) -> Result<Self, AppError> {
        Self {
            speeds: filters.speeds.into_iter().map(Into::into).collect(),
            rated: filters.rated,
            ..Self::default()
        }
        .between(filters.from.as_deref(), filters.to.as_deref())
        .map_err(|e| AppError::InvalidInput(e.to_string()))
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountsDto {
    pub(crate) accounts: Vec<AccountDto>,
    /// `None` when they sync only when the player asks.
    pub(crate) sync_every_hours: Option<u32>,
    pub(crate) lichess_token: TokenDto,
}

/// How it is going with the player's personal token for Lichess. The page never gets the token itself.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum TokenDto {
    /// There is none.
    None,
    /// Lichess gets it with every request.
    Sent,
    /// Lichess no longer takes it. The games come without it.
    Refused,
    /// It can't be read from the system's keychain now.
    Unreadable { reason: String },
}

impl From<TokenState> for TokenDto {
    fn from(state: TokenState) -> Self {
        match state {
            TokenState::None => Self::None,
            TokenState::Sent => Self::Sent,
            TokenState::Refused => Self::Refused,
            TokenState::Unreadable(reason) => Self::Unreadable { reason },
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountDto {
    pub(crate) id: AccountId,
    pub(crate) site: SiteDto,
    pub(crate) name: String,
    pub(crate) filters: FiltersDto,
    /// When all of its games were last fetched, in milliseconds of Unix time.
    #[specta(type = Option<specta_typescript::Number>)]
    pub(crate) synced_at: Option<i64>,
    pub(crate) sync: SyncDto,
    /// Another number each time its sync is done or has failed. `None` if none has since the app started.
    #[specta(type = Option<specta_typescript::Number>)]
    pub(crate) ended: Option<u64>,
}

/// What the sync of an account does, or did since the app started.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum SyncDto {
    /// There was none.
    None,
    /// Another account of the site has its turn.
    Queued,
    Running {
        report: SyncReportDto,
    },
    Paused {
        report: SyncReportDto,
    },
    Done {
        report: SyncReportDto,
    },
    Failed {
        reason: String,
        report: SyncReportDto,
    },
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncReportDto {
    pub(crate) totals: TotalsDto,
    /// Games that the filters left out.
    pub(crate) filtered: u32,
    /// The first games and months that can't be read.
    pub(crate) problems: Vec<SyncProblemDto>,
    /// How much was read: months at Chess.com, games at Lichess.
    pub(crate) done: u32,
    /// How much there is to read, when known.
    pub(crate) of: Option<u32>,
    /// When the site is asked again, in milliseconds of Unix time, while the sync waits for that.
    #[specta(type = Option<specta_typescript::Number>)]
    pub(crate) waiting_until: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncProblemDto {
    /// The game's address, or the month.
    pub(crate) what: String,
    pub(crate) reason: String,
}

impl AccountDto {
    /// `None` for an account at a site that only a newer version of the app knows.
    fn of(account: &Account, job: Option<&Job<Work>>) -> Option<Self> {
        Some(Self {
            id: AccountId(account.id),
            site: Site::from_id(&account.site)?.into(),
            name: account.name.clone(),
            filters: Filters::from_json(&account.filters).into(),
            synced_at: account.synced_at.map(|seconds| seconds * 1000),
            sync: job.map_or(SyncDto::None, SyncDto::of),
            ended: job.and_then(|job| job.ended),
        })
    }
}

impl SyncDto {
    fn of(job: &Job<Work>) -> Self {
        let nothing = SyncReport::default();
        let report = SyncReportDto::of(match &job.report {
            WorkReport::Sync(report) => report,
            _ => &nothing,
        });
        match &job.state {
            JobState::Queued => Self::Queued,
            JobState::Running => Self::Running { report },
            JobState::Paused => Self::Paused { report },
            JobState::Done => Self::Done { report },
            JobState::Failed(reason) => Self::Failed {
                reason: capitalized(reason),
                report,
            },
            JobState::Cancelled => Self::None,
        }
    }
}

impl SyncReportDto {
    pub(crate) fn of(report: &SyncReport) -> Self {
        let problems = report.problems.iter().map(|problem| SyncProblemDto {
            what: problem.what.clone(),
            reason: capitalized(&problem.reason),
        });
        Self {
            totals: report.totals.into(),
            filtered: count(report.filtered),
            problems: problems.collect(),
            done: count(report.done),
            of: report.of.map(count),
            waiting_until: report.waiting.map(|until| until.unix_timestamp() * 1000),
        }
    }
}

/// Sends the accounts to the page, now and whenever something about them changes. Replaces the page that listened
/// before.
#[tauri::command]
pub(crate) async fn watch_accounts(
    library: State<'_, Library>,
    events: Channel<AccountsDto>,
) -> Result<(), AppError> {
    let accounts = Arc::clone(&library.accounts);
    run_blocking(move || {
        accounts.page.listen(events);
        // Says why, if the accounts can't be read.
        accounts.list()?;
        accounts.changed.wake();
        Ok(())
    })
    .await?
}

/// Runs `work` on the accounts, away from the thread that draws the window, and tells the page of what changed.
async fn with_accounts<T: Send + 'static>(
    library: &Library,
    work: impl FnOnce(&Accounts) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let accounts = Arc::clone(&library.accounts);
    run_blocking(move || {
        let result = work(&accounts);
        accounts.changed.wake();
        result
    })
    .await?
}

/// Adds the account of the player with this name, if the site has one, and starts to fetch its games.
#[tauri::command]
pub(crate) async fn add_account(
    library: State<'_, Library>,
    site: SiteDto,
    name: String,
    filters: FiltersDto,
) -> Result<AccountId, AppError> {
    let filters = filters.try_into()?;
    with_accounts(&library, move |accounts| {
        accounts.add(site.into(), &name, &filters)
    })
    .await
}

/// Asks a site for the player with this name while the player types it, and returns the name as the site writes it.
#[tauri::command]
pub(crate) async fn check_player(
    library: State<'_, Library>,
    site: SiteDto,
    name: String,
) -> Result<String, AppError> {
    let accounts = Arc::clone(&library.accounts);
    run_blocking(move || accounts.check(site.into(), &name)).await?
}

/// Gives up on a name or a token that is being looked up, because the player closed the window.
#[tauri::command]
pub(crate) fn cancel_lookup(library: State<'_, Library>) {
    lock(&library.accounts.lookup).cancel();
}

/// Gives an account another name or other filters. If anything is different, its games are fetched again. Returns
/// whether they are.
#[tauri::command]
pub(crate) async fn change_account(
    library: State<'_, Library>,
    id: AccountId,
    name: String,
    filters: FiltersDto,
) -> Result<bool, AppError> {
    let filters = filters.try_into()?;
    with_accounts(&library, move |accounts| {
        accounts.change(id, &name, &filters)
    })
    .await
}

/// Removes an account. Its games stay in the library.
#[tauri::command]
pub(crate) async fn remove_account(
    library: State<'_, Library>,
    id: AccountId,
) -> Result<(), AppError> {
    with_accounts(&library, move |accounts| accounts.remove(id)).await
}

/// Fetches the new games of an account now.
#[tauri::command]
pub(crate) async fn sync_account(
    library: State<'_, Library>,
    id: AccountId,
) -> Result<(), AppError> {
    with_accounts(&library, move |accounts| {
        accounts.sync(&accounts.account(id)?)
    })
    .await
}

/// Changes how often the accounts sync by themselves, or turns that off.
#[tauri::command]
pub(crate) async fn set_sync_interval(
    library: State<'_, Library>,
    hours: Option<u32>,
) -> Result<(), AppError> {
    if hours.is_some_and(|hours| !(1..=MAX_HOURS).contains(&hours)) {
        return Err(AppError::InvalidInput(
            "Choose between an hour and a week.".to_owned(),
        ));
    }
    with_accounts(&library, move |accounts| {
        Ok(accounts.store.with(|store| set_sync_every(store, hours))?)
    })
    .await
}

/// Keeps the player's personal token for Lichess in the system's keychain, if Lichess knows it.
#[tauri::command]
pub(crate) async fn set_lichess_token(
    library: State<'_, Library>,
    token: String,
) -> Result<(), AppError> {
    with_accounts(&library, move |accounts| accounts.set_token(&token)).await
}

/// Tries again to read the token from the system's keychain.
#[tauri::command]
pub(crate) async fn retry_lichess_token(library: State<'_, Library>) -> Result<(), AppError> {
    with_accounts(&library, |accounts| {
        accounts.token.load();
        Ok(())
    })
    .await
}

/// Deletes the token from the system's keychain.
#[tauri::command]
pub(crate) async fn remove_lichess_token(library: State<'_, Library>) -> Result<(), AppError> {
    with_accounts(&library, Accounts::remove_token).await
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, sync::mpsc};

    use chesson_net::testing::{Reply, Server};
    use chesson_secrets::Keychain;
    use serde_json::{Value, json};
    use tauri::{Manager, async_runtime::block_on, ipc::InvokeResponseBody, test::mock_app};

    use super::*;

    fn all() -> FiltersDto {
        Filters::default().into()
    }

    /// Waits until the only account's sync is like this.
    fn wait_for(events: &mpsc::Receiver<Value>, sync: &str) -> Value {
        loop {
            let event = events.recv_timeout(Duration::from_secs(20)).unwrap();
            let account = &event["accounts"][0];
            if account["sync"]["kind"] == sync {
                return account.clone();
            }
        }
    }

    // Verifies: FR-IMP-01, FR-IMP-05, FR-IMP-10
    #[test]
    fn an_account_is_added_synced_changed_and_removed() {
        let game = r#"{"games": [{"url": "", "time_control": "60", "pgn": "[White \"Ann\"]\n\n1. e4 *"}]}"#;
        let server = Server::start(move |request| match &*request.path {
            "/pub/player/ann" | "/pub/player/anna" => {
                let name = &request.path["/pub/player/".len()..];
                let shown = name.replacen('a', "A", 1);
                let url = format!("https://www.chess.com/member/{shown}");
                Reply::new(200, json!({ "username": name, "url": url }).to_string())
            }
            path if path.ends_with("/archives") => {
                Reply::new(200, r#"{"archives": ["https://x/2026/12"]}"#)
            }
            path if path.ends_with("/2026/12") => Reply::new(200, game),
            _ => Reply::new(404, ""),
        });
        let folder = tempfile::tempdir().unwrap();
        let app = mock_app();
        app.manage(Library::for_test(
            folder.path(),
            server.client(Site::ChessCom),
            Keychain::in_memory(),
        ));
        let (sender, events) = mpsc::channel();
        let page = Channel::new(move |event| {
            if let InvokeResponseBody::Json(event) = event {
                // The test may have ended.
                let _ = sender.send(serde_json::from_str(&event).unwrap());
            }
            Ok(())
        });
        block_on(watch_accounts(app.state(), page)).unwrap();
        let first = events.recv_timeout(Duration::from_secs(20)).unwrap();
        assert_eq!(
            first,
            json!({ "accounts": [], "syncEveryHours": 6, "lichessToken": { "kind": "none" } })
        );

        let add = |name: &str| {
            let name = name.to_owned();
            block_on(add_account(app.state(), SiteDto::ChessCom, name, all()))
        };
        assert!(
            matches!(add("Bob"), Err(AppError::InvalidInput(reason)) if reason.contains("Bob"))
        );
        let id = add(" ann ").unwrap();
        let done = wait_for(&events, "done");
        assert_eq!(done["name"], "Ann");
        assert_eq!(done["sync"]["report"]["totals"]["stored"], 1);
        assert!(done["syncedAt"].is_number());
        let store = &app.state::<Library>().accounts.store;
        assert!(store.with(|s| s.my_names_set()).unwrap().contains("Ann"));

        let rapid = FiltersDto {
            speeds: vec![SpeedDto::Rapid],
            ..all()
        };
        let again = |name: &str, filters: &FiltersDto| {
            let changed = change_account(app.state(), id, name.into(), filters.clone());
            block_on(changed).unwrap()
        };
        assert!(add("ANN").is_err(), "it is there already");
        assert!(!again("Ann", &all()), "nothing changed");
        assert!(again("Ann", &rapid));
        while wait_for(&events, "done")["sync"]["report"]["filtered"] != 1 {}
        assert!(again("anna", &all()));
        while wait_for(&events, "done")["name"] != "Anna" {}
        let twice = add("ann").unwrap();
        let taken = change_account(app.state(), twice, "anna".into(), all());
        assert!(matches!(block_on(taken), Err(AppError::InvalidInput(_))));

        for id in [id, twice] {
            block_on(remove_account(app.state(), id)).unwrap();
        }
        assert!(block_on(sync_account(app.state(), id)).is_err());
        block_on(set_sync_interval(app.state(), None)).unwrap();
        let is_last =
            |event: Value| event["accounts"] == json!([]) && event["syncEveryHours"].is_null();
        while !is_last(events.recv_timeout(Duration::from_secs(20)).unwrap()) {}
        // One that was running goes once it has stopped.
        let jobs = app.state::<Library>().accounts.jobs.clone();
        let is_sync = |job: &chesson_jobs::Job<Work>| matches!(*job.task, Work::Sync { .. });
        while jobs.list().iter().any(is_sync) {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(block_on(set_sync_interval(app.state(), Some(0))).is_err());
    }
    // Verifies: FR-IMP-04
    #[test]
    fn accounts_sync_as_soon_as_the_app_starts() {
        let server = Server::start(|_| Reply::new(200, r#"{"archives": []}"#));
        let folder = tempfile::tempdir().unwrap();
        let start = || {
            let client = server.client(Site::ChessCom);
            Library::for_test(folder.path(), client, Keychain::in_memory())
        };
        let library = start();
        let linked = library
            .accounts
            .store
            .with(|store| chesson_online::link(store, Site::ChessCom, "Ann", &Filters::default()));
        let id = linked.unwrap().unwrap();
        let account = library.accounts.account(AccountId(id)).unwrap();
        let was_synced = library
            .accounts
            .store
            .with(|store| store.set_account_synced(&account, 1));
        assert!(was_synced.unwrap());

        let library = start();
        keep_current(Arc::clone(&library.accounts));
        let begin = std::time::Instant::now();
        while library.accounts.account(AccountId(id)).unwrap().synced_at == Some(1) {
            assert!(begin.elapsed() < Duration::from_secs(20), "no sync");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Every file in the folder, with its content.
    fn files_in(folder: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files = Vec::new();
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files.extend(files_in(&path));
            } else {
                files.push((path.display().to_string(), fs::read(&path).unwrap()));
            }
        }
        files
    }

    // Verifies: FR-IMP-03, NFR-SEC-03, NFR-PRIV-04
    #[test]
    fn a_token_is_in_no_file_of_the_app() {
        const TOKEN: &str = "lip_MARKER1234567890";
        let is_revoked = Arc::new(Mutex::new(false));
        let revoked = Arc::clone(&is_revoked);
        let server = Server::start(move |request| match &*request.path {
            _ if *lock(&revoked) && request.header("authorization").is_some() => {
                Reply::new(401, r#"{"error": "No such token"}"#)
            }
            "/api/account" => Reply::new(200, "{}"),
            path if path.starts_with("/api/user/") => Reply::new(200, r#"{"username": "Ann"}"#),
            _ => Reply::new(200, ""),
        });
        let folder = tempfile::tempdir().unwrap();
        chesson_logs::start(&folder.path().join("logs")).unwrap();
        let keychain = Keychain::in_memory();
        let start = || {
            let app = mock_app();
            let client = server.client(Site::Lichess);
            app.manage(Library::for_test(folder.path(), client, keychain.clone()));
            let accounts = Arc::clone(&app.state::<Library>().accounts);
            // Until the library is open, the app stays offline.
            accounts.list().unwrap();
            load_token(accounts);
            app
        };
        let state = |app: &tauri::App<_>| app.state::<Library>().accounts.token.state();
        let sync = |app: &tauri::App<_>| {
            let accounts = Arc::clone(&app.state::<Library>().accounts);
            let id = AccountId(accounts.store.with(|store| store.accounts()).unwrap()[0].id);
            block_on(sync_account(app.state(), id)).unwrap();
            while accounts.jobs.list()[0].state.is_active() {
                thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(accounts.jobs.list()[0].state, JobState::Done);
        };

        let app = start();
        block_on(set_lichess_token(app.state(), format!(" {TOKEN}\n"))).unwrap();
        block_on(add_account(
            app.state(),
            SiteDto::Lichess,
            "ann".into(),
            all(),
        ))
        .unwrap();
        sync(&app);
        assert_eq!(state(&app), TokenState::Sent);

        // The next start has it from the keychain, and goes on without it once it was revoked.
        let app = start();
        while state(&app) != TokenState::Sent {
            thread::sleep(Duration::from_millis(5));
        }
        *lock(&is_revoked) = true;
        sync(&app);
        assert_eq!(state(&app), TokenState::Refused);
        let refused = block_on(set_lichess_token(app.state(), TOKEN.into()));
        assert!(matches!(refused, Err(AppError::InvalidInput(reason)) if !reason.contains(TOKEN)));

        let bearer = format!("Bearer {TOKEN}");
        let sent = server.received();
        assert!(
            sent.iter()
                .any(|request| request.header("authorization") == Some(&bearer))
        );
        app.state::<Library>()
            .store
            .file()
            .back_up_daily(1_798_277_400_000)
            .unwrap();
        let files = files_in(folder.path());
        assert!(files.iter().any(|(path, _)| path.contains("backups")));
        let has = |text: &str| {
            let holds = |bytes: &[u8]| {
                bytes
                    .windows(text.len())
                    .any(|part| part == text.as_bytes())
            };
            files
                .iter()
                .find(|(_, bytes)| holds(bytes))
                .map(|(path, _)| path)
        };
        assert!(has("the token was refused").is_some_and(|path| path.contains("chesson.log")));
        assert!(
            has("lichess_token").is_some(),
            "the library notes that there is one"
        );
        assert_eq!(has("MARKER"), None);

        block_on(remove_lichess_token(app.state())).unwrap();
        assert_eq!(state(&app), TokenState::None);
        assert_eq!(keychain.get("lichess-token"), Ok(None));
    }

    #[test]
    fn without_a_keychain_no_token_is_noted_and_an_old_note_can_go() {
        let server = Server::start(|_| Reply::new(200, "{}"));
        let folder = tempfile::tempdir().unwrap();
        let keychain = Keychain::in_memory();
        keychain.set_broken(true);
        let app = mock_app();
        let client = server.client(Site::Lichess);
        app.manage(Library::for_test(folder.path(), client, keychain));
        let accounts = Arc::clone(&app.state::<Library>().accounts);
        let is_noted = || accounts.store.with(|store| LichessToken::is_noted(store));
        assert!(!is_noted().unwrap());

        let failed = block_on(set_lichess_token(app.state(), "lip_a".into()));
        assert!(matches!(failed, Err(AppError::Keychain(_))));
        assert!(!is_noted().unwrap());

        let noted = accounts.store.with(|store| LichessToken::note(store, true));
        noted.unwrap();
        block_on(retry_lichess_token(app.state())).unwrap();
        assert!(matches!(accounts.token.state(), TokenState::Unreadable(_)));
        assert!(block_on(remove_lichess_token(app.state())).is_err());
        assert!(!is_noted().unwrap());
        assert_eq!(accounts.token.state(), TokenState::None);
    }
}
