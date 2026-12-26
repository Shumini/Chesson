use chesson_core::{GameTree, PgnGames};
use proptest::prelude::*;
use rusqlite::params;
use serde_json::Value;

use super::{
    csv::field,
    json::{LISTS, SETTINGS},
};
use crate::{BY_HAND, Inserted, NewGame, Store};

const NOW: i64 = 1_798_277_400_000;

const WITH_CLOCKS: &str = r#"[Event "Rated blitz game"]
[Site "https://lichess.org/abcdefgh"]
[White "Ann"]
[Black "Ben"]
[Result "1-0"]
[UTCDate "2026.12.01"]
[UTCTime "18:03:11"]
[WhiteElo "1500"]
[TimeControl "180+2"]

1. e4 { [%clk 0:03:00] } e5 { [%clk 0:02:58.5] } 2. Nf3 { [%clk 1:00:00] } 1-0
"#;
/// The same game without what tells it apart.
const BARE: &str = "[White \"Ann\"]\n[Black \"Ben\"]\n[Date \"2026.12.01\"]\n[Result \"1-0\"]\n\n\
    1. e4 {Good} e5 (1... c5 2. Nf3) 2. Nf3 $1 1-0";

fn insert(store: &mut Store, source: &str, pgn: &str) -> Vec<Inserted> {
    let games: Vec<_> = PgnGames::new(pgn.as_bytes())
        .map(|game| {
            let game = game.unwrap();
            let parsed = game.parse().unwrap();
            (game.text.unwrap(), parsed)
        })
        .collect();
    let new: Vec<_> = games
        .iter()
        .map(|(pgn, parsed)| NewGame {
            source,
            pgn,
            parsed,
        })
        .collect();
    store.insert_games(&new).unwrap()
}

fn written(write: impl FnOnce(&mut Vec<u8>)) -> String {
    let mut bytes = Vec::new();
    write(&mut bytes);
    String::from_utf8(bytes).unwrap()
}

fn pgn(store: &Store) -> String {
    written(|out| {
        store.export_pgn(out).unwrap();
    })
}

/// Everything that a PGN file can say about the games: all but the row ids, when they were imported, and which review
/// an engine made of them.
fn games(store: &Store) -> Vec<String> {
    let sql = "SELECT json_array(source = 'analysis', site_id, hex(content_key), white, black, white_elo, black_elo,
            result, time_control, speed, played_on, started_at, eco, opening, ply_count, start_fen,
            (SELECT json_group_array(json_array(key, clock_ms) ORDER BY ply) FROM game_positions
             WHERE game_id = games.id))
        FROM games WHERE deleted_at IS NULL ORDER BY id";
    let mut rows = store.conn.prepare(sql).unwrap();
    let rows = rows.query_map([], |row| row.get(0)).unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

