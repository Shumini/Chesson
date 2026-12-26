//! The commands of the puzzles from the player's own mistakes (FR-TAC-05, UF-06).

use std::{sync::Arc, time::Duration};

use chesson_analysis::Kind;
use chesson_review::Lesson;
use chesson_store::{OwnMistake, PuzzleAttempt};
use chesson_training::{
    plan::Task,
    solving::{Solving, Stage},
};
use serde::Serialize;
use specta::Type;
use tauri::State;

use super::{Clock, Desk, Finished, PuzzleActionDto, PuzzleDto, PuzzleResultDto, apply, now};
use crate::{
    commands::{AppError, run_blocking},
    explanation::ExplanationDto,
    library::{GameDto, Library, no_such_game},
    review::LabelDto,
    watch::lock,
};

/// The mistake that the player is at.
#[derive(Default)]
pub(super) struct Mistakes(Option<Open>);

struct Open {
    number: u32,
    mistake: OwnMistake,
    game: GameDto,
    lesson: Lesson,
    solving: Solving,
    clock: Clock,
    /// How long the player thought, once the attempt is in the library.
    kept: Option<Duration>,
}

impl Mistakes {
    /// Makes room for another one, if this one is over.
    pub(super) fn put_away(&mut self) {
        self.0.take_if(|open| open.kept.is_some());
    }

    /// The puzzle, if the attempt counts already. Before that, nothing about the solution may get out.
    pub(super) fn finished(&self) -> Result<Finished, AppError> {
        let open = self.0.as_ref().filter(|open| open.kept.is_some());
        let open = open.ok_or_else(super::not_finished)?;
        let mut finished = Finished::new(&open.solving, None);
        // The player may have mated in another way than the engine would have.
        if open.lesson.line.starts_with(&finished.moves) {
            finished.moves.clone_from(&open.lesson.line);
        }
        Ok(finished)
    }
}

impl Desk {
    /// Puts the next mistake on the board, or nothing if there is none. If it fails, the last one stays.
    fn next_mistake(&self, mistakes: &mut Mistakes) -> Result<(), AppError> {
        let last = mistakes.0.as_ref();
        let last = last.map(|open| open.mistake.position.as_str());
        let found = self.store.with(|store| {
            let Some(mistake) = store.next_mistake(last)? else {
                return Ok(None);
            };
            let game = store.summary(mistake.game)?.zip(store.game(mistake.game)?);
            let review = store.shown_review(mistake.game)?;
            Ok(Some((mistake, game.zip(review))))
        })?;
        let Some((mistake, found)) = found else {
            mistakes.0 = None;
            return Ok(());
        };
        let ((summary, game), review) = found.ok_or_else(no_such_game)?;
        let lesson = Lesson::of(&game.pgn, &review.review, mistake.ply as usize)?;
        let lesson = lesson.ok_or_else(|| {
            AppError::Internal("This mistake has no better move. Please report it.".to_owned())
        })?;
        // The other side's move, and the one that the player missed.
        let solving = Solving::new(&lesson.start, &lesson.line[..2])?;
        let mut clock = Clock::default();
        clock.run();
        mistakes.0 = Some(Open {
            number: self.next_number(),
            mistake,
            game: summary.into(),
            lesson,
            solving,
            clock,
            kept: None,
        });
        Ok(())
    }

    /// The mistake as the player left it, or a first one. The time runs from now on.
    fn open_mistakes(&self) -> Result<MistakesDto, AppError> {
        let mut mistakes = lock(&self.mistakes);
        let is_there = match &mistakes.0 {
            // What was found stays to be read, also if the game is gone.
            Some(open) if open.kept.is_some() => true,
            Some(open) => self.store.with(|store| store.is_mistake(&open.mistake))?,
            None => false,
        };
        if !is_there {
            self.next_mistake(&mut mistakes)?;
        }
        if let Some(open) = &mut mistakes.0 {
            open.clock.run();
        }
        self.answer_mistakes(&mistakes)
    }

    fn leave_mistakes(&self) {
        if let Some(open) = &mut lock(&self.mistakes).0 {
            open.clock.stop();
        }
    }

