//! Several engines that search many positions side by side, for the review of whole games.
//!
//! Positions come in runs. Each engine has one thread, forgets everything before each run, and stops after a fixed number
//! of nodes or at a fixed depth in each position. So a run gets the same answers on every computer, whichever engine
//! takes it and whatever came before (NFR-FUNC-04), and within it the engine gains from what it has just seen (ADR 0028).
//! Only a search for a fixed time finds more on a faster computer.

use std::{
    collections::VecDeque,
    ops::AddAssign,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use thiserror::Error;
use tokio::runtime::Runtime;
use tracing::{info, warn};

use crate::{
    Failure, Line,
    engine::{Engine, EngineError, Limit, Question},
    heat::Heat,
    program::Program,
    uci::{Bound, Info},
};

/// How long an engine without work is kept. It holds memory.
const KEPT_IDLE: Duration = Duration::from_secs(20);
/// How often somebody who waits for answers looks whether they still want them.
const LOOK: Duration = Duration::from_millis(50);
/// An engine that says nothing for this long, and then doesn't answer whether it is still there either, is stuck.
const SILENCE: Duration = Duration::from_secs(10);

/// How each position is searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    /// How many nodes in a first round, which goes through the run from its end to its start and gives no answers. The
    /// engine then knows what comes after each position when it searches for the answer. 0: no such round.
    pub warm_up: u64,
    /// How far to search for the answer.
    pub limit: Limit,
    /// How many of the best lines are wanted.
    pub lines: u32,
    /// The size of the hash table, in MB.
    pub hash_mb: u32,
}

/// Who goes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    /// Somebody looks at the screen and waits. The newest question goes first.
    Now,
    /// It can wait for everything that can't.
    Later,
}

/// Positions that one engine searches one after another, each with the number that its answer gets. It remembers what it
/// saw in those before, so the answers depend on the whole run and its order.
pub type Run = Vec<(usize, Question)>;

/// What an engine found in a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The best lines, best first, from the point of view of the side to move.
    pub lines: Vec<Line>,
    /// The engine's name and version.
    pub engine: String,
    /// What the search took.
    pub spent: Spent,
}

/// How much an engine did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Spent {
    /// How many nodes it searched.
    pub nodes: u64,
    /// For how long.
    pub time: Duration,
}

impl AddAssign for Spent {
    fn add_assign(&mut self, other: Self) {
        self.nodes += other.nodes;
        self.time += other.time;
    }
}

/// Why some positions have no answer.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PoolError {
    /// Whoever asked didn't want them any more.
    #[error("the search was cancelled")]
    Cancelled,
    /// An engine failed, and failed again before its run got any further.
    #[error("the engine failed: {failure:?}")]
    Failed {
        /// Why.
        failure: Failure,
        /// The last lines the engine wrote to its error output.
        last_words: Vec<String>,
    },
}

/// Something that searches positions: a [`Pool`], or what stands for one in a test.
pub trait Searcher: Send + Sync {
    /// Searches the positions of all of these runs and passes each answer on with the number it was asked with, in
    /// whatever order they come. Returns when all are there. Asks `is_cancelled` at least ten times a second.
    ///
    /// # Errors
    /// Fails if it is cancelled, or an engine fails twice before its run gets any further. The answers until then were passed on.
    fn search(
        &self,
        runs: Vec<Run>,
        recipe: Recipe,
        urgency: Urgency,
        is_cancelled: &dyn Fn() -> bool,
        on_answer: &mut dyn FnMut(usize, Answer),
    ) -> Result<(), PoolError>;

    /// While this is on, only one engine works on what can wait, and not half of them, because the live analysis needs
    /// the processor. The others stop after the position that they are at, and go on from there later.
    fn hold_back(&self, is_held_back: bool);

    /// How many engines work on this side by side, when nothing else is to do.
    fn engines(&self, urgency: Urgency) -> usize;
}

/// Engines that share their work. They start when there is some, and end when there has been none for a while, or when
/// this is dropped.
#[derive(Debug)]
pub struct Pool(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    program: Program,
    size: usize,
    /// How long an engine without work is kept.
    kept_idle: Duration,
    queue: Mutex<Queue>,
    changed: Condvar,
    /// While it is high, the background is held back too.
    heat: Option<Heat>,
}

