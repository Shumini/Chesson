//! The commands of the boards where the player tries moves: the engine, and the tree of moves of the Analyze screen and
//! of the review.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use chesson_analysis::Eval;
use chesson_core::{
    Castling, CoreError, Draft, GameTree, MoveId, PositionProblem, Study, TreeMove,
    position_problems,
};
use chesson_engine::{
    Engine, Failure, Heat, Live, Machine, News, Order, Program, Question, Score, Settings,
    State as EngineState,
};
use chesson_review::Reviewer;
use chesson_store::{AnalysisKey, OpenAnalysis, Store, StoreError};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, Runtime, State, ipc::Channel};

use crate::{
    commands::{AppError, MoveDto, StatusDto, run_blocking},
    library::GameId,
    store::SharedStore,
    training::{FinishedPuzzleDto, Training},
    watch::{Page, Waker, follow, lock},
};

/// The most lines at once (FR-ANA-01).
const MAX_LINES: u32 = 5;
/// How many moves of a line the page gets.
const MAX_LINE_MOVES: usize = 24;
/// What the player chose for the engine, by their names in the library.
const THREADS: &str = "engine_threads";
const HASH_MB: &str = "engine_hash_mb";
const TIME_LIMIT: &str = "engine_time_limit_seconds";
/// How long the engine may think about one position, to choose from.
const TIME_LIMITS_SECONDS: [u32; 5] = [10, 30, 60, 300, 900];
/// How long it thinks unless the player chooses something else (FR-ANA-01). Longer hardly changes what it says, and keeps
/// the computer warm.
const USUAL_TIME_LIMIT_SECONDS: u32 = 30;
/// How the library keeps that there is no limit, because nothing there means that nobody chose.
const NO_TIME_LIMIT: u32 = 0;
/// How long after a change the analysis is written to the library. Who plays through a game quickly makes it write once.
const KEEP_AFTER: Duration = Duration::from_millis(300);

/// The analysis on the board and the engine that thinks about it. They belong to the app, so both are as they were
/// after a look at another screen.
#[derive(Clone)]
pub(crate) struct Analyze(Arc<Desk>);

struct Desk {
    store: SharedStore,
    program: Program,
    /// Slows the engine down when the computer is hot.
    heat: Option<Heat>,
    machine: Machine,
    page: Arc<Page<AnalysisDto>>,
    engine: Mutex<EngineDesk>,
    /// Makes room for the engine here while it thinks.
    reviewer: Reviewer,
    /// Has the puzzle that the player wants to look at more closely.
    training: Training,
    analysis: Mutex<Work>,
    /// The game that is reviewed, with the moves that the player tried in it.
    review: Mutex<Work>,
    /// Held while the analysis is saved, so that a second save finds the game of the first.
    saving: Mutex<()>,
    /// Whether the analysis that was open when the app was closed is in `work`.
    is_open: Mutex<bool>,
    /// Held while the analysis is kept for the next start, so that an older one never comes after a newer.
    keeping: Mutex<()>,
    changed: Waker,
}

#[derive(Default)]
struct EngineDesk {
    live: Option<Live>,
    /// How long it thinks about a position at most. Read together with the settings that `live` starts with.
    time_limit: Option<Duration>,
    /// The newest wish of the page. Older ones that arrive late are dropped.
    newest: u32,
}

#[derive(Default)]
struct Work {
    study: Study,
    /// The move that the player looks at, and whether from Black's side.
    at: MoveId,
    from_black: bool,
    /// Whether all this is kept for the next start of the app.
    is_kept: bool,
    /// Counts up with every answer, so that the page can tell which one is the newest.
    revision: u32,
    /// By [`Study::analysis`], what is in the library.
    saved: HashMap<u32, Saved>,
    /// The number and the text of the game that is reviewed.
    game: Option<(GameId, String)>,
}

struct Saved {
    key: AnalysisKey,
    /// The moves that it has there. `None` if that isn't known, only that they aren't those on the board.
    tree: Option<GameTree>,
    /// Whether the library still had it when the page asked last.
    is_there: bool,
}

impl Analyze {
    pub(crate) fn new(
        store: SharedStore,
        program: Program,
        heat: Option<Heat>,
        reviewer: Reviewer,
        training: Training,
    ) -> Self {
        let (changed, wakes) = Waker::new();
        let desk = Arc::new(Desk {
            store,
            program,
            heat,
            machine: Machine::this(),
            page: Arc::default(),
            engine: Mutex::default(),
            reviewer,
            training,
            analysis: Mutex::default(),
            review: Mutex::default(),
            saving: Mutex::default(),
            is_open: Mutex::default(),
            keeping: Mutex::default(),
            changed,
        });
        follow(wakes, Arc::downgrade(&desk), |desk| {
            std::thread::sleep(KEEP_AFTER);
            desk.keep();
        });
        Self(desk)
    }
}

/// Keeps the last changes, which may be newer than what was written. Call it when the app ends.
pub(crate) fn close<R: Runtime>(app: &AppHandle<R>) {
    if let Some(analyze) = app.try_state::<Analyze>() {
        analyze.0.keep();
    }
}

impl Analyze {
    /// Puts a game on the board of the review. If it is there already, the moves that the player tried stay.
    pub(crate) fn review(&self, id: GameId, pgn: &str) -> Result<StudyDto, AppError> {
        let mut work = self.0.work(BoardDto::Review);
        if work
            .game
            .as_ref()
            .is_none_or(|(game, text)| *game != id || text != pgn)
        {
            let tree = GameTree::from_pgn(pgn)?.tree;
            *work = Work {
                study: Study::of_game(tree),
                revision: work.revision,
                game: Some((id, pgn.to_owned())),
                ..Work::default()
            };
        }
        Ok(work.answer())
    }

    /// The game that is reviewed, with the moves that the player tried.
    pub(crate) fn reviewed(&self) -> Option<(GameId, GameTree)> {
        let work = self.0.work(BoardDto::Review);
        let (id, _) = work.game.as_ref()?;
        Some((*id, work.study.tree().clone()))
    }
}

/// The engine that comes with the app. It runs behind a second copy of the app, so that it never outlives it.
pub(crate) fn bundled_engine() -> std::io::Result<Program> {
    let app = std::env::current_exe()?;
    let name = format!("chesson-stockfish{}", std::env::consts::EXE_SUFFIX);
    let engine = app.with_file_name(name);
    // `pnpm dev` runs the app without an installer, from where `pnpm engine:fetch` put the engine.
    #[cfg(debug_assertions)]
    let engine = if engine.exists() {
        engine
    } else {
        format!(
            "{}/binaries/chesson-stockfish-{}{}",
            env!("CARGO_MANIFEST_DIR"),
            env!("TAURI_ENV_TARGET_TRIPLE"),
            std::env::consts::EXE_SUFFIX
        )
        .into()
    };
    Ok(Program::new(engine).guarded_by(app))
}

