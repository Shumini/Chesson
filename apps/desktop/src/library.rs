//! The commands of the games library: importing PGN and listing games.
//!
//! The page never names a file. It asks for the system's file dialog, or the player drops files on the window, and
//! both hand the paths to Rust directly.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread,
};

use chesson_backup::LibraryFile;
use chesson_core::{Pace, Speed};
use chesson_engine::{Heat, Machine, Pool};
use chesson_import::{Offer, Report, Session, Source, State as OfferState, Totals};
use chesson_jobs::{
    Change, Job, Jobs, Notice, State as JobState, Tools, Work, WorkReport, is_offline,
};
use chesson_net::Client;
use chesson_online::LichessToken;
use chesson_puzzles::{Packs, PublicKey};
use chesson_review::Reviewer;
use chesson_secrets::Keychain;
use chesson_store::{
    GameCounts, GameFilter, GameQuery, GameSort, GameSummary, Outcome, Selection, Side, Store,
    StoreError,
};
use chesson_updates::Updates;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{DragDropEvent, Manager, Runtime, State, Window, WindowEvent, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

use crate::{
    accounts::{self, Accounts},
    analyze::{Analyze, bundled_engine},
    background::{Background, JobId},
    backup::{self, Care, StartDto},
    commands::{AppError, open_outside, run_blocking},
    erase::Erasure,
    review::Reviews,
    store::SharedStore,
    training::Training,
    updates::Updating,
    watch::{Page, Waker, follow, lock},
};

/// How many file names the page gets of an offer. The count tells the rest.
const MAX_NAMES: usize = 5;
/// The most games one call returns.
const MAX_PAGE: u32 = 500;

/// The open library and the work in the background that feeds it.
pub(crate) struct Library {
    pub(crate) store: SharedStore,
    pub(crate) care: Arc<Care>,
    imports: Arc<Imports>,
    pub(crate) accounts: Arc<Accounts>,
    pub(crate) background: Arc<Background>,
    pub(crate) packs: Packs,
    pub(crate) training: Training,
}

/// What the import window shows.
struct Imports {
    /// What the player chose to import. Once they start it, it is a job.
    offer: Session,
    jobs: Jobs<Work>,
    page: Page<ImportEvent>,
    changed: Waker,
}

/// Who has to know what about the jobs.
struct Listeners {
    imports: Waker,
    syncs: Waker,
    jobs: Waker,
    new_games: Waker,
    reviews: Waker,
    /// How the job that reviews games stood when the reviews were woken.
    last_review: Mutex<Option<(JobState, u64)>>,
}

impl Listeners {
    /// Wakes those whom a change concerns, and returns what the player should know.
    fn hear(&self, change: Change<'_, Work>) -> Option<Notice> {
        self.jobs.wake();
        let Change::Updated(job) = change else {
            self.imports.wake();
            self.syncs.wake();
            return None;
        };
        match &*job.task {
            Work::Import { .. } => self.imports.wake(),
            Work::Sync { .. } => self.syncs.wake(),
            // Not each step of a review, because the page then gets the whole review again.
            Work::Review => {
                let done = match &job.report {
                    WorkReport::Review(report) => report.done,
                    _ => 0,
                };
                let now = Some((job.state.clone(), done));
                let mut last = lock(&self.last_review);
                if *last != now {
                    *last = now;
                    self.reviews.wake();
                }
            }
            Work::Download { .. } => {}
        }
        if !job.state.is_active() && job.report.has_new_games() {
            self.new_games.wake();
        }
        Notice::of(job)
    }
}

impl Library {
    /// Puts the library in place that was prepared for this start, if there is one, or has it moved to another folder. Until
    /// then everyone who needs the library waits. `erased` tells what became of deleting everything, if the player asked
    /// for that. `updated` are the updates, if an older version used the library before. `on_notice` gets what the player
    /// should know when long work ends. `reviews_changed` is woken when a review of the background is done, or the work
    /// stops or goes on.
    pub(crate) fn new(
        file: LibraryFile,
        erased: Option<StartDto>,
        updated: Option<Updates>,
        tools: Tools,
        keychain: Keychain,
        on_notice: impl Fn(Notice) + Send + Sync + 'static,
        reviews_changed: Waker,
    ) -> Self {
        let held = file.hold_back();
        let takes_time = file.takes_time() || updated.is_some();
        let client = tools.client.clone();
        let packs = tools.packs.clone();
        let (import_changed, import_wakes) = Waker::new();
        let (accounts_changed, account_wakes) = Waker::new();
        let (jobs_changed, job_wakes) = Waker::new();
        let (games_changed, game_wakes) = Waker::new();
        let library = file.clone();
        let listeners = Listeners {
            imports: import_changed.clone(),
            syncs: accounts_changed.clone(),
            jobs: jobs_changed.clone(),
            new_games: games_changed.clone(),
            reviews: reviews_changed.clone(),
            last_review: Mutex::default(),
        };
        // Until the library says otherwise, nothing is sent (FR-DAT-08).
        client.set_offline(true);
        let network = client.clone();
        let is_known = AtomicBool::new(false);
        let jobs = Jobs::new(
            move || {
                let store = library.open()?;
                // The first one is opened before any job runs. Later the player may change the setting any time.
                if !is_known.load(Ordering::Relaxed) {
                    network.set_offline(is_offline(&store)?);
                    is_known.store(true, Ordering::Relaxed);
                }
                Ok(store)
            },
            tools,
            move |change| {
                if let Some(notice) = listeners.hear(change) {
                    on_notice(notice);
                }
            },
        );
        let store = SharedStore::new(file, jobs.clone());
        let shared = store.clone();
        let offers = import_changed.clone();
        let imports = Arc::new(Imports {
            offer: Session::new(move |_| offers.wake()),
            jobs: jobs.clone(),
            page: Page::default(),
            changed: import_changed,
        });
        follow(import_wakes, Arc::downgrade(&imports), |imports| {
            imports.page.tell(ImportEvent::State(imports.state()));
        });
        let background = Arc::new(Background {
            store: store.clone(),
            jobs: jobs.clone(),
            client: client.clone(),
            page: Page::default(),
            changed: jobs_changed,
            games_changed,
            reviews_changed,
        });
        follow(job_wakes, Arc::downgrade(&background), Background::tell);
        follow(game_wakes, Arc::downgrade(&background), Background::review);
        let care = Arc::new(Care::new(store.clone(), jobs.clone()));
        let starting = Arc::clone(&care);
        let start = move || {
            starting.start(erased, updated.as_ref());
            drop(held);
        };
        if takes_time {
            // Gigabytes take a while to copy, and the window tells the player meanwhile.
            thread::spawn(start);
        } else {
            start();
        }
        let accounts = Arc::new(Accounts {
            store: store.clone(),
            jobs,
            token: LichessToken::new(client.clone(), keychain),
            client,
            page: Page::default(),
            changed: accounts_changed,
            lookup: Mutex::default(),
            checks: Default::default(),
        });
        follow(account_wakes, Arc::downgrade(&accounts), Accounts::tell);
        Self {
            store,
            care,
            imports,
            accounts,
            background,
            training: Training::new(shared, packs.clone()),
            packs,
        }
    }
}

#[cfg(test)]
impl Library {
    /// A library with an engine that isn't one, and no one who hears of notices.
    pub(crate) fn for_test(folder: &Path, client: Client, keychain: Keychain) -> Self {
        let packs = packs(folder);
        Self::with_packs(folder, client, keychain, packs)
    }

    /// The same, with packs that a test signs.
    pub(crate) fn with_packs(
        folder: &Path,
        client: Client,
        keychain: Keychain,
        packs: Packs,
    ) -> Self {
        let tools = Tools {
            client,
            reviewer: Reviewer::new(chesson_review::testing::Scripted::default()),
            packs,
        };
        let file = LibraryFile::new(folder, "1.2.3");
        Self::new(file, None, None, tools, keychain, drop, Waker::new().0)
    }
}

/// The puzzle packs are beside the library, because they are no data of the player (FR-DAT-09).
fn packs(folder: &Path) -> Packs {
    Packs::new(folder.join("packs"), PublicKey::CHESSON)
}

fn is_import(work: &Work) -> bool {
    matches!(work, Work::Import { .. })
}

impl Imports {
    /// The import that the window is about: the one that is running or waits, or else the one that ended last. A paused
    /// one is left to the jobs panel, so that the player can import something else meanwhile.
    fn current(&self) -> Option<Job<Work>> {
        let jobs = self.jobs.list().into_iter();
        jobs.filter(|job| is_import(&job.task) && job.state != JobState::Paused)
            .max_by_key(|job| (job.state.is_active(), job.ended))
    }

    /// The report of an import that has ended.
    fn report(&self, id: JobId) -> Option<ImportStateDto> {
        let job = self.jobs.list().into_iter().find(|job| job.id == id.0)?;
        ImportStateDto::of(&job).filter(|state| matches!(state, ImportStateDto::Done { .. }))
    }

    fn state(&self) -> ImportStateDto {
        match self.offer.state() {
            OfferState::Idle => self
                .current()
                .and_then(|job| ImportStateDto::of(&job))
                .unwrap_or(ImportStateDto::Idle),
            OfferState::Counting => ImportStateDto::Counting,
            OfferState::Ready(offer) => ImportStateDto::Ready {
                offer: (&offer).into(),
            },
            OfferState::Starting(offer) => ImportStateDto::Importing {
                offer: OfferDto::of(&offer.sources, offer.games),
                totals: Totals::default().into(),
            },
        }
    }

    /// Offers games for import, unless one runs, because the window shows one at a time. The report of the last one
    /// is closed.
    fn offer(&self, offer: impl FnOnce(&Session)) -> Result<(), AppError> {
        if matches!(self.offer.state(), OfferState::Starting(_))
            || self.current().is_some_and(|job| job.state.is_active())
        {
            return Err(AppError::InvalidInput(
                "An import is already running. Wait for it to finish, or cancel it first."
                    .to_owned(),
            ));
        }
        offer(&self.offer);
        self.jobs.remove_ended(is_import);
        Ok(())
    }

    /// Makes a job of the offer.
    fn start(&self) -> Result<(), AppError> {
        let Some(offer) = self.offer.start() else {
            return Err(AppError::InvalidInput(
                "Choose the games to import first.".to_owned(),
            ));
        };
        let report = WorkReport::Import(offer.report());
        let work = Work::Import {
            sources: offer.sources.to_vec(),
            games: offer.games,
        };
        let added = self.jobs.add(work, report);
        let is_wanted = self.offer.started(added.is_ok());
        let import = added?;
        if is_wanted {
            // The same one may be there already, paused.
            self.jobs.resume(import);
        } else {
            // The player cancelled it meanwhile.
            self.jobs.remove(import);
        }
        Ok(())
    }

    /// Stops a running import, or closes the offer or report.
    fn cancel(&self) {
        if !matches!(self.offer.state(), OfferState::Idle) {
            self.offer.clear();
        } else if let Some(import) = self.current() {
            match import.state {
                JobState::Queued | JobState::Running | JobState::Paused => {
                    self.jobs.cancel(import.id);
                }
                JobState::Done | JobState::Failed(_) | JobState::Cancelled => {
                    self.jobs.remove(import.id);
                }
            }
        }
    }
}

/// Makes the library available to the commands. Its folder is the app's data folder (FR-DAT-09). On Windows that is the
/// local one: a roaming folder is copied over the network at every sign-in, which a library of gigabytes can't be.
pub(crate) fn set_up<R: Runtime>(app: &tauri::App<R>) -> Result<(), Box<dyn std::error::Error>> {
    let folder = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&folder)?;
    let (sender, notices) = channel();
    let engine = bundled_engine()?;
    let heat = Heat::of_this_computer()?;
    let engines = Pool::new(
        engine.clone(),
        Machine::this().engines(),
        Some(heat.clone()),
    );
    let reviewer = Reviewer::new(engines);
    let tools = Tools {
        client: Client::new(),
        reviewer: reviewer.clone(),
        packs: packs(&folder),
    };
    let (reviews_changed, review_wakes) = Waker::new();
    let on_notice = move |notice| {
        // Phones have no one who listens yet (Phase 3).
        let _ = sender.send(notice);
    };
    let updating = app.state::<Updating>();
    let library = Library::new(
        LibraryFile::new(&folder, env!("CARGO_PKG_VERSION")),
        app.state::<Erasure>().take(),
        updating.if_updated(),
        tools,
        Keychain::new(),
        on_notice,
        reviews_changed.clone(),
    );
    #[cfg(desktop)]
    crate::notices::show_all(
        app.handle().clone(),
        Arc::downgrade(&library.background),
        notices,
    );
    #[cfg(mobile)]
    drop(notices);
    #[cfg(desktop)]
    if library.care.has_restarted()
        && let Some(window) = app.get_webview_window("main")
    {
        // macOS starts an app again behind the others.
        let _ = window.set_focus();
    }
    backup::take_care(Arc::clone(&library.care));
    updating.keep_current(library.background.client.clone());
    // Opening the library goes on with the jobs that the last run left.
    accounts::keep_current(Arc::clone(&library.accounts));
    accounts::load_token(Arc::clone(&library.accounts));
    // Games may have been left without a review, for example when the app was closed.
    library.background.games_changed.wake();
    let store = library.store.clone();
    app.manage(Reviews::new(
        &library,
        reviewer.clone(),
        reviews_changed,
        review_wakes,
    ));
    let training = library.training.clone();
    app.manage(Analyze::new(store, engine, Some(heat), reviewer, training));
    app.manage(library);
    Ok(())
}

