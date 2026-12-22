use std::sync::{Arc, Mutex};

use chesson_net::testing::{Reply, Server};
use serde_json::json;
use time::macros::date;

use super::*;
use crate::{find_player, set_filters, tests::Setup};

/// The player's games, in the order they started.
type Games = Arc<Mutex<Vec<Value>>>;

const DECEMBER: i64 = 1_796_083_200_000;

fn game(number: i64) -> Value {
    let id = format!("game{number:04}");
    json!({
        "id": id,
        "createdAt": DECEMBER + number * 1000,
        "status": "mate",
        "rated": true,
        "variant": "standard",
        "speed": "rapid",
        "clock": { "initial": 600, "increment": 0, "totalTime": 600 },
        "pgn": format!(
            "[Site \"https://lichess.org/{id}\"]\n[White \"Ann\"]\n[Black \"Bob\"]\n\
             [TimeControl \"600+0\"]\n\n1. e4 e5 1-0\n"
        ),
    })
}

fn with(mut game: Value, changes: &Value) -> Value {
    let changes = changes.as_object().unwrap().clone();
    game.as_object_mut().unwrap().extend(changes);
    game
}

fn is_open(game: &Value) -> bool {
    game["status"] == "started"
}

/// A stand-in for the site that knows the parameters the app uses.
fn site(games: &Games) -> Server {
    let games = Arc::clone(games);
    Server::start(move |request| {
        let games = games.lock().unwrap();
        let (path, query) = request.path.split_once('?').unwrap_or((&request.path, ""));
        let value = |name| {
            let mut pairs = query.split('&').filter_map(|pair| pair.split_once('='));
            pairs.find(|(key, _)| *key == name).map(|(_, value)| value)
        };
        let number = |name| value(name).map(|value| value.parse::<i64>().unwrap());
        if path == "/api/user/Ann" {
            let user = json!({ "username": "Ann", "count": { "all": games.len() } });
            return Reply::new(200, user.to_string());
        }
        if let Some(id) = path.strip_prefix("/game/export/") {
            return match games.iter().find(|game| game["id"] == id) {
                Some(game) => Reply::new(200, game.to_string()),
                None => Reply::new(404, ""),
            };
        }
        assert_eq!(path, "/api/games/user/Ann");
        let mut found: Vec<&Value> = games
            .iter()
            .filter(|game| {
                let start = game["createdAt"].as_i64().unwrap();
                let open = is_open(game);
                number("since").is_none_or(|since| start >= since)
                    && number("until").is_none_or(|until| start < until)
                    && (!open || value("ongoing") == Some("true"))
                    && (open || value("finished") != Some("false"))
            })
            .collect();
        if value("sort") != Some("dateAsc") {
            found.reverse();
        }
        let max = number("max").map_or(usize::MAX, |max| usize::try_from(max).unwrap());
        let lines: Vec<String> = found.iter().take(max).map(ToString::to_string).collect();
        Reply::new(200, lines.join("\n"))
    })
}

fn games(numbers: std::ops::Range<i64>) -> Games {
    Arc::new(Mutex::new(numbers.map(game).collect()))
}

// Verifies: FR-IMP-02
#[test]
fn a_thousand_games_are_stored_and_the_next_sync_asks_only_for_later_ones() {
    let games = games(0..1000);
    let mut setup = Setup::new(SITE, site(&games));
    let (report, paths) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 1000);
    assert_eq!(report.progress.totals.already_present, 0);
    assert_eq!(setup.games(), 1000);
    assert_eq!(
        (report.progress.done, report.progress.of),
        (1000, Some(1000))
    );
    assert_eq!(paths.len(), 5, "the player and four pages");
    assert_eq!(setup.server.most_at_once(), 1);

    let (report, paths) = setup.sync_paths();
    assert_eq!(report.progress.totals.read, 0);
    assert_eq!(paths.len(), 1);
    let since = format!("since={}", DECEMBER + 999 * 1000 + 1);
    assert!(paths[0].contains(&since), "{paths:?}");

    // More than a page, so that it takes several.
    games.lock().unwrap().extend((1000..1700).map(game));
    let (report, paths) = setup.sync_paths();
    assert_eq!(report.progress.totals.read, 700);
    assert_eq!(report.progress.totals.stored, 700);
    assert_eq!(paths.len(), 3);
}

// Verifies: FR-IMP-13, NFR-REL-06
#[test]
fn an_interrupted_sync_goes_on_where_it_was() {
    let games = games(0..1000);
    let mut setup = Setup::new(SITE, site(&games));
    let cancel = setup.cancel.clone();
    let report = setup.sync_with(&mut |progress| {
        if progress.done > 300 {
            cancel.cancel();
        }
    });
    assert!(matches!(report.error, Some(OnlineError::Cancelled)));
    // Each page after the first starts with the last game of the one before.
    assert_eq!(setup.games(), 599);

    // Played while the app was closed.
    games.lock().unwrap().push(game(1000));
    setup.cancel = Cancel::default();
    let (report, paths) = setup.sync_paths();
    assert_eq!(paths.len(), 2);
    assert!(paths[0].contains("until="), "{paths:?}");
    assert_eq!(report.progress.totals.stored, 401);
    setup.sync();
    assert_eq!(setup.games(), 1001);
}

