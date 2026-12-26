//! The commands of the puzzle screen in Train (FR-TAC-01 to 04, 10 and 12). `rush` has those of a rush, `mistakes`
//! those of the player's own mistakes, and `plan` those of Today.

pub(crate) mod mistakes;
pub(crate) mod plan;
pub(crate) mod rush;

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use chesson_core::{GameTree, MoveId, PlayedMove};
use chesson_puzzles::{Packs, Puzzle, Wish};
use chesson_store::{PuzzleAttempt, RatedAttempt, RatedPuzzle, Store, StoreError};
use chesson_training::{
    plan::Task,
    rating::Rating,
    solving::{Solving, SolvingError, Stage},
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;
use time::OffsetDateTime;

use crate::{
    commands::{AppError, StatusDto, open_outside, run_blocking},
    library::Library,
    store::SharedStore,
    watch::lock,
};

/// The themes that the player chose, by their name in the library.
const THEMES: &str = "puzzle_themes";
/// How far from the player's rating a puzzle is, as long as there are new ones.
const NEAR: f64 = 100.0;
/// How many ratings the chart gets. It is hardly wider in pixels.
const MOST_RATINGS: u32 = 300;

/// The puzzle that the player is at. It belongs to the app, so it is as it was after a look at another screen.
#[derive(Clone)]
pub(crate) struct Training(Arc<Desk>);

struct Desk {
    store: SharedStore,
    packs: Packs,
    current: Mutex<Current>,
    rush: Mutex<rush::Rush>,
    mistakes: Mutex<mistakes::Mistakes>,
    /// The task of today's plan that the player is at.
    focus: Mutex<Option<plan::Focus>>,
    /// How many puzzles were opened since the start of the app.
    opened: AtomicU32,
}

#[derive(Default)]
struct Current {
    open: Option<Open>,
    /// The puzzle that the player hadn't finished when they opened the one of the day. It comes next.
    aside: Option<Open>,
}

struct Open {
    number: u32,
    puzzle: Puzzle,
    solving: Solving,
    clock: Clock,
    /// The attempt as it is in the library, once it counts.
    rated: Option<(RatedAttempt, Duration)>,
    /// Whether it is the puzzle of the day.
    is_daily: bool,
}

/// How long the player thinks. It stands still while they are on another screen.
#[derive(Default)]
struct Clock {
    before: Duration,
    since: Option<Instant>,
}

impl Clock {
    fn run(&mut self) {
        self.since.get_or_insert_with(Instant::now);
    }

    fn stop(&mut self) {
        self.before = self.time();
        self.since = None;
    }

    fn is_running(&self) -> bool {
        self.since.is_some()
    }

    fn time(&self) -> Duration {
        self.before + self.since.map_or(Duration::ZERO, |since| since.elapsed())
    }
}

impl From<SolvingError> for AppError {
    fn from(error: SolvingError) -> Self {
        match error {
            SolvingError::Chess(error) => error.into(),
            SolvingError::NotNow => Self::InvalidInput("No move can be played now.".to_owned()),
            SolvingError::NoSolution => {
                Self::Internal("This puzzle has no solution. Please report it.".to_owned())
            }
        }
    }
}

impl Training {
    pub(crate) fn new(store: SharedStore, packs: Packs) -> Self {
        Self(Arc::new(Desk {
            store,
            packs,
            current: Mutex::default(),
            rush: Mutex::default(),
            mistakes: Mutex::default(),
            focus: Mutex::default(),
            opened: AtomicU32::new(0),
        }))
    }

    /// A finished puzzle with its solution as a line, and the move where the player begins (FR-TAC-10).
    pub(crate) fn solution(
        &self,
        which: FinishedPuzzleDto,
    ) -> Result<(GameTree, MoveId), AppError> {
        let puzzle = self.0.finished(which)?;
        let mut tree = GameTree::from_fen(&puzzle.start)?;
        let mut at = MoveId::START;
        let mut first = MoveId::START;
        for mv in &puzzle.moves {
            at = tree.play(at, mv)?;
            if first == MoveId::START {
                first = at;
            }
        }
        Ok((tree, first))
    }
}

impl Current {
    /// The puzzle, if the attempt counts already. Before that, nothing about the solution may get out.
    fn finished(&self) -> Result<&Open, AppError> {
        let open = self.open.as_ref().filter(|open| open.rated.is_some());
        open.ok_or_else(not_finished)
    }
}

/// A puzzle that is over, to look at.
struct Finished {
    /// The position before the opponent's first move.
    start: String,
    /// That move and the solution, in UCI notation.
    moves: Vec<String>,
    /// The game at Lichess that it comes from.
    game: Option<String>,
}

impl Finished {
    fn new(solving: &Solving, game: Option<&str>) -> Self {
        Self {
            start: solving.start().to_owned(),
            moves: solving.line().iter().map(|mv| mv.uci.clone()).collect(),
            game: game.map(str::to_owned),
        }
    }
}

fn not_finished() -> AppError {
    AppError::InvalidInput("Solve the puzzle first.".to_owned())
}

fn no_puzzle() -> AppError {
    AppError::InvalidInput("There is no puzzle.".to_owned())
}

/// Does what the player wants with a puzzle. The next one comes from elsewhere.
fn apply(solving: &mut Solving, action: &PuzzleActionDto) -> Result<(), SolvingError> {
    match action {
        PuzzleActionDto::Play { uci_or_san } => solving.play(uci_or_san)?,
        PuzzleActionDto::Hint => solving.show_hint(),
        PuzzleActionDto::Retry => solving.retry(),
        PuzzleActionDto::ShowSolution => solving.show_solution(),
        PuzzleActionDto::Next => {}
    }
    Ok(())
}

impl Desk {
    /// A puzzle whose attempt counts already.
    fn finished(&self, which: FinishedPuzzleDto) -> Result<Finished, AppError> {
        match which {
            FinishedPuzzleDto::Rated => {
                let current = lock(&self.current);
                let open = current.finished()?;
                Ok(Finished::new(&open.solving, Some(&open.puzzle.game)))
            }
            FinishedPuzzleDto::Rush { number } => lock(&self.rush).finished(number),
            FinishedPuzzleDto::Mistake => lock(&self.mistakes).finished(),
        }
    }

    fn next_number(&self) -> u32 {
        self.opened.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Puts a puzzle on the board.
    fn put(&self, puzzle: Puzzle, is_daily: bool) -> Result<Open, SolvingError> {
        let solving = Solving::new(&puzzle.fen, &puzzle.moves)?;
        Ok(Open {
            number: self.next_number(),
            puzzle,
            solving,
            clock: Clock::default(),
            rated: None,
            is_daily,
        })
    }

    /// Puts the next puzzle on the board. Nothing is on it if there is no pack. If it fails, the last one stays.
    fn next(&self, current: &mut Current) -> Result<(), AppError> {
        let Some(pack) = self.packs.open()? else {
            *current = Current::default();
            return Ok(());
        };
        if let Some(mut open) = current.aside.take()
            && !open.is_misplaced(&self.themes()?)
        {
            open.clock.run();
            current.open = Some(open);
            return Ok(());
        }
        let known = pack.themes()?;
        let last = current.open.as_ref().map(|open| open.puzzle.id.as_str());
        let puzzle = self.store.with(|store| {
            let chosen = chosen_themes(store)?;
            let mut themes = chosen.clone();
            themes.retain(|theme| known.contains(theme));
            if themes != chosen {
                // The version of the pack before had more.
                store.set_setting(THEMES, &themes.join(" "))?;
            }
            if let Some(wanted) = self.themes_of_task() {
                themes = wanted;
                themes.retain(|theme| known.contains(theme));
            }
            let wish = Wish {
                rating: store.puzzle_rating()?.points(),
                within: NEAR,
                themes: &themes,
                last,
            };
            Ok(pack.choose(&wish, |id| store.has_tried(id).map_err(AppError::from)))
        })??;
        let Some(puzzle) = puzzle else {
            current.open = None;
            return Ok(());
        };
        let mut open = self.put(puzzle, false)?;
        open.clock.run();
        current.open = Some(open);
        Ok(())
    }

    /// The puzzle as the player left it, or a first one. The time runs from now on.
    fn open(&self) -> Result<TrainingDto, AppError> {
        let mut current = lock(&self.current);
        if self.packs.installed().is_empty() {
            *current = Current::default();
            return self.answer(&current);
        }
        let themes = self.themes()?;
        match &mut current.open {
            // A task can leave one behind that the player hasn't asked for.
            Some(open) if !open.is_misplaced(&themes) => open.clock.run(),
            _ => self.next(&mut current)?,
        }
        self.answer(&current)
    }

    fn act(&self, action: &PuzzleActionDto) -> Result<TrainingDto, AppError> {
        let mut current = lock(&self.current);
        if let PuzzleActionDto::Next = action {
            // Nobody can skip the ones that are hard.
            current.finished()?;
            self.next(&mut current)?;
            return self.answer(&current);
        }
        let Some(open) = &mut current.open else {
            return Err(no_puzzle());
        };
        // Only a copy is changed until the library has the attempt. If that fails, the player can do the same again.
        let mut solving = open.solving.clone();
        apply(&mut solving, action)?;
        if let (None, Some(solved)) = (&open.rated, solving.result()) {
            let duration = open.clock.time();
            let task = self.task_of(|task| matches!(task, Task::Puzzles | Task::Theme(_)));
            let attempt = attempt(&open.puzzle, solved, duration, task);
            let rated = self.store.with(|store| store.rate_puzzle(&attempt))?;
            open.rated = Some((rated, duration));
        }
        open.solving = solving;
        self.answer(&current)
    }

    fn leave(&self) {
        if let Some(open) = &mut lock(&self.current).open {
            open.clock.stop();
        }
    }

    /// A puzzle that the player hasn't finished stays if it has one of the themes. Those that the pack doesn't have are
    /// left out.
    fn choose_themes(&self, mut themes: Vec<String>) -> Result<TrainingDto, AppError> {
        let mut current = lock(&self.current);
        let known = match self.packs.open()? {
            Some(pack) => pack.themes()?,
            None => Vec::new(),
        };
        themes.retain(|theme| known.contains(theme));
        // No name has a space in it.
        let chosen = themes.join(" ");
        self.store
            .with(|store| store.set_setting(THEMES, &chosen))?;
        let open = current.open.as_ref();
        if open.is_some_and(|open| open.is_misplaced(&themes)) {
            self.next(&mut current)?;
        }
        self.answer(&current)
    }

    fn progress(&self) -> Result<PuzzleProgressDto, AppError> {
        let known = match self.packs.open()? {
            Some(pack) => pack.themes()?,
            None => Vec::new(),
        };
        let (history, mut results) = self
            .store
            .with(|store| Ok((store.puzzle_history(MOST_RATINGS)?, store.puzzle_themes()?)))?;
        for theme in &known {
            if !results.iter().any(|result| result.theme == *theme) {
                results.push(chesson_store::ThemeResults {
                    theme: theme.clone(),
                    attempts: 0,
                    solved: 0,
                });
            }
        }
        Ok(PuzzleProgressDto {
            attempts: history.attempts,
            solved: history.solved,
            ratings: history
                .ratings
                .iter()
                .map(|rated| RatingPointDto {
                    at: rated.finished_at,
                    rating: shown(rated.rating.points()),
                })
                .collect(),
            themes: results
                .into_iter()
                .map(|result| ThemeResultsDto {
                    is_in_pack: known.contains(&result.theme),
                    theme: result.theme,
                    attempts: result.attempts,
                    solved: result.solved,
                })
                .collect(),
        })
    }

    fn answer(&self, current: &Current) -> Result<TrainingDto, AppError> {
        let rating = self.store.with(|store| store.puzzle_rating())?;
        Ok(TrainingDto {
            puzzle: current.open.as_ref().map(Into::into),
            is_daily: current.open.as_ref().is_some_and(|open| open.is_daily),
            rating: PuzzleRatingDto::of(rating),
            themes: self.themes()?,
        })
    }

    /// The themes that the puzzles have now: that of the task, or those that the player chose.
    fn themes(&self) -> Result<Vec<String>, StoreError> {
        match self.themes_of_task() {
            Some(themes) => Ok(themes),
            None => self.store.with(|store| chosen_themes(store)),
        }
    }
}

impl Open {
    /// Whether it has none of these themes. One that counts already stays to be read, and the one of the day was asked for
    /// whatever its theme is.
    fn is_misplaced(&self, themes: &[String]) -> bool {
        let has = |theme| self.puzzle.themes.contains(theme);
        self.rated.is_none() && !self.is_daily && !themes.is_empty() && !themes.iter().any(has)
    }
}

fn chosen_themes(store: &Store) -> Result<Vec<String>, StoreError> {
    let chosen = store.setting(THEMES)?.unwrap_or_default();
    Ok(chosen.split_whitespace().map(str::to_owned).collect())
}

/// An attempt that has just ended, for this task of the plan.
fn attempt(
    puzzle: &Puzzle,
    solved: bool,
    duration: Duration,
    task: Option<i64>,
) -> PuzzleAttempt<RatedPuzzle<'_>> {
    PuzzleAttempt {
        puzzle: RatedPuzzle {
            id: &puzzle.id,
            rating: puzzle.rating.into(),
            deviation: puzzle.deviation.into(),
            themes: &puzzle.themes,
        },
        solved,
        finished_at: now(),
        duration,
        task,
    }
}

/// The time now, in Unix time in milliseconds.
fn now() -> i64 {
    let now = OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;
    i64::try_from(now).unwrap_or(i64::MAX)
}

/// How long the player thought, as they see it.
fn seconds(duration: Duration) -> u32 {
    u32::try_from(duration.as_secs()).unwrap_or(u32::MAX)
}

/// A rating as the player sees it.
#[allow(
    clippy::cast_possible_truncation,
    reason = "ratings stay between -10,000 and 10,000"
)]
fn shown(points: f64) -> i32 {
    points.round() as i32
}

