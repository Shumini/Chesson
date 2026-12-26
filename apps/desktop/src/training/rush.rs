//! The commands of a puzzle rush (FR-TAC-07).

use std::{sync::Arc, time::Duration};

use chesson_puzzles::{Puzzle, Wish};
use chesson_training::{
    plan::Task,
    rush::{End, Kind, Run},
    solving::Solving,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use super::{Clock, Desk, Finished, PuzzleDto, PuzzleResultDto, attempt, now};
use crate::{
    commands::{AppError, run_blocking},
    library::Library,
    watch::lock,
};

/// How far from its place in the run the rating of a puzzle may be. It is half a step, so that none is easier than the
/// one before.
const NEAR: f64 = 20.0;

/// The run that goes on, or the last one until the next begins.
#[derive(Default)]
pub(super) struct Rush(Option<Going>);

struct Going {
    run: Run,
    /// The number of the run in the library, once a puzzle is finished.
    kept_as: Option<i64>,
    /// The task of the plan that it counts for, until that is finished.
    task: Option<i64>,
    /// The best score of this kind before the run.
    best_before: Option<u32>,
    /// Runs from the player's first move on.
    clock: Clock,
    /// The puzzle on the board. It stays when the run is over before it is finished.
    open: Open,
    /// The finished ones, the first one first.
    done: Vec<Done>,
}

struct Open {
    number: u32,
    puzzle: Puzzle,
    solving: Solving,
    clock: Clock,
}

struct Done {
    number: u32,
    puzzle: Puzzle,
    /// As the player left it.
    solving: Solving,
    solved: bool,
    duration: Duration,
}

impl Rush {
    /// Lets the player choose a run again. What they did in this one is kept.
    pub(super) fn put_away(&mut self) {
        self.0 = None;
    }

    pub(super) fn finished(&self, number: u32) -> Result<Finished, AppError> {
        // Nobody looks a solution up while the time runs.
        let over = self.0.as_ref().filter(|going| going.run.end().is_some());
        let mut done = over.iter().flat_map(|going| &going.done);
        let done = done.find(|done| done.number == number);
        done.map(|done| Finished::new(&done.solving, Some(&done.puzzle.game)))
            .ok_or_else(|| AppError::InvalidInput("This puzzle is not in the last run.".to_owned()))
    }
}

impl Desk {
    /// A puzzle for this place in the run. `last` is the one before.
    fn next_in_rush(&self, run: &Run, last: Option<&str>) -> Result<Open, AppError> {
        let gone = || AppError::InvalidInput("There are no puzzles on this computer.".to_owned());
        let pack = self.packs.open()?.ok_or_else(gone)?;
        let wish = Wish {
            rating: run.rating(),
            within: NEAR,
            themes: &[],
            last,
        };
        let puzzle = self.store.with(|store| {
            // The one before isn't in the library yet.
            Ok(pack.choose(&wish, |id| {
                Ok::<_, AppError>(last == Some(id) || store.has_tried(id)?)
            }))
        })??;
        let puzzle = puzzle.ok_or_else(gone)?;
        let solving = Solving::new(&puzzle.fen, &puzzle.moves)?;
        let mut clock = Clock::default();
        clock.run();
        Ok(Open {
            number: self.next_number(),
            puzzle,
            solving,
            clock,
        })
    }

    fn open_rush(&self) -> Result<RushDto, AppError> {
        let mut rush = lock(&self.rush);
        if let Some(going) = &mut rush.0 {
            going.open.clock.run();
        }
        self.answer_rush(&mut rush)
    }

    /// The time of the run goes on, but the player thinks about something else than the puzzle.
    fn leave_rush(&self) {
        if let Some(going) = &mut lock(&self.rush).0 {
            going.open.clock.stop();
        }
    }

    /// Begins a run. One that goes on is over then.
    fn start_rush(&self, kind: Kind) -> Result<RushDto, AppError> {
        let mut rush = lock(&self.rush);
        let run = Run::new(kind);
        let open = self.next_in_rush(&run, None)?;
        rush.0 = Some(Going {
            run,
            kept_as: None,
            task: self.task_of(|task| *task == Task::Rush(kind)),
            best_before: self.store.with(|store| store.best_rush(kind))?,
            clock: Clock::default(),
            open,
            done: Vec::new(),
        });
        self.answer_rush(&mut rush)
    }

    /// Plays a move in the puzzle with this number. Nothing happens if another one is on the board by now.
    fn play_in_rush(&self, number: u32, uci_or_san: &str) -> Result<RushDto, AppError> {
        let mut rush = lock(&self.rush);
        let Some(going) = &mut rush.0 else {
            return Err(AppError::InvalidInput("There is no run.".to_owned()));
        };
        going.run.look_at_clock(going.clock.time());
        // A move that comes too late is no mistake of the player, nor is one that was meant for the puzzle before.
        if going.run.end().is_none() && going.open.number == number {
            // As with rated puzzles, nothing changes until all of it is done.
            let mut solving = going.open.solving.clone();
            solving.play(uci_or_san)?;
            if let Some(solved) = solving.result() {
                self.finish(going, &solving, solved)?;
            } else {
                going.open.solving = solving;
            }
            going.clock.run();
        }
        self.answer_rush(&mut rush)
    }

    /// Counts the puzzle on the board, and puts the next one there unless the run is over.
    fn finish(&self, going: &mut Going, solving: &Solving, solved: bool) -> Result<(), AppError> {
        let open = &going.open;
        let mut run = going.run.clone();
        run.count(solved);
        let next = if run.end().is_none() {
            Some(self.next_in_rush(&run, Some(&open.puzzle.id))?)
        } else {
            None
        };
        let duration = open.clock.time();
        let attempt = attempt(&open.puzzle, solved, duration, going.task);
        let kept_as = self
            .store
            .with(|store| store.keep_rush_attempt(run.kind(), going.kept_as, &attempt))?;
        going.kept_as = Some(kept_as);
        going.done.push(Done {
            number: open.number,
            puzzle: open.puzzle.clone(),
            solving: solving.clone(),
            solved,
            duration,
        });
        going.run = run;
        if let Some(next) = next {
            going.open = next;
        }
        Ok(())
    }

    fn stop_rush(&self) -> Result<RushDto, AppError> {
        let mut rush = lock(&self.rush);
        if let Some(going) = &mut rush.0 {
            going.run.stop();
        }
        self.answer_rush(&mut rush)
    }

    fn answer_rush(&self, rush: &mut Rush) -> Result<RushDto, AppError> {
        if let Some(going) = &mut rush.0 {
            going.run.look_at_clock(going.clock.time());
            if going.run.end().is_some() {
                going.clock.stop();
            }
            // One that the player broke off is no finished run.
            if let (Some(End::TimeUp | End::Missed), Some(task)) = (going.run.end(), going.task) {
                self.store
                    .with(|store| store.finish_task(task, Duration::ZERO, now()))?;
                going.task = None;
            }
        }
        let run = rush.0.as_ref().map(RushRunDto::of);
        let bests = self.store.with(|store| {
            Kind::ALL
                .into_iter()
                .map(|kind| {
                    Ok(RushBestDto {
                        kind: kind.into(),
                        best: store.best_rush(kind)?,
                    })
                })
                .collect()
        })?;
        Ok(RushDto {
            bests,
            has_puzzles: !self.packs.installed().is_empty(),
            run,
        })
    }
}

/// The rush screen.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RushDto {
    /// The best score of each kind, the shortest first.
    bests: Vec<RushBestDto>,
    /// Whether there is a pack of puzzles on this computer.
    has_puzzles: bool,
    /// The run that goes on, or the last one since the start of the app.
    run: Option<RushRunDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RushBestDto {
    kind: RushKindDto,
    /// How many puzzles were solved. `null` before the first run.
    best: Option<u32>,
}

/// How long a run may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RushKindDto {
    ThreeMinutes,
    FiveMinutes,
    /// Until the third miss.
    Survival,
}

