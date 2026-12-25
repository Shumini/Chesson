use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use chesson_analysis::SCORING_VERSION;
use chesson_core::{GameTree, Motif, Placed, Tactic, shakmaty::Role, shakmaty::Square};
use rusqlite::types::Value;
use tempfile::TempDir;

use super::*;
use crate::{GameQuery, GameSort, Inserted, NewGame, Store, identity::Fnv128, migrate};

/// A library that one of the app's own older builds wrote.
struct Library {
    commit: &'static str,
    sql: &'static str,
}

macro_rules! library {
    ($commit:literal) => {
        Library {
            commit: $commit,
            sql: include_str!(concat!("../../../tests/libraries/v1-", $commit, ".sql")),
        }
    };
}

/// Every schema that builds of `main` gave a library of version 1. The last one has all that migration 1 makes now.
const LIBRARIES: [Library; 6] = [
    library!("1ad5ade"),
    library!("406caf4"),
    library!("6ba358d"),
    library!("c3a1e7b"),
    library!("9cd8ded"),
    COMPLETE,
];
const COMPLETE: Library = library!("4819d43");

impl Library {
    /// Writes it to a file, with a change to it.
    fn with(&self, change: &str) -> (TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
        conn.execute_batch(self.sql).unwrap();
        conn.execute_batch(change).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        (dir, path)
    }

    fn file(&self) -> (TempDir, PathBuf) {
        self.with("")
    }
}

/// The rows of one table, each with its values by the names of their columns.
type Rows = Vec<BTreeMap<String, Value>>;