#[derive(Debug, Default)]
struct Queue {
    now: VecDeque<Task>,
    later: VecDeque<Task>,
    /// How many threads there are, each with an engine.
    workers: usize,
    /// How many of them have nothing to do.
    idle: usize,
    /// How many of them work on something that could wait.
    busy_later: usize,
    /// How many of those are searching a position right now. The others wait until they may.
    searching_later: usize,
    /// Leave the computer to somebody else as far as possible.
    is_held_back: bool,
    is_closed: bool,
}

/// Lets an engine search one position. When it is dropped, the next one may.
struct Turn<'a> {
    shared: &'a Shared,
    urgency: Urgency,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if self.urgency == Urgency::Later {
            self.shared.queue().searching_later -= 1;
            self.shared.changed.notify_all();
        }
    }
}

/// One run to search.
#[derive(Debug)]
struct Task {
    run: Run,
    recipe: Recipe,
    reply: Sender<(usize, Result<Answer, PoolError>)>,
    is_unwanted: Arc<AtomicBool>,
}

impl Pool {
    /// A pool of at most `size` engines. None is started yet. If the computer gets hot, only one of them works on what can
    /// wait.
    pub fn new(program: Program, size: u32, heat: Option<Heat>) -> Self {
        Self(Arc::new(Shared {
            program,
            size: usize::try_from(size).unwrap_or(usize::MAX).max(1),
            kept_idle: KEPT_IDLE,
            queue: Mutex::default(),
            changed: Condvar::new(),
            heat,
        }))
    }
}

impl Searcher for Pool {
    fn hold_back(&self, is_held_back: bool) {
        self.0.queue().is_held_back = is_held_back;
        self.0.changed.notify_all();
    }

    fn engines(&self, urgency: Urgency) -> usize {
        self.0.most(urgency)
    }

    fn search(
        &self,
        runs: Vec<Run>,
        recipe: Recipe,
        urgency: Urgency,
        is_cancelled: &dyn Fn() -> bool,
        on_answer: &mut dyn FnMut(usize, Answer),
    ) -> Result<(), PoolError> {
        let (reply, answers) = channel();
        let is_unwanted = Arc::new(AtomicBool::new(false));
        let mut open = runs.iter().map(Vec::len).sum::<usize>();
        let tasks: VecDeque<Task> = runs
            .into_iter()
            .map(|run| Task {
                run,
                recipe,
                reply: reply.clone(),
                is_unwanted: Arc::clone(&is_unwanted),
            })
            .collect();
        drop(reply);
        self.0.add(tasks, urgency);
        let result = loop {
            if open == 0 {
                break Ok(());
            }
            if is_cancelled() {
                break Err(PoolError::Cancelled);
            }
            match answers.recv_timeout(LOOK) {
                Ok((index, Ok(answer))) => {
                    open -= 1;
                    on_answer(index, answer);
                }
                Ok((_, Err(error))) => break Err(error),
                Err(RecvTimeoutError::Timeout) => {}
                // No thread could be started, or one of them panicked.
                Err(RecvTimeoutError::Disconnected) => {
                    break Err(PoolError::Failed {
                        failure: Failure::NotStarted,
                        last_words: Vec::new(),
                    });
                }
            }
        };
        // What is left of it in the queue is thrown away by whoever finds it.
        is_unwanted.store(true, Ordering::Relaxed);
        result
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        let mut queue = self.0.queue();
        queue.is_closed = true;
        queue.now.clear();
        queue.later.clear();
        drop(queue);
        self.0.changed.notify_all();
    }
}

impl Shared {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many engines may work on this at the same time. Nobody waits for the background, so it leaves half of them out:
    /// the computer stays cooler, and has room for what the player does meanwhile (NFR-SAFE-01).
    fn most(&self, urgency: Urgency) -> usize {
        match urgency {
            Urgency::Now => self.size,
            Urgency::Later => (self.size / 2).max(1),
        }
    }

    /// How many of them may work in the background right now, if the live analysis doesn't need the processor.
    fn most_later_now(&self) -> usize {
        if self.heat.as_ref().is_some_and(Heat::is_high) {
            1
        } else {
            self.most(Urgency::Later)
        }
    }

