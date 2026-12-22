//! One import from the choice of files to the report, run in the background for the app's window.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use chesson_store::{Store, StoreError};

use crate::{
    Cancel, End, Regular, Report, Source, Totals, Unreadable, count_games, find_pgn_files, import,
};

/// What the session is doing.
#[derive(Debug, Clone, Default)]
pub enum State {
    /// Nothing was chosen, or the last import was closed.
    #[default]
    Idle,
    /// The games are being counted.
    Counting,
    /// Waits for the player to start the import.
    Ready(Offer),
    /// The import is running.
    Importing(Offer, Totals),
    /// The import ended.
    Done(Offer, Arc<Report>),
}

/// What there is to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The files, in the order of the import. Empty when the games are pasted text.
    pub files: Arc<[PathBuf]>,
    /// How many games they hold.
    pub games: u64,
    /// The players who may be the one who imports, the most frequent first.
    pub regulars: Arc<[Regular]>,
    /// Files and folders that could not be opened.
    pub unreadable: Arc<[Unreadable]>,
}

/// Why a session refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// Only one import runs at a time.
    #[error("An import is already running. Wait for it to finish, or cancel it first.")]
    AlreadyImporting,
    /// There is nothing to start.
    #[error("Choose the games to import first.")]
    NothingToImport,
}

/// Runs one import at a time. Every method returns at once. The work is done on a thread of its own.
#[derive(Clone)]
pub struct Session(Arc<Inner>);

struct Inner {
    current: Mutex<Current>,
    on_change: Box<dyn Fn(&State) + Send + Sync>,
}

#[derive(Default)]
struct Current {
    state: State,
    sources: Vec<Source>,
    /// Stops the work that belongs to `state`. Each piece of work has its own.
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

    /// Tells the state again, in order with the changes, for a listener that has just come.
    pub fn repeat(&self) {
        let current = self.lock();
        (self.0.on_change)(&current.state);
    }

    /// Offers the PGN files in these files and folders for import, in place of an earlier offer, and counts their
    /// games.
    ///
    /// # Errors
    /// Fails while an import is running.
    pub fn offer_files(&self, paths: Vec<PathBuf>) -> Result<(), Refused> {
        self.offer(move |cancel| {
            let found = find_pgn_files(&paths, cancel);
            (found.files, found.unreadable, Vec::new())
        })
    }

    /// Offers PGN text for import, in place of an earlier offer, and counts its games.
    ///
    /// # Errors
    /// Fails while an import is running.
    pub fn offer_text(&self, text: String) -> Result<(), Refused> {
        self.offer(|_| (Vec::new(), Vec::new(), vec![Source::Text(text)]))
    }

    fn offer(
        &self,
        find: impl FnOnce(&Cancel) -> (Vec<PathBuf>, Vec<Unreadable>, Vec<Source>) + Send + 'static,
    ) -> Result<(), Refused> {
        let mut current = self.lock();
        if matches!(current.state, State::Importing(..)) {
            return Err(Refused::AlreadyImporting);
        }
        current.cancel.cancel();
        let cancel = Cancel::default();
        current.cancel = cancel.clone();
        self.change(&mut current, State::Counting);
        drop(current);

        let session = self.clone();
        thread::spawn(move || {
            let (files, mut unreadable, mut sources) = find(&cancel);
            sources.extend(files.iter().cloned().map(Source::File));
            let Some(count) = count_games(&sources, &cancel) else {
                return;
            };
            unreadable.extend(count.unreadable);
            let mut current = session.lock();
            // It may have been cancelled, or replaced by another offer, since the count ended.
            if !cancel.is_cancelled() {
                current.sources = sources;
                let offer = Offer {
                    files: files.into(),
                    games: count.games,
                    regulars: count.regulars.into(),
                    unreadable: unreadable.into(),
                };
                session.change(&mut current, State::Ready(offer));
            }
        });
        Ok(())
    }

    /// Imports what was offered into the library that `open` opens.
    ///
    /// # Errors
    /// Fails unless the state is [`State::Ready`].
    pub fn start(
        &self,
        open: impl FnOnce() -> Result<Store, StoreError> + Send + 'static,
    ) -> Result<(), Refused> {
        let mut current = self.lock();
        let offer = match &current.state {
            State::Ready(offer) => offer.clone(),
            State::Importing(..) => return Err(Refused::AlreadyImporting),
            _ => return Err(Refused::NothingToImport),
        };
        let sources = std::mem::take(&mut current.sources);
        let cancel = current.cancel.clone();
        self.change(
            &mut current,
            State::Importing(offer.clone(), Totals::default()),
        );
        drop(current);

        let session = self.clone();
        thread::spawn(move || {
            let mut report = match open() {
                Ok(mut store) => import(&mut store, &sources, &cancel, |totals| {
                    let state = State::Importing(offer.clone(), totals);
                    session.change(&mut session.lock(), state);
                }),
                Err(e) => Report {
                    end: End::Failed(e),
                    totals: Totals::default(),
                    broken: Vec::new(),
                    unreadable: Vec::new(),
                },
            };
            // Most of these the import has just met again.
            let mut unreadable = offer.unreadable.to_vec();
            unreadable.retain(|known| report.unreadable.iter().all(|met| met.path != known.path));
            report.unreadable.splice(..0, unreadable);
            session.change(&mut session.lock(), State::Done(offer, Arc::new(report)));
        });
        Ok(())
    }

