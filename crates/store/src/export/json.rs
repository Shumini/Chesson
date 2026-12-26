//! Everything as JSON. SQLite writes each part of it, so that a big library is never in memory as a whole.
//!
//! What a subquery gives is only a text to SQLite, until `json()` says that it is JSON.

use std::io::Write;

use serde_json::json;

use super::{not_json, schema, text, write};
use crate::{Store, StoreError};

/// The lists, with a statement that gives each of their members as JSON.
pub(super) const LISTS: [(&str, &str); 6] = [
    (
        "accounts",
        "SELECT json_object(
            'site', site, 'name', name, 'filters', json(filters),
            'syncedAt', strftime('%Y-%m-%dT%H:%M:%SZ', synced_at, 'unixepoch'))
         FROM accounts ORDER BY id",
    ),
    (
        "games",
        "SELECT json_object(
            'id', id, 'source', source, 'siteId', site_id, 'white', white, 'black', black, 'whiteElo', white_elo,
            'blackElo', black_elo, 'result', result, 'timeControl', time_control, 'speed', speed,
            'playedOn', played_on, 'startedAt', started_at, 'eco', eco, 'opening', opening, 'startFen', start_fen,
            'plyCount', ply_count, 'isExcluded', json(iif(excluded, 'true', 'false')), 'importedAt', imported_at,
            'clocks', json((
                SELECT iif(count(clock_ms) = 0, NULL, json_group_array(clock_ms ORDER BY ply))
                FROM game_positions WHERE game_id = games.id AND ply > 0)),
            'reviews', json((
                SELECT json_group_array(json_object(
                    'pass', pass, 'scoringVersion', scoring_version, 'engine', engine, 'nodes', nodes,
                    'depth', depth, 'seconds', seconds, 'lines', lines, 'hashMb', hash_mb,
                    'whiteAccuracy', white_accuracy, 'blackAccuracy', black_accuracy,
                    'whiteRating', white_rating, 'blackRating', black_rating,
                    'middlegamePly', middlegame_ply, 'endgamePly', endgame_ply, 'reviewedAt', reviewed_at,
                    'positions', json((
                        SELECT json_group_array(json_object(
                            'ply', ply, 'cp', cp, 'mate', mate, 'whiteWin', white_win,
                            'lines', json(iif(lines = '', '[]', '[\"' || replace(lines, char(10), '\",\"') || '\"]')),
                            'label', label, 'accuracy', accuracy, 'best', best) ORDER BY ply)
                        FROM review_positions WHERE review_id = reviews.id)),
                    'motifs', json((
                        SELECT json_group_array(json_object(
                            'ply', ply, 'side', side, 'outcome', outcome, 'motif', motif, 'piece', piece,
                            'square', square,
                            'targets', json(iif(targets = '', '[]', '[\"' || replace(targets, ' ', '\",\"') || '\"]')))
                            ORDER BY id)
                        FROM motifs WHERE review_id = reviews.id)),
                    'mistakes', json((
                        SELECT json_group_array(json_object('ply', ply, 'side', side, 'position', position)
                            ORDER BY ply)
                        FROM mistakes WHERE review_id = reviews.id))) ORDER BY pass DESC)
                FROM reviews WHERE game_id = games.id)),
            'pgn', pgn)
         FROM games WHERE deleted_at IS NULL ORDER BY id",
    ),
    (
        "deletedGames",
        "SELECT json_object('contentKey', lower(hex(content_key)), 'siteId', site_id, 'startedAt', started_at)
         FROM deleted_games ORDER BY rowid",
    ),
    (
        "puzzleRuns",
        "SELECT json_object('id', lower(hex(id)), 'kind', kind) FROM puzzle_runs ORDER BY number",
    ),
    (
        "puzzleAttempts",
        "WITH themes AS MATERIALIZED (
            SELECT attempt, json_group_array(theme ORDER BY theme) AS list FROM puzzle_attempt_themes
            GROUP BY attempt)
         SELECT json_object(
            'id', lower(hex(id)), 'puzzle', puzzle, 'puzzleRating', puzzle_rating,
            'puzzleDeviation', puzzle_deviation, 'mode', mode,
            'run', (SELECT lower(hex(puzzle_runs.id)) FROM puzzle_runs WHERE number = run), 'planTask', task,
            'isSolved', json(iif(solved, 'true', 'false')),
            'finishedAt', strftime('%Y-%m-%dT%H:%M:%fZ', finished_at / 1000.0, 'unixepoch'),
            'durationMs', duration_ms, 'rating', rating, 'deviation', deviation, 'volatility', volatility,
            'ratingChange', rating_change, 'themes', json(coalesce(list, '[]')))
         FROM puzzle_attempts LEFT JOIN themes ON attempt = number ORDER BY number",
    ),
    (
        "plans",
        "SELECT json_object(
            'day', day, 'minutes', minutes, 'size', size, 'hasGame', json(iif(has_game, 'true', 'false')),
            'isReplaced', json(iif(is_replaced, 'true', 'false')),
            'tasks', json((
                SELECT json_group_array(json_object(
                    'id', id, 'kind', kind, 'detail', detail, 'game', game_id, 'amount', amount,
                    'minutes', minutes,
                    'startedAt', strftime('%Y-%m-%dT%H:%M:%fZ', started_at / 1000.0, 'unixepoch'),
                    'finishedAt', strftime('%Y-%m-%dT%H:%M:%fZ', finished_at / 1000.0, 'unixepoch'),
                    'durationMs', duration_ms) ORDER BY place)
                FROM plan_tasks WHERE plan_tasks.day = plans.day)))
         FROM plans ORDER BY day",
    ),
];

/// All settings but the player's name, which has a place of its own, and the note about the token in the keychain.
pub(super) const SETTINGS: &str = "SELECT json_group_object(key, value) FROM
    (SELECT key, value FROM kv WHERE key NOT IN ('profile_name', 'lichess_token') ORDER BY key)";

impl Store {
    /// Writes everything as JSON, as `docs/spec/export-1.schema.json` describes it. `now` is in milliseconds of Unix time.
    ///
    /// # Errors
    /// Fails if the library can't be read or `out` not be written.
    pub fn export_json(
        &self,
        app_version: &str,
        now: i64,
        out: &mut impl Write,
    ) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        let exported_at: String = tx.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1 / 1000, 'unixepoch')",
            [now],
            |row| row.get(0),
        )?;
        let player = json!({ "name": self.profile_name()?, "otherNames": self.my_names()? });
        let settings: String = tx.query_row(SETTINGS, [], |row| row.get(0))?;
        write(out, b"{")?;
        for (name, value) in [
            ("$schema", schema().as_str()),
            ("exportedAt", &exported_at),
            ("appVersion", app_version),
        ] {
            let value = serde_json::to_string(value).map_err(not_json)?;
            write(out, format!("\"{name}\":{value},\n").as_bytes())?;
        }
        write(out, format!("\"player\":{player},\n").as_bytes())?;
        for (name, sql) in LISTS {
            write(out, format!("\"{name}\":[").as_bytes())?;
            let mut before = "\n";
            self.each_row(sql, &[], |row| {
                write(out, before.as_bytes())?;
                before = ",\n";
                write(out, text(row.get_ref(0)?)?.as_bytes())
            })?;
            write(out, b"],\n")?;
        }
        write(out, format!("\"settings\":{settings}}}\n").as_bytes())
    }
}
