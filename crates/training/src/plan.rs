//! The plan of a day: a few tasks that fit the time that the player has (FR-TOD-01 to 03, `docs/specs/today.md`).
//!
//! Before there is a report on the player's weaknesses, simple rules choose the tasks: the newest game, the player's own
//! mistakes, and puzzles at their strength.

use std::ops::RangeInclusive;

use crate::{rating::Rating, rush::Kind};

/// How many minutes a day the player can choose.
pub const BUDGETS: [u32; 3] = [15, 30, 45];
/// How many tasks a plan can have.
pub const SIZES: RangeInclusive<u32> = 2..=5;

/// How many puzzles a task has at least, if there are so many.
const FEWEST: u32 = 3;
/// From so many attempts on, the share of solved puzzles says something about a theme.
const TELLING: u64 = 10;
/// Where the player solves less than this share, in percent, they are weak.
const WEAK: u64 = 60;
/// The themes to practise, as Lichess names them: those that decide most games at club level first.
const THEMES: [&str; 12] = [
    "fork",
    "hangingPiece",
    "pin",
    "mateIn2",
    "endgame",
    "discoveredAttack",
    "skewer",
    "trappedPiece",
    "backRankMate",
    "deflection",
    "defensiveMove",
    "attraction",
];

/// What the player wants of their plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    minutes: u32,
    tasks: u32,
}

impl Default for Settings {
    /// Three tasks in half an hour.
    fn default() -> Self {
        Self {
            minutes: 30,
            tasks: 3,
        }
    }
}

impl Settings {
    /// `None` unless these are among [`BUDGETS`] and [`SIZES`].
    pub fn new(minutes: u32, tasks: u32) -> Option<Self> {
        (BUDGETS.contains(&minutes) && SIZES.contains(&tasks)).then_some(Self { minutes, tasks })
    }

    /// How many minutes the player has in a day.
    pub fn minutes(self) -> u32 {
        self.minutes
    }

    /// How many tasks they want.
    pub fn tasks(self) -> u32 {
        self.tasks
    }
}

/// What a plan is made from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Situation {
    /// The newest game of the player that they haven't looked at in a plan yet, by its id.
    pub game: Option<i64>,
    /// How many of the puzzles from their own mistakes they haven't solved.
    pub mistakes: u32,
    /// How they did at puzzles so far.
    pub themes: Vec<ThemeCount>,
}

/// How the player did at the puzzles with one theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeCount {
    /// The theme, as Lichess names it.
    pub theme: String,
    /// How many attempts there were.
    pub attempts: u64,
    /// How many of them solved the puzzle.
    pub solved: u64,
}

/// What there is to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    /// Go through the review of this game.
    Review(i64),
    /// Find the better moves in the player's own games.
    Mistakes,
    /// Solve puzzles near the player's rating.
    Puzzles,
    /// Solve those with this theme.
    Theme(String),
    /// Finish a run of this kind.
    Rush(Kind),
}

impl Task {
    /// Whether it needs a puzzle pack.
    pub fn needs_puzzles(&self) -> bool {
        match self {
            Self::Review(_) | Self::Mistakes => false,
            Self::Puzzles | Self::Theme(_) | Self::Rush(_) => true,
        }
    }

    /// Whether it can have as many puzzles as there is time for.
    fn fills(&self) -> bool {
        matches!(self, Self::Puzzles | Self::Theme(_))
    }
}

/// A task with its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// What there is to do.
    pub task: Task,
    /// How many puzzles. One for a game or a run.
    pub amount: u32,
    /// How long it takes, by estimate.
    pub minutes: u32,
}

impl Planned {
    /// One puzzle takes about a minute, with a look at its solution.
    fn puzzles(task: Task, amount: u32) -> Self {
        Self {
            task,
            amount,
            minutes: amount,
        }
    }
}

