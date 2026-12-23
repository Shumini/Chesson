//! Reads the CSV file of the Lichess puzzle database.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::BufRead,
};

use chesson_core::play;

use crate::build::BuildError;

/// The columns that a pack needs, by their names in the first line of the file. Lichess adds columns now and then, so
/// others are ignored. If one of these is missing, the build stops instead of guessing.
const COLUMNS: [&str; 9] = [
    "PuzzleId",
    "FEN",
    "Moves",
    "Rating",
    "RatingDeviation",
    "Popularity",
    "NbPlays",
    "Themes",
    "GameUrl",
];

/// How the address of every source game starts.
const LICHESS: &str = "https://lichess.org/";

/// One puzzle of the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Puzzle {
    /// The puzzle's id on Lichess.
    pub(crate) id: Box<str>,
    /// The position before the opponent's move.
    pub(crate) fen: Box<str>,
    /// The opponent's move and then the solution, in UCI notation with spaces between.
    pub(crate) moves: Box<str>,
    pub(crate) rating: u16,
    pub(crate) deviation: u16,
    /// From -100, when every player voted against the puzzle, to 100.
    pub(crate) popularity: i16,
    /// How often it was played.
    pub(crate) plays: u32,
    /// Places in [`Database::themes`].
    pub(crate) themes: Box<[u16]>,
    /// The game it comes from, as in an address on lichess.org: `787zsVup/black#48`.
    pub(crate) game: Box<str>,
}

/// Why a line of the database is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Refusal {
    Columns,
    Number,
    Theme,
    Game,
    IllegalMoves,
    NoSolution,
    Repeated,
}

impl Refusal {
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Columns => "more or fewer columns than the first line",
            Self::Number => "a rating or count that is not a number in range",
            Self::Theme => "no theme, or more than 65,536 different ones",
            Self::Game => "a game that is not on lichess.org",
            Self::IllegalMoves => "an illegal position or move",
            Self::NoSolution => "a line that does not end with the player's move",
            Self::Repeated => "an id that came before",
        }
    }
}

/// Every usable puzzle.
#[derive(Debug, Default)]
pub(crate) struct Database {
    pub(crate) puzzles: Vec<Puzzle>,
    /// The names of the themes, in the order in which they first appear.
    pub(crate) themes: Vec<String>,
    /// How many lines were not used, by reason.
    pub(crate) refused: BTreeMap<Refusal, u64>,
}

impl Database {
    /// Reads the file, without its compression.
    pub(crate) fn read(mut file: impl BufRead) -> Result<Self, BuildError> {
        let mut line = String::new();
        file.read_line(&mut line).map_err(BuildError::Read)?;
        let mut reader = Reader::new(line.trim_end())?;
        loop {
            line.clear();
            if file.read_line(&mut line).map_err(BuildError::Read)? == 0 {
                return Ok(reader.database);
            }
            reader.line(line.trim_end_matches(['\r', '\n']));
        }
    }
}

/// A database while it is being read.
struct Reader {
    /// Where each of [`COLUMNS`] is in a line.
    columns: [usize; COLUMNS.len()],
    /// How many columns a line has.
    width: usize,
    database: Database,
    /// The place of each theme in [`Database::themes`].
    theme_places: HashMap<String, u16>,
    ids: HashSet<Box<str>>,
}

impl Reader {
    /// `header` is the first line of the file.
    fn new(header: &str) -> Result<Self, BuildError> {
        let names: Vec<&str> = header.split(',').collect();
        let mut columns = [0; COLUMNS.len()];
        for (column, needed) in columns.iter_mut().zip(COLUMNS) {
            *column = names
                .iter()
                .position(|&name| name == needed)
                .ok_or_else(|| BuildError::Header {
                    missing: needed,
                    header: header.to_owned(),
                })?;
        }
        Ok(Self {
            columns,
            width: names.len(),
            database: Database::default(),
            theme_places: HashMap::new(),
            ids: HashSet::new(),
        })
    }

