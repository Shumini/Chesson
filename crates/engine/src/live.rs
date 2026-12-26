//! Live analysis: one engine that thinks about whatever position is on the board (FR-ANA-01).

use std::{cell::RefCell, collections::BTreeMap, thread, time::Duration};

use chesson_core::{GameStatus, Standing};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    time::{Instant, sleep_until, timeout},
};
use tracing::{info, warn};

use crate::{
    engine::{Engine, EngineError, Limit, Question},
    heat::Heat,
    program::Program,
    uci::{Bound, Info, Score},
};

/// The shortest time between two pieces of news about a search. More often than this nobody can read.
const PACE: Duration = Duration::from_millis(250);
/// How long an engine without work is kept. It holds the memory of its hash table.
const KEPT_IDLE: Duration = Duration::from_secs(300);
/// How long an engine has to answer `stop` before a new one takes its place.
const GRACE: Duration = Duration::from_secs(2);
/// How often a search looks whether the computer is hot by now.
const LOOK: Duration = Duration::from_secs(1);

/// What the engine may use of the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// How many threads it searches with.
    pub threads: u32,
    /// The size of its hash table, in MB.
    pub hash_mb: u32,
}

impl Settings {
    /// What it uses of a computer that is too hot: half of the threads.
    fn when_hot(self) -> Self {
        Self {
            threads: self.threads.div_ceil(2),
            ..self
        }
    }
}

/// A position to analyse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    /// Chosen by whoever asks, and repeated in the news, so that late news about another position can be told apart.
    pub id: u32,
    /// What to search.
    pub question: Question,
    /// How many lines to show, the best first.
    pub lines: u32,
    /// How long to search at most. `None` goes on until told to stop.
    pub time: Option<Duration>,
}

/// Why there is no analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The position is not legal, so the engine wasn't asked.
    Illegal,
    /// The engine's program is missing or can't be started.
    NotStarted,
    /// The engine ended by itself, twice in a row.
    Crashed,
    /// The engine stopped answering, twice in a row.
    Silent,
}

impl Failure {
    /// What this error means for whoever waits for an answer.
    pub(crate) fn of(error: &EngineError) -> Self {
        match error {
            EngineError::Spawn(_) => Self::NotStarted,
            EngineError::Timeout(_) => Self::Silent,
            EngineError::IllegalPosition(_) => Self::Illegal,
            EngineError::Io(_) | EngineError::Closed | EngineError::InvalidInput(_) => {
                Self::Crashed
            }
        }
    }
}

/// What the engine is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// It is being started.
    Starting,
    /// It searches, and more news follows.
    Thinking,
    /// It has nothing more to find out.
    Finished,
    /// It has searched for as long as it was allowed to ([`Order::time`]).
    TimeUp,
    /// There is nothing to search: the game is over in this position.
    GameOver(GameStatus),
    /// It was told to stop.
    Stopped,
    /// It doesn't work.
    Failed {
        /// Why.
        failure: Failure,
        /// The last lines the engine wrote to its error output.
        last_words: Vec<String>,
    },
}

/// One of the best lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The evaluation, from the point of view of the side to move.
    pub score: Score,
    /// The depth it was searched to, in plies.
    pub depth: u32,
    /// The moves in UCI notation.
    pub moves: Vec<String>,
}

/// What is known about a position by now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    /// The [`Order::id`] this is about.
    pub id: u32,
    /// What the engine is doing.
    pub state: State,
    /// The engine's name and version, once it is running.
    pub engine: Option<String>,
    /// The position, as FEN. Empty if it is not legal.
    pub fen: String,
    /// Whether White is to move in it.
    pub is_white_to_move: bool,
    /// The depth of the best line, in plies.
    pub depth: u32,
    /// Positions searched so far.
    pub nodes: u64,
    /// Positions searched per second.
    pub nodes_per_second: u64,
    /// The lines, best first.
    pub lines: Vec<Line>,
}

