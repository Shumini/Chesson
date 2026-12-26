use super::*;
use crate::{PuzzleAttempt, RatedPuzzle, mistakes::tests::reviewed_game};

/// A time of the computer's own time zone, in Unix time in milliseconds.
fn at(store: &Store, time: &str) -> i64 {
    store
        .conn
        .query_row("SELECT 1000 * unixepoch(?1, 'utc')", [time], |row| {
            row.get(0)
        })
        .unwrap()
}

/// A library of Ann, and a morning.
fn start() -> (Store, i64) {
    let mut store = Store::open_in_memory().unwrap();
    store.set_profile_name("Ann").unwrap();
    let now = at(&store, "2026-12-26 09:00");
    (store, now)
}

/// Adds a game that Ann played as White and lost, with puzzles at these half-moves.
fn game(store: &mut Store, day: u32, puzzles: &[(usize, &str)]) -> i64 {
    let pgn = format!(
        "[White \"Ann\"]\n[Black \"Ben\"]\n[Date \"2026.12.{day:02}\"]\n[Result \"0-1\"]\n\n1. e4 e5 2. Nf3 Nc6 3. a3 0-1"
    );
    reviewed_game(store, &pgn, puzzles)
}

fn tasks(plan: &Plan) -> Vec<Task> {
    let tasks = plan.tasks.iter().map(|task| task.task.clone().unwrap());
    tasks.collect()
}

/// Solves or misses a rated puzzle for this task.
fn solve(store: &mut Store, task: i64, solved: bool, now: i64) -> f64 {
    let attempt = PuzzleAttempt {
        puzzle: RatedPuzzle {
            id: "a",
            rating: 1500.0,
            deviation: 80.0,
            themes: &["fork".to_owned()],
        },
        solved,
        finished_at: now,
        duration: Duration::from_secs(20),
        task: Some(task),
    };
    store.rate_puzzle(&attempt).unwrap().change
}

const FORK: &str = "fork";

// Verifies: FR-TOD-03, FR-TOD-01
#[test]
fn a_new_player_gets_puzzles_until_the_first_game_comes() {
    let (mut store, now) = start();
    let plan = store.plan(now).unwrap();
    assert_eq!(
        tasks(&plan),
        [
            Task::Puzzles,
            Task::Theme(FORK.to_owned()),
            Task::Rush(Kind::FiveMinutes)
        ]
    );
    assert_eq!(
        (plan.minutes, plan.is_player_unknown, plan.days_done),
        (30, false, 0)
    );
    // The same again, until there is a game.
    assert_eq!(store.plan(now).unwrap(), plan);
    let game = game(&mut store, 1, &[(1, "a"), (3, "b")]);
    let plan = store.plan(now).unwrap();
    assert_eq!(
        tasks(&plan),
        [Task::Review(game), Task::Mistakes, Task::Puzzles]
    );
    assert_eq!(plan.tasks[0].game.as_ref().unwrap().id, game);
}

// Verifies: FR-TOD-03, FR-TOD-04
#[test]
fn the_first_plan_with_games_follows_the_newest_one() {
    let (mut store, now) = start();
    let old = game(&mut store, 1, &[]);
    let first = |store: &mut Store, now| store.plan(now).unwrap().tasks[0].task.clone();
    assert_eq!(first(&mut store, now), Some(Task::Review(old)));
    let new = game(&mut store, 3, &[]);
    assert_eq!(first(&mut store, now), Some(Task::Review(new)));
    game(&mut store, 2, &[]);
    assert_eq!(first(&mut store, now), Some(Task::Review(new)));

    // From the next day on, a plan stays as it is when another game comes.
    let next = store.plan(now).unwrap().ends_at;
    assert_eq!(first(&mut store, next), Some(Task::Review(new)));
    game(&mut store, 4, &[]);
    assert_eq!(first(&mut store, next), Some(Task::Review(new)));
}

// Verifies: FR-TOD-03
#[test]
fn games_of_nobody_known_ask_for_the_name() {
    let mut store = Store::open_in_memory().unwrap();
    let now = at(&store, "2026-12-26 09:00");
    assert!(!store.plan(now).unwrap().is_player_unknown);
    game(&mut store, 1, &[]);
    let plan = store.plan(now).unwrap();
    assert!(plan.is_player_unknown);
    assert_eq!(plan.tasks[0].task, Some(Task::Puzzles));
    store.set_profile_name("Ann").unwrap();
    let plan = store.plan(now).unwrap();
    assert!(!plan.is_player_unknown);
    assert!(matches!(plan.tasks[0].task, Some(Task::Review(_))));
}

