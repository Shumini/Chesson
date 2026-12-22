//! Reads, checks and stores games, one chunk at a time.
//!
//! Reading a file and storing games each go in order. Only checking the moves is spread over the processor's cores.
//! Games are stored in the order of the files, so that of two copies the first is kept, whatever the machine.

use std::{io, num::NonZero, thread};

use chesson_core::{CoreError, ParsedGame, PgnGames, RawGame};
use chesson_store::{Inserted, NewGame, Store, StoreError};

use crate::{
    BrokenGame, Cancel, Count, End, MAX_LISTED, Report, Source, Totals, Unreadable,
    regulars::Players, source::SourceReader,
};

/// A chunk is full at this many games or bytes. It is stored in one transaction and followed by a progress report.
const CHUNK_GAMES: usize = 500;
const CHUNK_BYTES: usize = 16 * 1024 * 1024;

/// Counts the games in the sources without checking them, for the preview before an import. Much faster than the
/// import itself. Files that can't be read count up to the problem. `None` when cancelled.
pub fn count_games(sources: &[Source], cancel: &Cancel) -> Option<Count> {
    let mut count = Count::default();
    let mut players = Players::default();
    for source in sources {
        let read = count_source(source, cancel, &mut count.games, &mut players);
        if cancel.is_cancelled() {
            return None;
        }
        // Reading from memory can't fail.
        if let (Err(e), Source::File(path)) = (read, source) {
            count.unreadable.push(Unreadable {
                path: path.clone(),
                reason: e.to_string(),
            });
        }
    }
    count.regulars = players.regulars(count.games);
    Some(count)
}

fn count_source(
    source: &Source,
    cancel: &Cancel,
    games: &mut u64,
    players: &mut Players,
) -> io::Result<()> {
    for game in PgnGames::new(SourceReader::open(source, cancel)?) {
        for name in game?.players() {
            players.add(name);
        }
        *games += 1;
    }
    Ok(())
}

/// Imports the games of all sources and says what became of them. Broken games and unreadable files never stop the
/// rest. Calls `on_progress` after every few hundred games.
pub fn import(
    store: &mut Store,
    sources: &[Source],
    cancel: &Cancel,
    mut on_progress: impl FnMut(Totals),
) -> Report {
    let mut report = Report {
        end: End::Finished,
        totals: Totals::default(),
        broken: Vec::new(),
        unreadable: Vec::new(),
    };
    for (index, source) in sources.iter().enumerate() {
        let read = import_source(store, index, source, cancel, &mut report, &mut on_progress);
        match (read, source) {
            (Ok(Some(end)), _) => {
                report.end = end;
                break;
            }
            (Err(_), _) if cancel.is_cancelled() => {
                report.end = End::Cancelled;
                break;
            }
            (Err(e), Source::File(path)) => report.unreadable.push(Unreadable {
                path: path.clone(),
                reason: e.to_string(),
            }),
            // Reading from memory can't fail.
            (Ok(None), _) | (Err(_), Source::Text(_)) => {}
        }
    }
    report
}

/// Returns how the import ended, or `None` to go on with the next source.
fn import_source(
    store: &mut Store,
    index: usize,
    source: &Source,
    cancel: &Cancel,
    report: &mut Report,
    on_progress: &mut impl FnMut(Totals),
) -> io::Result<Option<End>> {
    let mut games = PgnGames::new(SourceReader::open(source, cancel)?);
    loop {
        if cancel.is_cancelled() {
            return Ok(Some(End::Cancelled));
        }
        let (chunk, problem) = read_chunk(&mut games);
        if !chunk.is_empty() {
            if let Err(e) = store_chunk(store, index, &chunk, report) {
                return Ok(Some(End::Failed(e)));
            }
            on_progress(report.totals);
        } else if problem.is_none() {
            return Ok(None);
        }
        if let Some(problem) = problem {
            return Err(problem);
        }
    }
}

/// The next games, and what stopped the reading if it wasn't the end of the file.
fn read_chunk(
    games: &mut impl Iterator<Item = io::Result<RawGame>>,
) -> (Vec<RawGame>, Option<io::Error>) {
    let mut chunk = Vec::new();
    let mut bytes = 0;
    while chunk.len() < CHUNK_GAMES && bytes < CHUNK_BYTES {
        match games.next() {
            None => break,
            Some(Err(e)) => return (chunk, Some(e)),
            Some(Ok(game)) => {
                bytes += game.text.as_ref().map_or(0, String::len);
                chunk.push(game);
            }
        }
    }
    (chunk, None)
}

fn store_chunk(
    store: &mut Store,
    source: usize,
    chunk: &[RawGame],
    report: &mut Report,
) -> Result<(), StoreError> {
    let parsed = parse_all(chunk);
    let good: Vec<NewGame<'_>> = chunk
        .iter()
        .zip(&parsed)
        .filter_map(|(raw, parsed)| {
            Some(NewGame {
                source: "pgn",
                pgn: raw.text.as_ref().ok()?,
                parsed: parsed.as_ref().ok()?,
            })
        })
        .collect();
    // Nothing is counted before it is stored.
    let inserted = store.insert_games(&good)?;
    let totals = &mut report.totals;
    totals.read += chunk.len() as u64;
    for inserted in inserted {
        *match inserted {
            Inserted::New(_) => &mut totals.stored,
            Inserted::Continued(_) => &mut totals.continued,
            Inserted::AlreadyPresent(_) => &mut totals.already_present,
        } += 1;
    }
    for (raw, parsed) in chunk.iter().zip(parsed) {
        match parsed {
            Ok(_) => {}
            Err(CoreError::UnsupportedVariant(_)) => totals.variants += 1,
            Err(e) => {
                totals.broken += 1;
                if report.broken.len() < MAX_LISTED {
                    report.broken.push(BrokenGame {
                        source,
                        number: raw.number,
                        line: raw.line,
                        reason: e.to_string(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Checks the games on all cores but one, which is left for the app's window. Keeps their order.
fn parse_all(chunk: &[RawGame]) -> Vec<Result<ParsedGame, CoreError>> {
    let threads = thread::available_parallelism().map_or(1, NonZero::get);
    let threads = threads.saturating_sub(1).max(1);
    let share = chunk.len().div_ceil(threads).max(1);
    thread::scope(|scope| {
        let workers: Vec<_> = chunk
            .chunks(share)
            .map(|part| scope.spawn(|| part.iter().map(RawGame::parse).collect::<Vec<_>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests;