    fn add(self: &Arc<Self>, mut tasks: VecDeque<Task>, urgency: Urgency) {
        let mut queue = self.queue();
        match urgency {
            Urgency::Now => {
                tasks.append(&mut queue.now);
                queue.now = tasks;
            }
            Urgency::Later => queue.later.append(&mut tasks),
        }
        let waiting = queue.now.len() + queue.later.len();
        let most = match urgency {
            // Where the background has the only engine, whoever is waited for gets another one. A run of the background can
            // take minutes.
            Urgency::Now => self.size.max(queue.busy_later + 1),
            Urgency::Later => self.most(Urgency::Later),
        };
        let missing = waiting
            .saturating_sub(queue.idle)
            .min(most.saturating_sub(queue.workers));
        for _ in 0..missing {
            let shared = Arc::clone(self);
            let started = thread::Builder::new()
                .name("review-engine".to_owned())
                .spawn(move || shared.work());
            match started {
                Ok(_) => queue.workers += 1,
                Err(error) => {
                    warn!("no thread for another engine: {error}");
                    break;
                }
            }
        }
        queue.give_up_without_workers();
        drop(queue);
        self.changed.notify_all();
    }

    /// One thread of the pool, with one engine.
    fn work(&self) {
        let mut engine = None;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let runtime = match runtime {
            Ok(runtime) => runtime,
            Err(error) => {
                warn!("no runtime for another engine: {error}");
                let mut queue = self.queue();
                queue.workers -= 1;
                queue.give_up_without_workers();
                return;
            }
        };
        while let Some((task, urgency)) = self.next() {
            self.work_on(&runtime, &mut engine, &task, urgency);
            if urgency == Urgency::Later {
                self.queue().busy_later -= 1;
                self.changed.notify_all();
            }
        }
        if let Some(Running { engine, .. }) = engine {
            let _ = runtime.block_on(engine.shutdown());
        }
    }

    /// Waits for something to do. `None` if there was nothing for a while, and the thread is to end.
    fn next(&self) -> Option<(Task, Urgency)> {
        let mut queue = self.queue();
        queue.idle += 1;
        let idle_since = Instant::now();
        loop {
            let task = queue.take(self.most_later_now());
            let left = self.kept_idle.saturating_sub(idle_since.elapsed());
            // Whoever adds tasks counts on the threads that wait. So none ends that may still get one of those that
            // wait, also not while it is held back. The background never needs more threads than `most` of them.
            let is_needed = !queue.later.is_empty() && queue.workers <= self.most(Urgency::Later);
            let is_over = left.is_zero() && !is_needed;
            if task.is_some() || is_over || queue.is_closed {
                queue.idle -= 1;
                queue.workers -= usize::from(task.is_none());
                return task;
            }
            let pause = if left.is_zero() { self.kept_idle } else { left };
            (queue, _) = self
                .changed
                .wait_timeout(queue, pause)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Waits until an engine may search its next position. `None` once nobody wants that any more.
    fn turn(&self, urgency: Urgency, is_unwanted: &AtomicBool) -> Option<Turn<'_>> {
        let mut queue = self.queue();
        loop {
            if is_unwanted.load(Ordering::Relaxed) {
                return None;
            }
            if urgency == Urgency::Now {
                break;
            }
            if queue.searching_later < queue.allowed(self.most_later_now()) {
                queue.searching_later += 1;
                break;
            }
            (queue, _) = self
                .changed
                .wait_timeout(queue, LOOK)
                .unwrap_or_else(PoisonError::into_inner);
        }
        drop(queue);
        Some(Turn {
            shared: self,
            urgency,
        })
    }

    /// Searches a run and sends each answer. Ends early if nobody wants them any more, or after an error, which it sends too.
    fn work_on(
        &self,
        runtime: &Runtime,
        engine: &mut Option<Running>,
        task: &Task,
        urgency: Urgency,
    ) {
        let Recipe { warm_up, limit, .. } = task.recipe;
        let warm_ups = task.run.iter().rev().filter(|_| warm_up > 0);
        let steps: Vec<_> = warm_ups
            .map(|asked| (asked, Limit::Nodes(warm_up), false))
            .chain(task.run.iter().map(|asked| (asked, limit, true)))
            .collect();
        let mut crashed_at = None;
        let mut sent = 0;
        loop {
            let mut failed = None;
            for (step, &((index, question), limit, is_answer)) in steps.iter().enumerate() {
                let Some(_turn) = self.turn(urgency, &task.is_unwanted) else {
                    return;
                };
                let recipe = Recipe {
                    limit,
                    ..task.recipe
                };
                let found = runtime.block_on(async {
                tokio::select! {
                    found = search(engine, &self.program, question, recipe, step == 0) => Some(found),
                    () = unwanted(&task.is_unwanted) => None,
                }
            });
                let Some(found) = found else {
                    // Without this, the engine would go on until the next search, which may never come.
                    if let Some(running) = engine
                        && runtime.block_on(running.engine.stop()).is_err()
                    {
                        *engine = None;
                    }
                    return;
                };
                match found {
                    // After a crash the run starts again, because the answers depend on what the engine remembers. Those that
                    // were sent before are not sent again.
                    Ok(answer) if is_answer && step >= sent => {
                        sent = step + 1;
                        // Whoever asked may have gone.
                        let _ = task.reply.send((*index, Ok(answer)));
                    }
                    Ok(_) => {}
                    Err(error) => {
                        failed = Some((step, *index, error));
                        break;
                    }
                }
            }
            let Some((step, index, error)) = failed else {
                return;
            };
            let last_words = runtime.block_on(async {
                let Some(mut running) = engine.take() else {
                    return Vec::new();
                };
                let last_words = running.engine.last_words().await;
                let _ = running.engine.shutdown().await;
                last_words
            });
            warn!("a review engine failed: {error}; it wrote: {last_words:?}");
            // Once is bad luck (NFR-REL-02), and a run that gets further than before may try again. Neither a missing program
            // nor an illegal position gets better.
            if crashed_at >= Some(step)
                || matches!(
                    error,
                    EngineError::Spawn(_) | EngineError::IllegalPosition(_)
                )
            {
                let failure = Failure::of(&error);
                let _ = task.reply.send((
                    index,
                    Err(PoolError::Failed {
                        failure,
                        last_words,
                    }),
                ));
                return;
            }
            crashed_at = Some(step);
        }
    }
}

impl Queue {
    /// Without a thread nobody will ever look at the tasks. When they go, whoever waits is told so.
    fn give_up_without_workers(&mut self) {
        if self.workers == 0 {
            self.now.clear();
            self.later.clear();
        }
    }

