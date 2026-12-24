//! Splits PGN text into games, one at a time, so a file of any size needs memory for one game only.

use std::{
    collections::HashSet,
    io::{self, BufRead},
    iter::FusedIterator,
};

use crate::{
    CoreError, ParsedGame,
    pgn::{parse_game, text_of, unescape},
    pgn_lexer::{BYTE_ORDER_MARK, Lexer, Token, Word, is_whole_tag},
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

    /// The names in the `White` and `Black` tags, without checking the game. Leaves out names that aren't known.
    pub fn players(&self) -> Vec<String> {
        let text = self.text.as_deref().unwrap_or_default();
        Lexer::new(text.as_bytes())
            .map_while(|token| match token {
                Token::Tag { name, value } => Some((name, value)),
                _ => None,
            })
            .filter(|(name, _)| matches!(*name, b"White" | b"Black"))
            .map(|(_, value)| unescape(&text_of(value)).trim().to_owned())
            .filter(|player| !player.is_empty() && player != "?")
            .collect()
    }
}

/// The games of a PGN file, in order. Holds one game in memory at a time.
///
/// A game starts at a tag section, or, for games without tags, after a blank line that follows a result or comes
/// before move 1. The text is cut before it is checked, so a broken game does not hide the ones after it. A
/// comment that never closes ends at the next complete tag that follows a blank line. Text that is not UTF-8 is
/// read as Windows-1252, which older chess programs write. Text without a tag, a move or a result is no game and is
/// left out.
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
    pending: Option<Line>,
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
    /// have, and of the rest only what tells where the game ends.
    fn read_line(&mut self) -> io::Result<Option<Line>> {
        let mut line = Vec::new();
        let mut dropped = Dropped::default();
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
            let (kept, rest) = buffer[..used].split_at(used.min(room));
            line.extend_from_slice(kept);
            dropped.add(rest);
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
        if line.starts_with(BYTE_ORDER_MARK) {
            line.drain(..BYTE_ORDER_MARK.len());
        }
        Ok(Some(Line {
            text: line,
            start: 0,
            dropped,
        }))
    }

    fn read_game(&mut self) -> io::Result<Option<RawGame>> {
        loop {
            match self.read_part()? {
                None => return Ok(None),
                Some(Part::NoGame) => {}
                Some(Part::Game(game)) => return Ok(Some(game)),
            }
        }
    }

    /// Reads up to where the next game starts.
    fn read_part(&mut self) -> io::Result<Option<Part>> {
        let first = loop {
            let next = match self.pending.take() {
                Some(line) => Some(line),
                None => self.read_line()?,
            };
            match next {
                None => return Ok(None),
                // Blank lines and escaped lines between games belong to neither.
                Some(line) if is_blank(line.rest()) || line.rest().starts_with(b"%") => {}
                Some(line) => break line,
            }
        };
        let start_line = self.lines;
        let mut scan = Scan::default();
        let mut bytes = Vec::new();
        let mut too_long = false;
        let mut next = Some(first);
        while let Some(line) = next {
            if scan.starts_new_game(line.rest()) {
                self.pending = Some(line);
                break;
            }
            let joined = scan.line(&line, too_long);
            let part = &line.rest()[..joined.unwrap_or(line.rest().len())];
            too_long = too_long || bytes.len() + part.len() > self.max_game_bytes;
            if too_long {
                bytes = Vec::new();
            } else {
                bytes.extend_from_slice(part);
            }
            if let Some(joined) = joined {
                self.pending = Some(Line {
                    start: line.start + joined,
                    ..line
                });
                break;
            }
            next = self.read_line()?;
        }
        if !scan.is_game() {
            return Ok(Some(Part::NoGame));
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
        Ok(Some(Part::Game(RawGame {
            number: self.games,
            line: start_line,
            text,
        })))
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

/// What stands in the file up to where the next game starts.
enum Part {
    Game(RawGame),
    /// Comments after the last game, or text that has nothing to do with chess, such as a letter.
    NoGame,
}

/// One line of the file.
#[derive(Debug)]
struct Line {
    text: Vec<u8>,
    /// Where the part that is not read yet starts. More than 0 when games are joined on one line.
    start: usize,
    dropped: Dropped,
}

impl Line {
    fn rest(&self) -> &[u8] {
        &self.text[self.start..]
    }
}

/// What is remembered of the part of a line that is too long to keep.
#[derive(Debug, Default)]
struct Dropped {
    /// The last `{` or `}`.
    brace: Option<u8>,
    /// The last bytes after that.
    end: Vec<u8>,
}

impl Dropped {
    /// Enough for a result and the spaces and line break after it.
    const END_BYTES: usize = 64;

    fn add(&mut self, mut bytes: &[u8]) {
        if let Some(brace) = bytes.iter().rposition(|b| matches!(b, b'{' | b'}')) {
            self.brace = Some(bytes[brace]);
            self.end.clear();
            bytes = &bytes[brace + 1..];
        }
        let last = &bytes[bytes.len().saturating_sub(Self::END_BYTES)..];
        self.end.extend_from_slice(last);
        self.end
            .drain(..self.end.len().saturating_sub(Self::END_BYTES));
    }
}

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

/// What the words outside tags and comments are.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Movetext {
    /// There are none, or they could be anything.
    #[default]
    Unknown,
    /// There is a move, or a result other than `*`, which also starts the lines of many lists.
    Chess,
}

/// What the lines of the current game so far say about where it ends.
#[derive(Debug, Default)]
struct Scan {
    /// Names of the tags seen, in lower case, up to the size limit of a game.
    tags: HashSet<Vec<u8>>,
    progress: Progress,
    movetext: Movetext,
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
            return self.after_blank && is_whole_tag(line.trim_ascii_start());
        }
        match tag {
            // Blank lines inside one tag section are allowed, so a repeated tag is what shows that a game
            // without moves is over.
            Some(name) => {
                self.progress != Progress::Tags
                    || (self.gap && self.tags.contains(&name.to_ascii_lowercase()))
            }
            None if !self.gap || is_blank(line) || line.starts_with(b"%") => false,
            None => match self.progress {
                Progress::Tags => false,
                Progress::Moves => is_move_one(line),
                Progress::Result => true,
            },
        }
    }

    /// Takes in a line of the current game. If another game starts in the middle of it, which happens when files
    /// without a last line break are joined, returns where.
    fn line(&mut self, line: &Line, too_long: bool) -> Option<usize> {
        let dropped = &line.dropped;
        let line = line.rest();
        self.after_blank = is_blank(line);
        if self.after_blank {
            self.gap = true;
            return None;
        }
        let tokens = if self.in_comment {
            let close = line.iter().position(|&b| b == b'}');
            self.in_comment = close.is_none();
            close.map(|close| Lexer::mid_line(&line[close + 1..]))
        } else {
            Some(Lexer::new(line))
        };
        if let Some(tokens) = tokens
            && let Some(rest) = self.tokens(tokens, too_long)
        {
            return Some(line.len() - rest);
        }
        if let Some(brace) = dropped.brace {
            self.in_comment = brace == b'{';
        }
        if !self.in_comment {
            self.tokens(Lexer::mid_line(&dropped.end), too_long);
        }
        None
    }

    /// Takes in tokens. Stops at a complete tag right after a result and returns how many bytes are left there.
    fn tokens(&mut self, mut tokens: Lexer<'_>, too_long: bool) -> Option<usize> {
        while let Some(token) = tokens.next() {
            match token {
                Token::Tag { name, .. } => {
                    if !too_long || self.tags.is_empty() {
                        self.tags.insert(name.to_ascii_lowercase());
                    }
                }
                Token::Comment(_) | Token::Glyph(_) => continue,
                Token::OpenComment => {
                    self.in_comment = true;
                    continue;
                }
                Token::Word(word) => {
                    let word = Word::read(word);
                    match word {
                        Word::Move(_) => self.movetext = Movetext::Chess,
                        Word::Result(result) if result != "*" => self.movetext = Movetext::Chess,
                        _ => {}
                    }
                    self.progress = match word {
                        Word::Result(_) => Progress::Result,
                        _ => Progress::Moves,
                    };
                }
                Token::StrayClose | Token::VariationStart | Token::VariationEnd => {
                    self.progress = Progress::Moves;
                }
            }
            self.gap = false;
            if self.progress == Progress::Result
                && let Some(rest) = tokens.bytes_from_whole_tag()
            {
                return Some(rest);
            }
        }
        None
    }

    /// Whether this is a game, maybe a damaged one: it has a tag, a move, a result or an open comment.
    fn is_game(&self) -> bool {
        !self.tags.is_empty()
            || self.movetext == Movetext::Chess
            || self.progress == Progress::Result
            || self.in_comment
    }
}

