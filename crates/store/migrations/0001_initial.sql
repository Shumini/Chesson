-- Marks the file as a Chesson library (migrate.rs).
PRAGMA application_id = 0x4368736e;

-- One row per game, whatever it was imported from. The store decides what counts as the same game (identity.rs).
CREATE TABLE games (
    id           INTEGER PRIMARY KEY,
    source       TEXT    NOT NULL,            -- 'pgn', 'lichess', 'chesscom' or 'analysis'
    site_id      TEXT,                        -- the game's id at the site it was played on, e.g. 'lichess:abcdefgh'
    content_key  BLOB    NOT NULL,            -- hash of players, date, start position and main line;
                                              -- random for an analysis, which is never a copy of a game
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
    excluded     INTEGER NOT NULL DEFAULT 0,  -- 1: left out of statistics
    deleted_at   INTEGER,                     -- Unix time of a deletion that can still be undone
    ply_count    INTEGER NOT NULL,
    start_fen    TEXT    NOT NULL,
    pgn          TEXT    NOT NULL,            -- long: SQLite reads all of it to get at what comes after
    imported_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE UNIQUE INDEX games_site_id ON games (site_id) WHERE site_id IS NOT NULL;
-- With the site id, so that finding a copy without one stays fast among many games with the same content.
CREATE INDEX games_content_key ON games (content_key, site_id);
CREATE INDEX games_players ON games (white, black);
CREATE INDEX games_played_on ON games (played_on);
CREATE INDEX games_deleted_at ON games (deleted_at) WHERE deleted_at IS NOT NULL;

-- The games that statistics are made of. Every report reads this, never the table.
CREATE VIEW counted_games AS SELECT * FROM games WHERE deleted_at IS NULL AND excluded = 0;

-- The names the player uses besides their own, which is in kv, and those of their accounts: over the board, and at
-- sites whose account was removed or renamed.
CREATE TABLE my_names (
    plain TEXT PRIMARY KEY,                   -- the name as it is compared (identity.rs)
    name  TEXT NOT NULL                       -- the name as it is shown
) STRICT, WITHOUT ROWID;

-- One row per position reached. There is no index on the key yet: keeping one up to date makes imports about ten
-- times slower, and only the search by position (FR-DB-02, Phase 2) needs it. That feature adds it in a migration.
CREATE TABLE game_positions (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply     INTEGER NOT NULL,
    key     INTEGER NOT NULL,                 -- Zobrist key stored as signed 64-bit
    clock_ms INTEGER,                         -- time left on the clock of the player who moved
    PRIMARY KEY (game_id, ply)
) STRICT, WITHOUT ROWID;

-- Games the player deleted, so that the next sync of an account doesn't bring them back.
-- Same columns as in `games`, because a copy from a file may not say where the game was played.
CREATE TABLE deleted_games (
    content_key BLOB NOT NULL,
    site_id     TEXT,
    started_at  TEXT
) STRICT;

CREATE INDEX deleted_games_content_key ON deleted_games (content_key);
CREATE INDEX deleted_games_site_id ON deleted_games (site_id) WHERE site_id IS NOT NULL;

-- The player's names at chess sites whose games are fetched from there.
CREATE TABLE accounts (
    id        INTEGER PRIMARY KEY AUTOINCREMENT, -- never used twice: a sync of a removed one may still run
    site      TEXT    NOT NULL,               -- 'chesscom' or 'lichess', as in games.source
    plain     TEXT    NOT NULL,               -- the name as it is compared
    name      TEXT    NOT NULL,               -- the name as the site writes it
    filters   TEXT    NOT NULL,               -- JSON: which games to fetch (crates/online)
    progress  TEXT    NOT NULL DEFAULT '{}',  -- JSON: what was fetched so far (crates/online)
    synced_at INTEGER,                        -- Unix time when the last complete sync ended
    UNIQUE (site, plain)
) STRICT;

-- Work in the background that isn't finished, so that it goes on after a restart.
CREATE TABLE jobs (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    task   TEXT NOT NULL,                     -- JSON: what to do (crates/jobs)
    state  TEXT NOT NULL,                     -- JSON: whether it waits, is paused or has failed
    report TEXT NOT NULL                      -- JSON: what was done so far
) STRICT;

-- Small settings and flags.
CREATE TABLE kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
