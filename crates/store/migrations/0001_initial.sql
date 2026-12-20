-- Games imported from any source. (source, source_id) makes re-imports idempotent.
CREATE TABLE games (
    id           INTEGER PRIMARY KEY,
    source       TEXT    NOT NULL,            -- 'pgn', 'lichess', 'chesscom'
    source_id    TEXT    NOT NULL,            -- site game id, or a content hash for files
    white        TEXT    NOT NULL DEFAULT '?',
    black        TEXT    NOT NULL DEFAULT '?',
    white_elo    INTEGER,
    black_elo    INTEGER,
    result       TEXT    NOT NULL DEFAULT '*',
    time_control TEXT,
    played_on    TEXT,                        -- ISO date when known
    eco          TEXT,
    start_fen    TEXT    NOT NULL,
    pgn          TEXT    NOT NULL,
    ply_count    INTEGER NOT NULL,
    imported_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (source, source_id)
) STRICT;

CREATE INDEX games_players ON games (white, black);
CREATE INDEX games_played_on ON games (played_on);

-- One row per position reached, for "games that reached this position".
CREATE TABLE game_positions (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply     INTEGER NOT NULL,
    key     INTEGER NOT NULL,                 -- Zobrist key stored as signed 64-bit
    PRIMARY KEY (game_id, ply)
) STRICT, WITHOUT ROWID;

CREATE INDEX game_positions_key ON game_positions (key);

-- Small settings and flags.
CREATE TABLE kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
