use std::{collections::BTreeMap, ffi::OsStr, path::Path, process::Stdio, time::Duration};

use serde::Serialize;
use thiserror::Error;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
    time::timeout,
};
use tracing::{debug, warn};

use crate::uci::{Bound, EngineLine, Info, parse_line};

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
    /// A FEN, option name or option value contains a line break, which would break the UCI protocol.
    #[error("invalid input for the engine: {0}")]
    InvalidInput(String),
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
}

impl Limit {
    fn go_command(self) -> String {
        match self {
            Self::Depth(d) => format!("go depth {d}"),
            Self::MoveTimeMs(ms) => format!("go movetime {ms}"),
            Self::Nodes(n) => format!("go nodes {n}"),
        }
    }

    /// Generous upper bound on how long the search may take before we give up.
    fn deadline(self, grace: Duration) -> Duration {
        match self {
            Self::MoveTimeMs(ms) => Duration::from_millis(ms).saturating_add(grace),
            Self::Depth(_) | Self::Nodes(_) => UNBOUNDED_SEARCH_DEADLINE,
        }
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
const UNBOUNDED_SEARCH_DEADLINE: Duration = Duration::from_secs(600);

/// One running UCI engine process. Killed when dropped.
#[derive(Debug)]
pub struct Engine {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    info: EngineInfo,
    grace: Duration,
    /// `go` was sent and its `bestmove` has not been read: the search timed
    /// out, its future was dropped, or the engine has not answered `stop` yet.
    search_pending: bool,
}

impl Engine {
    /// Start the engine at `path` and complete the `uci` handshake.
    ///
    /// # Errors
    /// Fails if the program cannot be started or does not speak UCI in time.
    pub async fn spawn<I, S>(path: impl AsRef<Path>, args: I) -> Result<Self, EngineError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut child = Command::new(path.as_ref())
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Engine stderr is dropped and a force-killed app can leave the engine
            // running: https://github.com/Shumini/Chesson/issues/33
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(EngineError::Spawn)?;
        let stdin = child.stdin.take().ok_or(EngineError::Closed)?;
        let stdout = child.stdout.take().ok_or(EngineError::Closed)?;
        let mut engine = Self {
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
            info: EngineInfo::default(),
            grace: DEFAULT_GRACE,
            search_pending: false,
        };
        engine.handshake().await?;
        Ok(engine)
    }

    /// How long the engine may overrun a movetime limit before the search is
    /// stopped, and how long it then has to answer `stop` before it counts as
    /// stuck. Defaults to 10 seconds.
    pub fn set_search_grace(&mut self, grace: Duration) {
        self.grace = grace;
    }

    /// Identity and option names the engine reported.
    pub fn info(&self) -> &EngineInfo {
        &self.info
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

    async fn next_line(&mut self) -> Result<EngineLine, EngineError> {
        let line = self.lines.next_line().await?.ok_or(EngineError::Closed)?;
        debug!(target: "engine", "<< {line}");
        Ok(parse_line(&line))
    }

    /// End a search whose `bestmove` was never read, so its output cannot be
    /// mistaken for the answer to the next command.
    ///
    /// UCI requires a `bestmove` after `stop`, and that line is the only
    /// reliable end-of-search marker: Stockfish answers `isready` at once even
    /// mid-search, so `readyok` can arrive before the stale `bestmove`. We wait
    /// for the `bestmove` (bounded by the grace period) and discard everything
    /// up to it. If the engine stays silent the search remains pending, so every
    /// later command retries and fails with [`EngineError::Timeout`] instead of
    /// reading stale lines.
    async fn finish_pending_search(&mut self) -> Result<(), EngineError> {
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
        self.finish_pending_search().await?;
        self.send("isready").await?;
        timeout(HANDSHAKE_TIMEOUT, async {
            loop {
                if self.next_line().await? == EngineLine::ReadyOk {
                    return Ok::<_, EngineError>(());
                }
            }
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
        self.finish_pending_search().await?;
        self.send(&format!("setoption name {name} value {value}"))
            .await
    }

    /// Start a new game so the engine clears state from previous positions.
    ///
    /// # Errors
    /// Fails on I/O errors or if the engine does not become ready.
    pub async fn new_game(&mut self) -> Result<(), EngineError> {
        self.finish_pending_search().await?;
        self.send("ucinewgame").await?;
        self.wait_ready().await
    }

    /// Search the position given as FEN until `limit`, calling `on_info` for
    /// every progress line, and return the final lines.
    ///
    /// If the search outlives its deadline it is stopped and its late
    /// `bestmove` is discarded before this returns [`EngineError::Timeout`].
    /// If this future is dropped mid-search, the next command stops the search
    /// first.
    ///
    /// # Errors
    /// Rejects FENs with line breaks, fails on I/O errors or a stuck engine.
    /// Legality is not checked yet: <https://github.com/Shumini/Chesson/issues/13>.
    pub async fn search(
        &mut self,
        fen: &str,
        limit: Limit,
        mut on_info: impl FnMut(&Info),
    ) -> Result<SearchResult, EngineError> {
        if fen.contains(['\n', '\r']) {
            return Err(EngineError::InvalidInput(fen.to_owned()));
        }
        self.finish_pending_search().await?;
        self.send(&format!("position fen {fen}")).await?;
        self.write_line(&limit.go_command()).await?;
        // `go` is written or queued, so a search is running from here on, even
        // if this future is dropped before the flush below completes.
        self.search_pending = true;
        self.stdin.flush().await?;
        let mut best: BTreeMap<u32, Info> = BTreeMap::new();
        let deadline = limit.deadline(self.grace);
        let result = timeout(deadline, async {
            loop {
                match self.next_line().await? {
                    EngineLine::Info(info) if info.score.is_some() && !info.pv.is_empty() => {
                        on_info(&info);
                        if info.bound == Bound::Exact {
                            best.insert(info.multipv.unwrap_or(1), info);
                        }
                    }
                    EngineLine::BestMove { mv, .. } => {
                        let best_move = (mv != "(none)" && mv != "0000").then_some(mv);
                        return Ok::<_, EngineError>(best_move);
                    }
                    _ => {}
                }
            }
        })
        .await;
        if let Ok(best_move) = result {
            let best_move = best_move?;
            self.search_pending = false;
            Ok(SearchResult {
                best_move,
                lines: best.into_values().collect(),
            })
        } else {
            warn!(target: "engine", "search timed out, stopping engine search");
            if let Err(e) = self.finish_pending_search().await {
                warn!(target: "engine", "engine did not stop after a timeout: {e}");
            }
            Err(EngineError::Timeout("go"))
        }
    }

    /// Ask the engine to quit and wait briefly for it to exit; kill it otherwise.
    ///
    /// # Errors
    /// Fails only if killing the process fails.
    pub async fn shutdown(mut self) -> Result<(), EngineError> {
        let _ = self.send("quit").await;
        if timeout(Duration::from_secs(2), self.child.wait())
            .await
            .is_err()
        {
            self.child.kill().await?;
        }
        Ok(())
    }
}
