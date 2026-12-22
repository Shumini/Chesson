//! Which of an account's games the player wants (FR-IMP-05).

use chesson_core::Speed;
use serde::{Deserialize, Serialize};
use time::Date;

/// The games to fetch. By default all of them, except chess variants, which are never fetched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Filters {
    /// Only games of these speeds. Empty for all.
    pub speeds: Vec<Speed>,
    /// Only rated or only casual games.
    pub rated: Option<bool>,
    /// Only games from this day on, in UTC.
    pub from: Option<Date>,
    /// Only games up to and including this day.
    pub to: Option<Date>,
}

/// What a site says about a game, as far as filters ask for it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Facts {
    pub(crate) speed: Option<Speed>,
    pub(crate) rated: Option<bool>,
    pub(crate) day: Option<Date>,
}

impl Filters {
    /// As the library keeps them.
    pub(crate) fn to_json(&self) -> String {
        // Lists, dates and flags can always be written as JSON.
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The filters of an account. Those that can't be read filter nothing.
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json).unwrap_or_default()
    }

    /// Whether to fetch this game. One that the site doesn't say enough about is left out.
    pub(crate) fn allow(&self, game: &Facts) -> bool {
        let speed = self.speeds.is_empty() || game.speed.is_some_and(|s| self.speeds.contains(&s));
        let rated = self.rated.is_none() || self.rated == game.rated;
        let from = self
            .from
            .is_none_or(|from| game.day.is_some_and(|day| day >= from));
        let to = self
            .to
            .is_none_or(|to| game.day.is_some_and(|day| day <= to));
        speed && rated && from && to
    }
}

#[cfg(test)]
mod tests {
    use time::Month;

    use super::*;

    fn day(day: u8) -> Date {
        Date::from_calendar_date(2026, Month::December, day).unwrap()
    }

    // Verifies: FR-IMP-05
    #[test]
    fn each_filter_leaves_out_other_games() {
        let game = Facts {
            speed: Some(Speed::Rapid),
            rated: Some(true),
            day: Some(day(10)),
        };
        let all = Filters::default();
        assert!(all.allow(&game));
        assert!(all.allow(&Facts::default()));
        for (filters, allowed) in [
            (
                Filters {
                    speeds: vec![Speed::Rapid, Speed::Daily],
                    ..all.clone()
                },
                true,
            ),
            (
                Filters {
                    speeds: vec![Speed::Blitz],
                    ..all.clone()
                },
                false,
            ),
            (
                Filters {
                    rated: Some(false),
                    ..all.clone()
                },
                false,
            ),
            (
                Filters {
                    from: Some(day(10)),
                    to: Some(day(10)),
                    ..all.clone()
                },
                true,
            ),
            (
                Filters {
                    from: Some(day(11)),
                    ..all.clone()
                },
                false,
            ),
            (
                Filters {
                    to: Some(day(9)),
                    ..all.clone()
                },
                false,
            ),
        ] {
            assert_eq!(filters.allow(&game), allowed, "{filters:?}");
            assert!(!filters.allow(&Facts::default()), "{filters:?}");
            assert_eq!(Filters::from_json(&filters.to_json()), filters);
        }
    }

    #[test]
    fn days_are_kept_as_people_write_them() {
        let filters = Filters {
            from: Some(day(1)),
            ..Filters::default()
        };
        assert!(filters.to_json().contains("\"2026-12-01\""));
    }
}