impl Desk {
    fn work(&self, board: BoardDto) -> MutexGuard<'_, Work> {
        lock(match board {
            BoardDto::Analysis => &self.analysis,
            BoardDto::Review => &self.review,
        })
    }

    /// Puts the analysis that was open when the app was closed on its board, the first time.
    fn open(&self, board: BoardDto) -> Result<(), AppError> {
        let mut is_open = lock(&self.is_open);
        if *is_open || board != BoardDto::Analysis {
            return Ok(());
        }
        if let Some(open) = self.store.with(|store| store.open_analysis())? {
            let mut work = self.work(BoardDto::Analysis);
            let saved = open.key.map(|key| Saved {
                key,
                tree: open.is_saved.then(|| open.tree.clone()),
                is_there: true,
            });
            work.study = Study::reopened(open.tree);
            let analysis = work.study.analysis();
            work.saved.extend(saved.map(|saved| (analysis, saved)));
            work.at = open.at;
            work.from_black = open.from_black;
        }
        // Until the player changes something. That also keeps what this version of the app can't read.
        self.work(BoardDto::Analysis).is_kept = true;
        *is_open = true;
        Ok(())
    }

    /// Notes what the player looks at in the analysis.
    fn look(&self, at: MoveId, from_black: bool) {
        let mut work = self.work(BoardDto::Analysis);
        if (work.at, work.from_black) != (at, from_black) {
            work.at = at;
            work.from_black = from_black;
            self.note_change(&mut work);
        }
    }

    fn note_change(&self, work: &mut Work) {
        work.is_kept = false;
        self.changed.wake();
    }

    /// Writes the analysis to the library, for the next start of the app, unless that was done.
    fn keep(&self) {
        let _keeping = lock(&self.keeping);
        // Before that there is nothing new to keep, and what was kept must not be lost.
        if !*lock(&self.is_open) {
            return;
        }
        let open = {
            let mut work = self.work(BoardDto::Analysis);
            if work.is_kept {
                return;
            }
            work.is_kept = true;
            work.to_keep()
        };
        if let Err(e) = self.store.with(|store| store.keep_open_analysis(&open)) {
            // The next change tries again.
            self.work(BoardDto::Analysis).is_kept = false;
            tracing::warn!("the open analysis was not kept: {e}");
        }
    }

    /// Lets the engine think about `question`. It is started if need be.
    fn analyse(&self, order: OrderDto, question: Question) -> Result<(), AppError> {
        if lock(&self.engine).live.is_none() {
            // Read before the engine is locked, because the library can take a while.
            let (settings, time_limit) = self
                .store
                .with(|store| Ok((settings(store, self.machine)?, time_limit(store)?)))?;
            let mut engine = lock(&self.engine);
            if engine.live.is_none() {
                let (page, reviewer) = (Arc::clone(&self.page), self.reviewer.clone());
                let tell = move |news: News| {
                    let is_busy =
                        matches!(news.state, EngineState::Starting | EngineState::Thinking);
                    reviewer.hold_back(is_busy);
                    page.tell(news.into());
                };
                let live = Live::new(self.program.clone(), settings, self.heat.clone(), tell);
                engine.live = Some(live.map_err(|e| {
                    AppError::Internal(format!("The engine could not be started: {e}"))
                })?);
                engine.time_limit = time_limit;
            }
        }
        let mut engine = lock(&self.engine);
        if order.id > engine.newest {
            engine.newest = order.id;
            if let Some(live) = &engine.live {
                live.analyse(Order {
                    id: order.id,
                    question,
                    lines: order.lines.clamp(1, MAX_LINES),
                    time: engine.time_limit,
                });
            }
        }
        Ok(())
    }

    /// What `order` is about. `None` if there is no threat to look for, because the side to move is in check.
    fn question(&self, order: &OrderDto) -> Result<Option<Question>, AppError> {
        self.open(order.board)?;
        let work = self.work(order.board);
        let tree = work.study.tree();
        let at = MoveId(order.at);
        if order.is_threat {
            let passed = chesson_core::passed(&tree.get(at)?.fen)?;
            return Ok(passed.map(Question::about));
        }
        Ok(Some(Question {
            start_fen: tree.start_fen().to_owned(),
            moves: tree.line_to(at)?,
        }))
    }

    fn change(
        &self,
        board: BoardDto,
        at: MoveId,
        change: StudyChangeDto,
    ) -> Result<StudyAnswerDto, AppError> {
        if board == BoardDto::Review && change.replaces_all() {
            return Err(AppError::InvalidInput(
                "Another game is opened in the review from the games list.".to_owned(),
            ));
        }
        self.open(board)?;
        // Read before the work is locked, because the library can take a while.
        let game = match &change {
            StudyChangeDto::Open { game } => Some(
                self.store
                    .with(|store| store.game(game.0))?
                    .ok_or_else(|| {
                        AppError::InvalidInput("This game is no longer in the library.".to_owned())
                    })?,
            ),
            _ => None,
        };
        // One board at a time is locked.
        let copied = match &change {
            StudyChangeDto::OpenReview { from } => {
                let tree = self.work(BoardDto::Review).study.tree().clone();
                // The same move has the same number in the copy.
                Some((tree, MoveId(*from)))
            }
            StudyChangeDto::OpenPuzzle { puzzle } => Some(self.training.solution(*puzzle)?),
            _ => None,
        };
        let mut work = self.work(board);
        let study = &mut work.study;
        let mut has_cut_lines = false;
        let at = match change {
            StudyChangeDto::Play { uci_or_san } => {
                study.change(at, |tree| tree.play(at, &uci_or_san))?
            }
            StudyChangeDto::Promote { id } => {
                study.change(at, |tree| tree.promote(MoveId(id)).map(|_| at))?
            }
            StudyChangeDto::MakeMainLine { id } => {
                study.change(at, |tree| tree.make_main_line(MoveId(id)).map(|()| at))?
            }
            StudyChangeDto::Delete { id } => study.change(at, |tree| {
                let before = tree.delete(MoveId(id))?;
                // Where the player is may be gone as well.
                Ok(tree.get(at).map_or(before, |_| at))
            })?,
            StudyChangeDto::Comment { id, text } => {
                study.change(at, |tree| tree.comment(MoveId(id), &text).map(|()| at))?
            }
            StudyChangeDto::Undo => study.undo().unwrap_or(at),
            StudyChangeDto::Clear => {
                study.load(at, GameTree::default());
                MoveId::START
            }
            StudyChangeDto::Load { text } => match GameTree::from_text(&text) {
                Ok(loaded) => {
                    has_cut_lines = loaded.has_cut_lines;
                    study.load(at, loaded.tree);
                    MoveId::START
                }
                Err(error) => {
                    let reason = RefusalDto::of(&error, &text);
                    return Ok(StudyAnswerDto::Refused { reason });
                }
            },
            StudyChangeDto::Open { .. } => {
                if let Some(game) = game {
                    let loaded = GameTree::from_pgn(&game.pgn)?;
                    has_cut_lines = loaded.has_cut_lines;
                    let tree = loaded.tree;
                    study.load(at, tree.clone());
                    let analysis = study.analysis();
                    if let Some(key) = game.analysis {
                        let is_there = true;
                        let saved = Saved {
                            key,
                            tree: Some(tree),
                            is_there,
                        };
                        work.saved.insert(analysis, saved);
                    }
                }
                MoveId::START
            }
            StudyChangeDto::OpenReview { .. } | StudyChangeDto::OpenPuzzle { .. } => {
                copied.map_or(at, |(tree, begin)| {
                    study.load(at, tree);
                    begin
                })
            }
        };
        work.at = at;
        if board == BoardDto::Analysis {
            self.note_change(&mut work);
        }
        let study = work.answer();
        Ok(StudyAnswerDto::Changed {
            study,
            at: at.0,
            has_cut_lines,
        })
    }

    /// The board as it is. Looks up which of the saved analyses the player has deleted from the library since.
    fn study(&self, board: BoardDto) -> Result<OpenStudyDto, AppError> {
        self.open(board)?;
        let keys: Vec<(u32, AnalysisKey)> = {
            let work = self.work(board);
            work.saved.iter().map(|(id, s)| (*id, s.key)).collect()
        };
        let mut there = Vec::with_capacity(keys.len());
        if !keys.is_empty() {
            self.store.with(|store| {
                for (id, key) in &keys {
                    there.push((*id, *key, store.has_analysis(*key)?));
                }
                Ok(())
            })?;
        }
        let mut work = self.work(board);
        for (id, key, is_there) in there {
            // It may have been saved again meanwhile.
            if let Some(saved) = work.saved.get_mut(&id).filter(|saved| saved.key == key) {
                saved.is_there = is_there;
            }
        }
        Ok(OpenStudyDto {
            study: work.answer(),
            at: work.at.0,
            from_black: work.from_black,
        })
    }

    /// Keeps the analysis in the library, in the place of what was saved of it before.
    fn save(&self) -> Result<StudyDto, AppError> {
        self.open(BoardDto::Analysis)?;
        let _saving = lock(&self.saving);
        let (analysis, tree, key) = {
            let work = self.work(BoardDto::Analysis);
            let analysis = work.study.analysis();
            let key = work.saved.get(&analysis).map(|saved| saved.key);
            (analysis, work.study.tree().clone(), key)
        };
        let (_, key) = self.store.with(|store| store.save_analysis(key, &tree))?;
        let mut work = self.work(BoardDto::Analysis);
        let saved = Saved {
            key,
            tree: Some(tree),
            is_there: true,
        };
        work.saved.insert(analysis, saved);
        self.note_change(&mut work);
        Ok(work.answer())
    }
}

