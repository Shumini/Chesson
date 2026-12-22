//! What the player changes in the library: deleting games, and leaving them out of statistics.

use rusqlite::{Transaction, params};

use crate::{Store, StoreError};

/// How many seconds a deleted game can be brought back. The app offers that for 10 seconds (FR-APP-14). The rest is
/// a margin for a machine that sleeps or stalls.
const KEPT_SECONDS: i64 = 60;

impl Store {
    /// Deletes a game. [`Store::restore_game`] brings it back for a short while. Returns whether there was such a game.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn delete_game(&mut self, id: i64) -> Result<bool, StoreError> {
        self.purge_deleted()?;
        let changed = self.conn.execute(
            "UPDATE games SET deleted_at = unixepoch() WHERE id = ?1 AND deleted_at IS NULL",
            [id],
        )?;
        Ok(changed > 0)
    }

    /// Brings a deleted game back, with everything that belongs to it. Returns whether it was still there.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn restore_game(&mut self, id: i64) -> Result<bool, StoreError> {
        let tx = self.conn.transaction()?;
        let restored = restore(&tx, id)?;
        tx.commit()?;
        Ok(restored)
    }

    /// Removes for good the games that were deleted too long ago to be brought back.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn purge_deleted(&mut self) -> Result<(), StoreError> {
        self.conn.execute(
            "DELETE FROM games WHERE deleted_at < unixepoch() - ?1",
            [KEPT_SECONDS],
        )?;
        Ok(())
    }

    /// Leaves a game out of statistics, or counts it again (FR-DB-06). It stays in the library. Returns whether there
    /// was such a game.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn exclude_game(&mut self, id: i64, excluded: bool) -> Result<bool, StoreError> {
        let changed = self.conn.execute(
            "UPDATE games SET excluded = ?2 WHERE id = ?1 AND deleted_at IS NULL",
            params![id, excluded],
        )?;
        Ok(changed > 0)
    }
}

/// Undoes the deletion of a game, if it was deleted.
pub(crate) fn restore(tx: &Transaction<'_>, id: i64) -> Result<bool, StoreError> {
    let changed = tx
        .prepare_cached(
            "UPDATE games SET deleted_at = NULL WHERE id = ?1 AND deleted_at IS NOT NULL",
        )?
        .execute([id])?;
    Ok(changed > 0)
}

#[cfg(test)]
mod tests;
