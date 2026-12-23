//! Chooses the puzzles of the starter pack.

use std::{cmp::Reverse, collections::BTreeMap};

use crate::{
    counts::{BAND, Counts, NEEDED, band_of},
    database::{Database, Puzzle},
};

/// Above this deviation, Lichess shows a rating with a question mark.
const PROVISIONAL: u16 = 110;

/// Chooses about `wanted` puzzles and returns their places in the database, in order of rating.
///
/// 1. Every theme gets 200 puzzles in every rating band, or all there are.
/// 2. The rest go to the bands with the fewest puzzles, so that a player finds as many at 900 as at 1500.
///
/// Both steps take the best puzzles first: those with a settled rating, then the most popular, then the most played.
/// The first step can exceed `wanted`, because the themes matter more than the exact size.
pub(crate) fn choose(database: &Database, wanted: usize) -> Vec<usize> {
    let puzzles = &database.puzzles;
    let mut best_first: Vec<usize> = (0..puzzles.len()).collect();
    best_first.sort_unstable_by_key(|&place| quality(&puzzles[place]));

    let mut choice = Choice {
        puzzles,
        taken: vec![false; puzzles.len()],
        total: 0,
        counts: Counts::none(database.themes.len()),
    };
    choice.cover_themes(&best_first);
    choice.fill_bands(&best_first, wanted);

    let mut chosen: Vec<usize> = (0..puzzles.len())
        .filter(|&place| choice.taken[place])
        .collect();
    sort_by_rating(&mut chosen, puzzles);
    chosen
}

/// Sorts places by rating, and puzzles with the same rating by id.
pub(crate) fn sort_by_rating(places: &mut [usize], puzzles: &[Puzzle]) {
    places.sort_unstable_by_key(|&place| (puzzles[place].rating, &puzzles[place].id));
}

/// Sorts the best puzzles first. The id makes the order the same in every build.
fn quality(puzzle: &Puzzle) -> (bool, Reverse<i16>, Reverse<u32>, &str) {
    (
        puzzle.deviation > PROVISIONAL,
        Reverse(puzzle.popularity),
        Reverse(puzzle.plays),
        &puzzle.id,
    )
}

struct Choice<'a> {
    puzzles: &'a [Puzzle],
    taken: Vec<bool>,
    total: usize,
    /// The puzzles taken so far, by theme and band.
    counts: Counts,
}

