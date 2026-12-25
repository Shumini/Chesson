//! Reviews games as the app does and tells how long each took (NFR-PERF-02), with what came of it.
//!
//! `cargo run --release -p chesson-review --example review_benchmark -- <engine> <pgn file> [percent] [engines]`
//!
//! Without the last two, it searches as many nodes as the app and uses as many engines as the app would on this computer.
//!
//! Tracked in <https://github.com/Shumini/Chesson/issues/110>: CI should count instructions, so that no change makes
//! reviews slower unseen.
#![allow(clippy::print_stdout, reason = "the measurements are its output")]

use std::{error::Error, fs::File, io::BufReader, time::Instant};

use chesson_analysis::Label;
use chesson_core::PgnGames;
use chesson_engine::{Machine, Pool, Program, Urgency};
use chesson_review::{QUICK, Reviewer, Sheet};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let engine = args.next().ok_or("name the engine")?;
    let file = args.next().ok_or("name a PGN file")?;
    let percent = args.next().map_or(Ok(100), |percent| percent.parse())?;
    let engines = args
        .next()
        .map_or(Ok(Machine::this().engines()), |n| n.parse())?;
    let pool = Pool::new(Program::new(engine), engines);
    let reviewer = Reviewer::new(pool).with(QUICK.with_percent(percent));
    println!("{percent}% of the nodes, {engines} engines");
    println!(
        "game  plies  seconds  for 80 plies  accuracy       rating       {}",
        names()
    );
    for (number, game) in (1..).zip(PgnGames::new(BufReader::new(File::open(file)?))) {
        let game = game?;
        let mut sheet = Sheet::new(game.text.as_ref().map_err(Clone::clone)?)?;
        let start = Instant::now();
        reviewer.fill(&mut sheet, Urgency::Now, &|| false, &mut |_| {})?;
        let took = start.elapsed().as_secs_f64();
        let review = sheet.review()?;
        let played = || review.positions.iter().filter_map(|p| p.played.as_ref());
        let counts = Label::ALL.map(|label| {
            let count = played().filter(|played| played.label == label).count();
            format!("{count:>10}")
        });
        let plies = sheet.positions() - 1;
        let part = f64::from(u32::try_from(plies)?) / 80.0;
        let (accuracy, rating) = (review.accuracy, review.rating);
        println!(
            "{number:>4}  {plies:>5}  {took:>7.2}  {:>12.2}  {:>5.1} {:>5.1}  {:>5} {:>5}  {}",
            took / part,
            accuracy.white.unwrap_or_default(),
            accuracy.black.unwrap_or_default(),
            rating.white.unwrap_or_default(),
            rating.black.unwrap_or_default(),
            counts.join(" "),
        );
    }
    Ok(())
}

fn names() -> String {
    Label::ALL
        .map(|label| format!("{:>10}", label.as_str()))
        .join(" ")
}
