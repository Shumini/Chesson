use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use chesson_net::testing::{Reply, Server};
use serde_json::json;
use time::macros::date;

use super::*;
use crate::{find_player, set_filters, tests::Setup};

/// The games of each month, by `year/month`.
type Months = Arc<Mutex<BTreeMap<String, Vec<Value>>>>;

fn game(number: usize, time_control: &str) -> Value {
    json!({
        "url": format!("https://www.chess.com/game/live/{number}"),
        "pgn": format!(
            "[White \"Ann\"]\n[Black \"Bob\"]\n[Link \"https://www.chess.com/game/live/{number}\"]\n\
             [TimeControl \"{time_control}\"]\n\n1. e4 e5 1-0\n"
        ),
        "rules": "chess",
        "rated": true,
        "time_control": time_control,
        "time_class": "rapid",
        "end_time": 1_797_946_103,
    })
}

/// A stand-in for the site, on 22 December 2026.
fn site(months: &Months) -> Server {
    let months = Arc::clone(months);
    Server::start(move |request| {
        let months = months.lock().unwrap();
        let path = request.path.strip_prefix("/pub/player/ann").unwrap();
        let body = match path {
            "/games/archives" => {
                let at = |month| format!("https://api.chess.com/pub/player/ann/games/{month}");
                json!({ "archives": months.keys().map(at).collect::<Vec<_>>() })
            }
            _ => match months.get(path.strip_prefix("/games/").unwrap()) {
                Some(games) => json!({ "games": games }),
                None => return Reply::new(404, "{}"),
            },
        };
        let body = body.to_string();
        let etag = format!("\"{}\"", body.len());
        let reply = if request.header("if-none-match") == Some(&etag) {
            Reply::new(304, "")
        } else {
            Reply::new(200, body)
        };
        reply
            .with("etag", etag)
            .with("date", "Tue, 22 Dec 2026 13:28:23 GMT")
    })
}

/// 100 games in each of ten months, up to this one.
fn thousand_games() -> Months {
    let months = (3..=12).map(|month| {
        let games = (0..100).map(|i| game(month * 1000 + i, "600"));
        (format!("2026/{month:02}"), games.collect())
    });
    Arc::new(Mutex::new(months.collect()))
}

fn add(months: &Months, month: &str, game: Value) {
    let mut months = months.lock().unwrap();
    months.entry(month.to_owned()).or_default().push(game);
}

// Verifies: FR-IMP-01
#[test]
fn a_thousand_games_are_stored_the_newest_month_first() {
    let mut setup = Setup::new(SITE, site(&thousand_games()));
    let mut last = None;
    let report = setup.sync_with(&mut |progress| last = Some(progress));
    assert!(report.error.is_none(), "{report:?}");
    assert_eq!(report.progress.totals.stored, 1000);
    assert_eq!(setup.games(), 1000);
    assert_eq!(last, Some(report.progress));
    assert_eq!((report.progress.done, report.progress.of), (10, Some(10)));
    let paths: Vec<_> = setup
        .server
        .received()
        .into_iter()
        .map(|r| r.path)
        .collect();
    assert_eq!(paths.len(), 11);
    assert_eq!(paths[1], "/pub/player/ann/games/2026/12");
    assert_eq!(paths[10], "/pub/player/ann/games/2026/03");
    assert_eq!(setup.server.most_at_once(), 1);
    let account = setup.store.account(setup.account).unwrap().unwrap();
    assert_eq!(account.synced_at, Some(1000));
}

