//! Splits PGN text into games, one at a time, so a file of any size needs memory for one game only.

use std::{
    collections::HashSet,
    io::{self, BufRead},
    iter::FusedIterator,
};

use crate::{
    CoreError, ParsedGame,
    pgn::parse_game,
    pgn_lexer::{Lexer, Token, Word},
};

/// The longest game read, in bytes. A damaged file, such as one with a comment that never closes, must not
/// fill the memory. The longest games with full annotations are a few hundred kilobytes.
const MAX_GAME_BYTES: usize = 1024 * 1024;

/// One game cut out of a PGN file, not yet checked.
///
/// Cutting is cheap and must happen in file order; [`RawGame::parse`] does the expensive work and can run on
/// any thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawGame {
    /// The game's position in the file, counted from 1.
    pub number: u64,
    /// The line the game starts on, counted from 1.
    pub line: u64,
    /// The game's text as in the file, without byte order marks and the blank lines around it. An error when the game is
    /// too long to read.
    pub text: Result<String, CoreError>,
}

impl RawGame {
    /// Reads the game's tags and checks every move of its main line.
    ///
    /// # Errors
    /// Fails if the game is too long, is a chess variant, or has a tag, comment or move that cannot be read or
    /// played.
    pub fn parse(&self) -> Result<ParsedGame, CoreError> {
        match &self.text {
            Ok(text) => parse_game(text),
            Err(e) => Err(e.clone()),
        }
    }
}

/// The games of a PGN file, in order. Holds one game in memory at a time.
///
/// A game starts at a tag section, or, for games without tags, after a result and a blank line. The text is cut
/// before it is checked, so a broken game does not hide the ones after it. A comment that never closes ends at
/// the next tag that follows a blank line. Text that is not UTF-8 is
/// read as Windows-1252, which older chess programs write.
///
/// The iterator yields an error, and then ends, only when the underlying reader fails.
#[derive(Debug)]
pub struct PgnGames<R> {
    reader: R,
    max_game_bytes: usize,
    /// Lines read so far.
    lines: u64,
    /// Games yielded so far.
    games: u64,
    /// The first line of the next game, read while looking for the end of the one before.
    pending: Option<Vec<u8>>,
    finished: bool,
}

impl<R: BufRead> PgnGames<R> {
    /// Reads games from `reader`, which should be buffered.
    pub fn new(reader: R) -> Self {
        Self::with_max_game_bytes(reader, MAX_GAME_BYTES)
    }

    fn with_max_game_bytes(reader: R, max_game_bytes: usize) -> Self {
        Self {
            reader,
            max_game_bytes,
            lines: 0,
            games: 0,
            pending: None,
            finished: false,
        }
    }

    /// The next line with its line break, or `None` at the end. Keeps at most one byte more than a game may
    /// have and drops the rest of a longer line.
    fn read_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut line = Vec::new();
        let mut read_any = false;
        loop {
            let buffer = match self.reader.fill_buf() {
                Ok(buffer) => buffer,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            if buffer.is_empty() {
                break;
            }
            read_any = true;
            let line_break = buffer.iter().position(|&b| b == b'\n');
            let used = line_break.map_or(buffer.len(), |i| i + 1);
            let room = (self.max_game_bytes + 1).saturating_sub(line.len());
            line.extend_from_slice(&buffer[..used.min(room)]);
            self.reader.consume(used);
            if line_break.is_some() {
                break;
            }
        }
        if !read_any {
            return Ok(None);
        }
        self.lines += 1;
        // Joined files have a byte order mark in the middle.
        if line.starts_with(b"\xef\xbb\xbf") {
            line.drain(..3);
        }
        Ok(Some(line))
    }

