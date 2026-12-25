//! Signs the list of puzzle packs with a new one in it: `docs/specs/rated-puzzles.md` says when.

use std::{env, fs, path::Path, process::ExitCode};

use chesson_puzzle_pack::publish;
use chesson_puzzles::PublicKey;

const KEY: &str = "PUZZLE_PACK_KEY";
const USAGE: &str = "\
Usage: publish-puzzle-pack <folder> [<list>]

  <folder>  where build-puzzle-pack put the pack and its manifest. The signed list goes there too
  <list>    the catalogue.json that is published now, if there is one

The environment variable PUZZLE_PACK_KEY has the private key, as openssl wrote it.";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let (folder, before) = match &arguments[..] {
        [folder] => (folder, None),
        [folder, list] => match fs::read(list) {
            Ok(before) => (folder, Some(before)),
            Err(error) => {
                eprintln!("{list}: {error}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let Ok(key) = env::var(KEY) else {
        eprintln!("{KEY} is not set");
        return ExitCode::FAILURE;
    };
    match publish(
        Path::new(folder),
        before.as_deref(),
        &key,
        &PublicKey::CHESSON,
    ) {
        Ok(list) => {
            println!("{}", list.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
