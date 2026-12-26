//! The games as PGN. Importing the file again gives the same games.

use std::io::Write;

use chesson_core::{GameTree, ParsedGame, PgnGames};

use super::{text, write};
use crate::{ANALYSIS, Store, StoreError, identity::Identity, identity::played_on};

/// The tag that tells a saved analysis from the game that it is about. Without it, an import would take the two for the
/// same game and leave one out.
const MARK: &str = "ChessonAnalysis";

/// What the library knows about a game, whichever copy of it said so.
struct Known {
    /// As PGN tags.
    tags: Vec<(&'static str, String)>,
    result: String,
    clocks: Vec<Option<u64>>,
}

impl Store {
    /// Writes all games and saved analyses as PGN. Returns how many there were.
    ///
    /// # Errors
    /// Fails if the library can't be read or `out` not be written.
    pub fn export_pgn(&self, out: &mut impl Write) -> Result<u32, StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let count = self.each_row(
            "SELECT id, source, lower(hex(content_key)), pgn, site_id, started_at, white, black, white_elo, black_elo,
                time_control, played_on, result
             FROM games WHERE deleted_at IS NULL ORDER BY id",
            &[],
            |row| {
                let pgn = text(row.get_ref(3)?)?;
                if row.get_ref(1)?.as_str() == Ok(ANALYSIS) {
                    let key = text(row.get_ref(2)?)?;
                    write(out, format!("[{MARK} \"{key}\"]\n").as_bytes())?;
                    write(out, pgn.trim().as_bytes())?;
                } else {
                    let known = self.known(row)?;
                    write(out, complete(pgn, &known).trim().as_bytes())?;
                }
                write(out, b"\n\n")
            },
        )?;
        tx.finish()?;
        Ok(count)
    }

    fn known(&self, row: &rusqlite::Row<'_>) -> Result<Known, StoreError> {
        let mut tags = Vec::new();
        let mut add = |name, value: Option<String>| {
            tags.extend(value.map(|value| (name, value)));
        };
        add(
            "Site",
            row.get::<_, Option<String>>(4)?
                .as_deref()
                .and_then(address),
        );
        let played_on: Option<String> = row.get(11)?;
        let started_at: Option<String> = row.get(5)?;
        let started_at = started_at.as_deref().and_then(|at| at.split_once('T'));
        // Two copies of a game can have different days. The one that the library shows is what tells the game apart.
        match started_at.filter(|(date, _)| Some(*date) == played_on.as_deref()) {
            Some((date, time)) => {
                add("UTCDate", Some(date.replace('-', ".")));
                add("UTCTime", Some(time.trim_end_matches('Z').to_owned()));
            }
            None => add("Date", played_on.map(|date| date.replace('-', "."))),
        }
        let known = |name: String| (name != "?").then_some(name);
        add("White", known(row.get(6)?));
        add("Black", known(row.get(7)?));
        let number = |elo: Option<i64>| elo.map(|elo| elo.to_string());
        add("WhiteElo", number(row.get(8)?));
        add("BlackElo", number(row.get(9)?));
        add("TimeControl", row.get(10)?);
        Ok(Known {
            tags,
            result: row.get(12)?,
            clocks: self.clocks(row.get(0)?)?,
        })
    }
}

/// The PGN text of a game, with what the library knows from another copy of it. Nearly always that is the text as it is.
fn complete(pgn: &str, known: &Known) -> String {
    let Some(parsed) = parse(pgn) else {
        return pgn.to_owned();
    };
    let missing: Vec<_> = known
        .tags
        .iter()
        .filter(|(name, value)| !says(&parsed, name, value))
        .collect();
    let lacks_clocks = parsed.moves.iter().all(|ply| ply.clock_ms.is_none())
        && known.clocks.iter().any(Option::is_some);
    if missing.is_empty() && !lacks_clocks && parsed.result == known.result {
        return pgn.to_owned();
    }
    let Ok(loaded) = GameTree::from_pgn(pgn) else {
        return pgn.to_owned();
    };
    let mut tree = loaded.tree;
    for (name, value) in missing {
        tree.set_tag(name, value.clone());
    }
    tree.set_result(&known.result);
    if loaded.has_cut_lines {
        // The tree lacks a part of a side line, so it can't stand for the text.
        return with_tags_of(&tree, pgn, known).unwrap_or_else(|| pgn.to_owned());
    }
    if lacks_clocks {
        let moves = tree.main_line().into_iter().skip(1);
        for (id, clock) in moves.zip(&known.clocks) {
            if let Some(ms) = clock {
                // Each of these moves is in the tree.
                let _ = tree.note(id, "clk", &clock_text(*ms));
            }
        }
    }
    tree.to_pgn()
}

