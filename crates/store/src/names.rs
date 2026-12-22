//! The names the player goes by, so that every game is seen from their side (FR-IMP-10).

use std::collections::HashSet;

use rusqlite::params;

use crate::{Store, StoreError, identity::plain_name};

/// The player's names, compared without case and spacing, and with `Last, First` as `First Last`.
#[derive(Debug, Clone, Default)]
pub struct MyNames(HashSet<String>);

impl MyNames {
    /// Whether this is one of the player's names.
    pub fn contains(&self, name: &str) -> bool {
        !self.0.is_empty() && self.0.contains(&plain_name(name))
    }
}

impl Store {
    /// The names marked as the player's, as they are shown, in order.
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

    /// The names marked as the player's, for telling whether a name is one of them.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn my_names_set(&self) -> Result<MyNames, StoreError> {
        let mut rows = self.conn.prepare_cached("SELECT plain FROM my_names")?;
        let names = rows.query_map([], |row| row.get(0))?;
        Ok(MyNames(names.collect::<Result<_, _>>()?))
    }

    /// Marks a name as the player's, or no longer. An empty or unknown name is ignored.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn mark_my_name(&mut self, name: &str, mine: bool) -> Result<(), StoreError> {
        let name = name.trim();
        let plain = plain_name(name);
        // `?` stands for an unknown player.
        if plain.is_empty() || plain == "?" {
            return Ok(());
        }
        if mine {
            self.conn.execute(
                "INSERT INTO my_names (plain, name) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
                params![plain, name],
            )?;
        } else {
            self.conn
                .execute("DELETE FROM my_names WHERE plain = ?1", [plain])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