impl From<Kind> for RushKindDto {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::ThreeMinutes => Self::ThreeMinutes,
            Kind::FiveMinutes => Self::FiveMinutes,
            Kind::Survival => Self::Survival,
        }
    }
}

impl From<RushKindDto> for Kind {
    fn from(kind: RushKindDto) -> Self {
        match kind {
            RushKindDto::ThreeMinutes => Self::ThreeMinutes,
            RushKindDto::FiveMinutes => Self::FiveMinutes,
            RushKindDto::Survival => Self::Survival,
        }
    }
}

/// Why a run is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RushEndDto {
    TimeUp,
    /// The third miss.
    Missed,
    /// The player ended it.
    Stopped,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RushRunDto {
    kind: RushKindDto,
    /// How many puzzles were solved, which is the score.
    solved: u32,
    missed: u32,
    /// `null` without a limit.
    milliseconds_left: Option<u32>,
    /// Whether the time runs. It begins with the first move.
    is_running: bool,
    /// `null` while the run goes on.
    end: Option<RushEndDto>,
    /// Whether no run of this kind had a better score, nor the same one.
    is_best: bool,
    /// The puzzle on the board. `null` once the run is over.
    puzzle: Option<PuzzleDto>,
    /// The one before it, as the player left it, without the solution.
    last: Option<PuzzleDto>,
    /// All finished ones with their solutions, once the run is over.
    done: Vec<PuzzleDto>,
}

