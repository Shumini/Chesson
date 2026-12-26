//! The games list: filtering, sorting and reading a window of rows.

use std::{cmp::Reverse, collections::HashMap};

use chesson_analysis::BothSides;
use chesson_core::{Pace, Speed};
use rusqlite::{
    Connection, OptionalExtension, Row, ToSql, functions::FunctionFlags, named_params, types::Value,
};
use serde::Serialize;

use crate::{MyNames, Store, StoreError, names::MINE, plain_name};

/// A player's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    /// The white pieces.
    White,
    /// The black pieces.
    Black,
}

/// How a finished game ended for the person using the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// They won.
    Won,
    /// Nobody won.
    Drawn,
    /// They lost.
    Lost,
}

/// Every way a game can end for the player: their side with the result, and what that is for them. A game of other
/// people or without a result is not among them.
const ENDINGS: [(Side, &str, Outcome); 6] = [
    (Side::White, "1-0", Outcome::Won),
    (Side::Black, "0-1", Outcome::Won),
    (Side::White, "1/2-1/2", Outcome::Drawn),
    (Side::Black, "1/2-1/2", Outcome::Drawn),
    (Side::White, "0-1", Outcome::Lost),
    (Side::Black, "1-0", Outcome::Lost),
];

impl Outcome {
    fn of(side: Option<Side>, result: &str) -> Option<Self> {
        ENDINGS
            .iter()
            .find(|ending| Some(ending.0) == side && ending.1 == result)
            .map(|ending| ending.2)
    }

    /// The outcome of a row of `games` in SQL: the variant's number, so that wins sort before draws and draws before
    /// losses, or NULL. Uses the parameter `:own` of [`MINE`].
    pub(crate) fn sql() -> String {
        let endings = ENDINGS.map(|(side, result, outcome)| {
            let side = match side {
                Side::White => "white",
                Side::Black => "black",
            };
            format!("WHEN '{side} {result}' THEN {}", outcome as i64)
        });
        format!(
            "CASE CASE WHEN plain_name(white) IN ({MINE}) THEN 'white '
                       WHEN plain_name(black) IN ({MINE}) THEN 'black ' END || result {} END",
            endings.join(" ")
        )
    }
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
    /// How the game ended for them. `None` for a game of other people, or without a result.
    pub outcome: Option<Outcome>,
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
    /// How the game ended for the person using the app: wins, draws, losses.
    Result,
    /// The kind of time control, from bullet to daily.
    Speed,
    /// The opening's name.
    Opening,
    /// The accuracy of the person using the app, or of both players in a game of others.
    Accuracy,
}

/// Which games of the list are meant. The default is every game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameFilter {
    /// Only games in which a player's name contains this. Empty for all.
    pub player: String,
    /// Only games of this kind of time control.
    pub speed: Option<Speed>,
    /// Only games with exactly this time, however their PGN writes it.
    pub pace: Option<Pace>,
    /// Only games that ended like this for the person using the app, so none of other people.
    pub outcome: Option<Outcome>,
}

/// Which rows of the games list to read. The default is every game, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameQuery {
    /// Only these games.
    pub filter: GameFilter,
    /// What to sort by.
    pub sort: GameSort,
    /// Smallest first. By default the largest is first, such as the newest date.
    pub ascending: bool,
    /// How many games to skip.
    pub offset: u32,
    /// How many games to read at most.
    pub limit: u32,
}

/// How many games each filter leaves, so that the player sees it before choosing one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameCounts {
    /// Every game in the library, without any filter.
    pub library: u32,
    /// Whether any game in the library is one of the person using the app.
    pub any_mine: bool,
    /// The games of each outcome and of all together, with the other filters as they are.
    pub outcomes: OutcomeCounts,
    /// The games of each time control and of all together, with the other filters as they are.
    pub times: TimeCounts,
}

/// How many games there are of each outcome.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutcomeCounts {
    /// All, also those of other people and those without a result.
    pub all: u32,
    /// Games won.
    pub won: u32,
    /// Games drawn.
    pub drawn: u32,
    /// Games lost.
    pub lost: u32,
}

/// How many games there are of each time control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimeCounts {
    /// All, also those whose time control is not known.
    pub all: u32,
    /// The kinds that the library has, fastest first.
    pub speeds: Vec<SpeedCount>,
}

/// How many games there are of one kind of time control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeedCount {
    /// The kind.
    pub speed: Speed,
    /// Its games. 0 if the other filters leave none.
    pub games: u32,
    /// The times that the library has most of in this kind, at most [`PACES`], shortest first, with their games.
    pub paces: Vec<(Pace, u32)>,
}

/// How many exact times of one kind of time control are worth a filter of their own.
pub const PACES: usize = 6;

