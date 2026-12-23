//! The commands of the boards where the player tries moves: the engine, and the tree of moves of the Analyze screen and
//! of the review.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

use chesson_analysis::Eval;
use chesson_core::{
    Castling, CoreError, Draft, GameTree, MoveId, PositionProblem, Study, TreeMove,
    position_problems,
};
use chesson_engine::{
    Failure, Live, Machine, News, Order, Program, Question, Score, Settings, State as EngineState,
};
use chesson_review::Reviewer;
use chesson_store::{AnalysisKey, Store, StoreError};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{State, ipc::Channel};

use crate::{
    commands::{AppError, MoveDto, StatusDto, run_blocking},
    library::GameId,
    store::SharedStore,
    watch::{Page, lock},
};

/// The most lines at once (FR-ANA-01).
const MAX_LINES: u32 = 5;
/// How many moves of a line the page gets.
const MAX_LINE_MOVES: usize = 24;
/// What the player chose for the engine, by their names in the library.
const THREADS: &str = "engine_threads";
const HASH_MB: &str = "engine_hash_mb";

/// The analysis on the board and the engine that thinks about it. They belong to the app, so both are as they were
/// after a look at another screen.
#[derive(Clone)]
pub(crate) struct Analyze(Arc<Desk>);

struct Desk {
    store: SharedStore,
    program: Program,
    machine: Machine,
    page: Arc<Page<AnalysisDto>>,
    engine: Mutex<EngineDesk>,
    /// Makes room for the engine here while it thinks.
    reviewer: Reviewer,
    analysis: Mutex<Work>,
    /// The game that is reviewed, with the moves that the player tried in it.
    review: Mutex<Work>,
    /// Held while the analysis is saved, so that a second save finds the game of the first.
    saving: Mutex<()>,
}

#[derive(Default)]
struct EngineDesk {
    live: Option<Live>,
    /// The newest wish of the page. Older ones that arrive late are dropped.
    newest: u32,
}

#[derive(Default)]
struct Work {
    study: Study,
    /// Counts up with every answer, so that the page can tell which one is the newest.
    revision: u32,
    /// By [`Study::analysis`], what is in the library.
    saved: HashMap<u32, Saved>,
    /// The number and the text of the game that is reviewed.
    game: Option<(GameId, String)>,
}

struct Saved {
    key: AnalysisKey,
    tree: GameTree,
    /// Whether the library still had it when the page asked last.
    is_there: bool,
}

impl Analyze {
    pub(crate) fn new(store: SharedStore, program: Program, reviewer: Reviewer) -> Self {
        Self(Arc::new(Desk {
            store,
            program,
            machine: Machine::this(),
            page: Arc::default(),
            engine: Mutex::default(),
            reviewer,
            analysis: Mutex::default(),
            review: Mutex::default(),
            saving: Mutex::default(),
        }))
    }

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

    /// Hands `order` to the engine, which is started if need be.
    fn analyse(&self, order: Order) -> Result<(), AppError> {
        if lock(&self.engine).live.is_none() {
            // Read before the engine is locked, because the library can take a while.
            let settings = self.store.with(|store| settings(store, self.machine))?;
            let mut engine = lock(&self.engine);
            if engine.live.is_none() {
                let (page, reviewer) = (Arc::clone(&self.page), self.reviewer.clone());
                let tell = move |news: News| {
                    let is_busy =
                        matches!(news.state, EngineState::Starting | EngineState::Thinking);
                    reviewer.hold_back(is_busy);
                    page.tell(news.into());
                };
                let live = Live::new(self.program.clone(), settings, tell);
                engine.live = Some(live.map_err(|e| {
                    AppError::Internal(format!("The engine could not be started: {e}"))
                })?);
            }
        }
        let mut engine = lock(&self.engine);
        if order.id > engine.newest {
            engine.newest = order.id;
            if let Some(live) = &engine.live {
                live.analyse(order);
            }
        }
        Ok(())
    }