    fn read_game(&mut self) -> io::Result<Option<RawGame>> {
        let first = loop {
            let next = match self.pending.take() {
                Some(line) => Some(line),
                None => self.read_line()?,
            };
            match next {
                None => return Ok(None),
                // Blank lines and escaped lines between games belong to neither.
                Some(line) if is_blank(&line) || line.starts_with(b"%") => {}
                Some(line) => break line,
            }
        };
        let start_line = self.lines;
        let mut scan = Scan::default();
        let mut too_long = first.len() > self.max_game_bytes;
        scan.line(&first, too_long);
        let mut bytes = first;
        while let Some(line) = self.read_line()? {
            if scan.starts_new_game(&line) {
                self.pending = Some(line);
                break;
            }
            too_long = too_long || bytes.len() + line.len() > self.max_game_bytes;
            scan.line(&line, too_long);
            if too_long {
                bytes = Vec::new();
            } else {
                bytes.extend_from_slice(&line);
            }
        }
        if scan.only_comments() {
            // The file ends with comments after its last game.
            return Ok(None);
        }
        self.games += 1;
        let text = if too_long {
            Err(CoreError::GameTooLong {
                max_bytes: self.max_game_bytes,
            })
        } else {
            bytes.truncate(bytes.trim_ascii_end().len());
            Ok(decode(bytes))
        };
        Ok(Some(RawGame {
            number: self.games,
            line: start_line,
            text,
        }))
    }
}

impl<R: BufRead> Iterator for PgnGames<R> {
    type Item = io::Result<RawGame>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        let game = self.read_game().transpose();
        self.finished = !matches!(game, Some(Ok(_)));
        game
    }
}

impl<R: BufRead> FusedIterator for PgnGames<R> {}

/// How far the current game has come.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Progress {
    /// No moves yet.
    #[default]
    Tags,
    Moves,
    /// The movetext ends with a result.
    Result,
}

/// What the lines of the current game so far say about where it ends.
#[derive(Debug, Default)]
struct Scan {
    /// Names of the tags seen, in lower case, up to the size limit of a game.
    tags: HashSet<Vec<u8>>,
    progress: Progress,
    in_comment: bool,
    /// The last line was blank.
    after_blank: bool,
    /// A blank line came after the last tag or movetext, with at most comments since.
    gap: bool,
}

impl Scan {
    fn starts_new_game(&self, line: &[u8]) -> bool {
        let tag = match Lexer::new(line).next() {
            Some(Token::Tag { name, .. }) => Some(name),
            _ => None,
        };
        if self.in_comment {
            // A comment that never closes must not swallow the rest of the file.
            return self.after_blank && tag.is_some();
        }
        match tag {
            // Blank lines inside one tag section are allowed, so a repeated tag is what shows that a game
            // without moves is over.
            Some(name) => {
                self.progress != Progress::Tags
                    || (self.gap && self.tags.contains(&name.to_ascii_lowercase()))
            }
            None => {
                self.gap
                    && self.progress == Progress::Result
                    && !is_blank(line)
                    && !line.starts_with(b"%")
            }
        }
    }

    fn line(&mut self, line: &[u8], too_long: bool) {
        self.after_blank = is_blank(line);
        if self.after_blank {
            self.gap = true;
            return;
        }
        let mut tokens = Lexer::new(line);
        if self.in_comment {
            let Some(close) = line.iter().position(|&b| b == b'}') else {
                return;
            };
            self.in_comment = false;
            tokens = Lexer::mid_line(&line[close + 1..]);
        }
        for token in tokens {
            match token {
                Token::Tag { name, .. } => {
                    if !too_long || self.tags.is_empty() {
                        self.tags.insert(name.to_ascii_lowercase());
                    }
                }
                Token::Comment(_) => continue,
                Token::OpenComment => {
                    self.in_comment = true;
                    continue;
                }
                Token::Word(word) => {
                    self.progress = match Word::read(word) {
                        Word::Result(_) => Progress::Result,
                        _ => Progress::Moves,
                    };
                }
                Token::StrayClose | Token::VariationStart | Token::VariationEnd => {
                    self.progress = Progress::Moves;
                }
            }
            self.gap = false;
        }
    }

    /// No tag, no movetext, and nothing damaged.
    fn only_comments(&self) -> bool {
        self.tags.is_empty() && self.progress == Progress::Tags && !self.in_comment
    }
}

fn is_blank(line: &[u8]) -> bool {
    line.iter().all(u8::is_ascii_whitespace)
}

