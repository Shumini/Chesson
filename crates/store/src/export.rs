//! Writes what is in the library in formats that other programs read (FR-DAT-05): the games as PGN, statistics as CSV and
//! everything as JSON.
//!
//! The library is read as it is at one moment, whatever is written meanwhile.

use std::io::{self, Write};

use chesson_identity::REPOSITORY;
use rusqlite::{ToSql, types::ValueRef};

use crate::{Store, StoreError, backup::file_error};

mod csv;
mod json;
mod pgn;

pub(crate) use pgn::{analysis_key, without_mark};

/// Where JSON exports say what may be in them. The schema is `docs/spec/export-1.schema.json`.
pub(crate) fn schema() -> String {
    let project = REPOSITORY.trim_start_matches("https://github.com/");
    format!("https://raw.githubusercontent.com/{project}/main/docs/spec/export-1.schema.json")
}

impl Store {
    /// Reads rows, and hands each one over. Returns how many there were.
    fn each_row(
        &self,
        sql: &str,
        values: &[(&str, &dyn ToSql)],
        mut row: impl FnMut(&rusqlite::Row<'_>) -> Result<(), StoreError>,
    ) -> Result<u32, StoreError> {
        let mut statement = self.conn.prepare(sql)?;
        let mut rows = statement.query(values)?;
        let mut count = 0;
        while let Some(next) = rows.next()? {
            row(next)?;
            count += 1;
        }
        Ok(count)
    }
}

fn text(value: ValueRef<'_>) -> Result<&str, StoreError> {
    value.as_str().map_err(|e| StoreError::Sql(e.into()))
}

fn write(out: &mut impl Write, bytes: &[u8]) -> Result<(), StoreError> {
    out.write_all(bytes).map_err(file_error)
}

/// What a value that can always be written as JSON gives if it can't after all.
fn not_json(e: serde_json::Error) -> StoreError {
    file_error(io::Error::from(e))
}

#[cfg(test)]
mod tests;
