//! Finds the PGN files in what the player dropped or picked.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use crate::Unreadable;

/// The files that [`find_pgn_files`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// PGN files, each once, sorted by name within a folder.
    pub files: Vec<PathBuf>,
    /// Files and folders that could not be opened.
    pub unreadable: Vec<Unreadable>,
}

/// Files named in `paths` are taken as they are. Folders are searched, with the folders in them, for files that end in
/// `.pgn`. Links to folders inside a folder are not followed, because they can lead in circles.
pub fn find_pgn_files(paths: &[PathBuf]) -> Found {
    let mut found = Found::default();
    let mut seen = HashSet::new();
    // The next one to look at is last.
    let mut waiting: Vec<PathBuf> = paths.iter().rev().cloned().collect();
    while let Some(path) = waiting.pop() {
        match look_at(&path) {
            Ok(Kind::Folder(entries)) => waiting.extend(entries.into_iter().rev()),
            Ok(Kind::File(real_path)) => {
                if seen.insert(real_path) {
                    found.files.push(path);
                }
            }
            Err(e) => found.unreadable.push(Unreadable {
                path,
                reason: e.to_string(),
            }),
        }
    }
    found
}

enum Kind {
    /// The PGN files and the folders in it, sorted by name.
    Folder(Vec<PathBuf>),
    /// Its path without links, by which the same file is recognised.
    File(PathBuf),
}

fn look_at(path: &Path) -> io::Result<Kind> {
    if !fs::metadata(path)?.is_dir() {
        return Ok(Kind::File(path.canonicalize()?));
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        let is_pgn = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("pgn"));
        // For a link this is the link itself, so a linked folder counts as neither.
        let is_folder = entry.file_type()?.is_dir();
        if is_folder || (is_pgn && !path.is_dir()) {
            entries.push(path);
        }
    }
    entries.sort();
    Ok(Kind::Folder(entries))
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
        let found = find_pgn_files(&[
            at("mine.txt"),
            at("games"),
            at("games/a.pgn"),
            at("gone.pgn"),
        ]);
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
        let found = find_pgn_files(&[dir.path().to_owned()]);
        assert_eq!(
            found,
            Found {
                files: vec![file],
                unreadable: vec![]
            }
        );
    }
}
