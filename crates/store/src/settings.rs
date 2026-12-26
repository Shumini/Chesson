//! Small settings that Rust needs, one value per name.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Store, StoreError};

impl Store {
    /// The setting with this name, if it was ever set.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn setting(&self, name: &str) -> Result<Option<String>, StoreError> {
        setting(&self.conn, name)
    }

    /// Remembers a setting.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn set_setting(&mut self, name: &str, value: &str) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO kv (key, value) VALUES (?1, ?2)",
            params![name, value],
        )?;
        Ok(())
    }
}

pub(crate) fn setting(conn: &Connection, name: &str) -> Result<Option<String>, StoreError> {
    let mut rows = conn.prepare_cached("SELECT value FROM kv WHERE key = ?1")?;
    Ok(rows.query_row([name], |row| row.get(0)).optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_remembered() {
        let mut store = Store::open_in_memory().unwrap();
        assert_eq!(store.setting("a").unwrap(), None);
        store.set_setting("a", "1").unwrap();
        store.set_setting("a", "2").unwrap();
        assert_eq!(store.setting("a").unwrap().as_deref(), Some("2"));
    }
}