fn settings(store: &Store, machine: Machine) -> Result<Settings, StoreError> {
    Ok(machine.settings(chosen(store, THREADS)?, chosen(store, HASH_MB)?))
}

/// How long the engine may think about a position. `None` is without an end.
fn time_limit(store: &Store) -> Result<Option<Duration>, StoreError> {
    let chosen = chosen(store, TIME_LIMIT)?;
    if chosen == Some(NO_TIME_LIMIT) {
        return Ok(None);
    }
    let seconds = chosen
        .filter(|limit| TIME_LIMITS_SECONDS.contains(limit))
        .unwrap_or(USUAL_TIME_LIMIT_SECONDS);
    Ok(Some(Duration::from_secs(seconds.into())))
}

/// `None` if the player left the choice to the app.
fn chosen(store: &Store, name: &str) -> Result<Option<u32>, StoreError> {
    Ok(store.setting(name)?.and_then(|value| value.parse().ok()))
}

impl Work {
    /// The game in the library that this is about, if any.
    fn saved(&self) -> Option<&Saved> {
        self.saved.get(&self.study.analysis())
    }

    /// Whether the library has it like this.
    fn is_saved(&self) -> bool {
        self.saved()
            .is_some_and(|saved| saved.is_there && saved.tree.as_ref() == Some(self.study.tree()))
    }

    fn to_keep(&self) -> OpenAnalysis {
        OpenAnalysis {
            tree: self.study.tree().clone(),
            at: self.at,
            from_black: self.from_black,
            key: self.saved().map(|saved| saved.key),
            is_saved: self.is_saved(),
        }
    }

    fn answer(&mut self) -> StudyDto {
        self.revision += 1;
        let tree = self.study.tree();
        let name = |tag: &str| {
            let (_, value) = tree.tags.iter().find(|(name, _)| name == tag)?;
            (!matches!(value.trim(), "" | "?")).then(|| value.clone())
        };
        StudyDto {
            revision: self.revision,
            moves: tree
                .moves()
                .map(|(id, at)| StudyMoveDto::of(id, at))
                .collect(),
            white: name("White"),
            black: name("Black"),
            result: tree.result().to_owned(),
            can_undo: self.study.can_undo(),
            is_saved: self.is_saved(),
        }
    }
}

/// Where the player tries moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BoardDto {
    /// The one of the Analyze screen.
    Analysis,
    /// The game that is reviewed. Its own moves stay as they are.
    Review,
}

/// A board as the player left it. The analysis is so also after the app was closed.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OpenStudyDto {
    study: StudyDto,
    /// The move whose position was on the board.
    at: u32,
    /// Whether Black was at the bottom.
    from_black: bool,
}

/// The moves on a board as they are.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StudyDto {
    /// Higher in each newer answer.
    revision: u32,
    /// The start position, and then every move after the one before it.
    moves: Vec<StudyMoveDto>,
    /// The players' names, if it is a game that someone played.
    white: Option<String>,
    black: Option<String>,
    result: String,
    can_undo: bool,
    /// Whether the library has it like this.
    is_saved: bool,
}

/// A move, or the start position.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StudyMoveDto {
    id: u32,
    /// The move before it. `null` for the start position only.
    parent: Option<u32>,
    /// What was played next: first how the line goes on, then the side lines.
    children: Vec<u32>,
    san: String,
    uci: String,
    /// The position after it.
    fen: String,
    is_check: bool,
    status: StatusDto,
    comment: String,
    /// Judgements of the move as PGN's numeric codes, such as 1 for `!`.
    glyphs: Vec<u8>,
}

