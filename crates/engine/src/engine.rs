use std::{collections::BTreeMap, time::Duration};

use chesson_core::{CoreError, Standing};
use serde::Serialize;
use thiserror::Error;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout},
    time::{Instant, timeout, timeout_at},
};
use tracing::{debug, warn};

use crate::{
    program::Program,
    stderr::LastWords,
    uci::{Bound, EngineLine, Info, parse_line},
};

/// What can go wrong while driving an engine.
#[derive(Debug, Error)]
pub enum EngineError {
    /// The engine process could not be started.
    #[error("could not start engine: {0}")]
    Spawn(#[source] std::io::Error),
    /// Reading from or writing to the engine failed.
    #[error("engine I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// The engine did not answer the named command before its deadline.
    #[error("engine did not answer `{0}` in time")]
    Timeout(&'static str),
    /// The engine's output ended, usually because the process exited.
    #[error("engine closed its output unexpectedly")]
    Closed,
    /// An option name or option value contains a line break, which would break the UCI protocol.
    #[error("invalid input for the engine: {0}")]
    InvalidInput(String),
    /// The position is not legal, or a move in it isn't. An engine may crash on such a position, so it never gets it.
    #[error("the engine was not asked: {0}")]
    IllegalPosition(#[from] CoreError),
}

/// Identity reported by the engine during the handshake.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EngineInfo {
    /// From `id name`.
    pub name: String,
    /// From `id author`.
    pub author: String,
    /// Names of the options the engine advertises with `option name`.
    pub options: Vec<String>,
}

/// When a search should stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Limit {
    /// Search to this depth in plies (`go depth`).
    Depth(u32),
    /// Search for this many milliseconds (`go movetime`).
    MoveTimeMs(u64),
    /// Search this many nodes (`go nodes`).
    Nodes(u64),
    /// Search until told to stop (`go infinite`).
    Infinite,
}

impl Limit {
    fn go_command(self) -> String {
        match self {
            Self::Depth(d) => format!("go depth {d}"),
            Self::MoveTimeMs(ms) => format!("go movetime {ms}"),
            Self::Nodes(n) => format!("go nodes {n}"),
            Self::Infinite => "go infinite".to_owned(),
        }
    }

    /// When the search counts as stuck. `None` for the limits that say nothing about time: a deep search may take
    /// hours, and only an engine that has stopped answering is given up on.
    fn deadline(self, grace: Duration) -> Option<Instant> {
        match self {
            Self::MoveTimeMs(ms) => {
                Instant::now().checked_add(Duration::from_millis(ms).saturating_add(grace))
            }
            Self::Depth(_) | Self::Nodes(_) | Self::Infinite => None,
        }
    }
}

/// What to search: a position, and the moves that were played from it.
///
/// The moves matter, because an engine sees a repetition only when it knows how the position came about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// Where the moves start, as FEN.
    pub start_fen: String,
    /// The moves from there, in UCI notation.
    pub moves: Vec<String>,
}

impl Question {
    /// Ask about a position without any moves before it.
    pub fn about(fen: impl Into<String>) -> Self {
        Self {
            start_fen: fen.into(),
            moves: Vec::new(),
        }
    }

    /// The position that is asked about, once `chess-core` has found all of it legal.
    ///
    /// # Errors
    /// Fails if the FEN is not a legal position, or a move is not legal where it is played.
    pub fn standing(&self) -> Result<Standing, CoreError> {
        chesson_core::standing(&self.start_fen, &self.moves)
    }
}

/// The `position` command. Written from the checked line, so nothing of the text that came in reaches the engine.
fn position_command(standing: &Standing) -> String {
    if standing.moves.is_empty() {
        format!("position fen {}", standing.fen)
    } else {
        format!(
            "position fen {} moves {}",
            standing.start_fen,
            standing.moves.join(" ")
        )
    }
}

/// Final result of a search: the last exact line for each principal variation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    /// The engine's `bestmove` in UCI notation, or `None` when it has no move (mate or stalemate).
    pub best_move: Option<String>,
    /// Lines ordered by `multipv` rank, best first.
    pub lines: Vec<Info>,
}

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_GRACE: Duration = Duration::from_secs(10);
/// How long an engine may think without writing anything before it is asked whether it is still there. UCI engines
/// answer `isready` during a search, too.
const DEFAULT_SILENCE: Duration = Duration::from_secs(30);

/// One running UCI engine process. It ends when this is dropped.
#[derive(Debug)]
pub struct Engine {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    /// The line being read. Kept here, so that a search that is given up halfway through a line loses nothing.
    line: Vec<u8>,
    last_words: LastWords,
    info: EngineInfo,
    grace: Duration,
    silence: Duration,
    /// `go` was sent and its `bestmove` has not been read: the search timed
    /// out, its future was dropped, or the engine has not answered `stop` yet.
    search_pending: bool,
    /// How many `isready` have had no `readyok` yet.
    unanswered: u32,
}