/// The address of a puzzle's game. `None` if it could lead to anything else than a game.
fn game_address(game: &str) -> Option<String> {
    let is_game = |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | '#');
    (!game.starts_with('/') && game.chars().all(is_game))
        .then(|| format!("https://lichess.org/{game}"))
}

/// The puzzle screen.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrainingDto {
    /// `null` if there is no puzzle pack on this computer.
    puzzle: Option<PuzzleDto>,
    /// Whether it is the puzzle of the day, which the themes didn't choose.
    is_daily: bool,
    rating: PuzzleRatingDto,
    /// The themes that the player chose, or that of their task, as Lichess writes them. Empty for puzzles of every kind.
    themes: Vec<String>,
}

/// How strong the player is at puzzles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PuzzleRatingDto {
    points: i32,
    /// Whether it still changes a lot, because there are few attempts.
    is_provisional: bool,
}

impl PuzzleRatingDto {
    /// Lichess shows a question mark above this deviation.
    const SETTLED: f64 = 110.0;

    fn of(rating: Rating) -> Self {
        Self {
            points: shown(rating.points()),
            is_provisional: rating.deviation() > Self::SETTLED,
        }
    }
}

/// The puzzle on the board.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PuzzleDto {
    /// Another one for each puzzle.
    number: u32,
    /// The position before the opponent's first move.
    start: String,
    /// The right moves so far, the opponent's first. Once the puzzle is over, all of them.
    moves: Vec<PuzzleMoveDto>,
    stage: PuzzleStageDto,
    /// How the attempt counts. `null` until that is known.
    result: Option<PuzzleResultDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PuzzleMoveDto {
    san: String,
    uci: String,
    /// The position after it.
    fen: String,
    is_check: bool,
    status: StatusDto,
}