// Verifies: FR-DAT-05
#[test]
fn exported_games_are_the_same_after_an_import() {
    let mut store = Store::open_in_memory().unwrap();
    // The library knows more about this game than its text does, because it came from two places.
    insert(&mut store, BY_HAND, BARE);
    insert(&mut store, "lichess", WITH_CLOCKS);
    assert_eq!(games(&store).len(), 1);
    insert(
        &mut store,
        "chesscom",
        "[Link \"https://www.chess.com/game/daily/123\"]\n[White \"Ben\"]\n\n1. d4 *",
    );
    // This one has ended since, and the copy that says so has no more moves.
    insert(
        &mut store,
        BY_HAND,
        "[White \"Cy\"]\n[Date \"1987.??.??\"]\n[Site \"Rome\"]\n\n1. c4 *",
    );
    insert(
        &mut store,
        BY_HAND,
        "[White \"Cy\"]\n[Date \"1987.??.??\"]\n[BlackElo \"1700\"]\n\n1. c4 0-1",
    );
    insert(
        &mut store,
        BY_HAND,
        "[White \"A \\\"quoted\\\" \\\\ name\"]\n[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n\n*",
    );
    // An analysis of a game that is in the library too.
    let tree = GameTree::from_pgn(WITH_CLOCKS).unwrap().tree;
    store.save_analysis(None, &tree).unwrap();
    let before = games(&store);
    assert_eq!(before.len(), 5);

    let exported = pgn(&store);
    let mut other = Store::open_in_memory().unwrap();
    let inserted = insert(&mut other, BY_HAND, &exported);
    assert!(inserted.iter().all(|game| matches!(game, Inserted::New(_))));
    assert_eq!(games(&other), before);
    // Comments and side lines are there too, and nothing is added a second time.
    assert!(exported.contains("{ [%clk 0:03:00] Good }"), "{exported}");
    assert!(exported.contains("(1... c5 2. Nf3)"), "{exported}");
    assert_eq!(pgn(&other), exported);
    let again = insert(&mut other, BY_HAND, &exported);
    assert!(
        again
            .iter()
            .all(|game| matches!(game, Inserted::AlreadyPresent(_)))
    );
    // An analysis is left out of the statistics, as if the player had saved it here.
    let sql = "SELECT excluded FROM games WHERE source = 'analysis'";
    let is_excluded: bool = other.conn.query_row(sql, [], |row| row.get(0)).unwrap();
    assert!(is_excluded);
}

// Verifies: FR-DAT-05
#[test]
fn a_game_is_exported_as_it_was_imported_and_a_deleted_one_is_not() {
    let mut store = Store::open_in_memory().unwrap();
    insert(&mut store, "lichess", WITH_CLOCKS);
    let odd = "[White \"Cy\"]\n\n1. d4! {odd   spaces} (1.  c4) 1...  d5 *";
    let [Inserted::New(id)] = insert(&mut store, BY_HAND, odd)[..] else {
        panic!("it is new");
    };
    assert_eq!(pgn(&store), format!("{}\n\n{odd}\n\n", WITH_CLOCKS.trim()));
    store.delete_game(id).unwrap();
    assert_eq!(pgn(&store), format!("{}\n\n", WITH_CLOCKS.trim()));
}

// Verifies: FR-DAT-05
#[test]
fn a_game_stays_the_same_if_its_copies_disagree_about_the_day() {
    let mut store = Store::open_in_memory().unwrap();
    let site = "[Site \"https://lichess.org/abcdefgh\"]\n";
    insert(
        &mut store,
        BY_HAND,
        &format!("{site}[Date \"2026.11.30\"]\n\n1. e4 e5 2. Nf3 1-0"),
    );
    insert(&mut store, "lichess", WITH_CLOCKS);
    let identity = |store: &Store| -> (String, String) {
        let sql = "SELECT played_on, hex(content_key) FROM games";
        let row = |row: &rusqlite::Row<'_>| Ok((row.get(0)?, row.get(1)?));
        store.conn.query_row(sql, [], row).unwrap()
    };
    let before = identity(&store);
    assert_eq!(before.0, "2026-11-30");
    let mut other = Store::open_in_memory().unwrap();
    insert(&mut other, BY_HAND, &pgn(&store));
    assert_eq!(identity(&other), before);
}

// Verifies: FR-DAT-05
#[test]
fn a_side_line_that_no_board_can_show_is_exported_too() {
    let mut store = Store::open_in_memory().unwrap();
    let moves = "1. e4 e5 (1... c5 2. -- d6 {the ] \\ plan}) 2. Nf3";
    let tags = "[Site \"https://lichess.org/abcdefgh\"]\n[Event \"A \\\"big\\\" [one]\"]\n[Date \"2026.12.01\"]";
    insert(&mut store, BY_HAND, &format!("{tags}\n\n{moves} *"));
    insert(&mut store, "lichess", WITH_CLOCKS);
    let exported = pgn(&store);
    assert!(exported.contains(&format!("{moves} 1-0")), "{exported}");
    assert!(exported.contains("[UTCTime \"18:03:11\"]"), "{exported}");
    assert!(
        exported.contains("[Event \"A \\\"big\\\" [one]\"]"),
        "{exported}"
    );
}

