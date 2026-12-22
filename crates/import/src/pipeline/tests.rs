use std::{
    fs,
    time::{Duration, Instant},
};

use chesson_store::GameQuery;

use super::*;
use crate::find_pgn_files;

fn text(pgn: impl Into<String>) -> Source {
    Source::Text(pgn.into())
}

fn game(white: &str, moves: &str) -> String {
    format!("[White \"{white}\"]\n\n{moves}\n\n")
}

/// `count` different games. Every `broken_every`th has an impossible move.
fn many_games(count: usize, broken_every: usize) -> String {
    (1..=count)
        .map(|i| {
            let last = if i.is_multiple_of(broken_every) {
                "Rxe8"
            } else {
                "Bb5"
            };
            game(
                &format!("Player {i}"),
                &format!("1. e4 e5 2. Nf3 Nc6 3. {last} *"),
            )
        })
        .collect()
}

fn run(store: &mut Store, sources: &[Source]) -> Report {
    import(store, sources, &Cancel::default(), |_| {})
}

// Verifies: FR-IMP-07
#[test]
fn five_percent_broken_games_are_listed_and_the_rest_imported() {
    let mut store = Store::open_in_memory().unwrap();
    let report = run(&mut store, &[text(many_games(2000, 20))]);
    assert!(matches!(report.end, End::Finished));
    let expected = Totals {
        read: 2000,
        stored: 1900,
        broken: 100,
        ..Totals::default()
    };
    assert_eq!(report.totals, expected);
    assert_eq!(store.games(&all(5000)).unwrap().games.len(), 1900);
    let numbers: Vec<_> = report.broken.iter().map(|b| b.number).collect();
    let every_20th: Vec<_> = (1..=100).map(|i| i * 20).collect();
    assert_eq!(numbers, every_20th);
    // Each game takes four lines.
    assert_eq!(report.broken[0].line, 19 * 4 + 1);
    assert!(
        report.broken[0].reason.contains("Rxe8"),
        "{:?}",
        report.broken[0]
    );
}

// Verifies: FR-IMP-06
#[test]
fn files_folders_and_text_are_counted_and_imported() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.pgn"), many_games(3, 100)).unwrap();
    fs::write(
        dir.path().join("b.pgn"),
        game("Player 1", "1. e4 e5 2. Nf3 Nc6 3. Bb5 *"),
    )
    .unwrap();
    let found = find_pgn_files(&[dir.path().to_owned()], &Cancel::default());
    let mut sources: Vec<_> = found.files.into_iter().map(Source::File).collect();
    sources.push(text(game("Pasted", "1. d4 *")));
    assert_eq!(count_games(&sources, &Cancel::default()).unwrap().games, 5);

    let mut store = Store::open_in_memory().unwrap();
    let report = run(&mut store, &sources);
    let expected = Totals {
        read: 5,
        stored: 4,
        already_present: 1,
        ..Totals::default()
    };
    assert_eq!(report.totals, expected);
    // Again, everything is there.
    let again = run(&mut store, &sources);
    assert_eq!((again.totals.stored, again.totals.already_present), (0, 5));
}

#[test]
fn variants_are_counted_and_not_listed_as_broken() {
    let variant = |name| format!("[Variant \"{name}\"]\n\n1. e4 *\n\n");
    let pgn = ["Three-check", "King of the Hill", "Chess960", "Standard"].map(variant);
    let report = run(&mut Store::open_in_memory().unwrap(), &[text(pgn.concat())]);
    assert_eq!((report.totals.variants, report.totals.stored), (3, 1));
    assert_eq!(report.broken, []);
}

#[test]
fn an_unreadable_file_does_not_stop_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("gone.pgn");
    let sources = [Source::File(gone.clone()), text(many_games(2, 100))];
    assert_eq!(count_games(&sources, &Cancel::default()).unwrap().games, 2);
    let report = run(&mut Store::open_in_memory().unwrap(), &sources);
    assert!(matches!(report.end, End::Finished));
    assert_eq!(report.totals.stored, 2);
    assert_eq!(report.unreadable.len(), 1);
    assert_eq!(report.unreadable[0].path, gone);
}

#[test]
fn games_before_a_read_error_are_kept() {
    let games = ["1. e4 *", "1. d4 *"].map(|moves| PgnGames::new(moves.as_bytes()).next().unwrap());
    let mut reader = games
        .into_iter()
        .chain([Err(io::Error::other("cable pulled"))]);
    let (chunk, problem) = read_chunk(&mut reader);
    assert_eq!(chunk.len(), 2);
    assert_eq!(problem.unwrap().to_string(), "cable pulled");
}

