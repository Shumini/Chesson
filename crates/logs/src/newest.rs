//! The end of the log, for a report of a problem (FR-APP-13).

use std::{
    fs::File,
    io::{self, Read as _, Seek as _, SeekFrom},
    path::Path,
};

use crate::file::{FILES, path};

/// Lines of one of the log's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    /// The name of the file.
    pub name: String,
    /// The lines. Secrets were taken out when they were written.
    pub text: String,
}

/// The newest whole lines of the log in this folder, at most `limit` bytes of them. The newest file comes first.
///
/// # Errors
/// Fails if a file that is there can't be read.
pub fn newest(folder: &Path, limit: u64) -> io::Result<Vec<Excerpt>> {
    let mut left = limit;
    let mut found = Vec::new();
    for number in 0..FILES {
        let path = path(folder, number);
        let mut file = match File::open(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            file => file?,
        };
        let size = file.metadata()?.len();
        let start = size.saturating_sub(left);
        // With the byte before, which tells whether a line begins there.
        file.seek(SeekFrom::Start(start.saturating_sub(1)))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let mut lines = &bytes[..];
        if start > 0 {
            let end = lines.iter().position(|byte| *byte == b'\n');
            lines = end.map_or(&[], |end| &lines[end + 1..]);
        }
        if !lines.is_empty() {
            let name = path.file_name().unwrap_or_default();
            found.push(Excerpt {
                name: name.to_string_lossy().into_owned(),
                text: String::from_utf8_lossy(lines).into_owned(),
            });
        }
        if start > 0 {
            break;
        }
        left -= size;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn texts(folder: &Path, limit: u64) -> Vec<(String, String)> {
        let found = newest(folder, limit).unwrap().into_iter();
        found.map(|excerpt| (excerpt.name, excerpt.text)).collect()
    }

    // Verifies: FR-APP-13
    #[test]
    fn a_report_has_the_newest_lines_first() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(texts(folder.path(), 100), []);
        fs::write(folder.path().join("chesson.log"), "five\nsix\n").unwrap();
        fs::write(folder.path().join("chesson.1.log"), "three\nfour\n").unwrap();
        fs::write(folder.path().join("chesson.2.log"), "one\ntwo\n").unwrap();
        let expected = |files: &[(&str, &str)]| -> Vec<(String, String)> {
            let files = files.iter();
            files
                .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
                .collect()
        };
        let newest = ("chesson.log", "five\nsix\n");
        let all = [
            newest,
            ("chesson.1.log", "three\nfour\n"),
            ("chesson.2.log", "one\ntwo\n"),
        ];
        assert_eq!(texts(folder.path(), 100), expected(&all));
        // Only whole lines, and nothing older than what doesn't fit.
        for limit in 14..20 {
            let some = [newest, ("chesson.1.log", "four\n")];
            assert_eq!(texts(folder.path(), limit), expected(&some), "{limit}");
        }
        assert_eq!(
            texts(folder.path(), 4),
            expected(&[("chesson.log", "six\n")])
        );
    }
}
