use serde::Serialize;
use shakmaty::{CastlingMode, Chess, Position, san::SanPlus, uci::UciMove};

use crate::{
    CoreError,
    pgn_lexer::{Lexer, Token, Word},
    position::{STARTING_FEN, key_of, outcome_text, parse_position, to_fen},
};

/// One half-move of a parsed game's main line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ply {
    /// The move in standard algebraic notation with check suffix, e.g. `Nf3+`.
    pub san: String,
    /// The move in UCI notation, e.g. `g1f3`; castling is the king's move, e.g. `e1g1`.
    pub uci: String,
    /// Zobrist key of the position after the move. [`ParsedGame::fen_at`] gives the position itself.
    pub key_after: u64,
    /// Clock time left after the move in milliseconds, from a `[%clk h:mm:ss]` comment.
    pub clock_ms: Option<u64>,
}

/// A game's headers and validated main line. [`GameTree`](crate::GameTree) reads the side lines and comments too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ParsedGame {
    /// Tag pairs in file order, e.g. `("White", "Carlsen")`.
    pub headers: Vec<(String, String)>,
    /// The position the game starts from: the `FEN` tag, or the standard starting position.
    pub start_fen: String,
    /// Zobrist key of the start position, comparable with [`Ply::key_after`].
    pub start_key: u64,
    /// The main line, one entry per half-move.
    pub moves: Vec<Ply>,
    /// `1-0`, `0-1`, `1/2-1/2` or `*`.
    pub result: String,
}

impl ParsedGame {
    /// Value of the first header with this name, compared case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        find_header(&self.headers, name)
    }

    /// The position after `ply` half-moves, as FEN: 0 is the start position. Replays the game up to there.
    /// `None` if the game is shorter.
    pub fn fen_at(&self, ply: usize) -> Option<String> {
        let mut pos = parse_position(&self.start_fen).ok()?;
        for played in self.moves.get(..ply)? {
            let uci: UciMove = played.uci.parse().ok()?;
            pos.play_unchecked(uci.to_move(&pos).ok()?);
        }
        Some(to_fen(&pos))
    }

    /// Every position of the main line as FEN, the start position first. Ends early if a move can't be played, which
    /// never happens in a game that was read.
    pub fn fens(&self) -> Vec<String> {
        let Ok(mut pos) = parse_position(&self.start_fen) else {
            return Vec::new();
        };
        let mut fens = Vec::with_capacity(self.moves.len() + 1);
        fens.push(to_fen(&pos));
        for played in &self.moves {
            let Some(m) = played
                .uci
                .parse::<UciMove>()
                .ok()
                .and_then(|uci| uci.to_move(&pos).ok())
            else {
                break;
            };
            pos.play_unchecked(m);
            fens.push(to_fen(&pos));
        }
        fens
    }

    /// The keys of its positions, the start position first, as [`theory`](crate::theory) reads them.
    pub fn keys(&self) -> impl Iterator<Item = u64> {
        std::iter::once(self.start_key).chain(self.moves.iter().map(|ply| ply.key_after))
    }
}