impl StudyMoveDto {
    fn of(id: MoveId, at: &TreeMove) -> Self {
        Self {
            id: id.0,
            parent: at.parent.map(|parent| parent.0),
            children: at.children.iter().map(|child| child.0).collect(),
            san: at.san.clone(),
            uci: at.uci.clone(),
            fen: at.fen.clone(),
            is_check: at.is_check,
            status: at.status.into(),
            comment: at.comment.clone(),
            glyphs: at.glyphs.clone(),
        }
    }
}

/// What the player does with the analysis.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum StudyChangeDto {
    /// Plays a move where the player is.
    Play {
        uci_or_san: String,
    },
    /// Moves a side line up by one place.
    Promote {
        id: u32,
    },
    MakeMainLine {
        id: u32,
    },
    /// Deletes a move and all that follows.
    Delete {
        id: u32,
    },
    Comment {
        id: u32,
        text: String,
    },
    Undo,
    /// Starts again from the start position.
    Clear,
    /// Loads a position in FEN or a game in PGN.
    Load {
        text: String,
    },
    /// Opens a game of the library.
    Open {
        game: GameId,
    },
    /// Goes on in the analysis with the game that is reviewed, from this move of it.
    OpenReview {
        from: u32,
    },
    /// Opens a finished puzzle of Train with its solution (FR-TAC-10).
    OpenPuzzle {
        puzzle: FinishedPuzzleDto,
    },
}

impl StudyChangeDto {
    /// Whether it puts something else on the board.
    fn replaces_all(&self) -> bool {
        matches!(
            self,
            Self::Clear
                | Self::Load { .. }
                | Self::Open { .. }
                | Self::OpenReview { .. }
                | Self::OpenPuzzle { .. }
        )
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum StudyAnswerDto {
    Changed {
        study: StudyDto,
        /// Where the player is now.
        at: u32,
        /// Whether a side line of what was loaded ends early, because of a move that can't be played.
        has_cut_lines: bool,
    },
    /// The text can't be loaded, so nothing has changed.
    Refused { reason: RefusalDto },
}

/// Why a text can't be loaded.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum RefusalDto {
    /// It is a position that breaks these rules.
    Illegal {
        problems: Vec<ProblemDto>,
    },
    SeveralGames,
    /// It is neither a FEN nor a PGN, or has a mistake in it.
    Unreadable {
        message: String,
    },
}

impl RefusalDto {
    fn of(error: &CoreError, text: &str) -> Self {
        match error {
            CoreError::SeveralGames => Self::SeveralGames,
            CoreError::IllegalPosition(_) => match position_problems(text) {
                Ok(problems) if !problems.is_empty() => Self::Illegal {
                    problems: problems.into_iter().map(Into::into).collect(),
                },
                // The position is in the FEN tag of a game.
                _ => Self::Unreadable {
                    message: error.to_string(),
                },
            },
            _ => Self::Unreadable {
                message: error.to_string(),
            },
        }
    }
}

/// A rule that a position breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ProblemDto {
    EmptyBoard,
    NoWhiteKing,
    NoBlackKing,
    TooManyWhiteKings,
    TooManyBlackKings,
    PawnOnLastRank,
    WrongSideInCheck,
    ImpossibleCheck,
    TooManyPieces,
    Castling,
    EnPassant,
}

impl From<PositionProblem> for ProblemDto {
    fn from(problem: PositionProblem) -> Self {
        use PositionProblem as P;
        match problem {
            P::EmptyBoard => Self::EmptyBoard,
            P::NoWhiteKing => Self::NoWhiteKing,
            P::NoBlackKing => Self::NoBlackKing,
            P::TooManyWhiteKings => Self::TooManyWhiteKings,
            P::TooManyBlackKings => Self::TooManyBlackKings,
            P::PawnOnLastRank => Self::PawnOnLastRank,
            P::WrongSideInCheck => Self::WrongSideInCheck,
            P::ImpossibleCheck => Self::ImpossibleCheck,
            P::TooManyPieces => Self::TooManyPieces,
            P::Castling => Self::Castling,
            P::EnPassant => Self::EnPassant,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four rights that are independent of each other"
)]
pub(crate) struct CastlingDto {
    white_short: bool,
    white_long: bool,
    black_short: bool,
    black_long: bool,
}

impl From<Castling> for CastlingDto {
    fn from(castling: Castling) -> Self {
        Self {
            white_short: castling.white_short,
            white_long: castling.white_long,
            black_short: castling.black_short,
            black_long: castling.black_long,
        }
    }
}

/// A position as the player puts it together.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DraftDto {
    /// The pieces, as in the first field of a FEN.
    board: String,
    is_white_to_move: bool,
    castling: CastlingDto,
    /// The square that a pawn has just moved past.
    en_passant: Option<String>,
}

