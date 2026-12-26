//! The plan of each day, and how far the player got with it (FR-TOD-01 to 06). `chesson_training::plan` chooses the tasks.

use std::time::Duration;

use chesson_training::{
    plan::{Planned, Reason, Settings, Situation, Task, ThemeCount},
    rush::Kind,
};
use rusqlite::{
    Connection, OptionalExtension, Transaction, TransactionBehavior, named_params, params,
};

use crate::{
    ANALYSIS, GameSummary, Side, Store, StoreError, names::MINE, puzzles::milliseconds,
    review_queue::NEWEST_FIRST,
};

/// What the player wants of their plan, in the settings.
const MINUTES: &str = "plan_minutes";
const TASKS: &str = "plan_tasks";
/// How far a plan goes back to a game that the player hasn't looked at. These are reviewed by themselves.
const NEWEST: u32 = 20;

/// The plan of a day.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The date of the day, `YYYY-MM-DD`. It begins at 4 in the morning.
    pub day: String,
    /// When the next day begins, in Unix time in milliseconds.
    pub ends_at: i64,
    /// How many minutes the player had for it.
    pub minutes: u32,
    /// The tasks, in their order.
    pub tasks: Vec<PlanTask>,
    /// Whether there are games, but none that is known to be the player's.
    pub is_player_unknown: bool,
    /// Whether the player can still take another task for one of them.
    pub can_replace: bool,
    /// On how many days all of the plan was done, this one included.
    pub days_done: u32,
}

/// A task of a plan, and how it went so far.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanTask {
    /// Its number, which no other task ever gets.
    pub id: i64,
    /// What there is to do. The game of a review can be gone once that is finished.
    pub task: Option<Task>,
    /// The game to review.
    pub game: Option<GameSummary>,
    /// How many puzzles there are. One for a game or a run.
    pub amount: u32,
    /// How many of them are done.
    pub done: u32,
    /// How long it takes, by estimate.
    pub minutes: u32,
    /// Whether it is finished.
    pub is_finished: bool,
    /// Why it was chosen.
    pub reason: Option<Reason>,
    /// What came of it so far.
    pub result: TaskResult,
}

impl PlanTask {
    /// Whether it can't be done, because what it is about is gone.
    fn is_lost(&self) -> bool {
        let is_there = match (&self.task, self.reason) {
            (Some(Task::Review(_)), _) => self.game.is_some(),
            (Some(Task::Mistakes), Some(Reason::Mistakes { of, .. })) => of > 0,
            (task, _) => task.is_some(),
        };
        !self.is_finished && !is_there
    }
}

/// What came of a task.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TaskResult {
    /// How many puzzles were solved, of a rush those of its last run.
    pub solved: u32,
    /// How long the player thought.
    pub duration: Duration,
    /// By how much their puzzle rating changed. `None` if nothing counted for it.
    pub rating_change: Option<f64>,
}

/// The row of a plan.
struct Row {
    minutes: u32,
    size: u32,
    /// Whether it had no game of the player to plan with, or was the first that had one.
    awaits_games: bool,
    /// The game to review.
    game: Option<i64>,
    is_replaced: bool,
    /// Whether the player has begun with a task.
    is_begun: bool,
}

