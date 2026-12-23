//! States that the page follows, such as the import and the accounts.

use std::sync::{
    Mutex, MutexGuard, PoisonError, Weak,
    mpsc::{Receiver, SyncSender, sync_channel},
};

use tauri::ipc::{Channel, IpcResponse};

/// Notes that a state has changed, from any thread and also with a lock held.
#[derive(Debug, Clone)]
pub(crate) struct Waker(SyncSender<()>);

impl Waker {
    /// With it comes what [`follow`] waits for.
    pub(crate) fn new() -> (Self, Receiver<()>) {
        // One wake is enough for any number of changes, because the newest state is sent.
        let (sender, wakes) = sync_channel(1);
        (Self(sender), wakes)
    }

    pub(crate) fn wake(&self) {
        // If it is full, the state is about to be read anyway.
        let _ = self.0.try_send(());
    }
}

/// The page that is told of a state, if one listens.
pub(crate) struct Page<E>(Mutex<Option<Channel<E>>>);

impl<E> Default for Page<E> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<E: IpcResponse> Page<E> {
    /// Tells this page from now on, in place of the one before.
    pub(crate) fn listen(&self, channel: Channel<E>) {
        *lock(&self.0) = Some(channel);
    }

    /// A page that is gone doesn't matter: the next one asks for the state.
    pub(crate) fn tell(&self, event: E) {
        if let Some(channel) = &*lock(&self.0) {
            let _ = channel.send(event);
        }
    }
}

/// Calls `tell` after each wake, on a thread of its own, as long as there is an `owner`. Only this thread should send
/// the state: it reads the newest one each time, so an older one can't arrive after it.
pub(crate) fn follow<T: Send + Sync + 'static>(
    wakes: Receiver<()>,
    owner: Weak<T>,
    tell: impl Fn(&T) + Send + 'static,
) {
    std::thread::spawn(move || {
        while wakes.recv().is_ok()
            && let Some(owner) = owner.upgrade()
        {
            tell(&owner);
        }
    });
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