impl From<DraftDto> for Draft {
    fn from(draft: DraftDto) -> Self {
        Self {
            board: draft.board,
            is_white_to_move: draft.is_white_to_move,
            castling: Castling {
                white_short: draft.castling.white_short,
                white_long: draft.castling.white_long,
                black_short: draft.castling.black_short,
                black_long: draft.castling.black_long,
            },
            en_passant: draft.en_passant,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DraftCheckDto {
    /// The position as FEN, if it breaks no rule.
    fen: Option<String>,
    problems: Vec<ProblemDto>,
    /// Who could still castle with these pieces.
    castling: CastlingDto,
    /// The squares on which a pawn could be taken en passant.
    en_passant: Vec<String>,
}

/// What the engine is to think about.
#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OrderDto {
    /// Counts up from 1 with each wish of the page, and is repeated in the news.
    id: u32,
    board: BoardDto,
    /// The move on that board after which to think.
    at: u32,
    /// How many lines to show, from 1 to 5.
    lines: u32,
    /// Look for what the other side threatens, as if the side to move passed.
    is_threat: bool,
}

/// What the engine knows by now.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnalysisDto {
    /// The [`OrderDto::id`] this is about.
    id: u32,
    state: EngineStateDto,
    /// The engine's name and version, once it is running.
    engine: Option<String>,
    /// The depth of the best line, in half-moves.
    depth: u32,
    #[specta(type = specta_typescript::Number)]
    nodes_per_second: u64,
    /// The lines, best first.
    lines: Vec<LineDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum EngineStateDto {
    Starting,
    Thinking,
    /// It has nothing more to find out.
    Finished,
    /// It has thought for as long as the player lets it.
    TimeUp,
    /// There is nothing to think about: the game is over here.
    GameOver,
    Stopped,
    Failed {
        failure: FailureDto,
        /// The last lines the engine wrote about itself.
        last_words: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FailureDto {
    /// The position is not legal.
    Illegal,
    NotStarted,
    Crashed,
    Silent,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LineDto {
    score: ScoreDto,
    /// How likely White wins, from 0 to 100.
    #[specta(type = specta_typescript::Number)]
    white_percent: f64,
    depth: u32,
    /// The first move in UCI notation, for the arrow.
    first: String,
    /// The moves in SAN.
    sans: Vec<String>,
}

/// An evaluation, positive if it is good for White.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum ScoreDto {
    /// In hundredths of a pawn.
    Cp { value: i32 },
    /// Mate in so many moves.
    Mate { value: i32 },
}

impl From<News> for AnalysisDto {
    fn from(news: News) -> Self {
        let is_white = news.is_white_to_move;
        let lines = news.lines.into_iter().filter_map(|line| {
            let moves = &line.moves[..line.moves.len().min(MAX_LINE_MOVES)];
            // An engine that sends moves that can't be played is not worth showing.
            let sans = chesson_core::san_line(&news.fen, moves).ok()?;
            let (score, eval) = match line.score.for_white(is_white) {
                Score::Cp(value) => (ScoreDto::Cp { value }, Eval::Cp(value)),
                Score::Mate(value) => (ScoreDto::Mate { value }, Eval::Mate(value)),
            };
            Some(LineDto {
                score,
                white_percent: eval.white_win_percent(is_white),
                depth: line.depth,
                first: line.moves.first()?.clone(),
                sans,
            })
        });
        Self {
            id: news.id,
            state: match news.state {
                EngineState::Starting => EngineStateDto::Starting,
                EngineState::Thinking => EngineStateDto::Thinking,
                EngineState::Finished => EngineStateDto::Finished,
                EngineState::TimeUp => EngineStateDto::TimeUp,
                EngineState::GameOver(_) => EngineStateDto::GameOver,
                EngineState::Stopped => EngineStateDto::Stopped,
                EngineState::Failed {
                    failure,
                    last_words,
                } => EngineStateDto::Failed {
                    failure: match failure {
                        Failure::Illegal => FailureDto::Illegal,
                        Failure::NotStarted => FailureDto::NotStarted,
                        Failure::Crashed => FailureDto::Crashed,
                        Failure::Silent => FailureDto::Silent,
                    },
                    last_words,
                },
            },
            engine: news.engine,
            depth: news.depth,
            nodes_per_second: news.nodes_per_second,
            lines: lines.collect(),
        }
    }
}

/// What the player chooses for the engine. `null` leaves threads and memory to the app, and the time without an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineChoiceDto {
    threads: Option<u32>,
    hash_mb: Option<u32>,
    /// One of [`EngineSettingsDto::time_limits_seconds`].
    time_limit_seconds: Option<u32>,
}

/// What the engine may use, and what there is to choose from.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineSettingsDto {
    /// What the player chose. `null` leaves it to the app.
    threads: Option<u32>,
    hash_mb: Option<u32>,
    /// What the app chooses.
    automatic_threads: u32,
    automatic_hash_mb: u32,
    max_threads: u32,
    hash_sizes_mb: Vec<u32>,
    /// How long it may think about one position. `null` is until it is stopped.
    time_limit_seconds: Option<u32>,
    time_limits_seconds: Vec<u32>,
}

/// Sends what the engine finds out to the page from now on.
#[tauri::command]
pub(crate) fn watch_analysis(analyze: State<'_, Analyze>, events: Channel<AnalysisDto>) {
    // A page that was loaded again counts its wishes from the start.
    lock(&analyze.0.engine).newest = 0;
    analyze.0.page.listen(events);
}

/// Lets the engine think about a position. Returns whether there is anything to find: nobody threatens anything while
/// the other side is in check.
#[tauri::command]
pub(crate) async fn start_analysis(
    analyze: State<'_, Analyze>,
    order: OrderDto,
) -> Result<bool, AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || {
        let Some(question) = desk.question(&order)? else {
            return Ok(false);
        };
        desk.analyse(order, question)?;
        Ok(true)
    })
    .await?
}

/// Stops the engine. `id` counts up as in [`OrderDto::id`].
#[tauri::command]
pub(crate) fn stop_analysis(analyze: State<'_, Analyze>, id: u32) {
    let mut engine = lock(&analyze.0.engine);
    if id > engine.newest {
        engine.newest = id;
        if let Some(live) = &engine.live {
            live.stop();
        }
    }
}

/// The moves on a board as they are.
#[tauri::command]
pub(crate) async fn study(
    analyze: State<'_, Analyze>,
    board: BoardDto,
) -> Result<OpenStudyDto, AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || desk.study(board)).await?
}

/// Notes the move that the player looks at in the analysis, and from which side, for the next start of the app.
#[tauri::command]
pub(crate) fn look_at_move(analyze: State<'_, Analyze>, at: u32, from_black: bool) {
    analyze.0.look(MoveId(at), from_black);
}

/// Changes the moves on a board. `at` is the move the player is at, where an undo leads back to.
#[tauri::command]
pub(crate) async fn change_study(
    analyze: State<'_, Analyze>,
    board: BoardDto,
    at: u32,
    change: StudyChangeDto,
) -> Result<StudyAnswerDto, AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || desk.change(board, MoveId(at), change)).await?
}

/// Keeps the analysis as a game in the library.
#[tauri::command]
pub(crate) async fn save_study(analyze: State<'_, Analyze>) -> Result<StudyDto, AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || desk.save()).await?
}

/// The analysis in PGN.
#[tauri::command]
pub(crate) fn study_pgn(analyze: State<'_, Analyze>) -> String {
    analyze.0.work(BoardDto::Analysis).study.tree().to_pgn()
}

/// The moves that a half-typed text can mean.
#[tauri::command]
pub(crate) fn suggest_moves(fen: String, text: String) -> Result<Vec<MoveDto>, AppError> {
    let moves = chesson_core::suggest_moves(&fen, &text)?;
    Ok(moves.into_iter().map(Into::into).collect())
}

/// Takes a FEN apart, whether the position is legal or not.
#[tauri::command]
pub(crate) fn read_position(fen: String) -> Result<DraftDto, AppError> {
    let draft = Draft::from_fen(&fen)?;
    Ok(DraftDto {
        board: draft.board,
        is_white_to_move: draft.is_white_to_move,
        castling: draft.castling.into(),
        en_passant: draft.en_passant,
    })
}