// Verifies: FR-TOD-04
#[test]
fn a_plan_that_was_begun_stays_all_day() {
    let (mut store, now) = start();
    let plan = store.plan(now).unwrap();
    let first = plan.tasks[0].id;
    assert_eq!(store.start_task(first, now).unwrap(), Some(Task::Puzzles));
    game(&mut store, 1, &[]);
    store
        .set_plan_settings(Settings::new(15, 2).unwrap())
        .unwrap();
    assert_eq!(store.plan(now).unwrap(), plan);

    // A day begins at 4 in the morning.
    let late = at(&store, "2026-12-27 03:59:59");
    assert_eq!(plan.ends_at, late + 1000);
    assert_eq!(store.plan(late).unwrap(), plan);
    let next = store.plan(plan.ends_at).unwrap();
    assert_eq!((next.day.as_str(), next.minutes), ("2026-12-27", 15));
    assert_eq!(next.tasks.len(), 2);
    assert!(matches!(next.tasks[0].task, Some(Task::Review(_))));
}

// Verifies: FR-TOD-04
#[test]
fn the_plan_is_the_same_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("library.sqlite");
    let mut store = Store::open(&path).unwrap();
    let now = at(&store, "2026-12-26 09:00");
    let plan = store.plan(now).unwrap();
    drop(store);
    assert_eq!(Store::open(&path).unwrap().plan(now).unwrap(), plan);
}

// Verifies: FR-TOD-01
#[test]
fn other_settings_make_another_plan_at_once() {
    let (mut store, now) = start();
    assert_eq!(store.plan_settings().unwrap(), Settings::default());
    store.plan(now).unwrap();
    let settings = Settings::new(45, 4).unwrap();
    store.set_plan_settings(settings).unwrap();
    assert_eq!(store.plan_settings().unwrap(), settings);
    let plan = store.plan(now).unwrap();
    assert_eq!((plan.minutes, plan.tasks.len()), (45, 4));
    // Whatever is there by accident is no setting.
    store.set_setting(MINUTES, "7").unwrap();
    assert_eq!(store.plan_settings().unwrap(), Settings::default());
}

// Verifies: FR-TOD-05
#[test]
fn a_task_is_finished_with_its_last_puzzle() {
    let (mut store, now) = start();
    let id = store.plan(now).unwrap().tasks[0].id;
    let amount = store.plan(now).unwrap().tasks[0].amount;
    let mut change = 0.0;
    for i in 1..=amount {
        change += solve(&mut store, id, i > 1, now);
        let task = store.plan(now).unwrap().tasks.remove(0);
        assert_eq!((task.done, task.is_finished), (i, i == amount));
        assert_eq!(task.result.solved, i - 1);
        assert_eq!(task.result.duration, Duration::from_secs(20) * i);
        assert!((task.result.rating_change.unwrap() - change).abs() < 1e-9);
    }
    // Another one is no part of it.
    solve(&mut store, id, true, now);
    let task = store.plan(now).unwrap().tasks.remove(0);
    assert_eq!((task.done, task.result.solved), (amount, amount - 1));
    assert_eq!(store.start_task(id, now).unwrap(), None);
}

// Verifies: FR-TOD-05, FR-TOD-06
#[test]
fn a_day_is_done_with_its_last_task() {
    let (mut store, now) = start();
    let game = game(&mut store, 1, &[(3, "a")]);
    let plan = store.plan(now).unwrap();
    let [review, mistakes, puzzles] = [0, 1, 2].map(|place| plan.tasks[place].clone());
    assert_eq!((mistakes.amount, puzzles.amount), (1, 19));

    // Only the player says when they are done with a game.
    store.start_task(review.id, now).unwrap();
    for _ in 0..2 {
        store
            .add_task_time(review.id, Duration::from_secs(90))
            .unwrap();
    }
    store.finish_task(review.id, Duration::ZERO, now).unwrap();
    store
        .add_task_time(review.id, Duration::from_secs(90))
        .unwrap();
    // The others end with their puzzles.
    store.finish_task(puzzles.id, Duration::ZERO, now).unwrap();
    store
        .keep_mistake_attempt(
            &PuzzleAttempt {
                puzzle: "a",
                solved: true,
                finished_at: now,
                duration: Duration::from_secs(5),
                task: Some(mistakes.id),
            },
            &[],
        )
        .unwrap();
    let plan = store.plan(now).unwrap();
    let finished: Vec<_> = plan.tasks.iter().map(|task| task.is_finished).collect();
    assert_eq!(finished, [true, true, false]);
    assert_eq!(plan.tasks[0].result.duration, Duration::from_mins(3));
    assert_eq!(plan.tasks[1].result.solved, 1);
    assert_eq!(plan.tasks[1].result.rating_change, None);
    assert_eq!(plan.days_done, 0);

    for _ in 0..puzzles.amount {
        solve(&mut store, puzzles.id, true, now);
    }
    assert_eq!(store.plan(now).unwrap().days_done, 1);
    // What is finished stays so, also without its game.
    store.delete_game(game).unwrap();
    let plan = store.plan(now).unwrap();
    assert_eq!(plan.tasks[0].game, None);
    assert_eq!(plan.days_done, 1);
    let tomorrow = store.plan(plan.ends_at).unwrap();
    assert_eq!(tomorrow.days_done, 1);
}

