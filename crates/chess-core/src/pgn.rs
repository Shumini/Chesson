use std::{io::Cursor, ops::ControlFlow};

use pgn_reader::{Outcome, RawComment, RawTag, Reader, SanPlus, Skip, Visitor};
use serde::Serialize;
use shakmaty::{CastlingMode, Chess, Position, san::SanPlus as ShakSanPlus, uci::UciMove};

use crate::{
    CoreError,
    position::{STARTING_FEN, key_of, outcome_text, parse_position, to_fen},
};

/// One half-move of a parsed game's main line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ply {
    /// The move in standard algebraic notation with check suffix, e.g. `Nf3+`.
    pub san: String,
    /// The move in UCI notation, e.g. `g1f3`; castling is the king's move, e.g. `e1g1`.
    pub uci: String,
    /// The position after the move, as FEN.
    pub fen_after: String,
    /// Zobrist key of the position after the move.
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
}

#[derive(Default)]
struct Tags {
    headers: Vec<(String, String)>,
    fen: Option<String>,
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
        }
        tags.headers.push((name, value));
        ControlFlow::Continue(())
    }

    fn begin_movetext(&mut self, tags: Self::Tags) -> ControlFlow<Self::Output, Self::Movetext> {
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
                    fen_after: to_fen(&mt.pos),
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

/// Parse every game in a PGN text. Each game succeeds or fails on its own,
/// so one broken game never hides the others.
///
/// Holds the whole text and every game in memory; a streaming parser is
/// tracked in <https://github.com/Shumini/Chesson/issues/30>. The `Variant` header is not read yet, so variant
/// games parse as standard chess: <https://github.com/Shumini/Chesson/issues/34>.
pub fn parse_pgn(text: &str) -> Vec<Result<ParsedGame, CoreError>> {
    let mut reader = Reader::new(Cursor::new(text.as_bytes()));
    let mut builder = GameBuilder;
    let mut games = Vec::new();
    // Every reader error consumes input, so there are at most `text.len()` of
    // them; the bound only guards against a reader that stops doing so.
    let mut errors_left = text.len() + 1;
    loop {
        let game = match reader.read_game(&mut builder) {
            Ok(Some(game)) => game,
            Ok(None) => break,
            Err(e) => {
                errors_left -= 1;
                // Skip what is left of the broken game, so its remaining tags
                // and moves do not turn into a phantom game. As in the reader's
                // grammar, a tag section runs across blank lines until the
                // movetext, so the tags of a following game belong to a broken
                // game that has no movetext, just as a well-formed tags-only
                // game merges with them.
                while errors_left > 0 && reader.skip_game().is_err() {
                    errors_left -= 1;
                }
                Err(CoreError::InvalidPgn(e.to_string()))
            }
        };
        games.push(game);
        if errors_left == 0 {
            break;
        }
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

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

    // Verifies: FR-IMP-07
    #[test]
    fn syntax_error_is_reported_and_later_games_still_parse() {
        // A tag value longer than the reader's buffer cannot be parsed.
        let long = "x".repeat(40_000);
        let text = format!(
            "[Event \"A\"]\n\n1. e4 *\n\n[Event \"{long}\"]\n[White \"B\"]\n\n1. d4 *\n\n[Event \"C\"]\n\n1. c4 *\n"
        );
        let games = parse_pgn(&text);
        assert_eq!(games.len(), 3, "{games:?}");
        assert_eq!(games[0].as_ref().unwrap().header("Event"), Some("A"));
        assert!(matches!(games[1], Err(CoreError::InvalidPgn(_))));
        assert_eq!(games[2].as_ref().unwrap().header("Event"), Some("C"));
        assert_eq!(games[2].as_ref().unwrap().moves[0].san, "c4");
    }

    // Verifies: FR-IMP-07
    #[test]
    fn broken_tags_only_game_skips_like_a_well_formed_one_merges() {
        let well_formed = parse_pgn("[Event \"A\"]\n\n[Event \"C\"]\n\n1. c4 *\n");
        assert_eq!(well_formed.len(), 1, "the reader joins both tag sections");
        let long = "x".repeat(40_000);
        let broken = parse_pgn(&format!(
            "[Event \"{long}\"]\n\n[Event \"C\"]\n\n1. c4 *\n\n[Event \"D\"]\n\n1. d4 *\n"
        ));
        assert_eq!(broken.len(), 2, "{broken:?}");
        assert!(matches!(broken[0], Err(CoreError::InvalidPgn(_))));
        assert_eq!(broken[1].as_ref().unwrap().header("Event"), Some("D"));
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