/// A window of the games list.
#[derive(Debug, Clone, PartialEq)]
pub struct GamePage {
    /// How many games match, in and outside the window.
    pub total: u32,
    /// The games in the window.
    pub games: Vec<GameSummary>,
    /// How many games the filters leave.
    pub counts: GameCounts,
}

impl GameFilter {
    /// What a row of `games` must fulfil, and the values of the parameters in it. `own` is [`Store::own_name`].
    pub(crate) fn sql(&self, own: Option<&str>) -> (String, Vec<(&'static str, Value)>) {
        let mut filters = vec!["TRUE".to_owned()];
        let mut values: Vec<(_, Value)> = Vec::new();
        let player = self.player.trim();
        if !player.is_empty() {
            filters.push(HAS_PLAYER.to_owned());
            values.push((":player", player.to_owned().into()));
        }
        if let Some(speed) = self.speed {
            filters.push("speed = :speed".to_owned());
            values.push((":speed", speed.as_str().to_owned().into()));
        }
        if let Some(pace) = self.pace {
            filters.push("pace(time_control) = :pace".to_owned());
            values.push((":pace", pace.to_string().into()));
        }
        if let Some(outcome) = self.outcome {
            filters.push(format!("{} = {}", Outcome::sql(), outcome as i64));
            values.push((":own", own.map(str::to_owned).into()));
        }
        (filters.join(" AND "), values)
    }
}

/// The values as a statement takes them.
pub(crate) fn named<'a>(values: &'a [(&'static str, Value)]) -> Vec<(&'static str, &'a dyn ToSql)> {
    let values = values.iter();
    values
        .map(|(name, value)| (*name, value as &dyn ToSql))
        .collect()
}

impl Store {
    /// The games that match, in order.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn games(&self, query: &GameQuery) -> Result<GamePage, StoreError> {
        let outcome = Outcome::sql();
        let counts = self.game_counts(&query.filter)?;
        // Of the counts, the one with all filters.
        let total = match query.filter.outcome {
            None => counts.outcomes.all,
            Some(Outcome::Won) => counts.outcomes.won,
            Some(Outcome::Drawn) => counts.outcomes.drawn,
            Some(Outcome::Lost) => counts.outcomes.lost,
        };

        let own = self.own_name()?;
        let (filter, mut values) = query.filter.sql(own.as_deref());
        values.extend([
            (":limit", query.limit.into()),
            (":offset", query.offset.into()),
        ]);
        if query.filter.outcome.is_none()
            && matches!(query.sort, GameSort::Result | GameSort::Accuracy)
        {
            values.push((":own", own.into()));
        }

        let mine = self.my_names_set()?;
        let direction = if query.ascending { "ASC" } else { "DESC" };
        let order = match query.sort {
            GameSort::Date => {
                format!("played_on {direction} NULLS LAST, started_at {direction} NULLS LAST")
            }
            GameSort::White => format!("white = '?', fold(white) {direction}"),
            GameSort::Black => format!("black = '?', fold(black) {direction}"),
            GameSort::Result => format!(
                // The games of other people come after the player's, from White's wins to Black's.
                "{outcome} {direction} NULLS LAST, result = '*', CASE WHEN {outcome} IS NULL THEN
                 CASE result WHEN '1-0' THEN 1 WHEN '1/2-1/2' THEN 2 WHEN '0-1' THEN 3 END END {direction}"
            ),
            GameSort::Speed => format!(
                "CASE speed WHEN 'bullet' THEN 1 WHEN 'blitz' THEN 2 WHEN 'rapid' THEN 3
                 WHEN 'classical' THEN 4 WHEN 'daily' THEN 5 END {direction} NULLS LAST"
            ),
            GameSort::Opening => format!("opening {direction} NULLS LAST"),
            GameSort::Accuracy => format!(
                "CASE WHEN plain_name(white) IN ({MINE}) THEN white_accuracy
                      WHEN plain_name(black) IN ({MINE}) THEN black_accuracy
                      ELSE (white_accuracy + black_accuracy) / 2 END {direction} NULLS LAST"
            ),
        };
        let mut rows = self.conn.prepare_cached(&format!(
            "SELECT {COLUMNS} WHERE deleted_at IS NULL AND {filter} ORDER BY {order}, games.id DESC LIMIT :limit OFFSET :offset"
        ))?;
        let games = rows
            .query_map(named(&values).as_slice(), |row| GameSummary::of(row, &mine))?
            .collect::<Result<_, _>>()?;
        Ok(GamePage {
            total,
            games,
            counts,
        })
    }

    /// How many games each choice of a filter leaves. The library is read once for all of them.
    fn game_counts(&self, filter: &GameFilter) -> Result<GameCounts, StoreError> {
        let own = self.own_name()?;
        let any_mine = self
            .conn
            .prepare_cached(&format!(
                "SELECT EXISTS (SELECT 1 FROM games WHERE deleted_at IS NULL
                 AND (plain_name(white) IN ({MINE}) OR plain_name(black) IN ({MINE})))"
            ))?
            .query_row(named_params! { ":own": own }, |row| row.get(0))?;
        let mut counts = GameCounts {
            any_mine,
            ..GameCounts::default()
        };
        let mut rows = self.conn.prepare_cached(&format!(
            "SELECT :player = '' OR {HAS_PLAYER}, speed, time_control, {}, count(*)
             FROM games WHERE deleted_at IS NULL GROUP BY 1, 2, 3, 4",
            Outcome::sql()
        ))?;
        let mut rows =
            rows.query(named_params! { ":player": filter.player.trim(), ":own": own })?;
        // Of each kind of time control and each exact time: the games in the library, and those that the other
        // filters leave.
        let mut speeds: HashMap<&str, (u32, u32)> = HashMap::new();
        let mut paces: HashMap<(&str, Pace), (u32, u32)> = HashMap::new();
        while let Some(row) = rows.next()? {
            let has_player: bool = row.get(0)?;
            let speed = row
                .get::<_, Option<String>>(1)?
                .and_then(|speed| Speed::from_name(&speed));
            let pace = row
                .get::<_, Option<String>>(2)?
                .and_then(|time_control| Pace::of(&time_control));
            let outcome: Option<i64> = row.get(3)?;
            let games: u32 = row.get(4)?;
            counts.library += games;

            let is = |wanted: Outcome| outcome == Some(wanted as i64);
            let in_time = (filter.speed.is_none() || filter.speed == speed)
                && (filter.pace.is_none() || filter.pace == pace);
            if has_player && in_time {
                let of = &mut counts.outcomes;
                of.all += games;
                for (wanted, count) in [
                    (Outcome::Won, &mut of.won),
                    (Outcome::Drawn, &mut of.drawn),
                    (Outcome::Lost, &mut of.lost),
                ] {
                    if is(wanted) {
                        *count += games;
                    }
                }
            }

            let left = if has_player && filter.outcome.is_none_or(is) {
                games
            } else {
                0
            };
            counts.times.all += left;
            if let Some(speed) = speed {
                let of_speed = speeds.entry(speed.as_str()).or_default();
                *of_speed = (of_speed.0 + games, of_speed.1 + left);
                if let Some(pace) = pace {
                    let of_pace = paces.entry((speed.as_str(), pace)).or_default();
                    *of_pace = (of_pace.0 + games, of_pace.1 + left);
                }
            }
        }
        for speed in Speed::ALL {
            let Some(&(_, games)) = speeds.get(speed.as_str()) else {
                continue;
            };
            let mut played: Vec<_> = paces
                .iter()
                .filter(|((of, _), _)| *of == speed.as_str())
                .map(|(&(_, pace), &(in_library, left))| (in_library, pace, left))
                .collect();
            // The one that is chosen stays, however rare it is.
            played.sort_by_key(|&(in_library, pace, _)| {
                (filter.pace != Some(pace), Reverse(in_library), pace)
            });
            played.truncate(PACES);
            let mut paces: Vec<_> = played
                .into_iter()
                .map(|(_, pace, left)| (pace, left))
                .collect();
            paces.sort_unstable();
            counts.times.speeds.push(SpeedCount {
                speed,
                games,
                paces,
            });
        }
        Ok(counts)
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
     FROM games LEFT JOIN shown_reviews ON game_id = games.id";

impl GameSummary {
    fn of(row: &Row<'_>, mine: &MyNames) -> rusqlite::Result<Self> {
        let white: String = row.get(2)?;
        let black: String = row.get(3)?;
        let result: String = row.get(6)?;
        let my_side = if mine.contains(&white) {
            Some(Side::White)
        } else if mine.contains(&black) {
            Some(Side::Black)
        } else {
            None
        };
        Ok(Self {
            id: row.get(0)?,
            source: row.get(1)?,
            my_side,
            outcome: Outcome::of(my_side, &result),
            white,
            black,
            white_elo: row.get(4)?,
            black_elo: row.get(5)?,
            result,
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

/// Whether a player's name in a row of `games` contains `:player`.
const HAS_PLAYER: &str = "(instr(fold(white), fold(:player)) OR instr(fold(black), fold(:player)))";

/// Adds the SQL function `fold`, which writes a name in lower case for searching and sorting. SQLite's own `lower`,
/// `LIKE` and `NOCASE` do that for A to Z only. And `plain_name`, which writes one as `my_names` has it, and
/// `pace`, which writes a time control in one way.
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
    )?;
    conn.create_scalar_function(
        "pace",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context| {
            let time_control = context.get_raw(0).as_str_or_null()?;
            Ok(time_control.and_then(Pace::of).map(|pace| pace.to_string()))
        },
    )
}

#[cfg(test)]
mod tests;
