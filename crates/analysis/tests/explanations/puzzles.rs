//! The motif set TD-7: puzzles of Lichess with the motifs that must be found in them (FR-REV-21).
//!
//! `README.md` says where the puzzles and the expected motifs come from.

use std::collections::BTreeMap;

use chesson_analysis::{Eval, Explanation, Found, Insight, Line, Outcome, insights, review};
use chesson_core::{
    GameTree, Motif, ParsedGame, Tactic, san_line,
    shakmaty::{CastlingMode, Chess, Position, Role, fen::Fen},
    standing,
};

use crate::claims;

const PUZZLES: &str = include_str!("puzzles.csv");

/// How good the position is for the side that solves the puzzle.
const WON: i32 = 600;

struct Puzzle {
    id: &'static str,
    game: ParsedGame,
    /// Whether each motif is in it. A motif that is not here is not known to be there or not.
    expected: BTreeMap<Motif, bool>,
}

fn puzzles() -> Vec<Puzzle> {
    let mut rows = PUZZLES
        .lines()
        .map(|row| row.split(',').collect::<Vec<_>>());
    let motifs: Vec<Motif> = rows.next().unwrap()[3..]
        .iter()
        .map(|name| Motif::from_name(name).unwrap())
        .collect();
    let puzzle = |row: Vec<&'static str>| {
        let moves: Vec<&str> = row[2].split(' ').collect();
        let expected = motifs.iter().zip(&row[3..]).filter_map(|(&motif, &is)| {
            let is = match is {
                "yes" => true,
                "no" => false,
                "" => return None,
                other => panic!("{other}"),
            };
            Some((motif, is))
        });
        Puzzle {
            id: row[0],
            game: game(row[1], &moves),
            expected: expected.collect(),
        }
    };
    rows.map(puzzle).collect()
}

fn game(fen: &str, moves: &[&str]) -> ParsedGame {
    let sans = san_line(fen, moves).unwrap();
    assert_eq!(sans.len(), moves.len());
    let first = if fen.contains(" w ") { "1." } else { "1..." };
    let pgn = format!(
        "[SetUp \"1\"]\n[FEN \"{fen}\"]\n\n{first} {} *",
        sans.join(" ")
    );
    GameTree::from_pgn(&pgn).unwrap().tree.to_game().unwrap().1
}

/// A puzzle begins with a mistake of the other side, and its solution is the engine's line from there on. `played` is
/// what is played: the first move of the puzzle, and then the solution or something else.
fn looked_at(solution: &ParsedGame, played: &ParsedGame) -> Vec<Insight> {
    let fens = played.fens();
    let solver_is_white = !fens[0].contains(" w ");
    let sign = if solver_is_white { 1 } else { -1 };
    let line = |from: usize| solution.moves[from..].iter().map(|m| m.uci.clone());
    let found = (0..fens.len()).map(|ply| {
        let end = standing(&fens[ply], &[""; 0]).unwrap().status;
        let is_on_the_way = played.moves[..ply]
            .iter()
            .zip(&solution.moves)
            .all(|(a, b)| a.uci == b.uci);
        let (cp, moves) = match ply {
            // Before the mistake, the game was even.
            0 => (0, line(0).take(1).collect()),
            _ if is_on_the_way && ply < solution.moves.len() => (WON, line(ply).collect()),
            _ if is_on_the_way => (WON, Vec::new()),
            _ => (0, Vec::new()),
        };
        let score = Eval::Cp(sign * cp);
        Found::at_the_end(end)
            .unwrap_or_else(|| Found::from_lines(vec![Line { score, moves }]).unwrap())
    });
    let review = review(played, &found.collect::<Vec<_>>()).unwrap();
    let insights = insights(played, &review).unwrap();
    claims::check(played, &review, &insights);
    insights
}

