//! A scripted UCI engine for tests. Replies instantly with fixed lines.
//!
//! Two check options script misbehaviour:
//! - `Stall`: `go` starts a search that only ends on `stop`, like `go infinite`.
//!   The search then reports `bestmove d2d4` after a short delay, so tests can
//!   tell a stale answer from a fresh `bestmove e2e4`.
//! - `IgnoreStop`: a stalled search never answers `stop`.
//!
//! Like Stockfish, `isready` is answered at once even while a search runs, and
//! a `go` sent during a search first finishes the running one.
use std::{
    io::{self, BufRead, Write},
    thread,
    time::Duration,
};

const STALE_MOVE: &str = "d2d4";

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    let mut multipv = 1u32;
    let mut stall = false;
    let mut ignore_stop = false;
    let mut searching = false;
    for line in stdin.lock().lines() {
        let line = line?;
        let cmd = line.trim();
        if cmd == "uci" {
            writeln!(out, "id name FakeFish 1")?;
            writeln!(out, "id author Chesson tests")?;
            writeln!(out, "option name MultiPV type spin default 1 min 1 max 5")?;
            writeln!(out, "option name Stall type check default false")?;
            writeln!(out, "option name IgnoreStop type check default false")?;
            writeln!(out, "uciok")?;
        } else if cmd == "isready" {
            writeln!(out, "readyok")?;
        } else if let Some(v) = cmd.strip_prefix("setoption name MultiPV value ") {
            multipv = v.trim().parse().unwrap_or(1);
        } else if let Some(v) = cmd.strip_prefix("setoption name Stall value ") {
            stall = v.trim() == "true";
        } else if let Some(v) = cmd.strip_prefix("setoption name IgnoreStop value ") {
            ignore_stop = v.trim() == "true";
        } else if cmd == "stop" {
            if searching && !ignore_stop {
                // The search thread notices the stop flag a little later.
                thread::sleep(Duration::from_millis(50));
                writeln!(out, "bestmove {STALE_MOVE}")?;
                searching = false;
            }
        } else if cmd.starts_with("go") {
            if searching {
                writeln!(out, "bestmove {STALE_MOVE}")?;
                searching = false;
            }
            if stall {
                writeln!(out, "info depth 1 score cp -20 pv {STALE_MOVE}")?;
                searching = true;
            } else {
                writeln!(out, "info depth 1 score cp 10 lowerbound pv e2e4")?;
                for rank in 1..=multipv {
                    let cp = 40 - i32::try_from(rank).unwrap_or(0) * 10;
                    writeln!(
                        out,
                        "info depth 12 multipv {rank} score cp {cp} nodes 1000 time 5 pv e2e4 e7e5"
                    )?;
                }
                writeln!(out, "bestmove e2e4 ponder e7e5")?;
            }
        } else if cmd == "hang" {
            // Never answer: used to test timeouts.
        } else if cmd == "quit" {
            break;
        }
        out.flush()?;
    }
    Ok(())
}
