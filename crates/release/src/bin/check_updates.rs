//! Checks a release before a channel offers it as an update: `docs/specs/release-drafts.md`.

use std::{env, path::Path, process::ExitCode};

use chesson_release::{check, public_key};

const USAGE: &str = "\
Usage: check-updates <folder> <version> <configuration>

  <folder>         has the files of the release, as players download them
  <version>        the version that they have to be, such as 0.2.0
  <configuration>  tauri.conf.json with the public key";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [folder, version, configuration] = &arguments[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let checked = match public_key(Path::new(configuration)) {
        Ok(Some(key)) => check(Path::new(folder), version, &key),
        Ok(None) => {
            eprintln!("{configuration} has no public key, so no copy of the app updates itself");
            return ExitCode::FAILURE;
        }
        Err(error) => Err(error),
    };
    match checked {
        Ok(()) => {
            println!("Every copy of the app takes version {version}.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
