use std::{fs, thread, time::Duration};

use chesson_net::testing::{Reply, Server};
use chesson_online::{Filters, change, link};
use chesson_review::testing::Scripted;

use super::*;
use crate::{Jobs, State};

fn jobs(dir: &tempfile::TempDir, client: Client) -> Jobs<Work> {
    let path = dir.path().join("library.sqlite");
    let reviewer = Reviewer::new(Scripted::default());
    Jobs::new(
        move || Store::open(&path),
        Tools { client, reviewer },
        |_| {},
    )
}

fn wait_for_end(jobs: &Jobs<Work>) -> (State, WorkReport) {
    for _ in 0..2000 {
        let job = jobs.list().pop().unwrap();
        if !job.state.is_active() {
            return (job.state, job.report);
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("{jobs:?}");
}

// Verifies: FR-APP-07
#[test]
fn files_are_imported_as_a_job() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.pgn");
    fs::write(&file, "1. e4 *\n\n1. d4 *\n\n1. e5 *\n").unwrap();
    let jobs = jobs(&dir, Client::new());
    let work = Work::Import {
        sources: vec![Source::File(file)],
        games: 3,
    };
    jobs.add(work, WorkReport::Nothing).unwrap();
    let (state, report) = wait_for_end(&jobs);
    assert_eq!(state, State::Done);
    let WorkReport::Import(report) = report else {
        panic!("{report:?}")
    };
    assert_eq!((report.totals.stored, report.totals.broken), (2, 1));
}

// Verifies: FR-APP-07, FR-IMP-01
#[test]
fn an_account_is_synced_as_a_job_and_fails_with_a_reason() {
    let server = Server::start(|request| match &*request.path {
        "/pub/player/ann/games/archives" => {
            Reply::new(200, r#"{"archives": ["https://x/2026/12"]}"#)
        }
        "/pub/player/ann/games/2026/12" => Reply::new(200, r#"{"games": [{"pgn": "1. e4 *"}]}"#),
        _ => Reply::new(404, ""),
    });
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().join("library.sqlite")).unwrap();
    let mut work = |name| Work::Sync {
        account: link(&mut store, Site::ChessCom, name, &Filters::default())
            .unwrap()
            .unwrap(),
        site: Site::ChessCom.id().to_owned(),
    };
    let (ann, bob) = (work("Ann"), work("Bob"));
    let jobs = jobs(&dir, server.client(Site::ChessCom));
    jobs.add(ann, WorkReport::Nothing).unwrap();
    let (state, report) = wait_for_end(&jobs);
    assert_eq!(state, State::Done);
    assert!(matches!(report, WorkReport::Sync(report) if report.totals.stored == 1));

    jobs.add(bob, WorkReport::Nothing).unwrap();
    let reason = "Chess.com has no player named “Bob”.".to_owned();
    assert_eq!(wait_for_end(&jobs).0, State::Failed(reason));

    // An account that is gone leaves nothing to do.
    let gone = Work::Sync {
        account: 99,
        site: "lichess".to_owned(),
    };
    jobs.add(gone, WorkReport::Nothing).unwrap();
    assert_eq!(wait_for_end(&jobs).0, State::Done);
}

// Verifies: FR-IMP-05
#[test]
fn new_filters_restart_a_sync_that_is_under_way() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite");
    let mut store = Store::open(&path).unwrap();
    let account = link(&mut store, Site::Lichess, "Ann", &Filters::default())
        .unwrap()
        .unwrap();
    let casual = Filters {
        rated: Some(false),
        ..Filters::default()
    };
    let filters = casual.clone();
    let server = Server::start(move |request| {
        if request.path.starts_with("/api/user/") {
            return Reply::new(200, r#"{"username": "Ann"}"#);
        }
        // The player changes them while the first page is on its way.
        let mut store = Store::open(&path).unwrap();
        let now = store.account(account).unwrap().unwrap().filters;
        if Filters::from_json(&now) != filters {
            change(&mut store, account, "Ann", &filters).unwrap();
        }
        let game =
            r#"{"id": "a", "createdAt": 1, "status": "mate", "rated": true, "pgn": "1. e4 *"}"#;
        Reply::new(200, game)
    });
    let jobs = jobs(&dir, server.client(Site::Lichess));
    let work = Work::Sync {
        account,
        site: Site::Lichess.id().to_owned(),
    };
    jobs.add(work, WorkReport::Nothing).unwrap();
    let (state, report) = wait_for_end(&jobs);
    assert_eq!(state, State::Done);
    let WorkReport::Sync(report) = report else {
        panic!("{report:?}")
    };
    assert_eq!((report.totals.read, report.filtered), (0, 1));
    let account = store.account(account).unwrap().unwrap();
    assert_eq!(Filters::from_json(&account.filters), casual);
    assert!(account.synced_at.is_some());
}
