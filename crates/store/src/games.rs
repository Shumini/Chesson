//! The games list: filtering, sorting and reading a window of rows.

use chesson_analysis::BothSides;
use chesson_core::Speed;
use rusqlite::{
    Connection, OptionalExtension, Row, ToSql, functions::FunctionFlags, params_from_iter,
};
use serde::Serialize;

use crate::{MyNames, Store, StoreError, plain_name};

/// A player's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    /// The white pieces.
    White,
    /// The black pieces.
    Black,
}

/// One row of the games list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    /// The game's row id.
    pub id: i64,
    /// Where the game came from, as in [`NewGame::source`](crate::NewGame::source).
    pub source: String,
    /// White's name, from the `White` tag, or `?` when the tag is missing.
    pub white: String,
    /// Black's name, from the `Black` tag, or `?` when the tag is missing.
    pub black: String,
    /// White's rating, from the `WhiteElo` tag.
    pub white_elo: Option<i64>,
    /// Black's rating, from the `BlackElo` tag.
    pub black_elo: Option<i64>,
    /// `1-0`, `0-1`, `1/2-1/2` or `*`.
    pub result: String,
    /// The `TimeControl` tag as it is in the PGN.
    pub time_control: Option<String>,
    /// The kind of time control, when it is known.
    pub speed: Option<Speed>,
    /// The date the game was played, `YYYY-MM-DD`, from the `UTCDate` tag or else `Date`;
    /// `None` when neither tag is present or the date is partly unknown (`?`).
    pub played_on: Option<String>,
    /// Half-moves in the main line.
    pub ply_count: i64,
    /// The opening's code, such as `C65`, when it reached a known one.
    pub eco: Option<String>,
    /// The opening's name in English.
    pub opening: Option<String>,
    /// The accuracy of both players, 0 to 100. Neither is there until the game was reviewed.
    pub accuracy: BothSides<Option<f64>>,
    /// The side the person using the app played, by the names they marked as theirs.
    pub my_side: Option<Side>,
    /// Whether statistics leave the game out.
    pub excluded: bool,
}

/// What the games list is sorted by. Games that are equal in it, or lack it, go newest import first. Those that lack
/// it are last in both directions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GameSort {
    /// The date the game was played, and its start time where known.
    #[default]
    Date,
    /// White's name.
    White,
    /// Black's name.
    Black,
    /// The result.
    Result,
    /// The kind of time control, from bullet to daily.
    Speed,
    /// The opening's name.
    Opening,
    /// The accuracy of the person using the app, or of both players in a game of others.
    Accuracy,
}

/// Which rows of the games list to read. The default is every game, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameQuery {
    /// Only games in which a player's name contains this. Empty for all.
    pub player: String,
    /// Only games of this kind of time control.
    pub speed: Option<Speed>,
    /// Only games with this result, such as `1-0`.
    pub result: Option<String>,
    /// What to sort by.
    pub sort: GameSort,
    /// Smallest first. By default the largest is first, such as the newest date.
    pub ascending: bool,
    /// How many games to skip.
    pub offset: u32,
    /// How many games to read at most.
    pub limit: u32,
}

/// A window of the games list.
#[derive(Debug, Clone, PartialEq)]
pub struct GamePage {
    /// How many games match, in and outside the window.
    pub total: u32,
    /// The games in the window.
    pub games: Vec<GameSummary>,
}

impl Store {
    /// The games that match, in order.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn games(&self, query: &GameQuery) -> Result<GamePage, StoreError> {
        let mut filters = vec!["deleted_at IS NULL"];
        let mut values: Vec<&dyn ToSql> = Vec::new();
        let player = query.player.trim();
        if !player.is_empty() {
            filters.push("(instr(fold(white), fold(?)) OR instr(fold(black), fold(?)))");
            values.extend([&player as &dyn ToSql, &player]);
        }
        let speed = query.speed.map(Speed::as_str);
        if speed.is_some() {
            filters.push("speed = ?");
            values.push(&speed);
        }
        if query.result.is_some() {
            filters.push("result = ?");
            values.push(&query.result);
        }
        let filter = filters.join(" AND ");
        let total = self
            .conn
            .prepare_cached(&format!("SELECT count(*) FROM games WHERE {filter}"))?
            .query_row(params_from_iter(&values), |row| row.get(0))?;

