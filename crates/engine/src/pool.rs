//! Several engines that search many positions side by side, for the review of whole games.
//!
//! Each engine has one thread, forgets everything before each position, and stops after a fixed number of nodes. So a
//! position gets the same answer on every computer, whichever engine takes it and whatever came before (NFR-FUNC-04).

use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Duration,
};

use thiserror::Error;
use tokio::runtime::Runtime;
use tracing::{info, warn};

use crate::{
    Failure, Line,
    engine::{Engine, EngineError, Limit, Question},
    program::Program,
    uci::{Bound, Info},
};

/// How long an engine without work is kept. It holds memory.
const KEPT_IDLE: Duration = Duration::from_secs(20);
/// How often somebody who waits for answers looks whether they still want them.
const LOOK: Duration = Duration::from_millis(50);
/// A position takes less than a second. An engine that says nothing for this long, twice, is stuck.
const SILENCE: Duration = Duration::from_secs(10);

/// How each position is searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    /// How many nodes.
    pub nodes: u64,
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

/// What an engine found in a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The best lines, best first, from the point of view of the side to move.
    pub lines: Vec<Line>,
    /// The engine's name and version.
    pub engine: String,
}

/// Why some positions have no answer.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PoolError {
    /// Whoever asked didn't want them any more.
    #[error("the search was cancelled")]
    Cancelled,
    /// An engine failed twice at the same position.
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
    /// Searches all of these positions and passes each answer on with the number it was asked with, in whatever order
    /// they come. Returns when all are there. Asks `is_cancelled` at least ten times a second.
    ///
    /// # Errors
    /// Fails if it is cancelled, or an engine fails twice at the same position. The answers until then were passed on.
    fn search(
        &self,
        questions: Vec<(usize, Question)>,
        recipe: Recipe,
        urgency: Urgency,
        is_cancelled: &dyn Fn() -> bool,
        on_answer: &mut dyn FnMut(usize, Answer),
    ) -> Result<(), PoolError>;

    /// While this is on, only one engine works on what can wait, because the live analysis needs the processor.
    fn hold_back(&self, is_held_back: bool);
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
    /// Leave the computer to somebody else as far as possible.
    is_held_back: bool,
    is_closed: bool,
}

/// One position to search.
#[derive(Debug)]
struct Task {
    index: usize,
    question: Question,
    recipe: Recipe,
    reply: Sender<(usize, Result<Answer, PoolError>)>,
    is_unwanted: Arc<AtomicBool>,
}

impl Pool {
    /// A pool of at most `size` engines. None is started yet.
    pub fn new(program: Program, size: u32) -> Self {
        Self(Arc::new(Shared {
            program,
            size: usize::try_from(size).unwrap_or(usize::MAX).max(1),
            kept_idle: KEPT_IDLE,
            queue: Mutex::default(),
            changed: Condvar::new(),
        }))
    }
}

impl Searcher for Pool {
    fn hold_back(&self, is_held_back: bool) {
        self.0.queue().is_held_back = is_held_back;
        self.0.changed.notify_all();
    }

    fn search(
        &self,
        questions: Vec<(usize, Question)>,
        recipe: Recipe,
        urgency: Urgency,
        is_cancelled: &dyn Fn() -> bool,
        on_answer: &mut dyn FnMut(usize, Answer),
    ) -> Result<(), PoolError> {
        let (reply, answers) = channel();
        let is_unwanted = Arc::new(AtomicBool::new(false));
        let tasks: VecDeque<Task> = questions
            .into_iter()
            .map(|(index, question)| Task {
                index,
                question,
                recipe,
                reply: reply.clone(),
                is_unwanted: Arc::clone(&is_unwanted),
            })
            .collect();
        drop(reply);
        let mut open = tasks.len();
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
        let missing = waiting
            .saturating_sub(queue.idle)
            .min(self.size.saturating_sub(queue.workers));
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
        if queue.workers == 0 {
            // Nobody will ever look at them. Whoever waits is told so.
            queue.now.clear();
            queue.later.clear();
        }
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
                self.queue().workers -= 1;
                return;
            }
        };
        while let Some((task, urgency)) = self.next() {
            let answer = answer(&runtime, &mut engine, &self.program, &task);
            if urgency == Urgency::Later {
                self.queue().busy_later -= 1;
                self.changed.notify_all();
            }
            // Whoever asked may have gone.
            let _ = task.reply.send((task.index, answer));
        }
        if let Some(Running { engine, .. }) = engine {
            let _ = runtime.block_on(engine.shutdown());
        }
    }

    /// Waits for something to do. `None` if there was nothing for a while, and the thread is to end.
    fn next(&self) -> Option<(Task, Urgency)> {
        let mut queue = self.queue();
        queue.idle += 1;
        let mut has_waited = false;
        loop {
            let task = queue.take();
            // Whoever adds tasks counts on the threads that wait. So none ends while there are any, also not one that
            // is held back.
            let is_over = has_waited && queue.now.is_empty() && queue.later.is_empty();
            if task.is_some() || is_over || queue.is_closed {
                queue.idle -= 1;
                queue.workers -= usize::from(task.is_none());
                return task;
            }
            let (woken, waited) = self
                .changed
                .wait_timeout(queue, self.kept_idle)
                .unwrap_or_else(PoisonError::into_inner);
            queue = woken;
            has_waited = waited.timed_out();
        }
    }
}

