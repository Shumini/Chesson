//! Small settings, one value per name: those that Rust needs, and the choices of the page.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Store, StoreError};

/// Comes before the names of the page's choices, so that they are apart from the settings that Rust needs.
const PAGE: &str = "page.";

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

    /// The choices that only the page needs, such as the board's colours, with their names. What a value means is up to
    /// the page.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn page_choices(&self) -> Result<Vec<(String, String)>, StoreError> {
        let mut rows = self.conn.prepare_cached(
            "SELECT substr(key, length(?1) + 1), value FROM kv WHERE substr(key, 1, length(?1)) = ?1
             ORDER BY key",
        )?;
        let choices = rows.query_map([PAGE], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(choices.collect::<Result<_, _>>()?)
    }

    /// Remembers a choice of the page.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn set_page_choice(&mut self, name: &str, value: &str) -> Result<(), StoreError> {
        self.set_setting(&format!("{PAGE}{name}"), value)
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

    // Verifies: FR-DAT-09
    #[test]
    fn the_choices_of_the_page_are_apart_from_the_settings_of_rust() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_setting("board", "of Rust").unwrap();
        store.set_page_choice("board", "maple").unwrap();
        store.set_page_choice("theme", "dark").unwrap();
        store.set_page_choice("theme", "light").unwrap();
        let choices = [("board", "maple"), ("theme", "light")];
        assert_eq!(
            store.page_choices().unwrap(),
            choices.map(|(name, value)| (name.to_owned(), value.to_owned()))
        );
        assert_eq!(store.setting("board").unwrap().as_deref(), Some("of Rust"));
    }
}