/// Checks a position that the player puts together.
#[tauri::command]
pub(crate) fn check_position(draft: DraftDto) -> Result<DraftCheckDto, AppError> {
    let check = chesson_core::check_draft(&draft.into())?;
    Ok(DraftCheckDto {
        fen: check.fen,
        problems: check.problems.into_iter().map(Into::into).collect(),
        castling: check.castling.into(),
        en_passant: check.en_passant,
    })
}

/// What the engine calls itself, with its version (FR-APP-15).
#[tauri::command]
pub(crate) async fn engine_name(analyze: State<'_, Analyze>) -> Result<String, AppError> {
    let desk = Arc::clone(&analyze.0);
    let failed = |e| AppError::Internal(format!("The engine could not be started: {e}"));
    let engine = Engine::start(&desk.program).await.map_err(failed)?;
    let name = engine.info().name.clone();
    engine.shutdown().await.map_err(failed)?;
    Ok(name)
}

/// What the engine may use.
#[tauri::command]
pub(crate) async fn engine_settings(
    analyze: State<'_, Analyze>,
) -> Result<EngineSettingsDto, AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || {
        let (threads, hash_mb, time_limit) = desk.store.with(|store| {
            Ok((
                chosen(store, THREADS)?,
                chosen(store, HASH_MB)?,
                time_limit(store)?,
            ))
        })?;
        let automatic = desk.machine.automatic();
        Ok(EngineSettingsDto {
            threads,
            hash_mb,
            automatic_threads: automatic.threads,
            automatic_hash_mb: automatic.hash_mb,
            max_threads: desk.machine.cores,
            hash_sizes_mb: desk.machine.hash_sizes(),
            time_limit_seconds: time_limit.and_then(|time| u32::try_from(time.as_secs()).ok()),
            time_limits_seconds: TIME_LIMITS_SECONDS.to_vec(),
        })
    })
    .await?
}