impl Queue {
    fn take(&mut self) -> Option<(Task, Urgency)> {
        let is_wanted = |task: &Task| !task.is_unwanted.load(Ordering::Relaxed);
        self.now.retain(is_wanted);
        self.later.retain(is_wanted);
        if let Some(task) = self.now.pop_front() {
            return Some((task, Urgency::Now));
        }
        if self.is_held_back && self.busy_later > 0 {
            return None;
        }
        let task = self.later.pop_front()?;
        self.busy_later += 1;
        Some((task, Urgency::Later))
    }
}

/// An engine with the options it was given.
struct Running {
    engine: Engine,
    recipe: Option<Recipe>,
}

fn answer(
    runtime: &Runtime,
    engine: &mut Option<Running>,
    program: &Program,
    task: &Task,
) -> Result<Answer, PoolError> {
    let mut has_failed = false;
    loop {
        let error = match runtime.block_on(search(engine, program, task)) {
            Ok(answer) => return Ok(answer),
            Err(error) => error,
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
        // Once is bad luck (NFR-REL-02). Neither a missing program nor an illegal position gets better.
        if has_failed
            || matches!(
                error,
                EngineError::Spawn(_) | EngineError::IllegalPosition(_)
            )
        {
            return Err(PoolError::Failed {
                failure: Failure::of(&error),
                last_words,
            });
        }
        has_failed = true;
    }
}

async fn search(
    engine: &mut Option<Running>,
    program: &Program,
    task: &Task,
) -> Result<Answer, EngineError> {
    let running = match engine {
        Some(running) => running,
        none => {
            let mut engine = Engine::start(program).await?;
            engine.set_silence(SILENCE);
            info!("started {} for reviews", engine.info().name);
            none.insert(Running {
                engine,
                recipe: None,
            })
        }
    };
    let Running { engine, recipe } = running;
    if *recipe != Some(task.recipe) {
        let Recipe { lines, hash_mb, .. } = task.recipe;
        for (name, value) in [("Threads", 1), ("Hash", hash_mb), ("MultiPV", lines)] {
            if engine.info().options.iter().any(|option| option == name) {
                engine.set_option(name, &value.to_string()).await?;
            }
        }
        *recipe = Some(task.recipe);
    }
    engine.new_game().await?;
    let mut block = Block::expecting(task.recipe.lines, &task.question)?;
    let limit = Limit::Nodes(task.recipe.nodes);
    let result = engine
        .search(&task.question, limit, |info| block.add(info))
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

    #[test]
    fn a_thread_ends_only_when_there_is_nothing_left_to_do() {
        let (reply, _answers) = channel();
        let task = Task {
            index: 7,
            question: Question::about("8/8/8/8/8/k7/8/K7 w - - 0 1"),
            recipe: Recipe {
                nodes: 1,
                lines: 1,
                hash_mb: 1,
            },
            reply,
            is_unwanted: Arc::default(),
        };
        let shared = Arc::new(Shared {
            program: Program::new("not-used"),
            size: 2,
            kept_idle: Duration::from_millis(5),
            queue: Mutex::new(Queue {
                later: VecDeque::from([task]),
                workers: 2,
                busy_later: 1,
                is_held_back: true,
                ..Queue::default()
            }),
            changed: Condvar::new(),
        });
        let waiting = Arc::clone(&shared);
        let thread = thread::spawn(move || waiting.next().map(|(task, _)| task.index));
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
}