// Verifies: FR-TOD-05
#[test]
fn a_rush_counts_with_its_last_run() {
    let (mut store, now) = start();
    let id = store.plan(now).unwrap().tasks[2].id;
    let mut run = |solved: &[bool]| {
        let mut run = None;
        for &solved in solved {
            let attempt = PuzzleAttempt {
                puzzle: RatedPuzzle {
                    id: "a",
                    rating: 600.0,
                    deviation: 80.0,
                    themes: &[],
                },
                solved,
                finished_at: now,
                duration: Duration::from_secs(1),
                task: Some(id),
            };
            let kind = Kind::FiveMinutes;
            run = Some(store.keep_rush_attempt(kind, run, &attempt).unwrap());
        }
    };
    run(&[true, true, true]);
    run(&[true, false]);
    let task = store.plan(now).unwrap().tasks.remove(2);
    assert_eq!((task.done, task.is_finished), (0, false));
    assert_eq!(task.reason, Some(Reason::BestRush(3)));
    store.finish_task(id, Duration::ZERO, now).unwrap();
    let task = store.plan(now).unwrap().tasks.remove(2);
    assert_eq!((task.done, task.is_finished), (1, true));
    let result = TaskResult {
        solved: 1,
        duration: Duration::from_secs(2),
        rating_change: None,
    };
    assert_eq!(task.result, result);
}

// Verifies: FR-TOD-02
#[test]
fn every_task_has_a_reason_with_a_number() {
    let (mut store, now) = start();
    store
        .set_plan_settings(Settings::new(45, 5).unwrap())
        .unwrap();
    let game = game(&mut store, 1, &[(1, "a"), (3, "b")]);
    let reasons = |store: &mut Store| {
        let tasks = store.plan(now).unwrap().tasks;
        let reasons = tasks.iter().map(|task| task.reason.unwrap());
        reasons.collect::<Vec<_>>()
    };
    assert_eq!(
        reasons(&mut store),
        [
            Reason::Length(3),
            Reason::Mistakes { solved: 0, of: 2 },
            Reason::Rating(1500),
            Reason::ThemeTried(0),
            Reason::FirstRush(600),
        ]
    );
    // The numbers are those of now.
    store
        .conn
        .execute(
            "UPDATE reviews SET white_accuracy = 71.6, black_accuracy = 90 WHERE game_id = ?1",
            [game],
        )
        .unwrap();
    let plan = store.plan(now).unwrap();
    for i in 0..10 {
        solve(&mut store, plan.tasks[3].id, i % 2 == 0, now);
    }
    let after = reasons(&mut store);
    assert_eq!(after[0], Reason::Accuracy(72));
    assert_ne!(after[2], Reason::Rating(1500));
    assert_eq!(
        after[3],
        Reason::ThemeShare {
            percent: 50,
            attempts: 10
        }
    );
}

// Verifies: FR-TOD-04
#[test]
fn the_player_can_replace_one_task_a_day() {
    let (mut store, now) = start();
    let plan = store.plan(now).unwrap();
    assert!(plan.can_replace);
    let old = plan.tasks[0].id;
    // An attempt stays, but not for the new task.
    solve(&mut store, old, true, now);
    assert!(store.replace_task(old, now).unwrap());
    let after = store.plan(now).unwrap();
    assert_eq!(
        after.tasks[0].task,
        Some(Task::Theme("hangingPiece".to_owned()))
    );
    assert_eq!((after.tasks[0].done, after.can_replace), (0, false));
    assert_eq!(tasks(&after)[1..], tasks(&plan)[1..]);
    assert_eq!(store.puzzle_history(2).unwrap().attempts, 1);
    assert!(!store.replace_task(after.tasks[1].id, now).unwrap());
    // The old one is gone for good.
    assert_eq!(store.start_task(old, now).unwrap(), None);

    // It stays, also if a game comes now. Tomorrow the player can do it again.
    game(&mut store, 1, &[]);
    assert_eq!(store.plan(now).unwrap(), after);
    let tomorrow = store.plan(after.ends_at).unwrap();
    assert!(tomorrow.can_replace);
    assert!(
        !store
            .replace_task(after.tasks[1].id, after.ends_at)
            .unwrap()
    );
}