#[test]
fn cancelling_stops_soon_and_a_second_import_adds_the_rest() {
    let mut store = Store::open_in_memory().unwrap();
    let sources = [text(many_games(3000, 10_000))];
    let cancel = Cancel::default();
    let mut cancelled_at = None;
    let report = import(&mut store, &sources, &cancel, |totals| {
        assert!(cancelled_at.is_none(), "went on after the cancel");
        if totals.read >= 1000 {
            cancel.cancel();
            cancelled_at = Some(Instant::now());
        }
    });
    assert!(cancelled_at.unwrap().elapsed() < Duration::from_secs(2));
    assert!(matches!(report.end, End::Cancelled));
    assert_eq!(report.totals.stored, 1000);
    assert_eq!(count_games(&sources, &cancel), None);

    let rest = run(&mut store, &sources);
    assert_eq!(
        (rest.totals.stored, rest.totals.already_present),
        (2000, 1000)
    );
}

#[test]
fn a_full_library_ends_the_import_with_what_was_stored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.sqlite");
    let mut store = Store::open(&path).unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER full BEFORE INSERT ON games WHEN new.white = 'Player 700'
             BEGIN SELECT raise(ABORT, 'disk full'); END;",
        )
        .unwrap();
    let report = run(&mut store, &[text(many_games(2000, 10_000))]);
    let End::Failed(e) = &report.end else {
        panic!("{:?}", report.end)
    };
    assert!(e.to_string().contains("disk full"));
    assert_eq!((report.totals.read, report.totals.stored), (500, 500));
    assert_eq!(store.games(&all(5000)).unwrap().games.len(), 500);
}

#[test]
fn the_list_of_broken_games_has_a_limit() {
    let report = run(
        &mut Store::open_in_memory().unwrap(),
        &[text("[A \"x\"]\n\nx\n\n".repeat(MAX_LISTED + 5))],
    );
    assert_eq!(report.totals.broken, MAX_LISTED as u64 + 5);
    assert_eq!(report.broken.len(), MAX_LISTED);
}

#[test]
fn of_two_copies_the_first_is_kept() {
    let copies = format!(
        "[White \"A\"]\n[Event \"First\"]\n\n1. e4 *\n\n{}[White \"A\"]\n[Event \"Last\"]\n\n1. e4 *\n",
        many_games(300, 1000)
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("profile.sqlite");
    run(&mut Store::open(&path).unwrap(), &[text(copies)]);
    let pgn: String = rusqlite::Connection::open(&path)
        .unwrap()
        .query_row("SELECT pgn FROM games WHERE white = 'A'", [], |r| r.get(0))
        .unwrap();
    assert!(pgn.contains("First"));
}

#[cfg(unix)]
#[test]
fn a_file_without_games_can_be_cancelled() {
    // It never ends, and has no game in it.
    let sources = [Source::File("/dev/zero".into())];
    let cancel = Cancel::default();
    let stop = cancel.clone();
    let stopper = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        stop.cancel();
        Instant::now()
    });
    let mut store = Store::open_in_memory().unwrap();
    let report = import(&mut store, &sources, &cancel, |_| {});
    assert!(stopper.join().unwrap().elapsed() < Duration::from_secs(2));
    assert!(matches!(report.end, End::Cancelled));
    assert_eq!(report.unreadable, []);
}

/// The newest games, up to `limit`.
fn all(limit: u32) -> GameQuery {
    GameQuery {
        limit,
        ..GameQuery::default()
    }
}

#[test]
fn games_from_a_site_are_numbered_one_by_one() {
    let mut store = Store::open_in_memory().unwrap();
    let games = ["1. e4 *", "1. e5 *", "1. d4 *"].map(str::to_owned);
    let cancel = Cancel::default();
    let report = import_games(&mut store, "lichess", games.to_vec(), &cancel, |_| {});
    assert!(matches!(report.end, End::Finished));
    assert_eq!((report.totals.read, report.totals.stored), (3, 2));
    assert_eq!(report.broken.len(), 1);
    assert_eq!(report.broken[0].number, 2);

    cancel.cancel();
    let report = import_games(&mut store, "lichess", games.to_vec(), &cancel, |_| {});
    assert!(matches!(report.end, End::Cancelled));
}