impl RushRunDto {
    fn of(going: &Going) -> Self {
        let Going { run, open, .. } = going;
        let time = going.clock.time();
        let left = run
            .left(time)
            .map(|left| u32::try_from(left.as_millis()).unwrap_or(u32::MAX));
        let is_over = run.end().is_some();
        Self {
            kind: run.kind().into(),
            solved: run.solved(),
            missed: run.missed(),
            milliseconds_left: left,
            is_running: !is_over && going.clock.is_running(),
            end: run.end().map(|end| match end {
                End::TimeUp => RushEndDto::TimeUp,
                End::Missed => RushEndDto::Missed,
                End::Stopped => RushEndDto::Stopped,
            }),
            is_best: run.solved() > going.best_before.unwrap_or(0),
            puzzle: (!is_over).then(|| PuzzleDto::new(open.number, &open.solving, None)),
            last: going.done.last().map(|done| done.dto(&done.solving)),
            done: going
                .done
                .iter()
                .filter(|_| is_over)
                .map(|done| {
                    let mut solving = done.solving.clone();
                    solving.show_solution();
                    done.dto(&solving)
                })
                .collect(),
        }
    }
}

impl Done {
    fn dto(&self, solving: &Solving) -> PuzzleDto {
        let result = PuzzleResultDto::new(&self.puzzle, self.solved, self.duration);
        PuzzleDto::new(self.number, solving, Some(result))
    }
}

/// The best scores, and the run as it is now. It is over if its time ran out meanwhile.
#[tauri::command]
pub(crate) async fn open_rush(library: State<'_, Library>) -> Result<RushDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.open_rush()).await?
}

/// Begins a run.
#[tauri::command]
pub(crate) async fn start_rush(
    library: State<'_, Library>,
    kind: RushKindDto,
) -> Result<RushDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.start_rush(kind.into())).await?
}

/// The time that the player thinks about the puzzle stands still until the next `open_rush`. That of the run goes on.
#[tauri::command]
pub(crate) async fn leave_rush(library: State<'_, Library>) -> Result<(), AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.leave_rush()).await
}

/// Plays a move in the puzzle that has this number, if it is still on the board. After the last right one, or a wrong one, the next puzzle comes.
#[tauri::command]
pub(crate) async fn play_in_rush(
    library: State<'_, Library>,
    number: u32,
    uci_or_san: String,
) -> Result<RushDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.play_in_rush(number, &uci_or_san)).await?
}

