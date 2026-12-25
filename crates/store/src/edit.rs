//! What the player changes in the library: deleting games, and leaving them out of statistics.

use rusqlite::{Transaction, params};

use crate::{Store, StoreError, identity::Identity, last_review};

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
        if changed > 0 {
            tx.execute(
                "INSERT INTO deleted_games (content_key, site_id, started_at)
                 SELECT content_key, site_id, started_at FROM games WHERE id = ?1",
                [id],
            )?;
        }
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
            let tx = self.conn.transaction()?;
            tx.execute(
                "DELETE FROM games WHERE deleted_at < unixepoch() - ?1",
                [KEPT_SECONDS],
            )?;
            last_review::forget_removed(&tx)?;
            tx.commit()?;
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
    let removed = tx
        .prepare_cached(
            "DELETE FROM games INDEXED BY games_deleted_at
             WHERE deleted_at < unixepoch() - ?1 AND (site_id = ?2 OR content_key = ?3)",
        )?
        .execute(params![KEPT_SECONDS, game.site_id, game.content_key])?;
    if removed > 0 {
        last_review::forget_removed(tx)?;
    }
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
    if changed > 0 {
        tx.prepare_cached(
            "DELETE FROM deleted_games WHERE rowid IN
             (SELECT d.rowid FROM deleted_games d JOIN games g ON d.content_key = g.content_key
              WHERE g.id = ?1 AND d.site_id IS g.site_id)",
        )?
        .execute([id])?;
    }
    Ok(changed > 0)
}

/// Which rows of `deleted_games` are this game, by the same rules as for games that are there.
const SAME_DELETED: &str = "site_id = ?1 OR (content_key = ?2 AND (site_id IS NULL OR ?1 IS NULL)
     AND (started_at IS NULL OR ?3 IS NULL OR started_at = ?3))";

/// Whether the player deleted this game, a moment ago or earlier.
pub(crate) fn was_deleted(tx: &Transaction<'_>, game: &Identity) -> Result<bool, StoreError> {
    let sql = format!("SELECT 1 FROM deleted_games WHERE {SAME_DELETED}");
    Ok(tx
        .prepare_cached(&sql)?
        .exists(params![game.site_id, game.content_key, game.started_at])?)
}

/// The player imports a game by hand, so it is no longer deleted.
pub(crate) fn want_again(tx: &Transaction<'_>, game: &Identity) -> Result<(), StoreError> {
    let sql = format!("DELETE FROM deleted_games WHERE {SAME_DELETED}");
    tx.prepare_cached(&sql)?
        .execute(params![game.site_id, game.content_key, game.started_at])?;
    Ok(())
}

#[cfg(test)]
mod tests;
