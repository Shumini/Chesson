//! The commands of the jobs panel (FR-APP-07), the Network page (FR-DAT-08) and the notifications (FR-APP-08).
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::sync::Arc;

use chesson_jobs::{Job, Jobs, Progress, State as JobState, Work, WorkReport};
use chesson_net::{CONTACTS, Client, Purpose, Site};
use chesson_online::SyncReport;
use chesson_review::QueueReport;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{State, ipc::Channel};

use crate::{
    accounts::{AccountId, SiteDto, SyncReportDto},
    commands::{AppError, run_blocking},
    library::{GameId, Library, OfferDto, TotalsDto, capitalized, count, import_totals},
    puzzles::PackNameDto,
    review::PassDto,
    store::SharedStore,
    watch::{Page, Waker},
};

/// Everything that runs in the background.
pub(crate) struct Background {
    pub(crate) store: SharedStore,
    pub(crate) jobs: Jobs<Work>,
    pub(crate) client: Client,
    pub(crate) page: Page<Vec<JobDto>>,
    pub(crate) changed: Waker,
    /// Woken when there may be games to review.
    pub(crate) games_changed: Waker,
    /// Woken when the game on the review screen may have another review, or wait for one.
    pub(crate) reviews_changed: Waker,
}

impl Background {
    pub(crate) fn tell(&self) {
        let jobs = self.jobs.list();
        self.page.tell(jobs.iter().filter_map(JobDto::of).collect());
    }

    /// Has the newest games reviewed.
    pub(crate) fn review(&self) {
        let result = self
            .store
            .with(|store| chesson_jobs::review_new_games(store, &self.jobs));
        if let Err(e) = result {
            // The next start of the app tries again.
            tracing::warn!("new games are not reviewed: {e}");
        }
    }

    fn settings(&self) -> Result<BackgroundSettingsDto, AppError> {
        let (offline, notifications, automatic_reviews) = self.store.with(|store| {
            Ok((
                chesson_jobs::is_offline(store)?,
                chesson_jobs::wants_notices(store)?,
                chesson_review::automatic_reviews(store)?,
            ))
        })?;
        let hosts = CONTACTS.map(|contact| HostDto {
            host: contact.host.to_owned(),
            name: contact.name.to_owned(),
            purpose: contact.purpose.into(),
        });
        Ok(BackgroundSettingsDto {
            offline,
            notifications,
            automatic_reviews,
            hosts: hosts.into(),
        })
    }
}

/// The number of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub(crate) struct JobId(#[specta(type = specta_typescript::Number)] pub(crate) i64);

/// A job in the panel.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobDto {
    pub(crate) id: JobId,
    pub(crate) work: WorkDto,
    pub(crate) state: JobStateDto,
    /// How far it is, when that is known.
    pub(crate) progress: Option<ProgressDto>,
    /// How much longer it runs, in seconds. `None` while that can't be told.
    pub(crate) seconds_left: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum WorkDto {
    Import {
        offer: OfferDto,
        totals: TotalsDto,
    },
    Sync {
        account: AccountId,
        site: SiteDto,
        report: SyncSoFarDto,
    },
    /// Reviews the newest games, and those that the player asked for.
    #[serde(rename_all = "camelCase")]
    Review {
        /// How many games are reviewed, and of how many.
        done: u32,
        of: u32,
        /// The game that is reviewed now.
        now: Option<ReviewNowDto>,
    },
    /// Downloads a puzzle pack.
    Download {
        pack: PackNameDto,
        /// When GitHub is asked again, in milliseconds of Unix time, while the download waits for that.
        #[specta(type = Option<specta_typescript::Number>)]
        waiting_until: Option<i64>,
    },
}

/// How far the review of one game is.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReviewNowDto {
    game: GameId,
    pass: PassDto,
    /// From 0 to 100.
    percent: u8,
}

/// What a sync did so far, without the list of its problems, which can be long.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncSoFarDto {
    pub(crate) totals: TotalsDto,
    /// Games that the filters left out.
    pub(crate) filtered: u32,
    /// How much was read: months at Chess.com, games at Lichess.
    pub(crate) done: u32,
    /// How much there is to read, when known.
    pub(crate) of: Option<u32>,
    /// When the site is asked again, in milliseconds of Unix time, while the sync waits for that.
    #[specta(type = Option<specta_typescript::Number>)]
    pub(crate) waiting_until: Option<i64>,
}