/// Ends the run. Its score counts.
#[tauri::command]
pub(crate) async fn stop_rush(library: State<'_, Library>) -> Result<RushDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.stop_rush()).await?
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tauri::{App, Manager, async_runtime::block_on, test::MockRuntime};

    use super::{super::tests, *};
    use crate::training::{
        FinishedPuzzleDto, open_puzzle_game, open_training,
        plan::{TaskId, start_task},
        puzzle_progress,
    };
    use chesson_puzzles::testing::PUZZLES;

    fn begin(app: &App<MockRuntime>, kind: RushKindDto) -> RushRunDto {
        block_on(start_rush(app.state(), kind))
            .unwrap()
            .run
            .unwrap()
    }

    fn try_to_play(app: &App<MockRuntime>, number: u32, mv: &str) -> Result<RushDto, AppError> {
        block_on(play_in_rush(app.state(), number, mv.to_owned()))
    }

    fn play(app: &App<MockRuntime>, number: u32, mv: &str) -> RushDto {
        try_to_play(app, number, mv).unwrap()
    }

    /// Finishes the puzzle on the board.
    fn finish(app: &App<MockRuntime>, run: &RushRunDto, is_right: bool) -> RushDto {
        let puzzle = run.puzzle.as_ref().unwrap();
        if !is_right {
            return play(app, puzzle.number, &tests::wrong_move(puzzle));
        }
        let moves = tests::solution(puzzle).map(|mv| play(app, puzzle.number, mv));
        moves.last().unwrap()
    }

    /// Plays a run until it is over by its third miss, with so many right ones first.
    fn play_run(app: &App<MockRuntime>, kind: RushKindDto, right: usize) -> RushDto {
        let mut run = begin(app, kind);
        for i in 0..right + 3 {
            let rush = finish(app, &run, i < right);
            run = rush.run.clone().unwrap();
            assert_eq!(run.end.is_some(), i + 1 == right + 3, "{i}");
            if run.end.is_some() {
                return rush;
            }
        }
        unreachable!()
    }

    fn bests(rush: &RushDto) -> Vec<Option<u32>> {
        rush.bests.iter().map(|best| best.best).collect()
    }

    fn attempts(app: &App<MockRuntime>) -> i64 {
        let store = &app.state::<Library>().training.0.store;
        let themes = store.with(|store| store.puzzle_themes()).unwrap();
        // Two of the four puzzles are endgames, the others middlegames.
        let phases = ["endgame", "middlegame"];
        let counted = themes.iter().filter(|t| phases.contains(&&*t.theme));
        counted.map(|t| i64::try_from(t.attempts).unwrap()).sum()
    }

    // Verifies: FR-TAC-07, FR-TAC-12
    #[test]
    fn a_run_ends_with_the_third_miss_and_its_best_score_is_kept() {
        let folder = tempfile::tempdir().unwrap();
        let app = tests::start(folder.path());
        let new = block_on(open_rush(app.state())).unwrap();
        assert!(new.run.is_none());
        assert_eq!(bests(&new), [None, None, None]);

        let over = play_run(&app, RushKindDto::ThreeMinutes, 2);
        assert_eq!(bests(&over), [Some(2), None, None]);
        let run = over.run.unwrap();
        assert_eq!((run.solved, run.missed), (2, 3));
        assert_eq!(run.end, Some(RushEndDto::Missed));
        assert!(run.is_best && run.puzzle.is_none() && !run.is_running);
        // Each puzzle is one attempt, and is there with its solution.
        assert_eq!(attempts(&app), 5);
        assert_eq!(run.done.len(), 5);
        for (i, puzzle) in run.done.iter().enumerate() {
            let known = PUZZLES.iter().find(|known| known.1 == puzzle.start);
            assert_eq!(puzzle.moves.len(), known.unwrap().2.split(' ').count());
            let result = puzzle.result.as_ref().unwrap();
            assert_eq!((result.solved, result.change), (i < 2, None));
        }

        // The same score is no new best, and neither is a worse one. Another kind has its own.
        for (kind, right, is_best, expected) in [
            (RushKindDto::ThreeMinutes, 2, false, [Some(2), None, None]),
            (RushKindDto::Survival, 1, true, [Some(2), None, Some(1)]),
            (
                RushKindDto::FiveMinutes,
                0,
                false,
                [Some(2), Some(0), Some(1)],
            ),
        ] {
            let over = play_run(&app, kind, right);
            assert_eq!(bests(&over), expected);
            assert_eq!(over.run.unwrap().is_best, is_best);
        }
        // The rating is as it was, and no rated puzzle was tried.
        let progress = block_on(puzzle_progress(app.state())).unwrap();
        assert_eq!((progress.attempts, progress.ratings.len()), (0, 0));
        drop(app);
        let again = block_on(open_rush(tests::start(folder.path()).state())).unwrap();
        assert_eq!(bests(&again), [Some(2), Some(0), Some(1)]);
    }

    // Verifies: FR-TAC-07
    #[test]
    fn a_run_ends_when_the_time_is_up() {
        let folder = tempfile::tempdir().unwrap();
        let app = tests::start(folder.path());
        let run = begin(&app, RushKindDto::FiveMinutes);
        // The time begins with the first move, so the player can look as long as they like.
        assert_eq!(
            (run.milliseconds_left, run.is_running),
            (Some(300_000), false)
        );
        let run = finish(&app, &run, true).run.unwrap();
        assert!(run.is_running && run.milliseconds_left.unwrap() <= 300_000);

        let library = app.state::<Library>();
        if let Some(going) = &mut lock(&library.training.0.rush).0 {
            going.clock.before = Duration::from_secs(300);
        }
        let late = finish(&app, &run, false);
        assert_eq!(bests(&late), [None, Some(1), None]);
        let late = late.run.unwrap();
        assert_eq!(late.end, Some(RushEndDto::TimeUp));
        assert_eq!((late.solved, late.missed), (1, 0));
        assert_eq!((late.milliseconds_left, late.done.len()), (Some(0), 1));
        assert_eq!(attempts(&app), 1);
    }

    #[test]
    fn nothing_is_given_away_while_the_run_goes_on() {
        let folder = tempfile::tempdir().unwrap();
        let app = tests::start(folder.path());
        let run = begin(&app, RushKindDto::Survival);
        assert_eq!(run.milliseconds_left, None);
        let first = run.puzzle.as_ref().unwrap().number;
        let run = finish(&app, &run, false).run.unwrap();
        // The wrong move is shown, but not the right one.
        let last = run.last.as_ref().unwrap();
        assert_eq!((last.number, last.moves.len()), (first, 1));
        assert!(run.done.is_empty());
        let second = run.puzzle.unwrap().number;
        assert_ne!(second, first);
        let which = FinishedPuzzleDto::Rush { number: first };
        let library = app.state::<Library>();
        assert!(library.training.solution(which).is_err());
        assert!(block_on(open_puzzle_game(app.state(), which)).is_err());

        let over = block_on(stop_rush(app.state())).unwrap().run.unwrap();
        assert_eq!(over.end, Some(RushEndDto::Stopped));
        let (tree, _) = library.training.solution(which).unwrap();
        assert_eq!(tree.main_line().len(), over.done[0].moves.len() + 1);
        let unknown = FinishedPuzzleDto::Rush { number: 99 };
        assert!(library.training.solution(unknown).is_err());
        // A move after the end changes nothing.
        let after = play(&app, second, "e4").run.unwrap();
        assert_eq!((after.solved, after.missed), (0, 1));
    }

    #[test]
    fn a_move_that_cannot_be_played_costs_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let app = tests::start(folder.path());
        assert!(try_to_play(&app, 1, "e4").is_err());
        assert!(block_on(stop_rush(app.state())).unwrap().run.is_none());
        let run = begin(&app, RushKindDto::ThreeMinutes);
        let first = run.puzzle.as_ref().unwrap().number;
        assert!(try_to_play(&app, first, "a1a1").is_err());
        let run = block_on(open_rush(app.state())).unwrap().run.unwrap();
        assert_eq!((run.missed, run.is_running), (0, false));

        // The second click of a double click is no move in the next puzzle.
        let run = finish(&app, &run, false).run.unwrap();
        let next = tests::wrong_move(run.puzzle.as_ref().unwrap());
        for mv in [&*next, "a1a1"] {
            assert_eq!(play(&app, first, mv).run.unwrap().missed, 1);
        }
        assert_eq!(attempts(&app), 1);
    }

    // Verifies: FR-TAC-12
    #[test]
    fn the_player_thinks_only_while_the_puzzle_is_on_the_screen() {
        let folder = tempfile::tempdir().unwrap();
        let app = tests::start(folder.path());
        block_on(leave_rush(app.state())).unwrap();
        let run = finish(&app, &begin(&app, RushKindDto::ThreeMinutes), true);
        assert!(run.run.unwrap().is_running);
        let clocks = || {
            let library = app.state::<Library>();
            let rush = lock(&library.training.0.rush);
            let going = rush.0.as_ref().unwrap();
            (going.clock.is_running(), going.open.clock.is_running())
        };
        assert_eq!(clocks(), (true, true));
        block_on(leave_rush(app.state())).unwrap();
        assert_eq!(clocks(), (true, false));
        block_on(open_rush(app.state())).unwrap();
        assert_eq!(clocks(), (true, true));
    }

    #[test]
    fn a_puzzle_counts_once_if_the_next_one_cannot_be_opened() {
        let folder = tempfile::tempdir().unwrap();
        let app = tests::start(folder.path());
        let run = begin(&app, RushKindDto::Survival);
        let pack = |folder: &Path| folder.join("packs/puzzles-starter-2026-12-01.sqlite");
        let away = folder.path().join("away");
        std::fs::rename(pack(folder.path()), &away).unwrap();
        let puzzle = run.puzzle.as_ref().unwrap();
        let wrong = tests::wrong_move(puzzle);
        assert!(try_to_play(&app, puzzle.number, &wrong).is_err());
        assert!(block_on(start_rush(app.state(), RushKindDto::Survival)).is_err());
        std::fs::rename(&away, pack(folder.path())).unwrap();
        assert_eq!(play(&app, puzzle.number, &wrong).run.unwrap().missed, 1);
        assert_eq!(attempts(&app), 1);
        // The rated puzzle has nothing to do with it.
        let rated = block_on(open_training(app.state())).unwrap();
        assert!(rated.puzzle.unwrap().result.is_none());
    }

    // Verifies: FR-TOD-05
    #[test]
    fn a_task_is_done_when_a_run_of_its_kind_ends_by_itself() {
        let folder = tempfile::tempdir().unwrap();
        let app = tests::start(folder.path());
        let training = &app.state::<Library>().training.0;
        let kind = RushKindDto::FiveMinutes;
        // The last task of a new player is a rush.
        let task = || {
            let plan = training.store.with(|store| store.plan(now())).unwrap();
            plan.tasks[2].clone()
        };
        begin(&app, kind);
        let id = TaskId(task().id);
        block_on(start_task(app.state(), id)).unwrap();
        // The run from before counts for nothing.
        assert!(block_on(open_rush(app.state())).unwrap().run.is_none());
        begin(&app, kind);
        block_on(stop_rush(app.state())).unwrap();
        assert!(!task().is_finished);
        play_run(&app, RushKindDto::Survival, 1);
        assert!(!task().is_finished);
        play_run(&app, kind, 1);
        assert!(task().is_finished);
        assert_eq!(task().result.solved, 1);
        // The next one is no part of it.
        play_run(&app, kind, 2);
        assert_eq!(task().result.solved, 1);
        assert_eq!(
            training
                .store
                .with(|store| store.best_rush(Kind::FiveMinutes))
                .unwrap(),
            Some(2)
        );
    }
}
