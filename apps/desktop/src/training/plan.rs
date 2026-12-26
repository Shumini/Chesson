//! The commands of Today: the plan of the day, the task that the player is at, and their latest game (FR-TOD-01 to 08,
//! UF-04).

use std::sync::Arc;

use chesson_analysis::Kind as MoveKind;
use chesson_review::KeyMoment;
use chesson_store::{Plan, PlanTask};
use chesson_training::{
    plan::{Reason, Settings, Task},
    solving::Solving,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::{Clock, Desk, Open, no_puzzle, now, rush::RushKindDto, seconds, shown};
use crate::{
    commands::{AppError, run_blocking},
    explanation::ExplanationDto,
    library::{GameDto, Library},
    review::LabelDto,
    watch::lock,
};

/// The task that the player is at. While they are, what they do counts for it.
pub(super) struct Focus {
    id: i64,
    task: Task,
    /// Runs while they look at the task. Only a review needs it, because puzzles have clocks of their own.
    clock: Clock,
}

impl Desk {
    /// The task that this counts for, if the player is at one of that kind.
    pub(super) fn task_of(&self, is_kind: impl Fn(&Task) -> bool) -> Option<i64> {
        let focus = lock(&self.focus);
        let focus = focus.as_ref().filter(|focus| is_kind(&focus.task))?;
        Some(focus.id)
    }

    /// The themes of the puzzles that the player's task asks for, none of them for puzzles of every kind. `None` if they
    /// are at no such task.
    pub(super) fn themes_of_task(&self) -> Option<Vec<String>> {
        match &lock(&self.focus).as_ref()?.task {
            Task::Theme(theme) => Some(vec![theme.clone()]),
            Task::Puzzles => Some(Vec::new()),
            _ => None,
        }
    }

    fn today(&self) -> Result<TodayDto, AppError> {
        let plan = self.store.with(|store| store.plan(now()))?;
        let has_puzzles = !self.packs.installed().is_empty();
        // The plan is there also without it.
        let daily = self.daily(&plan.day).unwrap_or_else(|e| {
            tracing::warn!("there is no puzzle of the day: {e:?}");
            None
        });
        Ok(TodayDto::of(plan, has_puzzles, daily))
    }

    /// The puzzle of a day. `None` without a pack.
    fn daily(&self, day: &str) -> Result<Option<DailyPuzzleDto>, AppError> {
        let Some(pack) = self.packs.open()? else {
            return Ok(None);
        };
        let Some(puzzle) = pack.daily(day)? else {
            return Ok(None);
        };
        let solved = self.store.with(|store| store.last_result(&puzzle.id))?;
        let solving = Solving::new(&puzzle.fen, &puzzle.moves)?;
        Ok(solving.moves().last().map(|last| DailyPuzzleDto {
            fen: last.fen_after.clone(),
            uci: last.uci.clone(),
            solved,
        }))
    }

    /// Puts the puzzle of the day on the board in Train. A puzzle that the player hasn't finished there comes after it.
    fn open_daily(&self) -> Result<(), AppError> {
        self.leave_task()?;
        let day = self.store.with(|store| store.plan(now()))?.day;
        let puzzle = match self.packs.open()? {
            Some(pack) => pack.daily(&day)?,
            None => None,
        };
        let puzzle = puzzle.ok_or_else(no_puzzle)?;
        let mut current = lock(&self.current);
        if let Some(open) = &mut current.open
            && open.puzzle.id == puzzle.id
        {
            open.is_daily = true;
            return Ok(());
        }
        // It may be the one that waits for the end of the last puzzle of the day.
        let waiting = current.aside.take_if(|open| open.puzzle.id == puzzle.id);
        let daily = match waiting {
            Some(open) => Open {
                is_daily: true,
                ..open
            },
            None => self.put(puzzle, true)?,
        };
        let before = current.open.replace(daily);
        if let Some(before) = before.filter(|open| open.rated.is_none() && !open.is_daily) {
            current.aside = Some(before);
        }
        Ok(())
    }

    /// The player begins with a task, or goes on with it. Puzzles that are over make room for its own.
    fn start_task(&self, id: i64) -> Result<TodayDto, AppError> {
        self.leave_task()?;
        let task = self.store.with(|store| store.start_task(id, now()))?;
        let task = task.ok_or_else(|| {
            AppError::InvalidInput("This task is not in the plan any more.".to_owned())
        })?;
        match &task {
            Task::Puzzles | Task::Theme(_) => {
                let mut current = lock(&self.current);
                current
                    .open
                    .take_if(|open| open.rated.is_some() || open.is_daily);
            }
            Task::Mistakes => lock(&self.mistakes).put_away(),
            Task::Rush(_) => lock(&self.rush).put_away(),
            Task::Review(_) => {}
        }
        *lock(&self.focus) = Some(Focus {
            id,
            task,
            clock: Clock::default(),
        });
        self.today()
    }

    /// What the player does from now on counts for no task.
    fn leave_task(&self) -> Result<(), AppError> {
        // Not held while the library is asked.
        let focus = lock(&self.focus).take();
        if let Some(Focus {
            id,
            task: Task::Review(_),
            clock,
        }) = focus
        {
            self.store
                .with(|store| store.add_task_time(id, clock.time()))?;
        }
        Ok(())
    }

    /// The player looks at their task, or at another screen.
    fn look_at_task(&self, is_looking: bool) {
        if let Some(focus) = lock(&self.focus).as_mut() {
            if is_looking {
                focus.clock.run();
            } else {
                focus.clock.stop();
            }
        }
    }

    /// The player is done with the review that is their task.
    fn finish_review(&self) -> Result<TodayDto, AppError> {
        let review = lock(&self.focus)
            .as_ref()
            .filter(|focus| matches!(focus.task, Task::Review(_)))
            .map(|focus| (focus.id, focus.clock.time()));
        let (id, duration) = review
            .ok_or_else(|| AppError::InvalidInput("There is no review to finish.".to_owned()))?;
        self.store
            .with(|store| store.finish_task(id, duration, now()))?;
        // Only now, so that the player can try again if that didn't work.
        lock(&self.focus).take_if(|focus| focus.id == id);
        self.today()
    }

    fn replace_task(&self, id: i64) -> Result<TodayDto, AppError> {
        self.leave_task()?;
        if !self.store.with(|store| store.replace_task(id, now()))? {
            return Err(AppError::InvalidInput(
                "One task a day can be replaced.".to_owned(),
            ));
        }
        self.today()
    }

    fn latest_game(&self) -> Result<Option<LatestGameDto>, AppError> {
        let found = self.store.with(|store| {
            let Some(id) = store.newest_own_game()? else {
                return Ok(None);
            };
            let review = store.shown_review(id)?.zip(store.game(id)?);
            Ok(store.summary(id)?.map(|summary| (summary, review)))
        })?;
        let Some((summary, review)) = found else {
            return Ok(None);
        };
        let is_white = summary
            .my_side
            .map(|side| side == chesson_store::Side::White);
        let moment = match review {
            Some((review, game)) => KeyMoment::of(&game.pgn, &review.review, is_white)?,
            None => None,
        };
        Ok(Some(LatestGameDto {
            game: summary.into(),
            moment: moment.map(Into::into),
        }))
    }
}

/// The number of a task in a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub(crate) struct TaskId(#[specta(type = specta_typescript::Number)] pub(crate) i64);

/// The plan of today.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TodayDto {
    /// Its date. A day begins at 4 in the morning.
    day: String,
    /// When the next day begins, in Unix time in milliseconds.
    #[specta(type = specta_typescript::Number)]
    ends_at: i64,
    /// How many minutes the player has for it.
    minutes: u32,
    tasks: Vec<TaskDto>,
    /// Whether there are games, but none that is known to be the player's. Then their name is missing.
    is_player_unknown: bool,
    /// Whether the player can still take another task for one of them today.
    can_replace: bool,
    /// On how many days all of the plan was done.
    days_done: u32,
    /// `null` without a puzzle pack.
    daily: Option<DailyPuzzleDto>,
}