/// Reads one game, cut out of a file by [`PgnGames`](crate::PgnGames).
///
/// Anything in the main line that is not a move is an error, so a damaged game is never stored with moves
/// missing.
pub(crate) fn parse_game(text: &str) -> Result<ParsedGame, CoreError> {
    let mut headers = Vec::new();
    let mut main_line: Option<MainLine> = None;
    // Variations are skipped. This is how deep inside them the text is.
    let mut depth = 0_usize;
    for token in Lexer::new(text.as_bytes()) {
        if let Token::Tag { name, value } = token {
            if main_line.is_some() {
                return Err(damaged("another game follows"));
            }
            headers.push((text_of(name), unescape(&text_of(value))));
            continue;
        }
        if let Token::Glyph(_) = token {
            continue;
        }
        if let Token::Comment(comment) = token {
            if let Some(line) = &mut main_line
                && depth == 0
            {
                line.comment(&text_of(comment));
            }
            continue;
        }
        let line = match &mut main_line {
            Some(line) => line,
            None => main_line.insert(MainLine::start(&headers)?),
        };
        match token {
            Token::OpenComment => return Err(damaged("a comment never closes")),
            Token::StrayClose => return Err(damaged("a comment closes that never opened")),
            Token::VariationStart => depth += 1,
            Token::VariationEnd => depth = depth.saturating_sub(1),
            Token::Word(word) if depth == 0 => line.word(word)?,
            Token::Word(_) | Token::Tag { .. } | Token::Comment(_) | Token::Glyph(_) => {}
        }
    }
    if depth > 0 {
        return Err(damaged("a variation never closes"));
    }
    let line = match main_line {
        Some(line) => line,
        None => MainLine::start(&headers)?,
    };
    if headers.is_empty() && line.moves.is_empty() {
        return Err(damaged("it has no tags and no moves"));
    }
    Ok(line.finish(headers))
}

pub(crate) fn damaged(why: &str) -> CoreError {
    CoreError::InvalidPgn(why.to_owned())
}

pub(crate) fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A tag value without the backslashes before quotes and backslashes.
pub(crate) fn unescape(value: &str) -> String {
    let mut chars = value.chars().peekable();
    let mut plain = String::with_capacity(value.len());
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some(&escaped @ ('"' | '\\'))) => {
                plain.push(escaped);
                chars.next();
            }
            _ => plain.push(c),
        }
    }
    plain
}

pub(crate) fn find_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

/// Whether a `Variant` tag names standard chess. Lichess writes `From Position` for standard chess from a
/// position other than the usual one.
pub(crate) fn is_standard_chess(variant: &str) -> bool {
    ["", "?", "standard", "chess", "normal", "from position"]
        .contains(&variant.trim().to_ascii_lowercase().as_str())
}

/// The main line while it is read.
struct MainLine {
    start_fen: String,
    start_key: u64,
    pos: Chess,
    moves: Vec<Ply>,
    result: Option<&'static str>,
}

impl MainLine {
    fn start(headers: &[(String, String)]) -> Result<Self, CoreError> {
        if let Some(variant) = find_header(headers, "Variant")
            && !is_standard_chess(variant)
        {
            return Err(CoreError::UnsupportedVariant(variant.to_owned()));
        }
        let start_fen = find_header(headers, "FEN").unwrap_or(STARTING_FEN);
        let pos = parse_position(start_fen)?;
        Ok(Self {
            start_fen: start_fen.to_owned(),
            start_key: key_of(&pos),
            pos,
            moves: Vec::new(),
            result: None,
        })
    }

    fn word(&mut self, word: &[u8]) -> Result<(), CoreError> {
        match Word::read(word) {
            Word::Move(_) if self.result.is_some() => {
                return Err(damaged("moves follow the result"));
            }
            Word::Move(san_plus) => {
                let m = san_plus
                    .san
                    .to_move(&self.pos)
                    .map_err(|_| CoreError::IllegalMove {
                        mv: san_plus.to_string(),
                        fen: to_fen(&self.pos),
                    })?;
                let san = SanPlus::from_move_and_play_unchecked(&mut self.pos, m).to_string();
                self.moves.push(Ply {
                    san,
                    uci: UciMove::from_move(m, CastlingMode::Standard).to_string(),
                    key_after: key_of(&self.pos),
                    clock_ms: None,
                });
            }
            Word::Result(result) => self.result = Some(result),
            Word::Nothing => {}
            Word::Unreadable => {
                return Err(CoreError::InvalidMove(
                    text_of(word).chars().take(20).collect(),
                ));
            }
        }
        Ok(())
    }

    fn comment(&mut self, comment: &str) {
        if let Some(last) = self.moves.last_mut()
            && let Some(ms) = parse_clock(comment)
        {
            last.clock_ms = Some(ms);
        }
    }

