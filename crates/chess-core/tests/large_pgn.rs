//! A PGN file of 100,000 games is read without holding it in memory. In a file of its own, because Linux reports
//! the highest memory use of the whole process.

#![allow(clippy::unwrap_used)]

use std::io::{self, BufReader, Read};

use chesson_core::{CoreError, PgnGames};

const GAMES: u64 = 100_000;

/// Writes a PGN file as it is read, so the file itself takes no memory. Every 20th game is broken.
struct GeneratedPgn {
    written: u64,
    game: Vec<u8>,
    sent: usize,
}

impl Read for GeneratedPgn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.sent == self.game.len() && self.written < GAMES {
            self.written += 1;
            self.sent = 0;
            let last = if self.written.is_multiple_of(20) {
                "Rxe8"
            } else {
                "Bb5"
            };
            // The comment brings a game to about 2.5 kB, so the file is about 250 MB.
            self.game = format!(
                "[Event \"Game {}\"]\n[White \"A\"]\n[Black \"B\"]\n\n1. e4 {{ {} }} e5 2. Nf3 Nc6 3. {last} *\n\n",
                self.written,
                "comment ".repeat(300)
            )
            .into_bytes();
        }
        let n = (&self.game[self.sent..]).read(buf)?;
        self.sent += n;
        Ok(n)
    }
}

/// The highest memory use of this process so far, in megabytes. Only Linux tells.
fn peak_megabytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kilobytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kilobytes / 1024)
}

// Verifies: FR-IMP-06, FR-IMP-07, NFR-PERF-07
#[test]
fn a_hundred_thousand_games_are_read_in_little_memory() {
    let file = BufReader::new(GeneratedPgn {
        written: 0,
        game: Vec::new(),
        sent: 0,
    });
    let mut read = 0;
    let mut broken = 0;
    for game in PgnGames::new(file) {
        let game = game.unwrap();
        read += 1;
        match game.parse() {
            Ok(parsed) => assert_eq!(parsed.moves.len(), 5),
            Err(e) => {
                assert!(matches!(e, CoreError::IllegalMove { .. }));
                assert_eq!(game.number % 20, 0);
                broken += 1;
            }
        }
    }
    assert_eq!((read, broken), (GAMES, GAMES / 20));
    // The app may use 500 MB during an import; reading the file may take only a small part of that.
    if let Some(peak) = peak_megabytes() {
        assert!(peak < 50, "reading used {peak} MB");
    }
}
