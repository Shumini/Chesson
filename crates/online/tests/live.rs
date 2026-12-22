//! Whether the real sites still answer as the app expects. Needs the network, so it only runs when it is asked for:
//! every night in `.github/workflows/sites.yml`, or with
//! `cargo test -p chesson-online --test live -- --ignored`.
//!
//! The players are the ones in the sites' own API documentation. Each test asks for a few answers only.

#![allow(clippy::unwrap_used)]

use chesson_import::Cancel;
use chesson_net::{Client, Request, Site};
use chesson_online::{Filters, OnlineError, Sync, SyncReport, SystemClock, find_player, link};
use chesson_store::{GameQuery, Store};

const CHESS_COM: &str = "erik";
const LICHESS: &str = "thibault";

/// Reads two months or pages of a player's games, and stops there.
fn begin_sync(site: Site, player: &str) {
    let client = Client::new();
    let cancel = Cancel::default();
    let name = find_player(&client, site, &player.to_uppercase(), &cancel).unwrap();
    assert_eq!(name.to_lowercase(), player);

    let mut store = Store::open_in_memory().unwrap();
    let account = link(&mut store, site, &name, &Filters::default())
        .unwrap()
        .unwrap();
    let mut report = SyncReport::default();
    let mut read = 0;
    let mut waited = None;
    let result = Sync {
        client: &client,
        store: &mut store,
        cancel: &cancel,
        clock: &SystemClock,
        report: &mut report,
        on_progress: &mut |report| {
            if report.waiting.is_some() {
                // The app would ask again. Whether the site answers is what the test is about.
                waited = report.waiting;
                cancel.cancel();
            } else if report.totals.read > read {
                let is_second = read > 0;
                read = report.totals.read;
                if is_second {
                    cancel.cancel();
                }
            }
        },
    }
    .run(account);
    assert!(matches!(result, Err(OnlineError::Cancelled)), "{result:?}");
    assert_eq!(waited, None, "the site was busy or can't be reached");
    assert!(report.totals.stored > 0, "{report:?}");
    assert_eq!(report.totals.broken, 0, "{:?}", report.problems);
    assert_eq!(
        report.totals.already_present, 0,
        "a game came twice: {report:?}"
    );
    assert!(report.of.is_some_and(|of| of > report.done), "{report:?}");
    let games = store.games(&GameQuery::default()).unwrap();
    assert!(games.games.iter().all(|game| game.played_on.is_some()));
}

// Verifies: NFR-COMP-04
#[test]
#[ignore = "asks Chess.com"]
fn chess_com_sends_games_as_expected() {
    begin_sync(Site::ChessCom, CHESS_COM);
}

// Verifies: NFR-COMP-04
#[test]
#[ignore = "asks Lichess"]
fn lichess_sends_games_as_expected() {
    begin_sync(Site::Lichess, LICHESS);
}

// Verifies: NFR-COMP-04, FR-IMP-04
#[test]
#[ignore = "asks Chess.com"]
fn chess_com_says_that_a_month_is_unchanged() {
    let client = Client::new();
    let month = format!("/pub/player/{CHESS_COM}/games/2020/01");
    let ask = |etag| {
        let request = Request::new(Site::ChessCom, &month, "application/json").unless(etag);
        client.get(request, &|| false).unwrap()
    };
    let first = ask(None);
    assert_eq!(first.status, 200);
    assert!(first.etag.is_some());
    assert_eq!(ask(first.etag).status, 304);
}

// Verifies: NFR-COMP-04
#[test]
#[ignore = "asks both sites"]
fn a_player_who_does_not_exist_is_told() {
    let client = Client::new();
    for site in Site::ALL {
        let nobody = "chesson-has-no-such-player";
        let found = find_player(&client, site, nobody, &Cancel::default());
        assert!(
            matches!(found, Err(OnlineError::NoSuchPlayer { .. })),
            "{found:?}"
        );
    }
}