/// Everything in the library, by table.
fn contents(conn: &Connection) -> BTreeMap<String, Rows> {
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let rows = |table: &String| -> Rows {
        let names = columns(conn, table).unwrap();
        conn.prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2"))
            .unwrap()
            .query_map([], |row| {
                let value = |(at, name): (usize, &String)| Ok((name.clone(), row.get(at)?));
                names.iter().enumerate().map(value).collect()
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    tables
        .iter()
        .map(|table| (table.clone(), rows(table)))
        .collect()
}

fn read(path: &Path) -> Connection {
    Connection::open(path).unwrap()
}

/// The schema without comments, line breaks and the quotes that SQLite puts around a new name.
fn schema(conn: &Connection) -> BTreeMap<String, String> {
    let plain = |sql: &str| {
        let lines = sql.lines().map(|line| line.split("--").next().unwrap());
        let words: Vec<_> = lines.flat_map(str::split_whitespace).collect();
        words.join(" ").replace('"', "")
    };
    let objects = objects(conn).unwrap().into_iter();
    objects
        .map(|(kind, name, sql)| (format!("{kind} {name}"), plain(&sql)))
        .collect()
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

// Verifies: FR-DAT-07, NFR-REL-04
#[test]
fn every_library_of_version_1_gets_the_same_schema_and_keeps_its_contents() {
    for library in LIBRARIES {
        let commit = library.commit;
        let (dir, path) = library.file();
        let before = contents(&read(&path));
        let store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), migrate::STEPS.len());
        assert_eq!(
            schema(&store.conn),
            schema(&Store::open_in_memory().unwrap().conn),
            "{commit}"
        );
        let check = "SELECT integrity_check FROM pragma_integrity_check";
        let check: String = store.conn.query_row(check, [], |row| row.get(0)).unwrap();
        assert_eq!(check, "ok", "{commit}");

        let mut after = contents(&store.conn);
        for (table, rows) in &before {
            let after = after.get_mut(table).unwrap();
            assert_eq!(rows.len(), after.len(), "{commit}: {table}");
            for (row, after) in rows.iter().zip(after) {
                after.retain(|column, _| row.contains_key(column));
                let mut row = row.clone();
                if table == "games" {
                    // The opening's code comes from the moves now.
                    row.remove("eco");
                    after.remove("eco");
                }
                assert_eq!(&row, after, "{commit}: {table}");
            }
        }

        // The copy is the library as it was.
        let backup = read(&dir.path().join("backups/library-v1.sqlite"));
        assert_eq!(migrate::version(&backup).unwrap(), 1);
        assert_eq!(contents(&backup), before, "{commit}");
    }
}

// Verifies: FR-DAT-07, FR-DB-01
#[test]
fn the_games_of_an_older_library_are_listed_with_their_openings() {
    for library in LIBRARIES {
        let commit = library.commit;
        let (_dir, path) = library.file();
        let store = Store::open(&path).unwrap();
        let counted = "SELECT count(*) FROM counted_games";
        let counted: i64 = store.conn.query_row(counted, [], |row| row.get(0)).unwrap();
        // The first build could neither delete games nor leave them out. In the others two games are deleted and one is
        // left out.
        assert_eq!(counted, if commit == "1ad5ade" { 7 } else { 4 }, "{commit}");
        for sort in [
            GameSort::Date,
            GameSort::White,
            GameSort::Black,
            GameSort::Result,
            GameSort::Speed,
            GameSort::Opening,
            GameSort::Accuracy,
        ] {
            let query = GameQuery {
                sort,
                limit: 20,
                ..GameQuery::default()
            };
            let page = store.games(&query).unwrap();
            assert_eq!(page.games.len(), page.total as usize);
            let named = |id: i64| {
                let game = page.games.iter().find(|game| game.id == id).unwrap();
                (game.eco.as_deref(), game.opening.as_deref())
            };
            let berlin = (Some("C65"), Some("Ruy Lopez: Berlin Defense"));
            assert_eq!(named(1), berlin, "{commit}: its PGN says C50");
            assert_eq!(named(4), (None, None), "{commit}: its PGN says B01");
        }
    }
}

// Verifies: FR-DAT-07, FR-REV-21
#[test]
fn an_older_library_can_keep_reviews_with_tactics() {
    for library in LIBRARIES {
        let (_dir, path) = library.file();
        let mut store = Store::open(&path).unwrap();
        // The one that the library has, which must still be readable, or one of an equal game.
        let mut stored = store.review(2).unwrap();
        if stored.is_none() {
            let (_dir, path) = COMPLETE.file();
            stored = Store::open(path).unwrap().review(2).unwrap();
        }
        let stored = stored.unwrap();
        let square = |role, square| Placed { role, square };
        let insight = chesson_analysis::Insight {
            explanation: None,
            motifs: vec![chesson_analysis::MotifRecord {
                tactic: Tactic {
                    motif: Motif::MateThreat,
                    by: square(Role::Queen, Square::H4),
                    targets: vec![square(Role::King, Square::E1)],
                    is_new: true,
                },
                outcome: chesson_analysis::Outcome::Found,
            }],
        };
        let saved = store
            .save_review(2, &stored.made_with, &stored.review, &[insight])
            .unwrap();
        assert!(saved, "{}", library.commit);
        assert_eq!(store.review(2).unwrap(), Some(stored));
        assert_eq!(contents(&store.conn)["motifs"].len(), 1);
    }
}

/// So each is judged again when it is opened, which finds its tactics (`chesson-review`).
// Verifies: FR-REV-03
#[test]
fn reviews_without_tactics_are_from_older_rules() {
    let (_dir, path) = library!("9cd8ded").file();
    let review = Store::open(path).unwrap().review(2).unwrap().unwrap();
    assert!(review.made_with.scoring_version < SCORING_VERSION);
}

// Verifies: FR-DAT-07
#[test]
fn a_complete_library_goes_through_unchanged() {
    let (_dir, path) = COMPLETE.file();
    let everything = |conn: &Connection| (objects(conn).unwrap(), contents(conn));
    let before = everything(&read(&path));
    let store = Store::open(&path).unwrap();
    assert_eq!(everything(&store.conn), before);
    drop(store);
    // The second time there is nothing left to do.
    assert_eq!(everything(&Store::open(&path).unwrap().conn), before);
}

// Verifies: FR-DAT-07
#[test]
fn ids_of_removed_accounts_and_jobs_are_not_used_again() {
    for library in LIBRARIES
        .into_iter()
        .filter(|library| !["1ad5ade", "406caf4"].contains(&library.commit))
    {
        let (_dir, path) = library.with("DELETE FROM accounts; DELETE FROM jobs;");
        let mut store = Store::open(&path).unwrap();
        assert_eq!(store.add_job("", "", "").unwrap(), 3);
        assert_eq!(store.add_account("lichess", "Ann", "{}").unwrap(), Some(3));
    }
}

// Verifies: FR-DAT-07
#[test]
fn a_game_deleted_in_an_older_build_does_not_come_back_with_a_sync() {
    for library in LIBRARIES
        .into_iter()
        .filter(|library| library.commit != "1ad5ade")
    {
        let commit = library.commit;
        let (_dir, path) = library.with("UPDATE games SET deleted_at = 1 WHERE deleted_at > 0;");
        let deleted = "SELECT pgn FROM games WHERE site_id = 'lichess:deleted1'";
        let pgn: String = read(&path)
            .query_row(deleted, [], |row| row.get(0))
            .unwrap();
        // As the app does when it starts.
        let mut store = Store::open(&path).unwrap();
        store.purge_deleted().unwrap();
        assert!(!store.conn.prepare(deleted).unwrap().exists([]).unwrap());

        let parsed = GameTree::from_pgn(&pgn).unwrap().tree.to_game().unwrap().1;
        let synced = NewGame {
            source: "lichess",
            pgn: &pgn,
            parsed: &parsed,
        };
        let inserted = store.insert_games(&[synced]).unwrap();
        assert_eq!(inserted, [Inserted::LeftOut], "{commit}");
        assert_eq!(contents(&store.conn)["deleted_games"].len(), 2, "{commit}");
    }
}

// Verifies: FR-DAT-07
#[test]
fn a_failure_leaves_an_older_library_as_it_was() {
    // A position without its game is found only at the end, when everything was changed.
    let orphan = "INSERT INTO game_positions (game_id, ply, key) VALUES (99, 0, 0);";
    for library in LIBRARIES {
        let (dir, path) = library.with(orphan);
        let everything = |conn: &Connection| (schema(conn), contents(conn));
        let before = everything(&read(&path));
        let Err(StoreError::Migration {
            backup: Some(backup),
            ..
        }) = Store::open(&path)
        else {
            panic!("{}: expected a failed migration", library.commit)
        };
        assert_eq!(migrate::version(&read(&path)).unwrap(), 1);
        assert!(everything(&read(&path)) == before, "{}", library.commit);
        assert_eq!(backup, dir.path().join("backups/library-v1.sqlite"));
        assert!(everything(&read(&backup)) == before, "{}", library.commit);
    }
}

// Verifies: FR-DAT-07
#[test]
fn a_library_that_cannot_be_completed_is_refused_and_left_alone() {
    for change in [
        "ALTER TABLE games DROP COLUMN speed;",
        "ALTER TABLE games ADD COLUMN unknown TEXT;",
        "ALTER TABLE accounts DROP COLUMN filters;",
        "DROP TABLE kv;",
    ] {
        let (dir, path) = library!("6ba358d").with(change);
        let before = contents(&read(&path));
        assert!(
            matches!(Store::open(&path), Err(StoreError::TooOld)),
            "{change}"
        );
        assert_eq!(contents(&read(&path)), before);
        assert_eq!(migrate::version(&read(&path)).unwrap(), 1);
        assert!(!dir.path().join("backups").exists());
    }
}

/// A library that went through a step doesn't go through it again, so a change to the step never reaches it. Add a
/// new step instead, and its file here.
// Verifies: NFR-REL-04
#[test]
fn the_files_of_the_steps_never_change() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files: Vec<(String, String)> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let mut checksum = Fnv128::default();
            checksum.field(&std::fs::read(entry.path()).unwrap());
            let name = entry.file_name().into_string().unwrap();
            (name, format!("{:032x}", checksum.0))
        })
        .collect();
    files.sort();
    let expected = [("0001_initial.sql", "f17cefcf5b74a7491b56187898586de4")];
    let expected = expected.map(|(name, checksum)| (name.to_owned(), checksum.to_owned()));
    assert_eq!(files, expected);
}

#[test]
fn an_opening_code_from_the_pgn_is_replaced() {
    let (_dir, path) = library!("6ba358d").file();
    let eco = |conn: &Connection| contents(conn)["games"][0]["eco"].clone();
    assert_eq!(eco(&read(&path)), text("C50"));
    assert_eq!(eco(&Store::open(&path).unwrap().conn), text("C65"));
}