impl News {
    fn about(order: &Order, standing: Option<&Standing>) -> Self {
        Self {
            id: order.id,
            state: State::Starting,
            engine: None,
            fen: standing.map_or_default(|s| s.fen.clone()),
            is_white_to_move: standing.is_none_or(|s| s.is_white_to_move),
            depth: 0,
            nodes: 0,
            nodes_per_second: 0,
            lines: Vec::new(),
        }
    }
}

#[derive(Debug)]
enum Wish {
    Analyse(Order),
    Stop,
    Use(Settings),
}

/// One engine on a thread of its own, which analyses one position at a time. The engine starts with the first order and
/// ends when this is dropped.
#[derive(Debug)]
pub struct Live {
    wishes: UnboundedSender<Wish>,
}

impl Live {
    /// Sets the thread up. `tell` gets all news, on that thread, so it should be quick. If the computer gets hot, the engine
    /// uses half of the threads.
    ///
    /// # Errors
    /// Fails if the system has no thread left.
    pub fn new(
        program: Program,
        settings: Settings,
        heat: Option<Heat>,
        tell: impl Fn(News) + Send + 'static,
    ) -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (wishes, received) = unbounded_channel();
        let desk = Desk {
            program,
            settings,
            heat,
            tell: Box::new(tell),
            wishes: received,
            engine: None,
        };
        thread::Builder::new()
            .name("live-analysis".to_owned())
            .spawn(move || runtime.block_on(desk.serve()))?;
        Ok(Self { wishes })
    }

    /// Analyses this position from now on, instead of the one before.
    pub fn analyse(&self, order: Order) {
        self.wish(Wish::Analyse(order));
    }

    /// Stops the search.
    pub fn stop(&self) {
        self.wish(Wish::Stop);
    }

    /// Changes what the engine may use. A running search begins again with it.
    pub fn set(&self, settings: Settings) {
        self.wish(Wish::Use(settings));
    }

    fn wish(&self, wish: Wish) {
        // The other end is there for as long as this one: `serve` only returns once this is dropped.
        let _ = self.wishes.send(wish);
    }
}

/// Why a search has ended.
enum End {
    /// The engine has nothing more to find out.
    Finished,
    TimeUp,
    /// The computer has become hot, so the search begins again with fewer threads.
    Hot,
    /// Someone wants something else.
    Wish(Wish),
}

/// An engine with the options it was given.
struct Running {
    engine: Engine,
    settings: Option<Settings>,
    lines: u32,
}

struct Desk {
    program: Program,
    settings: Settings,
    heat: Option<Heat>,
    tell: Box<dyn Fn(News) + Send>,
    wishes: UnboundedReceiver<Wish>,
    engine: Option<Running>,
}

impl Desk {
    async fn serve(mut self) {
        let mut order = None;
        loop {
            order = match order.take() {
                Some(current) => {
                    let Some(wish) = self.answer(&current).await else {
                        continue;
                    };
                    match wish {
                        Wish::Analyse(next) => Some(next),
                        Wish::Stop => None,
                        Wish::Use(settings) => {
                            self.settings = settings;
                            Some(current)
                        }
                    }
                }
                None => match self.next_wish_when_idle().await {
                    Some(Wish::Analyse(next)) => Some(next),
                    Some(Wish::Stop) => None,
                    Some(Wish::Use(settings)) => {
                        self.settings = settings;
                        None
                    }
                    None => break,
                },
            };
        }
        if let Some(running) = self.engine.take() {
            let _ = running.engine.shutdown().await;
        }
    }

    /// Waits for something to do. Closes the engine when that takes long. `None` when nobody will ask any more.
    async fn next_wish_when_idle(&mut self) -> Option<Wish> {
        if self.engine.is_some() {
            if let Ok(wish) = timeout(KEPT_IDLE, self.wishes.recv()).await {
                return wish;
            }
            if let Some(running) = self.engine.take() {
                info!("closing the engine, which nobody has used for a while");
                let _ = running.engine.shutdown().await;
            }
        }
        self.wishes.recv().await
    }