impl From<SyncReportDto> for SyncSoFarDto {
    fn from(report: SyncReportDto) -> Self {
        Self {
            totals: report.totals,
            filtered: report.filtered,
            done: report.done,
            of: report.of,
            waiting_until: report.waiting_until,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum JobStateDto {
    Queued,
    Running,
    Paused,
    Done,
    Failed { reason: String },
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProgressDto {
    pub(crate) done: u32,
    pub(crate) of: u32,
}

impl From<Progress> for ProgressDto {
    /// Smaller numbers with the same proportion, if these are too large for the page.
    fn from(Progress { done, of }: Progress) -> Self {
        let scale = of / u64::from(u32::MAX) + 1;
        Self {
            done: count(done / scale),
            of: count(of / scale),
        }
    }
}

/// What the player can do with a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum JobChangeDto {
    Pause,
    /// Goes on with a paused, failed or cancelled job where it was.
    Resume,
    Cancel,
    /// Takes it off the list.
    Remove,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackgroundSettingsDto {
    /// Nothing is sent to the network.
    pub(crate) offline: bool,
    /// The system tells when long work ends while the window is not in front.
    pub(crate) notifications: bool,
    /// How many of the newest games are reviewed without being asked for. 0 for none.
    pub(crate) automatic_reviews: u32,
    /// Every host that the app can contact.
    pub(crate) hosts: Vec<HostDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HostDto {
    pub(crate) host: String,
    /// What people call the site.
    pub(crate) name: String,
    pub(crate) purpose: PurposeDto,
}

/// What a host is there for.
#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PurposeDto {
    Games,
    Releases,
    Files,
}

impl From<Purpose> for PurposeDto {
    fn from(purpose: Purpose) -> Self {
        match purpose {
            Purpose::Games => Self::Games,
            Purpose::Releases => Self::Releases,
            Purpose::Files => Self::Files,
        }
    }
}

impl JobDto {
    /// `None` for a sync with a site that only a newer version of the app knows.
    fn of(job: &Job<Work>) -> Option<Self> {
        let nothing = SyncReport::default();
        let work = match &*job.task {
            Work::Import { sources, games } => WorkDto::Import {
                offer: OfferDto::of(sources, *games),
                totals: import_totals(&job.report),
            },
            Work::Sync { account, site } => WorkDto::Sync {
                account: AccountId(*account),
                site: Site::from_id(site)?.into(),
                report: SyncReportDto::of(match &job.report {
                    WorkReport::Sync(report) => report,
                    _ => &nothing,
                })
                .into(),
            },
            Work::Review => {
                let report = match &job.report {
                    WorkReport::Review(report) => *report,
                    _ => QueueReport::default(),
                };
                WorkDto::Review {
                    done: count(report.done),
                    of: count(report.of),
                    now: report.now.map(|now| ReviewNowDto {
                        game: GameId(now.game),
                        pass: now.pass.into(),
                        percent: now.percent,
                    }),
                }
            }
            Work::Download { pack } => WorkDto::Download {
                pack: (*pack).into(),
                waiting_until: match &job.report {
                    WorkReport::Download(report) => report.waiting_until,
                    _ => None,
                },
            },
        };
        Some(Self {
            id: JobId(job.id),
            work,
            state: match &job.state {
                JobState::Queued => JobStateDto::Queued,
                JobState::Running => JobStateDto::Running,
                JobState::Paused => JobStateDto::Paused,
                JobState::Done => JobStateDto::Done,
                JobState::Failed(reason) => JobStateDto::Failed {
                    reason: capitalized(reason),
                },
                JobState::Cancelled => JobStateDto::Cancelled,
            },
            progress: job.progress().map(Into::into),
            seconds_left: job.left.map(|left| count(left.as_secs())),
        })
    }
}

/// Sends the jobs to the page, now and whenever one changes. Replaces the page that listened before.
#[tauri::command]
pub(crate) fn watch_jobs(library: State<'_, Library>, events: Channel<Vec<JobDto>>) {
    library.background.page.listen(events);
    library.background.changed.wake();
}

/// Pauses, resumes, cancels or removes a job.
#[tauri::command]
pub(crate) async fn change_job(
    library: State<'_, Library>,
    id: JobId,
    change: JobChangeDto,
) -> Result<(), AppError> {
    let background = Arc::clone(&library.background);
    let packs = library.packs.clone();
    run_blocking(move || {
        let Background { store, jobs, .. } = &*background;
        let job = jobs.list().into_iter().find(|job| job.id == id.0);
        match change {
            JobChangeDto::Pause => jobs.pause(id.0),
            JobChangeDto::Resume => store.with(|store| chesson_jobs::resume(store, jobs, id.0))?,
            JobChangeDto::Cancel => store.with(|store| chesson_jobs::cancel(store, jobs, id.0))?,
            JobChangeDto::Remove => store.with(|store| chesson_jobs::remove(store, jobs, id.0))?,
        }
        if let Some(Work::Download { pack }) = job.as_ref().map(|job| &*job.task)
            && matches!(change, JobChangeDto::Cancel | JobChangeDto::Remove)
        {
            packs.delete_unfinished(*pack)?;
        }
        background.reviews_changed.wake();
        Ok(())
    })
    .await?
}

/// The settings of the network and the notifications.
#[tauri::command]
pub(crate) async fn background_settings(
    library: State<'_, Library>,
) -> Result<BackgroundSettingsDto, AppError> {
    let background = Arc::clone(&library.background);
    run_blocking(move || background.settings()).await?
}

/// Keeps the app off the network, or lets it on again.
#[tauri::command]
pub(crate) async fn set_offline(
    library: State<'_, Library>,
    offline: bool,
) -> Result<(), AppError> {
    let background = Arc::clone(&library.background);
    run_blocking(move || {
        let Background {
            store,
            client,
            jobs,
            ..
        } = &*background;
        Ok(store.with(|store| chesson_jobs::set_offline(store, client, jobs, offline))?)
    })
    .await?
}

/// Turns the notifications on or off.
#[tauri::command]
pub(crate) async fn set_notifications(
    library: State<'_, Library>,
    wanted: bool,
) -> Result<(), AppError> {
    let background = Arc::clone(&library.background);
    run_blocking(move || {
        Ok(background
            .store
            .with(|store| chesson_jobs::set_wants_notices(store, wanted))?)
    })
    .await?
}

/// Changes how many of the newest games are reviewed without being asked for, and starts with those that are missing.
#[tauri::command]
pub(crate) async fn set_automatic_reviews(
    library: State<'_, Library>,
    games: u32,
) -> Result<(), AppError> {
    let background = Arc::clone(&library.background);
    run_blocking(move || {
        background
            .store
            .with(|store| chesson_review::set_automatic_reviews(store, games))?;
        background.games_changed.wake();
        Ok(())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use chesson_net::testing::{Reply, Server};
    use chesson_online::{Filters, link};
    use chesson_secrets::Keychain;
    use serde_json::{Value, json};
    use tauri::{Manager, async_runtime::block_on, ipc::InvokeResponseBody, test::mock_app};

    use super::*;

    // Verifies: FR-APP-07, FR-DAT-08
    #[test]
    fn the_page_follows_the_jobs_and_keeps_the_app_offline() {
        let server = Server::start(|_| Reply::new(200, r#"{"archives": []}"#));
        let folder = tempfile::tempdir().unwrap();
        let start = || {
            let app = mock_app();
            let client = server.client(Site::ChessCom);
            app.manage(Library::for_test(
                folder.path(),
                client,
                Keychain::in_memory(),
            ));
            app
        };
        let app = start();
        let (sender, events) = mpsc::channel::<Value>();
        let page = Channel::new(move |event| {
            if let InvokeResponseBody::Json(event) = event {
                // The test may have ended.
                let _ = sender.send(serde_json::from_str(&event).unwrap());
            }
            Ok(())
        });
        let next = |kind: &str| loop {
            let jobs = events.recv_timeout(Duration::from_secs(20)).unwrap();
            if jobs[0]["state"]["kind"] == kind {
                return jobs[0].clone();
            }
        };
        watch_jobs(app.state(), page);
        assert_eq!(
            events.recv_timeout(Duration::from_secs(20)).unwrap(),
            json!([])
        );

        block_on(set_offline(app.state(), true)).unwrap();
        let background = Arc::clone(&app.state::<Library>().background);
        let id = background
            .store
            .with(|store| link(store, Site::ChessCom, "Ann", &Filters::default()));
        let account = background.store.with(|store| store.account(id?.unwrap()));
        let sync = Work::sync(&account.unwrap().unwrap());
        let id = JobId(background.jobs.add(sync, WorkReport::Nothing).unwrap());
        assert_eq!(next("queued")["work"]["kind"], "sync");
        block_on(change_job(app.state(), id, JobChangeDto::Cancel)).unwrap();
        next("cancelled");
        block_on(change_job(app.state(), id, JobChangeDto::Resume)).unwrap();
        next("queued");

        // It is still offline after a restart, and the fetch still waits.
        let app = start();
        assert!(app.state::<Library>().background.client.is_offline());
        block_on(set_notifications(app.state(), false)).unwrap();
        let settings = block_on(background_settings(app.state())).unwrap();
        assert!(settings.offline && !settings.notifications);
        let hosts = settings.hosts.iter().map(|host| host.host.as_str());
        assert!(hosts.eq(CONTACTS.map(|contact| contact.host)));
        assert_eq!(server.received().len(), 0);

        block_on(set_offline(app.state(), false)).unwrap();
        let background = Arc::clone(&app.state::<Library>().background);
        while background.jobs.list()[0].state.is_active() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(background.jobs.list()[0].state, JobState::Done);
        assert_ne!(server.received().len(), 0);
        block_on(change_job(app.state(), id, JobChangeDto::Remove)).unwrap();
        assert_eq!(background.jobs.list().len(), 0);
    }

    #[test]
    fn huge_progress_keeps_its_proportion() {
        let of = |done, of| {
            let ProgressDto { done, of } = Progress { done, of }.into();
            (done, of)
        };
        assert_eq!(of(3, 4), (3, 4));
        let (done, whole) = of(30_000_000_000, 40_000_000_000);
        assert!((f64::from(done) / f64::from(whole) - 0.75).abs() < 1e-6);
    }

    // Verifies: FR-REV-01, FR-APP-07
    #[test]
    fn new_games_are_reviewed_after_an_import() {
        let folder = tempfile::tempdir().unwrap();
        let app = mock_app();
        let (client, keychain) = (Client::new(), Keychain::in_memory());
        app.manage(Library::for_test(folder.path(), client, keychain));
        let settings = || block_on(background_settings(app.state())).unwrap();
        assert_eq!(settings().automatic_reviews, 20);
        let set = |games| block_on(set_automatic_reviews(app.state(), games)).unwrap();
        set(1);
        let (sender, events) = mpsc::channel::<Value>();
        let page = Channel::new(move |event| {
            if let InvokeResponseBody::Json(event) = event {
                // The test may have ended.
                let _ = sender.send(serde_json::from_str(&event).unwrap());
            }
            Ok(())
        });
        watch_jobs(app.state(), page);
        let import = Work::Import {
            sources: vec![chesson_import::Source::Text("1. e4 *\n\n1. d4 *".into())],
            games: 2,
        };
        let jobs = &app.state::<Library>().background.jobs;
        jobs.add(import, WorkReport::Nothing).unwrap();
        let wait_for = |games: u32| loop {
            let event = events.recv_timeout(Duration::from_secs(20)).unwrap();
            let mut jobs = event.as_array().unwrap().iter();
            let work = json!({ "kind": "review", "done": games, "of": games, "now": null });
            if jobs.any(|job| {
                let progress = &job["progress"];
                job["work"] == work
                    && job["state"]["kind"] == "done"
                    && progress["done"] == progress["of"]
            }) {
                break;
            }
        };
        wait_for(1);
        let unreviewed = || {
            let store = &app.state::<Library>().store;
            store.with(|store| store.unreviewed(9)).unwrap().len()
        };
        assert_eq!(unreviewed(), 1);
        // More games, and the one that is missing is reviewed at once.
        set(5);
        for _ in 0..4000 {
            if unreviewed() == 0 {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the other game is not reviewed");
    }
}