impl Store {
    /// What the player wants of their plan.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn plan_settings(&self) -> Result<Settings, StoreError> {
        let number = |name| -> Result<Option<u32>, StoreError> {
            Ok(self.setting(name)?.and_then(|value| value.parse().ok()))
        };
        let chosen = number(MINUTES)?.zip(number(TASKS)?);
        Ok(chosen
            .and_then(|(minutes, tasks)| Settings::new(minutes, tasks))
            .unwrap_or_default())
    }

    /// Remembers what the player wants. A plan that they have begun with stays as it is that day.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn set_plan_settings(&mut self, settings: Settings) -> Result<(), StoreError> {
        self.set_setting(MINUTES, &settings.minutes().to_string())?;
        self.set_setting(TASKS, &settings.tasks().to_string())
    }

    /// The plan of the day to which `now` belongs, in Unix time in milliseconds. It is made at the first call of the day
    /// and stays the same, with two exceptions. Until the player begins with a task, it is made again if they want
    /// another one, or if their first games come. These come in any order and take a while, so the plan of that day follows
    /// the newest one. And a task that can't be done any more, because its game is gone, makes room for another.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn plan(&mut self, now: i64) -> Result<Plan, StoreError> {
        let day = day_of(&self.conn, now)?;
        let settings = self.plan_settings()?;
        let is_outdated = match self.plan_row(&day)? {
            None => true,
            Some(row) if row.is_begun || row.is_replaced => false,
            Some(row) => {
                (row.minutes, row.size) != (settings.minutes(), settings.tasks())
                    || (row.awaits_games && self.newest_unseen_game()? != row.game)
            }
        };
        if is_outdated {
            let situation = self.situation()?;
            let tx = immediate(&mut self.conn)?;
            tx.execute("DELETE FROM plans WHERE day = ?1", [&day])?;
            tx.execute(
                "INSERT INTO plans (day, minutes, size, has_game) VALUES (?1, ?2, ?3, ?4)",
                params![
                    day,
                    settings.minutes(),
                    settings.tasks(),
                    situation.game.is_some()
                ],
            )?;
            for (place, planned) in (0..).zip(settings.plan(&situation)) {
                insert(&tx, &day, place, &planned)?;
            }
            tx.commit()?;
        }
        let mut plan = self.read_plan(day)?;
        let lost: Vec<usize> = (0..plan.tasks.len())
            .filter(|&place| plan.tasks[place].is_lost())
            .collect();
        if !lost.is_empty() {
            for place in lost {
                self.swap(&mut plan, place, false)?;
            }
            plan = self.read_plan(plan.day)?;
        }
        Ok(plan)
    }

    /// Takes another task for this one of today's plan, which the player can do once a day. Returns whether they could.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn replace_task(&mut self, id: i64, now: i64) -> Result<bool, StoreError> {
        let mut plan = self.plan(now)?;
        let place = plan
            .tasks
            .iter()
            .position(|task| task.id == id && !task.is_finished);
        match place {
            Some(place) if plan.can_replace => {
                self.swap(&mut plan, place, true)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Notes that the player begins with this task. Returns it, or `None` if it is finished or not there any more.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn start_task(&mut self, id: i64, now: i64) -> Result<Option<Task>, StoreError> {
        self.conn.execute(
            "UPDATE plan_tasks SET started_at = ?2 WHERE id = ?1 AND started_at IS NULL",
            [id, now],
        )?;
        let mut stmt = self.conn.prepare_cached(
            "SELECT kind, detail, game_id FROM plan_tasks WHERE id = ?1 AND finished_at IS NULL",
        )?;
        let task = stmt
            .query_row([id], |row| {
                Ok(task(&row.get::<_, String>(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()?;
        Ok(task.flatten())
    }

    /// Adds to the time that the player has spent on a review.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn add_task_time(&mut self, id: i64, duration: Duration) -> Result<(), StoreError> {
        self.conn.execute(
            "UPDATE plan_tasks SET duration_ms = duration_ms + ?2 WHERE id = ?1 AND finished_at IS NULL",
            [id, milliseconds(duration)],
        )?;
        Ok(())
    }

    /// Notes that a review or a run is done, and adds what the player spent on a review since the last time. A task with
    /// puzzles is finished by its last attempt.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn finish_task(&mut self, id: i64, duration: Duration, now: i64) -> Result<(), StoreError> {
        self.conn.execute(
            "UPDATE plan_tasks SET finished_at = ?2, duration_ms = duration_ms + ?3
             WHERE id = ?1 AND finished_at IS NULL AND kind IN ('review', 'rush')",
            params![id, now, milliseconds(duration)],
        )?;
        Ok(())
    }

    /// The newest finished game of the player that counts, by its id.
    ///
    /// # Errors
    /// Fails on database errors.
    pub fn newest_own_game(&self) -> Result<Option<i64>, StoreError> {
        Ok(self.newest_own_games(1)?.first().copied())
    }

    fn newest_own_games(&self, most: u32) -> Result<Vec<i64>, StoreError> {
        let own = self.own_name()?;
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT id FROM counted_games AS games
             WHERE source <> :analysis AND ply_count > 0 AND result <> '*'
                 AND (plain_name(white) IN ({MINE}) OR plain_name(black) IN ({MINE}))
             ORDER BY {NEWEST_FIRST} LIMIT :most"
        ))?;
        let games = stmt.query_map(
            named_params! { ":analysis": ANALYSIS, ":own": own, ":most": most },
            |row| row.get(0),
        )?;
        Ok(games.collect::<Result<_, _>>()?)
    }

    /// Whether there are games to review, but none that is known to be the player's.
    fn is_player_unknown(&self) -> Result<bool, StoreError> {
        let has_games: bool = self.conn.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM counted_games WHERE source <> ?1 AND ply_count > 0 AND result <> '*'
             )",
            [ANALYSIS],
            |row| row.get(0),
        )?;
        Ok(has_games && self.newest_own_game()?.is_none())
    }

    /// The newest game of the player that no plan has led them to.
    fn newest_unseen_game(&self) -> Result<Option<i64>, StoreError> {
        let mut is_seen = self.conn.prepare_cached(
            "SELECT 1 FROM plan_tasks WHERE game_id = ?1 AND finished_at IS NOT NULL",
        )?;
        for game in self.newest_own_games(NEWEST)? {
            if !is_seen.exists([game])? {
                return Ok(Some(game));
            }
        }
        Ok(None)
    }

    fn situation(&self) -> Result<Situation, StoreError> {
        let mistakes = self.own_mistakes()?;
        let themes = self.puzzle_themes()?.into_iter().map(|results| ThemeCount {
            theme: results.theme,
            attempts: results.attempts,
            solved: results.solved,
        });
        Ok(Situation {
            game: self.newest_unseen_game()?,
            mistakes: mistakes.puzzles - mistakes.solved,
            themes: themes.collect(),
        })
    }

    fn plan_row(&self, day: &str) -> Result<Option<Row>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT minutes, size,
                 NOT has_game OR NOT EXISTS (SELECT 1 FROM plans AS earlier WHERE earlier.day < plans.day AND earlier.has_game),
                 (SELECT game_id FROM plan_tasks WHERE day = plans.day AND kind = 'review'),
                 is_replaced,
                 EXISTS (SELECT 1 FROM plan_tasks WHERE day = plans.day AND started_at IS NOT NULL)
             FROM plans WHERE day = ?1",
        )?;
        let row = stmt.query_row([day], |row| {
            Ok(Row {
                minutes: row.get(0)?,
                size: row.get(1)?,
                awaits_games: row.get(2)?,
                game: row.get(3)?,
                is_replaced: row.get(4)?,
                is_begun: row.get(5)?,
            })
        });
        Ok(row.optional()?)
    }

    /// Reads the plan of a day that has one.
    fn read_plan(&self, day: String) -> Result<Plan, StoreError> {
        let row = self
            .plan_row(&day)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let ends_at = self.conn.query_row(
            "SELECT 1000 * unixepoch(?1, '+1 day', '+4 hours', 'utc')",
            [&day],
            |row| row.get(0),
        )?;
        let days_done = self.conn.query_row(
            "SELECT count(*) FROM plans WHERE NOT EXISTS (
                 SELECT 1 FROM plan_tasks WHERE day = plans.day AND finished_at IS NULL
             )",
            [],
            |row| row.get(0),
        )?;
        let tasks = self.read_tasks(&day)?;
        Ok(Plan {
            day,
            ends_at,
            minutes: row.minutes,
            tasks,
            is_player_unknown: self.is_player_unknown()?,
            can_replace: !row.is_replaced,
            days_done,
        })
    }

    fn read_tasks(&self, day: &str) -> Result<Vec<PlanTask>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kind, detail, game_id, amount, minutes, finished_at IS NOT NULL, duration_ms
             FROM plan_tasks WHERE day = ?1 ORDER BY place",
        )?;
        let rows = stmt.query_map([day], |row| {
            Ok((
                task(&row.get::<_, String>(1)?, row.get(2)?, row.get(3)?),
                PlanTask {
                    id: row.get(0)?,
                    task: None,
                    game: None,
                    amount: row.get(4)?,
                    done: 0,
                    minutes: row.get(5)?,
                    is_finished: row.get(6)?,
                    reason: None,
                    result: TaskResult {
                        duration: time(row.get(7)?),
                        ..TaskResult::default()
                    },
                },
            ))
        })?;
        rows.map(|row| {
            let (task, planned) = row?;
            self.with_progress(task, planned)
        })
        .collect()
    }

    /// Adds why the task was chosen, and how far the player got.
    fn with_progress(
        &self,
        task: Option<Task>,
        mut planned: PlanTask,
    ) -> Result<PlanTask, StoreError> {
        if let Some(Task::Review(game)) = task {
            planned.game = self.summary(game)?.filter(|game| !game.excluded);
        }
        planned.reason = match &task {
            None => None,
            Some(Task::Review(_)) => planned.game.as_ref().map(reason_to_review),
            Some(Task::Mistakes) => {
                let mistakes = self.own_mistakes()?;
                Some(Reason::Mistakes {
                    solved: mistakes.solved,
                    of: mistakes.puzzles,
                })
            }
            Some(Task::Puzzles) => Some(Reason::rating(self.puzzle_rating()?)),
            Some(Task::Theme(theme)) => {
                let (attempts, solved) = self.theme_results(theme)?;
                Some(Reason::theme(attempts, solved))
            }
            Some(Task::Rush(kind)) => Some(Reason::rush(self.best_rush(*kind)?)),
        };
        planned.done = match task {
            Some(Task::Mistakes | Task::Puzzles | Task::Theme(_)) => {
                let (attempts, result) = self.attempts_for(planned.id, false)?;
                planned.result = result;
                attempts.min(planned.amount)
            }
            Some(Task::Rush(_)) => {
                planned.result = self.attempts_for(planned.id, true)?.1;
                planned.is_finished.into()
            }
            _ => planned.is_finished.into(),
        };
        planned.task = task;
        Ok(planned)
    }

    /// How many attempts counted for a task, and what came of them. Only those of the last run, if `last_run`.
    fn attempts_for(&self, task: i64, last_run: bool) -> Result<(u32, TaskResult), StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT count(*), coalesce(sum(solved), 0), coalesce(sum(duration_ms), 0), sum(rating_change)
             FROM puzzle_attempts
             WHERE task = ?1 AND (NOT ?2 OR run = (SELECT max(run) FROM puzzle_attempts WHERE task = ?1))",
        )?;
        let found = stmt.query_row(params![task, last_run], |row| {
            Ok((
                row.get(0)?,
                TaskResult {
                    solved: row.get(1)?,
                    duration: time(row.get(2)?),
                    rating_change: row.get(3)?,
                },
            ))
        });
        Ok(found?)
    }

    /// How many attempts there were at puzzles with this theme, and how many solved them.
    fn theme_results(&self, theme: &str) -> Result<(u64, u64), StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT count(*), coalesce(sum(solved), 0) FROM puzzle_attempt_themes
             JOIN puzzle_attempts ON number = attempt WHERE theme = ?1",
        )?;
        Ok(stmt.query_row([theme], |row| {
            Ok((row.get::<_, u32>(0)?.into(), row.get::<_, u32>(1)?.into()))
        })?)
    }

    /// Puts another task in this place.
    fn swap(&mut self, plan: &mut Plan, place: usize, by_player: bool) -> Result<(), StoreError> {
        let settings = self.plan_settings()?;
        let settings = Settings::new(plan.minutes, settings.tasks()).unwrap_or(settings);
        let situation = self.situation()?;
        let planned: Vec<Planned> = plan
            .tasks
            .iter()
            .map(|old| Planned {
                task: old.task.clone().unwrap_or(Task::Review(0)),
                amount: old.amount,
                minutes: old.minutes,
            })
            .collect();
        let new = settings.replacement(&situation, &planned, place);
        let tx = immediate(&mut self.conn)?;
        // What the player did for it stays, but no longer counts for a task.
        tx.execute(
            "UPDATE puzzle_attempts SET task = NULL WHERE task = ?1",
            [plan.tasks[place].id],
        )?;
        tx.execute(
            "DELETE FROM plan_tasks WHERE id = ?1",
            [plan.tasks[place].id],
        )?;
        let id = insert(&tx, &plan.day, place, &new)?;
        if by_player {
            tx.execute(
                "UPDATE plans SET is_replaced = 1 WHERE day = ?1",
                [&plan.day],
            )?;
        }
        tx.commit()?;
        plan.tasks[place] = PlanTask {
            id,
            task: Some(new.task),
            amount: new.amount,
            minutes: new.minutes,
            ..plan.tasks[place].clone()
        };
        Ok(())
    }
}