/// Why a task is in the plan, with the number behind it (FR-TOD-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// How accurate the player was in the game, in percent.
    Accuracy(u32),
    /// How many moves the game had. Its review isn't there yet.
    Length(u32),
    /// How many of the puzzles from the player's own mistakes they have solved.
    Mistakes {
        /// These,
        solved: u32,
        /// of so many.
        of: u32,
    },
    /// The player's puzzle rating.
    Rating(i32),
    /// The share of the puzzles with this theme that the player has solved.
    ThemeShare {
        /// In percent.
        percent: u32,
        /// Of so many attempts.
        attempts: u32,
    },
    /// How many puzzles with this theme they have tried. They are too few to say how well that goes.
    ThemeTried(u32),
    /// The most puzzles that they have solved in a run of this kind.
    BestRush(u32),
    /// They haven't had a run of this kind. The rating of its first puzzle.
    FirstRush(u32),
}

impl Reason {
    /// The one for puzzles near this rating.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "ratings stay between -10,000 and 10,000"
    )]
    pub fn rating(rating: Rating) -> Self {
        Self::Rating(rating.points().round() as i32)
    }

    /// The one for a theme with so many attempts, of which some solved the puzzle.
    pub fn theme(attempts: u64, solved: u64) -> Self {
        let number = |count: u64| u32::try_from(count).unwrap_or(u32::MAX);
        if attempts < TELLING {
            Self::ThemeTried(number(attempts))
        } else {
            Self::ThemeShare {
                percent: number(solved * 100 / attempts),
                attempts: number(attempts),
            }
        }
    }

    /// The one for a run, with the best score so far.
    pub fn rush(best: Option<u32>) -> Self {
        best.map_or(Self::FirstRush(crate::rush::FIRST_RATING), Self::BestRush)
    }
}

impl Situation {
    /// The themes to practise: first where the player is weak, the weakest first, then those with the fewest attempts.
    fn themes(&self) -> Vec<&'static str> {
        let count = |theme: &str| {
            let known = self.themes.iter().find(|count| count.theme == theme);
            known.map_or((0, 0), |count| (count.attempts, count.solved))
        };
        let mut themes = THEMES.to_vec();
        themes.sort_by_key(|theme| {
            let (attempts, solved) = count(theme);
            if attempts >= TELLING && solved * 100 < WEAK * attempts {
                // Finer than percent, because it only sorts.
                (0, solved * 10_000 / attempts)
            } else {
                (1, attempts)
            }
        });
        themes
    }

    /// Everything that a plan could have, what helps most first.
    fn choices(&self, settings: Settings) -> Vec<Task> {
        let mut themes = self
            .themes()
            .into_iter()
            .map(|theme| Task::Theme(theme.to_owned()));
        let mut choices = Vec::new();
        choices.extend(self.game.map(Task::Review));
        choices.extend((self.mistakes > 0).then_some(Task::Mistakes));
        choices.push(Task::Puzzles);
        choices.extend(themes.next());
        choices.push(Task::Rush(if settings.minutes < 30 {
            Kind::ThreeMinutes
        } else {
            Kind::FiveMinutes
        }));
        choices.extend(themes);
        choices
    }
}

impl Settings {
    /// The plan for a day.
    pub fn plan(self, situation: &Situation) -> Vec<Planned> {
        let mut tasks = situation.choices(self);
        tasks.truncate(self.tasks as usize);
        let fixed = |task: &Task| self.fixed(task).map_or(0, |planned| planned.minutes);
        let rest = |tasks: &[Task]| {
            self.minutes
                .saturating_sub(tasks.iter().map(fixed).sum::<u32>())
        };
        if !tasks.iter().any(Task::fills) && situation.mistakes < rest(&tasks) {
            // Nothing would fill the time.
            tasks.pop();
            tasks.push(Task::Puzzles);
        }
        let mut minutes = rest(&tasks);
        let mut open =
            u32::try_from(tasks.iter().filter(|task| fixed(task) == 0).count()).unwrap_or(0);
        let mut plan = Vec::new();
        for task in tasks {
            if let Some(planned) = self.fixed(&task) {
                plan.push(planned);
                continue;
            }
            let mut amount = minutes.div_ceil(open).max(FEWEST);
            if task == Task::Mistakes {
                // The others fill what is left.
                amount = amount.min(situation.mistakes);
            }
            minutes = minutes.saturating_sub(amount);
            open -= 1;
            plan.push(Planned::puzzles(task, amount));
        }
        plan
    }