#[test]
fn an_analysis_that_the_player_deleted_comes_back_from_the_file() {
    let mut store = Store::open_in_memory().unwrap();
    let tree = GameTree::from_pgn(BARE).unwrap().tree;
    let (id, key) = store.save_analysis(None, &tree).unwrap();
    let exported = pgn(&store);
    store.delete_game(id).unwrap();
    assert_eq!(insert(&mut store, BY_HAND, &exported), [Inserted::New(id)]);
    assert!(store.has_analysis(key).unwrap());
    let kept = store.game(id).unwrap().unwrap().pgn;
    assert!(!kept.contains("ChessonAnalysis"), "{kept}");
}

proptest! {
    #[test]
    fn clocks_survive_an_export(clocks in proptest::collection::vec(proptest::option::of(0_u32..90_000_000), 3)) {
        let mut store = Store::open_in_memory().unwrap();
        insert(&mut store, BY_HAND, BARE);
        for (ply, clock) in (1..).zip(&clocks) {
            store
                .conn
                .execute("UPDATE game_positions SET clock_ms = ?2 WHERE ply = ?1", params![ply, clock])
                .unwrap();
        }
        let mut other = Store::open_in_memory().unwrap();
        insert(&mut other, BY_HAND, &pgn(&store));
        let kept: Vec<_> = clocks.iter().map(|clock| clock.map(u64::from)).collect();
        prop_assert_eq!(other.clocks(1).unwrap(), kept);
    }
}

/// A library with something in every table that is exported.
fn full() -> Store {
    let mut store = Store::open_in_memory().unwrap();
    insert(&mut store, "lichess", WITH_CLOCKS);
    insert(&mut store, BY_HAND, "[White \"=Eve\"]\n\n1. d4 *");
    let sql = r#"
        INSERT INTO reviews (id, game_id, pass, scoring_version, engine, nodes, depth, lines, hash_mb, white_accuracy,
            black_accuracy, white_rating, middlegame_ply)
            VALUES (1, 1, 'quick', 5, 'Stockfish 19', 200000, NULL, 3, 16, 97.25, 60.0, 1650, NULL),
                   (2, 1, 'deep', 5, 'Stockfish 19', NULL, 22, 3, 256, 96.04, 61.5, 1600, 2);
        INSERT INTO review_positions (review_id, ply, cp, mate, white_win, lines, label, accuracy, best) VALUES
            (2, 0, 31, NULL, 52.8, 'cp 31 e2e4 e7e5' || char(10) || 'cp 20 d2d4', NULL, NULL, NULL),
            (2, 1, 30, NULL, 52.7, 'cp 30 e7e5', 'best', 100.0, 'e2e4'),
            (2, 2, NULL, 3, 100.0, '', 'blunder', 4.5, 'c7c5');
        INSERT INTO motifs (review_id, ply, side, outcome, motif, piece, square, targets)
            VALUES (2, 2, 'white', 'found', 'fork', 'n', 'c7', 'ke8 ra8'),
                   (2, 2, 'white', 'found', 'mate', 'q', 'f7', '');
        INSERT INTO mistakes (review_id, ply, side, position) VALUES (2, 2, 'black', '8/8/8/8/8/8/8/8 b - -');
        INSERT INTO deleted_games (content_key, site_id) VALUES (x'0102', 'lichess:hgfedcba');
        INSERT INTO accounts (site, plain, name, filters, synced_at)
            VALUES ('lichess', 'ann', 'Ann', '{"speeds": ["blitz"], "rated": true}', 1798277400);
        INSERT INTO my_names (plain, name) VALUES ('ann o.', 'Ann O.');
        INSERT INTO plans (day, minutes, size, has_game) VALUES ('2026-12-26', 30, 2, 1);
        INSERT INTO plan_tasks (id, day, place, kind, detail, game_id, amount, minutes, started_at) VALUES
            (1, '2026-12-26', 0, 'review', NULL, 1, 0, 10, 1798277400500),
            (2, '2026-12-26', 1, 'rush', 'survival', NULL, 0, 5, NULL);
        INSERT INTO puzzle_runs (number, kind) VALUES (1, 'survival');
        INSERT INTO puzzle_attempts (puzzle, puzzle_rating, puzzle_deviation, mode, run, task, solved, finished_at,
            duration_ms, rating, deviation, volatility, rating_change) VALUES
            ('abc12', 1500, 80, 'rated', NULL, NULL, 1, 1798277400500, 12345, 1512.34, 90, 0.06, 12.34),
            ('def34', 1600, 80, 'rush', 1, 2, 0, 1798277500000, 4000, NULL, NULL, NULL, NULL),
            ('8/8/8/8/8/8/8/8 b - -', NULL, NULL, 'mistake', NULL, NULL, 1, 1798277600000, 900, NULL, NULL, NULL, NULL);
        INSERT INTO puzzle_attempt_themes (theme, attempt) VALUES ('short', 1), ('fork', 1), ('fork', 2);
    "#;
    store.conn.execute_batch(sql).unwrap();
    store.set_profile_name("Ann \"the\" Player").unwrap();
    store.set_setting("lichess_token", "1").unwrap();
    store.set_page_choice("board", "maple").unwrap();
    store
}