    /// The next task. `most_later` engines may work on what can wait while none is held back.
    fn take(&mut self, most_later: usize) -> Option<(Task, Urgency)> {
        let is_wanted = |task: &Task| !task.is_unwanted.load(Ordering::Relaxed);
        self.now.retain(is_wanted);
        self.later.retain(is_wanted);
        if let Some(task) = self.now.pop_front() {
            return Some((task, Urgency::Now));
        }
        if self.busy_later >= self.allowed(most_later) {
            return None;
        }
        let task = self.later.pop_front()?;
        self.busy_later += 1;
        Some((task, Urgency::Later))
    }

    /// How many engines may work on what can wait now, if it is `most_later` while none is held back.
    fn allowed(&self, most_later: usize) -> usize {
        if self.is_held_back { 1 } else { most_later }
    }
}

/// An engine with the options it was given.
struct Running {
    engine: Engine,
    /// The number of lines and the size of the hash table.
    options: Option<(u32, u32)>,
}

/// Ends when nobody wants the answer any more. One position can take a minute, and a cancel must not wait for it.
async fn unwanted(is_unwanted: &AtomicBool) {
    while !is_unwanted.load(Ordering::Relaxed) {
        tokio::time::sleep(LOOK).await;
    }
}

/// Searches one position. The engine forgets everything first if it `is_first` in its run.
async fn search(
    engine: &mut Option<Running>,
    program: &Program,
    question: &Question,
    recipe: Recipe,
    is_first: bool,
) -> Result<Answer, EngineError> {
    let running = match engine {
        Some(running) => running,
        none => {
            let mut engine = Engine::start(program).await?;
            engine.set_silence(SILENCE);
            info!("started {} for reviews", engine.info().name);
            none.insert(Running {
                engine,
                options: None,
            })
        }
    };
    let Running { engine, options } = running;
    let Recipe { lines, hash_mb, .. } = recipe;
    if *options != Some((lines, hash_mb)) {
        // Unknown until all of them are set, because a cancel can come in between.
        *options = None;
        for (name, value) in [("Threads", 1), ("Hash", hash_mb), ("MultiPV", lines)] {
            if engine.info().options.iter().any(|option| option == name) {
                engine.set_option(name, &value.to_string()).await?;
            }
        }
        *options = Some((lines, hash_mb));
    }
    if is_first {
        engine.new_game().await?;
    }
    let mut block = Block::expecting(recipe.lines, question)?;
    let mut spent = Spent::default();
    let result = engine
        .search(question, recipe.limit, |info| {
            block.add(info);
            spent.nodes = info.nodes.unwrap_or(spent.nodes);
            spent.time = info.time_ms.map_or(spent.time, Duration::from_millis);
        })
        .await?;
    let lines = block.complete.unwrap_or(result.lines);
    let lines = lines.into_iter().filter_map(|info| {
        Some(Line {
            score: info.score?,
            depth: info.depth.unwrap_or_default(),
            moves: info.pv,
        })
    });
    let answer = Answer {
        lines: lines.collect(),
        engine: engine.info().name.clone(),
        spent,
    };
    // An engine that ends its search without a line is as good as none. The game is not over here: that was checked.
    if answer.lines.is_empty() {
        return Err(EngineError::Closed);
    }
    Ok(answer)
}

/// The lines of one depth, which an engine writes one after another. Where the nodes run out in the middle of a depth, the
/// first lines are of that one and the rest of the one before, and a move can be in two of them. So the last depth that
/// has all its lines counts.
struct Block {
    expected: usize,
    current: Vec<Info>,
    complete: Option<Vec<Info>>,
}

impl Block {
    fn expecting(lines: u32, question: &Question) -> Result<Self, EngineError> {
        let lines = usize::try_from(lines).unwrap_or(usize::MAX);
        Ok(Self {
            expected: lines.min(question.standing()?.legal_moves),
            current: Vec::new(),
            complete: None,
        })
    }