    fn finish(self, headers: Vec<(String, String)>) -> ParsedGame {
        let mut result = self.result.unwrap_or("*").to_owned();
        if result == "*" {
            // Fall back to the Result header, then to the final position.
            // The tag can hold anything, such as `?`.
            if let Some(header) = find_header(&headers, "Result")
                && let Word::Result(header) = Word::read(header.trim().as_bytes())
            {
                header.clone_into(&mut result);
            }
            if result == "*" && self.pos.is_game_over() {
                outcome_text(self.pos.outcome()).clone_into(&mut result);
            }
        }
        ParsedGame {
            headers,
            start_fen: self.start_fen,
            start_key: self.start_key,
            moves: self.moves,
            result,
        }
    }
}

/// Parse a `[%clk h:mm:ss(.f)]` annotation into milliseconds.
///
/// Comments are untrusted text, so anything that is not plain digits, has
/// minutes or seconds of 60 or more, or does not fit in a `u64` of
/// milliseconds yields `None` instead of a guessed or wrapped value.
fn parse_clock(comment: &str) -> Option<u64> {
    let start = comment.find("[%clk")? + "[%clk".len();
    let rest = comment.get(start..)?.trim_start();
    let end = rest.find(']')?;
    let fields: Vec<&str> = rest.get(..end)?.trim().split(':').collect();
    let (hours, mins, secs) = match fields.as_slice() {
        [h, m, s] => (whole_number(h)?, whole_number(m)?, *s),
        [m, s] => (0, whole_number(m)?, *s),
        [s] => (0, 0, *s),
        _ => return None,
    };
    if fields.len() == 3 && mins >= 60 {
        return None;
    }
    hours
        .checked_mul(3_600_000)?
        .checked_add(mins.checked_mul(60_000)?)?
        .checked_add(seconds_ms(secs)?)
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// A non-negative integer written with ASCII digits only.
fn whole_number(text: &str) -> Option<u64> {
    if is_digits(text) {
        text.parse().ok()
    } else {
        None
    }
}

/// Seconds below 60 with an optional fraction, e.g. `07` or `58.5`, in milliseconds.
fn seconds_ms(text: &str) -> Option<u64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
    if !is_digits(whole) || !is_digits(fraction) {
        return None;
    }
    let secs: f64 = text.parse().ok()?;
    if secs >= 60.0 {
        return None;
    }
    // In range: 0 <= secs < 60, so the product is at most 60 000.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some((secs * 1000.0).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PgnGames;
    use proptest::prelude::*;

    fn parse_pgn(text: &str) -> Vec<Result<ParsedGame, CoreError>> {
        PgnGames::new(text.as_bytes())
            .map(|game| game.unwrap().parse())
            .collect()
    }

    const SAMPLE: &str = r#"[Event "Casual"]
[White "Alice"]
[Black "Bob"]
[Result "1-0"]

1. e4 { [%clk 0:05:00] } e5 { [%clk 0:04:58.5] } 2. Bc4 Nc6 (2... Nf6 3. d3) 3. Qh5 Nf6?? 4. Qxf7# 1-0

[Event "Broken"]
[Result "*"]

1. e4 e4 *

[Event "From position"]
[FEN "4k3/8/8/8/8/8/8/4K2R w K - 0 1"]
[SetUp "1"]

1. O-O *
"#;

    #[test]
    fn parses_multiple_games_independently() {
        let games = parse_pgn(SAMPLE);
        assert_eq!(games.len(), 3);

        let g = games[0].as_ref().unwrap();
        assert_eq!(g.header("white"), Some("Alice"));
        assert_eq!(g.moves.len(), 7);
        assert_eq!(g.moves[6].san, "Qxf7#");
        assert_eq!(g.result, "1-0");
        assert_eq!(g.moves[0].clock_ms, Some(300_000));
        assert_eq!(g.moves[1].clock_ms, Some(298_500));
        let fens = g.fens();
        assert_eq!(fens.len(), 8);
        assert!(
            fens.iter()
                .enumerate()
                .all(|(ply, fen)| g.fen_at(ply).as_ref() == Some(fen))
        );
        assert_eq!(g.keys().last(), crate::position_key(&fens[7]).ok());

        assert!(matches!(games[1], Err(CoreError::IllegalMove { .. })));

        let g = games[2].as_ref().unwrap();
        assert_eq!(g.moves[0].uci, "e1g1");
        assert_eq!(g.start_key, crate::position_key(&g.start_fen).unwrap());
    }

    #[test]
    fn a_missing_result_comes_from_the_tag_or_the_last_position() {
        let result = |pgn: &str| parse_pgn(pgn)[0].as_ref().unwrap().result.clone();
        let mate = "1. f3 e5 2. g4 Qh4#";
        assert_eq!(result(mate), "0-1");
        assert_eq!(result(&format!("[Result \"?\"]\n\n{mate}")), "0-1");
        assert_eq!(result(&format!("[Result \"1-0\"]\n\n{mate}")), "1-0");
        assert_eq!(result("1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7#"), "1-0");
        let stalemate = "[FEN \"7k/8/5KQ1/8/8/8/8/8 w - - 0 1\"]\n\n1. Qf7";
        assert_eq!(result(stalemate), "1/2-1/2");
        assert_eq!(result("1. e4 e5"), "*");
        assert_eq!(result("[Result \"0-1\"]\n\n1. e4 e5"), "0-1");
    }

    // Verifies: FR-IMP-12
    #[test]
    fn clock_parser_handles_edge_cases() {
        assert_eq!(parse_clock("[%clk 1:00:00]"), Some(3_600_000));
        assert_eq!(parse_clock("text [%clk 0:00:09.9] more"), Some(9_900));
        assert_eq!(parse_clock("[%clk 2:05]"), Some(125_000));
        assert_eq!(parse_clock("[%clk 90:00]"), Some(5_400_000), "no hours");
        assert_eq!(parse_clock("[%clk 7.5]"), Some(7_500));
        assert_eq!(parse_clock("[%clk 0:00:99]"), None);
        assert_eq!(parse_clock("no clock"), None);
    }

    // Verifies: FR-IMP-12
    #[test]
    fn clock_parser_rejects_out_of_range_values() {
        assert_eq!(parse_clock("[%clk 18446744073709551615:00:00]"), None);
        assert_eq!(parse_clock("[%clk 5124095576030431:00:00]"), None);
        assert_eq!(parse_clock("[%clk 0:18446744073709551615:00]"), None);
        assert_eq!(parse_clock("[%clk 0:99:00]"), None, "minutes past 59");
        assert_eq!(parse_clock("[%clk 1:2:3:4]"), None, "too many fields");
        for bad in ["inf", "NaN", "1e1", "-0", "+5", "", "1.2.3"] {
            assert_eq!(parse_clock(&format!("[%clk 0:00:{bad}]")), None, "{bad}");
        }
    }

    // Verifies: FR-IMP-12
    #[test]
    fn huge_clock_in_a_game_is_ignored() {
        let games = parse_pgn("1. e4 { [%clk 99999999999999:00:00] } e5 { [%clk 0:00:07] } *");
        let g = games[0].as_ref().unwrap();
        assert_eq!(g.moves[0].clock_ms, None);
        assert_eq!(g.moves[1].clock_ms, Some(7_000));
    }

    #[test]
    fn fens_are_rebuilt_from_the_moves() {
        let games = parse_pgn(SAMPLE);
        for g in [games[0].as_ref().unwrap(), games[2].as_ref().unwrap()] {
            for (i, played) in g.moves.iter().enumerate() {
                let fen = g.fen_at(i + 1).unwrap();
                assert_eq!(crate::position_key(&fen).unwrap(), played.key_after);
            }
            assert_eq!(g.fen_at(g.moves.len() + 1), None);
        }
        let first = games[0].as_ref().unwrap();
        assert_eq!(first.fen_at(0).as_deref(), Some(STARTING_FEN));
        assert_eq!(
            first.fen_at(1).as_deref(),
            Some("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1")
        );
    }

    #[test]
    fn long_tags_and_comments_are_read_whole() {
        let long = "x".repeat(40_000);
        let games = parse_pgn(&format!(
            "[Event \"{long}\"]\n\n1. d4 {{{long} [%clk 0:00:07]}} *\n\n[Event \"C\"]\n\n1. c4 *\n"
        ));
        assert_eq!(games.len(), 2);
        let g = games[0].as_ref().unwrap();
        assert_eq!(g.header("Event"), Some(long.as_str()));
        assert_eq!(g.moves[0].clock_ms, Some(7_000));
    }

    #[test]
    fn blank_lines_and_odd_signs_do_not_cut_a_game_short() {
        let games = parse_pgn(
            "[Event \"A\"]\n\n1.e4 e5 $14\n\n2. Nf3!? ; good\n\n (2. f4\n\n exf4) 2...Nc6 +-\r\n\r\n\r\n3. 0-0?? e.p. ½-½\n",
        );
        assert_eq!(games.len(), 1);
        assert!(
            matches!(&games[0], Err(CoreError::IllegalMove { mv, .. }) if mv == "O-O"),
            "{games:?}"
        );
        let games = parse_pgn(
            "1.e4 e5 $14\n\n2. Nf3!? ; good\n\n (2. f4\n\n exf4) 2...Nc6 +-\r\n\r\n3. Bc4 a6 4. 0-0 1–0",
        );
        let g = games[0].as_ref().unwrap();
        assert_eq!(g.moves.len(), 7);
        assert_eq!(g.result, "1-0");
    }

    // Verifies: FR-IMP-07
    #[test]
    fn damage_is_reported_instead_of_dropping_moves() {
        for (movetext, reason) in [
            ("1. e4 e5 2. Nf9 1-0", CoreError::InvalidMove("Nf9".into())),
            ("1. e4 garbage", CoreError::InvalidMove("garbage".into())),
            (
                "1. e4 (1. d4 d5 e5 2. Nf3 1-0",
                CoreError::InvalidPgn("a variation never closes".into()),
            ),
            (
                "1. e4 {a {b}}e5 1-0",
                CoreError::InvalidPgn("a comment closes that never opened".into()),
            ),
            (
                "1. e4 1-0 e5",
                CoreError::InvalidPgn("moves follow the result".into()),
            ),
        ] {
            let games = parse_pgn(&format!(
                "[Event \"A\"]\n\n{movetext}\n\n[Event \"B\"]\n\n1. d4 *"
            ));
            assert_eq!(games.len(), 2, "{movetext}");
            assert_eq!(games[0], Err(reason));
            assert!(games[1].is_ok());
        }
    }

    // Verifies: FR-IMP-07
    #[test]
    fn a_pass_is_not_a_legal_move() {
        for pass in ["--", "Z0"] {
            let games = parse_pgn(&format!("1. e4 e5 2. {pass} d5 1-0"));
            assert!(matches!(games[0], Err(CoreError::IllegalMove { .. })));
        }
    }

    // Verifies: FR-IMP-07
    #[test]
    fn a_game_without_moves_does_not_lend_its_tags_to_the_next() {
        let games = parse_pgn("[Event \"A\"]\n[White \"X\"]\n\n[Event \"C\"]\n\n1. c4 *\n");
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].as_ref().unwrap().header("White"), Some("X"));
        assert_eq!(games[1].as_ref().unwrap().header("White"), None);
    }

    #[test]
    fn variants_are_refused_by_name() {
        for variant in ["Three-check", "King of the Hill", "Chess960", "Crazyhouse"] {
            let games = parse_pgn(&format!("[Variant \"{variant}\"]\n\n1. e4 P@e5 *\n"));
            assert_eq!(games[0], Err(CoreError::UnsupportedVariant(variant.into())));
        }
        for standard in ["Standard", "chess", "From Position"] {
            let games = parse_pgn(&format!("[Variant \"{standard}\"]\n\n1. e4 *\n"));
            assert!(games[0].is_ok(), "{standard}");
        }
    }

    // Verifies: FR-IMP-07
    #[test]
    fn unterminated_comment_is_reported() {
        let games = parse_pgn("1. e4 { never closed");
        assert_eq!(games.len(), 1);
        assert!(matches!(games[0], Err(CoreError::InvalidPgn(_))));
    }

    // Verifies: NFR-REL-07
    #[test]
    fn garbage_never_panics() {
        for text in [
            "",
            "{{{{",
            "1. e4 (((((",
            "[Event",
            "1. Qxz9 *",
            "\u{0}\u{1}",
        ] {
            let _ = parse_pgn(text);
        }
    }

    proptest! {
        // Verifies: NFR-REL-07
        #[test]
        fn clock_parser_never_panics(text in "\\PC*") {
            let _ = parse_clock(&text);
            let _ = parse_clock(&format!("[%clk {text}]"));
        }

        // Verifies: FR-IMP-12
        #[test]
        fn clock_fields_round_trip_or_are_rejected(
            hours in prop_oneof![0u64..1000, any::<u64>()],
            mins in 0u64..120,
            secs in 0u64..120,
            tenths in 0u64..10,
        ) {
            let parsed = parse_clock(&format!("[%clk {hours}:{mins:02}:{secs:02}.{tenths}]"));
            let expected = if mins < 60 && secs < 60 {
                hours
                    .checked_mul(3_600_000)
                    .and_then(|ms| ms.checked_add(mins * 60_000 + secs * 1000 + tenths * 100))
            } else {
                None
            };
            prop_assert_eq!(parsed, expected);
        }

        // Verifies: NFR-REL-07
        #[test]
        fn pgn_parser_never_panics(text in "\\PC*") {
            let _ = parse_pgn(&text);
        }

        // Verifies: NFR-REL-07
        #[test]
        fn pgn_like_garbage_never_panics(
            tokens in proptest::collection::vec(
                prop_oneof![
                    Just("[Event \"x\"]\n".to_owned()),
                    Just("[FEN \"".to_owned()),
                    Just("1. e4 ".to_owned()),
                    Just("e5 ".to_owned()),
                    Just("{ [%clk ".to_owned()),
                    Just("} ".to_owned()),
                    Just("( ".to_owned()),
                    Just(") ".to_owned()),
                    Just("1-0\n\n".to_owned()),
                    "[0-9:.]{0,30}",
                ],
                0..40,
            )
        ) {
            let _ = parse_pgn(&tokens.concat());
        }
    }

    // Verifies: NFR-PERF-07
    #[test]
    fn reading_time_grows_with_the_length_of_a_game() {
        // Each of these took a time quadratic in the length with a reader that moves its buffer per token.
        for filler in [" ", "1 ", "(e4) ", "{} ", "$1", "! "] {
            let text = format!("1. e4 {} e5 *", filler.repeat(1_000_000 / filler.len()));
            let started = std::time::Instant::now();
            assert_eq!(parse_game(&text).unwrap().moves.len(), 2);
            assert!(started.elapsed().as_secs() < 5, "{filler:?}");
        }
    }

    #[test]
    fn only_real_results_are_taken_from_the_tag() {
        for (tag, result) in [
            ("1-0", "1-0"),
            ("½-½", "1/2-1/2"),
            ("?", "*"),
            ("", "*"),
            ("won", "*"),
        ] {
            let game = parse_game(&format!("[Result \"{tag}\"]\n\n1. e4 *")).unwrap();
            assert_eq!(game.result, result, "{tag:?}");
        }
    }
}
