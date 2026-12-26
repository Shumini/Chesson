//! Statistics as CSV, for spreadsheets. The names of the columns are part of the format, like those of the JSON export, and
//! the same in every language.

use std::io::Write;

use chesson_analysis::Label;
use rusqlite::{ToSql, types::ValueRef};

use super::{text, write};
use crate::{Store, StoreError, games::Outcome, names::MINE};

/// Tells Excel that the file is in UTF-8.
const UTF8: &[u8] = "\u{feff}".as_bytes();

impl Store {
    /// Writes a row per game, with its result, its opening and what its review found. Returns how many there were.
    ///
    /// # Errors
    /// Fails if the library can't be read or `out` not be written.
    pub fn export_game_statistics(&self, out: &mut impl Write) -> Result<u32, StoreError> {
        let both = ["white", "black"];
        let labels = both.iter().flat_map(|side| {
            Label::ALL.map(|label| {
                let label = label.as_str();
                (
                    format!("sum(label = '{label}' AND side = '{side}') AS {side}_{label}"),
                    format!("{side}_{label}"),
                )
            })
        });
        let (sums, columns): (Vec<_>, Vec<_>) = labels.unzip();
        let sql = format!(
            "WITH labels AS MATERIALIZED (
                SELECT review_id, {sums} FROM (
                    SELECT review_id, label,
                        iif((ply % 2 = 1) = (instr(start_fen, ' w ') > 0), 'white', 'black') AS side
                    FROM review_positions JOIN reviews ON reviews.id = review_id JOIN games ON games.id = game_id
                    WHERE label IS NOT NULL)
                GROUP BY review_id)
             SELECT played_on, started_at, source, white, black,
                CASE WHEN plain_name(white) IN ({MINE}) THEN 'white'
                     WHEN plain_name(black) IN ({MINE}) THEN 'black' END AS my_color,
                result,
                CASE {outcome} WHEN {won} THEN 'won' WHEN {drawn} THEN 'drawn' WHEN {lost} THEN 'lost' END AS my_result,
                white_elo, black_elo, time_control, speed, eco, opening, ply_count AS half_moves, excluded, pass AS review,
                round(white_accuracy, 1) AS white_accuracy, round(black_accuracy, 1) AS black_accuracy,
                white_rating AS white_estimated_rating, black_rating AS black_estimated_rating, {columns}
             FROM games LEFT JOIN shown_reviews ON game_id = games.id LEFT JOIN labels ON review_id = shown_reviews.id
             WHERE deleted_at IS NULL ORDER BY played_on, started_at, games.id",
            sums = sums.join(", "),
            columns = columns.join(", "),
            outcome = Outcome::sql(),
            won = Outcome::Won as i64,
            drawn = Outcome::Drawn as i64,
            lost = Outcome::Lost as i64,
        );
        let tx = self.conn.unchecked_transaction()?;
        let own = self.own_name()?;
        let count = self.write_table(&sql, &[(":own", &own)], out)?;
        tx.finish()?;
        Ok(count)
    }

    /// Writes a row per attempt at a puzzle. Returns how many there were.
    ///
    /// # Errors
    /// Fails if the library can't be read or `out` not be written.
    pub fn export_puzzle_statistics(&self, out: &mut impl Write) -> Result<u32, StoreError> {
        self.write_table(
            "WITH themes AS MATERIALIZED (
                SELECT attempt, group_concat(theme, ' ' ORDER BY theme) AS list FROM puzzle_attempt_themes
                GROUP BY attempt)
             SELECT strftime('%Y-%m-%dT%H:%M:%SZ', finished_at / 1000, 'unixepoch') AS finished_at, mode, puzzle,
                round(puzzle_rating) AS puzzle_rating, solved, round(duration_ms / 1000.0, 1) AS seconds,
                round(rating, 1) AS rating, round(rating_change, 1) AS rating_change, list AS themes, kind AS run_kind,
                run
             FROM puzzle_attempts LEFT JOIN themes ON attempt = puzzle_attempts.number
                LEFT JOIN puzzle_runs ON puzzle_runs.number = run
             ORDER BY puzzle_attempts.number",
            &[],
            out,
        )
    }

    fn write_table(
        &self,
        sql: &str,
        values: &[(&str, &dyn ToSql)],
        out: &mut impl Write,
    ) -> Result<u32, StoreError> {
        let columns: Vec<String> = self
            .conn
            .prepare(sql)?
            .column_names()
            .map(str::to_owned)
            .collect();
        write(out, UTF8)?;
        write(out, columns.join(",").as_bytes())?;
        write(out, b"\r\n")?;
        self.each_row(sql, values, |row| {
            for column in 0..columns.len() {
                if column > 0 {
                    write(out, b",")?;
                }
                match row.get_ref(column)? {
                    ValueRef::Integer(number) => write(out, number.to_string().as_bytes())?,
                    ValueRef::Real(number) => write(out, number.to_string().as_bytes())?,
                    ValueRef::Null => {}
                    value => write(out, field(text(value)?).as_bytes())?,
                }
            }
            write(out, b"\r\n")
        })
    }
}

/// A text as CSV has it (RFC 4180). A spreadsheet would take one that begins like a formula for one, and names come from
/// other people.
pub(super) fn field(text: &str) -> String {
    let is_formula = text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = if is_formula {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}