    /// Another task for the one at `place` in this plan. The plan still fits the time.
    pub fn replacement(self, situation: &Situation, plan: &[Planned], place: usize) -> Planned {
        let old = plan.get(place).map_or(FEWEST, |planned| planned.minutes);
        let total: u32 = plan.iter().map(|planned| planned.minutes).sum();
        let sized = |task: Task| {
            self.fixed(&task).unwrap_or_else(|| {
                let most = if task == Task::Mistakes {
                    situation.mistakes
                } else {
                    u32::MAX
                };
                Planned::puzzles(task, old.max(FEWEST).min(most))
            })
        };
        let others = situation.choices(self).into_iter().filter(|task| {
            let is_same = |planned: &Planned| match (&planned.task, task) {
                (Task::Review(_), Task::Review(_)) | (Task::Rush(_), Task::Rush(_)) => true,
                (one, other) => one == other,
            };
            !plan.iter().any(is_same)
        });
        // There are more themes than tasks, and they are as long as the old task.
        others
            .map(sized)
            .find(|new| self.fits(total - old + new.minutes))
            .unwrap_or_else(|| Planned::puzzles(Task::Puzzles, old.max(FEWEST)))
    }

    /// Whether a plan of so many minutes is close enough to what the player wants.
    fn fits(self, minutes: u32) -> bool {
        minutes.abs_diff(self.minutes) * 5 <= self.minutes
    }

    /// The size of a task that doesn't stretch. `None` for the others.
    fn fixed(self, task: &Task) -> Option<Planned> {
        let minutes = match task {
            // A third of the time leaves enough for practice.
            Task::Review(_) => self.minutes / 3,
            Task::Rush(Kind::ThreeMinutes) => 3,
            Task::Rush(Kind::FiveMinutes | Kind::Survival) => 5,
            Task::Mistakes | Task::Puzzles | Task::Theme(_) => return None,
        };
        Some(Planned {
            task: task.clone(),
            amount: 1,
            minutes,
        })
    }
}

#[cfg(test)]
mod tests {
    use proptest::{
        collection::vec,
        option,
        prelude::{Strategy, any, prop_assert, prop_assert_eq, proptest},
        sample::select,
    };

    use super::*;

    fn settings(minutes: u32, tasks: u32) -> Settings {
        Settings::new(minutes, tasks).unwrap()
    }

    fn count(theme: &str, attempts: u64, solved: u64) -> ThemeCount {
        ThemeCount {
            theme: theme.to_owned(),
            attempts,
            solved,
        }
    }

    fn total(plan: &[Planned]) -> u32 {
        plan.iter().map(|planned| planned.minutes).sum()
    }

    fn sizes(plan: &[Planned]) -> Vec<(Task, u32, u32)> {
        plan.iter()
            .map(|planned| (planned.task.clone(), planned.amount, planned.minutes))
            .collect()
    }

    fn theme(name: &str) -> Task {
        Task::Theme(name.to_owned())
    }

    fn any_settings() -> impl Strategy<Value = Settings> {
        (select(BUDGETS.to_vec()), SIZES).prop_map(|(minutes, tasks)| settings(minutes, tasks))
    }

    fn any_situation() -> impl Strategy<Value = Situation> {
        let theme = (select(THEMES.to_vec()), 0_u64..40, 0_u64..=100).prop_map(
            |(theme, attempts, percent)| count(theme, attempts, attempts * percent / 100),
        );
        (option::of(any::<i64>()), 0_u32..60, vec(theme, 0..12)).prop_map(
            |(game, mistakes, themes)| Situation {
                game,
                mistakes,
                themes,
            },
        )
    }