    fn line(&mut self, line: &str) {
        match self.puzzle(line) {
            Ok(puzzle) => self.database.puzzles.push(puzzle),
            Err(refusal) => *self.database.refused.entry(refusal).or_default() += 1,
        }
    }

    /// No column contains a comma or a quotation mark, so the file needs no CSV parser.
    fn puzzle(&mut self, line: &str) -> Result<Puzzle, Refusal> {
        let texts: Vec<&str> = line.split(',').collect();
        if texts.len() != self.width {
            return Err(Refusal::Columns);
        }
        let [
            id,
            fen,
            moves,
            rating,
            deviation,
            popularity,
            plays,
            themes,
            game,
        ] = self.columns.map(|column| texts[column]);
        let mut puzzle = Puzzle {
            id: id.into(),
            fen: fen.into(),
            moves: moves.into(),
            rating: number(rating)?,
            deviation: number(deviation)?,
            popularity: number(popularity)?,
            plays: number(plays)?,
            themes: Box::default(),
            game: game.strip_prefix(LICHESS).ok_or(Refusal::Game)?.into(),
        };
        check_line(fen, moves)?;
        if !self.ids.insert(puzzle.id.clone()) {
            return Err(Refusal::Repeated);
        }
        // Last, so that a line that is not used adds no theme.
        puzzle.themes = self.themes(themes)?;
        Ok(puzzle)
    }