        let mine = self.my_names_set()?;
        let direction = if query.ascending { "ASC" } else { "DESC" };
        let order = match query.sort {
            GameSort::Date => {
                format!("played_on {direction} NULLS LAST, started_at {direction} NULLS LAST")
            }
            GameSort::White => format!("white = '?', fold(white) {direction}"),
            GameSort::Black => format!("black = '?', fold(black) {direction}"),
            GameSort::Result => format!("result = '*', result {direction}"),
            GameSort::Speed => format!(
                "CASE speed WHEN 'bullet' THEN 1 WHEN 'blitz' THEN 2 WHEN 'rapid' THEN 3
                 WHEN 'classical' THEN 4 WHEN 'daily' THEN 5 END {direction} NULLS LAST"
            ),
            GameSort::Opening => format!("opening {direction} NULLS LAST"),
            GameSort::Accuracy => {
                let names = vec!["?"; mine.plain().count()].join(", ");
                for _side in ["white", "black"] {
                    values.extend(mine.plain().map(|name| name as &dyn ToSql));
                }
                let is_me = |side| format!("plain_name({side}) IN ({names})");
                format!(
                    "CASE WHEN {} THEN white_accuracy WHEN {} THEN black_accuracy
                     ELSE (white_accuracy + black_accuracy) / 2 END {direction} NULLS LAST",
                    is_me("white"),
                    is_me("black"),
                )
            }
        };
        values.extend([&query.limit as &dyn ToSql, &query.offset]);
        let mut rows = self.conn.prepare_cached(&format!(
            "SELECT {COLUMNS} WHERE {filter} ORDER BY {order}, games.id DESC LIMIT ? OFFSET ?"
        ))?;
        let games = rows
            .query_map(params_from_iter(&values), |row| GameSummary::of(row, &mine))?
            .collect::<Result<_, _>>()?;
        Ok(GamePage { total, games })
    }

    /// One game as the list shows it, or `None` if it isn't in the library.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn summary(&self, id: i64) -> Result<Option<GameSummary>, StoreError> {
        let mine = self.my_names_set()?;
        Ok(self
            .conn
            .prepare_cached(&format!(
                "SELECT {COLUMNS} WHERE games.id = ?1 AND deleted_at IS NULL"
            ))?
            .query_row([id], |row| GameSummary::of(row, &mine))
            .optional()?)
    }
}

/// What [`GameSummary::of`] reads.
const COLUMNS: &str =
    "games.id, source, white, black, white_elo, black_elo, result, time_control, speed, played_on,
     ply_count, excluded, eco, opening, white_accuracy, black_accuracy
     FROM games LEFT JOIN reviews ON reviews.game_id = games.id";

impl GameSummary {
    fn of(row: &Row<'_>, mine: &MyNames) -> rusqlite::Result<Self> {
        let white: String = row.get(2)?;
        let black: String = row.get(3)?;
        Ok(Self {
            id: row.get(0)?,
            source: row.get(1)?,
            my_side: if mine.contains(&white) {
                Some(Side::White)
            } else if mine.contains(&black) {
                Some(Side::Black)
            } else {
                None
            },
            white,
            black,
            white_elo: row.get(4)?,
            black_elo: row.get(5)?,
            result: row.get(6)?,
            time_control: row.get(7)?,
            speed: row
                .get::<_, Option<String>>(8)?
                .and_then(|speed| Speed::from_name(&speed)),
            played_on: row.get(9)?,
            ply_count: row.get(10)?,
            excluded: row.get(11)?,
            eco: row.get(12)?,
            opening: row.get(13)?,
            accuracy: BothSides {
                white: row.get(14)?,
                black: row.get(15)?,
            },
        })
    }
}

/// Adds the SQL function `fold`, which writes a name in lower case for searching and sorting. SQLite's own `lower`,
/// `LIKE` and `NOCASE` do that for A to Z only. And `plain_name`, which writes one as `my_names` has it.
pub(crate) fn add_functions(conn: &Connection) -> rusqlite::Result<()> {
    conn.create_scalar_function(
        "fold",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context| Ok(context.get_raw(0).as_str()?.to_lowercase()),
    )?;
    conn.create_scalar_function(
        "plain_name",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context| Ok(plain_name(context.get_raw(0).as_str()?)),
    )
}
#[cfg(test)]
mod tests;
