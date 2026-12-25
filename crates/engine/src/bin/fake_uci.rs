//! A scripted UCI engine for tests. Replies instantly with fixed lines.
//!
//! Two check options script misbehaviour:
//! - `Stall`: `go` starts a search that only ends on `stop`, like `go infinite`.
//!   The search then reports `bestmove d2d4` after a short delay, so tests can
//!   tell a stale answer from a fresh `bestmove e2e4`.
//! - `IgnoreStop`: a stalled search never answers `stop`.
//!
//! Arguments script the rest, because [`chesson_engine::Live`] sets no options but its own:
//! - `--think`: every search writes one block of lines and then goes on until `stop`, which it answers at once, so that
//!   a test can measure how long Chesson takes.
//! - `--think-aloud <file>`: the same, and writes each `go` and `stop` to the file.
//! - `--crash`: `go` writes to the error output and ends the process.
//! - `--crash-once <file>`: the same, but only if the file isn't there yet. It is there afterwards.
//! - `--crash-at <numbers> <file>`: writes each `ucinewgame`, `position` and `go` to the file, over all of its processes,
//!   and crashes at each `go` with one of these numbers, such as `2,6`.
//! - `--odd-author`: the author's name is not UTF-8.
//! - `--deaf <address>`: goes on when its input ends, as a badly written engine might, and keeps a connection to the
//!   address open, so that a test can see when it is gone.
//! - `--app <engine> <address>`: not an engine. Starts `engine` behind a guard and then only waits to be killed.
//!
//! Like Stockfish, `isready` is answered at once even while a search runs, and
//! a `go` sent during a search first finishes the running one.
use std::{
    fs,
    io::{self, BufRead, Write},
    net::TcpStream,
    process::{self, ExitCode},
    thread,
    time::Duration,
};

use chesson_engine::{Engine, Program, guard_if_asked};

const STALE_MOVE: &str = "d2d4";

fn main() -> ExitCode {
    if let Some(code) = guard_if_asked() {
        return code;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["--app", engine, address] => app(engine, address),
        ["--deaf", address] => TcpStream::connect(address).and_then(|_open| {
            engine(&args)?;
            thread::sleep(Duration::from_secs(600));
            Ok(())
        }),
        _ => engine(&args),
    };
    if done.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Stands for the app in the test that kills it.
fn app(engine: &str, address: &str) -> io::Result<()> {
    let program = Program::new(engine)
        .arg("--deaf")
        .arg(address)
        .guarded_by(std::env::current_exe()?);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let _engine = Engine::start(&program).await.map_err(io::Error::other)?;
            println!("started");
            std::future::pending::<()>().await;
            Ok(())
        })
}

/// Ends the process on `go` if the arguments ask for it.
fn crash_if_asked(args: &[&str]) {
    let crashes = match args {
        ["--crash"] => true,
        ["--crash-once", marker] => fs::File::create_new(marker).is_ok(),
        _ => false,
    };
    if crashes {
        eprintln!("out of ideas");
        process::exit(3);
    }
}

/// Writes a command to the file, and ends the process at the searches with these numbers.
fn note_or_crash(cmd: &str, numbers: &[usize], file: &str) -> io::Result<()> {
    if !["ucinewgame", "position", "go"]
        .iter()
        .any(|&word| cmd.starts_with(word))
    {
        return Ok(());
    }
    let mut diary = fs::File::options().create(true).append(true).open(file)?;
    writeln!(diary, "{cmd}")?;
    let is_search = |line: &&str| line.starts_with("go");
    if cmd.starts_with("go")
        && numbers.contains(&fs::read_to_string(file)?.lines().filter(is_search).count())
    {
        eprintln!("out of ideas");
        process::exit(3);
    }
    Ok(())
}

fn engine(args: &[&str]) -> io::Result<()> {
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    let mut multipv = 1u32;
    let mut stall = false;
    let (thinks, mut diary) = match args {
        ["--think"] => (true, None),
        ["--think-aloud", file] => (true, Some(fs::File::create(file)?)),
        _ => (false, None),
    };
    let crash_at = match args {
        ["--crash-at", numbers, file] => {
            let numbers = numbers.split(',').map(str::parse);
            let numbers = numbers.collect::<Result<Vec<usize>, _>>();
            Some((numbers.map_err(io::Error::other)?, *file))
        }
        _ => None,
    };
    let mut ignore_stop = false;
    let mut searching = false;
    for line in stdin.lock().lines() {
        let line = line?;
        let cmd = line.trim();
        if let Some(diary) = &mut diary
            && (cmd == "stop" || cmd.starts_with("go"))
        {
            writeln!(diary, "{cmd}")?;
        }
        if let Some((numbers, file)) = &crash_at {
            note_or_crash(cmd, numbers, file)?;
        }
        if cmd == "uci" {
            writeln!(out, "id name FakeFish 1")?;
            if args == ["--odd-author"] {
                out.write_all(b"id author J\xf6rg\n")?;
            } else {
                writeln!(out, "id author Chesson tests")?;
            }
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
                if !thinks {
                    // The search thread notices the stop flag a little later.
                    thread::sleep(Duration::from_millis(50));
                }
                writeln!(out, "bestmove {STALE_MOVE}")?;
                searching = false;
            }
        } else if cmd.starts_with("go") {
            crash_if_asked(args);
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
                if thinks {
                    searching = true;
                } else {
                    writeln!(out, "bestmove e2e4 ponder e7e5")?;
                }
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
