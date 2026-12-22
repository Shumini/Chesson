//! What the player chose to import, until they start it. Files are found and counted in the background.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use crate::{Cancel, Regular, Report, Source, Unreadable, count_games, find_pgn_files};

/// What the session is doing.
#[derive(Debug, Clone, Default)]
pub enum State {
    /// Nothing was chosen, or it was taken or dropped.
    #[default]
    Idle,
    /// The games are being counted.
    Counting,
    /// Waits for the player to start the import.
    Ready(Offer),
    /// Is becoming an import.
    Starting(Offer),
}

/// What there is to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The files, or the pasted text, in the order of the import.
    pub sources: Arc<[Source]>,
    /// How many games they hold.
    pub games: u64,
    /// The players who may be the one who imports, the most frequent first.
    pub regulars: Arc<[Regular]>,
    /// Files and folders that could not be opened.
    pub unreadable: Arc<[Unreadable]>,
}

impl Offer {
    /// The report that its import starts with: it names what could not be opened before.
    pub fn report(&self) -> Report {
        Report {
            unreadable: self.unreadable.to_vec(),
            ..Report::default()
        }
    }
}

/// Holds one offer at a time. Every method returns at once. The work is done on a thread of its own.
#[derive(Clone)]
pub struct Session(Arc<Inner>);

struct Inner {
    current: Mutex<Current>,
    on_change: Box<dyn Fn(&State) + Send + Sync>,
}

#[derive(Default)]
struct Current {
    state: State,
    /// Stops the count that belongs to `state`. Each one has its own.
    cancel: Cancel,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Session").field(&self.state()).finish()
    }
}

impl Session {
    /// Calls `on_change` with each new state, in order. It must not call the session.
    pub fn new(on_change: impl Fn(&State) + Send + Sync + 'static) -> Self {
        Self(Arc::new(Inner {
            current: Mutex::default(),
            on_change: Box::new(on_change),
        }))
    }

    /// What the session is doing now.
    pub fn state(&self) -> State {
        self.lock().state.clone()
    }

    /// Offers the PGN files in these files and folders for import, in place of an earlier offer, and counts their
    /// games.
    pub fn offer_files(&self, paths: Vec<PathBuf>) {
        self.offer(move |cancel| {
            let found = find_pgn_files(&paths, cancel);
            let sources = found.files.into_iter().map(Source::File).collect();
            (sources, found.unreadable)
        });
    }

    /// Offers PGN text for import, in place of an earlier offer, and counts its games.
    pub fn offer_text(&self, text: String) {
        self.offer(|_| (vec![Source::Text(text)], Vec::new()));
    }

    fn offer(&self, find: impl FnOnce(&Cancel) -> (Vec<Source>, Vec<Unreadable>) + Send + 'static) {
        let mut current = self.lock();
        current.cancel.cancel();
        let cancel = Cancel::default();
        current.cancel = cancel.clone();
        self.change(&mut current, State::Counting);
        drop(current);

        let session = self.clone();
        thread::spawn(move || {
            let (sources, mut unreadable) = find(&cancel);
            let Some(count) = count_games(&sources, &cancel) else {
                return;
            };
            unreadable.extend(count.unreadable);
            let mut current = session.lock();
            // It may have been dropped, or replaced by another offer, since the count ended.
            if !cancel.is_cancelled() {
                let offer = Offer {
                    sources: sources.into(),
                    games: count.games,
                    regulars: count.regulars.into(),
                    unreadable: unreadable.into(),
                };
                session.change(&mut current, State::Ready(offer));
            }
        });
    }

    /// Drops the offer, or stops the count.
    pub fn clear(&self) {
        let mut current = self.lock();
        current.cancel.cancel();
        self.change(&mut current, State::Idle);
    }

    /// Takes the offer that waits, to make an import of it. Only the first caller gets it. Ends with
    /// [`started`](Self::started).
    pub fn start(&self) -> Option<Offer> {
        let mut current = self.lock();
        let State::Ready(offer) = &current.state else {
            return None;
        };
        let offer = offer.clone();
        self.change(&mut current, State::Starting(offer.clone()));
        Some(offer)
    }

    /// The offer became an import, or else it waits again. Returns whether it was still wanted: not if it was dropped
    /// since [`start`](Self::start).
    pub fn started(&self, is_import: bool) -> bool {
        let mut current = self.lock();
        let State::Starting(offer) = &current.state else {
            return false;
        };
        let next = if is_import {
            State::Idle
        } else {
            State::Ready(offer.clone())
        };
        self.change(&mut current, next);
        true
    }

    /// Called with the lock held, so that changes are told in the order they happen.
    fn change(&self, current: &mut Current, state: State) {
        current.state = state;
        (self.0.on_change)(&current.state);
    }

    fn lock(&self) -> MutexGuard<'_, Current> {
        // `Current` is valid at every point where a panic could happen.
        self.0
            .current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::mpsc::{Receiver, channel},
        time::Duration,
    };

    use super::*;

    fn session() -> (Session, Receiver<State>) {
        let (sender, states) = channel();
        let session = Session::new(move |state| {
            // The test may have ended.
            let _ = sender.send(state.clone());
        });
        (session, states)
    }

    fn next_offer(states: &Receiver<State>) -> Offer {
        loop {
            let state = states.recv_timeout(Duration::from_secs(20)).unwrap();
            if let State::Ready(offer) = state {
                return offer;
            }
        }
    }

    // Verifies: FR-IMP-06
    #[test]
    fn files_are_counted_before_they_are_imported() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.pgn");
        fs::write(&file, "1. e4 *\n\n1. d4 *\n").unwrap();
        let gone = dir.path().join("gone.pgn");
        let (session, states) = session();
        session.offer_files(vec![file.clone(), gone.clone()]);
        let offer = next_offer(&states);
        assert_eq!(
            (&*offer.sources, offer.games),
            (&[Source::File(file)][..], 2)
        );
        assert_eq!(offer.report().unreadable[0].path, gone);
        session.clear();
        assert!(matches!(session.state(), State::Idle));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_named_with_the_count() {
        let dir = tempfile::tempdir().unwrap();
        // A folder is found by name, but it doesn't open as a file.
        let unreadable = dir.path().to_owned();
        let sources = vec![
            Source::File(unreadable.clone()),
            Source::Text("1. e4 *".into()),
        ];
        let (session, states) = session();
        session.offer(move |_| (sources, Vec::new()));
        let offer = next_offer(&states);
        assert_eq!((offer.games, offer.unreadable.len()), (1, 1));
        assert_eq!(offer.unreadable[0].path, unreadable);
    }

    #[test]
    fn an_offer_becomes_an_import_once() {
        let (session, states) = session();
        assert!(session.start().is_none());
        session.offer_text("1. e4 *".to_owned());
        let offer = next_offer(&states);
        assert_eq!(session.start().as_ref(), Some(&offer));
        assert!(session.start().is_none());
        assert!(session.started(false));
        assert!(session.start().is_some(), "it can be tried again");
        assert!(session.started(true));
        assert!(matches!(session.state(), State::Idle));

        session.offer_text("1. e4 *".to_owned());
        next_offer(&states);
        session.start();
        session.clear();
        assert!(!session.started(true));
    }

    #[test]
    fn a_new_offer_replaces_the_one_before() {
        let (session, states) = session();
        session.offer_text("1. e4 *".to_owned());
        session.offer_text("1. e4 *\n\n1. d4 *\n\n1. c4 *".to_owned());
        while next_offer(&states).games != 3 {}
        assert!(matches!(session.state(), State::Ready(offer) if offer.games == 3));
    }
}
