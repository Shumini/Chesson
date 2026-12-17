//! A scripted UCI engine for tests. Replies instantly with fixed lines.
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    let mut multipv = 1u32;
    for line in stdin.lock().lines() {
        let line = line?;
        let cmd = line.trim();
        if cmd == "uci" {
            writeln!(out, "id name FakeFish 1")?;
            writeln!(out, "id author Chesson tests")?;
            writeln!(out, "option name MultiPV type spin default 1 min 1 max 5")?;
            writeln!(out, "uciok")?;
        } else if cmd == "isready" {
            writeln!(out, "readyok")?;
        } else if let Some(v) = cmd.strip_prefix("setoption name MultiPV value ") {
            multipv = v.trim().parse().unwrap_or(1);
        } else if cmd.starts_with("go") {
            writeln!(out, "info depth 1 score cp 10 lowerbound pv e2e4")?;
            for rank in 1..=multipv {
                let cp = 40 - i32::try_from(rank).unwrap_or(0) * 10;
                writeln!(
                    out,
                    "info depth 12 multipv {rank} score cp {cp} nodes 1000 time 5 pv e2e4 e7e5"
                )?;
            }
            writeln!(out, "bestmove e2e4 ponder e7e5")?;
        } else if cmd == "hang" {
            // Never answer: used to test timeouts.
        } else if cmd == "quit" {
            break;
        }
        out.flush()?;
    }
    Ok(())
}
