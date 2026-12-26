//! How long a review takes, before it is made (UF-11).

use std::time::Duration;

use chesson_engine::Spent;
use chesson_store::{Candidate, Effort, OpenReview, Search, Selection, Store, StoreError};

use crate::{
    QUICK,
    method::{CHOICES, DEFAULT_EFFORT, closer_share},
    sheet::RUN,
};

/// The name of the setting. Its value is how many nodes one engine of this computer searches in a second.
const SPEED: &str = "engine_nodes_per_second";
/// What a computer of 2020 does, until the first review has measured this one.
const DEFAULT_SPEED: f64 = 700_000.0;
/// A shorter measurement says little.
const MEASURABLE: Duration = Duration::from_millis(500);

/// A search to this depth took so many nodes on average, and with each half-move more so many times as many
/// (`docs/spec/scoring.md`).
const MEASURED_DEPTH: u32 = 18;
const NODES_THERE: f64 = 366_000.0;
const GROWTH: f64 = 1.42;

/// How fast one engine is on this computer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Speed(f64);

impl Speed {
    pub(crate) fn of(store: &Store) -> Result<Self, StoreError> {
        let nodes = store.setting(SPEED)?.and_then(|nodes| nodes.parse().ok());
        // One that was damaged must not make a review take forever.
        let nodes = nodes.filter(|nodes: &f64| nodes.is_finite() && *nodes >= 1.0);
        Ok(Self(nodes.unwrap_or(DEFAULT_SPEED)))
    }

    /// Learns from what a review took. The newest one counts for a third, because the computer isn't always as busy.
    pub(crate) fn learn(store: &mut Store, spent: Spent) -> Result<(), StoreError> {
        if spent.time < MEASURABLE {
            return Ok(());
        }
        let now = count(spent.nodes) / spent.time.as_secs_f64();
        let nodes = match store.setting(SPEED)? {
            None => now,
            Some(_) => (Self::of(store)?.0 * 2.0 + now) / 3.0,
        };
        store.set_setting(SPEED, &format!("{nodes:.0}"))
    }

    /// How long one engine takes for a review of a game with so many half-moves.
    pub(crate) fn time(self, plies: u32, search: Search) -> Duration {
        let first_look = match search {
            Search::Quick { nodes } => count(nodes) / self.0,
            Search::Deep(Effort::Depth(depth)) => {
                let more = f64::from(depth) - f64::from(MEASURED_DEPTH);
                NODES_THERE * GROWTH.powf(more) / self.0
            }
            Search::Deep(Effort::Seconds(seconds)) => f64::from(seconds),
        };
        let positions = f64::from(plies) + 1.0;
        Duration::from_secs_f64(first_look / (1.0 - closer_share(search)) * positions)
    }

    /// How long so many engines side by side take for it. One engine searches a whole run, so a short game isn't done any
    /// faster by more engines than it has runs.
    fn time_with(self, engines: usize, plies: u32, search: Search) -> Duration {
        let positions = u32::try_from(RUN).unwrap_or(u32::MAX);
        let runs = (plies + 1).div_ceil(positions);
        let engines = u32::try_from(engines).unwrap_or(u32::MAX).max(1);
        let one_after_another = runs.div_ceil(engines).saturating_mul(positions);
        self.time(one_after_another.min(plies + 1) - 1, search)
    }

    /// Whether a review with this effort goes deeper than one with the other. A depth and a time are compared by what they
    /// take here.
    pub(crate) fn goes_deeper(self, effort: Effort, than: Option<Effort>) -> bool {
        let time = |effort| self.time(1, Search::Deep(effort));
        than.is_none_or(|than| time(effort) > time(than))
    }

    /// Whether the game has no review as good as this one, and waits for none.
    pub(crate) fn is_wanted(self, game: &Candidate, effort: Option<Effort>) -> bool {
        match effort {
            None => game.needs_quick,
            Some(effort) => {
                self.goes_deeper(effort, game.deep) && self.goes_deeper(effort, game.queued_deep)
            }
        }
    }

    /// How long one engine takes for all that the game still needs.
    pub(crate) fn time_for(self, open: &OpenReview) -> Duration {
        let quick = open.needs_quick.then_some(QUICK.search);
        let searches = quick.into_iter().chain(open.deep.map(Search::Deep));
        searches.map(|search| self.time(open.plies, search)).sum()
    }
}

/// A deep review that the player can choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// How far it searches.
    pub effort: Effort,
    /// How long it takes, about.
    pub time: Duration,
    /// Whether they get it if they don't choose.
    pub is_default: bool,
}

/// The deep reviews that a game with so many half-moves can have, those by depth first, and how long so many engines side
/// by side take for each. If it has one with this effort, only those that go deeper: it would take the place of that one.
///
/// # Errors
/// Fails on database errors.
pub fn deeper_choices(
    store: &Store,
    plies: u32,
    deep: Option<Effort>,
    engines: usize,
) -> Result<Vec<Choice>, StoreError> {
    let speed = Speed::of(store)?;
    let mut efforts = CHOICES.to_vec();
    efforts.retain(|&effort| speed.goes_deeper(effort, deep));
    let default = default_of(&efforts);
    let choices = efforts.iter().map(|&effort| Choice {
        effort,
        time: speed.time_with(engines, plies, Search::Deep(effort)),
        is_default: Some(effort) == default,
    });
    Ok(choices.collect())
}