// Verifies: FR-TOD-04
#[test]
fn what_is_done_is_not_replaced() {
    let (mut store, now) = start();
    game(&mut store, 1, &[]);
    let review = store.plan(now).unwrap().tasks[0].id;
    store.start_task(review, now).unwrap();
    store.finish_task(review, Duration::ZERO, now).unwrap();
    assert!(!store.replace_task(review, now).unwrap());
    assert!(store.plan(now).unwrap().can_replace);
}

// Verifies: FR-TOD-04
#[test]
fn a_task_whose_game_is_gone_makes_room() {
    for leave_out in [false, true] {
        let (mut store, now) = start();
        let game = game(&mut store, 1, &[(3, "a")]);
        let plan = store.plan(now).unwrap();
        store.start_task(plan.tasks[0].id, now).unwrap();
        if leave_out {
            store.exclude_game(game, true).unwrap();
        } else {
            store.delete_game(game).unwrap();
        }
        let after = store.plan(now).unwrap();
        // The game took its mistakes along.
        assert_eq!(
            tasks(&after),
            [
                Task::Theme(FORK.to_owned()),
                Task::Rush(Kind::FiveMinutes),
                Task::Puzzles
            ]
        );
        assert!(after.can_replace);
        assert_eq!(after.tasks[2], plan.tasks[2]);
        assert_eq!(store.plan(now).unwrap(), after);
    }
}

// Verifies: FR-TOD-03
#[test]
fn each_game_is_in_one_plan_and_the_newest_comes_first() {
    let (mut store, now) = start();
    let old = game(&mut store, 1, &[]);
    let new = game(&mut store, 5, &[]);
    // Neither a game of others nor one that goes on.
    for pgn in [
        "[White \"Cid\"]\n[Black \"Dan\"]\n[Date \"2026.12.20\"]\n[Result \"1-0\"]\n\n1. e4 e5 1-0",
        "[White \"Ann\"]\n[Black \"Dan\"]\n[Date \"2026.12.20\"]\n\n1. e4 e5 *",
    ] {
        reviewed_game(&mut store, pgn, &[]);
    }
    assert_eq!(store.newest_own_game().unwrap(), Some(new));
    let plan = store.plan(now).unwrap();
    assert_eq!(plan.tasks[0].task, Some(Task::Review(new)));
    // Who doesn't look at it finds it again the next day.
    let next = store.plan(plan.ends_at).unwrap();
    assert_eq!(next.tasks[0].task, Some(Task::Review(new)));
    store
        .finish_task(next.tasks[0].id, Duration::ZERO, plan.ends_at)
        .unwrap();
    let next = store.plan(next.ends_at).unwrap();
    assert_eq!(next.tasks[0].task, Some(Task::Review(old)));
    store
        .finish_task(next.tasks[0].id, Duration::ZERO, next.ends_at)
        .unwrap();
    let next = store.plan(next.ends_at).unwrap();
    assert_eq!(next.tasks[0].task, Some(Task::Puzzles));
    assert_eq!(store.newest_own_game().unwrap(), Some(new));
}

// Verifies: FR-TOD-03
#[test]
fn the_copy_that_is_kept_takes_the_place_of_the_game() {
    let (mut store, now) = start();
    let kept = game(&mut store, 1, &[]);
    let copy = game(&mut store, 2, &[]);
    let review = store.plan(now).unwrap().tasks[0].id;
    store.start_task(review, now).unwrap();
    store.finish_task(review, Duration::ZERO, now).unwrap();
    let tx = store.conn.transaction().unwrap();
    Store::remove_copy(&tx, copy, kept).unwrap();
    tx.commit().unwrap();
    let plan = store.plan(now).unwrap();
    assert_eq!(plan.tasks[0].task, Some(Task::Review(kept)));
    // The player has seen it.
    let next = store.plan(plan.ends_at).unwrap();
    assert_eq!(next.tasks[0].task, Some(Task::Puzzles));
}
