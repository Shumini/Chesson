//! What a new player answers before their first plan (FR-APP-02). They can skip every question.

use chesson_training::{plan::Settings, rating::Strength};

use crate::{Store, StoreError};

/// Is there once the player has been through the questions.
const DONE: &str = "first_start_done";
/// The puzzle rating that a new player begins with, if they said how strong they are.
pub(crate) const FIRST_RATING: &str = "puzzle_first_rating";

impl Store {
    /// Whether the player still has to be asked.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn needs_first_start(&self) -> Result<bool, StoreError> {
        Ok(self.setting(DONE)?.is_none())
    }

    /// Keeps the answers, and asks no more. Without an answer, everything stays as it is for a player that nothing is
    /// known about.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn finish_first_start(
        &mut self,
        strength: Option<Strength>,
        settings: Option<Settings>,
    ) -> Result<(), StoreError> {
        if let Some(strength) = strength {
            self.set_setting(FIRST_RATING, &strength.points().to_string())?;
        }
        if let Some(settings) = settings {
            self.set_plan_settings(settings)?;
        }
        // Last, so that they are asked again if something before it didn't work.
        self.set_setting(DONE, "1")
    }
}

#[cfg(test)]
mod tests {
    use chesson_training::rating::Rating;

    use super::*;

    fn rating(store: &Store) -> Rating {
        store.puzzle_rating().unwrap()
    }

    // Verifies: FR-APP-02
    #[test]
    fn the_answers_are_kept_and_asked_for_once() {
        let mut store = Store::open_in_memory().unwrap();
        assert!(store.needs_first_start().unwrap());
        let settings = Settings::new(45, 3).unwrap();
        store
            .finish_first_start(Some(Strength::Below2000), Some(settings))
            .unwrap();
        assert!(!store.needs_first_start().unwrap());
        assert_eq!(store.plan_settings().unwrap(), settings);
        assert_eq!(rating(&store), Rating::starting_at(1800.0).unwrap());
    }

    // Verifies: FR-APP-02
    #[test]
    fn who_skips_everything_starts_in_the_middle() {
        let mut store = Store::open_in_memory().unwrap();
        store.finish_first_start(None, None).unwrap();
        assert!(!store.needs_first_start().unwrap());
        assert_eq!(store.plan_settings().unwrap(), Settings::default());
        assert_eq!(rating(&store), Rating::default());
        // Whatever is there by accident is no rating.
        for text in ["many", "1e9"] {
            store.set_setting(FIRST_RATING, text).unwrap();
            assert_eq!(rating(&store), Rating::default());
        }
    }
}