impl From<&PlayedMove> for PuzzleMoveDto {
    fn from(mv: &PlayedMove) -> Self {
        Self {
            san: mv.san.clone(),
            uci: mv.uci.clone(),
            fen: mv.fen_after.clone(),
            is_check: mv.is_check,
            status: mv.status.into(),
        }
    }
}

/// Where the player is in the puzzle.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum PuzzleStageDto {
    /// It is the player's move.
    Solving {
        /// The square of the piece that has to move, if they asked for a hint.
        hint: Option<String>,
    },
    /// This move of the player was wrong.
    Wrong {
        played: PuzzleMoveDto,
    },
    Solved,
    /// The player has looked at the solution.
    Shown,
}

/// What came of the attempt, and what is told about the puzzle only then.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PuzzleResultDto {
    solved: bool,
    /// By how much the player's rating changed. `null` where puzzles don't count for it.
    change: Option<i32>,
    /// How long the player thought.
    seconds: u32,
    /// The puzzle's own rating. `null` for a mistake of the player, which has none.
    puzzle_rating: Option<u32>,
    themes: Vec<String>,
}

impl PuzzleDto {
    fn new(number: u32, solving: &Solving, result: Option<PuzzleResultDto>) -> Self {
        Self {
            number,
            start: solving.start().to_owned(),
            moves: solving.moves().iter().map(Into::into).collect(),
            stage: match solving.stage() {
                Stage::Solving => PuzzleStageDto::Solving {
                    hint: solving.hint().map(str::to_owned),
                },
                Stage::Wrong(played) => PuzzleStageDto::Wrong {
                    played: played.into(),
                },
                Stage::Solved => PuzzleStageDto::Solved,
                Stage::Shown => PuzzleStageDto::Shown,
            },
            result,
        }
    }
}

