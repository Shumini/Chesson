//! The queue of reviews goes on when the app was killed in the middle of it.

#![allow(clippy::unwrap_used)]

use std::{
    collections::BTreeMap,
    env,
    io::{BufRead, BufReader, Write as _},
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use chesson_core::PgnGames;
use chesson_jobs::{
    Change, Jobs, State, Tools, Work, WorkReport, request_reviews, review_new_games,
};
use chesson_net::Client;
use chesson_puzzles::{Packs, PublicKey};
use chesson_review::{Reviewer, testing::Scripted};
use chesson_store::{GameFilter, NewGame, Selection, Store};
use rusqlite::Connection;

const DIR: &str = "CHESSON_TEST_KILLED_REVIEWS";
const GAMES: usize = 500;
/// How often the app is killed, each time after so many more games.
const KILLS: usize = 3;
const BEFORE_A_KILL: usize = 60;

/// Not a test of its own: the other one runs it in another process, as the app does its work after a start. It prints how
/// many games it has reviewed.
#[test]
fn child() {
    let Some(dir) = env::var_os(DIR) else { return };
    let dir = Path::new(&dir);
    let path = dir.join("library.sqlite");
    let mut store = Store::open(&path).unwrap();
    let tools = Tools {
        client: Client::new(),
        reviewer: Reviewer::new(Scripted::default()),
        packs: Packs::new(dir.join("packs"), PublicKey::CHESSON),
    };
    let on_change = |_: Change<'_, Work>| {};
    let jobs = Jobs::new(move || Store::open(&path), tools, on_change);
    jobs.load().unwrap();
    review_new_games(&mut store, &jobs).unwrap();
    if jobs.list().is_empty() {
        let all = Selection::Matching {
            filter: GameFilter::default(),
            except: Vec::new(),
        };
        let games = request_reviews(&mut store, &jobs, &all, None).unwrap();
        assert_eq!(games, GAMES);
    }
    loop {
        let job = &jobs.list()[0];
        if let WorkReport::Review(report) = &job.report {
            // Not `println!`, which the test runner may hold back.
            writeln!(std::io::stdout(), "reviewed {}", report.done).unwrap();
        }
        if job.state == State::Done {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn start(dir: &Path) -> Child {
    Command::new(env::current_exe().unwrap())
        .args(["--exact", "child", "--nocapture"])
        .env(DIR, dir)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

/// The reviews in the library by the day of their game. A game that is reviewed again gets another id.
fn reviews(library: &Path) -> BTreeMap<String, i64> {
    // Opened as the app does it, which clears up what the killed one left.
    drop(Store::open(library).unwrap());
    let library = Connection::open(library).unwrap();
    let mut rows = library
        .prepare("SELECT played_on, reviews.id FROM reviews JOIN games ON games.id = game_id")
        .unwrap();
    let reviews = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    reviews.unwrap().collect::<Result<_, _>>().unwrap()
}

/// Puts the games into a library, one for each day, and returns the days.
fn fill(library: &Path) -> Vec<String> {
    let mut store = Store::open(library).unwrap();
    // The newest games would be reviewed without a queue.
    chesson_review::set_automatic_reviews(&mut store, 0).unwrap();
    let days = (0..GAMES).map(|game| {
        let (month, day) = (game / 28, game % 28 + 1);
        let day = format!("20{:02}-{:02}-{day:02}", month / 12, month % 12 + 1);
        let pgn = format!("[Date \"{}\"]\n\n1. e4 e5 2. Nf3 *", day.replace('-', "."));
        let game = PgnGames::new(pgn.as_bytes()).next().unwrap().unwrap();
        let game = NewGame {
            source: "pgn",
            pgn: &pgn,
            parsed: &game.parse().unwrap(),
        };
        store.insert_games(&[game]).unwrap();
        day
    });
    days.collect()
}

// Verifies: FR-REV-11, NFR-REL-06
#[test]
fn a_queue_of_500_games_goes_on_after_forced_quits_with_no_game_reviewed_twice() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite");
    let days = fill(&path);
    let mut before = BTreeMap::new();
    for _ in 0..KILLS {
        let mut child = start(dir.path());
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut done = lines.filter_map(|line| {
            let done = line.unwrap();
            done.strip_prefix("reviewed ")?.parse::<usize>().ok()
        });
        // After a restart, the job counts on from where it was when it was kept the last time.
        let first = done.next().unwrap();
        assert!(done.any(|done| done >= first + BEFORE_A_KILL));
        child.kill().unwrap();
        child.wait().unwrap();

        let now = reviews(&path);
        assert!(now.len() >= before.len() + BEFORE_A_KILL, "{}", now.len());
        assert!(now.len() < GAMES, "nothing was interrupted");
        // Those of before are still the same, and the newest games came first.
        assert!(before.iter().all(|(day, id)| now.get(day) == Some(id)));
        assert!(now.keys().eq(&days[GAMES - now.len()..]));
        before = now;
    }
    let output = start(dir.path()).wait_with_output().unwrap();
    assert!(output.status.success());
    let now = reviews(&path);
    assert_eq!(now.len(), GAMES);
    assert!(before.iter().all(|(day, id)| now.get(day) == Some(id)));
}