fn is_blank(line: &[u8]) -> bool {
    line.iter().all(u8::is_ascii_whitespace)
}

/// Whether the line starts with `1.`, but not with `1...`.
fn is_move_one(line: &[u8]) -> bool {
    line.trim_ascii_start()
        .strip_prefix(b"1.")
        .is_some_and(|after| after.first() != Some(&b'.'))
}

/// UTF-8, or else Windows-1252. Text that has other UTF-8 letters is UTF-8 with damaged bytes.
fn decode(bytes: Vec<u8>) -> String {
    /// Windows-1252 bytes 0x80 to 0x9F. The five it leaves undefined keep their code, as on the web.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    if bytes.is_ascii() || bytes.utf8_chunks().any(|chunk| !chunk.valid().is_ascii()) {
        return String::from_utf8(bytes)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    }
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9f => HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_are_read_without_checking_the_game() {
        let players = |text: &str| {
            let game = PgnGames::new(text.as_bytes()).next().unwrap().unwrap();
            game.players()
        };
        assert_eq!(
            players("[White \"A \\\"Ace\\\" B\"]\n[Black \" Bob \"]\n\n1. e9 *"),
            ["A \"Ace\" B", "Bob"]
        );
        assert_eq!(players("[White \"?\"]\n[Black \"\"]\n\n1. e4 *"), [""; 0]);
        assert_eq!(players("1. e4 *"), [""; 0]);
    }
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

    // Verifies: FR-IMP-07
    #[test]
    fn text_without_chess_is_no_game() {
        for text in [
            "Dear Ann,\n\nthank you for the game.\n1. Bring the clock\n\n1. Bring a pen",
            "* milk\n* bread",
            "{a note}",
            "",
        ] {
            assert_eq!(texts(text), [""; 0], "{text:?}");
        }
        let around = "My games of 2026\n\n[Event \"A\"]\n\n1. e9 *\n\nThat was all.\n";
        assert_eq!(texts(around), ["[Event \"A\"]\n\n1. e9 *"]);
        // Nothing in it can be read but the result, so it is a damaged game.
        assert_eq!(texts("1. e9 xx 1-0"), ["1. e9 xx 1-0"]);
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
            // Files without a last line break, joined.
            (
                "[A \"1\"]\n\n1. e4 1-0[A \"2\"]\n[B \"2\"]\n\n*",
                "[A \"2\"]\n[B \"2\"]\n\n*",
            ),
            ("1. e4 {a} 1-0\u{feff}[A \"2\"]\n\n*", "[A \"2\"]\n\n*"),
            // No result, and the moves start again.
            ("1. e4 e5\n\n1. d4 d5 1-0", "1. d4 d5 1-0"),
            // A space after the bracket.
            (
                "[ A \"1\" ]\n\n1. e4 *\n[ A \"2\" ]\n\n*",
                "[ A \"2\" ]\n\n*",
            ),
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
    fn a_bracket_in_a_long_comment_does_not_end_the_game() {
        let text =
            "[Event \"A\"]\n\n1. e4 {A note.\n\n[Kasparov] liked d4, 1-0 [Event \"x\"].} e5 1-0";
        let games = split(text.as_bytes());
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].parse().unwrap().moves.len(), 2);
    }

    // Verifies: FR-IMP-07
    #[test]
    fn a_line_that_is_too_long_does_not_hide_the_next_game() {
        let note = "x".repeat(500);
        for (text, count) in [
            (
                format!("1. e4 {{{note}}} *\n[A \"2\"]\n\n1. d4 *\n[A \"3\"]\n\n*"),
                3,
            ),
            (format!("1. e4 {{{note}}} 1-0\n\n1. d4 *"), 2),
            (
                format!("1. e4 {{a}} {note} {{b\n[A \"2\"]\n}} *\n\n1. d4 *"),
                2,
            ),
        ] {
            let games: Vec<_> = PgnGames::with_max_game_bytes(text.as_bytes(), 100)
                .map(Result::unwrap)
                .collect();
            assert_eq!(games.len(), count, "{text}");
            assert!(games[0].text.is_err());
            assert!(games[1..].iter().all(|g| g.parse().is_ok()));
        }
    }

    #[test]
    fn one_damaged_byte_does_not_change_other_letters() {
        let games = split(b"[White \"M\xc3\xbcller\"]\n[Event \"caf\xc3\"]\n\n*");
        assert_eq!(
            games[0].text.as_ref().unwrap(),
            "[White \"Müller\"]\n[Event \"caf\u{fffd}\"]\n\n*"
        );
    }

    // Verifies: NFR-REL-07
    #[test]
    fn a_line_of_joined_games_is_not_read_again_for_each_game() {
        for (piece, games) in [
            ("*[A ", 0),
            ("*[A \"x\" ", 0),
            ("*[A \"", 0),
            ("*[A \"x\"]", 100_001),
        ] {
            let text = piece.repeat(if games == 0 { 200_000 } else { 100_000 });
            let started = std::time::Instant::now();
            assert_eq!(split(text.as_bytes()).len(), games, "{piece:?}");
            assert!(started.elapsed().as_secs() < 5, "{piece:?}");
        }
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
    fn a_game_of_the_greatest_length_is_read() {
        let game = b"[Event \"A\"]\n\n1. e4 *";
        let read = |max| {
            let mut games = PgnGames::with_max_game_bytes(&game[..], max);
            games.next().unwrap().unwrap().text
        };
        assert!(read(game.len()).is_ok());
        assert!(read(game.len() - 1).is_err());
    }

    #[test]
    fn an_interrupted_read_is_tried_again() {
        struct Interrupted(bool);
        impl io::Read for Interrupted {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                if std::mem::replace(&mut self.0, true) {
                    Ok(0)
                } else {
                    Err(io::ErrorKind::Interrupted.into())
                }
            }
        }
        let reader = io::Read::chain(Interrupted(false), &b"1. e4 *"[..]);
        let mut games = PgnGames::new(io::BufReader::new(reader));
        assert!(games.next().unwrap().is_ok());
        assert!(games.next().is_none());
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
            let line_starts: Vec<usize> =
                std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
            let mut left_out = String::new();
            let mut end = 0;
            for game in &games {
                let game_text = game.text.as_ref().unwrap();
                let from = end.max(line_starts[usize::try_from(game.line).unwrap() - 1]);
                let start = from + text[from..].find(game_text).unwrap();
                left_out.push_str(&text[end..start]);
                end = start + game_text.len();
            }
            left_out.push_str(&text[end..]);
            // Comments and damaged text without a game are left out, but nothing that belongs to a game.
            for token in Lexer::new(left_out.as_bytes()) {
                let is_chess = match token {
                    Token::Tag { .. } | Token::OpenComment => true,
                    Token::Word(word) => matches!(Word::read(word), Word::Move(_) | Word::Result(_)),
                    _ => false,
                };
                prop_assert!(!is_chess, "{left_out:?}");
            }
            for game in games {
                let _ = game.parse();
            }
        }
    }
}