// Verifies: FR-IMP-02
#[test]
fn a_game_that_is_still_played_is_stored_once_it_ends() {
    let open = json!({ "status": "started", "speed": "correspondence", "clock": null });
    let games = games(0..3);
    for i in [0, 2] {
        let mut games = games.lock().unwrap();
        games[i] = with(games[i].clone(), &open);
    }
    let mut setup = Setup::new(SITE, site(&games));
    let (report, _) = setup.sync_paths();
    assert_eq!(report.progress.totals.read, 1);

    // The oldest ends. A newer one had been read long before.
    games.lock().unwrap()[0] = game(0);
    let (report, paths) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 1);
    assert_eq!(paths.len(), 3);
    assert!(paths[1].starts_with("/game/export/game0000"), "{paths:?}");

    // The site deletes the other one, because nobody moved.
    games.lock().unwrap().pop();
    setup.sync_paths();
    let (_, paths) = setup.sync_paths();
    assert_eq!(paths.len(), 1, "nothing is open any more: {paths:?}");
    assert_eq!(setup.games(), 2);
}

#[test]
fn games_that_start_at_once_are_all_stored() {
    let same = json!({ "createdAt": DECEMBER });
    let games = games(0..700);
    // Around the end of the first page, and in a full page that ends as it starts.
    for i in (0..310).chain(399..402) {
        let mut games = games.lock().unwrap();
        let start = if i < 310 {
            &same
        } else {
            &json!({ "createdAt": DECEMBER + 400_000 })
        };
        games[i] = with(games[i].clone(), start);
    }
    let mut setup = Setup::new(SITE, site(&games));
    let (report, paths) = setup.sync_paths();
    // Lichess has no way to ask for the rest of more than a page of games that all start at the same moment.
    assert_eq!(report.progress.totals.stored, 690);
    assert_eq!(report.progress.totals.already_present, 0);
    assert!(paths.len() < 8, "{paths:?}");
}

// Verifies: FR-IMP-05
#[test]
fn games_that_the_filters_leave_out_are_counted() {
    let blitz = json!({ "clock": { "initial": 180, "increment": 2, "totalTime": 260 } });
    let casual = json!({ "rated": false });
    let aborted = json!({ "status": "aborted" });
    let variant = json!({ "variant": "atomic" });
    let position = json!({ "variant": "fromPosition" });
    let games = [blitz, casual, aborted, variant, position];
    let games = (0..).zip(&games).map(|(i, changes)| with(game(i), changes));
    let games = Arc::new(Mutex::new(games.collect()));
    let mut setup = Setup::new(SITE, site(&games));
    let filters = Filters {
        speeds: vec![Speed::Rapid],
        rated: Some(true),
        from: Some(date!(2026 - 12 - 01)),
        to: Some(date!(2026 - 12 - 31)),
    };
    set_filters(&mut setup.store, setup.account, &filters).unwrap();
    let (report, paths) = setup.sync_paths();
    assert_eq!(report.progress.filtered, 2);
    assert_eq!(report.progress.totals.variants, 1);
    assert_eq!(report.progress.totals.stored, 1);
    assert_eq!(report.progress.of, None);
    let days = format!("&since={DECEMBER}&until={}", DECEMBER + 31 * 86_400_000);
    assert!(paths[1].ends_with(&days), "{paths:?}");
}

#[test]
fn a_game_in_a_strange_form_does_not_cost_the_others() {
    let games = games(0..3);
    games.lock().unwrap()[1]["status"] = json!(null);
    let mut setup = Setup::new(SITE, site(&games));
    let (report, _) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 2);
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].what, "https://lichess.org/game0001");
}

#[test]
fn an_account_without_games_is_up_to_date() {
    let games = Games::default();
    let mut setup = Setup::new(SITE, site(&games));
    setup.sync_paths();
    games.lock().unwrap().push(game(1));
    let (report, _) = setup.sync_paths();
    assert_eq!(report.progress.totals.stored, 1);
}

#[test]
fn a_player_is_found_unless_they_closed_their_account() {
    let server = Server::start(|request| match &*request.path {
        "/api/user/ann" => Reply::new(200, r#"{"id": "ann", "username": "Ann"}"#),
        "/api/user/gone" => Reply::new(200, r#"{"username": "gone", "disabled": true}"#),
        "/api/user/busy" => Reply::new(429, ""),
        _ => Reply::new(404, "{}"),
    });
    let client = server.client(SITE);
    let find = |name| find_player(&client, SITE, name, &Cancel::default());
    assert_eq!(find("ann").unwrap(), "Ann");
    for name in ["gone", "bob"] {
        let found = find(name);
        assert!(matches!(found, Err(OnlineError::NoSuchPlayer { .. })));
    }
    // The player is waiting for the answer, so this doesn't try again.
    assert!(matches!(find("busy"), Err(OnlineError::Site { .. })));
}
