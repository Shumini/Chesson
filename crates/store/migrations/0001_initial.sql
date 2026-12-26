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
    eco          TEXT,                        -- the opening by its code and name in English, when it has one
    opening      TEXT,                        -- (chesson-core finds it from the positions, not from the PGN's tags)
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

-- What an engine made of a game (ADR 0026): the quick review, and beside it the deep one that the player asked for (ADR
-- 0031). A review goes when its game does, or gets more moves.
CREATE TABLE reviews (
    id              INTEGER PRIMARY KEY,
    game_id         INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    pass            TEXT    NOT NULL,         -- 'quick' or 'deep'
    scoring_version INTEGER NOT NULL,         -- of docs/spec/scoring.md
    engine          TEXT    NOT NULL,         -- name and version
    nodes           INTEGER,                  -- how far each position was searched: so many nodes in a quick review,
    depth           INTEGER,                  -- and in a deep one to this depth
    seconds         INTEGER,                  -- or for so long
    lines           INTEGER NOT NULL,
    hash_mb         INTEGER NOT NULL,
    white_accuracy  REAL,                     -- 0 to 100; nothing for a player who made no move
    black_accuracy  REAL,
    white_rating    INTEGER,                  -- estimated; nothing for a player who made few moves
    black_rating    INTEGER,
    middlegame_ply  INTEGER,                  -- the first position of the phase, if the game got there
    endgame_ply     INTEGER,
    reviewed_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (game_id, pass),
    CHECK ((pass = 'quick') = (nodes IS NOT NULL)),
    CHECK ((pass = 'deep') = ((depth IS NULL) <> (seconds IS NULL)))
) STRICT;

-- The review of each game that counts: the deep one if there is one. The games list and the training read this.
CREATE VIEW shown_reviews AS SELECT * FROM reviews WHERE pass = 'deep'
    OR NOT EXISTS (SELECT 1 FROM reviews AS deep WHERE deep.game_id = reviews.game_id AND deep.pass = 'deep');

-- The games that the player asked to have reviewed, until that is done. The newest games, which are reviewed by
-- themselves, are not in it.
CREATE TABLE review_queue (
    game_id  INTEGER PRIMARY KEY REFERENCES games (id) ON DELETE CASCADE,
    depth    INTEGER,                         -- of a deep review, as in `reviews`. Without both, a quick one is enough
    seconds  INTEGER,
    is_first INTEGER NOT NULL,                -- 1: before all others, because the player has the game open
    is_left  INTEGER NOT NULL DEFAULT 0,      -- 1: the player cancelled it, and can still go back on that
    CHECK (depth IS NULL OR seconds IS NULL)
) STRICT;

-- What an unfinished deep review has found so far. One can take many minutes, which a restart must not lose.
CREATE TABLE review_drafts (
    game_id INTEGER NOT NULL REFERENCES review_queue (game_id) ON DELETE CASCADE,
    look    TEXT    NOT NULL,                 -- 'first', or one of the closer ones: 'only_move', 'lapse'
    ply     INTEGER NOT NULL,
    engine  TEXT    NOT NULL,                 -- name and version, the same in all rows of a game
    lines   TEXT    NOT NULL,                 -- as in `review_positions`
    PRIMARY KEY (game_id, look, ply)
) STRICT, WITHOUT ROWID;

-- One row per position of a reviewed game, with the move that led to it. Scores are from White's point of view.
CREATE TABLE review_positions (
    review_id INTEGER NOT NULL REFERENCES reviews (id) ON DELETE CASCADE,
    ply       INTEGER NOT NULL,
    cp        INTEGER,                        -- in hundredths of a pawn, or
    mate      INTEGER,                        -- mate in so many moves; 0: the side to move is checkmated
    white_win REAL    NOT NULL,               -- 0 to 100
    lines     TEXT    NOT NULL,               -- the best lines, best first, one per row: 'cp 31 e2e4 e7e5'
    label     TEXT,                           -- of the move that led here, 'brilliant' to 'blunder'
    accuracy  REAL,                           -- of that move, 0 to 100
    best      TEXT,                           -- what the engine would have played instead, or the move itself
    PRIMARY KEY (review_id, ply),
    CHECK ((cp IS NULL) <> (mate IS NULL))
) STRICT, WITHOUT ROWID;

-- The tactics in a reviewed game (docs/spec/tactics.md).
CREATE TABLE motifs (
    id        INTEGER PRIMARY KEY,
    review_id INTEGER NOT NULL REFERENCES reviews (id) ON DELETE CASCADE,
    ply       INTEGER NOT NULL,               -- the move that found, missed or allowed it
    side      TEXT    NOT NULL,               -- whose move that was: 'white' or 'black'
    outcome   TEXT    NOT NULL,               -- 'found', 'missed' or 'allowed'
    motif     TEXT    NOT NULL,               -- 'fork', 'pin', 'skewer', 'discovered_attack', ...
    piece     TEXT    NOT NULL,               -- the piece that does it: 'n'
    square    TEXT    NOT NULL,               -- and its square: 'c7'
    targets   TEXT    NOT NULL                -- what it is aimed at: 'ke8 ra8'
) STRICT;

CREATE INDEX motifs_review_id ON motifs (review_id);

-- The mistakes in a reviewed game that make a puzzle, because one other move was clearly the best
-- (docs/specs/own-mistakes.md).
CREATE TABLE mistakes (
    review_id INTEGER NOT NULL REFERENCES reviews (id) ON DELETE CASCADE,
    ply       INTEGER NOT NULL,               -- the move that was wrong
    side      TEXT    NOT NULL,               -- who played it: 'white' or 'black'
    position  TEXT    NOT NULL,               -- the one before it: the first four fields of its FEN
    PRIMARY KEY (review_id, ply)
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

-- The plan of each training day (docs/specs/today.md).
CREATE TABLE plans (
    day         TEXT    PRIMARY KEY,          -- its date. The day begins at 4 in the morning, where the player is
    minutes     INTEGER NOT NULL,             -- what the player wanted when it was made: so many minutes
    size        INTEGER NOT NULL,             -- and so many tasks
    has_game    INTEGER NOT NULL,             -- 1: there was a game of the player to plan with
    is_replaced INTEGER NOT NULL DEFAULT 0    -- 1: the player has taken another task for one of them
) STRICT, WITHOUT ROWID;

-- Its tasks. How the puzzles of a task went is in its attempts.
CREATE TABLE plan_tasks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT, -- never used twice: the page may show one that was replaced
    day         TEXT    NOT NULL REFERENCES plans (day) ON DELETE CASCADE,
    place       INTEGER NOT NULL,             -- the first one is 0
    kind        TEXT    NOT NULL,             -- 'review', 'mistakes', 'puzzles', 'theme' or 'rush'
    detail      TEXT,                         -- the theme, as Lichess writes it, or the kind of the run
    game_id     INTEGER REFERENCES games (id) ON DELETE SET NULL, -- the one to review
    amount      INTEGER NOT NULL,             -- how many puzzles
    minutes     INTEGER NOT NULL,             -- how long it takes, by estimate
    started_at  INTEGER,                      -- Unix time in milliseconds
    finished_at INTEGER,
    duration_ms INTEGER NOT NULL DEFAULT 0,   -- how long the player looked at the review
    UNIQUE (day, place),
    CHECK ((detail IS NOT NULL) = (kind IN ('theme', 'rush'))),
    CHECK (game_id IS NULL OR kind = 'review')
) STRICT;

CREATE INDEX plan_tasks_game_id ON plan_tasks (game_id) WHERE game_id IS NOT NULL;

-- The runs of puzzle rush. A run is there from its first finished puzzle on. How it went is in its attempts.
CREATE TABLE puzzle_runs (
    number INTEGER PRIMARY KEY,
    id     BLOB    NOT NULL UNIQUE DEFAULT (randomblob(16)), -- the same on every device of the player
    kind   TEXT    NOT NULL                   -- 'three_minutes', 'five_minutes' or 'survival'
) STRICT;

-- One row per finished attempt at a puzzle. It holds all that is needed from the puzzle, because the pack that the
-- puzzle came from can be deleted.
CREATE TABLE puzzle_attempts (
    number           INTEGER PRIMARY KEY,     -- in the order in which they were finished here
    id               BLOB    NOT NULL UNIQUE DEFAULT (randomblob(16)), -- the same on every device of the player
    puzzle           TEXT    NOT NULL,        -- its id at Lichess, or the position of a mistake
    puzzle_rating    REAL,
    puzzle_deviation REAL,
    mode             TEXT    NOT NULL,        -- 'rated', 'rush' or 'mistake', one of the player's own
    run              INTEGER REFERENCES puzzle_runs (number), -- the run that it was part of, in a rush
    task             INTEGER REFERENCES plan_tasks (id), -- the task of a plan that it counts for
    solved           INTEGER NOT NULL,        -- 1: every move right at the first try, without help
    finished_at      INTEGER NOT NULL,        -- Unix time in milliseconds
    duration_ms      INTEGER NOT NULL,        -- how long the player thought
    rating           REAL,                    -- the player's afterwards (docs/specs/rated-puzzles.md)
    deviation        REAL,
    volatility       REAL,
    rating_change    REAL,
    CHECK ((mode = 'mistake') = (puzzle_rating IS NULL)),
    CHECK ((mode = 'mistake') = (puzzle_deviation IS NULL)),
    CHECK ((mode = 'rush') = (run IS NOT NULL)),
    -- Only rated puzzles change the rating.
    CHECK ((mode = 'rated') = (rating IS NOT NULL AND deviation IS NOT NULL AND volatility IS NOT NULL
                               AND rating_change IS NOT NULL))
) STRICT;

CREATE INDEX puzzle_attempts_puzzle ON puzzle_attempts (puzzle);
CREATE INDEX puzzle_attempts_run ON puzzle_attempts (run) WHERE run IS NOT NULL;
CREATE INDEX puzzle_attempts_task ON puzzle_attempts (task) WHERE task IS NOT NULL;

-- The themes of the puzzle of each attempt, as Lichess writes them: 'mateIn2'.
CREATE TABLE puzzle_attempt_themes (
    theme   TEXT    NOT NULL,
    attempt INTEGER NOT NULL REFERENCES puzzle_attempts (number) ON DELETE CASCADE,
    PRIMARY KEY (theme, attempt)
) STRICT, WITHOUT ROWID;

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