impl Choice<'_> {
    /// Takes a puzzle, unless it is taken already.
    fn take(&mut self, place: usize) -> bool {
        if self.taken[place] {
            return false;
        }
        self.taken[place] = true;
        self.total += 1;
        self.counts.add(&self.puzzles[place]);
        true
    }

    fn cover_themes(&mut self, best_first: &[usize]) {
        let mut cells: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for &place in best_first {
            let puzzle = &self.puzzles[place];
            if let Some(band) = band_of(puzzle.rating) {
                for &theme in &puzzle.themes {
                    let cell = cells.entry((usize::from(theme), band)).or_default();
                    cell.push(place);
                }
            }
        }
        // The rarest first: a puzzle has several themes, so these also count for the common ones.
        let mut cells: Vec<_> = cells.into_iter().collect();
        cells.sort_by_key(|(_, places)| places.len());
        for ((theme, band), places) in cells {
            for place in places {
                if self.counts.theme(theme)[band] >= NEEDED {
                    break;
                }
                self.take(place);
            }
        }
    }

    fn fill_bands(&mut self, best_first: &[usize], wanted: usize) {
        /// How many puzzles of a band are taken, and the others.
        type Band = (usize, Vec<usize>);
        let mut bands: BTreeMap<u16, Band> = BTreeMap::new();
        // The best last, to take them off the end.
        for &place in best_first.iter().rev() {
            let (taken, others) = bands.entry(self.puzzles[place].rating / BAND).or_default();
            if self.taken[place] {
                *taken += 1;
            } else {
                others.push(place);
            }
        }
        while self.total < wanted {
            let fewest = bands
                .values_mut()
                .filter(|(_, others)| !others.is_empty())
                .min_by_key(|(taken, _)| *taken);
            let Some((taken, others)) = fewest else {
                return;
            };
            if let Some(place) = others.pop() {
                self.take(place);
                *taken += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::{collection::vec, prelude::*};

    use super::*;

    const THEMES: usize = 6;

    /// A database with a puzzle for each rating, deviation, popularity, plays and themes.
    fn database(puzzles: impl IntoIterator<Item = (u16, u16, i16, u32, Vec<u16>)>) -> Database {
        let puzzles = puzzles
            .into_iter()
            .enumerate()
            .map(
                |(i, (rating, deviation, popularity, plays, themes))| Puzzle {
                    id: format!("{i:05}").into(),
                    fen: Box::default(),
                    moves: Box::default(),
                    rating,
                    deviation,
                    popularity,
                    plays,
                    themes: themes.into(),
                    game: Box::default(),
                },
            )
            .collect();
        Database {
            puzzles,
            themes: (0..THEMES).map(|i| format!("theme{i}")).collect(),
            ..Database::default()
        }
    }

    /// `count` equally good puzzles with this rating and theme.
    fn same(count: usize, rating: u16, theme: u16) -> Vec<(u16, u16, i16, u32, Vec<u16>)> {
        vec![(rating, 80, 90, 1000, vec![theme]); count]
    }

    fn band_sizes(database: &Database, chosen: &[usize]) -> BTreeMap<u16, usize> {
        let mut sizes = BTreeMap::new();
        for &place in chosen {
            *sizes
                .entry(database.puzzles[place].rating / BAND)
                .or_default() += 1;
        }
        sizes
    }

    // Verifies: FR-TAC-09
    #[test]
    fn a_rare_theme_gets_its_puzzles_before_the_pack_fills_up() {
        // The rare puzzles are the worst, so only the rule for themes can bring them in.
        let rare = vec![(1550, 300, -50, 3, vec![1]); 250];
        let few = vec![(1650, 300, -50, 3, vec![1]); 30];
        let database = database([same(5000, 1550, 0), same(5000, 1650, 0), rare, few].concat());
        let chosen = choose(&database, 2000);
        assert_eq!(chosen.len(), 2000);
        let counts = Counts::of(THEMES, chosen.iter().map(|&i| &database.puzzles[i]));
        assert_eq!(counts.theme(1)[9], 200);
        assert_eq!(counts.theme(1)[10], 30);
    }

    #[test]
    fn a_puzzle_counts_for_all_its_themes() {
        let both = vec![(1500, 80, -10, 10, vec![0, 1]); 200];
        let database = database([same(1000, 1500, 0), both].concat());
        // The rare theme goes first, and its puzzles are enough for the common one.
        assert_eq!(choose(&database, 0).len(), 200);
    }

    #[test]
    fn the_rest_goes_to_the_bands_with_the_fewest_puzzles() {
        let database = database(
            [
                same(200, 450, 0),
                same(3000, 1500, 0),
                same(9000, 1600, 0),
                same(900, 3000, 0),
            ]
            .concat(),
        );
        let sizes = band_sizes(&database, &choose(&database, 4100));
        assert_eq!(
            sizes,
            BTreeMap::from([(4, 200), (15, 1500), (16, 1500), (30, 900)])
        );
    }

    #[test]
    fn puzzles_taken_for_their_theme_count_when_the_bands_fill_up() {
        let themes = [0, 1, 2].map(|theme| same(1000, 1500, theme)).concat();
        let database = database([themes, same(3000, 1600, 0)].concat());
        // The themes alone take 600 at 1500 and 200 at 1600.
        let sizes = band_sizes(&database, &choose(&database, 2000));
        assert_eq!(sizes, BTreeMap::from([(15, 1000), (16, 1000)]));
    }

    #[test]
    fn better_puzzles_come_first() {
        let best_first = [
            (1500, 110, 80, 50, vec![0]),
            (1500, 60, 70, 900, vec![0]),
            (1500, 60, 70, 800, vec![0]),
            (1500, 60, 70, 800, vec![0]),
            (1500, 111, 100, 900, vec![0]),
        ];
        for wanted in 0..best_first.len() {
            // Outside the bands that every theme has to cover, so that only quality counts.
            let puzzles = best_first
                .clone()
                .map(|(_, d, votes, plays, t)| (3000, d, votes, plays, t));
            let chosen = choose(&database(puzzles), wanted);
            assert_eq!(chosen, (0..wanted).collect::<Vec<_>>());
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        // Verifies: FR-TAC-09
        #[test]
        fn every_theme_and_band_has_200_puzzles_or_all_there_are(
            puzzles in vec(
                // Few bands, so that some have more than 200 puzzles of a theme and some have fewer.
                (
                    prop_oneof![500_u16..900, 2600_u16..2900],
                    50_u16..200,
                    -100_i16..=100,
                    0_u32..10_000,
                    // The last themes are rare.
                    vec(prop_oneof![9 => 0_u16..2, 1 => 2_u16..6], 1..4),
                ),
                0..4000,
            ),
            wanted in 0_usize..5000,
        ) {
            let puzzles = puzzles.into_iter().map(|mut puzzle| {
                puzzle.4.sort_unstable();
                puzzle.4.dedup();
                puzzle
            });
            let database = database(puzzles);
            let chosen = choose(&database, wanted);

            prop_assert!(chosen.len() >= wanted.min(database.puzzles.len()));
            let in_order = |pair: &[usize]| {
                let key = |place: usize| (database.puzzles[place].rating, place);
                key(pair[0]) < key(pair[1])
            };
            prop_assert!(chosen.windows(2).all(in_order));
            let available = Counts::of(THEMES, &database.puzzles);
            let packed = Counts::of(THEMES, chosen.iter().map(|&place| &database.puzzles[place]));
            for theme in 0..THEMES {
                for (available, packed) in available.theme(theme).iter().zip(packed.theme(theme)) {
                    prop_assert!(*packed >= NEEDED.min(*available));
                }
            }
        }
    }
}
