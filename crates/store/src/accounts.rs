//! The player's accounts at chess sites. `chesson-online` fetches their games and decides what is in
//! [`Account::filters`] and [`Account::progress`].

use rusqlite::{OptionalExtension, Row, params};

use crate::{Store, StoreError, identity::plain_name, names};

/// A name at a chess site whose games are fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Its row id.
    pub id: i64,
    /// The site, by the name that its games have as their source.
    pub site: String,
    /// The player's name there, as the site writes it.
    pub name: String,
    /// JSON that says which games to fetch.
    pub filters: String,
    /// JSON that says what was fetched.
    pub progress: String,
    /// Unix time when the last complete sync ended.
    pub synced_at: Option<i64>,
}

impl Account {
    /// Whether nothing was fetched yet with these filters.
    pub fn is_unread(&self) -> bool {
        self.progress == "{}"
    }

    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            site: row.get(1)?,
            name: row.get(2)?,
            filters: row.get(3)?,
            progress: row.get(4)?,
            synced_at: row.get(5)?,
        })
    }
}

impl Store {
    /// The accounts, in the order they were added.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        let mut rows = self.conn.prepare_cached(
            "SELECT id, site, name, filters, progress, synced_at FROM accounts ORDER BY id",
        )?;
        Ok(rows
            .query_map([], Account::from_row)?
            .collect::<Result<_, _>>()?)
    }

    /// The account with this id.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn account(&self, id: i64) -> Result<Option<Account>, StoreError> {
        let mut rows = self.conn.prepare_cached(
            "SELECT id, site, name, filters, progress, synced_at FROM accounts WHERE id = ?1",
        )?;
        Ok(rows.query_row([id], Account::from_row).optional()?)
    }

    /// Adds an account, whose name is one of the player's from then on (FR-IMP-10). Returns its id, or `None` if it is
    /// there already, which stays as it is.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn add_account(
        &mut self,
        site: &str,
        name: &str,
        filters: &str,
    ) -> Result<Option<i64>, StoreError> {
        let id = self.conn.query_row(
            "INSERT INTO accounts (site, plain, name, filters) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (site, plain) DO NOTHING RETURNING id",
            params![site, plain_name(name), name, filters],
            |row| row.get(0),
        );
        Ok(id.optional()?)
    }

    /// Removes an account. Its games stay in the library, so its name is marked as the player's.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn remove_account(&mut self, id: i64) -> Result<(), StoreError> {
        let Some(account) = self.account(id)? else {
            return Ok(());
        };
        let tx = self.conn.transaction()?;
        names::mark(&tx, &account.name)?;
        tx.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
        Ok(tx.commit()?)
    }

    /// Changes an account's name, or which of its games are fetched. If anything is different, what was fetched is
    /// forgotten, since there may be games now that were left out before. Games under the old name stay, so it is
    /// marked as the player's. Returns whether the account is there, and no other one has this name.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn change_account(
        &mut self,
        id: i64,
        name: &str,
        filters: &str,
    ) -> Result<bool, StoreError> {
        let Some(before) = self.account(id)? else {
            return Ok(false);
        };
        let plain = plain_name(name);
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE OR IGNORE accounts SET
                 progress = iif(name = ?2 AND filters = ?4, progress, '{}'),
                 synced_at = iif(name = ?2 AND filters = ?4, synced_at, NULL),
                 name = ?2, plain = ?3, filters = ?4
             WHERE id = ?1",
            params![id, name, plain, filters],
        )?;
        if changed > 0 && plain_name(&before.name) != plain {
            names::mark(&tx, &before.name)?;
        }
        tx.commit()?;
        Ok(changed > 0)
    }

    /// Remembers what was fetched of an account. Returns whether that still matters: not if the account was removed or
    /// has another name or other filters than the ones it was read with.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn set_account_progress(
        &mut self,
        account: &Account,
        progress: &str,
    ) -> Result<bool, StoreError> {
        let changed = self
            .conn
            .prepare_cached(
                "UPDATE accounts SET progress = ?4 WHERE id = ?1 AND name = ?2 AND filters = ?3",
            )?
            .execute(params![account.id, account.name, account.filters, progress])?;
        Ok(changed > 0)
    }

    /// Remembers when all games of an account were last fetched, in Unix time. Returns the same as
    /// [`Store::set_account_progress`].
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn set_account_synced(&mut self, account: &Account, at: i64) -> Result<bool, StoreError> {
        let changed = self.conn.execute(
            "UPDATE accounts SET synced_at = ?4 WHERE id = ?1 AND name = ?2 AND filters = ?3",
            params![account.id, account.name, account.filters, at],
        )?;
        Ok(changed > 0)
    }
}

#[cfg(test)]
mod tests;