/// UTF-8, or else Windows-1252.
fn decode(bytes: Vec<u8>) -> String {
    /// Windows-1252 bytes 0x80 to 0x9F. The five it leaves undefined keep their code, as on the web.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    String::from_utf8(bytes).unwrap_or_else(|e| {
        e.as_bytes()
            .iter()
            .map(|&b| match b {
                0x80..=0x9f => HIGH[usize::from(b - 0x80)],
                _ => char::from(b),
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn split(text: &[u8]) -> Vec<RawGame> {
        PgnGames::new(text).map(Result::unwrap).collect()
    }

    fn texts(text: &str) -> Vec<String> {
        split(text.as_bytes())
            .into_iter()
            .map(|g| g.text.unwrap())
            .collect()
    }

    #[test]
    fn games_keep_their_text_number_and_line() {
        let games = split(
            b"\xef\xbb\xbf\r\n[Event \"A\"]\r\n\r\n1. e4 {two\r\n\r\nlines} *\r\n\r\n\r\n[Event \"B\"]\r\n\r\n1. d4 *\r\n",
        );
        assert_eq!(games.len(), 2);
        assert_eq!(
            games[0].text.as_deref(),
            Ok("[Event \"A\"]\r\n\r\n1. e4 {two\r\n\r\nlines} *")
        );
        assert_eq!((games[0].number, games[0].line), (1, 2));
        assert_eq!((games[1].number, games[1].line), (2, 9));
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_first_game() {
        let games = split(b"\xef\xbb\xbf[Event \"A\"]\n\n1. e4 *\n");
        assert_eq!(games[0].text.as_deref(), Ok("[Event \"A\"]\n\n1. e4 *"));
        assert_eq!(games[0].line, 1);
    }

    #[test]
    fn games_without_tags_end_at_a_result_and_a_blank_line() {
        assert_eq!(
            texts(
                "1. e4 e5 1-0 {resigned}\n\n1. d4\n\n d5 *\n\n; a note\n1. c4 1/2–1/2\n\n{the end}\n"
            ),
            [
                "1. e4 e5 1-0 {resigned}",
                "1. d4\n\n d5 *",
                "; a note\n1. c4 1/2–1/2"
            ]
        );
    }

    #[test]
    fn games_without_moves_end_at_a_repeated_tag() {
        assert_eq!(
            texts("[Event \"A\"]\n\n[White \"X\"]\n\n[Event \"B\"]\n\n1. e4 *\n"),
            ["[Event \"A\"]\n\n[White \"X\"]", "[Event \"B\"]\n\n1. e4 *"]
        );
    }

    #[test]
    fn brackets_in_comments_and_escaped_lines_do_not_split_games() {
        let game = "[Event \"A\"]\n\n1. e4 {\n[%clk 0:01:00]\n[Event \"no\"]\n} e5\n%[Event \"no\"]\n; {\n2. d4 *";
        assert_eq!(texts(game), [game]);
    }

    // Verifies: FR-IMP-07
    #[test]
    fn an_open_comment_does_not_swallow_the_next_game() {
        assert_eq!(
            texts("[Site \"A\"]\n\n1. e4 {open\n\n[Site \"B\"]\n[Event \"B\"]\n\n1. d4 *\n"),
            [
                "[Site \"A\"]\n\n1. e4 {open",
                "[Site \"B\"]\n[Event \"B\"]\n\n1. d4 *"
            ]
        );
        assert_eq!(texts("{never closed"), ["{never closed"]);
    }

    #[test]
    fn untidy_files_are_cut_in_the_right_places() {
        for (text, second) in [
            // Moves on the same line as the tags.
            (
                "[A \"1\"] 1. e4 1-0\n[A \"2\"] 1. d4 *",
                "[A \"2\"] 1. d4 *",
            ),
            // Indented tags, and a line of spaces between them.
            (
                " [A \"1\"]\n  \n\t[B \"1\"]\n\n 1. e4 *\n\n [A \"2\"]\n\n 1. d4 *",
                "[A \"2\"]\n\n 1. d4 *",
            ),
            // Two files with byte order marks, joined.
            (
                "\u{feff}[A \"1\"]\n\n1. e4 *\n\u{feff}[A \"2\"]\n\n*",
                "[A \"2\"]\n\n*",
            ),
            // The result right after a move number or a move.
            ("1. e4 e5 2.1-0\n\n1. d4 *", "1. d4 *"),
            ("1. e4 e5*\n\n1. d4 *", "1. d4 *"),
            // A comment between two games, before tags.
            (
                "[A \"1\"]\n\n1. e4 *\n\n{two}\n[A \"2\"]\n\n*",
                "{two}\n[A \"2\"]\n\n*",
            ),
        ] {
            let games = texts(text);
            assert_eq!(games.len(), 2, "{text:?} gave {games:?}");
            assert_eq!(games[1].trim_start(), second);
        }
        assert_eq!(split(b"1. e4 e5 \xbd-\xbd\n\n1. d4 d5 1-0").len(), 2);
    }

    #[test]
    fn many_tags_take_neither_much_time_nor_memory() {
        use std::fmt::Write as _;
        let mut text = String::new();
        for i in 0..200_000 {
            write!(text, "[a{i} \"\"]\n\n").unwrap();
        }
        assert_eq!(split(text.as_bytes()).len(), 1);
    }

    // Verifies: FR-IMP-07
    #[test]
    fn a_game_that_is_too_long_is_reported_and_the_next_one_is_read() {
        let long_line = format!("[Event \"A\"]\n\n1. e4 {{{}}} *", "x".repeat(500));
        let many_lines = format!("[Event \"B\"]\n\n{}*", "1. e4 e5\n".repeat(50));
        let text = format!("{long_line}\n\n{many_lines}\n\n[Event \"C\"]\n\n1. c4 *\n");
        let games: Vec<_> = PgnGames::with_max_game_bytes(text.as_bytes(), 100)
            .map(Result::unwrap)
            .collect();
        assert_eq!(games.len(), 3);
        for game in &games[..2] {
            assert_eq!(game.parse(), Err(CoreError::GameTooLong { max_bytes: 100 }));
        }
        assert_eq!(games[2].text.as_deref(), Ok("[Event \"C\"]\n\n1. c4 *"));
    }

    // Verifies: NFR-COMP-02
    #[test]
    fn text_that_is_not_utf8_is_read_as_windows_1252() {
        let games = split(
            b"[White \"M\xfcller\"]\n[Event \"\x80\x9f\"]\n\n*\n\n[White \"M\xc3\xbcller\"]\n\n*\n",
        );
        assert_eq!(
            games[0].text.as_deref(),
            Ok("[White \"Müller\"]\n[Event \"€Ÿ\"]\n\n*")
        );
        assert_eq!(games[1].text.as_deref(), Ok("[White \"Müller\"]\n\n*"));
    }

    #[test]
    fn a_failing_reader_ends_the_games_with_an_error() {
        struct Failing;
        impl io::Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("disk removed"))
            }
        }
        let good = io::Read::chain(&b"[Event \"A\"]\n\n*\n\n[Event \"B\"]\n"[..], Failing);
        let mut games = PgnGames::new(io::BufReader::new(good));
        assert!(games.next().unwrap().is_ok());
        assert_eq!(
            games.next().unwrap().unwrap_err().to_string(),
            "disk removed"
        );
        assert!(games.next().is_none());
    }

    proptest! {
        // Verifies: NFR-REL-07
        #[test]
        fn any_bytes_are_split_and_parsed_without_panicking(
            bytes in proptest::collection::vec(any::<u8>(), 0..400),
        ) {
            for game in split(&bytes) {
                let _ = game.parse();
            }
        }

        // Verifies: NFR-REL-07
        #[test]
        fn pgn_like_text_is_split_without_losing_games(
            tokens in proptest::collection::vec(
                prop_oneof![
                    Just("[Event \"x\"]\n"), Just("[FEN \""), Just("[Variant \"Atomic\"]\n"), Just("1. e4 "),
                    Just("e5 "), Just("{ [%clk "), Just("} "), Just("( "), Just(") "), Just("; "), Just("1-0 "),
                    Just("\n"), Just("\n\n"), Just("\r\n\r\n"), Just("Nf"), Just("½-½"),
                ],
                0..60,
            )
        ) {
            let text = tokens.concat();
            let games = split(text.as_bytes());
            let without_space = |t: &str| t.split_whitespace().collect::<String>();
            let joined: String = games.iter().map(|g| without_space(g.text.as_ref().unwrap())).collect();
            // Only comments after the last game are left out.
            let text = without_space(&text);
            let left_out = text.strip_prefix(&joined);
            prop_assert!(matches!(left_out.map(|t| t.chars().next()), Some(None | Some(';' | '{'))), "{joined}");
            for game in games {
                let _ = game.parse();
            }
        }
    }
}