/// The puzzle of the day, which is the same for everybody with this pack (FR-TOD-08). It is no part of the plan.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DailyPuzzleDto {
    /// The position in which the player has to move, and the move that led to it.
    fen: String,
    uci: String,
    /// `null` until the player has tried it.
    solved: Option<bool>,
}

/// A task of the plan, and how far the player got.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TaskDto {
    id: TaskId,
    kind: TaskKindDto,
    /// How many puzzles there are. One for a game or a run.
    amount: u32,
    done: u32,
    /// How long it takes, by estimate.
    minutes: u32,
    is_finished: bool,
    /// Whether it can't begin, because there is no puzzle pack on this computer.
    needs_puzzles: bool,
    /// Why it was chosen. `null` only once its game is gone.
    reason: Option<ReasonDto>,
    /// How many puzzles were solved, of a rush those of its last run.
    solved: u32,
    /// How long the player took.
    seconds: u32,
    /// By how much the puzzle rating changed. `null` where nothing counts for it.
    rating_change: Option<i32>,
}

/// What there is to do.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum TaskKindDto {
    /// Go through the review of a game. `null` once that is gone.
    Review { game: Option<Box<GameDto>> },
    /// Find the better moves in the player's own games.
    Mistakes,
    /// Solve puzzles near the player's rating.
    Puzzles,
    /// Solve those with a theme, by its name at Lichess.
    Theme { theme: String },
    /// Finish a run.
    Rush { run: RushKindDto },
}

