#![allow(clippy::unwrap_used)]
//! The review of 50 reference games, value for value (FR-REV-02, NFR-FUNC-04).
//!
//! It needs the real engine: CI sets `CHESSON_ENGINE` on every system, and `pnpm engine:fetch` says where it is. After a
//! change of the scoring model or a new Stockfish, make the expected values again, and look at what has changed:
//! `CHESSON_UPDATE=1 cargo test -p chesson-review --test reference_games`

use std::fmt::Write;

use chesson_analysis::{Eval, Label};
use chesson_core::PgnGames;
use chesson_engine::{Machine, Pool, Program, Recipe, Urgency};
use chesson_review::{QUICK, Reviewer, Sheet};

const GAMES: &str = include_str!("games/reference.pgn");
const EXPECTED: &str = include_str!("games/reference.reviews.txt");

/// Fewer nodes than in the app, so that the test takes seconds. Everything else is the same.
const RECIPE: Recipe = Recipe {
    nodes: 5_000,
    ..QUICK
};

// Verifies: FR-REV-02, FR-REV-03, FR-REV-04, FR-REV-06, NFR-FUNC-04
#[test]
fn the_reference_games_are_reviewed_exactly_as_before() {
    let Some(engine) = std::env::var_os("CHESSON_ENGINE") else {
        return;
    };
    let pool = Pool::new(Program::new(engine), Machine::this().engines());
    let reviewer = Reviewer::new(pool).with(RECIPE);
    let mut reviews = String::new();
    let mut games = 0;
    for game in PgnGames::new(GAMES.as_bytes()) {
        let mut sheet = Sheet::new(&game.unwrap().text.unwrap()).unwrap();
        reviewer
            .fill(&mut sheet, Urgency::Now, &|| false, &mut |_| {})
            .unwrap();
        games += 1;
        writeln!(reviews, "game {games}").unwrap();
        write(&mut reviews, &sheet);
    }
    assert_eq!(games, 50);
    if std::env::var_os("CHESSON_UPDATE").is_some() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/games/reference.reviews.txt"
        );
        std::fs::write(file, reviews).unwrap();
        return;
    }
    // Line by line, because the whole text is too long to read when they differ. Git on Windows may end lines its way.
    assert_eq!(reviews.lines().count(), EXPECTED.lines().count());
    for (row, (now, before)) in (1..).zip(reviews.lines().zip(EXPECTED.lines())) {
        assert_eq!(now, before, "line {row}");
    }
}

/// One line for the game and its critical moments, and one for each position: White's chance to win, the lines with their
/// first move, and how the move that led there was judged. Rounded, because systems differ in the last digit of `exp`.
fn write(text: &mut String, sheet: &Sheet) {
    let review = sheet.review().unwrap();
    let (accuracy, rating) = (review.accuracy, review.rating);
    let moments: Vec<String> = review
        .moments(sheet.game())
        .iter()
        .map(|m| format!("{}{}", m.ply, if m.is_missed_win { "!" } else { "" }))
        .collect();
    writeln!(
        text,
        "accuracy {:.2} {:.2}, rating {:?} {:?}, phases {:?} {:?}, moments {}",
        accuracy.white.unwrap(),
        accuracy.black.unwrap(),
        rating.white.unwrap_or_default(),
        rating.black.unwrap_or_default(),
        review.phases.middlegame.unwrap_or_default(),
        review.phases.endgame.unwrap_or_default(),
        moments.join(" ")
    )
    .unwrap();
    for (ply, position) in review.positions.iter().enumerate() {
        write!(text, "{ply} {:.2}", position.white_win).unwrap();
        for line in &position.found.lines {
            let score = match line.score {
                Eval::Cp(value) => format!("{value}"),
                Eval::Mate(value) => format!("#{value}"),
            };
            write!(text, " {}={score}", line.moves[0]).unwrap();
        }
        if let Some(played) = &position.played {
            let (label, best) = (Label::as_str(played.label), &played.best);
            write!(text, " | {label} {:.2} {best}", played.accuracy).unwrap();
        }
        text.push('\n');
    }
}
