//! The files: `chesson.log`, and `chesson.1.log` to `chesson.4.log` with what came before it.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

/// How big a file gets, in bytes.
pub(crate) const LIMIT: u64 = 10_000_000;
/// How many files there are.
pub(crate) const FILES: usize = 5;

#[derive(Debug)]
pub(crate) struct LogFile {
    folder: PathBuf,
    file: File,
    size: u64,
    limit: u64,
}

impl LogFile {
    pub(crate) fn open(folder: &Path, limit: u64) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let file = append(folder)?;
        Ok(Self {
            folder: folder.to_owned(),
            size: file.metadata()?.len(),
            file,
            limit,
        })
    }

    /// Begins a new file. The oldest one goes.
    fn rotate(&mut self) -> io::Result<()> {
        // If something else holds the full file, which only happens on Windows, the others stay where they are.
        let full = self.folder.join("chesson.full.log");
        fs::rename(path(&self.folder, 0), &full)?;
        for number in (1..FILES).rev() {
            let before = match number {
                1 => full.clone(),
                number => path(&self.folder, number - 1),
            };
            // There may be fewer files yet. One that is held is replaced by a newer one later.
            let _ = fs::rename(before, path(&self.folder, number));
        }
        self.file = append(&self.folder)?;
        self.size = self.file.metadata()?.len();
        Ok(())
    }
}

impl Write for LogFile {
    /// Writes all of it to one file.
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let length = line.len() as u64;
        if self.size > 0 && self.size + length > self.limit && self.rotate().is_err() {
            // The limit counts more than the old lines. A file that is open for appending can't be emptied on Windows.
            let full = path(&self.folder, 0);
            OpenOptions::new().write(true).truncate(true).open(full)?;
            self.size = 0;
        }
        self.file.write_all(line)?;
        self.size += length;
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn append(folder: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path(folder, 0))
}

/// The current file is number 0, and the oldest has the highest number.
pub(crate) fn path(folder: &Path, number: usize) -> PathBuf {
    folder.join(match number {
        0 => "chesson.log".to_owned(),
        number => format!("chesson.{number}.log"),
    })
}
