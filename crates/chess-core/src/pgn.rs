use std::{borrow::Cow, io::Cursor, ops::ControlFlow};

use pgn_reader::{Outcome, RawComment, RawTag, Reader, SanPlus, Skip, Visitor};
use serde::Serialize;
use shakmaty::{CastlingMode, Chess, Position, san::SanPlus as ShakSanPlus, uci::UciMove};

use crate::{
    CoreError,
    pgn_stream::is_result,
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

/// A game's headers and validated main line. Variations are not kept yet.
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
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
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
}

#[derive(Default)]
struct Tags {
    headers: Vec<(String, String)>,
    fen: Option<String>,
    variant: Option<String>,
}

struct Movetext {
    headers: Vec<(String, String)>,
    start_fen: String,
    start_key: u64,
    pos: Chess,
    moves: Vec<Ply>,
    result: String,
    error: Option<CoreError>,
}

struct GameBuilder;

impl Visitor for GameBuilder {
    type Tags = Tags;
    type Movetext = Movetext;
    type Output = Result<ParsedGame, CoreError>;

    fn begin_tags(&mut self) -> ControlFlow<Self::Output, Self::Tags> {
        ControlFlow::Continue(Tags::default())
    }

    fn tag(
        &mut self,
        tags: &mut Self::Tags,
        name: &[u8],
        value: RawTag<'_>,
    ) -> ControlFlow<Self::Output> {
        let name = String::from_utf8_lossy(name).into_owned();
        let value = value.decode_utf8_lossy().into_owned();
        if name.eq_ignore_ascii_case("FEN") {
            tags.fen = Some(value.clone());
        } else if name.eq_ignore_ascii_case("Variant") && !is_standard_chess(&value) {
            tags.variant = Some(value.clone());
        }
        tags.headers.push((name, value));
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, tags: Self::Tags) -> ControlFlow<Self::Output, Self::Movetext> {
        if let Some(variant) = tags.variant {
            return ControlFlow::Break(Err(CoreError::UnsupportedVariant(variant)));
        }
        let start_fen = tags.fen.unwrap_or_else(|| STARTING_FEN.to_owned());
        match parse_position(&start_fen) {
            Ok(pos) => ControlFlow::Continue(Movetext {
                headers: tags.headers,
                start_fen,
                start_key: key_of(&pos),
                pos,
                moves: Vec::new(),
                result: "*".to_owned(),
                error: None,
            }),
            Err(e) => ControlFlow::Break(Err(e)),
        }
    }

    fn san(&mut self, mt: &mut Self::Movetext, san_plus: SanPlus) -> ControlFlow<Self::Output> {
        if mt.error.is_some() {
            return ControlFlow::Continue(());
        }
        match san_plus.san.to_move(&mt.pos) {
            Ok(m) => {
                let san = ShakSanPlus::from_move_and_play_unchecked(&mut mt.pos, m).to_string();
                mt.moves.push(Ply {
                    san,
                    uci: UciMove::from_move(m, CastlingMode::Standard).to_string(),
                    key_after: key_of(&mt.pos),
                    clock_ms: None,
                });
            }
            Err(_) => {
                mt.error = Some(CoreError::IllegalMove {
                    mv: san_plus.to_string(),
                    fen: to_fen(&mt.pos),
                });
            }
        }
        ControlFlow::Continue(())
    }

    fn comment(
        &mut self,
        mt: &mut Self::Movetext,
        comment: RawComment<'_>,
    ) -> ControlFlow<Self::Output> {
        if let Some(last) = mt.moves.last_mut()
            && let Some(ms) = parse_clock(&String::from_utf8_lossy(comment.as_bytes()))
        {
            last.clock_ms = Some(ms);
        }
        ControlFlow::Continue(())
    }

    fn begin_variation(&mut self, _mt: &mut Self::Movetext) -> ControlFlow<Self::Output, Skip> {
        ControlFlow::Continue(Skip(true))
    }

    fn outcome(&mut self, mt: &mut Self::Movetext, outcome: Outcome) -> ControlFlow<Self::Output> {
        outcome_text(outcome).clone_into(&mut mt.result);
        ControlFlow::Continue(())
    }

