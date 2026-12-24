//! Openings by name, from the Lichess chess-openings data (FR-REV-13).

use std::{collections::HashMap, sync::LazyLock};

use serde::Serialize;
use shakmaty::{Chess, Position, san::SanPlus};

use crate::position::key_of;

/// The data, unchanged: `eco`, `name` and `pgn` in columns, with a line of headings.
const FILES: [&str; 5] = [
    include_str!("../data/openings/a.tsv"),
    include_str!("../data/openings/b.tsv"),
    include_str!("../data/openings/c.tsv"),
    include_str!("../data/openings/d.tsv"),
    include_str!("../data/openings/e.tsv"),
];

/// An opening, or a variation of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Opening {
    /// Its code in the Encyclopaedia of Chess Openings, such as `C65`.
    pub eco: &'static str,
    /// Its name in English, such as `Ruy Lopez: Berlin Defense`.
    pub name: &'static str,
}

/// How far a game followed the known openings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Theory {
    /// The last opening with a name that it reached.
    pub opening: Option<Opening>,
    /// How many of its half-moves led to a position that is on the way to a known opening. The next one left theory.
    pub known_plies: usize,
}

/// Every position on the way to a named one, by its key. `None` for those without a name of their own.
struct Book {
    positions: HashMap<u64, Option<Opening>>,
    longest: usize,
}

static BOOK: LazyLock<Book> = LazyLock::new(|| {
    let mut book = Book {
        positions: HashMap::new(),
        longest: 0,
    };
    for line in FILES.into_iter().flat_map(|file| file.lines().skip(1)) {
        let mut columns = line.split('\t');
        if let (Some(eco), Some(name), Some(moves)) =
            (columns.next(), columns.next(), columns.next())
        {
            book.add(Opening { eco, name }, moves);
        }
    }
    book
});

impl Book {
    fn add(&mut self, opening: Opening, moves: &str) {
        let mut pos = Chess::default();
        let mut plies = 0;
        self.positions.entry(key_of(&pos)).or_default();
        for word in moves.split_whitespace() {
            // Move numbers.
            if word.ends_with('.') {
                continue;
            }
            // A test reads the whole data, so none of it can be wrong here.
            let Some(m) = word
                .parse::<SanPlus>()
                .ok()
                .and_then(|san| san.san.to_move(&pos).ok())
            else {
                return;
            };
            pos.play_unchecked(m);
            plies += 1;
            self.positions.entry(key_of(&pos)).or_default();
        }
        self.positions.insert(key_of(&pos), Some(opening));
        self.longest = self.longest.max(plies);
    }
}

/// Follows a game through the known openings. `keys` are those of its positions, the start position first, as
/// [`ParsedGame::keys`](crate::ParsedGame::keys) gives them.
///
/// A game that leaves theory and comes back by another order of moves is in it until it leaves it for good.
pub fn theory(keys: impl IntoIterator<Item = u64>) -> Theory {
    let mut theory = Theory::default();
    for (ply, key) in keys.into_iter().enumerate().take(longest_opening() + 1) {
        if let Some(named) = BOOK.positions.get(&key) {
            theory.known_plies = ply;
            theory.opening = named.or(theory.opening);
        }
    }
    theory
}

/// The half-moves of the longest known opening. A game's later positions tell nothing about its opening.
pub fn longest_opening() -> usize {
    BOOK.longest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameTree, ParsedGame};

    fn game(moves: &str) -> ParsedGame {
        GameTree::from_text(moves)
            .unwrap()
            .tree
            .to_game()
            .unwrap()
            .1
    }

    fn theory_of(moves: &str) -> Theory {
        theory(game(moves).keys())
    }

    // Verifies: FR-REV-13
    #[test]
    fn games_get_the_name_of_the_last_known_position() {
        for (moves, eco, name, known) in [
            (
                "1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 4. O-O Nxe4 5. h4",
                "C67",
                "Ruy Lopez: Berlin Defense, Rio Gambit Accepted",
                8,
            ),
            (
                "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 6. Be3 e5 7. Nf3 Rg8",
                "B90",
                "Sicilian Defense: Najdorf Variation, English Attack",
                12,
            ),
            (
                "1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Bg5 h5",
                "D50",
                "Queen's Gambit Declined: Modern Variation",
                7,
            ),
            ("1. e4 e5 2. Ke2 Ke7", "C20", "Bongcloud Attack", 3),
        ] {
            let theory = theory_of(moves);
            let opening = theory.opening.unwrap();
            assert_eq!(
                (opening.eco, opening.name, theory.known_plies),
                (eco, name, known),
                "{moves}"
            );
        }
    }

    // Verifies: FR-REV-13
    #[test]
    fn another_order_of_moves_leads_to_the_same_opening() {
        let straight = theory_of("1. d4 Nf6 2. c4 e6 3. Nc3 Bb4");
        let around = theory_of("1. c4 e6 2. Nc3 Bb4 3. d4 Nf6");
        assert_eq!(straight.opening, around.opening);
        assert_eq!(straight.opening.unwrap().name, "Nimzo-Indian Defense");
        assert_eq!(around.known_plies, 6);
    }

    #[test]
    fn a_game_from_another_position_has_no_opening() {
        let game = game("[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/4P3/4K3 w - - 0 1\"]\n\n1. e4 *");
        assert_eq!(theory(game.keys()), Theory::default());
        assert_eq!(theory([]), Theory::default());
    }

    // Verifies: FR-REV-13
    #[test]
    fn the_whole_data_can_be_read() {
        let mut names = 0;
        for line in FILES.into_iter().flat_map(|file| file.lines().skip(1)) {
            let [eco, name, moves] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("{line}");
            };
            let game = game(moves);
            let last = game.moves.last().unwrap().key_after;
            let found = BOOK.positions[&last].unwrap();
            assert_eq!((found.eco, found.name), (eco, name));
            names += 1;
        }
        assert!(names > 3500, "{names}");
        assert!(
            (20..=40).contains(&longest_opening()),
            "{}",
            longest_opening()
        );
    }

    // Verifies: FR-REV-13
    #[test]
    fn the_longest_opening_is_known_to_its_end() {
        let lines = FILES.into_iter().flat_map(|file| file.lines().skip(1));
        let games = lines.map(|line| game(line.rsplit('\t').next().unwrap()));
        let longest = games.max_by_key(|game| game.moves.len()).unwrap();
        assert_eq!(longest.moves.len(), longest_opening());
        assert_eq!(theory(longest.keys()).known_plies, longest_opening());
    }
}