    proptest! {
        // Verifies: FR-TOD-01
        #[test]
        fn a_plan_fits_the_time_and_has_as_many_tasks_as_wanted(
            settings in any_settings(),
            situation in any_situation(),
        ) {
            let plan = settings.plan(&situation);
            prop_assert_eq!(plan.len(), settings.tasks() as usize);
            let total = total(&plan);
            prop_assert!(settings.fits(total), "{total} minutes: {plan:?}");
            for (i, planned) in plan.iter().enumerate() {
                prop_assert!(planned.amount > 0);
                prop_assert!(plan[..i].iter().all(|other| other.task != planned.task));
                if planned.task == Task::Mistakes {
                    prop_assert!(planned.amount <= situation.mistakes);
                }
            }
        }

        // Verifies: FR-TOD-04
        #[test]
        fn a_replacement_is_something_else_and_fits_too(
            settings in any_settings(),
            situation in any_situation(),
            place in 0_usize..5,
        ) {
            let mut plan = settings.plan(&situation);
            let place = place % plan.len();
            let new = settings.replacement(&situation, &plan, place);
            prop_assert!(plan.iter().all(|old| old.task != new.task));
            plan[place] = new;
            let total = total(&plan);
            prop_assert!(settings.fits(total), "{total} minutes: {plan:?}");
        }
    }

    // Verifies: FR-TOD-01
    #[test]
    fn a_plan_is_within_a_fifth_of_the_time() {
        for (minutes, fits) in [(23, false), (24, true), (30, true), (36, true), (37, false)] {
            assert_eq!(Settings::default().fits(minutes), fits, "{minutes}");
        }
    }

    // Verifies: FR-TOD-01
    #[test]
    fn only_some_settings_can_be_chosen() {
        assert_eq!(Settings::default(), settings(30, 3));
        for (minutes, tasks) in [(20, 3), (0, 3), (30, 1), (30, 6)] {
            assert_eq!(Settings::new(minutes, tasks), None, "{minutes}, {tasks}");
        }
        let settings = settings(45, 5);
        assert_eq!((settings.minutes(), settings.tasks()), (45, 5));
    }

    // Verifies: FR-TOD-03
    #[test]
    fn without_games_there_are_only_puzzles() {
        let plan = Settings::default().plan(&Situation::default());
        assert_eq!(
            sizes(&plan),
            [
                (Task::Puzzles, 13, 13),
                (theme("fork"), 12, 12),
                (Task::Rush(Kind::FiveMinutes), 1, 5),
            ]
        );
        let short = settings(15, 5).plan(&Situation::default());
        assert_eq!(
            sizes(&short),
            [
                (Task::Puzzles, 3, 3),
                (theme("fork"), 3, 3),
                (Task::Rush(Kind::ThreeMinutes), 1, 3),
                (theme("hangingPiece"), 3, 3),
                (theme("pin"), 3, 3),
            ]
        );
    }

    // Verifies: FR-TOD-03
    #[test]
    fn the_newest_game_and_own_mistakes_come_first() {
        let mut situation = Situation {
            game: Some(7),
            ..Situation::default()
        };
        assert_eq!(
            sizes(&Settings::default().plan(&situation)),
            [
                (Task::Review(7), 1, 10),
                (Task::Puzzles, 10, 10),
                (theme("fork"), 10, 10),
            ]
        );
        situation.mistakes = 4;
        assert_eq!(
            sizes(&Settings::default().plan(&situation)),
            [
                (Task::Review(7), 1, 10),
                (Task::Mistakes, 4, 4),
                (Task::Puzzles, 16, 16),
            ]
        );
    }

    // Verifies: FR-TOD-01
    #[test]
    fn two_tasks_fill_the_time_too() {
        let two = settings(30, 2);
        let with = |mistakes| Situation {
            game: Some(7),
            mistakes,
            ..Situation::default()
        };
        let review = (Task::Review(7), 1, 10);
        assert_eq!(
            sizes(&two.plan(&with(19))),
            [review.clone(), (Task::Puzzles, 20, 20)]
        );
        assert_eq!(
            sizes(&two.plan(&with(20))),
            [review, (Task::Mistakes, 20, 20)]
        );
    }

