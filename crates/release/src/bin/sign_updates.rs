//! Signs the packages of a release: `docs/specs/release-drafts.md` says when.

use std::{env, path::Path, process::ExitCode};

use chesson_release::{FILE, ReleaseError, Signer, check, public_key, write};

const KEY: &str = "TAURI_SIGNING_PRIVATE_KEY";
const PASSWORD: &str = "TAURI_SIGNING_PRIVATE_KEY_PASSWORD";
const CONFIGURATION: &str = "apps/desktop/tauri.conf.json";
const USAGE: &str = "\
Usage: sign-updates [--try] <folder> <version>

  <folder>   where the packages of the release are. update.json, which offers them, goes there too
  <version>  the version of the packages, such as 0.2.0
  --try      use a key that is thrown away, and write nothing. Shows that everything is there

Run it where apps/desktop/tauri.conf.json is, because that has the public key. The environment variables
TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD have the private one, from `tauri signer generate`.";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (folder, version, is_try) = match arguments[..] {
        ["--try", folder, version] => (folder, version, true),
        [folder, version] => (folder, version, false),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match sign(Path::new(folder), version, is_try) {
        Ok(result) => {
            println!("{result}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn sign(folder: &Path, version: &str, is_try: bool) -> Result<String, String> {
    let as_text = |e: ReleaseError| e.to_string();
    let trusted = public_key(Path::new(CONFIGURATION)).map_err(as_text)?;
    // A workflow sets it to nothing if there is no such secret.
    let key = env::var(KEY).ok().filter(|key| !key.is_empty());
    let (signer, trusted) = match (is_try, trusted, key) {
        (false, Some(trusted), Some(key)) => {
            let password = env::var(PASSWORD).unwrap_or_default();
            (Signer::new(&key, password).map_err(as_text)?, trusted)
        }
        (false, Some(_), None) => {
            return Err(format!(
                "{CONFIGURATION} has a public key, but {KEY} isn't set"
            ));
        }
        (false, None, Some(_)) => {
            return Err(format!(
                "{KEY} is set, but {CONFIGURATION} has no public key"
            ));
        }
        (true, ..) | (false, None, None) => {
            let signer = Signer::throwaway().map_err(as_text)?;
            let trusted = signer.public_key().map_err(as_text)?;
            write(folder, version, &signer).map_err(as_text)?;
            let checked = check(folder, version, &trusted).map_err(as_text);
            std::fs::remove_file(folder.join(FILE)).map_err(|e| e.to_string())?;
            return checked.map(|()| {
                "Every package is there, but nothing is signed: this release can't be an update.".to_owned()
            });
        }
    };
    write(folder, version, &signer).map_err(as_text)?;
    check(folder, version, &trusted).map_err(as_text)?;
    Ok(folder.join(FILE).display().to_string())
}