/// Why a task is in the plan, with the number behind it (FR-TOD-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum ReasonDto {
    /// How accurate the player was in the game.
    Accuracy { percent: u32 },
    /// How long the game was, as long as it isn't reviewed.
    Length { moves: u32 },
    /// How many of the puzzles from their mistakes the player has solved.
    Mistakes { solved: u32, of: u32 },
    /// The player's puzzle rating.
    Rating { points: i32 },
    /// How many of the puzzles with the theme the player has solved.
    ThemeShare { percent: u32, attempts: u32 },
    /// How many of them they have tried, as long as these are few.
    ThemeTried { attempts: u32 },
    /// Their best score in a run of this kind.
    BestRush { score: u32 },
    /// They haven't had one. The rating of its first puzzle.
    FirstRush { rating: u32 },
}

impl From<Reason> for ReasonDto {
    fn from(reason: Reason) -> Self {
        match reason {
            Reason::Accuracy(percent) => Self::Accuracy { percent },
            Reason::Length(moves) => Self::Length { moves },
            Reason::Mistakes { solved, of } => Self::Mistakes { solved, of },
            Reason::Rating(points) => Self::Rating { points },
            Reason::ThemeShare { percent, attempts } => Self::ThemeShare { percent, attempts },
            Reason::ThemeTried(attempts) => Self::ThemeTried { attempts },
            Reason::BestRush(score) => Self::BestRush { score },
            Reason::FirstRush(rating) => Self::FirstRush { rating },
        }
    }
}

impl TodayDto {
    fn of(plan: Plan, has_puzzles: bool, daily: Option<DailyPuzzleDto>) -> Self {
        Self {
            day: plan.day,
            ends_at: plan.ends_at,
            minutes: plan.minutes,
            tasks: plan
                .tasks
                .into_iter()
                .map(|task| TaskDto::of(task, has_puzzles))
                .collect(),
            is_player_unknown: plan.is_player_unknown,
            can_replace: plan.can_replace,
            days_done: plan.days_done,
            daily,
        }
    }
}