    /// Stops a running import, which then reports what it did. In any other state, drops the offer or the report.
    pub fn cancel(&self) {
        let mut current = self.lock();
        current.cancel.cancel();
        if !matches!(current.state, State::Importing(..) | State::Idle) {
            current.sources = Vec::new();
            self.change(&mut current, State::Idle);
        }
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

    /// The next state that isn't `Counting` or progress.
    fn settled(states: &Receiver<State>) -> State {
        loop {
            match states.recv_timeout(Duration::from_secs(20)).unwrap() {
                State::Counting | State::Importing(..) => {}
                state => return state,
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
        session
            .offer_files(vec![file.clone(), gone.clone()])
            .unwrap();
        let State::Ready(offer) = settled(&states) else {
            panic!("{session:?}")
        };
        assert_eq!((&*offer.files, offer.games), (&[file][..], 2));
        assert_eq!(offer.unreadable[0].path, gone);

        session.start(Store::open_in_memory).unwrap();
        let State::Done(_, report) = settled(&states) else {
            panic!("{session:?}")
        };
        assert_eq!(report.totals.stored, 2);
        assert_eq!(report.unreadable[0].path, gone);
        session.cancel();
        assert!(matches!(settled(&states), State::Idle));
        assert_eq!(
            session.start(Store::open_in_memory),
            Err(Refused::NothingToImport)
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_named_with_the_count_and_once_in_the_report() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.pgn");
        fs::write(&file, "1. e4 *\n").unwrap();
        let (session, states) = session();
        // A folder is found by name, but it doesn't open as a file.
        let unreadable = dir.path().to_owned();
        let files = vec![unreadable.clone(), file];
        session
            .offer(move |_| (files, Vec::new(), Vec::new()))
            .unwrap();
        let State::Ready(offer) = settled(&states) else {
            panic!("{session:?}")
        };
        assert_eq!((offer.games, offer.unreadable.len()), (1, 1));
        assert_eq!(offer.unreadable[0].path, unreadable);

        session.start(Store::open_in_memory).unwrap();
        let State::Done(_, report) = settled(&states) else {
            panic!("{session:?}")
        };
        assert_eq!((report.totals.stored, report.unreadable.len()), (1, 1));
    }

    #[test]
    fn a_new_offer_replaces_the_one_before() {
        let (session, states) = session();
        session.offer_text("1. e4 *".to_owned()).unwrap();
        session
            .offer_text("1. e4 *\n\n1. d4 *\n\n1. c4 *".to_owned())
            .unwrap();
        let games = loop {
            if let State::Ready(offer) = settled(&states)
                && offer.games == 3
            {
                break offer.games;
            }
        };
        assert_eq!(games, 3);
    }

    #[test]
    fn a_running_import_refuses_others_and_reports_when_cancelled() {
        let (session, states) = session();
        session.offer_text("1. e4 *".to_owned()).unwrap();
        assert!(matches!(settled(&states), State::Ready(_)));
        let (release, held) = channel::<()>();
        session
            .start(move || {
                held.recv().unwrap();
                Store::open_in_memory()
            })
            .unwrap();
        assert_eq!(
            session.offer_text(String::new()),
            Err(Refused::AlreadyImporting)
        );
        assert_eq!(
            session.start(Store::open_in_memory),
            Err(Refused::AlreadyImporting)
        );
        session.cancel();
        release.send(()).unwrap();
        let State::Done(_, report) = settled(&states) else {
            panic!("{session:?}")
        };
        assert!(matches!(report.end, End::Cancelled));
    }

    #[test]
    fn a_library_that_does_not_open_is_reported() {
        let (session, states) = session();
        session.offer_text("1. e4 *".to_owned()).unwrap();
        settled(&states);
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().to_owned();
        session.start(move || Store::open(path)).unwrap();
        let State::Done(_, report) = settled(&states) else {
            panic!("{session:?}")
        };
        assert!(matches!(report.end, End::Failed(_)));
    }
}
