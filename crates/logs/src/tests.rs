use std::{fs, io::Write, path::Path};

use tracing::{debug, info, subscriber::with_default, warn};

use crate::{
    file::{FILES, LogFile, path},
    redact::redact,
    to,
};

const TOKEN: &str = "lip_Abc123xyzMARKER";

fn all_of(folder: &Path) -> Vec<String> {
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
        .iter()
        .map(|file| fs::read_to_string(file).unwrap())
        .collect()
}

// Verifies: NFR-PRIV-04
#[test]
fn keeps_five_files_under_the_limit() {
    let folder = tempfile::tempdir().unwrap();
    let mut file = LogFile::open(folder.path(), 100).unwrap();
    for number in 0..200 {
        writeln!(file, "line {number:04}").unwrap();
    }
    let files = all_of(folder.path());
    assert_eq!(files.len(), FILES);
    assert!(files.iter().all(|text| text.len() <= 100));
    // Nothing between the oldest line and the newest is missing.
    let mut lines = Vec::new();
    for number in (0..FILES).rev() {
        let text = fs::read_to_string(path(folder.path(), number)).unwrap();
        lines.extend(text.lines().map(str::to_owned));
    }
    let expected: Vec<_> = (200 - lines.len()..200)
        .map(|number| format!("line {number:04}"))
        .collect();
    assert_eq!(lines, expected);
}

#[test]
fn a_full_file_that_is_held_is_emptied_and_the_others_stay() {
    let folder = tempfile::tempdir().unwrap();
    let mut file = LogFile::open(folder.path(), 10).unwrap();
    for line in [b"first....\n", b"second...\n"] {
        file.write_all(line).unwrap();
    }
    // Nothing can be renamed to a folder that isn't empty.
    let taken = folder.path().join("chesson.full.log");
    fs::create_dir_all(taken.join("full")).unwrap();
    for line in [b"third....\n", b"fourth...\n"] {
        file.write_all(line).unwrap();
    }
    fs::remove_dir_all(taken).unwrap();
    assert_eq!(all_of(folder.path()), ["first....\n", "fourth...\n"]);
}

#[test]
fn goes_on_with_the_file_of_the_last_start() {
    let folder = tempfile::tempdir().unwrap();
    for _ in 0..3 {
        let mut file = LogFile::open(folder.path(), 25).unwrap();
        file.write_all(b"ten chars\n").unwrap();
    }
    assert_eq!(
        all_of(folder.path()),
        ["ten chars\nten chars\n", "ten chars\n"]
    );
}

// Verifies: NFR-PRIV-04, NFR-SEC-03
#[test]
fn a_token_is_never_written() {
    let folder = tempfile::tempdir().unwrap();
    with_default(to(LogFile::open(folder.path(), 10_000).unwrap()), || {
        warn!(target: "chesson_net", "refused: Authorization: Bearer {TOKEN}, try again");
        warn!(target: "chesson_net", header = %format!("bearer {TOKEN}"), "as a field");
        warn!(target: "ureq", token = TOKEN, "of another crate");
    });
    let text = all_of(folder.path()).concat();
    assert_eq!(text.lines().count(), 3);
    assert!(!text.contains("MARKER"), "{text}");
    assert!(
        text.contains("refused: Authorization: [removed], try again"),
        "{text}"
    );
}

#[test]
fn finds_secrets_wherever_they_are() {
    assert_eq!(redact("nothing to hide: é"), "nothing to hide: é");
    assert_eq!(redact(TOKEN), "[removed]");
    assert_eq!(redact("é lip_a\u{e9} LIP_b."), "é [removed]é [removed]");
    assert_eq!(
        redact("Bearer lio_x\" and lip_"),
        "[removed]\" and [removed]"
    );
}

#[test]
fn has_the_apps_own_news_and_the_problems_of_others() {
    let folder = tempfile::tempdir().unwrap();
    with_default(to(LogFile::open(folder.path(), 10_000).unwrap()), || {
        info!(target: "chesson_jobs::runner", id = 7, "started");
        debug!(target: "chesson_jobs", "a detail");
        info!(target: "tao", "chatter");
        warn!(target: "tao", "a problem");
    });
    let text = all_of(folder.path()).concat();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(
        lines[0].ends_with("INFO chesson_jobs::runner: started id=7"),
        "{text}"
    );
    assert!(lines[1].ends_with("WARN tao: a problem"), "{text}");
}
