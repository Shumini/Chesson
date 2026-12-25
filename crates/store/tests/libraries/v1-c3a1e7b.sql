-- A library of version 1 as commit c3a1e7b wrote it: a build of #112, with saved analyses and the player's own name.
PRAGMA application_id = 1130918766;
PRAGMA user_version = 1;
BEGIN TRANSACTION;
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
INSERT INTO "accounts" VALUES(2,'lichess','ann','Ann','{"rated":true}','{}',1766600000);
CREATE TABLE deleted_games (
    content_key BLOB NOT NULL,
    site_id     TEXT,
    started_at  TEXT
) STRICT;
INSERT INTO "deleted_games" VALUES(X'8B0384F571E6C47DC0E1FEBA80F31642','lichess:deleted1','2026-11-28T10:00:00Z');
INSERT INTO "deleted_games" VALUES(X'FE67EFDB911FD91D4D1023178AAAC345',NULL,NULL);
CREATE TABLE game_positions (
    game_id INTEGER NOT NULL REFERENCES games (id) ON DELETE CASCADE,
    ply     INTEGER NOT NULL,
    key     INTEGER NOT NULL,                 -- Zobrist key stored as signed 64-bit
    clock_ms INTEGER,                         -- time left on the clock of the player who moved
    PRIMARY KEY (game_id, ply)
) STRICT, WITHOUT ROWID;
INSERT INTO "game_positions" VALUES(1,0,5060803636482931868,NULL);
INSERT INTO "game_positions" VALUES(1,1,-9062197578030825066,180000);
INSERT INTO "game_positions" VALUES(1,2,595762792459712928,180000);
INSERT INTO "game_positions" VALUES(1,3,-3233443880761108323,178000);
INSERT INTO "game_positions" VALUES(1,4,8704797333742910878,179000);
INSERT INTO "game_positions" VALUES(1,5,5409798013178080797,175000);
INSERT INTO "game_positions" VALUES(1,6,1224207606016225163,170000);
INSERT INTO "game_positions" VALUES(2,0,5060803636482931868,NULL);
INSERT INTO "game_positions" VALUES(2,1,2921270632758580205,NULL);
INSERT INTO "game_positions" VALUES(2,2,-6705164527970882597,NULL);
INSERT INTO "game_positions" VALUES(2,3,125953136338339526,NULL);
INSERT INTO "game_positions" VALUES(2,4,-20022920252387784,NULL);
INSERT INTO "game_positions" VALUES(3,0,5060803636482931868,NULL);
INSERT INTO "game_positions" VALUES(3,1,-9003054430788464162,NULL);
INSERT INTO "game_positions" VALUES(3,2,460664201775194104,NULL);
INSERT INTO "game_positions" VALUES(3,3,-8482806413104302849,NULL);
INSERT INTO "game_positions" VALUES(3,4,-274448325378202451,NULL);
INSERT INTO "game_positions" VALUES(3,5,551671236195985012,NULL);
INSERT INTO "game_positions" VALUES(3,6,6650087000524810210,NULL);
INSERT INTO "game_positions" VALUES(4,0,-1879298062865529300,NULL);
INSERT INTO "game_positions" VALUES(4,1,2444444243319765798,NULL);
INSERT INTO "game_positions" VALUES(4,2,-3898243422121992247,NULL);
INSERT INTO "game_positions" VALUES(5,0,5060803636482931868,NULL);
INSERT INTO "game_positions" VALUES(5,1,-9062197578030825066,NULL);
INSERT INTO "game_positions" VALUES(5,2,7227515431820872427,NULL);
INSERT INTO "game_positions" VALUES(6,0,5060803636482931868,NULL);
INSERT INTO "game_positions" VALUES(6,1,-9062197578030825066,NULL);
INSERT INTO "game_positions" VALUES(6,2,-843464636023713340,NULL);
INSERT INTO "game_positions" VALUES(7,0,5060803636482931868,NULL);
INSERT INTO "game_positions" VALUES(7,1,-9003054430788464162,NULL);
INSERT INTO "game_positions" VALUES(7,2,1684873114507344896,NULL);
INSERT INTO "game_positions" VALUES(8,0,5060803636482931868,NULL);
INSERT INTO "game_positions" VALUES(8,1,-9062197578030825066,NULL);
INSERT INTO "game_positions" VALUES(8,2,595762792459712928,NULL);
INSERT INTO "game_positions" VALUES(8,3,-3233443880761108323,NULL);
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
INSERT INTO "games" VALUES(1,'lichess','lichess:abcdefgh',X'B4D8F3202F93CFDB81ADCFF1D1421520','Ann','Ben',1510,1498,'1-0','180+2','blitz','2026-12-01','2026-12-01T18:30:00Z','C50',0,NULL,6,'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1','[Event "Rated blitz game"]
[Site "https://lichess.org/abcdefgh"]
[UTCDate "2026.12.01"]
[UTCTime "18:30:00"]
[White "Ann"]
[Black "Ben"]
[Result "1-0"]
[WhiteElo "1510"]
[BlackElo "1498"]
[TimeControl "180+2"]
[ECO "C50"]

1. e4 { [%clk 0:03:00] } 1... e5 { [%clk 0:03:00] } 2. Nf3 { [%clk 0:02:58] } 2... Nc6 { [%clk 0:02:59] } 3. Bb5 { [%clk 0:02:55] } 3... Nf6 { [%clk 0:02:50] } 1-0
','2026-12-25T11:46:39.296Z');
INSERT INTO "games" VALUES(2,'chesscom','chesscom:live/123456789',X'57D8256E2C207F6666C36C0F69B0A085','ben','Ann',NULL,NULL,'0-1','600','rapid','2026-12-02','2026-12-02T07:05:09Z','A00',0,NULL,4,'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1','[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.12.02"]
[White "ben"]
[Black "Ann"]
[Result "0-1"]
[ECO "A00"]
[TimeControl "600"]
[UTCDate "2026.12.02"]
[UTCTime "07:05:09"]
[Link "https://www.chess.com/game/live/123456789"]

1. f3 e5 2. g4 Qh4# 0-1
','2026-12-25T11:46:39.298Z');
INSERT INTO "games" VALUES(3,'pgn',NULL,X'BD112BB5AB526D2DB11F3C28C442C8B8','Müller, Jürgen','Ann',NULL,NULL,'1/2-1/2',NULL,NULL,NULL,NULL,NULL,0,NULL,6,'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1','[White "Müller, Jürgen"]
[Black "Ann"]
[Date "1987.??.??"]
[Result "1/2-1/2"]

1. d4 d5 2. c4 e6 3. Nc3 Nf6 1/2-1/2
','2026-12-25T11:46:39.298Z');
INSERT INTO "games" VALUES(4,'pgn',NULL,X'4A4FDD2A9BD4D3601BEA9ADE4B741D84','Ann','?',NULL,NULL,'*',NULL,NULL,NULL,NULL,'B01',0,NULL,2,'4k3/8/8/8/8/8/4P3/4K3 w - - 0 1','[White "Ann"]
[Black "?"]
[Result "*"]
[ECO "B01"]
[SetUp "1"]
[FEN "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1"]

1. e4 Kd7 *
','2026-12-25T11:46:39.298Z');
INSERT INTO "games" VALUES(5,'pgn',NULL,X'DFF747829C8F83A763E36B0543A299FE','Left','Out',NULL,NULL,'1-0',NULL,NULL,'2026-11-30',NULL,NULL,1,NULL,2,'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1','[White "Left"]
[Black "Out"]
[Date "2026.11.30"]
[Result "1-0"]

1. e4 c5 1-0
','2026-12-25T11:46:39.298Z');
INSERT INTO "games" VALUES(6,'pgn',NULL,X'FE67EFDB911FD91D4D1023178AAAC345','Soon','Gone',NULL,NULL,'0-1',NULL,NULL,'2026-11-29',NULL,NULL,0,1798199199,2,'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1','[White "Soon"]
[Black "Gone"]
[Date "2026.11.29"]
[Result "0-1"]

1. e4 e6 0-1
','2026-12-25T11:46:39.299Z');
INSERT INTO "games" VALUES(7,'lichess','lichess:deleted1',X'8B0384F571E6C47DC0E1FEBA80F31642','Gone','Ann',NULL,NULL,'0-1',NULL,NULL,'2026-11-28','2026-11-28T10:00:00Z',NULL,0,1798199199,2,'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1','[Site "https://lichess.org/deleted1"]
[White "Gone"]
[Black "Ann"]
[UTCDate "2026.11.28"]
[UTCTime "10:00:00"]
[Result "0-1"]

1. d4 f5 0-1
','2026-12-25T11:46:39.299Z');
INSERT INTO "games" VALUES(8,'analysis',NULL,X'32D880001B62DEF87D3003AE2611A63A','?','?',NULL,NULL,'*',NULL,NULL,'2026-12-25',NULL,NULL,1,NULL,3,'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1','[Event "?"]
[Site "?"]
[Date "2026.12.25"]
[Round "?"]
[White "?"]
[Black "?"]
[Result "*"]

1. e4 { Good } 1... e5 (1... c5 2. Nf3) 2. Nf3 *
','2026-12-25T11:46:39.300Z');
CREATE TABLE jobs (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    task   TEXT NOT NULL,                     -- JSON: what to do (crates/jobs)
    state  TEXT NOT NULL,                     -- JSON: whether it waits, is paused or has failed
    report TEXT NOT NULL                      -- JSON: what was done so far
) STRICT;
INSERT INTO "jobs" VALUES(2,'{"sync":{"account":2,"site":"lichess"}}','"paused"','"nothing"');
CREATE TABLE kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
INSERT INTO "kv" VALUES('offline','1');
INSERT INTO "kv" VALUES('profile_name','Anna');
CREATE TABLE my_names (
    plain TEXT PRIMARY KEY,                   -- the name as it is compared (identity.rs)
    name  TEXT NOT NULL                       -- the name as it is shown
) STRICT, WITHOUT ROWID;
INSERT INTO "my_names" VALUES('gone','Gone');
INSERT INTO "my_names" VALUES('jürgen müller','Müller,  Jürgen');
CREATE UNIQUE INDEX games_site_id ON games (site_id) WHERE site_id IS NOT NULL;
CREATE INDEX games_content_key ON games (content_key, site_id);
CREATE INDEX games_players ON games (white, black);
CREATE INDEX games_played_on ON games (played_on);
CREATE INDEX games_deleted_at ON games (deleted_at) WHERE deleted_at IS NOT NULL;
CREATE VIEW counted_games AS SELECT * FROM games WHERE deleted_at IS NULL AND excluded = 0;
CREATE INDEX deleted_games_content_key ON deleted_games (content_key);
CREATE INDEX deleted_games_site_id ON deleted_games (site_id) WHERE site_id IS NOT NULL;
DELETE FROM "sqlite_sequence";
INSERT INTO "sqlite_sequence" VALUES('accounts',2);
INSERT INTO "sqlite_sequence" VALUES('jobs',2);
COMMIT;