impl From<&Open> for PuzzleDto {
    fn from(open: &Open) -> Self {
        let result = open.solving.result().zip(open.rated.as_ref());
        let result = result.map(|(solved, (rated, duration))| {
            let after = rated.rating.points();
            PuzzleResultDto {
                // The difference of what the player sees.
                change: Some(shown(after) - shown(after - rated.change)),
                ..PuzzleResultDto::new(&open.puzzle, solved, *duration)
            }
        });
        Self::new(open.number, &open.solving, result)
    }
}

impl PuzzleResultDto {
    fn new(puzzle: &Puzzle, solved: bool, duration: Duration) -> Self {
        Self {
            solved,
            change: None,
            seconds: seconds(duration),
            puzzle_rating: Some(puzzle.rating),
            themes: puzzle.themes.clone(),
        }
    }
}

/// Which of the finished puzzles is meant.
#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum FinishedPuzzleDto {
    /// The rated puzzle on the board.
    Rated,
    /// The one with this number, of the last run of a rush.
    Rush { number: u32 },
    /// The own mistake on the board.
    Mistake,
}

/// What the player does with the puzzle.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum PuzzleActionDto {
    Play {
        uci_or_san: String,
    },
    /// Shows which piece has to move. The attempt counts as failed then.
    Hint,
    /// Takes a wrong move back.
    Retry,
    /// The attempt counts as failed then.
    ShowSolution,
    /// Goes on to another puzzle, once the attempt counts.
    Next,
}