    /// Ends the search that is still running after its future was dropped, so that the engine rests until the next order.
    async fn halt(&mut self) {
        let Some(running) = &mut self.engine else {
            return;
        };
        if let Err(error) = running.engine.stop().await {
            warn!("the engine did not stop, so it is closed: {error}");
            if let Some(running) = self.engine.take() {
                let _ = running.engine.shutdown().await;
            }
        }
    }

    /// Analyses until there is another wish, which it returns, or there is nothing left to do.
    async fn answer(&mut self, order: &Order) -> Option<Wish> {
        let standing = match order.question.standing() {
            Ok(standing) => standing,
            Err(error) => {
                warn!("a position was not analysed: {error}");
                let mut news = News::about(order, None);
                news.state = State::Failed {
                    failure: Failure::Illegal,
                    last_words: Vec::new(),
                };
                (self.tell)(news);
                self.halt().await;
                return None;
            }
        };
        let mut news = News::about(order, Some(&standing));
        if standing.status != GameStatus::Ongoing {
            news.state = State::GameOver(standing.status);
            (self.tell)(news);
            self.halt().await;
            return None;
        }
        let mut has_failed = false;
        loop {
            let error = match self.search(order, &standing, &mut news).await {
                Ok(end) => {
                    let wish = match end {
                        End::Finished => {
                            news.state = State::Finished;
                            None
                        }
                        End::TimeUp => {
                            self.halt().await;
                            news.state = State::TimeUp;
                            None
                        }
                        End::Wish(Wish::Stop) => {
                            self.halt().await;
                            news.state = State::Stopped;
                            Some(Wish::Stop)
                        }
                        End::Hot => continue,
                        End::Wish(wish) => return Some(wish),
                    };
                    (self.tell)(news);
                    return wish;
                }
                Err(error) => error,
            };
            let last_words = match self.engine.take() {
                Some(mut running) => {
                    let last_words = running.engine.last_words().await;
                    let _ = running.engine.shutdown().await;
                    last_words
                }
                None => Vec::new(),
            };
            warn!("the engine failed: {error}; it wrote: {last_words:?}");
            // Once is bad luck (NFR-REL-02). A program that doesn't start won't start the second time either.
            if has_failed || matches!(error, EngineError::Spawn(_)) {
                news.state = State::Failed {
                    failure: Failure::of(&error),
                    last_words,
                };
                (self.tell)(news);
                return None;
            }
            has_failed = true;
        }
    }

    /// Searches until there is another wish or the time is up, unless the engine ends the search by itself.
    async fn search(
        &mut self,
        order: &Order,
        standing: &Standing,
        news: &mut News,
    ) -> Result<End, EngineError> {
        if self.engine.is_none() {
            news.state = State::Starting;
            (self.tell)(news.clone());
            let mut engine = Engine::start(&self.program).await?;
            engine.set_search_grace(GRACE);
            info!("started {}", engine.info().name);
            self.engine = Some(Running {
                engine,
                settings: None,
                lines: 0,
            });
        }
        let Some(running) = &mut self.engine else {
            return Err(EngineError::Closed);
        };
        let is_hot = || self.heat.as_ref().is_some_and(Heat::is_high);
        let slowed = self.settings.when_hot();
        let settings = if is_hot() { slowed } else { self.settings };
        running.prepare(settings, order.lines).await?;
        news.engine = Some(running.engine.info().name.clone());
        news.state = State::Thinking;

        let expected = usize::try_from(order.lines)
            .unwrap_or(usize::MAX)
            .min(standing.legal_moves);
        let bulletin = RefCell::new(Bulletin::new(news, expected, &self.tell));
        // Tells right away that the search is on, also when the first lines take a while.
        bulletin.borrow_mut().publish();
        let search = running
            .engine
            .search(&order.question, Limit::Infinite, |info| {
                bulletin.borrow_mut().add(info);
            });
        tokio::pin!(search);
        let time_up = order.time.map(|time| Instant::now() + time);
        let mut next_look = Instant::now() + LOOK;
        let end = loop {
            let due = bulletin.borrow().due();
            tokio::select! {
                result = &mut search => {
                    result?;
                    break End::Finished;
                }
                wish = self.wishes.recv() => break End::Wish(wish.unwrap_or(Wish::Stop)),
                () = sleep_until(time_up.unwrap_or_else(Instant::now)), if time_up.is_some() => {
                    break End::TimeUp;
                }
                () = sleep_until(next_look), if settings != slowed => {
                    if is_hot() {
                        break End::Hot;
                    }
                    next_look += LOOK;
                }
                () = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                    bulletin.borrow_mut().publish();
                }
            }
        };
        bulletin.borrow_mut().settle();
        Ok(end)
    }
}