    /// The places of the themes in a line, which are separated by spaces.
    fn themes(&mut self, names: &str) -> Result<Box<[u16]>, Refusal> {
        let mut places = Vec::new();
        for name in names.split_ascii_whitespace() {
            let place = if let Some(place) = self.theme_places.get(name) {
                *place
            } else {
                let themes = &mut self.database.themes;
                let place = u16::try_from(themes.len()).map_err(|_| Refusal::Theme)?;
                themes.push(name.to_owned());
                self.theme_places.insert(name.to_owned(), place);
                place
            };
            places.push(place);
        }
        if places.is_empty() {
            return Err(Refusal::Theme);
        }
        places.sort_unstable();
        places.dedup();
        Ok(places.into())
    }
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, Refusal> {
    text.parse().map_err(|_| Refusal::Number)
}

/// Plays the moves as the app will, and checks that the player has the last one.
fn check_line(fen: &str, moves: &str) -> Result<(), Refusal> {
    let mut fen = fen.to_owned();
    for uci in moves.split(' ') {
        let played = play(&fen, uci).map_err(|_| Refusal::IllegalMoves)?;
        // `play` also reads other notations. A pack has only one.
        if played.uci != uci {
            return Err(Refusal::IllegalMoves);
        }
        fen = played.fen_after;
    }
    if moves.split(' ').count().is_multiple_of(2) {
        Ok(())
    } else {
        Err(Refusal::NoSolution)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four puzzles as they are in the real database.
    const PUZZLES: &str = include_str!("../tests/puzzles.csv");

    /// The first of them.
    const LINE: &str = "00008,r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2R1/PqP2bPP/7K b - - 0 24,\
        f2g3 e6e7 b2b1 b3c1 b1c1 h6c1,1913,75,94,6230,crushing hangingPiece long middlegame,\
        https://lichess.org/787zsVup/black#48,";

    fn read(lines: &[&str]) -> Database {
        let (header, _) = PUZZLES.split_once('\n').unwrap();
        let file = format!("{header}\n{}\n", lines.join("\n"));
        Database::read(file.as_bytes()).unwrap()
    }

    #[test]
    fn puzzles_are_read_with_everything_a_pack_needs() {
        let database = Database::read(PUZZLES.as_bytes()).unwrap();
        assert_eq!(database.puzzles.len(), 4);
        assert_eq!(database.refused, BTreeMap::new());
        assert_eq!(
            database.puzzles[0],
            Puzzle {
                id: "00008".into(),
                fen: "r6k/pp2r2p/4Rp1Q/3p4/8/1N1P2R1/PqP2bPP/7K b - - 0 24".into(),
                moves: "f2g3 e6e7 b2b1 b3c1 b1c1 h6c1".into(),
                rating: 1913,
                deviation: 75,
                popularity: 94,
                plays: 6230,
                themes: [0, 1, 2, 3].into(),
                game: "787zsVup/black#48".into(),
            }
        );
        let themes = |puzzle: &Puzzle| -> Vec<&str> {
            let places = puzzle.themes.iter();
            places
                .map(|&place| database.themes[usize::from(place)].as_str())
                .collect()
        };
        assert_eq!(
            themes(&database.puzzles[3]),
            ["middlegame", "advantage", "short"]
        );
    }

    #[test]
    fn windows_line_ends_are_read_too() {
        let database = Database::read(PUZZLES.replace('\n', "\r\n").as_bytes()).unwrap();
        assert_eq!(database.puzzles.len(), 4);
    }

    #[test]
    fn a_line_that_makes_no_sense_is_counted_and_not_used() {
        for (from, to, refusal) in [
            (",1913,", ",", Refusal::Columns),
            ("#48,", "#48,,", Refusal::Columns),
            ("1913", "strong", Refusal::Number),
            ("1913", "-5", Refusal::Number),
            ("1913", "70000", Refusal::Number),
            (",75,", ",,", Refusal::Number),
            (",94,", ",9.4,", Refusal::Number),
            ("6230", "many", Refusal::Number),
            ("crushing hangingPiece long middlegame", "", Refusal::Theme),
            (
                "https://lichess.org/",
                "https://example.org/",
                Refusal::Game,
            ),
            ("7K b", "8 b", Refusal::IllegalMoves),
            ("f2g3", "f2f8", Refusal::IllegalMoves),
            // The right move, but not in the notation of the other puzzles.
            ("f2g3", "Bxg3", Refusal::IllegalMoves),
            (" h6c1", "", Refusal::NoSolution),
        ] {
            let line = LINE.replace(from, to);
            assert_ne!(line, LINE);
            let database = read(&[&line]);
            assert_eq!(database.puzzles, []);
            assert_eq!(database.themes, [""; 0], "{line}");
            assert_eq!(database.refused, BTreeMap::from([(refusal, 1)]), "{line}");
        }
    }

    #[test]
    fn a_puzzle_is_read_once() {
        let database = read(&[LINE, LINE, LINE]);
        assert_eq!(database.puzzles.len(), 1);
        assert_eq!(database.refused, BTreeMap::from([(Refusal::Repeated, 2)]));
    }

    #[test]
    fn columns_are_found_by_name() {
        // The database has a newer column `DailyDate` at the end. Here it is in the middle, and the first two are swapped.
        let moved: String = PUZZLES
            .lines()
            .map(|line| {
                let mut columns: Vec<&str> = line.split(',').collect();
                let new = if columns[0] == "PuzzleId" {
                    "DailyDate"
                } else {
                    ""
                };
                columns.insert(5, new);
                columns.swap(0, 1);
                columns.join(",") + "\n"
            })
            .collect();
        assert_eq!(
            Database::read(moved.as_bytes()).unwrap().puzzles,
            Database::read(PUZZLES.as_bytes()).unwrap().puzzles
        );
    }

    #[test]
    fn a_file_without_a_needed_column_is_refused() {
        for needed in COLUMNS {
            let file = PUZZLES.replacen(needed, "Other", 1);
            let error = Database::read(file.as_bytes()).unwrap_err();
            assert!(matches!(error, BuildError::Header { missing, .. } if missing == needed));
        }
        for file in ["", LINE] {
            let error = Database::read(file.as_bytes()).unwrap_err();
            assert!(matches!(error, BuildError::Header { .. }));
        }
    }
}
