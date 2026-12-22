-- Marks the file as a Chesson library (migrate.rs).
PRAGMA application_id = 0x4368736e;

-- One row per game, whatever it was imported from. The store decides what counts as the same game (identity.rs).
CREATE TABLE games (
    id           INTEGER PRIMARY KEY,
    source       TEXT    NOT NULL,            -- 'pgn', 'lichess', 'chesscom'
    site_id      TEXT,                        -- the game's id at the site it was played on, e.g. 'lichess:abcdefgh'
    content_key  BLOB    NOT NULL,            -- hash of players, date, start position and main line
    white        TEXT    NOT NULL DEFAULT '?',
    black        TEXT    NOT NULL DEFAULT '?',
    white_elo    INTEGER,
    black_elo    INTEGER,
    result       TEXT    NOT NULL DEFAULT '*',
    time_control TEXT,
    speed        TEXT,                        -- 'bullet', 'blitz', 'rapid', 'classical' or 'daily', when known
    played_on    TEXT,                        -- ISO date when known
    started_at   TEXT,                        -- UTC start time when known, 'YYYY-MM-DDTHH:MM:SSZ'
    eco          TEXT,
    start_fen    TEXT    NOT NULL,
    pgn          TEXT    NOT NULL,
    ply_count    INTEGER NOT NULL,
    imported_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE UNIQUE INDEX games_site_id ON games (site_id) WHERE site_id IS NOT NULL;
-- With the site id, so that finding a copy without one stays fast among many games with the same content.
CREATE INDEX games_content_key ON games (content_key, site_id);
CREATE INDEX games_players ON games (white, black);
CREATE INDEX games_played_on ON games (played_on);

-- One row per position reached. There is no index on the key yet: keeping one up to date makes imports about ten
-- times slower, and only the search by position (FR-DB-02, Phase 2) needs it. That feature adds it in a migration.
CREATE TABLE game_positions (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply     INTEGER NOT NULL,
    key     INTEGER NOT NULL,                 -- Zobrist key stored as signed 64-bit
    clock_ms INTEGER,                         -- time left on the clock of the player who moved
    PRIMARY KEY (game_id, ply)
) STRICT, WITHOUT ROWID;


-- Small settings and flags.
CREATE TABLE kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