    fn act_on_mistake(&self, action: &PuzzleActionDto) -> Result<MistakesDto, AppError> {
        let mut mistakes = lock(&self.mistakes);
        if let PuzzleActionDto::Next = action {
            mistakes.finished()?;
            self.next_mistake(&mut mistakes)?;
            return self.answer_mistakes(&mistakes);
        }
        let Some(open) = &mut mistakes.0 else {
            return Err(super::no_puzzle());
        };
        // As with rated puzzles, nothing changes until the library has the attempt.
        let mut solving = open.solving.clone();
        apply(&mut solving, action)?;
        if let (None, Some(solved)) = (open.kept, solving.result()) {
            let duration = open.clock.time();
            let attempt = PuzzleAttempt {
                puzzle: open.mistake.position.as_str(),
                solved,
                finished_at: now(),
                duration,
                task: self.task_of(|task| *task == Task::Mistakes),
            };
            let themes = open.lesson.themes();
            self.store
                .with(|store| store.keep_mistake_attempt(&attempt, &themes))?;
            open.kept = Some(duration);
        }
        open.solving = solving;
        self.answer_mistakes(&mistakes)
    }

    fn answer_mistakes(&self, mistakes: &Mistakes) -> Result<MistakesDto, AppError> {
        let counts = self.store.with(|store| store.own_mistakes())?;
        Ok(MistakesDto {
            reviewed: counts.reviewed,
            mine: counts.mine,
            puzzles: counts.puzzles,
            solved: counts.solved,
            mistake: mistakes.0.as_ref().map(Into::into),
        })
    }
}

/// The screen with the player's own mistakes.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MistakesDto {
    /// How many games are reviewed, those of others included.
    reviewed: u32,
    /// How many of them are the player's.
    mine: u32,
    /// How many puzzles there are in these, and how many of them the player solved the last time.
    puzzles: u32,
    solved: u32,
    /// The one on the board. `null` if there is none.
    mistake: Option<MistakeDto>,
}

/// A mistake of the player as a puzzle, with the game that it comes from.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MistakeDto {
    puzzle: PuzzleDto,
    game: GameDto,
    /// The half-move of the game that was wrong.
    ply: u32,
    /// What happened in the game. `null` until the puzzle is over, because it gives the solution away.
    lesson: Option<LessonDto>,
}

/// What the review says about the mistake. The moves are in SAN.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LessonDto {
    /// What the player played in the game, and what that was.
    played: String,
    label: LabelDto,
    /// The move that was the best instead.
    best: String,
    /// The other side's best answer to the mistake. `null` if the game was over then.
    answer: Option<String>,
    explanation: Option<ExplanationDto>,
}

impl From<&Open> for MistakeDto {
    fn from(open: &Open) -> Self {
        let result = open.solving.result().zip(open.kept);
        let result = result.map(|(solved, duration)| PuzzleResultDto {
            solved,
            change: None,
            seconds: super::seconds(duration),
            puzzle_rating: None,
            themes: open.lesson.themes(),
        });
        let is_over = matches!(open.solving.stage(), Stage::Solved | Stage::Shown);
        Self {
            puzzle: PuzzleDto::new(open.number, &open.solving, result),
            game: open.game.clone(),
            ply: open.mistake.ply,
            lesson: is_over.then(|| (&open.lesson).into()),
        }
    }
}

impl From<&Lesson> for LessonDto {
    fn from(lesson: &Lesson) -> Self {
        Self {
            played: lesson.played.clone(),
            label: Kind::Judged(lesson.label).into(),
            best: lesson.best.clone(),
            answer: lesson.answer.clone(),
            explanation: lesson.explanation.as_ref().map(Into::into),
        }
    }
}

/// The player's mistake as they left it, or a first one. Their time runs from now on.
#[tauri::command]
pub(crate) async fn open_mistakes(library: State<'_, Library>) -> Result<MistakesDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.open_mistakes()).await?
}

/// The player goes to another screen, so their time stands still.
#[tauri::command]
pub(crate) async fn leave_mistakes(library: State<'_, Library>) -> Result<(), AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.leave_mistakes()).await
}