impl TaskDto {
    fn of(task: PlanTask, has_puzzles: bool) -> Self {
        let needs_puzzles = task.task.as_ref().is_some_and(Task::needs_puzzles);
        Self {
            id: TaskId(task.id),
            amount: task.amount,
            done: task.done,
            minutes: task.minutes,
            is_finished: task.is_finished,
            needs_puzzles: needs_puzzles && !has_puzzles,
            reason: task.reason.map(Into::into),
            solved: task.result.solved,
            seconds: seconds(task.result.duration),
            rating_change: task.result.rating_change.map(shown),
            kind: match task.task {
                Some(Task::Mistakes) => TaskKindDto::Mistakes,
                Some(Task::Puzzles) => TaskKindDto::Puzzles,
                Some(Task::Theme(theme)) => TaskKindDto::Theme { theme },
                Some(Task::Rush(kind)) => TaskKindDto::Rush { run: kind.into() },
                Some(Task::Review(_)) | None => TaskKindDto::Review {
                    game: task.game.map(|game| Box::new(game.into())),
                },
            },
        }
    }
}

/// The player's newest game, with the move that decided it (FR-TOD-07).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LatestGameDto {
    game: GameDto,
    /// `null` until the game is reviewed, and if nobody did anything wrong.
    moment: Option<KeyMomentDto>,
}

/// The largest swing in a game, by the player if there was one.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KeyMomentDto {
    /// The half-move, counted from 1.
    ply: u32,
    uci: String,
    /// The position after it.
    fen: String,
    /// The move in SAN, and what it was.
    played: String,
    label: LabelDto,
    /// What was wrong with it. `null` for a mate that was missed without losing anything else.
    explanation: Option<ExplanationDto>,
}

impl From<KeyMoment> for KeyMomentDto {
    fn from(moment: KeyMoment) -> Self {
        Self {
            ply: moment.ply,
            uci: moment.uci,
            fen: moment.fen,
            played: moment.lesson.played,
            label: MoveKind::Judged(moment.lesson.label).into(),
            explanation: moment.lesson.explanation.as_ref().map(Into::into),
        }
    }
}

/// What the player wants of their plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PlanSettingsDto {
    /// 15, 30 or 45.
    minutes: u32,
    /// From 2 to 5.
    tasks: u32,
}

impl PlanSettingsDto {
    fn or_refused(self) -> Result<Settings, AppError> {
        Settings::new(self.minutes, self.tasks).ok_or_else(|| {
            AppError::InvalidInput("A plan has 2 to 5 tasks, in 15, 30 or 45 minutes.".to_owned())
        })
    }
}

/// The plan of today. It is made when it is first asked for that day.
#[tauri::command]
pub(crate) async fn open_today(library: State<'_, Library>) -> Result<TodayDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.today()).await?
}

/// Puts the puzzle of the day on the board in Train.
#[tauri::command]
pub(crate) async fn open_daily_puzzle(library: State<'_, Library>) -> Result<(), AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.open_daily()).await?
}

/// Begins with a task, or goes on with it. What the player does counts for it until they leave it.
#[tauri::command]
pub(crate) async fn start_task(
    library: State<'_, Library>,
    id: TaskId,
) -> Result<TodayDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.start_task(id.0)).await?
}

/// The player leaves their task. It is kept how far they got.
#[tauri::command]
pub(crate) async fn leave_task(library: State<'_, Library>) -> Result<(), AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.leave_task()).await?
}

/// The player looks at their task, or at another screen. The time away doesn't count.
#[tauri::command]
pub(crate) async fn look_at_task(
    library: State<'_, Library>,
    is_looking: bool,
) -> Result<(), AppError> {
    library.training.0.look_at_task(is_looking);
    Ok(())
}

/// The player is done with the game that they review as a task.
#[tauri::command]
pub(crate) async fn finish_review_task(library: State<'_, Library>) -> Result<TodayDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.finish_review()).await?
}

/// Takes another task for this one, once a day.
#[tauri::command]
pub(crate) async fn replace_task(
    library: State<'_, Library>,
    id: TaskId,
) -> Result<TodayDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.replace_task(id.0)).await?
}

/// The player's newest game, or `null` if there is none.
#[tauri::command]
pub(crate) async fn latest_game(
    library: State<'_, Library>,
) -> Result<Option<LatestGameDto>, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.latest_game()).await?
}

