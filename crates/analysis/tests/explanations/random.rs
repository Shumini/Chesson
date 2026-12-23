//! Any game with any lines of an engine: whatever is said about it must be so.

use chesson_analysis::{Eval, Found, Line, insights, review};
use chesson_core::{
    GameTree, san_line,
    shakmaty::{CastlingMode, Chess, EnPassantMode, Move, Position, fen::Fen},
    standing,
};
use proptest::prelude::*;

use crate::claims;

/// Positions with much to take, and one to begin a game.
const STARTS: [&str; 5] = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N2N2/PP2BPPP/R1BQ1RK1 b - - 0 9",
    "3r2k1/1P3ppp/2q5/8/1n2R3/4Q3/1p3PPP/6K1 w - - 0 1",
    "8/1P3k2/8/2r5/4N3/5K2/1p6/8 b - - 0 1",
];

/// One of the moves, captures more often than their share.
fn pick(position: &Chess, choice: u16) -> Option<Move> {
    let captures = position.capture_moves();
    let moves = if choice.is_multiple_of(2) && !captures.is_empty() {
        captures
    } else {
        position.legal_moves()
    };
    let i = usize::from(choice / 2).checked_rem(moves.len())?;
    moves.get(i).copied()
}

fn walk(position: &Chess, choices: &[u16]) -> Vec<String> {
    let mut position = position.clone();
    let mut moves = Vec::new();
    for &choice in choices {
        let Some(m) = pick(&position, choice) else {
            break;
        };
        moves.push(m.to_uci(CastlingMode::Standard).to_string());
        position.play_unchecked(m);
    }
    moves
}

fn score() -> impl Strategy<Value = Eval> {
    prop_oneof![
        6 => (-900..900_i32).prop_map(Eval::Cp),
        1 => (1..6_i32).prop_map(Eval::Mate),
        1 => (-6..0_i32).prop_map(Eval::Mate),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    // Verifies: FR-REV-07
    #[test]
    fn every_claim_is_backed_by_a_line_or_the_board(
        start in 0..STARTS.len(),
        played in prop::collection::vec(any::<u16>(), 1..40),
        found in prop::collection::vec((score(), prop::collection::vec(any::<u16>(), 1..11)), 41),
    ) {
        let start: Fen = STARTS[start].parse().unwrap();
        let mut position: Chess = start.clone().into_position(CastlingMode::Standard).unwrap();
        let moves = walk(&position, &played);
        let mut known = Vec::new();
        for (ply, (score, choices)) in found.iter().enumerate().take(moves.len() + 1) {
            let fen = Fen::from_position(&position, EnPassantMode::Legal).to_string();
            let end = standing(&fen, &[""; 0]).unwrap().status;
            let line = Line { score: *score, moves: walk(&position, choices) };
            known.push(Found::at_the_end(end).or_else(|| Found::from_lines(vec![line])).unwrap());
            if let Some(uci) = moves.get(ply) {
                let m = uci.parse::<chesson_core::shakmaty::uci::UciMove>().unwrap();
                position.play_unchecked(m.to_move(&position).unwrap());
            }
        }
        let fen = start.to_string();
        let sans = san_line(&fen, &moves).unwrap().join(" ");
        let first = if fen.contains(" w ") { "1." } else { "1..." };
        let pgn = format!("[SetUp \"1\"]\n[FEN \"{fen}\"]\n\n{first} {sans} *");
        let game = GameTree::from_pgn(&pgn).unwrap().tree.to_game().unwrap().1;
        let review = review(&game, &known).unwrap();
        let insights = insights(&game, &review).unwrap();
        claims::check(&game, &review, &insights);
    }
}