// Verifies: FR-IMP-04
#[test]
fn without_new_games_the_next_sync_gets_only_304_answers() {
    let months = thousand_games();
    let mut setup = Setup::new(SITE, site(&months));
    setup.sync();
    let (report, paths) = setup.sync_paths();
    // Older months are complete, so they aren't even asked for.
    assert_eq!(
        paths,
        [
            "/pub/player/ann/games/archives",
            "/pub/player/ann/games/2026/12"
        ]
    );
    let conditional = setup.server.received().split_off(11);
    assert!(
        conditional
            .iter()
            .all(|r| r.header("if-none-match").is_some())
    );
    assert_eq!(report.progress.totals.read, 0);

    add(&months, "2026/12", game(1, "600"));
    let (report, _) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 1);
    assert_eq!(report.progress.totals.already_present, 100);
}

// Verifies: FR-IMP-13, NFR-REL-06
#[test]
fn an_interrupted_sync_does_not_repeat_complete_months() {
    let mut setup = Setup::new(SITE, site(&thousand_games()));
    let cancel = setup.cancel.clone();
    let report = setup.sync_with(&mut |progress| {
        if progress.done == 4 {
            cancel.cancel();
        }
    });
    assert!(matches!(report.error, Some(OnlineError::Cancelled)));
    assert_eq!(setup.games(), 400);

    setup.cancel = Cancel::default();
    let (report, paths) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 600);
    // The list, the month that isn't over, and the six that are missing.
    assert_eq!(paths.len(), 8);
    assert_eq!(paths[2], "/pub/player/ann/games/2026/08");
    assert_eq!((report.progress.done, report.progress.of), (10, Some(10)));
}

// Verifies: FR-IMP-05
#[test]
fn games_that_the_filters_leave_out_are_counted() {
    let months = Months::default();
    add(&months, "2026/11", game(1, "600"));
    add(&months, "2026/12", game(2, "600"));
    add(&months, "2026/12", game(3, "180"));
    let mut setup = Setup::new(SITE, site(&months));
    let mut filters = Filters {
        speeds: vec![Speed::Rapid],
        from: Some(date!(2026 - 12 - 01)),
        ..Filters::default()
    };
    set_filters(&mut setup.store, setup.account, &filters).unwrap();
    let (report, paths) = setup.sync_paths();
    assert_eq!(
        (report.progress.totals.stored, report.progress.filtered),
        (1, 1)
    );
    assert_eq!(paths.len(), 2, "November isn't asked for: {paths:?}");

    filters.speeds.clear();
    set_filters(&mut setup.store, setup.account, &filters).unwrap();
    let (report, _) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 1);
    assert_eq!(report.progress.totals.already_present, 1);
}

// Verifies: FR-IMP-11
#[test]
fn a_busy_site_is_left_alone_for_as_long_as_it_asks() {
    let months = thousand_games();
    let busy = Mutex::new(true);
    let real = site(&months);
    let client = real.client(SITE);
    let server = Server::start(move |request| {
        if request.path.ends_with("2026/11") && std::mem::take(&mut *busy.lock().unwrap()) {
            return Reply::new(429, "").with("retry-after", "60");
        }
        let answer = client
            .get(Request::new(SITE, &request.path, JSON), &|| false)
            .unwrap();
        Reply::new(answer.status, answer.body)
    });
    let mut setup = Setup::new(SITE, server);
    let mut waiting = Vec::new();
    let report = setup.sync_with(&mut |progress| waiting.extend(progress.waiting));
    assert!(report.error.is_none(), "{report:?}");
    assert_eq!(report.progress.totals.stored, 1000);
    assert_eq!(*setup.clock.0.borrow(), [60]);
    assert_eq!(waiting, [std::time::Duration::from_mins(1)]);
}

