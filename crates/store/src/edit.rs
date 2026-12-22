//! What the player changes in the library: deleting games, and leaving them out of statistics.

use rusqlite::{Transaction, params};

use crate::{Store, StoreError, identity::Identity};

/// How many seconds a deleted game is kept at least. The app offers to bring it back for 10 seconds (FR-APP-14), but
/// the offer stays longer while the pointer rests on it or the computer sleeps.
const KEPT_SECONDS: i64 = 60;

impl Store {
    /// Deletes a game. [`Store::restore_game`] brings it back until [`Store::purge_deleted`] removes it for good.
    /// Returns whether there was such a game.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn delete_game(&mut self, id: i64) -> Result<bool, StoreError> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE games SET deleted_at = unixepoch() WHERE id = ?1 AND deleted_at IS NULL",
            [id],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO deleted_site_ids
             SELECT site_id FROM games WHERE id = ?1 AND site_id IS NOT NULL",
            [id],
        )?;
        tx.commit()?;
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

    /// Removes for good the games that were deleted more than a minute ago. For when the app starts, because until it
    /// closes it may still offer to bring one back.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn purge_deleted(&mut self) -> Result<(), StoreError> {
        // Deleting waits for other connections that write, even if there is nothing to delete.
        let any = self
            .conn
            .prepare("SELECT 1 FROM games WHERE deleted_at < unixepoch() - ?1")?
            .exists([KEPT_SECONDS])?;
        if any {
            self.conn.execute(
                "DELETE FROM games WHERE deleted_at < unixepoch() - ?1",
                [KEPT_SECONDS],
            )?;
        }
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

/// Removes for good the copies of a game that were deleted a while ago, so that importing it again starts afresh.
pub(crate) fn forget_same(tx: &Transaction<'_>, game: &Identity) -> Result<(), StoreError> {
    // Few games are deleted, but many can have the same content.
    tx.prepare_cached(
        "DELETE FROM games INDEXED BY games_deleted_at
         WHERE deleted_at < unixepoch() - ?1 AND (site_id = ?2 OR content_key = ?3)",
    )?
    .execute(params![KEPT_SECONDS, game.site_id, game.content_key])?;
    Ok(())
}

/// Whether a stored game is deleted and can still be brought back.
pub(crate) fn is_deleted(tx: &Transaction<'_>, id: i64) -> Result<bool, StoreError> {
    Ok(tx
        .prepare_cached("SELECT 1 FROM games WHERE id = ?1 AND deleted_at IS NOT NULL")?
        .exists([id])?)
}

/// Undoes the deletion of a game, if it was deleted.
pub(crate) fn restore(tx: &Transaction<'_>, id: i64) -> Result<bool, StoreError> {
    let changed = tx
        .prepare_cached(
            "UPDATE games SET deleted_at = NULL WHERE id = ?1 AND deleted_at IS NOT NULL",
        )?
        .execute([id])?;
    tx.prepare_cached(
        "DELETE FROM deleted_site_ids WHERE site_id = (SELECT site_id FROM games WHERE id = ?1)",
    )?
    .execute([id])?;
    Ok(changed > 0)
}

/// Whether the player deleted the game with this id at a site, a moment ago or earlier.
pub(crate) fn was_deleted(tx: &Transaction<'_>, site_id: &str) -> Result<bool, StoreError> {
    Ok(tx
        .prepare_cached("SELECT 1 FROM deleted_site_ids WHERE site_id = ?1")?
        .exists([site_id])?)
}

/// The player imports a game by hand that they once deleted.
pub(crate) fn want_again(tx: &Transaction<'_>, site_id: &str) -> Result<(), StoreError> {
    tx.prepare_cached("DELETE FROM deleted_site_ids WHERE site_id = ?1")?
        .execute([site_id])?;
    Ok(())
}

#[cfg(test)]
mod tests;