/// Offers files dropped on the window for import.
pub(crate) fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let WindowEvent::DragDrop(event) = event else {
        return;
    };
    let Some(library) = window.try_state::<Library>() else {
        return;
    };
    match event {
        // On macOS, dragged text and links come without a path.
        DragDropEvent::Enter { paths, .. } if !paths.is_empty() => {
            library.imports.page.tell(ImportEvent::Dragging(true));
        }
        DragDropEvent::Leave => library.imports.page.tell(ImportEvent::Dragging(false)),
        DragDropEvent::Drop { paths, .. } => {
            library.imports.page.tell(ImportEvent::Dragging(false));
            if !paths.is_empty() {
                drop_files(&library, paths.clone());
            }
        }
        _ => {}
    }
}

/// Offers the files on a thread of its own, because this one draws the window and the library can be busy.
fn drop_files(library: &Library, paths: Vec<PathBuf>) {
    let imports = Arc::clone(&library.imports);
    thread::spawn(
        move || match imports.offer(|session| session.offer_files(paths)) {
            Ok(()) => imports.page.tell(ImportEvent::Dropped),
            Err(AppError::InvalidInput(reason)) => imports.page.tell(ImportEvent::Refused(reason)),
            Err(_) => {}
        },
    );
}

/// An error as the player reads it: with a capital at the start.
pub(crate) fn capitalized(error: &str) -> String {
    let mut chars = error.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

impl From<StoreError> for AppError {
    fn from(e: StoreError) -> Self {
        tracing::warn!("library: {e}");
        Self::Library(capitalized(&e.to_string()))
    }
}

/// What the page is told about the import.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
pub(crate) enum ImportEvent {
    /// The import has a new state.
    State(ImportStateDto),
    /// The player drags files over the window, or stopped doing so.
    Dragging(bool),
    /// The player dropped files, which are offered for import now.
    Dropped,
    /// Dropped files were refused, for this reason.
    Refused(String),
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum ImportStateDto {
    Idle,
    Counting,
    Ready { offer: OfferDto },
    Importing { offer: OfferDto, totals: TotalsDto },
    Done { offer: OfferDto, report: ReportDto },
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OfferDto {
    /// The names of the first files. Empty for pasted text.
    pub(crate) names: Vec<String>,
    pub(crate) file_count: u32,
    pub(crate) games: u32,
    /// The players who may be the person using the app, the most frequent first.
    pub(crate) regulars: Vec<RegularDto>,
    pub(crate) unreadable: Vec<UnreadableDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RegularDto {
    pub(crate) name: String,
    pub(crate) games: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UnreadableDto {
    pub(crate) path: String,
    pub(crate) reason: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TotalsDto {
    pub(crate) read: u32,
    pub(crate) stored: u32,
    pub(crate) continued: u32,
    pub(crate) already_present: u32,
    pub(crate) variants: u32,
    pub(crate) broken: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReportDto {
    pub(crate) end: EndDto,
    pub(crate) totals: TotalsDto,
    /// The first of the broken games. The totals count them all.
    pub(crate) broken: Vec<BrokenGameDto>,
    pub(crate) unreadable: Vec<UnreadableDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", content = "reason", rename_all = "camelCase")]
pub(crate) enum EndDto {
    Finished,
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrokenGameDto {
    /// The name of its file, or `None` for pasted text.
    pub(crate) file: Option<String>,
    pub(crate) number: u32,
    pub(crate) line: u32,
    pub(crate) reason: String,
}

pub(crate) fn count(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl From<&chesson_import::Unreadable> for UnreadableDto {
    fn from(unreadable: &chesson_import::Unreadable) -> Self {
        Self {
            path: unreadable.path.to_string_lossy().into_owned(),
            reason: capitalized(&unreadable.reason),
        }
    }
}

impl OfferDto {
    pub(crate) fn of(sources: &[Source], games: u64) -> Self {
        let files = sources.iter().filter_map(source_name);
        Self {
            names: files.clone().take(MAX_NAMES).collect(),
            file_count: count(files.count() as u64),
            games: count(games),
            regulars: Vec::new(),
            unreadable: Vec::new(),
        }
    }
}

fn report_of(report: &WorkReport) -> Option<&Report> {
    match report {
        WorkReport::Import(report) => Some(report),
        _ => None,
    }
}

/// What became of the games of an import so far.
pub(crate) fn import_totals(report: &WorkReport) -> TotalsDto {
    report_of(report)
        .map_or_default(|report| report.totals)
        .into()
}

/// The name of a file, or `None` for pasted text.
fn source_name(source: &Source) -> Option<String> {
    match source {
        Source::File(path) => Some(file_name(path)),
        Source::Text(_) => None,
    }
}

impl From<&Offer> for OfferDto {
    fn from(offer: &Offer) -> Self {
        let regulars = offer.regulars.iter().map(|player| RegularDto {
            name: player.name.clone(),
            games: count(player.games),
        });
        Self {
            regulars: regulars.collect(),
            unreadable: offer.unreadable.iter().map(Into::into).collect(),
            ..Self::of(&offer.sources, offer.games)
        }
    }
}

impl From<Totals> for TotalsDto {
    fn from(totals: Totals) -> Self {
        Self {
            read: count(totals.read),
            stored: count(totals.stored),
            continued: count(totals.continued),
            already_present: count(totals.already_present),
            variants: count(totals.variants),
            broken: count(totals.broken),
        }
    }
}

impl ReportDto {
    fn of(sources: &[Source], end: EndDto, report: &Report) -> Self {
        Self {
            end,
            totals: report.totals.into(),
            broken: report
                .broken
                .iter()
                .map(|game| BrokenGameDto {
                    file: sources.get(game.source).and_then(source_name),
                    number: count(game.number),
                    line: count(game.line),
                    reason: capitalized(&game.reason),
                })
                .collect(),
            unreadable: report.unreadable.iter().map(Into::into).collect(),
        }
    }
}

impl ImportStateDto {
    /// The state of a job, if it is an import.
    fn of(job: &Job<Work>) -> Option<Self> {
        let Work::Import { sources, games } = &*job.task else {
            return None;
        };
        let nothing = Report::default();
        let report = report_of(&job.report).unwrap_or(&nothing);
        let offer = OfferDto::of(sources, *games);
        let end = match &job.state {
            JobState::Queued | JobState::Running | JobState::Paused => {
                let totals = report.totals.into();
                return Some(Self::Importing { offer, totals });
            }
            JobState::Done => EndDto::Finished,
            JobState::Cancelled => EndDto::Cancelled,
            JobState::Failed(reason) => EndDto::Failed(capitalized(reason)),
        };
        let report = ReportDto::of(sources, end, report);
        Some(Self::Done { offer, report })
    }
}

/// Sends the state of the import to the page, now and whenever it changes. Replaces the page that listened before.
#[tauri::command]
pub(crate) fn watch_import(library: State<'_, Library>, events: Channel<ImportEvent>) {
    library.imports.page.listen(events);
    library.imports.changed.wake();
}

/// The report of an import in the jobs panel. `None` if it is gone or runs again.
#[tauri::command]
pub(crate) async fn import_report(
    library: State<'_, Library>,
    id: JobId,
) -> Result<Option<ImportStateDto>, AppError> {
    let imports = Arc::clone(&library.imports);
    run_blocking(move || imports.report(id)).await
}

/// Lets the player choose PGN files, or a folder with PGN files, and offers them for import.
#[tauri::command]
pub(crate) async fn choose_import_files<R: Runtime>(
    app: tauri::AppHandle<R>,
    library: State<'_, Library>,
    folder: bool,
) -> Result<(), AppError> {
    let dialog = app.dialog().file();
    let chosen = run_blocking(move || {
        if folder {
            #[cfg(desktop)]
            return dialog.blocking_pick_folders();
            #[cfg(mobile)]
            return None;
        }
        dialog.add_filter("PGN", &["pgn"]).blocking_pick_files()
    })
    .await?;
    let Some(chosen) = chosen else { return Ok(()) };
    let paths = chosen
        .into_iter()
        .map(tauri_plugin_dialog::FilePath::into_path)
        .collect::<Result<_, _>>()
        .map_err(|e| AppError::InvalidInput(e.to_string()))?;
    let imports = Arc::clone(&library.imports);
    run_blocking(move || imports.offer(|session| session.offer_files(paths))).await?
}

/// Offers pasted PGN text for import.
#[tauri::command]
pub(crate) async fn offer_import_text(
    library: State<'_, Library>,
    text: String,
) -> Result<(), AppError> {
    crate::commands::check_pgn_size(&text)?;
    let imports = Arc::clone(&library.imports);
    run_blocking(move || imports.offer(|session| session.offer_text(text))).await?
}

/// Starts the import that was offered.
#[tauri::command]
pub(crate) async fn start_import(library: State<'_, Library>) -> Result<(), AppError> {
    let imports = Arc::clone(&library.imports);
    run_blocking(move || imports.start()).await?
}

/// Stops a running import, or closes the offer or report.
#[tauri::command]
pub(crate) async fn cancel_import(library: State<'_, Library>) -> Result<(), AppError> {
    let imports = Arc::clone(&library.imports);
    run_blocking(move || imports.cancel()).await
}

/// The number of a game in the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub(crate) struct GameId(#[specta(type = specta_typescript::Number)] pub(crate) i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SideDto {
    White,
    Black,
}

/// How a game ended for the person using the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum OutcomeDto {
    Won,
    Drawn,
    Lost,
}

impl From<OutcomeDto> for Outcome {
    fn from(outcome: OutcomeDto) -> Self {
        match outcome {
            OutcomeDto::Won => Self::Won,
            OutcomeDto::Drawn => Self::Drawn,
            OutcomeDto::Lost => Self::Lost,
        }
    }
}

impl From<Outcome> for OutcomeDto {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Won => Self::Won,
            Outcome::Drawn => Self::Drawn,
            Outcome::Lost => Self::Lost,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SpeedDto {
    Bullet,
    Blitz,
    Rapid,
    Classical,
    Daily,
}

impl From<SpeedDto> for Speed {
    fn from(speed: SpeedDto) -> Self {
        match speed {
            SpeedDto::Bullet => Self::Bullet,
            SpeedDto::Blitz => Self::Blitz,
            SpeedDto::Rapid => Self::Rapid,
            SpeedDto::Classical => Self::Classical,
            SpeedDto::Daily => Self::Daily,
        }
    }
}

impl From<Speed> for SpeedDto {
    fn from(speed: Speed) -> Self {
        match speed {
            Speed::Bullet => Self::Bullet,
            Speed::Blitz => Self::Blitz,
            Speed::Rapid => Self::Rapid,
            Speed::Classical => Self::Classical,
            Speed::Daily => Self::Daily,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum GameSortDto {
    Date,
    White,
    Black,
    Result,
    Speed,
    Opening,
    /// The player's own, or in a game of others the better one.
    Accuracy,
}

/// Which games of the list are meant.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameFilterDto {
    pub(crate) player: String,
    pub(crate) speed: Option<SpeedDto>,
    /// Only games with exactly this time, as a PGN `TimeControl` tag such as `180+2`.
    pub(crate) pace: Option<String>,
    /// Leaves out the games of other people.
    pub(crate) outcome: Option<OutcomeDto>,
}

impl TryFrom<GameFilterDto> for GameFilter {
    type Error = AppError;

    fn try_from(filter: GameFilterDto) -> Result<Self, AppError> {
        let exact_time = filter.pace.map(|tag| {
            Pace::of(&tag)
                .ok_or_else(|| AppError::InvalidInput(format!("{tag:?} is not a time for a game.")))
        });
        Ok(Self {
            player: filter.player,
            speed: filter.speed.map(Into::into),
            pace: exact_time.transpose()?,
            outcome: filter.outcome.map(Into::into),
        })
    }
}

/// Games that the player chose in the list.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum SelectionDto {
    /// These.
    Games { ids: Vec<GameId> },
    /// All that match, except these.
    Matching {
        filter: GameFilterDto,
        except: Vec<GameId>,
    },
}

impl TryFrom<SelectionDto> for Selection {
    type Error = AppError;

    fn try_from(selection: SelectionDto) -> Result<Self, AppError> {
        let ids = |games: Vec<GameId>| games.into_iter().map(|game| game.0).collect();
        Ok(match selection {
            SelectionDto::Games { ids: games } => Self::Games(ids(games)),
            SelectionDto::Matching { filter, except } => Self::Matching {
                filter: filter.try_into()?,
                except: ids(except),
            },
        })
    }
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameQueryDto {
    #[serde(flatten)]
    pub(crate) filter: GameFilterDto,
    pub(crate) sort: GameSortDto,
    pub(crate) ascending: bool,
    pub(crate) offset: u32,
    /// At most 500.
    pub(crate) limit: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameDto {
    pub(crate) id: GameId,
    pub(crate) source: String,
    pub(crate) white: String,
    pub(crate) black: String,
    pub(crate) white_elo: Option<i32>,
    pub(crate) black_elo: Option<i32>,
    pub(crate) result: String,
    pub(crate) time_control: Option<String>,
    pub(crate) speed: Option<SpeedDto>,
    pub(crate) played_on: Option<String>,
    pub(crate) moves: u32,
    /// The code and the name of the opening.
    pub(crate) eco: Option<String>,
    pub(crate) opening: Option<String>,
    /// How accurate both players were, from 0 to 100, once the game is reviewed.
    #[specta(type = Option<specta_typescript::Number>)]
    pub(crate) white_accuracy: Option<f64>,
    #[specta(type = Option<specta_typescript::Number>)]
    pub(crate) black_accuracy: Option<f64>,
    /// The side the person using the app played, if they marked one of the names as theirs.
    pub(crate) my_side: Option<SideDto>,
    /// How it ended for them, if it has a result and is their game.
    pub(crate) outcome: Option<OutcomeDto>,
    /// Statistics leave the game out.
    pub(crate) excluded: bool,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GamePageDto {
    /// How many games match, in and outside this window.
    pub(crate) total: u32,
    pub(crate) games: Vec<GameDto>,
    pub(crate) counts: GameCountsDto,
}

/// How many games each filter leaves.
#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GameCountsDto {
    /// Every game in the library, without any filter.
    pub(crate) library: u32,
    /// Whether any game in the library is one of the person using the app.
    pub(crate) any_mine: bool,
    /// With the other filters as they are.
    pub(crate) outcomes: OutcomeCountsDto,
    /// With the other filters as they are.
    pub(crate) times: TimeCountsDto,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutcomeCountsDto {
    /// Also those of other people and those without a result.
    pub(crate) all: u32,
    pub(crate) won: u32,
    pub(crate) drawn: u32,
    pub(crate) lost: u32,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TimeCountsDto {
    /// Also those whose time control is not known.
    pub(crate) all: u32,
    /// The kinds that the library has, fastest first.
    pub(crate) speeds: Vec<SpeedCountDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SpeedCountDto {
    pub(crate) speed: SpeedDto,
    pub(crate) games: u32,
    /// The times that the library has most of in this kind, shortest first.
    pub(crate) paces: Vec<PaceCountDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaceCountDto {
    /// As a PGN `TimeControl` tag: `180`, `180+2` or `1/86400`.
    pub(crate) pace: String,
    pub(crate) games: u32,
}

impl From<GameCounts> for GameCountsDto {
    fn from(counts: GameCounts) -> Self {
        let GameCounts {
            library,
            any_mine,
            outcomes,
            times,
        } = counts;
        Self {
            library,
            any_mine,
            outcomes: OutcomeCountsDto {
                all: outcomes.all,
                won: outcomes.won,
                drawn: outcomes.drawn,
                lost: outcomes.lost,
            },
            times: TimeCountsDto {
                all: times.all,
                speeds: times
                    .speeds
                    .into_iter()
                    .map(|of| SpeedCountDto {
                        speed: of.speed.into(),
                        games: of.games,
                        paces: of
                            .paces
                            .into_iter()
                            .map(|(pace, games)| PaceCountDto {
                                pace: pace.to_string(),
                                games,
                            })
                            .collect(),
                    })
                    .collect(),
            },
        }
    }
}

impl From<GameSummary> for GameDto {
    fn from(game: GameSummary) -> Self {
        Self {
            id: GameId(game.id),
            source: game.source,
            white: game.white,
            black: game.black,
            white_elo: game.white_elo.and_then(|elo| elo.try_into().ok()),
            black_elo: game.black_elo.and_then(|elo| elo.try_into().ok()),
            result: game.result,
            time_control: game.time_control,
            speed: game.speed.map(Into::into),
            played_on: game.played_on,
            // A move is both players' turns, as in the PGN.
            moves: u32::try_from(game.ply_count).unwrap_or(0).div_ceil(2),
            my_side: game.my_side.map(|side| match side {
                Side::White => SideDto::White,
                Side::Black => SideDto::Black,
            }),
            eco: game.eco,
            opening: game.opening,
            white_accuracy: game.accuracy.white,
            black_accuracy: game.accuracy.black,
            outcome: game.outcome.map(Into::into),
            excluded: game.excluded,
        }
    }
}

/// Runs `work` on the library, away from the thread that draws the window.
async fn with_store<T: Send + 'static>(
    library: &Library,
    work: impl FnOnce(&mut Store) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, AppError> {
    let store = library.store.clone();
    Ok(run_blocking(move || store.with(work)).await??)
}

/// Deletes a game. `restore_game` brings it back while the page offers to undo.
#[tauri::command]
pub(crate) async fn delete_game(library: State<'_, Library>, id: GameId) -> Result<(), AppError> {
    let found = with_store(&library, move |store| store.delete_game(id.0)).await?;
    found.then_some(()).ok_or_else(no_such_game)
}

/// Undoes `delete_game`.
#[tauri::command]
pub(crate) async fn restore_game(library: State<'_, Library>, id: GameId) -> Result<(), AppError> {
    let found = with_store(&library, move |store| store.restore_game(id.0)).await?;
    // It may still wait for its review.
    library.background.games_changed.wake();
    found.then_some(()).ok_or_else(no_such_game)
}

/// Leaves a game out of statistics, or counts it again.
#[tauri::command]
pub(crate) async fn exclude_game(
    library: State<'_, Library>,
    id: GameId,
    excluded: bool,
) -> Result<(), AppError> {
    let found = with_store(&library, move |store| store.exclude_game(id.0, excluded)).await?;
    found.then_some(()).ok_or_else(no_such_game)
}

pub(crate) fn no_such_game() -> AppError {
    AppError::InvalidInput("This game is no longer in your library.".to_owned())
}

/// The player, besides their accounts (FR-APP-18).
#[derive(Debug, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProfileDto {
    pub(crate) name: Option<String>,
    /// The names they play under at clubs and tournaments, in order.
    pub(crate) other_names: Vec<String>,
}

/// Where the player's data is, and how much there is of it.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DataFileDto {
    pub(crate) path: String,
    #[specta(type = specta_typescript::Number)]
    bytes: u64,
    /// Whether the player has moved it out of the folder that it was in at first.
    pub(crate) is_moved: bool,
    /// Whether it can be moved, as on every computer.
    can_move: bool,
}

/// The one file with all of the player's data (FR-DAT-09).
#[tauri::command]
pub(crate) async fn data_file(library: State<'_, Library>) -> Result<DataFileDto, AppError> {
    let store = library.store.clone();
    run_blocking(move || {
        // The first to need the library makes it.
        store.with(|_| Ok(()))?;
        let path = store.file().path();
        let bytes = chesson_store::size_on_disk(&path)
            .map_err(|e| AppError::Library(format!("The library could not be read: {e}")))?;
        Ok(DataFileDto {
            path: path.to_string_lossy().into_owned(),
            bytes,
            is_moved: store.file().is_moved(),
            can_move: cfg!(desktop),
        })
    })
    .await?
}

/// Opens the folder of that file in the system's file manager. The page can't say which folder.
#[tauri::command]
pub(crate) async fn open_data_folder(library: State<'_, Library>) -> Result<(), AppError> {
    let store = library.store.clone();
    run_blocking(move || {
        let path = store.file().path();
        let folder = path.parent().unwrap_or(&path);
        open_outside(folder.as_os_str())
            .map_err(|e| AppError::Internal(format!("The folder could not be opened: {e}")))
    })
    .await?
}

/// The player's name and the names they play under at clubs and tournaments.
#[tauri::command]
pub(crate) async fn profile(library: State<'_, Library>) -> Result<ProfileDto, AppError> {
    with_store(&library, |store| {
        Ok(ProfileDto {
            name: store.profile_name()?,
            other_names: store.my_names()?,
        })
    })
    .await
}

/// Changes the player's name. An empty one removes it.
#[tauri::command]
pub(crate) async fn set_profile_name(
    library: State<'_, Library>,
    name: String,
) -> Result<(), AppError> {
    with_store(&library, move |store| store.set_profile_name(&name)).await
}

/// Which of these names are the player's, however they are written.
#[tauri::command]
pub(crate) async fn which_are_mine(
    library: State<'_, Library>,
    names: Vec<String>,
) -> Result<Vec<String>, AppError> {
    let mine = with_store(&library, |store| store.my_names_set()).await?;
    Ok(names
        .into_iter()
        .filter(|name| mine.contains(name))
        .collect())
}

/// Marks a name as the player's, or no longer. Their own name and those of their accounts stay theirs.
#[tauri::command]
pub(crate) async fn mark_my_name(
    library: State<'_, Library>,
    name: String,
    mine: bool,
) -> Result<(), AppError> {
    with_store(&library, move |store| store.mark_my_name(&name, mine)).await
}

/// A window of the games list.
#[tauri::command]
pub(crate) async fn list_games(
    library: State<'_, Library>,
    query: GameQueryDto,
) -> Result<GamePageDto, AppError> {
    let query = GameQuery {
        filter: query.filter.try_into()?,
        sort: match query.sort {
            GameSortDto::Date => GameSort::Date,
            GameSortDto::White => GameSort::White,
            GameSortDto::Black => GameSort::Black,
            GameSortDto::Result => GameSort::Result,
            GameSortDto::Speed => GameSort::Speed,
            GameSortDto::Opening => GameSort::Opening,
            GameSortDto::Accuracy => GameSort::Accuracy,
        },
        ascending: query.ascending,
        offset: query.offset,
        limit: query.limit.min(MAX_PAGE),
    };
    let page = with_store(&library, move |store| store.games(&query)).await?;
    Ok(GamePageDto {
        total: page.total,
        counts: page.counts.into(),
        games: page.games.into_iter().map(Into::into).collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use chesson_backup::FILE_NAME;
    use serde_json::{Value, json};
    use tauri::{
        async_runtime::block_on,
        ipc::InvokeResponseBody,
        test::{MockRuntime, mock_app},
    };

    use super::*;

    /// An app with an empty library, and what its page is told.
    fn app() -> (
        tempfile::TempDir,
        tauri::App<MockRuntime>,
        mpsc::Receiver<Value>,
    ) {
        let folder = tempfile::tempdir().unwrap();
        let app = mock_app();
        app.manage(Library::for_test(
            folder.path(),
            Client::new(),
            Keychain::in_memory(),
        ));
        let (sender, events) = mpsc::channel();
        watch_import(
            app.state(),
            Channel::new(move |event| {
                if let InvokeResponseBody::Json(event) = event {
                    // The test may have ended.
                    let _ = sender.send(serde_json::from_str(&event).unwrap());
                }
                Ok(())
            }),
        );
        (folder, app, events)
    }

    /// The next state of this kind.
    fn wait_for(events: &mpsc::Receiver<Value>, kind: &str) -> Value {
        loop {
            let event = events.recv_timeout(Duration::from_secs(20)).unwrap();
            if event["kind"] == "state" && event["data"]["kind"] == kind {
                return event["data"].clone();
            }
        }
    }

    // Verifies: FR-DAT-09, FR-APP-09
    #[test]
    fn all_data_is_in_one_file_with_its_path_and_size() {
        let (folder, app, _events) = app();
        let before = block_on(data_file(app.state())).unwrap();
        assert_eq!(before.path, folder.path().join(FILE_NAME).to_string_lossy());
        block_on(set_profile_name(app.state(), "Anna".to_owned())).unwrap();
        let after = block_on(data_file(app.state())).unwrap();
        assert!(before.bytes > 0 && after.bytes >= before.bytes);
        // SQLite keeps files of its own beside the library while it is open.
        for file in std::fs::read_dir(folder.path()).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            // The second says to another Chesson that this one runs, and is empty.
            assert!(
                name.starts_with(FILE_NAME) || name == "library.lock",
                "{name}"
            );
        }
    }

    // Verifies: FR-IMP-06, FR-IMP-07
    #[test]
    fn dropped_files_are_counted_imported_and_listed() {
        let (folder, app, events) = app();
        wait_for(&events, "idle");
        let file = folder.path().join("club.pgn");
        std::fs::write(
            &file,
            "[White \"Anna\"]\n[TimeControl \"180+2\"]\n\n1. e4 e5 2. Nf3 1-0\n\n[White \"Bob\"]\n\n1. e5 *\n",
        )
        .unwrap();
        drop_files(&app.state::<Library>(), vec![file]);
        let offer = json!({
            "names": ["club.pgn"], "fileCount": 1, "games": 2, "regulars": [], "unreadable": []
        });
        assert_eq!(wait_for(&events, "ready")["offer"], offer);
        block_on(start_import(app.state())).unwrap();
        let done = wait_for(&events, "done");
        let report = &done["report"];
        assert_eq!(report["end"], json!({ "kind": "finished" }));
        assert_eq!(report["totals"]["stored"], 1);
        assert_eq!(report["broken"][0]["file"], "club.pgn");
        assert_eq!(report["broken"][0]["line"], 6);
        let reason = report["broken"][0]["reason"].as_str().unwrap();
        assert!(reason.starts_with("Illegal move e5"), "{reason}");

        let query = GameQueryDto {
            filter: GameFilterDto {
                player: "anna".into(),
                speed: Some(SpeedDto::Blitz),
                pace: Some("180+2".into()),
                outcome: None,
            },
            sort: GameSortDto::Date,
            ascending: false,
            offset: 0,
            limit: 10,
        };
        let page = block_on(list_games(app.state(), query)).unwrap();
        assert_eq!((page.total, page.games[0].moves), (1, 2));
        assert_eq!(page.counts.times.speeds[0].paces[0].pace, "180+2");
        let nonsense = GameQueryDto {
            filter: GameFilterDto {
                pace: Some("soon".into()),
                ..everything().filter
            },
            ..everything()
        };
        assert!(matches!(
            block_on(list_games(app.state(), nonsense)),
            Err(AppError::InvalidInput(_))
        ));

        block_on(mark_my_name(app.state(), "ANNA".into(), true)).unwrap();
        let mine = block_on(which_are_mine(
            app.state(),
            vec!["Bob".into(), "Anna".into()],
        ));
        assert_eq!(mine.unwrap(), ["Anna"]);
        let game = |app: &tauri::App<MockRuntime>| {
            let mut page = block_on(list_games(app.state(), everything())).unwrap();
            page.games.pop()
        };
        let listed = game(&app).unwrap();
        assert_eq!(listed.my_side, Some(SideDto::White));
        block_on(delete_game(app.state(), listed.id)).unwrap();
        assert!(game(&app).is_none());
        assert!(block_on(delete_game(app.state(), listed.id)).is_err());
        block_on(restore_game(app.state(), listed.id)).unwrap();
        block_on(exclude_game(app.state(), listed.id, true)).unwrap();
        assert!(game(&app).unwrap().excluded);
    }

    fn everything() -> GameQueryDto {
        GameQueryDto {
            filter: GameFilterDto {
                player: String::new(),
                speed: None,
                pace: None,
                outcome: None,
            },
            sort: GameSortDto::Date,
            ascending: false,
            offset: 0,
            limit: 10,
        }
    }

    #[test]
    fn a_page_that_comes_later_gets_the_state() {
        let (_folder, app, events) = app();
        block_on(offer_import_text(app.state(), "1. e4 *".into())).unwrap();
        wait_for(&events, "ready");
        let (sender, later) = mpsc::channel();
        watch_import(
            app.state(),
            Channel::new(move |event| {
                if let InvokeResponseBody::Json(event) = event {
                    let _ = sender.send(serde_json::from_str(&event).unwrap());
                }
                Ok(())
            }),
        );
        assert_eq!(wait_for(&later, "ready")["offer"]["games"], 1);
        block_on(cancel_import(app.state())).unwrap();
        wait_for(&later, "idle");
        assert!(matches!(
            block_on(start_import(app.state())),
            Err(AppError::InvalidInput(_))
        ));
    }

    // Verifies: FR-APP-18
    #[test]
    fn the_profile_survives_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let start = || {
            let app = mock_app();
            let library = Library::for_test(folder.path(), Client::new(), Keychain::in_memory());
            app.manage(library);
            app
        };
        let read = |app: &tauri::App<MockRuntime>| block_on(profile(app.state())).unwrap();
        let app = start();
        let nobody = ProfileDto {
            name: None,
            other_names: Vec::new(),
        };
        assert_eq!(read(&app), nobody);
        block_on(set_profile_name(app.state(), "Anna Lindqvist".into())).unwrap();
        block_on(mark_my_name(app.state(), "A. Lindqvist".into(), true)).unwrap();
        drop(app);

        let app = start();
        let anna = ProfileDto {
            name: Some("Anna Lindqvist".into()),
            other_names: vec!["A. Lindqvist".into()],
        };
        assert_eq!(read(&app), anna);
        block_on(set_profile_name(app.state(), String::new())).unwrap();
        assert_eq!(read(&app).name, None);
    }

    // Verifies: FR-IMP-13, NFR-REL-06
    #[test]
    fn an_import_that_a_restart_interrupted_goes_on() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(folder.path().join(FILE_NAME)).unwrap();
        let work = Work::Import {
            sources: vec![Source::Text("1. e4 *".into())],
            games: 1,
        };
        let task = serde_json::to_string(&work).unwrap();
        store.add_job(&task, "\"queued\"", "\"nothing\"").unwrap();

        let library = Library::for_test(folder.path(), Client::new(), Keychain::in_memory());
        // Asking for anything in the library starts its jobs, should that have failed before.
        block_on(with_store(&library, |_| Ok(()))).unwrap();
        while library.imports.current().unwrap().state.is_active() {
            thread::sleep(Duration::from_millis(5));
        }
        let state = serde_json::to_value(library.imports.state()).unwrap();
        assert_eq!(state["report"]["totals"]["stored"], 1);
    }

    #[test]
    fn a_finished_import_is_closed() {
        let (_folder, app, events) = app();
        block_on(offer_import_text(app.state(), "1. e4 *".into())).unwrap();
        wait_for(&events, "ready");
        block_on(start_import(app.state())).unwrap();
        wait_for(&events, "done");
        block_on(cancel_import(app.state())).unwrap();
        wait_for(&events, "idle");
        assert!(app.state::<Library>().imports.current().is_none());
    }

    #[test]
    fn a_paused_import_makes_way_and_goes_on_when_it_is_started_again() {
        let (_folder, app, events) = app();
        let imports = Arc::clone(&app.state::<Library>().imports);
        let work = |text: &str| Work::Import {
            sources: vec![Source::Text(text.into())],
            games: 1,
        };
        // The first keeps the second waiting, however fast it is.
        let library = app.state::<Library>();
        library.store.with(|_| Ok(())).unwrap();
        let many = "1. e4 *\n\n".repeat(20_000);
        let long = imports.jobs.add(work(&many), WorkReport::Nothing).unwrap();
        let paused = imports.jobs.add(work("1. d4 *"), WorkReport::Nothing);
        let paused = paused.unwrap();
        imports.jobs.pause(paused);
        imports.jobs.remove(long);
        while imports.current().is_some() {
            thread::sleep(Duration::from_millis(5));
        }

        block_on(offer_import_text(app.state(), "1. d4 *".into())).unwrap();
        wait_for(&events, "ready");
        assert!(
            block_on(import_report(app.state(), JobId(paused)))
                .unwrap()
                .is_none()
        );
        block_on(start_import(app.state())).unwrap();
        wait_for(&events, "done");
        let report = block_on(import_report(app.state(), JobId(paused))).unwrap();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(report["report"]["totals"]["stored"], 1);
    }

    #[test]
    fn a_new_offer_closes_the_report_before_it() {
        let (_folder, app, events) = app();
        let offer = || {
            block_on(offer_import_text(app.state(), "1. e4 *".into())).unwrap();
            wait_for(&events, "ready");
        };
        offer();
        block_on(start_import(app.state())).unwrap();
        wait_for(&events, "done");
        offer();
        block_on(cancel_import(app.state())).unwrap();
        wait_for(&events, "idle");
    }

    // Verifies: FR-IMP-06
    #[test]
    fn dropped_files_open_the_window() {
        let (folder, app, events) = app();
        drop_files(&app.state::<Library>(), vec![folder.path().to_owned()]);
        while events.recv_timeout(Duration::from_secs(20)).unwrap()["kind"] != "dropped" {}
    }

    #[test]
    fn an_import_is_started_once_and_one_at_a_time() {
        let (_folder, app, events) = app();
        block_on(offer_import_text(app.state(), "1. e4 *".into())).unwrap();
        wait_for(&events, "ready");
        let imports = Arc::clone(&app.state::<Library>().imports);
        imports.offer.start().unwrap();
        wait_for(&events, "importing");
        assert!(block_on(start_import(app.state())).is_err());
        assert!(block_on(offer_import_text(app.state(), "1. d4 *".into())).is_err());
        drop_files(&app.state::<Library>(), vec![PathBuf::from("a.pgn")]);
        while events.recv_timeout(Duration::from_secs(20)).unwrap()["kind"] != "refused" {}
    }
}
