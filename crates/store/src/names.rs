//! The names the player goes by, so that every game is seen from their side (FR-IMP-10).

use std::collections::HashSet;

use rusqlite::{Connection, named_params, params};

use crate::{Store, StoreError, identity::plain_name};

/// The setting that holds the player's own name.
const PROFILE_NAME: &str = "profile_name";

/// Selects all names of the player as they are compared. `:own` is [`Store::own_name`].
pub(crate) const MINE: &str = "SELECT plain FROM my_names UNION SELECT plain FROM accounts
     UNION SELECT :own WHERE :own IS NOT NULL";

/// The player's names, compared without case and spacing, and with `Last, First` as `First Last`.
#[derive(Debug, Clone, Default)]
pub struct MyNames(HashSet<String>);

impl MyNames {
    /// Whether this is one of the player's names.
    pub fn contains(&self, name: &str) -> bool {
        !self.0.is_empty() && self.0.contains(&plain_name(name))
    }
}

/// The name as it is compared, or `None` for an empty or unknown one, which is nobody's.
fn known(name: &str) -> Option<String> {
    // `?` stands for an unknown player.
    Some(plain_name(name)).filter(|plain| !plain.is_empty() && plain != "?")
}

/// Marks a name as the player's. An empty or unknown name is ignored.
pub(crate) fn mark(conn: &Connection, name: &str) -> rusqlite::Result<()> {
    if let Some(plain) = known(name) {
        conn.execute(
            "INSERT INTO my_names (plain, name) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![plain, name.trim()],
        )?;
    }
    Ok(())
}

impl Store {
    /// The player's own name, as they wrote it (FR-APP-18).
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn profile_name(&self) -> Result<Option<String>, StoreError> {
        let name = self.setting(PROFILE_NAME)?;
        Ok(name.filter(|name| !name.is_empty()))
    }

    /// Changes the player's own name. An empty one removes it.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn set_profile_name(&mut self, name: &str) -> Result<(), StoreError> {
        self.set_setting(PROFILE_NAME, name.trim())
    }

    /// The names marked as the player's, as they are shown, in order. The player's own name and those of their accounts
    /// are theirs without a mark.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn my_names(&self) -> Result<Vec<String>, StoreError> {
        let mut rows = self
            .conn
            .prepare_cached("SELECT name FROM my_names ORDER BY plain")?;
        Ok(rows
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?)
    }

    /// The player's own name as it is compared.
    pub(crate) fn own_name(&self) -> Result<Option<String>, StoreError> {
        Ok(self.profile_name()?.as_deref().and_then(known))
    }

    /// All names of the player, for telling whether a name is one of them: their own, those of their accounts and the
    /// marked ones.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn my_names_set(&self) -> Result<MyNames, StoreError> {
        let own = self.own_name()?;
        let mut rows = self.conn.prepare_cached(MINE)?;
        let names = rows.query_map(named_params! { ":own": own }, |row| row.get(0))?;
        Ok(MyNames(names.collect::<Result<_, _>>()?))
    }

    /// Marks a name as the player's, or no longer. An empty or unknown name is ignored. The player's own name and those
    /// of their accounts stay theirs without the mark.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn mark_my_name(&mut self, name: &str, mine: bool) -> Result<(), StoreError> {
        if mine {
            mark(&self.conn, name)?;
        } else {
            self.conn
                .execute("DELETE FROM my_names WHERE plain = ?1", [plain_name(name)])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
