//! Plays the reference games of `tests/games/reference.pgn` (FR-REV-02): engine against itself, each side with a
//! strength between a beginner's and a master's. No person played them, so nobody has rights in them or a name in them.
//!
//! `cargo run --release -p chesson-review --example play_reference_games -- <engine> > crates/review/tests/games/reference.pgn`
//!
//! Stockfish chooses the mistakes of a weakened engine at random, so each run plays other games. After one, the expected
//! reviews have to be made again: see `tests/reference_games.rs`.
#![allow(clippy::print_stdout, reason = "the games are its output")]

use std::error::Error;

use chesson_core::{GameStatus, GameTree, MoveId, position_key};
use chesson_engine::{Engine, Limit, Program, Question};

/// The first moves, so that the games go through different openings.
const OPENINGS: [&str; 10] = [
    "e4 e5 Nf3 Nc6",
    "e4 c5 Nf3 d6",
    "e4 e6 d4 d5",
    "e4 c6 d4 d5",
    "d4 d5 c4 e6",
    "d4 Nf6 c4 g6",
    "d4 Nf6 c4 e6",
    "c4 e5 Nc3 Nf6",
    "Nf3 d5 g3 Nf6",
    "e4 d5 exd5 Qxd5",
];
/// The weakest that Stockfish can play is 1320.
const RATINGS: [u32; 5] = [1320, 1500, 1750, 2050, 2400];
const GAMES: usize = 50;
const MOST_PLIES: usize = 160;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let engine = std::env::args().nth(1).ok_or("name the engine")?;
    let program = Program::new(engine);
    let mut players = [
        Engine::start(&program).await?,
        Engine::start(&program).await?,
    ];
    for number in 0..GAMES {
        let ratings = [RATINGS[number % 5], RATINGS[(number / 5 + number) % 5]];
        for (player, rating) in players.iter_mut().zip(ratings) {
            player.new_game().await?;
            player.set_option("UCI_LimitStrength", "true").await?;
            player.set_option("UCI_Elo", &rating.to_string()).await?;
        }
        let tree = play(
            &mut players,
            OPENINGS[number % OPENINGS.len()],
            number,
            ratings,
        )
        .await?;
        println!("{}", tree.to_pgn());
    }
    for player in players {
        player.shutdown().await?;
    }
    Ok(())
}

async fn play(
    players: &mut [Engine; 2],
    opening: &str,
    number: usize,
    ratings: [u32; 2],
) -> Result<GameTree, Box<dyn Error>> {
    let mut tree = GameTree::default();
    let mut at = MoveId::START;
    for mv in opening.split(' ') {
        at = tree.play(at, mv)?;
    }
    let mut seen = Vec::new();
    for ply in 4..MOST_PLIES {
        let here = tree.get(at)?;
        let key = position_key(&here.fen)?;
        seen.push(key);
        let is_repeated = seen.iter().filter(|&&other| other == key).count() == 3;
        if here.status != GameStatus::Ongoing || is_repeated {
            break;
        }
        let question = Question {
            start_fen: tree.start_fen().to_owned(),
            moves: tree.line_to(at)?,
        };
        let player = &mut players[ply % 2];
        let found = player
            .search(&question, Limit::Nodes(20_000), |_| {})
            .await?;
        at = tree.play(at, &found.best_move.ok_or("no move")?)?;
    }
    for (name, value) in [
        ("Event", "Chesson reference game".to_owned()),
        ("Round", (number + 1).to_string()),
        ("White", format!("Stockfish at {}", ratings[0])),
        ("Black", format!("Stockfish at {}", ratings[1])),
    ] {
        tree.tags.push((name.to_owned(), value));
    }
    Ok(tree)
}
