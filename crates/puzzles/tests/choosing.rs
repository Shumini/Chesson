//! Choosing a puzzle from a pack of the real size: fast enough, also for a player who has solved thousands.
//!
//! `cargo test` uses a small pack and checks the ratings only. `.github/workflows/import-soak.yml` runs this in release
//! mode with `CHESSON_PACK_PUZZLES=300000`, the size of the starter pack, and also times every choice.

#![allow(clippy::unwrap_used)]

use std::{
    collections::HashSet,
    env,
    time::{Duration, Instant},
};

use chesson_puzzles::{
    PackError, PackName, Packs, PublicKey, Wish,
    testing::{VERSION, write_many},
};

/// NFR-PERF-04.
const LIMIT: Duration = Duration::from_millis(20);

/// Each of these ratings is asked for once per round.
const RATINGS: [f64; 4] = [650.0, 1200.0, 1500.0, 2750.0];
const ROUNDS: usize = 100;

/// Puzzles in the pack when nothing else is asked for: 30 for each rating. Fewer would be faster to write, but the 200
/// ratings within 150 points of 650 and of 2750 must have `ROUNDS` puzzles with the theme `rare`, one in 60. Otherwise
/// a player may have solved them all, and then rightly gets one from further away.
const SMALL: u32 = 66_000;

// Verifies: NFR-PERF-04, FR-TAC-01
#[test]
fn a_puzzle_is_chosen_in_time() {
    let size = env::var("CHESSON_PACK_PUZZLES").ok();
    let is_timed = size.is_some();
    let size: u32 = size.map_or(SMALL, |size| size.parse().unwrap());
    let folder = tempfile::tempdir().unwrap();
    let path = folder
        .path()
        .join(format!("{}-{VERSION}.sqlite", PackName::Starter));
    // From 600 to 2800, as in the starter pack. Each puzzle has four themes, and `rare` has a few in each band.
    write_many(&path, size, |i| {
        let rating = 600 + u32::try_from(u64::from(i) * 2200 / u64::from(size)).unwrap();
        let themes: &[&str] = match i % 60 {
            0 => &["common", "half", "long", "rare"],
            i if i % 2 == 0 => &["common", "half", "long", "short"],
            _ => &["common", "long", "middlegame", "short"],
        };
        (rating, themes)
    });
    let packs = Packs::new(folder.path().to_owned(), PublicKey::CHESSON);

    let mut tried = HashSet::new();
    let mut times = Vec::new();
    let wishes: [&[&str]; 4] = [&[], &["common"], &["rare"], &["rare", "half", "middlegame"]];
    for round in 0..ROUNDS {
        for rating in RATINGS {
            let themes = wishes[round % wishes.len()].iter().map(|&t| t.to_owned());
            let wish = Wish {
                rating,
                // As for rated puzzles, and as in a rush.
                within: if round % 2 == 0 { 100.0 } else { 20.0 },
                themes: &themes.collect::<Vec<_>>(),
                last: None,
            };
            let start = Instant::now();
            // As in the app: the pack is opened for each puzzle.
            let pack = packs.open().unwrap().unwrap();
            let is_tried = |id: &str| Ok::<_, PackError>(tried.contains(id));
            let puzzle = pack.choose(&wish, is_tried).unwrap().unwrap();
            times.push(start.elapsed());
            let distance = (f64::from(puzzle.rating) - rating).abs();
            assert!(distance <= 150.0, "{distance} from {rating}, round {round}");
            assert!(tried.insert(puzzle.id), "it was tried already");
        }
    }
    times.sort_unstable();
    let (median, slowest) = (times[times.len() / 2], times[times.len() - 1]);
    println!("{size} puzzles: median {median:?}, slowest {slowest:?}");
    if is_timed {
        assert!(slowest < LIMIT, "{slowest:?}");
    }
}