/// Plays a move, helps, or goes on to the next mistake.
#[tauri::command]
pub(crate) async fn act_on_mistake(
    library: State<'_, Library>,
    action: PuzzleActionDto,
) -> Result<MistakesDto, AppError> {
    let desk = Arc::clone(&library.training.0);
    run_blocking(move || desk.act_on_mistake(&action)).await?
}
#[cfg(test)]
mod tests {
    use chesson_analysis::{Eval, Found, Line, insights, review};
    use chesson_core::GameTree;
    use chesson_net::Client;
    use chesson_secrets::Keychain;
    use chesson_store::{Inserted, MadeWith, NewGame};
    use tauri::{App, Manager, async_runtime::block_on, test::MockRuntime, test::mock_app};
    use tempfile::TempDir;

    use super::{
        super::{FinishedPuzzleDto, PuzzleStageDto},
        *,
    };

    /// The app with two reviewed games of Ann, who gave a knight for a pawn in both.
    fn start() -> (TempDir, App<MockRuntime>, [i64; 2]) {
        let folder = tempfile::tempdir().unwrap();
        let app = mock_app();
        app.manage(Library::for_test(
            folder.path(),
            Client::new(),
            Keychain::in_memory(),
        ));
        let store = app.state::<Library>().training.0.store.clone();
        store.with(|store| store.set_profile_name("Ann")).unwrap();
        // The last move before the mistake makes the positions differ.
        let games = [("01", "a6"), ("02", "h6")].map(|(day, before)| {
            let pgn = format!(
                "[White \"Ann\"]\n[Black \"Ben\"]\n[Date \"2026.12.{day}\"]\n\n
                 1. e4 e5 2. Nf3 Nc6 3. a3 {before} 4. Nxe5 Nxe5 *"
            );
            store.with(|store| Ok(add(store, &pgn))).unwrap()
        });
        (folder, app, games)
    }

    fn add(store: &mut chesson_store::Store, pgn: &str) -> i64 {
        let game = GameTree::from_pgn(pgn).unwrap().tree.to_game().unwrap().1;
        let line = |score, moves: &[&str]| Line {
            score: Eval::Cp(score),
            moves: moves.iter().map(|&mv| mv.to_owned()).collect(),
        };
        let found: Vec<Found> = (0..=game.moves.len())
            .map(|ply| {
                let next = game.moves.get(ply).map_or("d2d4", |next| &next.uci);
                let lines = match ply {
                    6 => vec![line(30, &["f1c4", "g8f6"]), line(-200, &["b1c3"])],
                    _ => vec![line(if ply < 7 { 30 } else { -400 }, &[next])],
                };
                Found::from_lines(lines).unwrap()
            })
            .collect();
        let review = review(&game, &found).unwrap();
        let new = NewGame {
            source: "pgn",
            pgn,
            parsed: &game,
        };
        let inserted = store.insert_games(&[new]).unwrap();
        let [Inserted::New(id)] = inserted[..] else {
            panic!("{inserted:?}");
        };
        let made_with = MadeWith {
            scoring_version: 1,
            engine: String::new(),
            search: chesson_store::Search::Quick { nodes: 1 },
            lines: 3,
            hash_mb: 1,
        };
        let insights = insights(&game, &review).unwrap();
        assert!(
            store
                .save_review(id, &made_with, &review, &insights)
                .unwrap()
        );
        id
    }

    fn open(app: &App<MockRuntime>) -> MistakesDto {
        block_on(open_mistakes(app.state())).unwrap()
    }

    fn act(app: &App<MockRuntime>, action: PuzzleActionDto) -> MistakesDto {
        block_on(act_on_mistake(app.state(), action)).unwrap()
    }

    fn play(app: &App<MockRuntime>, mv: &str) -> MistakesDto {
        let uci_or_san = mv.to_owned();
        act(app, PuzzleActionDto::Play { uci_or_san })
    }

