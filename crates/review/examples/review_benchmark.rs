//! Reviews games as the app does and tells how long each took (NFR-PERF-02), with what came of it.
//!
//! `cargo run --release -p chesson-review --example review_benchmark -- <engine> <pgn file> [how] [engines]`
//!
//! `how` is a number, for so many percent of the nodes of the app's quick review, or the depth or the seconds of a deep
//! one, such as `d22` or `5s`. Without the last two, it makes the quick reviews of the app, with as many engines as the app
//! would use on this computer.
//!
//! Tracked in <https://github.com/Shumini/Chesson/issues/110>: CI should count instructions, so that no change makes
//! reviews slower unseen.
#![allow(clippy::print_stdout, reason = "the measurements are its output")]

use std::{error::Error, fs::File, io::BufReader, time::Instant};

use chesson_analysis::Label;
use chesson_core::PgnGames;
use chesson_engine::{Machine, Pool, Program, Urgency};
use chesson_review::{Method, Reviewer, Sheet};
use chesson_store::Effort;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let engine = args.next().ok_or("name the engine")?;
    let file = args.next().ok_or("name a PGN file")?;
    let how = args.next().unwrap_or_else(|| "100".to_owned());
    let method = if let Some(depth) = how.strip_prefix('d') {
        Method::deep(Effort::Depth(depth.parse()?))
    } else if let Some(seconds) = how.strip_suffix('s') {
        Method::deep(Effort::Seconds(seconds.parse()?))
    } else {
        Method::quick_with_percent(how.parse()?)
    };
    let engines = args
        .next()
        .map_or(Ok(Machine::this().engines()), |n| n.parse())?;
    let pool = Pool::new(Program::new(engine), engines, None);
    let reviewer = Reviewer::new(pool).with(method);
    println!("{:?}, {engines} engines", method.search);
    println!(
        "game  plies  seconds  for 80 plies  closer looks  million nodes  accuracy       rating       {}",
        names()
    );
    for (number, game) in (1..).zip(PgnGames::new(BufReader::new(File::open(file)?))) {
        let game = game?;
        let mut sheet = Sheet::new(game.text.as_ref().map_err(Clone::clone)?)?;
        let start = Instant::now();
        let mut first_look = 0;
        reviewer.fill(&mut sheet, Urgency::Now, &|| false, &mut |sheet| {
            if sheet
                .review()
                .is_ok_and(|review| review.positions.iter().all(|p| p.found.lines.len() < 2))
            {
                first_look = sheet.spent().nodes;
            }
        })?;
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
        let nodes = sheet.spent().nodes;
        println!(
            "{number:>4}  {plies:>5}  {took:>7.2}  {:>12.2}  {:>11}%  {:>13.1}  {:>5.1} {:>5.1}  {:>5} {:>5}  {}",
            took / part,
            100 - first_look * 100 / nodes.max(1),
            f64::from(u32::try_from(nodes / 1000)?) / 1000.0,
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
