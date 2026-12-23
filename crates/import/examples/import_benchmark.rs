//! Measures how fast PGN files are imported, and with how much memory (NFR-PERF-07, NFR-PERF-12).
//!
//! `cargo run --release -p chesson-import --example import_benchmark -- <file or folder>` imports into a new library
//! in the temporary folder. Without a path it makes 100,000 games first.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use std::{
    env,
    fmt::Write as _,
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};

use chesson_core::{STARTING_FEN, legal_moves, play};
use chesson_import::{Cancel, Report, Source, count_games, find_pgn_files, import};
use chesson_store::Store;

fn main() {
    let dir = tempfile::tempdir().unwrap();
    let path = env::args_os().nth(1).map_or_else(
        || {
            let path = dir.path().join("made.pgn");
            make_games(&path, 100_000);
            path
        },
        PathBuf::from,
    );
    let sources: Vec<_> = find_pgn_files(&[path], &Cancel::default())
        .files
        .into_iter()
        .map(Source::File)
        .collect();

    let started = Instant::now();
    let games = count_games(&sources, &Cancel::default()).unwrap().games;
    println!("counted {games} games in {:.1?}", started.elapsed());

    let mut store = Store::open(dir.path().join("profile.sqlite")).unwrap();
    let started = Instant::now();
    let mut report = Report::default();
    let end = import(
        &mut store,
        &sources,
        &mut report,
        &Cancel::default(),
        |_| {},
    );
    let seconds = started.elapsed().as_secs_f64();
    println!("{:?}, {:?}", end, report.totals);
    println!(
        "imported in {seconds:.1} s, {:.0} games a second",
        games as f64 / seconds
    );
    if let Ok(status) = fs::read_to_string("/proc/self/status")
        && let Some(peak) = status.lines().find(|line| line.starts_with("VmHWM:"))
    {
        println!("peak memory {}", peak.trim_start_matches("VmHWM:").trim());
    }
}

/// Writes games of up to 80 random half-moves with clocks. 500 games are played out, and repeated under other names.
fn make_games(path: &Path, count: usize) {
    let mut random = 88_172_645_463_325_252_u64;
    let mut next = |below: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        usize::try_from(random % below as u64).unwrap()
    };
    let movetexts: Vec<String> = (0..500)
        .map(|_| {
            let mut fen = STARTING_FEN.to_owned();
            let mut text = String::new();
            for ply in 0..80 {
                let moves = legal_moves(&fen).unwrap();
                if moves.is_empty() {
                    break;
                }
                let played = play(&fen, &moves[next(moves.len())].uci).unwrap();
                if ply % 2 == 0 {
                    write!(text, "{}. ", ply / 2 + 1).unwrap();
                }
                write!(
                    text,
                    "{} {{ [%clk 0:02:{:02}] }} ",
                    played.san,
                    59 - ply / 2
                )
                .unwrap();
                fen = played.fen_after;
            }
            text
        })
        .collect();
    let mut file = BufWriter::new(fs::File::create(path).unwrap());
    for i in 0..count {
        write!(
            file,
            "[Event \"Rated blitz game\"]\n[Site \"https://lichess.org/{i:08}\"]\n[White \"player{}\"]\n\
             [Black \"player{}\"]\n[Result \"1-0\"]\n[UTCDate \"2026.12.01\"]\n[UTCTime \"12:00:00\"]\n\
             [WhiteElo \"1500\"]\n[BlackElo \"1510\"]\n[TimeControl \"180+0\"]\n\n{}1-0\n\n",
            i % 977,
            i % 1009,
            movetexts[i % movetexts.len()]
        )
        .unwrap();
    }
}