/// How much time the player has a day, and for how many tasks.
#[tauri::command]
pub(crate) async fn plan_settings(
    library: State<'_, Library>,
) -> Result<PlanSettingsDto, AppError> {
    let store = library.store.clone();
    let settings = run_blocking(move || store.with(|store| store.plan_settings())).await??;
    Ok(PlanSettingsDto {
        minutes: settings.minutes(),
        tasks: settings.tasks(),
    })
}

/// Changes that. A plan that the player has begun with stays until the next day.
#[tauri::command]
pub(crate) async fn set_plan_settings(
    library: State<'_, Library>,
    settings: PlanSettingsDto,
) -> Result<(), AppError> {
    let settings = settings.or_refused()?;
    let store = library.store.clone();
    Ok(run_blocking(move || store.with(|store| store.set_plan_settings(settings))).await??)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use chesson_puzzles::{Puzzle, testing::PUZZLES};
    use chesson_store::{Inserted, NewGame};
    use tauri::{App, Manager, async_runtime::block_on, test::MockRuntime};

    use super::{
        super::{
            Current, PuzzleActionDto, TrainingDto, act_on_puzzle, choose_puzzle_themes,
            open_training,
            tests::{start, start_without_pack},
        },
        *,
    };

    fn today(app: &App<MockRuntime>) -> TodayDto {
        block_on(open_today(app.state())).unwrap()
    }

    fn begin(app: &App<MockRuntime>, task: TaskId) -> TodayDto {
        block_on(start_task(app.state(), task)).unwrap()
    }

    fn leave(app: &App<MockRuntime>) {
        block_on(leave_task(app.state())).unwrap();
    }

    fn act(app: &App<MockRuntime>, action: PuzzleActionDto) -> TrainingDto {
        block_on(act_on_puzzle(app.state(), action)).unwrap()
    }

    /// Finishes the puzzle on the board without solving it.
    fn miss(app: &App<MockRuntime>) {
        block_on(open_training(app.state())).unwrap();
        act(app, PuzzleActionDto::ShowSolution);
    }

    fn done(app: &App<MockRuntime>, place: usize) -> (u32, bool) {
        let task = &today(app).tasks[place];
        (task.done, task.is_finished)
    }

    /// Adds a game that Ann won. It has no review.
    fn add_game(app: &App<MockRuntime>) {
        let pgn = "[White \"Ann\"]\n[Black \"Ben\"]\n[Result \"1-0\"]\n\n1. e4 e5 2. Nf3 1-0";
        let game = chesson_core::GameTree::from_pgn(pgn).unwrap().tree;
        let parsed = &game.to_game().unwrap().1;
        let game = NewGame {
            source: "pgn",
            pgn,
            parsed,
        };
        let inserted = app.state::<Library>().store.with(|store| {
            store.set_profile_name("Ann")?;
            store.insert_games(&[game])
        });
        assert!(matches!(inserted.unwrap()[..], [Inserted::New(_)]));
    }

    fn first(folder: &Path) -> (App<MockRuntime>, TodayDto) {
        let app = start(folder);
        let today = today(&app);
        assert!(today.tasks.iter().all(|task| !task.needs_puzzles));
        (app, today)
    }

    // Verifies: FR-TOD-08
    #[test]
    fn the_puzzle_of_the_day_comes_between_the_others() {
        let folder = tempfile::tempdir().unwrap();
        let (app, plan) = first(folder.path());
        let daily = plan.daily.unwrap();
        assert_eq!(daily.solved, None);
        let position = |state: &TrainingDto| state.puzzle.as_ref().unwrap().moves[0].fen.clone();
        let number = |state: &TrainingDto| state.puzzle.as_ref().unwrap().number;
        let open = || block_on(open_training(app.state())).unwrap();
        open();
        // The player is at another puzzle, with a theme that they chose.
        let other = ["hangingPiece", "rookEndgame"]
            .into_iter()
            .map(|theme| {
                let themes = vec![theme.to_owned()];
                block_on(choose_puzzle_themes(app.state(), themes)).unwrap()
            })
            .find(|state| position(state) != daily.fen)
            .unwrap();
        for _ in 0..2 {
            block_on(open_daily_puzzle(app.state())).unwrap();
            assert_eq!(position(&open()), daily.fen);
        }
        // Other themes are for the puzzles after it.
        let themes = other.themes.clone();
        let state = block_on(choose_puzzle_themes(app.state(), themes)).unwrap();
        assert!(state.is_daily && !other.is_daily);
        assert_eq!(position(&state), daily.fen);
        miss(&app);
        assert_eq!(today(&app).daily.unwrap().solved, Some(false));
        // It counts for no task, and the other puzzle is there again.
        assert!(today(&app).tasks.iter().all(|task| task.done == 0));
        assert_eq!(number(&act(&app, PuzzleActionDto::Next)), number(&other));

        // It is there only once, also if it was waiting for the end of another one.
        let desk = Arc::clone(&app.state::<Library>().training.0);
        let puzzle = |id: &str| {
            let (id, fen, moves, ..) = PUZZLES.into_iter().find(|known| known.0 == id).unwrap();
            desk.put(
                Puzzle {
                    id: id.to_owned(),
                    fen: fen.to_owned(),
                    moves: moves.split(' ').map(str::to_owned).collect(),
                    rating: 1500,
                    deviation: 80,
                    themes: Vec::new(),
                    game: String::new(),
                },
                false,
            )
            .unwrap()
        };
        let pack = desk.packs.open().unwrap().unwrap();
        let id = pack.daily(&plan.day).unwrap().unwrap().id;
        let another = PUZZLES.into_iter().find(|known| known.0 != id).unwrap().0;
        let (waiting, last) = (puzzle(&id), puzzle(another));
        let expected = waiting.number;
        *lock(&desk.current) = Current {
            open: Some(last),
            aside: Some(waiting),
        };
        block_on(open_daily_puzzle(app.state())).unwrap();
        assert_eq!(number(&open()), expected);
        let aside = lock(&desk.current).aside.take();
        assert_eq!(aside.unwrap().puzzle.id, another);

        // Who opens it and begins with a task gets a puzzle for the task.
        begin(&app, plan.tasks[0].id);
        assert_ne!(number(&open()), expected);
    }

    // Verifies: FR-TOD-08
    #[test]
    fn there_is_no_puzzle_of_the_day_without_a_pack() {
        let folder = tempfile::tempdir().unwrap();
        let app = start_without_pack(folder.path());
        assert!(today(&app).daily.is_none());
        assert!(block_on(open_daily_puzzle(app.state())).is_err());
    }

    // Verifies: FR-TOD-05, UF-04
    #[test]
    fn puzzles_count_for_the_task_that_the_player_is_at() {
        let folder = tempfile::tempdir().unwrap();
        let (app, plan) = first(folder.path());
        let task = plan.tasks[0].id;
        miss(&app);
        assert_eq!(done(&app, 0), (0, false));
        // The one from before makes room for another.
        begin(&app, task);
        let puzzle = block_on(open_training(app.state())).unwrap().puzzle;
        assert!(puzzle.unwrap().result.is_none());
        miss(&app);
        assert_eq!(done(&app, 0), (1, false));
        leave(&app);
        act(&app, PuzzleActionDto::Next);
        miss(&app);
        assert_eq!(done(&app, 0), (1, false));

        begin(&app, task);
        for i in 2..=plan.tasks[0].amount {
            miss(&app);
            assert_eq!(done(&app, 0), (i, i == plan.tasks[0].amount));
            act(&app, PuzzleActionDto::Next);
        }
        let finished = &today(&app).tasks[0];
        assert_eq!(finished.solved, 0);
        assert!(finished.rating_change.unwrap() < 0);
        assert!(block_on(start_task(app.state(), task)).is_err());
    }

    // Verifies: FR-TOD-01, FR-TAC-03
    #[test]
    fn a_theme_is_that_of_the_task_and_then_the_players_again() {
        let folder = tempfile::tempdir().unwrap();
        let (app, _) = first(folder.path());
        let library = app.state::<Library>();
        let desk = &library.training.0;
        desk.store
            .with(|store| store.set_setting(super::super::THEMES, "rookEndgame"))
            .unwrap();
        let open = || block_on(open_training(app.state())).unwrap();
        let free = open();
        assert_eq!(free.themes, ["rookEndgame"]);
        let focus = |task| {
            *lock(&desk.focus) = Some(Focus {
                id: 0,
                task,
                clock: Clock::default(),
            });
        };
        focus(Task::Theme("hangingPiece".to_owned()));
        let at_task = open();
        assert_eq!(at_task.themes, ["hangingPiece"]);
        assert_ne!(at_task.puzzle.unwrap().start, free.puzzle.unwrap().start);
        focus(Task::Puzzles);
        assert_eq!(open().themes, Vec::<String>::new());
        leave(&app);
        assert_eq!(open().themes, ["rookEndgame"]);
        let shown = act(&app, PuzzleActionDto::ShowSolution);
        let themes = shown.puzzle.unwrap().result.unwrap().themes;
        assert!(themes.contains(&"rookEndgame".to_owned()));
    }

    // Verifies: FR-TOD-03, FR-TOD-05, FR-TOD-07
    #[test]
    fn a_game_is_done_when_the_player_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let app = start_without_pack(folder.path());
        assert!(block_on(latest_game(app.state())).unwrap().is_none());
        add_game(&app);
        let latest = block_on(latest_game(app.state())).unwrap().unwrap();
        assert!(latest.moment.is_none());
        let plan = today(&app);
        let needs: Vec<_> = plan.tasks.iter().map(|task| task.needs_puzzles).collect();
        assert_eq!(needs, [false, true, true]);
        assert_eq!(plan.tasks[0].reason, Some(ReasonDto::Length { moves: 2 }));
        assert!(block_on(finish_review_task(app.state())).is_err());
        begin(&app, plan.tasks[0].id);
        let look = |is_looking| {
            block_on(look_at_task(app.state(), is_looking)).unwrap();
            let library = app.state::<Library>();
            let focus = lock(&library.training.0.focus);
            focus.as_ref().unwrap().clock.is_running()
        };
        assert!(look(true));
        assert!(!look(false), "the time on another screen doesn't count");
        let after = block_on(finish_review_task(app.state())).unwrap();
        assert!(after.tasks[0].is_finished);
        assert!(block_on(finish_review_task(app.state())).is_err());
    }

    // Verifies: FR-TOD-04
    #[test]
    fn one_task_a_day_can_be_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let (app, plan) = first(folder.path());
        let replace = |task| block_on(replace_task(app.state(), task));
        begin(&app, plan.tasks[0].id);
        let after = replace(plan.tasks[0].id).unwrap();
        assert!(!after.can_replace);
        assert_ne!(after.tasks[0].id, plan.tasks[0].id);
        assert!(
            app.state::<Library>()
                .training
                .0
                .task_of(|_| true)
                .is_none()
        );
        assert!(replace(after.tasks[1].id).is_err());
    }

    // Verifies: FR-TOD-01
    #[test]
    fn only_a_plan_that_there_is_can_be_chosen() {
        let folder = tempfile::tempdir().unwrap();
        let app = start_without_pack(folder.path());
        let settings = || block_on(plan_settings(app.state())).unwrap();
        let new = |minutes, tasks| PlanSettingsDto { minutes, tasks };
        assert_eq!(settings(), new(30, 3));
        for refused in [new(20, 3), new(30, 6)] {
            assert!(block_on(set_plan_settings(app.state(), refused)).is_err());
        }
        block_on(set_plan_settings(app.state(), new(15, 2))).unwrap();
        assert_eq!(settings(), new(15, 2));
        let plan = today(&app);
        assert_eq!((plan.minutes, plan.tasks.len()), (15, 2));
    }
}