/// The tags and the result of the tree with the moves of the text. `None` if that isn't the same game.
fn with_tags_of(tree: &GameTree, pgn: &str, known: &Known) -> Option<String> {
    let written = tree.to_pgn();
    let (tags, _) = written.split_once("\n\n")?;
    let mut moves = moves_of(pgn).trim_end();
    for result in ["1-0", "0-1", "1/2-1/2", "*"] {
        if let Some(rest) = moves.strip_suffix(result) {
            moves = rest.trim_end();
            break;
        }
    }
    let text = format!("{tags}\n\n{moves} {}\n", known.result);
    let is_same = |before: ParsedGame, after: ParsedGame| {
        after.result == known.result && after.moves.len() == before.moves.len()
    };
    is_same(parse(pgn)?, parse(&text)?).then_some(text)
}

/// What comes after the tags.
fn moves_of(pgn: &str) -> &str {
    let mut rest = pgn.trim_start_matches('\u{feff}').trim_start();
    while rest.starts_with('[') {
        let (mut is_quoted, mut is_escaped) = (false, false);
        let end = rest.find(|c| {
            let is_end = c == ']' && !is_quoted;
            is_quoted ^= c == '"' && !is_escaped;
            is_escaped = c == '\\' && !is_escaped;
            is_end
        });
        rest = end.map_or("", |end| &rest[end + 1..]).trim_start();
    }
    rest
}

fn parse(pgn: &str) -> Option<ParsedGame> {
    PgnGames::new(pgn.as_bytes()).next()?.ok()?.parse().ok()
}

/// Whether an import would read this value from the game already.
fn says(game: &ParsedGame, tag: &str, value: &str) -> bool {
    match tag {
        "Site" => {
            Identity::of(game)
                .site_id
                .as_deref()
                .and_then(address)
                .as_deref()
                == Some(value)
        }
        "Date" => played_on(game).is_some_and(|date| date.replace('-', ".") == value),
        "UTCDate" | "UTCTime" => Identity::of(game).started_at.is_some(),
        _ => game.header(tag) == Some(value),
    }
}

/// Where a game with this id is, as the import reads it.
fn address(site_id: &str) -> Option<String> {
    match site_id.split_once(':')? {
        ("lichess", id) => Some(format!("https://lichess.org/{id}")),
        ("chesscom", id) => Some(format!("https://www.chess.com/game/{id}")),
        _ => None,
    }
}

/// The time as `[%clk]` has it, such as `0:04:58.5`.
fn clock_text(ms: u64) -> String {
    let (seconds, rest) = (ms / 1000, ms % 1000);
    let time = format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    );
    if rest == 0 {
        time
    } else {
        format!("{time}.{rest:03}").trim_end_matches('0').to_owned()
    }
}

/// Which analysis this is, if it is one that an export has written.
pub(crate) fn analysis_key(game: &ParsedGame) -> Option<[u8; 16]> {
    let key = game.header(MARK)?;
    let is_key = key.len() == 32 && key.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_key
        .then(|| u128::from_str_radix(key, 16).ok())?
        .map(u128::to_be_bytes)
}

/// The text without the line that the export puts before it.
pub(crate) fn without_mark(pgn: &str) -> &str {
    let is_mark = |line: &str| line.starts_with(&format!("[{MARK} "));
    match pgn.trim_start().split_once('\n') {
        Some((first, rest)) if is_mark(first) => rest,
        _ => pgn,
    }
}