impl Engine {
    /// Start the engine and complete the `uci` handshake.
    ///
    /// # Errors
    /// Fails if the program cannot be started or does not speak UCI in time.
    pub async fn start(program: &Program) -> Result<Self, EngineError> {
        let mut child = program.command().spawn().map_err(EngineError::Spawn)?;
        let stdin = child.stdin.take().ok_or(EngineError::Closed)?;
        let stdout = child.stdout.take().ok_or(EngineError::Closed)?;
        let last_words = LastWords::listen(child.stderr.take());
        let mut engine = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            line: Vec::new(),
            last_words,
            info: EngineInfo::default(),
            grace: DEFAULT_GRACE,
            silence: DEFAULT_SILENCE,
            search_pending: false,
            unanswered: 0,
        };
        if let Err(error) = engine.handshake().await {
            for line in engine.last_words().await {
                warn!(target: "engine", "engine wrote: {line}");
            }
            return Err(error);
        }
        Ok(engine)
    }

    /// How long the engine may overrun a movetime limit before the search is
    /// stopped, and how long it then has to answer `stop` before it counts as
    /// stuck. Defaults to 10 seconds.
    pub fn set_search_grace(&mut self, grace: Duration) {
        self.grace = grace;
    }

    /// How long a search may go without a word from the engine before it is asked whether it still answers. If it then
    /// stays silent for the same time again, the search fails. Defaults to 30 seconds.
    pub fn set_silence(&mut self, silence: Duration) {
        self.silence = silence;
    }

    /// Identity and option names the engine reported.
    pub fn info(&self) -> &EngineInfo {
        &self.info
    }

    /// The last lines the engine wrote to its error output, oldest first. After an error they often say why.
    pub async fn last_words(&mut self) -> Vec<String> {
        self.last_words.take().await
    }

    async fn send(&mut self, command: &str) -> Result<(), EngineError> {
        self.write_line(command).await?;
        self.stdin.flush().await?;
        Ok(())
    }

    /// Write one command line in a single write, so a cancelled call leaves
    /// the whole line or nothing: a short pipe write is atomic on Unix, and on
    /// Windows the bytes are queued at once and written in the background.
    async fn write_line(&mut self, command: &str) -> Result<(), EngineError> {
        debug!(target: "engine", ">> {command}");
        self.stdin
            .write_all(format!("{command}\n").as_bytes())
            .await?;
        Ok(())
    }

    /// Reads one line. Bytes that aren't UTF-8 are replaced: names in `id author` come in other encodings.
    ///
    /// May be given up at any time: what was read stays in `self.line`.
    async fn next_line(&mut self) -> Result<EngineLine, EngineError> {
        self.stdout.read_until(b'\n', &mut self.line).await?;
        if self.line.last() != Some(&b'\n') {
            return Err(EngineError::Closed);
        }
        let line = parse_line(&String::from_utf8_lossy(&self.line));
        self.line.clear();
        debug!(target: "engine", "<< {line:?}");
        if line == EngineLine::ReadyOk {
            self.unanswered = self.unanswered.saturating_sub(1);
        }
        Ok(line)
    }

    /// Asks for a `readyok` without waiting for it.
    async fn ask_ready(&mut self) -> Result<(), EngineError> {
        self.write_line("isready").await?;
        self.unanswered += 1;
        self.stdin.flush().await?;
        Ok(())
    }

    /// End a search that is still running, for example because the future of [`Engine::search`] was dropped. Does
    /// nothing without one.
    ///
    /// UCI requires a `bestmove` after `stop`, and that line is the only
    /// reliable end-of-search marker: Stockfish answers `isready` at once even
    /// mid-search, so `readyok` can arrive before the stale `bestmove`. We wait
    /// for the `bestmove` (bounded by the grace period) and discard everything
    /// up to it. If the engine stays silent the search remains pending, so every
    /// later command retries and fails with [`EngineError::Timeout`] instead of
    /// reading stale lines.
    ///
    /// # Errors
    /// Fails on I/O errors, or if the engine does not stop within the grace period.
    pub async fn stop(&mut self) -> Result<(), EngineError> {
        if !self.search_pending {
            return Ok(());
        }
        self.send("stop").await?;
        let grace = self.grace;
        timeout(grace, async {
            loop {
                if let EngineLine::BestMove { .. } = self.next_line().await? {
                    return Ok::<_, EngineError>(());
                }
            }
        })
        .await
        .map_err(|_| EngineError::Timeout("stop"))??;
        self.search_pending = false;
        Ok(())
    }

    async fn handshake(&mut self) -> Result<(), EngineError> {
        self.send("uci").await?;
        let info = &mut EngineInfo::default();
        timeout(HANDSHAKE_TIMEOUT, async {
            loop {
                match self.next_line().await? {
                    EngineLine::Id { key, value } if key == "name" => info.name = value,
                    EngineLine::Id { key, value } if key == "author" => info.author = value,
                    EngineLine::Option { name } => info.options.push(name),
                    EngineLine::UciOk => return Ok::<_, EngineError>(()),
                    _ => {}
                }
            }
        })
        .await
        .map_err(|_| EngineError::Timeout("uci"))??;
        self.info = std::mem::take(info);
        self.wait_ready().await
    }

    /// Send `isready` and wait for `readyok`.
    ///
    /// # Errors
    /// Fails on I/O errors, if an unfinished search does not stop within the
    /// grace period, or if the engine does not answer within 10 seconds.
    pub async fn wait_ready(&mut self) -> Result<(), EngineError> {
        self.stop().await?;
        self.ask_ready().await?;
        timeout(HANDSHAKE_TIMEOUT, async {
            while self.unanswered > 0 {
                self.next_line().await?;
            }
            Ok::<_, EngineError>(())
        })
        .await
        .map_err(|_| EngineError::Timeout("isready"))?
    }

    /// Set a UCI option, e.g. `Threads`, `Hash` or `MultiPV`.
    ///
    /// # Errors
    /// Rejects names or values containing line breaks, and fails on I/O errors
    /// or if an unfinished search does not stop within the grace period.
    pub async fn set_option(&mut self, name: &str, value: &str) -> Result<(), EngineError> {
        for part in [name, value] {
            if part.contains(['\n', '\r']) {
                return Err(EngineError::InvalidInput(part.to_owned()));
            }
        }
        self.stop().await?;
        self.send(&format!("setoption name {name} value {value}"))
            .await
    }

    /// Start a new game so the engine clears state from previous positions.
    ///
    /// # Errors
    /// Fails on I/O errors or if the engine does not become ready.
    pub async fn new_game(&mut self) -> Result<(), EngineError> {
        self.stop().await?;
        self.send("ucinewgame").await?;
        self.wait_ready().await
    }

    /// Search until `limit`, calling `on_info` for every progress line, and return the final lines.
    ///
    /// If the search outlives its deadline it is stopped and its late
    /// `bestmove` is discarded before this returns [`EngineError::Timeout`].
    /// If this future is dropped mid-search, the next command stops the search
    /// first.
    ///
    /// # Errors
    /// Refuses a position that is not legal before the engine sees it, and fails on I/O errors or a stuck engine.
    pub async fn search(
        &mut self,
        question: &Question,
        limit: Limit,
        mut on_info: impl FnMut(&Info),
    ) -> Result<SearchResult, EngineError> {
        let position = position_command(&question.standing()?);
        self.stop().await?;
        self.send(&position).await?;
        self.write_line(&limit.go_command()).await?;
        // `go` is written or queued, so a search is running from here on, even
        // if this future is dropped before the flush below completes.
        self.search_pending = true;
        self.stdin.flush().await?;
        let mut best: BTreeMap<u32, Info> = BTreeMap::new();
        let deadline = limit.deadline(self.grace);
        loop {
            let Some(line) = self.next_line_of_search(deadline).await? else {
                warn!(target: "engine", "search timed out, stopping engine search");
                if let Err(e) = self.stop().await {
                    warn!(target: "engine", "engine did not stop after a timeout: {e}");
                }
                return Err(EngineError::Timeout("go"));
            };
            match line {
                EngineLine::Info(info) if info.score.is_some() && !info.pv.is_empty() => {
                    on_info(&info);
                    if info.bound == Bound::Exact {
                        best.insert(info.multipv.unwrap_or(1), info);
                    }
                }
                EngineLine::BestMove { mv, .. } => {
                    self.search_pending = false;
                    return Ok(SearchResult {
                        best_move: (mv != "(none)" && mv != "0000").then_some(mv),
                        lines: best.into_values().collect(),
                    });
                }
                _ => {}
            }
        }
    }

    /// The next line of a running search, or `None` when it is past its deadline or the engine has stopped answering.
    async fn next_line_of_search(
        &mut self,
        deadline: Option<Instant>,
    ) -> Result<Option<EngineLine>, EngineError> {
        for is_asked in [false, true] {
            let silent_until = Instant::now() + self.silence;
            let until = deadline.map_or(silent_until, |deadline| deadline.min(silent_until));
            if let Ok(line) = timeout_at(until, self.next_line()).await {
                return line.map(Some);
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                break;
            }
            if !is_asked {
                self.ask_ready().await?;
            }
        }
        Ok(None)
    }

    /// Ask the engine to quit and wait briefly for it to exit; kill it otherwise.
    ///
    /// # Errors
    /// Fails only if killing the process fails.
    pub async fn shutdown(mut self) -> Result<(), EngineError> {
        let _ = self.send("quit").await;
        let Self {
            mut child, stdin, ..
        } = self;
        // A guard ends the engine when this pipe closes, and then itself. Killed before that, it would leave the engine
        // behind.
        drop(stdin);
        if timeout(Duration::from_secs(3), child.wait()).await.is_err() {
            child.kill().await?;
        }
        Ok(())
    }
}
