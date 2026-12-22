//! Opens what games are read from.

use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read},
};

use crate::{Cancel, Source};

/// Reads a source until it ends or the import is cancelled, so that a cancel also stops the reading of a huge file
/// without games in it.
pub(crate) struct SourceReader<'a> {
    inner: Box<dyn BufRead + 'a>,
    cancel: &'a Cancel,
}

impl<'a> SourceReader<'a> {
    pub(crate) fn open(source: &'a Source, cancel: &'a Cancel) -> io::Result<Self> {
        let inner: Box<dyn BufRead> = match source {
            Source::File(path) => Box::new(BufReader::with_capacity(64 * 1024, File::open(path)?)),
            Source::Text(text) => Box::new(BufReader::new(text.as_bytes())),
        };
        Ok(Self { inner, cancel })
    }
}

impl BufRead for SourceReader<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.cancel.is_cancelled() {
            // Not `Interrupted`, which readers take as a request to try again.
            return Err(io::Error::other("cancelled"));
        }
        self.inner.fill_buf()
    }

    fn consume(&mut self, amount: usize) {
        self.inner.consume(amount);
    }
}

impl Read for SourceReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.fill_buf()?.read(buf)?;
        self.consume(read);
        Ok(read)
    }
}
