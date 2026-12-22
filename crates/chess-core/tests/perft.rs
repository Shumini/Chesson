//! Perft suites: move generation is correct for standard chess and Chess960 (NFR-FUNC-01).
//!
//! Each suite in `tests/perft/` lists positions and their published perft counts. The tests read
//! the positions through `chesson_core::perft`, so FEN reading, move generation and move
//! application are all covered, and compare every count.
//!
//! `cargo test` runs every position of every suite at the depths that need at most
//! [`QUICK_NODES`] nodes. With `CHESSON_PERFT=deep`, as the `Perft` CI job runs it in release
//! mode, each suite runs to its deep depth instead: the standard positions to depth 6.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    fs,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use chesson_core::{CoreError, Variant, legal_moves, perft, play};

/// Node budget per count when `CHESSON_PERFT` is not `deep`: small enough for a debug build.
const QUICK_NODES: u64 = 100_000;

/// One published count: `depth` plies from `fen` reach `nodes` positions.
#[derive(Debug, Clone)]
struct Count {
    suite: &'static str,
    id: String,
    fen: String,
    depth: u32,
    nodes: u64,
}

/// How deep a suite runs with `CHESSON_PERFT=deep`.
#[derive(Clone, Copy)]
enum Deep {
    /// Every count in the file.
    All,
    /// Counts up to this depth.
    ToDepth(u32),
}

fn deep_mode() -> bool {
    std::env::var("CHESSON_PERFT").is_ok_and(|v| v == "deep")
}

/// Reads a suite in the format shakmaty and python-chess use: `id`, `epd` and `perft <depth> <nodes>` lines.
fn load(suite: &'static str) -> Vec<Count> {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "tests",
        "perft",
        &format!("{suite}.perft"),
    ]
    .iter()
    .collect();
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut counts = Vec::new();
    let (mut id, mut fen) = (String::new(), String::new());
    for line in text.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("id ") {
            rest.trim().clone_into(&mut id);
        } else if let Some(rest) = line.strip_prefix("epd ") {
            // EPD has no move counters; FEN needs them.
            fen = format!(
                "{} 0 1",
                rest.split_whitespace()
                    .take(4)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        } else if let Some(rest) = line.strip_prefix("perft ") {
            let mut parts = rest.split_whitespace();
            let depth = parts.next().unwrap().parse().unwrap();
            let nodes = parts.next().unwrap().parse().unwrap();
            counts.push(Count {
                suite,
                id: id.clone(),
                fen: fen.clone(),
                depth,
                nodes,
            });
        }
    }
    assert!(!counts.is_empty(), "{suite} has no counts");
    counts
}

fn selected(counts: Vec<Count>, deep: Deep) -> Vec<Count> {
    counts
        .into_iter()
        .filter(|c| {
            if deep_mode() {
                match deep {
                    Deep::All => true,
                    Deep::ToDepth(max) => c.depth <= max,
                }
            } else {
                c.nodes <= QUICK_NODES
            }
        })
        .collect()
}

/// Runs the counts on every core, largest first, and fails with every mismatch at once.
fn check(variant: Variant, counts: Vec<Count>, rejected: &[&str]) {
    let mut counts: Vec<Count> = counts
        .into_iter()
        .filter(|c| !rejected.contains(&c.id.as_str()))
        .collect();
    counts.sort_by_key(|c| std::cmp::Reverse(c.nodes));
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    let workers = thread::available_parallelism().map_or(1, std::num::NonZero::get);
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(c) = counts.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let got = perft(&c.fen, variant, c.depth);
                    if got.as_ref() != Ok(&c.nodes) {
                        failures.lock().unwrap().push(format!(
                            "{} {} depth {}: expected {}, got {got:?} ({})",
                            c.suite, c.id, c.depth, c.nodes, c.fen
                        ));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} perft mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
    let max_depth = counts.iter().map(|c| c.depth).max().unwrap_or(0);
    println!("{} counts passed, up to depth {max_depth}", counts.len());
}

/// The six positions from the Chess Programming Wiki's "Perft Results" page, to depth 6.
// Verifies: NFR-FUNC-01
#[test]
fn standard_positions() {
    check(
        Variant::Standard,
        selected(load("standard"), Deep::ToDepth(6)),
        &[],
    );
}

/// Edge cases: en passant pins and evasions, castling through attacks, promotions, double checks.
/// The suite is read with Chess960 rules, as upstream does, because some positions use X-FEN castling.
// Verifies: NFR-FUNC-01
#[test]
fn tricky_positions() {
    check(
        Variant::Chess960,
        selected(load("tricky"), Deep::All),
        TRICKY_REJECTED,
    );
}

/// Positions in the tricky suite that cannot arise in a game. The upstream test accepts them
/// only after waiving a legality check; Chesson refuses them as illegal, which this test pins.
const TRICKY_REJECTED: &[&str] = &[
    "align-diag-1",
    "align-diag-2",
    "align-ep",
    "align-ep-pinned",
    "align-horizontal",
    "ep-unrelated-check",
    "max-legals-too-much-material",
    "two-knight-checkers",
    "two-pawn-checkers",
    "two-stepper-checkers",
];

// Verifies: NFR-FUNC-01
#[test]
fn tricky_positions_that_cannot_arise_are_refused() {
    let counts = load("tricky");
    for id in TRICKY_REJECTED {
        let c = counts
            .iter()
            .find(|c| c.id == *id)
            .unwrap_or_else(|| panic!("{id} is not in the suite"));
        assert!(
            matches!(
                perft(&c.fen, Variant::Chess960, 1),
                Err(CoreError::IllegalPosition(_))
            ),
            "{id} should be refused"
        );
    }
}

/// All 960 Chess960 starting positions after a few moves, to depth 5 in deep mode.
// Verifies: NFR-FUNC-01
#[test]
fn chess960_positions() {
    check(
        Variant::Chess960,
        selected(load("chess960"), Deep::ToDepth(5)),
        &[],
    );
}

/// Walks the move tree through the string API the app uses (`legal_moves`, then `play` with each
/// move's UCI and SAN) and checks that it reaches as many positions as perft, and that UCI and
/// SAN lead to the same position. This covers SAN and UCI output, notation parsing and FEN output.
// Verifies: NFR-FUNC-01
#[test]
fn string_api_agrees_with_perft() {
    fn walk(fen: &str, depth: u32) -> u64 {
        let moves = legal_moves(fen).unwrap();
        if depth == 1 {
            return moves.len() as u64;
        }
        moves
            .iter()
            .map(|m| {
                let by_uci = play(fen, &m.uci).unwrap();
                let by_san = play(fen, &m.san).unwrap();
                assert_eq!(
                    by_uci.fen_after, by_san.fen_after,
                    "{} and {} differ in {fen}",
                    m.uci, m.san
                );
                assert_eq!(by_uci.san, m.san, "{fen}");
                walk(&by_uci.fen_after, depth - 1)
            })
            .sum()
    }
    let mut checked = 0;
    for c in load("standard").iter().filter(|c| c.nodes <= 10_000) {
        assert_eq!(walk(&c.fen, c.depth), c.nodes, "{} depth {}", c.id, c.depth);
        checked += 1;
    }
    assert!(checked >= 12, "only {checked} counts were small enough");
}
