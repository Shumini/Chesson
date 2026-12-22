//! Finds the PGN files in what the player dropped or picked.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use crate::{Cancel, Unreadable};

/// The files that [`find_pgn_files`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// PGN files, each once, sorted by name within a folder.
    pub files: Vec<PathBuf>,
    /// Files and folders that could not be opened.
    pub unreadable: Vec<Unreadable>,
}

/// Files named in `paths` are taken as they are. Folders are searched, with the folders in them, for files that end in
/// `.pgn`. Links to folders inside a folder are not followed, because they can lead in circles. When
/// cancelled, it returns what it found so far.
pub fn find_pgn_files(paths: &[PathBuf], cancel: &Cancel) -> Found {
    let mut found = Found::default();
    let mut seen = HashSet::new();
    // The next one to look at is last.
    let mut waiting: Vec<PathBuf> = paths.iter().rev().cloned().collect();
    while let Some(path) = waiting.pop()
        && !cancel.is_cancelled()
    {
        match look_at(&path) {
            Ok(Kind::Folder(entries)) => {
                for entry in entries.into_iter().rev() {
                    match entry {
                        Ok(entry) => waiting.push(entry),
                        Err(e) => found.unreadable.push(unreadable(&path, &e)),
                    }
                }
            }
            Ok(Kind::File(real_path)) => {
                if seen.insert(real_path) {
                    found.files.push(path);
                }
            }
            Err(e) => found.unreadable.push(unreadable(&path, &e)),
        }
    }
    found
}

fn unreadable(path: &Path, reason: &io::Error) -> Unreadable {
    Unreadable {
        path: path.to_owned(),
        reason: reason.to_string(),
    }
}

enum Kind {
    /// The PGN files and the folders in it, sorted by name, and what went wrong with single entries.
    Folder(Vec<io::Result<PathBuf>>),
    /// Its path without links, by which the same file is recognised.
    File(PathBuf),
}

fn look_at(path: &Path) -> io::Result<Kind> {
    if !fs::metadata(path)?.is_dir() {
        return Ok(Kind::File(path.canonicalize()?));
    }
    let mut entries: Vec<_> = fs::read_dir(path)?
        .filter_map(|entry| entry.and_then(|entry| wanted(&entry)).transpose())
        .collect();
    entries.sort_by(|a, b| a.as_ref().ok().cmp(&b.as_ref().ok()));
    Ok(Kind::Folder(entries))
}

/// The path of the entry if it is a folder or a PGN file.
fn wanted(entry: &fs::DirEntry) -> io::Result<Option<PathBuf>> {
    let path = entry.path();
    let is_pgn = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pgn"));
    // For a link this is the link itself, so a linked folder counts as neither.
    let is_folder = entry.file_type()?.is_dir();
    Ok((is_folder || (is_pgn && !path.is_dir())).then_some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-IMP-06
    #[test]
    fn folders_are_searched_and_files_taken_as_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        fs::create_dir_all(at("games/2026/old.pgn")).unwrap();
        for name in [
            "games/b.PGN",
            "games/a.pgn",
            "games/notes.txt",
            "games/2026/c.pgn",
            "mine.txt",
        ] {
            fs::write(at(name), "").unwrap();
        }
        let found = find_pgn_files(
            &[
                at("mine.txt"),
                at("games"),
                at("games/a.pgn"),
                at("gone.pgn"),
            ],
            &Cancel::default(),
        );
        assert_eq!(
            found.files,
            [
                at("mine.txt"),
                at("games/2026/c.pgn"),
                at("games/a.pgn"),
                at("games/b.PGN")
            ]
        );
        assert_eq!(found.unreadable.len(), 1);
        assert_eq!(found.unreadable[0].path, at("gone.pgn"));
    }

    #[cfg(unix)]
    #[test]
    fn links_in_a_circle_are_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.pgn");
        fs::write(&file, "").unwrap();
        std::os::unix::fs::symlink(dir.path(), dir.path().join("loop")).unwrap();
        std::os::unix::fs::symlink(dir.path(), dir.path().join("loop.pgn")).unwrap();
        let found = find_pgn_files(&[dir.path().to_owned()], &Cancel::default());
        assert_eq!(
            found,
            Found {
                files: vec![file],
                unreadable: vec![]
            }
        );
    }
}