/// Changes what the engine may use (FR-APP-09): threads and memory at once, the time from the next position on.
#[tauri::command]
pub(crate) async fn set_engine_settings(
    analyze: State<'_, Analyze>,
    choice: EngineChoiceDto,
) -> Result<(), AppError> {
    let limit = choice.time_limit_seconds;
    if limit.is_some_and(|limit| !TIME_LIMITS_SECONDS.contains(&limit)) {
        let message = "This time limit can't be chosen.".to_owned();
        return Err(AppError::InvalidInput(message));
    }
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || {
        let (settings, time_limit) = desk.store.with(|store| {
            for (name, value) in [
                (THREADS, choice.threads),
                (HASH_MB, choice.hash_mb),
                (TIME_LIMIT, Some(limit.unwrap_or(NO_TIME_LIMIT))),
            ] {
                let value = value.map(|value| value.to_string());
                store.set_setting(name, value.as_deref().unwrap_or_default())?;
            }
            Ok((settings(store, desk.machine)?, time_limit(store)?))
        })?;
        let mut engine = lock(&desk.engine);
        engine.time_limit = time_limit;
        if let Some(live) = &engine.live {
            live.set(settings);
        }
        Ok(())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use chesson_net::Client;
    use chesson_secrets::Keychain;
    use serde_json::Value;
    use tauri::{
        App, Manager,
        async_runtime::block_on,
        ipc::InvokeResponseBody,
        test::{MockRuntime, mock_app},
    };

    use super::*;
    use crate::library::Library;

    fn start(folder: &std::path::Path, engine: &str) -> App<MockRuntime> {
        let app = mock_app();
        let library = Library::for_test(folder, Client::new(), Keychain::in_memory());
        let reviewer = Reviewer::new(chesson_review::testing::Scripted::default());
        let store = library.store.clone();
        let training = library.training.clone();
        app.manage(Analyze::new(
            store,
            Program::new(engine),
            None,
            reviewer,
            training,
        ));
        app.manage(library);
        app
    }

    fn change(app: &App<MockRuntime>, at: u32, change: StudyChangeDto) -> (StudyDto, u32) {
        match block_on(change_study(app.state(), BoardDto::Analysis, at, change)).unwrap() {
            StudyAnswerDto::Changed { study, at, .. } => (study, at),
            StudyAnswerDto::Refused { reason } => panic!("{reason:?}"),
        }
    }

    fn play(app: &App<MockRuntime>, at: u32, mv: &str) -> u32 {
        let uci_or_san = mv.to_owned();
        change(app, at, StudyChangeDto::Play { uci_or_san }).1
    }

    fn sans(study: &StudyDto) -> Vec<&str> {
        study.moves.iter().map(|mv| mv.san.as_str()).collect()
    }

    // Verifies: FR-ANA-03, FR-APP-14
    #[test]
    fn a_study_is_changed_and_undone() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "not-used");
        let e4 = play(&app, 0, "e4");
        let e5 = play(&app, e4, "e7e5");
        let c5 = play(&app, e4, "c5");
        let (promoted, at) = change(&app, c5, StudyChangeDto::Promote { id: c5 });
        assert_eq!((sans(&promoted), at), (vec!["", "e4", "c5", "e5"], c5));
        let (deleted, at) = change(&app, c5, StudyChangeDto::Delete { id: c5 });
        assert_eq!((sans(&deleted), at), (vec!["", "e4", "e5"], e4));
        // Deleting another line doesn't take the player anywhere.
        let (undone, at) = change(&app, at, StudyChangeDto::Undo);
        assert_eq!((sans(&undone), at), (vec!["", "e4", "c5", "e5"], c5));
        let (_, at) = change(&app, c5, StudyChangeDto::Delete { id: e5 });
        assert_eq!(at, c5);
        let text = "Sicilian".to_owned();
        let (commented, _) = change(&app, c5, StudyChangeDto::Comment { id: c5, text });
        assert_eq!(commented.moves[2].comment, "Sicilian");
        assert!(commented.revision > deleted.revision);
        assert!(study_pgn(app.state()).contains("1. e4 c5 { Sicilian }"));
        let (cleared, at) = change(&app, c5, StudyChangeDto::Clear);
        assert_eq!((sans(&cleared), at, cleared.can_undo), (vec![""], 0, true));
    }

    // Verifies: FR-TAC-10
    #[test]
    fn a_puzzle_is_opened_with_its_solution() {
        use crate::training::{PuzzleActionDto, act_on_puzzle, open_training};
        use chesson_puzzles::{PackName, testing};

        let folder = tempfile::tempdir().unwrap();
        let packs = folder.path().join("packs");
        std::fs::create_dir(&packs).unwrap();
        let file = packs.join("puzzles-starter-2026-12-01.sqlite");
        let puzzle = testing::PUZZLES[2];
        testing::write_pack(&file, PackName::Starter, testing::VERSION, &[puzzle]);
        let app = start(folder.path(), "not-used");
        play(&app, 0, "e4");

        block_on(open_training(app.state())).unwrap();
        // Before the attempt counts, the solution stays hidden, and the analysis as it was.
        let open = || {
            let rated = FinishedPuzzleDto::Rated;
            let puzzle = StudyChangeDto::OpenPuzzle { puzzle: rated };
            block_on(change_study(app.state(), BoardDto::Analysis, 0, puzzle))
        };
        assert!(open().is_err());
        block_on(act_on_puzzle(app.state(), PuzzleActionDto::ShowSolution)).unwrap();
        let StudyAnswerDto::Changed { study, at, .. } = open().unwrap() else {
            panic!("it is refused");
        };
        assert_eq!(study.moves[0].fen, puzzle.1);
        assert_eq!(sans(&study), ["", "Qd6", "Rd8", "Qxd8+", "Bxd8"]);
        assert_eq!(study.moves[1].id, at);
        assert!(study.can_undo);
    }

    // Verifies: FR-APP-11
    #[test]
    fn the_analysis_is_there_again_after_the_app_was_closed() {
        let folder = tempfile::tempdir().unwrap();
        let study =
            |app: &App<MockRuntime>| block_on(study(app.state(), BoardDto::Analysis)).unwrap();
        let app = start(folder.path(), "not-used");
        let e4 = play(&app, 0, "e4");
        play(&app, e4, "e5");
        let c5 = play(&app, e4, "c5");
        look_at_move(app.state(), e4, true);
        close(app.handle());

        // Opened as it was left. Then it is saved, and changed after that.
        let app = start(folder.path(), "not-used");
        let open = study(&app);
        assert_eq!(sans(&open.study), ["", "e4", "e5", "c5"]);
        assert_eq!((open.at, open.from_black), (e4, true));
        assert!(!open.study.is_saved && !open.study.can_undo);
        assert!(block_on(save_study(app.state())).unwrap().is_saved);
        close(app.handle());

        let app = start(folder.path(), "not-used");
        assert!(study(&app).study.is_saved);
        play(&app, c5, "Nf3");
        close(app.handle());

        // Saving again changes the same game.
        let app = start(folder.path(), "not-used");
        assert!(!study(&app).study.is_saved);
        block_on(save_study(app.state())).unwrap();
        let library = app.state::<Library>();
        let query = chesson_store::GameQuery {
            limit: 10,
            ..Default::default()
        };
        let games = library.store.with(|store| store.games(&query)).unwrap();
        assert_eq!(games.total, 1);
    }

    // Verifies: FR-APP-11
    #[test]
    fn a_change_is_kept_without_closing_the_app() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "not-used");
        play(&app, 0, "e4");
        let library = app.state::<Library>();
        let is_kept = || {
            let open = library.store.with(|store| store.open_analysis()).unwrap();
            open.is_some_and(|open| open.tree.moves().count() == 2)
        };
        // The app may be killed at any time.
        for _ in 0..500 {
            if is_kept() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("it was never kept");
    }

    // Verifies: FR-ANA-02, FR-ANA-04
    #[test]
    fn a_text_is_loaded_or_refused_with_the_reason() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "not-used");
        let load = |text: &str| {
            let text = text.to_owned();
            block_on(change_study(
                app.state(),
                BoardDto::Analysis,
                0,
                StudyChangeDto::Load { text },
            ))
            .unwrap()
        };
        let refusal = |text| match load(text) {
            StudyAnswerDto::Refused { reason } => reason,
            StudyAnswerDto::Changed { study, .. } => panic!("{study:?}"),
        };
        let StudyAnswerDto::Changed { study, at, .. } =
            load("[White \"Ann\"]\n[Black \"?\"]\n\n1. e4 (1. d4) e5 1-0")
        else {
            panic!("refused");
        };
        assert_eq!(sans(&study), ["", "e4", "e5", "d4"]);
        assert_eq!(
            (study.white.as_deref(), study.black, at),
            (Some("Ann"), None, 0)
        );
        assert_eq!(study.result, "1-0");

        assert!(matches!(
            refusal("4k3/8/8/8/8/8/8/3KK3 w - - 0 1"),
            RefusalDto::Illegal { problems } if problems == [ProblemDto::TooManyWhiteKings]
        ));
        assert!(matches!(
            refusal("1. e4 *\n\n1. d4 *\n"),
            RefusalDto::SeveralGames
        ));
        assert!(matches!(refusal("Hello"), RefusalDto::Unreadable { .. }));
        // What was there stays.
        assert_eq!(
            block_on(super::study(app.state(), BoardDto::Analysis))
                .unwrap()
                .study
                .moves
                .len(),
            4
        );
    }

    // Verifies: FR-ANA-08
    #[test]
    fn a_saved_analysis_is_opened_and_saved_again_in_its_place() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "not-used");
        let e4 = play(&app, 0, "e4");
        play(&app, 0, "d4");
        let ids = || {
            let query = chesson_store::GameQuery {
                limit: 10,
                ..Default::default()
            };
            let store = &app.state::<Analyze>().0.store;
            let page = store.with(|store| store.games(&query)).unwrap();
            page.games.iter().map(|game| game.id).collect::<Vec<_>>()
        };
        assert!(block_on(save_study(app.state())).unwrap().is_saved);
        let first = ids();
        assert_eq!(first.len(), 1);
        let e5 = play(&app, e4, "e5");
        assert!(
            !block_on(super::study(app.state(), BoardDto::Analysis))
                .unwrap()
                .study
                .is_saved
        );
        assert!(block_on(save_study(app.state())).unwrap().is_saved);
        assert_eq!(ids(), first);

        change(&app, e5, StudyChangeDto::Clear);
        let game = GameId(first[0]);
        let (opened, _) = change(&app, 0, StudyChangeDto::Open { game });
        assert_eq!(sans(&opened), ["", "e4", "e5", "d4"]);
        assert!(opened.is_saved);
        play(&app, 0, "c4");
        block_on(save_study(app.state())).unwrap();
        assert_eq!(ids(), first);

        // Another analysis is another game.
        change(&app, 0, StudyChangeDto::Clear);
        block_on(save_study(app.state())).unwrap();
        assert_eq!(ids().len(), 2);
        let newest = *ids().iter().max().unwrap();
        let store = &app.state::<Analyze>().0.store;
        store.with(|store| store.delete_game(newest)).unwrap();
        assert!(
            !block_on(super::study(app.state(), BoardDto::Analysis))
                .unwrap()
                .study
                .is_saved
        );
        store.with(|store| store.restore_game(newest)).unwrap();
        assert!(
            block_on(super::study(app.state(), BoardDto::Analysis))
                .unwrap()
                .study
                .is_saved
        );
        let gone = StudyChangeDto::Open { game: GameId(99) };
        assert!(block_on(change_study(app.state(), BoardDto::Analysis, 0, gone)).is_err());
    }

    fn follow(app: &App<MockRuntime>) -> impl Fn() -> Value {
        let (sender, events) = mpsc::channel::<Value>();
        let page = Channel::new(move |event| {
            if let InvokeResponseBody::Json(event) = event {
                // The test may have ended.
                let _ = sender.send(serde_json::from_str(&event).unwrap());
            }
            Ok(())
        });
        watch_analysis(app.state(), page);
        move || events.recv_timeout(Duration::from_secs(30)).unwrap()
    }

    fn order(id: u32, at: u32, is_threat: bool) -> OrderDto {
        OrderDto {
            id,
            board: BoardDto::Analysis,
            at,
            lines: 2,
            is_threat,
        }
    }

    // Verifies: NFR-REL-02
    #[test]
    fn a_missing_engine_is_told() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "there-is-no-such-engine");
        let next = follow(&app);
        assert!(block_on(start_analysis(app.state(), order(1, 0, false))).unwrap());
        let news = std::iter::repeat_with(next).find(|news| news["state"]["kind"] != "starting");
        let news = news.unwrap();
        assert_eq!(news["state"]["kind"], "failed");
        assert_eq!(news["state"]["failure"], "notStarted");
        assert_eq!(news["id"], 1);
    }

    // Verifies: FR-ANA-01, FR-ANA-06
    #[test]
    fn the_page_follows_the_engine() {
        // Set in CI, after Stockfish was fetched.
        let Ok(engine) = std::env::var("CHESSON_ENGINE") else {
            return;
        };
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), &engine);
        let choice = EngineChoiceDto {
            threads: Some(1),
            hash_mb: Some(16),
            time_limit_seconds: None,
        };
        block_on(set_engine_settings(app.state(), choice)).unwrap();
        let next = follow(&app);
        // Black threatens mate on f2, and White is to move.
        let text = "rnb1k1nr/pppp1ppp/8/2b1p3/2B1P2q/2N5/PPPP1PPP/R1BQK1NR w KQkq - 0 4".to_owned();
        change(&app, 0, StudyChangeDto::Load { text });
        block_on(start_analysis(app.state(), order(1, 0, true))).unwrap();
        // Late, so it is not asked any more.
        block_on(start_analysis(app.state(), order(1, 0, false))).unwrap();
        let wait_for = |id: u32, depth: u64| loop {
            let news = next();
            if news["id"] == id && news["depth"].as_u64() >= Some(depth) {
                return news;
            }
        };
        let threat = wait_for(1, 8);
        let best = &threat["lines"][0];
        assert_eq!(
            (&best["first"], &best["sans"][0]),
            (&"h4f2".into(), &"Qxf2#".into())
        );
        assert_eq!(
            best["score"],
            serde_json::json!({"kind": "mate", "value": -1})
        );
        assert!(best["whitePercent"].as_f64() < Some(5.0));

        block_on(start_analysis(app.state(), order(2, 0, false))).unwrap();
        let own = wait_for(2, 8);
        assert_eq!(own["lines"].as_array().unwrap().len(), 2);
        assert!(own["engine"].as_str().unwrap().contains("Stockfish"));
        stop_analysis(app.state(), 3);
        while next()["state"]["kind"] != "stopped" {}

        // In check, there is nothing that the other side threatens.
        let knight = play(&app, 0, "Nf3");
        let check = play(&app, knight, "Qxf2");
        assert!(!block_on(start_analysis(app.state(), order(4, check, true))).unwrap());
    }

    // Verifies: FR-ANA-01, FR-APP-09, NFR-SAFE-01
    #[test]
    fn what_the_engine_may_use_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "not-used");
        let read = |app: &App<MockRuntime>| block_on(engine_settings(app.state())).unwrap();
        let before = read(&app);
        assert_eq!((before.threads, before.hash_mb), (None, None));
        assert!(before.hash_sizes_mb.contains(&before.automatic_hash_mb));
        assert_eq!(
            before.time_limit_seconds,
            Some(30),
            "it rests after a while unless told otherwise"
        );
        let set = |app: &App<MockRuntime>, threads, hash_mb, time_limit_seconds| {
            let choice = EngineChoiceDto {
                threads,
                hash_mb,
                time_limit_seconds,
            };
            block_on(set_engine_settings(app.state(), choice))
        };
        set(&app, Some(1), Some(32), Some(30)).unwrap();
        let app = start(folder.path(), "not-used");
        let after = read(&app);
        assert_eq!((after.threads, after.hash_mb), (Some(1), Some(32)));
        assert_eq!(after.time_limit_seconds, Some(30));
        set(&app, None, Some(32), None).unwrap();
        let last = read(&app);
        assert_eq!((last.threads, last.time_limit_seconds), (None, None));
        assert!(set(&app, None, None, Some(31)).is_err());
        let app = start(folder.path(), "not-used");
        assert_eq!(read(&app).time_limit_seconds, None, "no limit is a choice");
    }

    // Verifies: FR-APP-09
    #[test]
    fn a_new_time_limit_holds_from_the_next_position_on() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "not-used");
        let limit = || lock(&app.state::<Analyze>().0.engine).time_limit;
        let set = |time_limit_seconds| {
            let choice = EngineChoiceDto {
                threads: None,
                hash_mb: None,
                time_limit_seconds,
            };
            block_on(set_engine_settings(app.state(), choice)).unwrap();
        };
        set(Some(60));
        assert_eq!(limit(), Some(Duration::from_secs(60)));
        set(None);
        assert_eq!(limit(), None);
    }

    // Verifies: FR-ANA-02
    #[test]
    fn a_position_is_taken_apart_and_checked() {
        let fen = "r3k3/8/8/8/8/8/8/4K2R w Kq - 0 1";
        let mut draft = read_position(fen.to_owned()).unwrap();
        let check = check_position(draft.clone()).unwrap();
        assert_eq!(check.fen.as_deref(), Some(fen));
        assert!(check.castling.black_long && !check.castling.white_long);
        draft.is_white_to_move = false;
        draft.board = "r3k3/8/8/8/8/8/8/8".to_owned();
        let check = check_position(draft).unwrap();
        assert_eq!(
            (check.fen, check.problems),
            (None, vec![ProblemDto::NoWhiteKing])
        );
    }
}
