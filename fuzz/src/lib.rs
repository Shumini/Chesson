//! What the fuzzer does with the bytes it makes up (NFR-REL-07): it reads them as a player's file, a position or an
//! engine's output. A panic is a finding, and so is a result that doesn't fit the input.
#![expect(
    clippy::expect_used,
    reason = "a panic is how the fuzzer learns that something is wrong"
)]

use std::io;

use chesson_core::{
    GameTree, PgnGames, STARTING_FEN, legal_moves, phases, play, position_key, position_problems,
    san_line, suggest_moves,
};
use chesson_engine::uci::{EngineLine, parse_line};

/// Reads the bytes as a PGN file, and as a text that a player pastes on the board.
///
/// # Panics
/// If a game that can be read has a position that can't, or has other moves once it is written and read again.
pub fn pgn(data: &[u8]) {
    for raw in PgnGames::new(io::Cursor::new(data)) {
        let raw = raw.expect("reading from memory never fails");
        let _ = raw.players();
        if let Ok(game) = raw.parse() {
            for fen in game.fens() {
                position_key(&fen).expect("every position of a game can be read");
            }
            phases(&game).expect("a game that can be read has phases");
        }
    }
    if let Ok(loaded) = GameTree::from_text(&String::from_utf8_lossy(data)) {
        // Comments are left out: pieces of `[%…]` that are apart in broken text can meet when it is written.
        let moves =
            |tree: &GameTree| -> Vec<_> { tree.moves().map(|(_, mv)| mv.fen.clone()).collect() };
        // Notes can make the text longer than a game may be.
        if let Ok(again) = GameTree::from_pgn(&loaded.tree.to_pgn()) {
            assert_eq!(moves(&again.tree), moves(&loaded.tree));
        }
    }
}

/// Reads the first line of the bytes as a position and the second as a move that a player types there.
///
/// # Panics
/// If a legal move can't be played.
pub fn fen(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let (fen, typed) = text.split_once('\n').unwrap_or((&text, ""));
    let _ = position_problems(fen);
    let _ = suggest_moves(fen, typed);
    let _ = play(fen, typed);
    let Ok(moves) = legal_moves(fen) else { return };
    for mv in moves {
        play(fen, &mv.uci).expect("a legal move can be played");
    }
}

/// Reads each line of the bytes as one that a chess engine writes.
pub fn uci(data: &[u8]) {
    for line in String::from_utf8_lossy(data).lines() {
        if let EngineLine::Info(info) = parse_line(line) {
            let _ = info.score.map(|score| score.for_white(false));
            let _ = san_line(STARTING_FEN, &info.pv);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    /// Each of the files that the fuzzer starts from. An input that once broke something is kept there too.
    // Verifies: NFR-REL-07
    #[test]
    fn the_first_inputs_are_read_without_a_panic() {
        let seeds = Path::new(env!("CARGO_MANIFEST_DIR")).join("seeds");
        for (name, target) in [
            ("pgn", super::pgn as fn(&[u8])),
            ("fen", super::fen),
            ("uci", super::uci),
        ] {
            let files: Vec<_> = fs::read_dir(seeds.join(name)).unwrap().collect();
            assert!(!files.is_empty());
            for file in files {
                target(&fs::read(file.unwrap().path()).unwrap());
            }
        }
    }
}