    fn add(&mut self, info: &Info) {
        let rank = info.multipv.unwrap_or(1);
        if rank == 1 {
            self.current.clear();
        }
        let is_next = usize::try_from(rank).is_ok_and(|rank| rank == self.current.len() + 1);
        let is_same_depth = self
            .current
            .last()
            .is_none_or(|last| last.depth == info.depth);
        if info.bound != Bound::Exact || !is_next || !is_same_depth {
            return;
        }
        self.current.push(info.clone());
        if self.current.len() == self.expected {
            self.complete = Some(std::mem::take(&mut self.current));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_depth_with_all_its_lines_counts() {
        let start = Question::about("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let mut block = Block::expecting(2, &start).unwrap();
        let info = |depth, multipv, mv: &str, bound| Info {
            depth: Some(depth),
            multipv: Some(multipv),
            pv: vec![mv.to_owned()],
            score: Some(crate::Score::Cp(10)),
            bound,
            ..Info::default()
        };
        for (depth, rank, mv, bound) in [
            (1, 1, "a2a3", Bound::Exact),
            (1, 2, "b2b3", Bound::Exact),
            (2, 1, "e2e4", Bound::Exact),
            (2, 2, "d2d4", Bound::Lower),
            (2, 2, "d2d4", Bound::Exact),
            // The nodes run out here. The engine repeats the rest from before.
            (3, 1, "d2d4", Bound::Exact),
            (2, 2, "d2d4", Bound::Exact),
        ] {
            block.add(&info(depth, rank, mv, bound));
        }
        let first: Vec<String> = block
            .complete
            .unwrap()
            .iter()
            .map(|i| i.pv[0].clone())
            .collect();
        assert_eq!(first, ["e2e4", "d2d4"]);
    }

    fn a_task() -> Task {
        Task {
            run: vec![(7, Question::about("8/8/8/8/8/k7/8/K7 w - - 0 1"))],
            recipe: Recipe {
                warm_up: 0,
                limit: Limit::Nodes(1),
                lines: 1,
                hash_mb: 1,
            },
            reply: channel().0,
            is_unwanted: Arc::default(),
        }
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn the_background_leaves_half_of_the_engines_out() {
        for (size, most_later) in [(1, 1), (2, 1), (7, 3)] {
            let pool = Pool::new(Program::new("not-used"), size, None);
            assert_eq!(pool.0.most(Urgency::Later), most_later);
            assert_eq!(pool.0.most(Urgency::Now), pool.0.size);
        }

        let mut queue = Queue {
            later: (0..9).map(|_| a_task()).collect(),
            ..Queue::default()
        };
        let takes = |queue: &mut Queue| queue.take(3).map(|(_, urgency)| urgency);
        for _ in 0..3 {
            assert_eq!(takes(&mut queue), Some(Urgency::Later));
        }
        assert_eq!(takes(&mut queue), None);
        queue.now.push_back(a_task());
        assert_eq!(takes(&mut queue), Some(Urgency::Now));
        queue.busy_later = 1;
        queue.is_held_back = true;
        assert_eq!(takes(&mut queue), None);
        queue.is_held_back = false;
        assert_eq!(takes(&mut queue), Some(Urgency::Later));
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn engines_that_are_held_back_stop_after_their_position() {
        let pool = Pool::new(Program::new("not-used"), 4, None);
        let (wanted, unwanted) = (AtomicBool::new(false), AtomicBool::new(true));
        let turn = || pool.0.turn(Urgency::Later, &wanted);
        let searching = || pool.0.queue().searching_later;
        let both = (turn(), turn());
        assert_eq!(searching(), 2);
        pool.hold_back(true);
        drop(both);
        let one = turn();
        assert!(one.is_some());
        assert!(pool.0.turn(Urgency::Later, &unwanted).is_none());
        thread::scope(|scope| {
            let other = scope.spawn(|| turn().is_some());
            thread::sleep(Duration::from_millis(100));
            assert!(!other.is_finished());
            // What the player waits for doesn't wait.
            assert!(pool.0.turn(Urgency::Now, &wanted).is_some());
            pool.hold_back(false);
            assert!(other.join().unwrap());
        });
        assert_eq!(searching(), 1);
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn one_engine_works_in_the_background_of_a_hot_computer() {
        let heat = Heat::told_by(|| true).unwrap();
        let pool = Pool::new(Program::new("not-used"), 8, Some(heat.clone()));
        assert_eq!(pool.0.most_later_now(), 4);
        while !heat.is_high() {
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(pool.0.most_later_now(), 1);
        assert_eq!(pool.engines(Urgency::Now), 8, "the player waits for it");
    }

    #[test]
    fn a_thread_ends_only_when_there_is_nothing_left_to_do() {
        let shared = Arc::new(Shared {
            program: Program::new("not-used"),
            size: 4,
            kept_idle: Duration::from_millis(5),
            queue: Mutex::new(Queue {
                later: VecDeque::from([a_task()]),
                workers: 2,
                busy_later: 1,
                is_held_back: true,
                ..Queue::default()
            }),
            changed: Condvar::new(),
            heat: None,
        });
        let waiting = Arc::clone(&shared);
        let thread = thread::spawn(move || waiting.next().map(|(task, _)| task.run[0].0));
        // Held back for longer than a thread without work is kept.
        thread::sleep(Duration::from_millis(50));
        shared.queue().is_held_back = false;
        shared.changed.notify_all();
        assert_eq!(thread.join().unwrap(), Some(7));
        assert_eq!(shared.queue().workers, 2);

        assert!(shared.next().is_none());
        let queue = shared.queue();
        assert_eq!((queue.workers, queue.idle), (1, 0));
    }

    // Verifies: NFR-SAFE-01
    #[test]
    fn a_thread_that_the_background_has_no_use_for_ends_while_it_works() {
        let shared = Shared {
            program: Program::new("not-used"),
            size: 4,
            kept_idle: Duration::from_millis(50),
            // Four were needed for a game that the player opened, and two may work in the background.
            queue: Mutex::new(Queue {
                later: VecDeque::from([a_task()]),
                workers: 4,
                busy_later: 2,
                ..Queue::default()
            }),
            changed: Condvar::new(),
            heat: None,
        };
        thread::scope(|scope| {
            let ending = scope.spawn(|| shared.next().is_none());
            // The others end a run now and then, and wake it.
            while !ending.is_finished() {
                shared.changed.notify_all();
                thread::sleep(Duration::from_millis(5));
            }
            assert!(ending.join().unwrap());
        });
        assert_eq!(shared.queue().workers, 3);
    }
}