    fn end_game(&mut self, mt: Self::Movetext) -> Self::Output {
        if let Some(e) = mt.error {
            return Err(e);
        }
        let mut result = mt.result;
        if result == "*" {
            // Fall back to the Result header, then to the final position.
            if let Some((_, v)) = mt.headers.iter().find(|(k, _)| k == "Result") {
                result.clone_from(v);
            }
            if result == "*" && mt.pos.is_game_over() {
                outcome_text(mt.pos.outcome()).clone_into(&mut result);
            }
        }
        Ok(ParsedGame {
            headers: mt.headers,
            start_fen: mt.start_fen,
            start_key: mt.start_key,
            moves: mt.moves,
            result,
        })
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

/// Whether a `Variant` tag names standard chess. Lichess writes `From Position` for standard chess from a
/// position other than the usual one.
fn is_standard_chess(variant: &str) -> bool {
    ["", "?", "standard", "chess", "normal", "from position"]
        .contains(&variant.trim().to_ascii_lowercase().as_str())
}

/// Reads one game, cut out of a file by [`PgnGames`](crate::PgnGames).
pub(crate) fn parse_game(text: &str) -> Result<ParsedGame, CoreError> {
    let unreadable = |e: std::io::Error| CoreError::InvalidPgn(e.to_string());
    let (text, problem) = check_movetext(text);
    // The reader splits comments and refuses tags that are longer than its buffer.
    let mut reader = Reader::build(Cursor::new(text.as_bytes()))
        .set_supported_tag_line_length(text.len())
        .set_supported_comment_length(text.len())
        .finish();
    let game = reader
        .read_game(&mut GameBuilder)
        .map_err(unreadable)
        .and_then(|game| game.unwrap_or_else(|| Err(CoreError::InvalidPgn("no game".to_owned()))));
    // A variant writes moves that are not readable as standard chess, so its name is the better reason.
    if let Some(problem) = problem
        && !matches!(game, Err(CoreError::UnsupportedVariant(_)))
    {
        return Err(problem);
    }
    let game = game?;
    if reader.has_more().map_err(unreadable)? {
        return Err(CoreError::InvalidPgn(
            "more text follows the game".to_owned(),
        ));
    }
    if game.headers.is_empty() && game.moves.is_empty() {
        return Err(CoreError::InvalidPgn(
            "it has no tags and no moves".to_owned(),
        ));
    }
    Ok(game)
}

/// Finds what `pgn-reader` would pass over in silence, so a damaged game is reported instead of stored with
/// moves missing: main-line text that is not a move, and a variation that never closes. Also takes out the
/// blank lines in the movetext, where `pgn-reader` would end the game.
fn check_movetext(text: &str) -> (Cow<'_, str>, Option<CoreError>) {
    let bytes = text.as_bytes();
    let line_end = |from: usize| {
        bytes[from..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(bytes.len(), |i| from + i)
    };
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b'[' | b'%' | b'\r' | b'\n') {
        i = line_end(i) + 1;
    }
    let mut blank_lines = Vec::new();
    let mut depth = 0_usize;
    let mut problem = None;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                // pgn-reader reports a comment that never closes.
                i += bytes[i..]
                    .iter()
                    .position(|&b| b == b'}')
                    .unwrap_or(bytes.len() - i);
            }
            b';' => {
                i = line_end(i);
                continue;
            }
            b'\n' => match &bytes[i + 1..] {
                [b'%', ..] => {
                    i = line_end(i + 1);
                    continue;
                }
                [b'\n', ..] | [b'\r', b'\n', ..] => blank_lines.push(i),
                _ => {}
            },
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b if depth > 0 || ends_token(b) => {}
            _ => {
                let end = bytes[i..]
                    .iter()
                    .position(|&b| ends_token(b))
                    .map_or(bytes.len(), |n| i + n);
                if problem.is_none() && !is_movetext_token(&bytes[i..end]) {
                    let token = String::from_utf8_lossy(&bytes[i..end]);
                    problem = Some(CoreError::InvalidMove(token.chars().take(20).collect()));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    if depth > 0 && problem.is_none() {
        problem = Some(CoreError::InvalidPgn("unterminated variation".to_owned()));
    }
    if blank_lines.is_empty() {
        return (Cow::Borrowed(text), problem);
    }
    let mut joined = String::with_capacity(text.len());
    let mut from = 0;
    for at in blank_lines {
        joined.push_str(&text[from..at]);
        joined.push(' ');
        from = at + 1;
    }
    joined.push_str(&text[from..]);
    (Cow::Owned(joined), problem)
}

fn ends_token(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b'{' | b'}' | b'(' | b')' | b';' | b'!' | b'?')
}

/// Whether a main-line token is a move, a move number, a result, a `$` code or a sign without letters or
/// digits, such as `+-`.
fn is_movetext_token(token: &[u8]) -> bool {
    let is_move = |t: &[u8]| {
        // pgn-reader also reads castling written with zeros.
        let castling = t.strip_suffix(b"+").or(t.strip_suffix(b"#")).unwrap_or(t);
        SanPlus::from_ascii(t).is_ok() || matches!(castling, b"0-0" | b"0-0-0")
    };
    let digits = token.iter().take_while(|b| b.is_ascii_digit()).count();
    let dots = token[digits..].iter().take_while(|&&b| b == b'.').count();
    let after_number = &token[digits + dots..];
    is_result(token)
        || is_move(token)
        || after_number.is_empty()
        || is_move(after_number)
        || matches!(token, [b'$', code @ ..] if code.iter().all(u8::is_ascii_digit))
        || token == b"e.p."
        || !token.iter().any(u8::is_ascii_alphanumeric)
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

        assert!(matches!(games[1], Err(CoreError::IllegalMove { .. })));

        let g = games[2].as_ref().unwrap();
        assert_eq!(g.moves[0].uci, "e1g1");
        assert_eq!(g.start_key, crate::position_key(&g.start_fen).unwrap());
    }

    // Verifies: FR-IMP-12
    #[test]
    fn clock_parser_handles_edge_cases() {
        assert_eq!(parse_clock("[%clk 1:00:00]"), Some(3_600_000));
        assert_eq!(parse_clock("text [%clk 0:00:09.9] more"), Some(9_900));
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
                CoreError::InvalidPgn("unterminated variation".into()),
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
}
