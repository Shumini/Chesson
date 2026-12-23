use std::{collections::VecDeque, time::Duration};

use std::sync::{Arc, Mutex, PoisonError};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::ChildStderr,
    task::JoinHandle,
    time::timeout,
};

/// How many lines are kept.
const LINES: usize = 20;
/// The longest line that is kept whole, in bytes.
const LINE_LENGTH: usize = 500;

/// The end of what an engine writes to its error output. Read all the time, because an engine whose output nobody reads
/// comes to a halt.
#[derive(Debug)]
pub(crate) struct LastWords {
    lines: Arc<Mutex<VecDeque<String>>>,
    reader: Option<JoinHandle<()>>,
}

impl LastWords {
    pub(crate) fn listen(stderr: Option<ChildStderr>) -> Self {
        let lines = Arc::new(Mutex::new(VecDeque::new()));
        let kept = Arc::clone(&lines);
        let reader = stderr.map(|stderr| {
            tokio::spawn(async move {
                let mut stderr = BufReader::new(stderr);
                let mut line = Vec::new();
                while matches!(stderr.read_until(b'\n', &mut line).await, Ok(1..)) {
                    line.truncate(LINE_LENGTH);
                    let text = String::from_utf8_lossy(&line).trim_end().to_owned();
                    line.clear();
                    if text.is_empty() {
                        continue;
                    }
                    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                    if kept.len() == LINES {
                        kept.pop_front();
                    }
                    kept.push_back(text);
                }
            })
        });
        Self { lines, reader }
    }

    /// The lines so far, oldest first. Waits a moment, because after a crash the last of them may still be on their way.
    pub(crate) async fn take(&mut self) -> Vec<String> {
        if let Some(reader) = &mut self.reader
            && timeout(Duration::from_millis(200), reader).await.is_ok()
        {
            self.reader = None;
        }
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *lines).into()
    }
}