fn default_of(efforts: &[Effort]) -> Option<Effort> {
    let default = efforts.iter().find(|&&effort| effort == DEFAULT_EFFORT);
    default.or(efforts.first()).copied()
}

/// A review that the player can choose for many games at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// How far a deep one searches. `None` for the quick one.
    pub effort: Option<Effort>,
    /// How many of the games get it. The others have or wait for one that is as good.
    pub games: usize,
    /// How long it takes for all of them, about.
    pub time: Duration,
    /// Whether they get it if the player doesn't choose.
    pub is_default: bool,
}

/// The reviews that these games can have, the quick one first, and how long so many engines side by side take for all of
/// them (UF-11). One that none of the games needs is left out.
///
/// # Errors
/// Fails on database errors.
pub fn offered_reviews(
    store: &Store,
    selection: &Selection,
    engines: usize,
) -> Result<Vec<Offer>, StoreError> {
    let speed = Speed::of(store)?;
    let candidates = store.candidates(selection)?;
    let efforts = std::iter::once(None).chain(CHOICES.map(Some));
    let mut offers: Vec<_> = efforts
        .map(|effort| {
            let wanting = candidates
                .iter()
                .filter(|game| speed.is_wanted(game, effort));
            let times = wanting.map(|game| {
                let quick = game.needs_quick.then_some(QUICK.search);
                let searches = quick.into_iter().chain(effort.map(Search::Deep));
                searches
                    .map(|search| speed.time_with(engines, game.plies, search))
                    .sum()
            });
            let times: Vec<Duration> = times.collect();
            Offer {
                effort,
                games: times.len(),
                time: times.into_iter().sum(),
                is_default: false,
            }
        })
        .collect();
    offers.retain(|offer| offer.games > 0);
    let efforts: Vec<_> = offers.iter().filter_map(|offer| offer.effort).collect();
    let has_quick = offers.iter().any(|offer| offer.effort.is_none());
    let default = if has_quick {
        None
    } else {
        default_of(&efforts)
    };
    for offer in &mut offers {
        offer.is_default = offer.effort == default;
    }
    Ok(offers)
}

#[allow(clippy::cast_precision_loss, reason = "a rough number is enough")]
fn count(nodes: u64) -> f64 {
    nodes as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-REV-11
    #[test]
    fn the_time_goes_by_the_speed_of_this_computer() {
        let mut store = Store::open_in_memory().unwrap();
        let time = |store: &Store, effort, engines| {
            let speed = Speed::of(store).unwrap();
            speed.time_with(engines, 79, Search::Deep(effort)).as_secs()
        };
        let deep = time(&store, Effort::Depth(22), 1);
        assert!((200..400).contains(&deep), "{deep}");
        assert!(time(&store, Effort::Depth(24), 1) > 2 * deep);
        // Of the five runs, one engine of four gets two, and more than five are of no use.
        assert_eq!(time(&store, Effort::Depth(22), 4), deep * 2 / 5);
        assert_eq!(time(&store, Effort::Depth(22), 5), deep / 5);
        assert_eq!(time(&store, Effort::Depth(22), 99), deep / 5);
        // 80 positions of 6 seconds, and the closer looks.
        assert_eq!(time(&store, Effort::Seconds(6), 1), 640);

        let spent = |nodes, seconds| Spent {
            nodes,
            time: Duration::from_secs_f64(seconds),
        };
        Speed::learn(&mut store, spent(1, 0.1)).unwrap();
        assert_eq!(time(&store, Effort::Depth(22), 1), deep, "too short");
        Speed::learn(&mut store, spent(1_400_000, 1.0)).unwrap();
        assert_eq!(time(&store, Effort::Depth(22), 1), deep / 2);
        Speed::learn(&mut store, spent(200_000, 1.0)).unwrap();
        assert!((999_999.0..1_000_001.0).contains(&Speed::of(&store).unwrap().0));
        assert_eq!(time(&store, Effort::Seconds(6), 1), 640);
        store.set_setting(SPEED, "0").unwrap();
        assert_eq!(time(&store, Effort::Depth(22), 1), deep);
    }

    // Verifies: FR-REV-10
    #[test]
    fn only_a_deeper_review_is_offered() {
        let store = Store::open_in_memory().unwrap();
        let offered = |deep| {
            let choices = deeper_choices(&store, 80, deep, 2).unwrap();
            let default = choices.iter().find(|choice| choice.is_default);
            (choices.len(), default.map(|choice| choice.effort))
        };
        assert_eq!(offered(None), (9, Some(DEFAULT_EFFORT)));
        assert_eq!(
            offered(Some(Effort::Depth(18))),
            (8, Some(DEFAULT_EFFORT)),
            "a second goes a little deeper"
        );
        // Depth 24 and 26, and 3 seconds and more.
        let next = Some(Effort::Depth(24));
        assert_eq!(offered(Some(DEFAULT_EFFORT)), (5, next));
        assert_eq!(
            offered(Some(Effort::Depth(26))),
            (1, Some(Effort::Seconds(30)))
        );
        assert_eq!(offered(Some(Effort::Seconds(30))), (0, None));
    }
}
