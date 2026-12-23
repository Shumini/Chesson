//! Takes tokens and keys out of what is written. The app doesn't log any on purpose. This is for the reason of an
//! error, or a crash, that has one in it.

use std::{
    borrow::Cow,
    io::{self, Write},
};

/// What the secrets that the app may know begin with: Lichess's tokens and any in an `Authorization` header.
const MARKS: [&str; 3] = ["lip_", "lio_", "bearer "];
const INSTEAD: &str = "[removed]";

/// Writes to `W` without secrets. Each call of `write` must have whole lines.
#[derive(Debug)]
pub(crate) struct Redacted<W>(pub(crate) W);

impl<W: Write> Write for Redacted<W> {
    fn write(&mut self, lines: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(lines);
        self.0.write_all(redact(&text).as_bytes())?;
        Ok(lines.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// The text with every secret replaced.
pub(crate) fn redact(text: &str) -> Cow<'_, str> {
    // The same length as the text, because only ASCII letters change.
    let lower = text.to_ascii_lowercase();
    let mut result = String::new();
    let mut kept = 0;
    while let Some((start, mark)) = MARKS
        .iter()
        .filter_map(|mark| Some((kept + lower[kept..].find(mark)?, *mark)))
        .min()
    {
        let secret = start + mark.len();
        let length = text[secret..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || "_-.~+/=".contains(c)))
            .unwrap_or(text.len() - secret);
        result.push_str(&text[kept..start]);
        result.push_str(INSTEAD);
        kept = secret + length;
    }
    if kept == 0 {
        return Cow::Borrowed(text);
    }
    result.push_str(&text[kept..]);
    Cow::Owned(result)
}