/// How accurate the player was, or how long the game was as long as that isn't known.
fn reason_to_review(game: &GameSummary) -> Reason {
    let accuracy = match game.my_side {
        Some(Side::White) => game.accuracy.white,
        Some(Side::Black) => game.accuracy.black,
        None => None,
    };
    match accuracy {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an accuracy is between 0 and 100"
        )]
        Some(accuracy) => Reason::Accuracy(accuracy.round() as u32),
        None => Reason::Length(u32::try_from((game.ply_count + 1) / 2).unwrap_or(u32::MAX)),
    }
}

/// The task with these columns. `None` if its game is gone.
fn task(kind: &str, detail: Option<String>, game: Option<i64>) -> Option<Task> {
    match kind {
        "review" => game.map(Task::Review),
        "mistakes" => Some(Task::Mistakes),
        "theme" => detail.map(Task::Theme),
        "rush" => detail
            .and_then(|kind| Kind::from_name(&kind))
            .map(Task::Rush),
        _ => Some(Task::Puzzles),
    }
}

/// Changes are made at once or not at all. Immediate, because another connection may be writing.
pub(crate) fn immediate(conn: &mut Connection) -> rusqlite::Result<Transaction<'_>> {
    conn.transaction_with_behavior(TransactionBehavior::Immediate)
}