    // Verifies: FR-TAC-05, FR-TAC-10, FR-TAC-12
    #[test]
    fn the_player_finds_the_move_that_they_missed() {
        let (_folder, app, games) = start();
        let first = open(&app);
        assert_eq!((first.reviewed, first.mine), (2, 2));
        assert_eq!((first.puzzles, first.solved), (2, 0));
        let mistake = first.mistake.unwrap();
        assert_eq!((mistake.game.id.0, mistake.ply), (games[1], 7));
        assert_eq!(mistake.puzzle.moves.len(), 1);
        assert_eq!(mistake.puzzle.moves[0].san, "h6");
        // Nothing gives the solution away.
        let library = app.state::<Library>();
        let which = FinishedPuzzleDto::Mistake;
        assert!(mistake.lesson.is_none() && mistake.puzzle.result.is_none());
        assert!(library.training.solution(which).is_err());
        assert!(block_on(act_on_mistake(app.state(), PuzzleActionDto::Next)).is_err());

        // It is there after a look at another screen.
        block_on(leave_mistakes(app.state())).unwrap();
        let same = open(&app).mistake.unwrap();
        assert_eq!(same.puzzle.number, mistake.puzzle.number);

        let solved = play(&app, "Bc4");
        assert_eq!((solved.puzzles, solved.solved), (2, 1));
        let mistake = solved.mistake.unwrap();
        let result = mistake.puzzle.result.unwrap();
        assert!(result.solved && result.change.is_none() && result.puzzle_rating.is_none());
        let lesson = mistake.lesson.unwrap();
        assert_eq!(
            (&*lesson.played, &*lesson.best, lesson.answer.as_deref()),
            ("Nxe5", "Bc4", Some("Nxe5"))
        );
        assert!(lesson.explanation.is_some());

        // Analyze gets the engine's whole line, and there is no game at Lichess.
        let (tree, at) = library.training.solution(which).unwrap();
        let line = tree.line_to(*tree.main_line().last().unwrap()).unwrap();
        assert_eq!(line, ["h7h6", "f1c4", "g8f6"]);
        assert_eq!(tree.get(at).unwrap().fen, mistake.puzzle.moves[0].fen);
        assert!(block_on(super::super::open_puzzle_game(app.state(), which)).is_err());

        let next = act(&app, PuzzleActionDto::Next).mistake.unwrap();
        assert_eq!(next.game.id.0, games[0]);
        assert_ne!(next.puzzle.number, mistake.puzzle.number);
    }

    // Verifies: FR-TAC-05, FR-TAC-12
    #[test]
    fn a_wrong_move_counts_once_and_gives_nothing_away() {
        let (_folder, app, _) = start();
        open(&app);
        let wrong = play(&app, "Nxe5").mistake.unwrap();
        assert!(matches!(wrong.puzzle.stage, PuzzleStageDto::Wrong { .. }));
        assert!(!wrong.puzzle.result.unwrap().solved && wrong.lesson.is_none());
        act(&app, PuzzleActionDto::Retry);
        let hinted = act(&app, PuzzleActionDto::Hint).mistake.unwrap();
        assert!(hinted.lesson.is_none());
        let found = play(&app, "f1c4");
        assert_eq!(found.solved, 0);
        let found = found.mistake.unwrap();
        assert!(!found.puzzle.result.unwrap().solved && found.lesson.is_some());

        // The other one is new, and then the one that was failed comes again.
        act(&app, PuzzleActionDto::Next);
        let shown = act(&app, PuzzleActionDto::ShowSolution);
        assert!(shown.mistake.unwrap().lesson.is_some());
        let again = act(&app, PuzzleActionDto::Next).mistake.unwrap();
        assert_eq!(again.puzzle.moves[0].san, "h6");
        assert_eq!(play(&app, "Bc4").solved, 1);
    }

    // Verifies: FR-TAC-05
    #[test]
    fn a_game_that_goes_takes_its_puzzle_along() {
        let (_folder, app, games) = start();
        let delete = |game| {
            let store = &app.state::<Library>().training.0.store;
            store.with(|store| store.delete_game(game)).unwrap();
        };
        assert_eq!(open(&app).mistake.unwrap().game.id.0, games[1]);
        delete(games[1]);
        assert_eq!(open(&app).mistake.unwrap().game.id.0, games[0]);
        // One that is over stays until the player goes on.
        play(&app, "Bc4");
        delete(games[0]);
        assert!(open(&app).mistake.unwrap().lesson.is_some());
        let none = act(&app, PuzzleActionDto::Next);
        assert!(none.mistake.is_none());
        assert_eq!((none.reviewed, none.puzzles), (0, 0));
        assert!(block_on(act_on_mistake(app.state(), PuzzleActionDto::Hint)).is_err());
    }
}
