//! The library that the commands read and change.

use std::sync::{Arc, Mutex};

use chesson_backup::LibraryFile;
use chesson_jobs::{Jobs, Work};
use chesson_store::{Store, StoreError};

use crate::watch::lock;

/// Opened when first needed. Each job has a connection of its own, so the library can be read meanwhile.
#[derive(Clone)]
pub(crate) struct SharedStore {
    file: LibraryFile,
    jobs: Jobs<Work>,
    store: Arc<Mutex<Option<Store>>>,
}

impl SharedStore {
    pub(crate) fn new(file: LibraryFile, jobs: Jobs<Work>) -> Self {
        Self {
            file,
            jobs,
            store: Arc::default(),
        }
    }

    /// The file that holds the library.
    pub(crate) fn file(&self) -> &LibraryFile {
        &self.file
    }

    /// Runs `work` on the library. Can take a while, so never on the thread that draws the window.
    pub(crate) fn with<T>(
        &self,
        work: impl FnOnce(&mut Store) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut store = lock(&self.store);
        if self.file.is_damaged() {
            *store = None;
        }
        let store = match &mut *store {
            Some(store) => store,
            none => {
                // The first to open a library brings it up to date, which only one can do at a time.
                self.jobs.load()?;
                let mut opened = self.file.open()?;
                // Whatever this can't remove now, it removes at the next start.
                let _ = opened.purge_deleted();
                none.insert(opened)
            }
        };
        work(store)
    }
}