/// How the player's rated puzzles went so far (FR-TAC-02, FR-TAC-03).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PuzzleProgressDto {
    #[specta(type = specta_typescript::Number)]
    attempts: u64,
    #[specta(type = specta_typescript::Number)]
    solved: u64,
    /// The rating after the attempts, the first one first. Of many attempts only some, evenly spread.
    ratings: Vec<RatingPointDto>,
    /// Every theme that can be chosen or was met.
    themes: Vec<ThemeResultsDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RatingPointDto {
    /// When the attempt ended, in Unix time in milliseconds.
    #[specta(type = specta_typescript::Number)]
    at: i64,
    rating: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ThemeResultsDto {
    /// As Lichess writes it, such as `mateIn2`.
    theme: String,
    /// Whether it can be chosen.
    is_in_pack: bool,
    #[specta(type = specta_typescript::Number)]
    attempts: u64,
    #[specta(type = specta_typescript::Number)]
    solved: u64,
}

/// The puzzle as the player left it, or a first one. The player's time runs from now on.
#[tauri::command]
pub(crate) async fn open_training(library: State<'_, Library>) -> Result<TrainingDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.open()).await?
}

/// The player goes to another screen, so their time stands still.
#[tauri::command]
pub(crate) async fn leave_training(library: State<'_, Library>) -> Result<(), AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.leave()).await
}

/// Plays a move, helps, or goes on to the next puzzle.
#[tauri::command]
pub(crate) async fn act_on_puzzle(
    library: State<'_, Library>,
    action: PuzzleActionDto,
) -> Result<TrainingDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.act(&action)).await?
}