#[test]
fn what_cannot_be_read_is_named_and_the_rest_is_stored() {
    let months = Months::default();
    let mut elsewhere = game(6, "600");
    elsewhere["url"] = json!("javascript:alert(1)");
    elsewhere["pgn"] = json!("1. e5 *");
    let mut no_moves = game(1, "600");
    no_moves.as_object_mut().unwrap().remove("pgn");
    let mut impossible = game(2, "600");
    impossible["pgn"] = json!("1. e5 *");
    let mut variant = game(3, "600");
    variant["rules"] = json!("chess960");
    let mut strange = game(5, "600");
    strange["rated"] = json!("maybe");
    for game in [
        no_moves,
        impossible,
        variant,
        game(4, "600"),
        strange,
        elsewhere,
    ] {
        add(&months, "2026/12", game);
    }
    let mut setup = Setup::new(SITE, site(&months));
    let (report, _) = setup.sync_paths();
    let totals = report.progress.totals;
    assert_eq!((totals.read, totals.stored), (6, 1));
    assert_eq!((totals.broken, totals.variants), (4, 1));
    let whats: Vec<_> = report.problems.iter().map(|p| &*p.what).collect();
    assert_eq!(
        whats,
        [
            "https://www.chess.com/game/live/5",
            "https://www.chess.com/game/live/1",
            "https://www.chess.com/game/live/2",
            ""
        ]
    );
}

#[test]
fn a_month_that_is_missing_does_not_stop_the_others() {
    let server = Server::start(|request| match &*request.path {
        "/pub/player/ann/games/archives" => {
            let at = |month| format!("https://api.chess.com/pub/player/ann/games/2020/{month}");
            Reply::new(200, json!({ "archives": [at("01"), at("02")] }).to_string())
        }
        "/pub/player/ann/games/2020/01" => {
            Reply::new(200, json!({ "games": [game(1, "600")] }).to_string())
        }
        _ => Reply::new(404, ""),
    });
    let mut setup = Setup::new(SITE, server);
    let (report, _) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 1);
    assert_eq!(report.problems[0].what, "2020/02");
    // It is asked for again. So is the other, since the site didn't tell the time.
    let (_, paths) = setup.sync_paths();
    assert_eq!(paths.len(), 3);
}

#[test]
fn an_unknown_player_and_a_strange_answer_are_errors() {
    let mut setup = Setup::new(SITE, Server::start(|_| Reply::new(404, "{}")));
    let error = setup.sync().error.unwrap();
    assert_eq!(error.to_string(), "Chess.com has no player named “Ann”.");
    let mut setup = Setup::new(SITE, Server::start(|_| Reply::new(200, "<html>")));
    assert!(matches!(setup.sync().error, Some(OnlineError::Site { .. })));

    // Every game has another form, so the month isn't taken as read.
    let months = Months::default();
    add(&months, "2026/11", json!({ "url": 1 }));
    let mut setup = Setup::new(SITE, site(&months));
    assert!(matches!(setup.sync().error, Some(OnlineError::Site { .. })));
    months.lock().unwrap().clear();
    add(&months, "2026/11", game(1, "600"));
    assert_eq!(setup.sync_paths().0.progress.totals.stored, 1);
}

#[test]
fn a_player_is_found_with_the_name_as_they_write_it() {
    let server = Server::start(|request| match &*request.path {
        "/pub/player/ann_lee" => Reply::new(
            200,
            r#"{"username": "ann_lee", "url": "https://www.chess.com/member/Ann_Lee"}"#,
        ),
        _ => Reply::new(404, "{}"),
    });
    let client = server.client(SITE);
    let find = |name| find_player(&client, SITE, name, &Cancel::default());
    assert_eq!(find(" ANN_lee ").unwrap(), "Ann_Lee");
    assert!(matches!(find("bob"), Err(OnlineError::NoSuchPlayer { .. })));
}

#[test]
fn a_month_is_complete_two_days_after_its_end() {
    let month = Archive::at("https://api.chess.com/pub/player/ann/games/2026/12").unwrap();
    let at = |date: Date| date.midnight().assume_utc();
    assert!(!month.was_settled(at(date!(2027 - 01 - 02))));
    assert!(month.was_settled(at(date!(2027 - 01 - 03))));
    for url in ["https://api.chess.com/x/2026/13", "2026", ""] {
        assert_eq!(Archive::at(url), None, "{url}");
    }
}
