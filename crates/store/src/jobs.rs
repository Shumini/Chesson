//! Jobs that aren't finished. `chesson-jobs` runs them and decides what is in the JSON.

use rusqlite::params;

use crate::{Store, StoreError};

/// A job as it was last saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedJob {
    /// Its row id. No later job gets the same one.
    pub id: i64,
    /// JSON that says what to do.
    pub task: String,
    /// JSON that says whether it waits, is paused or has failed.
    pub state: String,
    /// JSON that says what was done so far.
    pub report: String,
}

impl Store {
    /// The saved jobs, in the order they were added.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn saved_jobs(&self) -> Result<Vec<SavedJob>, StoreError> {
        let mut rows = self
            .conn
            .prepare("SELECT id, task, state, report FROM jobs ORDER BY id")?;
        Ok(rows
            .query_map([], |row| {
                Ok(SavedJob {
                    id: row.get(0)?,
                    task: row.get(1)?,
                    state: row.get(2)?,
                    report: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    /// Saves a new job and returns its id.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn add_job(&mut self, task: &str, state: &str, report: &str) -> Result<i64, StoreError> {
        Ok(self.conn.query_row(
            "INSERT INTO jobs (task, state, report) VALUES (?1, ?2, ?3) RETURNING id",
            [task, state, report],
            |row| row.get(0),
        )?)
    }

    /// Saves how far a job has come. Returns whether it was there.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn update_job(&mut self, id: i64, state: &str, report: &str) -> Result<bool, StoreError> {
        let changed = self
            .conn
            .prepare_cached("UPDATE jobs SET state = ?2, report = ?3 WHERE id = ?1")?
            .execute(params![id, state, report])?;
        Ok(changed > 0)
    }

    /// Saves a job again that was removed.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn restore_job(&mut self, job: &SavedJob) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO jobs (id, task, state, report) VALUES (?1, ?2, ?3, ?4)",
            params![job.id, job.task, job.state, job.report],
        )?;
        Ok(())
    }

    /// Forgets a job that has nothing left to do.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn remove_job(&mut self, id: i64) -> Result<(), StoreError> {
        self.conn.execute("DELETE FROM jobs WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: NFR-REL-06
    #[test]
    fn jobs_are_kept_until_they_are_removed() {
        let mut store = Store::open_in_memory().unwrap();
        let first = store.add_job("1", "2", "3").unwrap();
        let second = store.add_job("4", "5", "6").unwrap();
        assert!(store.update_job(first, "7", "8").unwrap());
        store.remove_job(second).unwrap();
        assert!(!store.update_job(second, "9", "9").unwrap());
        let saved = SavedJob {
            id: first,
            task: "1".into(),
            state: "7".into(),
            report: "8".into(),
        };
        assert_eq!(store.saved_jobs().unwrap(), std::slice::from_ref(&saved));
        store.remove_job(first).unwrap();
        store.restore_job(&saved).unwrap();
        assert_eq!(store.saved_jobs().unwrap(), [saved]);
        assert!(store.add_job("4", "5", "6").unwrap() > second);
    }
}
