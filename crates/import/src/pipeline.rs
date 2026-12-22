//! Reads, checks and stores games, one chunk at a time.
//!
//! Reading a file and storing games each go in order. Only checking the moves is spread over the processor's cores.
//! Games are stored in the order of the files, so that of two copies the first is kept, whatever the machine.

use std::{
    fs, io,
    num::NonZero,
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use chesson_core::{CoreError, ParsedGame, PgnGames, RawGame};
use chesson_store::{BY_HAND, Inserted, NewGame, Store, StoreError};

use crate::{
    BrokenGame, Cancel, Count, End, MAX_LISTED, Position, Report, Source, Unreadable, Version,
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

/// Imports games fetched from a site, one text each. Otherwise like [`import`]. A [`BrokenGame::number`] is the
/// position of the game in `games`, from 1.
pub fn import_games(
    store: &mut Store,
    site: &str,
    games: Vec<String>,
    report: &mut Report,
    cancel: &Cancel,
) -> End {
    let mut games = (1..).zip(games).map(|(number, text)| {
        Ok(RawGame {
            number,
            line: 1,
            text: Ok(text),
        })
    });
    match import_all(store, site, &mut games, report, cancel, &mut |_| {}) {
        Ok(Some(end)) => end,
        // Reading from memory can't fail.
        Ok(None) | Err(_) => End::Finished,
    }
}

/// Imports the games of all sources and adds to the report what became of them. Goes on where the report ends, so it
/// starts with an empty one. Broken games and unreadable files never stop the rest. Calls `on_progress` after every
/// few hundred games.
pub fn import(
    store: &mut Store,
    sources: &[Source],
    report: &mut Report,
    cancel: &Cancel,
    mut on_progress: impl FnMut(&Report),
) -> End {
    while let Some(source) = sources.get(report.next.source) {
        match import_source(store, source, report, cancel, &mut on_progress) {
            Ok(Some(end)) => return end,
            Ok(None) => {}
            Err(_) if cancel.is_cancelled() => return End::Cancelled,
            Err(e) => {
                // Reading from memory can't fail.
                if let Source::File(path) = source
                    && report.unreadable.iter().all(|known| known.path != *path)
                {
                    report.unreadable.push(Unreadable {
                        path: path.clone(),
                        reason: e.to_string(),
                    });
                }
            }
        }
        report.next = Position {
            source: report.next.source + 1,
            games: 0,
            version: None,
            totals_before: report.totals,
            broken_before: report.broken.len(),
        };
    }
    End::Finished
}

/// Imports a source from the position in the report on. Returns how the import ended, or `None` to go on with the
/// next source.
fn import_source(
    store: &mut Store,
    source: &Source,
    report: &mut Report,
    cancel: &Cancel,
    on_progress: &mut impl FnMut(&Report),
) -> io::Result<Option<End>> {
    let version = version(source)?;
    if report.next.version != version {
        report.next.games = 0;
        report.next.version = version;
        report.totals = report.next.totals_before;
        report.broken.truncate(report.next.broken_before);
    }
    let mut games = PgnGames::new(SourceReader::open(source, cancel)?);
    // Finding a game's end is many times faster than checking and storing it.
    for _ in 0..report.next.games {
        if games.next().transpose()?.is_none() {
            break;
        }
    }
    import_all(store, BY_HAND, &mut games, report, cancel, on_progress)
}

fn version(source: &Source) -> io::Result<Option<Version>> {
    let Source::File(path) = source else {
        return Ok(None);
    };
    let metadata = fs::metadata(path)?;
    Ok(Some(Version {
        bytes: metadata.len(),
        changed: metadata.modified().ok().and_then(unix_nanoseconds),
    }))
}

/// The time as a number, also before 1970, which some archive programs write.
fn unix_nanoseconds(time: SystemTime) -> Option<i64> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_nanos()).ok(),
        Err(before) => i64::try_from(before.duration().as_nanos()).ok().map(|n| -n),
    }
}

/// Imports all of these games. Returns the same as [`import_source`].
fn import_all(
    store: &mut Store,
    origin: &str,
    games: &mut impl Iterator<Item = io::Result<RawGame>>,
    report: &mut Report,
    cancel: &Cancel,
    on_progress: &mut impl FnMut(&Report),
) -> io::Result<Option<End>> {
    loop {
        if cancel.is_cancelled() {
            return Ok(Some(End::Cancelled));
        }
        let (chunk, problem) = read_chunk(games);
        if !chunk.is_empty() {
            if let Err(e) = store_chunk(store, origin, &chunk, report) {
                return Ok(Some(End::Failed(e)));
            }
            on_progress(report);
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
    origin: &str,
    chunk: &[RawGame],
    report: &mut Report,
) -> Result<(), StoreError> {
    let parsed = parse_all(chunk);
    let good: Vec<NewGame<'_>> = chunk
        .iter()
        .zip(&parsed)
        .filter_map(|(raw, parsed)| {
            Some(NewGame {
                source: origin,
                pgn: raw.text.as_ref().ok()?,
                parsed: parsed.as_ref().ok()?,
            })
        })
        .collect();
    // Nothing is counted before it is stored.
    let inserted = store.insert_games(&good)?;
    let totals = &mut report.totals;
    totals.read += chunk.len() as u64;
    report.next.games += chunk.len() as u64;
    for inserted in inserted {
        *match inserted {
            Inserted::New(_) => &mut totals.stored,
            Inserted::Continued(_) => &mut totals.continued,
            Inserted::AlreadyPresent(_) | Inserted::LeftOut => &mut totals.already_present,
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
                        source: report.next.source,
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
