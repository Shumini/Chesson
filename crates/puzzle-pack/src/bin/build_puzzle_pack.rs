//! Builds a puzzle pack: `docs/specs/rated-puzzles.md` says how and when.

use std::{env, path::Path, process::ExitCode};

use chesson_puzzle_pack::{Size, build};

const USAGE: &str = "\
Usage: build-puzzle-pack <database> <date> <starter|full> <folder>

  <database>  lichess_db_puzzle.csv.zst from https://database.lichess.org
  <date>      the date of that file, such as 2026-12-01
  <folder>    where the pack, its manifest and its report go";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (database, date, size, folder) = match arguments[..] {
        [database, date, "starter", folder] => (database, date, Size::STARTER, folder),
        [database, date, "full", folder] => (database, date, Size::Full, folder),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match build(Path::new(database), date, size, Path::new(folder)) {
        Ok(built) => {
            for file in [built.pack, built.manifest, built.report] {
                println!("{}", file.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