/// Whether this motif is found in the solution. The themes of Lichess speak of the first move of the solution, but a pin
/// can be anywhere, and only pins to the king have the theme.
fn has(insights: &[Insight], motif: Motif) -> bool {
    let solution = insights.iter().enumerate().filter(|(ply, _)| match motif {
        Motif::Pin => ply % 2 == 0,
        _ => *ply == 2,
    });
    solution
        .flat_map(|(_, insight)| &insight.motifs)
        .any(|record| {
            let tactic = &record.tactic;
            record.outcome == Outcome::Found
                && tactic.motif == motif
                && (motif != Motif::Pin || tactic.targets[1].role == Role::King)
        })
}

// Verifies: FR-REV-21
#[test]
fn the_motifs_of_the_puzzles_are_found() {
    let puzzles = puzzles();
    let seen: Vec<Vec<Insight>> = puzzles
        .iter()
        .map(|puzzle| looked_at(&puzzle.game, &puzzle.game))
        .collect();
    for motif in Motif::ALL {
        let (mut right, mut wrong, mut overlooked) = (0_u32, 0_u32, 0_u32);
        for (puzzle, insights) in puzzles.iter().zip(&seen) {
            match (puzzle.expected.get(&motif), has(insights, motif)) {
                (Some(true), true) => right += 1,
                (Some(false), true) => wrong += 1,
                (Some(true), false) => overlooked += 1,
                _ => {}
            }
        }
        let share = |others: u32| f64::from(right) / f64::from(right + others);
        let (precision, recall) = (share(wrong), share(overlooked));
        println!(
            "{:18} {:4} positions, precision {precision:.3}, recall {recall:.3}",
            motif.as_str(),
            right + overlooked
        );
        assert!(right + overlooked >= 50, "{motif:?}");
        // TD-7 has four motifs. The requirement sets nothing for the other two, so they only must not get worse.
        let least = match motif {
            Motif::Skewer | Motif::DiscoveredAttack => 0.8,
            _ => 0.9,
        };
        assert!(precision >= least, "{motif:?}: precision {precision:.3}");
        assert!(recall >= least, "{motif:?}: recall {recall:.3}");
    }
}

/// The mistake, and then any other move than the solution.
fn something_else(puzzle: &Puzzle) -> Option<ParsedGame> {
    let fen = &puzzle.game.fens()[1];
    let position: Chess = fen
        .parse::<Fen>()
        .ok()?
        .into_position(CastlingMode::Standard)
        .ok()?;
    let mistake = puzzle.game.moves[0].uci.as_str();
    let solution = &puzzle.game.moves[1].uci;
    let other = position
        .legal_moves()
        .iter()
        .map(|m| m.to_uci(CastlingMode::Standard).to_string())
        .find(|uci| uci != solution)?;
    Some(game(&puzzle.game.start_fen, &[mistake, &other]))
}

// Verifies: FR-REV-07, FR-REV-21
#[test]
fn what_one_side_allows_the_other_finds_or_misses() {
    let of = |insight: &Insight, outcome| {
        let records = insight.motifs.iter().filter(move |r| r.outcome == outcome);
        let mut tactics: Vec<Tactic> = records.map(|record| record.tactic.clone()).collect();
        tactics.sort_by_key(|tactic| (tactic.motif, tactic.by.square));
        tactics
    };
    let mut compared = 0;
    for puzzle in puzzles() {
        let solved = looked_at(&puzzle.game, &puzzle.game);
        let allowed = of(&solved[1], Outcome::Allowed);
        let found = of(&solved[2], Outcome::Found);
        for tactic in &allowed {
            // To take back is no tactic of the player, but to be able to is one that was allowed.
            assert!(
                found.contains(tactic) || tactic.motif == Motif::HangingPiece,
                "{}: {tactic:?}",
                puzzle.id
            );
        }
        let Some(other) = something_else(&puzzle) else {
            continue;
        };
        let missed = looked_at(&puzzle.game, &other);
        assert!(of(&missed[2], Outcome::Found).is_empty(), "{}", puzzle.id);
        if let Some(Explanation::Misses {
            tactic: Some(tactic),
            ..
        }) = &missed[2].explanation
        {
            assert!(
                of(&missed[2], Outcome::Missed).contains(tactic),
                "{}",
                puzzle.id
            );
            compared += 1;
        }
    }
    assert!(compared > 500, "{compared}");
}