fn json(store: &Store) -> Value {
    let text = written(|out| store.export_json("1.2.3", NOW, out).unwrap());
    serde_json::from_str(&text).unwrap()
}

// Verifies: FR-DAT-05, NFR-PRIV-02
#[test]
fn everything_as_json_is_as_the_published_schema_says() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/export-1.schema.json"
    );
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(schema["$id"], super::schema());
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.add_resource(&super::schema(), schema).unwrap();
    let schema = compiler.compile(&super::schema(), &mut schemas).unwrap();
    for store in [Store::open_in_memory().unwrap(), full()] {
        let export = json(&store);
        if let Err(e) = schemas.validate(&export, schema) {
            panic!("{e:#}");
        }
    }
    // It isn't so wide that anything would pass.
    let mut wrong = json(&full());
    wrong["games"][0]["reviews"][0]["surprise"] = Value::Null;
    assert!(schemas.validate(&wrong, schema).is_err());
}

// Verifies: FR-DAT-05, FR-TAC-12, NFR-SEC-03
#[test]
fn the_json_has_everything_of_the_player() {
    let export = json(&full());
    assert_eq!(export["exportedAt"], "2026-12-26T09:30:00Z");
    assert_eq!(export["player"]["name"], "Ann \"the\" Player");
    assert_eq!(export["player"]["otherNames"][0], "Ann O.");
    assert_eq!(export["accounts"][0]["syncedAt"], "2026-12-26T09:30:00Z");
    let game = &export["games"][0];
    assert_eq!(game["pgn"].as_str(), Some(WITH_CLOCKS.trim()));
    assert_eq!(game["clocks"][1], 178_500);
    assert_eq!(export["games"][1]["clocks"], Value::Null);
    let review = &game["reviews"][0];
    assert_eq!(
        (&review["pass"], &game["reviews"][1]["pass"]),
        (&"quick".into(), &"deep".into())
    );
    let deep = &game["reviews"][1];
    assert_eq!(deep["positions"][0]["lines"][1], "cp 20 d2d4");
    assert_eq!(deep["motifs"][0]["targets"][1], "ra8");
    let attempts = export["puzzleAttempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 3);
    assert_eq!(attempts[0]["themes"], serde_json::json!(["fork", "short"]));
    assert_eq!(attempts[0]["finishedAt"], "2026-12-26T09:30:00.500Z");
    assert_eq!(attempts[1]["run"], export["puzzleRuns"][0]["id"]);
    assert_eq!(export["settings"]["page.board"], "maple");
    assert_eq!(export["settings"]["lichess_token"], Value::Null);
}

/// Whoever adds a column decides here whether it is the player's data.
#[test]
fn no_column_is_forgotten() {
    const LEFT_OUT: [&str; 12] = [
        // Work that is under way.
        "jobs.*",
        "review_queue.*",
        "review_drafts.*",
        "accounts.progress",
        // Follows from the text of the game.
        "game_positions.key",
        // How the library finds things.
        "accounts.plain",
        "my_names.*",
        "games.deleted_at",
        "puzzle_runs.number",
        "puzzle_attempts.number",
        "plan_tasks.place",
        "puzzle_attempt_themes.attempt",
    ];
    let store = Store::open_in_memory().unwrap();
    let mut columns = store
        .conn
        .prepare(
            "SELECT t.name, c.name FROM sqlite_schema t, pragma_table_info(t.name) c
             WHERE t.type = 'table' AND t.name NOT LIKE 'sqlite_%'",
        )
        .unwrap();
    let columns: Vec<(String, String)> = columns
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(columns.len() > 100);
    let exported: Vec<&str> = LISTS
        .iter()
        .map(|(_, sql)| *sql)
        .chain([SETTINGS])
        .collect();
    let exported = exported.join("\n");
    let words: Vec<&str> = exported
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .collect();
    for (table, column) in columns {
        let is_left_out = LEFT_OUT.contains(&format!("{table}.*").as_str())
            || LEFT_OUT.contains(&format!("{table}.{column}").as_str());
        assert!(
            is_left_out || (words.contains(&table.as_str()) && words.contains(&column.as_str())),
            "{table}.{column} is not in the JSON export"
        );
    }
}

fn table(csv: &str) -> Vec<Vec<String>> {
    let rows = csv.strip_prefix('\u{feff}').unwrap().lines();
    rows.map(|row| row.split(',').map(str::to_owned).collect())
        .collect()
}

// Verifies: FR-DAT-05
#[test]
fn the_statistics_of_games_have_a_row_for_each() {
    let store = full();
    let csv = written(|out| assert_eq!(store.export_game_statistics(out).unwrap(), 2));
    let table = table(&csv);
    // The one without a date comes first.
    let value = |row: usize, name: &str| {
        let column = table[0].iter().position(|column| column == name);
        table[row][column.unwrap_or_else(|| panic!("no column {name}"))].as_str()
    };
    assert_eq!(value(1, "white"), "'=Eve");
    assert_eq!(value(1, "my_color"), "");
    let expected = [
        ("played_on", "2026-12-01"),
        ("my_color", "white"),
        ("my_result", "won"),
        ("half_moves", "3"),
        ("review", "deep"),
        ("white_accuracy", "96"),
        ("white_estimated_rating", "1600"),
        ("white_best", "1"),
        ("white_blunder", "0"),
        ("black_blunder", "1"),
    ];
    for (name, expected) in expected {
        assert_eq!(value(2, name), expected, "{name}");
    }
    assert!(table.iter().all(|row| row.len() == table[0].len()));
}

// Verifies: FR-DAT-05, FR-TAC-12
#[test]
fn the_statistics_of_puzzles_have_a_row_for_each_attempt() {
    let store = full();
    let csv = written(|out| assert_eq!(store.export_puzzle_statistics(out).unwrap(), 3));
    let table = table(&csv);
    assert_eq!(
        table[1],
        [
            "2026-12-26T09:30:00Z",
            "rated",
            "abc12",
            "1500",
            "1",
            "12.3",
            "1512.3",
            "12.3",
            "fork short",
            "",
            ""
        ]
    );
    assert_eq!(table[2][9..], ["survival", "1"]);
}

#[test]
fn a_text_stays_one_field_and_is_no_formula() {
    for (text, expected) in [
        ("Ann", "Ann"),
        ("Player, Ann", "\"Player, Ann\""),
        ("a \"b\"", "\"a \"\"b\"\"\""),
        ("=1+1", "'=1+1"),
        ("@a,b", "\"'@a,b\""),
        ("-", "'-"),
        ("a\nb", "\"a\nb\""),
    ] {
        assert_eq!(field(text), expected);
    }
}