    /// What `order` is about. `None` if there is no threat to look for, because the side to move is in check.
    fn question(&self, order: &OrderDto) -> Result<Option<Question>, AppError> {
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
        if board == BoardDto::Review
            && matches!(
                change,
                StudyChangeDto::Clear
                    | StudyChangeDto::Load { .. }
                    | StudyChangeDto::Open { .. }
                    | StudyChangeDto::OpenReview { .. }
            )
        {
            return Err(AppError::InvalidInput(
                "Another game is opened in the review from the games list.".to_owned(),
            ));
        }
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
        let reviewed = match &change {
            StudyChangeDto::OpenReview { .. } => {
                Some(self.work(BoardDto::Review).study.tree().clone())
            }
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
                            tree,
                            is_there,
                        };
                        work.saved.insert(analysis, saved);
                    }
                }
                MoveId::START
            }
            StudyChangeDto::OpenReview { from } => {
                if let Some(tree) = reviewed {
                    // The same move has the same number in the copy.
                    study.load(at, tree);
                }
                MoveId(from)
            }
        };
        let study = work.answer();
        Ok(StudyAnswerDto::Changed {
            study,
            at: at.0,
            has_cut_lines,
        })
    }

    /// The board as it is. Looks up which of the saved analyses the player has deleted from the library since.
    fn study(&self, board: BoardDto) -> Result<StudyDto, AppError> {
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
        Ok(work.answer())
    }

    /// Keeps the analysis in the library, in the place of what was saved of it before.
    fn save(&self) -> Result<StudyDto, AppError> {
        let _saving = lock(&self.saving);
        let (analysis, tree, key) = {
            let work = self.work(BoardDto::Analysis);
            let analysis = work.study.analysis();
            let key = work.saved.get(&analysis).map(|saved| saved.key);
            (analysis, work.study.tree().clone(), key)
        };
        let (_, key) = self.store.with(|store| store.save_analysis(key, &tree))?;
        let mut work = self.work(BoardDto::Analysis);
        let is_there = true;
        let saved = Saved {
            key,
            tree,
            is_there,
        };
        work.saved.insert(analysis, saved);
        Ok(work.answer())
    }
}

fn settings(store: &Store, machine: Machine) -> Result<Settings, StoreError> {
    Ok(machine.settings(chosen(store, THREADS)?, chosen(store, HASH_MB)?))
}

/// `None` if the player left the choice to the app.
fn chosen(store: &Store, name: &str) -> Result<Option<u32>, StoreError> {
    Ok(store.setting(name)?.and_then(|value| value.parse().ok()))
}

impl Work {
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
            is_saved: self
                .saved
                .get(&self.study.analysis())
                .is_some_and(|saved| saved.is_there && saved.tree == *tree),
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
        desk.analyse(Order {
            id: order.id,
            question,
            lines: order.lines.clamp(1, MAX_LINES),
        })?;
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
) -> Result<StudyDto, AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || desk.study(board)).await?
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

/// What the engine may use.
#[tauri::command]
pub(crate) async fn engine_settings(
    analyze: State<'_, Analyze>,
) -> Result<EngineSettingsDto, AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || {
        let (threads, hash_mb) = desk
            .store
            .with(|store| Ok((chosen(store, THREADS)?, chosen(store, HASH_MB)?)))?;
        let automatic = desk.machine.automatic();
        Ok(EngineSettingsDto {
            threads,
            hash_mb,
            automatic_threads: automatic.threads,
            automatic_hash_mb: automatic.hash_mb,
            max_threads: desk.machine.cores,
            hash_sizes_mb: desk.machine.hash_sizes(),
        })
    })
    .await?
}

/// Changes what the engine may use, at once (FR-APP-09). `null` leaves the choice to the app.
#[tauri::command]
pub(crate) async fn set_engine_settings(
    analyze: State<'_, Analyze>,
    threads: Option<u32>,
    hash_mb: Option<u32>,
) -> Result<(), AppError> {
    let desk = Arc::clone(&analyze.0);
    run_blocking(move || {
        let settings = desk.store.with(|store| {
            for (name, value) in [(THREADS, threads), (HASH_MB, hash_mb)] {
                let value = value.map(|value| value.to_string());
                store.set_setting(name, value.as_deref().unwrap_or_default())?;
            }
            settings(store, desk.machine)
        })?;
        if let Some(live) = &lock(&desk.engine).live {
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
        app.manage(Analyze::new(store, Program::new(engine), reviewer));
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
                .is_saved
        );
        store.with(|store| store.restore_game(newest)).unwrap();
        assert!(
            block_on(super::study(app.state(), BoardDto::Analysis))
                .unwrap()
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
        block_on(set_engine_settings(app.state(), Some(1), Some(16))).unwrap();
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

    // Verifies: FR-APP-09, NFR-SAFE-01
    #[test]
    fn what_the_engine_may_use_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path(), "not-used");
        let read = |app: &App<MockRuntime>| block_on(engine_settings(app.state())).unwrap();
        let before = read(&app);
        assert_eq!((before.threads, before.hash_mb), (None, None));
        assert!(before.hash_sizes_mb.contains(&before.automatic_hash_mb));
        block_on(set_engine_settings(app.state(), Some(1), Some(32))).unwrap();
        let app = start(folder.path(), "not-used");
        let after = read(&app);
        assert_eq!((after.threads, after.hash_mb), (Some(1), Some(32)));
        block_on(set_engine_settings(app.state(), None, Some(32))).unwrap();
        assert_eq!(read(&app).threads, None);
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
