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
    #[error("could not start engine: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("engine I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("engine did not answer `{0}` in time")]
    Timeout(&'static str),
    #[error("engine closed its output unexpectedly")]
    Closed,
    #[error("invalid input for the engine: {0}")]
    InvalidInput(String),
}

/// Identity reported by the engine during the handshake.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EngineInfo {
    pub name: String,
    pub author: String,
    pub options: Vec<String>,
}

/// When a search should stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Limit {
    Depth(u32),
    MoveTimeMs(u64),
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
    fn deadline(self) -> Duration {
        match self {
            Self::MoveTimeMs(ms) => Duration::from_millis(ms) + Duration::from_secs(10),
            Self::Depth(_) | Self::Nodes(_) => Duration::from_secs(600),
        }
    }
}

/// Final result of a search: the last exact line for each principal variation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub best_move: Option<String>,
    /// Lines ordered by `multipv` rank, best first.
    pub lines: Vec<Info>,
}

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// One running UCI engine process. Killed when dropped.
#[derive(Debug)]
pub struct Engine {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    info: EngineInfo,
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
        };
        engine.handshake().await?;
        Ok(engine)
    }

    /// Identity and option names the engine reported.
    pub fn info(&self) -> &EngineInfo {
        &self.info
    }

    async fn send(&mut self, command: &str) -> Result<(), EngineError> {
        debug!(target: "engine", ">> {command}");
        self.stdin.write_all(command.as_bytes()).await?;
        self.stdin.write_all(b"\n").await?;
        self.stdin.flush().await?;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<EngineLine, EngineError> {
        let line = self.lines.next_line().await?.ok_or(EngineError::Closed)?;
        debug!(target: "engine", "<< {line}");
        Ok(parse_line(&line))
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
    /// Fails on I/O errors or if the engine does not answer within 10 seconds.
    pub async fn wait_ready(&mut self) -> Result<(), EngineError> {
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
    /// Rejects names or values containing line breaks, and fails on I/O errors.
    pub async fn set_option(&mut self, name: &str, value: &str) -> Result<(), EngineError> {
        for part in [name, value] {
            if part.contains(['\n', '\r']) {
                return Err(EngineError::InvalidInput(part.to_owned()));
            }
        }
        self.send(&format!("setoption name {name} value {value}"))
            .await
    }

    /// Start a new game so the engine clears state from previous positions.
    ///
    /// # Errors
    /// Fails on I/O errors or if the engine does not become ready.
    pub async fn new_game(&mut self) -> Result<(), EngineError> {
        self.send("ucinewgame").await?;
        self.wait_ready().await
    }

    /// Search the position given as FEN until `limit`, calling `on_info` for
    /// every progress line, and return the final lines.
    ///
    /// # Errors
    /// Rejects FENs with line breaks, fails on I/O errors or a stuck engine.
    pub async fn search(
        &mut self,
        fen: &str,
        limit: Limit,
        mut on_info: impl FnMut(&Info),
    ) -> Result<SearchResult, EngineError> {
        if fen.contains(['\n', '\r']) {
            return Err(EngineError::InvalidInput(fen.to_owned()));
        }
        self.send(&format!("position fen {fen}")).await?;
        self.send(&limit.go_command()).await?;
        let mut best: BTreeMap<u32, Info> = BTreeMap::new();
        let result = timeout(limit.deadline(), async {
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
            Ok(SearchResult {
                best_move: best_move?,
                lines: best.into_values().collect(),
            })
        } else {
            warn!(target: "engine", "search timed out, stopping engine search");
            let _ = self.send("stop").await;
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