/// Chooses the themes of the puzzles to come. None of them is for puzzles of every kind.
#[tauri::command]
pub(crate) async fn choose_puzzle_themes(
    library: State<'_, Library>,
    themes: Vec<String>,
) -> Result<TrainingDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.choose_themes(themes)).await?
}

/// How the player's puzzles went so far, and which themes there are.
#[tauri::command]
pub(crate) async fn puzzle_progress(
    library: State<'_, Library>,
) -> Result<PuzzleProgressDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.progress()).await?
}

/// Opens the game that a finished puzzle comes from in the player's browser (FR-TAC-10).
#[tauri::command]
pub(crate) async fn open_puzzle_game(
    library: State<'_, Library>,
    puzzle: FinishedPuzzleDto,
) -> Result<(), AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || {
        let game = desk.finished(puzzle)?.game;
        let address = game
            .and_then(|game| game_address(&game))
            .ok_or_else(|| AppError::InvalidInput("This puzzle names no game.".to_owned()))?;
        open_outside(address.as_ref()).map_err(|e| {
            AppError::Internal(format!(
                "The browser could not be opened for {address}: {e}"
            ))
        })
    })
    .await?
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use chesson_net::Client;
    use chesson_puzzles::{
        PackName,
        testing::{PUZZLES, VERSION, write_pack},
    };
    use chesson_secrets::Keychain;
    use tauri::{App, Manager, async_runtime::block_on, test::MockRuntime, test::mock_app};

    use super::*;

    /// The app with the four puzzles of the test pack.
    pub(super) fn start(folder: &Path) -> App<MockRuntime> {
        let packs = folder.join("packs");
        std::fs::create_dir_all(&packs).unwrap();
        let file = packs.join(format!("{}-{VERSION}.sqlite", PackName::Starter));
        if !file.exists() {
            write_pack(&file, PackName::Starter, VERSION, &PUZZLES);
        }
        start_without_pack(folder)
    }

    pub(super) fn start_without_pack(folder: &Path) -> App<MockRuntime> {
        let app = mock_app();
        app.manage(Library::for_test(
            folder,
            Client::new(),
            Keychain::in_memory(),
        ));
        app
    }

    fn open(app: &App<MockRuntime>) -> TrainingDto {
        block_on(open_training(app.state())).unwrap()
    }

    fn act(app: &App<MockRuntime>, action: PuzzleActionDto) -> TrainingDto {
        block_on(act_on_puzzle(app.state(), action)).unwrap()
    }

    fn progress(app: &App<MockRuntime>) -> PuzzleProgressDto {
        block_on(puzzle_progress(app.state())).unwrap()
    }

    fn play(mv: &str) -> PuzzleActionDto {
        PuzzleActionDto::Play {
            uci_or_san: mv.to_owned(),
        }
    }

    /// The moves of the player that solve it.
    pub(super) fn solution(puzzle: &PuzzleDto) -> impl Iterator<Item = &'static str> + use<> {
        let start = &puzzle.start;
        let puzzle = PUZZLES.iter().find(|puzzle| puzzle.1 == start).unwrap();
        puzzle.2.split(' ').skip(1).step_by(2)
    }

    fn result(training: &TrainingDto) -> Option<&PuzzleResultDto> {
        training.puzzle.as_ref().unwrap().result.as_ref()
    }

    // Verifies: FR-TAC-04, FR-TAC-12
    #[test]
    fn an_attempt_counts_once_and_as_what_it_was() {
        type Help = fn(&App<MockRuntime>, &TrainingDto) -> TrainingDto;
        let helps: [(&str, Option<Help>); 4] = [
            ("solved", None),
            (
                "wrong",
                Some(|app, training| {
                    let wrong = act(app, play(&wrong_move(training.puzzle.as_ref().unwrap())));
                    act(app, PuzzleActionDto::Retry);
                    wrong
                }),
            ),
            ("hint", Some(|app, _| act(app, PuzzleActionDto::Hint))),
            (
                "shown",
                Some(|app, _| act(app, PuzzleActionDto::ShowSolution)),
            ),
        ];
        for (name, help) in helps {
            let folder = tempfile::tempdir().unwrap();
            let app = start(folder.path());
            let mut training = open(&app);
            assert!(result(&training).is_none());
            assert_eq!(training.rating.points, 1500);
            if let Some(help) = help {
                // A second time it doesn't count again.
                for _ in 0..2 {
                    training = help(&app, &training);
                    assert_eq!(result(&training).map(|r| r.solved), Some(false), "{name}");
                }
            }
            if name != "shown" {
                for mv in solution(training.puzzle.as_ref().unwrap()) {
                    training = act(&app, play(mv));
                }
            }
            let is_solved = name == "solved";
            let result = result(&training).unwrap().clone();
            assert_eq!(result.solved, is_solved, "{name}");
            let change = result.change.unwrap();
            assert_eq!(change > 0, is_solved, "{name}: {change}");
            assert_eq!(training.rating.points, 1500 + change);
            assert!(training.rating.is_provisional);
            let progress = progress(&app);
            assert_eq!((progress.attempts, progress.solved), (1, is_solved.into()));
            assert_eq!(progress.ratings.len(), 1);
            assert_eq!(progress.ratings[0].rating, training.rating.points);
        }
    }

    /// A legal move that doesn't solve the puzzle.
    pub(super) fn wrong_move(puzzle: &PuzzleDto) -> String {
        let right = solution(puzzle).next().unwrap();
        let moves = chesson_core::legal_moves(&puzzle.moves[0].fen).unwrap();
        let wrong = moves.into_iter().find(|mv| mv.uci != right).unwrap();
        wrong.uci
    }

    // Verifies: FR-TAC-01, FR-TAC-10
    #[test]
    fn the_puzzle_stays_until_it_counts() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        let first = open(&app).puzzle.unwrap();
        block_on(leave_training(app.state())).unwrap();
        let training = open(&app);
        assert_eq!(training.puzzle.as_ref().unwrap().number, first.number);
        assert_eq!(training.puzzle.as_ref().unwrap().moves.len(), 1);
        // Neither can it be skipped, nor its solution or its game be looked up.
        assert!(block_on(act_on_puzzle(app.state(), PuzzleActionDto::Next)).is_err());
        let rated = FinishedPuzzleDto::Rated;
        assert!(block_on(open_puzzle_game(app.state(), rated)).is_err());
        let library = app.state::<Library>();
        assert!(library.training.solution(rated).is_err());

        act(&app, PuzzleActionDto::ShowSolution);
        let (tree, at) = library.training.solution(rated).unwrap();
        let line = tree.line_to(*tree.main_line().last().unwrap()).unwrap();
        let known = PUZZLES.iter().find(|puzzle| puzzle.1 == first.start);
        assert_eq!(line.join(" "), known.unwrap().2);
        assert_eq!(tree.get(at).unwrap().fen, first.moves[0].fen);

        let next = act(&app, PuzzleActionDto::Next).puzzle.unwrap();
        assert_eq!(next.number, first.number + 1);
        assert_ne!(next.start, first.start);
    }

    // Verifies: FR-TAC-03
    #[test]
    fn puzzles_have_the_themes_that_the_player_chose() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        let choose = |themes: &[&str]| {
            let themes = themes.iter().map(|&theme| theme.to_owned()).collect();
            block_on(choose_puzzle_themes(app.state(), themes))
        };
        choose(&["rookEndgame"]).unwrap();
        let training = open(&app);
        assert_eq!(training.themes, ["rookEndgame"]);
        assert_eq!(training.puzzle.as_ref().unwrap().start, PUZZLES[1].1);
        // One that has the new theme too stays.
        let same = choose(&["endgame", "hangingPiece"])
            .unwrap()
            .puzzle
            .unwrap();
        assert_eq!(same.number, 1);
        let other = choose(&["hangingPiece"]).unwrap().puzzle.unwrap();
        assert_eq!(other.start, PUZZLES[3].1);

        let shown = act(&app, PuzzleActionDto::ShowSolution);
        assert_eq!(result(&shown).unwrap().themes, PUZZLES[3].5);
        // The result stays to be read, whatever is chosen for later.
        let shown = choose(&["rookEndgame"]).unwrap().puzzle.unwrap();
        assert_eq!(shown.number, other.number);
        let themes = progress(&app).themes;
        assert_eq!(themes.len(), 8);
        for theme in themes {
            let was_met = PUZZLES[3].5.contains(&theme.theme.as_str());
            assert_eq!((theme.attempts, theme.solved), (was_met.into(), 0));
            assert!(theme.is_in_pack);
        }
        // After a restart the choice is the same.
        drop(app);
        assert_eq!(open(&start(folder.path())).themes, ["rookEndgame"]);
    }

    /// Another version of the pack can lack what the player chose or met before.
    #[test]
    fn themes_that_the_pack_no_longer_has_are_left_out() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        let names = |themes: &[&str]| themes.iter().map(|&theme| theme.to_owned()).collect();
        let choose =
            |themes: &[&str]| block_on(choose_puzzle_themes(app.state(), names(themes))).unwrap();
        assert_eq!(
            choose(&["hangingPiece", "rookEndgame", "unheardOf"]).themes,
            ["hangingPiece", "rookEndgame"]
        );
        let puzzle = open(&app).puzzle.unwrap();
        act(&app, PuzzleActionDto::ShowSolution);

        let file = folder
            .path()
            .join("packs/puzzles-starter-2027-01-01.sqlite");
        let without = PUZZLES.iter().filter(|other| other.1 != puzzle.start);
        let without: Vec<_> = without.copied().collect();
        write_pack(&file, PackName::Starter, "2027-01-01", &without);
        let next = act(&app, PuzzleActionDto::Next);
        assert_eq!(next.themes.len(), 1);
        let gone = progress(&app).themes;
        let gone = gone.iter().filter(|theme| !theme.is_in_pack);
        assert!(gone.clone().count() > 0);
        assert!(gone.clone().all(|theme| theme.attempts == 1));
    }

    #[test]
    fn the_puzzle_stays_if_the_next_one_cannot_be_opened() {
        let folder = tempfile::tempdir().unwrap();
        let app = start(folder.path());
        let first = open(&app).puzzle.unwrap();
        act(&app, PuzzleActionDto::ShowSolution);
        let file = folder
            .path()
            .join("packs/puzzles-starter-2027-01-01.sqlite");
        let (id, _, moves, rating, deviation, themes, game) = PUZZLES[0];
        let broken = (id, "no position", moves, rating, deviation, themes, game);
        write_pack(&file, PackName::Starter, "2027-01-01", &[broken]);
        assert!(block_on(act_on_puzzle(app.state(), PuzzleActionDto::Next)).is_err());
        assert_eq!(open(&app).puzzle.unwrap().number, first.number);
        std::fs::remove_file(&file).unwrap();
        let next = act(&app, PuzzleActionDto::Next).puzzle.unwrap();
        assert_eq!(next.number, first.number + 1);
    }

    // Verifies: FR-DAT-02
    #[test]
    fn without_a_pack_there_is_no_puzzle() {
        let folder = tempfile::tempdir().unwrap();
        let app = start_without_pack(folder.path());
        assert!(open(&app).puzzle.is_none());
        assert_eq!(progress(&app).themes.len(), 0);

        let app = start(folder.path());
        assert!(open(&app).puzzle.is_some());
        block_on(crate::puzzles::delete_pack(
            app.state(),
            crate::puzzles::PackNameDto::Starter,
        ))
        .unwrap();
        assert!(open(&app).puzzle.is_none());
    }

    #[test]
    fn the_time_stands_still_on_other_screens() {
        let mut clock = Clock::default();
        assert_eq!(clock.time(), Duration::ZERO);
        clock.run();
        std::thread::sleep(Duration::from_millis(2));
        clock.run();
        clock.stop();
        let time = clock.time();
        assert!(time >= Duration::from_millis(2));
        std::thread::sleep(Duration::from_millis(2));
        assert_eq!(clock.time(), time);
        clock.run();
        std::thread::sleep(Duration::from_millis(2));
        assert!(clock.time() > time);
    }

    #[test]
    fn only_games_of_lichess_are_opened() {
        assert_eq!(
            game_address("game/787zsVup/black#48").unwrap(),
            "https://lichess.org/game/787zsVup/black#48"
        );
        for game in ["/evil.example", "a?b", "a b", "a@b.example", "a:b", "../a"] {
            assert_eq!(game_address(game), None, "{game}");
        }
    }
}