fn insert(
    tx: &Transaction<'_>,
    day: &str,
    place: usize,
    planned: &Planned,
) -> rusqlite::Result<i64> {
    let (kind, detail, game) = match &planned.task {
        Task::Review(game) => ("review", None, Some(*game)),
        Task::Mistakes => ("mistakes", None, None),
        Task::Puzzles => ("puzzles", None, None),
        Task::Theme(theme) => ("theme", Some(theme.as_str()), None),
        Task::Rush(kind) => ("rush", Some(kind.as_str()), None),
    };
    tx.query_row(
        "INSERT INTO plan_tasks (day, place, kind, detail, game_id, amount, minutes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         RETURNING id",
        params![
            day,
            i64::try_from(place).unwrap_or(i64::MAX),
            kind,
            detail,
            game,
            planned.amount,
            planned.minutes
        ],
        |row| row.get(0),
    )
}

fn time(milliseconds: i64) -> Duration {
    Duration::from_millis(milliseconds.try_into().unwrap_or(0))
}

/// The date of the training day at this time. SQLite knows the player's time zone.
fn day_of(conn: &Connection, now: i64) -> rusqlite::Result<String> {
    conn.prepare_cached("SELECT date(?1 / 1000, 'unixepoch', 'localtime', '-4 hours')")?
        .query_row([now], |row| row.get(0))
}

/// This task, if attempts still count for it.
pub(crate) fn open_task(tx: &Transaction<'_>, task: Option<i64>) -> rusqlite::Result<Option<i64>> {
    tx.prepare_cached("SELECT id FROM plan_tasks WHERE id = ?1 AND finished_at IS NULL")?
        .query_row([task], |row| row.get(0))
        .optional()
}

/// Finishes the task if this was its last puzzle.
pub(crate) fn count(tx: &Transaction<'_>, task: Option<i64>, now: i64) -> Result<(), StoreError> {
    tx.prepare_cached(
        "UPDATE plan_tasks SET finished_at = ?2
         WHERE id = ?1 AND finished_at IS NULL AND kind NOT IN ('review', 'rush')
             AND amount <= (SELECT count(*) FROM puzzle_attempts WHERE task = ?1)",
    )?
    .execute(params![task, now])?;
    Ok(())
}

/// A copy of the same game takes the place of this one.
pub(crate) fn replace_game(tx: &Transaction<'_>, game: i64, copy: i64) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE plan_tasks SET game_id = ?2 WHERE game_id = ?1",
        [game, copy],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
