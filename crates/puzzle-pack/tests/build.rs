//! Builds whole packs, and reads them as the app will.

#![allow(clippy::unwrap_used)]

use std::{fmt::Write as _, fs, path::Path, process::Command};

use chesson_puzzle_pack::{BuildError, Built, Size, build};
use chesson_puzzles::format::{APPLICATION_ID, FORMAT};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

/// Four puzzles as they are in the real database.
const PUZZLES: &str = include_str!("puzzles.csv");

const VERSION: &str = "2026-12-01";

/// Writes a database with this text and builds a pack from it.
fn build_from(text: &str, size: Size) -> Result<(TempDir, Built), BuildError> {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("lichess_db_puzzle.csv.zst");
    fs::write(&database, zstd::encode_all(text.as_bytes(), 1).unwrap()).unwrap();
    let built = build(&database, VERSION, size, &dir.path().join("packs"))?;
    Ok((dir, built))
}

/// Unpacks a pack next to it and opens it as the app will, read-only.
fn open(pack: &Path) -> Connection {
    let unpacked = pack.with_extension("");
    fs::write(
        &unpacked,
        zstd::decode_all(fs::File::open(pack).unwrap()).unwrap(),
    )
    .unwrap();
    Connection::open_with_flags(unpacked, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

fn number(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn texts(conn: &Connection, sql: &str) -> Vec<String> {
    let mut rows = conn.prepare(sql).unwrap();
    let rows = rows.query_map([], |row| row.get(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

/// The real puzzles again and again, with other ids and ratings from 400 to 2999.
fn many_puzzles(lines: usize) -> String {
    let (header, puzzles) = PUZZLES.split_once('\n').unwrap();
    let puzzles: Vec<Vec<&str>> = puzzles
        .lines()
        .map(|line| line.split(',').collect())
        .collect();
    let mut text = format!("{header}\n");
    for i in 0..lines {
        let puzzle = &puzzles[i % puzzles.len()];
        // 1009 is prime, so every rating gets all four puzzles.
        let rating = 400 + i * 1009 % 2600;
        writeln!(
            text,
            "x{i:06},{},{},{rating},{},{},{},{},{},",
            puzzle[1], puzzle[2], puzzle[4], puzzle[5], puzzle[6], puzzle[7], puzzle[8]
        )
        .unwrap();
    }
    text
}

#[test]
fn a_pack_holds_the_puzzles_as_lichess_has_them() {
    let (_dir, built) = build_from(PUZZLES, Size::Full).unwrap();
    let pack = open(&built.pack);
    assert_eq!(
        number(&pack, "PRAGMA application_id"),
        i64::from(APPLICATION_ID)
    );
    assert_eq!(number(&pack, "PRAGMA user_version"), i64::from(FORMAT));
    assert_eq!(texts(&pack, "PRAGMA integrity_check"), ["ok"]);
    assert_eq!(texts(&pack, "PRAGMA foreign_key_check"), [""; 0]);
    assert_eq!(
        texts(
            &pack,
            "SELECT name || ' ' || version || ' ' || licence FROM pack"
        ),
        ["puzzles-full 2026-12-01 CC0-1.0"]
    );
    assert_eq!(
        texts(&pack, "SELECT id FROM puzzles ORDER BY number"),
        ["0009B", "0008Q", "0000D", "00008"]
    );
    assert_eq!(
        texts(
            &pack,
            "SELECT number || '|' || fen || '|' || moves || '|' || rating || '|' || deviation || '|' || game
             FROM puzzles WHERE id = '00008'"
        ),
        [
            "4|r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2R1/PqP2bPP/7K b - - 0 24|f2g3 e6e7 b2b1 b3c1 b1c1 h6c1|1913|75|\
             787zsVup/black#48"
        ]
    );
    assert_eq!(
        texts(
            &pack,
            "SELECT puzzles.id FROM puzzle_themes
             JOIN themes ON themes.number = puzzle_themes.theme
             JOIN puzzles ON puzzles.number = puzzle_themes.puzzle
             WHERE themes.name = 'endgame' ORDER BY puzzle_themes.rating"
        ),
        ["0008Q", "0000D"]
    );
}

// Verifies: FR-TAC-09
#[test]
fn the_starter_pack_covers_every_theme_and_band() {
    // 460 puzzles in a band of 100 points. Of each theme, 115 or more than 200 of them.
    let text = many_puzzles(12_000);
    let (_full, everything) = build_from(&text, Size::Full).unwrap();
    let (_starter, starter) = build_from(&text, Size::Starter(10_000)).unwrap();
    let cells = "SELECT name, rating / 100, count(*) FROM puzzle_themes
         JOIN themes ON themes.number = theme WHERE rating >= 600 AND rating < 2800
         GROUP BY name, rating / 100 ORDER BY name, rating / 100";
    let counts = |built: &Built| -> Vec<(String, u32, u32)> {
        let pack = open(&built.pack);
        let mut rows = pack.prepare(cells).unwrap();
        let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
        rows.unwrap().map(Result::unwrap).collect()
    };
    let there = counts(&everything);
    let packed = counts(&starter);
    assert_eq!(there.len(), 8 * 22);
    assert_eq!(packed.len(), there.len());
    for (there, packed) in there.iter().zip(&packed) {
        assert_eq!((&there.0, there.1), (&packed.0, packed.1));
        assert!(packed.2 >= there.2.min(200), "{packed:?} of {there:?}");
    }
    let puzzles = number(&open(&starter.pack), "SELECT count(*) FROM puzzles");
    assert_eq!(puzzles, 10_000);
}

#[test]
fn the_report_says_where_the_database_has_too_few_puzzles() {
    let (_dir, built) = build_from(PUZZLES, Size::STARTER).unwrap();
    let report = fs::read_to_string(&built.report).unwrap();
    // Eight themes, and four puzzles with 4, 3, 4 and 3 of them.
    assert!(report.contains(
        "8 themes in 22 bands, 176 cells. The database has fewer in 176 of them, and none in 162."
    ));
    let endgame = report
        .lines()
        .filter(|line| line.starts_with("| endgame |"))
        .collect::<Vec<_>>();
    // Ratings 1383 and 1501, in the database and in the pack.
    let cells: Vec<String> = (600..2800)
        .step_by(100)
        .map(|band| format!(" **{}** |", u8::from(band == 1300 || band == 1500)))
        .collect();
    let expected = format!("| endgame |{}", cells.concat());
    assert_eq!(endgame, [&expected, &expected]);
    let bands: Vec<String> = (600..2800)
        .step_by(100)
        .map(|band| format!(" {band} |"))
        .collect();
    let header = format!("| Theme |{}\n", bands.concat());
    assert_eq!(report.matches(&header).count(), 2);
}

#[test]
fn the_manifest_has_the_size_and_hash_of_the_pack() {
    let (dir, built) = build_from(PUZZLES, Size::STARTER).unwrap();
    let hash = |path: &Path| {
        let hash = Sha256::digest(fs::read(path).unwrap());
        hash.iter()
            .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"))
    };
    let manifest: Value = serde_json::from_slice(&fs::read(&built.manifest).unwrap()).unwrap();
    let unpacked = zstd::decode_all(fs::File::open(&built.pack).unwrap()).unwrap();
    assert_eq!(
        manifest,
        json!({
            "pack": "puzzles-starter",
            "version": "2026-12-01",
            "format": 1,
            "puzzles": 4,
            "file": "puzzles-starter-2026-12-01.sqlite.zst",
            "size": fs::metadata(&built.pack).unwrap().len(),
            "sha256": hash(&built.pack),
            "unpackedSize": unpacked.len(),
            "source": {
                "url": "https://database.lichess.org/lichess_db_puzzle.csv.zst",
                "sha256": hash(&dir.path().join("lichess_db_puzzle.csv.zst")),
                "licence": "CC0-1.0",
            },
        })
    );
    let mut files: Vec<String> = fs::read_dir(dir.path().join("packs"))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    let name = "puzzles-starter-2026-12-01";
    assert_eq!(
        files,
        [
            format!("{name}.json"),
            format!("{name}.md"),
            format!("{name}.sqlite.zst")
        ]
    );
}

#[test]
fn the_same_database_gives_the_same_pack() {
    let text = many_puzzles(2000);
    let (_first, a) = build_from(&text, Size::STARTER).unwrap();
    let (_second, b) = build_from(&text, Size::STARTER).unwrap();
    assert_eq!(fs::read(a.pack).unwrap(), fs::read(b.pack).unwrap());
}

#[test]
fn a_few_bad_lines_are_left_out_but_not_many() {
    let bad = "broken\n";
    let (_dir, built) = build_from(&(many_puzzles(1999) + bad + bad), Size::Full).unwrap();
    assert_eq!(
        number(&open(&built.pack), "SELECT count(*) FROM puzzles"),
        1999
    );
    let report = fs::read_to_string(&built.report).unwrap();
    assert!(report.contains("- 2: more or fewer columns than the first line"));

    let error = build_from(&(many_puzzles(1997) + bad + bad), Size::Full).unwrap_err();
    assert!(
        matches!(&error, BuildError::Refused(reasons) if reasons == "- 2: more or fewer columns than the first line\n")
    );
}

#[test]
fn a_database_that_is_not_one_makes_no_pack() {
    let (header, _) = PUZZLES.split_once('\n').unwrap();
    let error = build_from(header, Size::Full).unwrap_err();
    assert!(matches!(error, BuildError::Empty));

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("packs");
    let database = dir.path().join("puzzles.csv");
    let error = build(&database, VERSION, Size::Full, &out).unwrap_err();
    assert!(matches!(error, BuildError::Read(_)));
    fs::write(&database, PUZZLES).unwrap();
    let error = build(&database, VERSION, Size::Full, &out).unwrap_err();
    assert!(matches!(error, BuildError::Read(_)));
    assert!(!out.exists());
}

#[test]
fn the_version_is_a_date() {
    for version in [
        "",
        "december",
        "2026-13-01",
        "2026-12-32",
        "2026-1-01",
        "26-12-01",
        "2026-12-01/..",
        "+026-12-01",
    ] {
        let error = build(Path::new("none"), version, Size::Full, Path::new("none")).unwrap_err();
        assert!(matches!(error, BuildError::Version(_)), "{version}");
    }
}

#[test]
fn the_program_builds_a_pack_and_names_its_files() {
    let dir = tempfile::tempdir().unwrap();
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_build-puzzle-pack"))
            .current_dir(&dir)
            .args(arguments)
            .output()
            .unwrap()
    };
    let database = zstd::encode_all(PUZZLES.as_bytes(), 1).unwrap();
    fs::write(dir.path().join("database.zst"), database).unwrap();
    for (size, name) in [("starter", "puzzles-starter"), ("full", "puzzles-full")] {
        let done = run(&["database.zst", VERSION, size, "packs"]);
        assert!(done.status.success());
        let files = String::from_utf8(done.stdout).unwrap();
        assert_eq!(files.lines().count(), 3);
        for file in files.lines() {
            assert!(file.contains(name) && dir.path().join(file).is_file());
        }
    }

    let failed = run(&["nothing.zst", VERSION, "starter", "packs"]);
    assert_eq!(failed.status.code(), Some(1));
    assert!(
        String::from_utf8(failed.stderr)
            .unwrap()
            .contains("could not be read")
    );

    for arguments in [
        &["database.zst"][..],
        &["database.zst", VERSION, "tiny", "packs"],
    ] {
        let refused = run(arguments);
        assert_eq!(refused.status.code(), Some(2));
        assert!(
            String::from_utf8(refused.stderr)
                .unwrap()
                .starts_with("Usage:")
        );
    }
}