    // Verifies: FR-TOD-01
    #[test]
    fn themes_come_where_the_player_is_weakest() {
        let first = |themes| {
            let situation = Situation {
                themes,
                ..Situation::default()
            };
            situation.themes()[..3].to_vec()
        };
        assert_eq!(first(vec![]), ["fork", "hangingPiece", "pin"]);
        // Few attempts say nothing, so these come by how few they are.
        assert_eq!(
            first(vec![count("fork", 9, 0), count("hangingPiece", 1, 0)]),
            ["pin", "mateIn2", "endgame"]
        );
        // From 60% on, a theme is not weak.
        assert_eq!(
            first(vec![
                count("fork", 10, 6),
                count("skewer", 100, 59),
                count("attraction", 10, 5),
            ]),
            ["attraction", "skewer", "hangingPiece"]
        );
        // It is the share that counts, not how many were solved.
        assert_eq!(
            first(vec![count("fork", 10, 5), count("pin", 25, 10)])[..2],
            ["pin", "fork"]
        );
        assert_eq!(
            first(vec![count("skewer", 1000, 503), count("pin", 1000, 502)])[..2],
            ["pin", "skewer"]
        );
    }

    // Verifies: FR-TOD-04
    #[test]
    fn a_task_is_replaced_by_the_next_best_that_fits() {
        let situation = Situation {
            game: Some(7),
            mistakes: 30,
            ..Situation::default()
        };
        let settings = Settings::default();
        let plan = settings.plan(&situation);
        // The game, mistakes and puzzles are in it. A run is too short.
        let new = settings.replacement(&situation, &plan, 0);
        assert_eq!(new, Planned::puzzles(theme("fork"), 10));

        let old = [
            Planned::puzzles(Task::Puzzles, 13),
            Planned::puzzles(theme("fork"), 12),
            Planned::puzzles(theme("pin"), 5),
        ];
        // Another run would fit here, and so does the game.
        assert_eq!(
            settings.replacement(&situation, &old, 2).task,
            Task::Review(7)
        );
        let without_game = Situation {
            game: None,
            mistakes: 0,
            ..situation
        };
        assert_eq!(
            settings.replacement(&without_game, &old, 2),
            Planned {
                task: Task::Rush(Kind::FiveMinutes),
                amount: 1,
                minutes: 5
            }
        );
    }

    // Verifies: FR-TOD-04
    #[test]
    fn own_mistakes_replace_a_task_only_if_there_are_enough() {
        let settings = Settings::default();
        let plan = settings.plan(&Situation::default());
        for (mistakes, task, amount) in [
            // The plan would end up at 23 minutes, which is too short.
            (6, theme("hangingPiece"), 13),
            (7, Task::Mistakes, 7),
            (40, Task::Mistakes, 13),
        ] {
            let situation = Situation {
                mistakes,
                ..Situation::default()
            };
            let new = settings.replacement(&situation, &plan, 0);
            assert_eq!(new, Planned::puzzles(task, amount), "{mistakes}");
        }
    }

    #[test]
    fn only_puzzles_from_a_pack_need_one() {
        for (task, needs) in [
            (Task::Review(1), false),
            (Task::Mistakes, false),
            (Task::Puzzles, true),
            (theme("pin"), true),
            (Task::Rush(Kind::Survival), true),
        ] {
            assert_eq!(task.needs_puzzles(), needs, "{task:?}");
        }
    }

    // Verifies: FR-TOD-02
    #[test]
    fn a_reason_has_the_number_that_says_most() {
        assert_eq!(Reason::theme(9, 3), Reason::ThemeTried(9));
        let share = |percent, attempts| Reason::ThemeShare { percent, attempts };
        assert_eq!(Reason::theme(10, 3), share(30, 10));
        assert_eq!(Reason::theme(30, 20), share(66, 30));
        let rating = Rating::new(1512.5, 80.0, 0.06).unwrap();
        assert_eq!(Reason::rating(rating), Reason::Rating(1513));
        assert_eq!(Reason::rush(None), Reason::FirstRush(600));
        assert_eq!(Reason::rush(Some(12)), Reason::BestRush(12));
    }
}