impl Running {
    /// Ends the search before, and gives the engine its options where they have changed.
    async fn prepare(&mut self, settings: Settings, lines: u32) -> Result<(), EngineError> {
        self.engine.stop().await?;
        if self.settings != Some(settings) {
            self.option("Threads", settings.threads).await?;
            self.option("Hash", settings.hash_mb).await?;
            self.settings = Some(settings);
        }
        if self.lines != lines {
            self.option("MultiPV", lines).await?;
            self.lines = lines;
        }
        // Setting up a big hash table takes a moment.
        self.engine.wait_ready().await
    }

    async fn option(&mut self, name: &str, value: u32) -> Result<(), EngineError> {
        if self.engine.info().options.iter().any(|o| o == name) {
            self.engine.set_option(name, &value.to_string()).await?;
        }
        Ok(())
    }
}

/// Collects what the engine says and passes it on at a pace that can be read.
struct Bulletin<'a> {
    news: &'a mut News,
    /// How many lines the engine writes for each depth.
    expected: usize,
    lines: BTreeMap<u32, Line>,
    is_changed: bool,
    published: Option<Instant>,
    tell: &'a dyn Fn(News),
}

impl<'a> Bulletin<'a> {
    fn new(news: &'a mut News, expected: usize, tell: &'a dyn Fn(News)) -> Self {
        Self {
            news,
            expected,
            lines: BTreeMap::new(),
            is_changed: false,
            published: None,
            tell,
        }
    }

    fn add(&mut self, info: &Info) {
        let (Some(score), Bound::Exact) = (info.score, info.bound) else {
            return;
        };
        let rank = info.multipv.unwrap_or(1);
        self.lines.insert(
            rank,
            Line {
                score,
                depth: info.depth.unwrap_or_default(),
                moves: info.pv.clone(),
            },
        );
        self.news.nodes = info.nodes.unwrap_or(self.news.nodes);
        self.news.nodes_per_second = info.nps.unwrap_or(self.news.nodes_per_second);
        // The lines of one depth come one after another. In between, a move could be in two of them.
        if usize::try_from(rank).is_ok_and(|rank| rank == self.expected) {
            self.is_changed = true;
            self.news.lines = self.lines.values().cloned().collect();
            self.news.depth = self.news.lines.first().map_or(0, |line| line.depth);
            if self
                .published
                .is_none_or(|published| published.elapsed() >= PACE)
            {
                self.publish();
            }
        }
    }

    /// When the news that is waiting may go out.
    fn due(&self) -> Option<Instant> {
        self.published
            .filter(|_| self.is_changed)
            .map(|published| published + PACE)
    }

    fn publish(&mut self) {
        // The first call only says that the search is on. It doesn't hold the first lines up.
        self.published = self.is_changed.then(Instant::now);
        self.is_changed = false;
        (self.tell)(self.news.clone());
    }

    /// Passes the last lines on when the search ends.
    fn settle(&mut self) {
        if self.is_changed {
            self.publish();
        }
    }
}
