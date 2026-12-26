//! Keeps tokens and keys in the system's keychain, and nowhere else (NFR-SEC-03): the login keychain on macOS, the
//! Credential Manager on Windows, and the Secret Service of the desktop on Linux.
//!
//! Every call may wait for the player, because the system can ask them to unlock the keychain first.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

#[cfg(any(test, feature = "testing"))]
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

/// What the app's entries are listed under in the keychain.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
const SERVICE: &str = chesson_identity::NAME;

/// Why the keychain can't be used. Never has the secret in it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("The system's keychain can't be used: {0}")]
pub struct KeychainError(String);

/// The keychain of the person who is signed in to the computer.
#[derive(Clone, Default)]
#[allow(
    missing_debug_implementations,
    reason = "nothing here should be printed"
)]
pub struct Keychain {
    #[cfg(any(test, feature = "testing"))]
    memory: Option<Arc<Mutex<Memory>>>,
}

#[cfg(any(test, feature = "testing"))]
#[derive(Default)]
struct Memory {
    secrets: HashMap<String, String>,
    is_broken: bool,
}

impl Keychain {
    /// The system's keychain. It isn't touched yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// One in memory. Clones share it.
    #[cfg(any(test, feature = "testing"))]
    pub fn in_memory() -> Self {
        Self {
            memory: Some(Arc::default()),
        }
    }

    /// Lets every call to the keychain in memory fail from now on, or work again.
    #[cfg(any(test, feature = "testing"))]
    pub fn set_broken(&self, is_broken: bool) {
        if let Some(memory) = &self.memory {
            memory
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_broken = is_broken;
        }
    }

    /// Runs `work` on the keychain in memory, if this is one.
    #[cfg(any(test, feature = "testing"))]
    fn in_test<T>(
        &self,
        work: impl FnOnce(&mut HashMap<String, String>) -> T,
    ) -> Option<Result<T, KeychainError>> {
        let mut memory = self
            .memory
            .as_ref()?
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Some(if memory.is_broken {
            Err(KeychainError("it is locked".to_owned()))
        } else {
            Ok(work(&mut memory.secrets))
        })
    }

    /// The secret with this name, if there is one.
    ///
    /// # Errors
    /// Fails if there is no keychain, or it stays locked.
    pub fn get(&self, name: &str) -> Result<Option<String>, KeychainError> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(result) = self.in_test(|secrets| secrets.get(name).cloned()) {
            return result;
        }
        system::get(name)
    }

    /// Keeps a secret, in place of the one that had this name.
    ///
    /// # Errors
    /// Fails if there is no keychain, or it stays locked.
    pub fn set(&self, name: &str, secret: &str) -> Result<(), KeychainError> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(result) = self.in_test(|secrets| {
            secrets.insert(name.to_owned(), secret.to_owned());
        }) {
            return result;
        }
        system::set(name, secret)
    }

    /// Deletes the secret with this name. Having none is fine.
    ///
    /// # Errors
    /// Fails if there is no keychain, or it stays locked.
    pub fn remove(&self, name: &str) -> Result<(), KeychainError> {
        #[cfg(any(test, feature = "testing"))]
        if let Some(result) = self.in_test(|secrets| {
            secrets.remove(name);
        }) {
            return result;
        }
        system::remove(name)
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
mod system {
    #[cfg(target_os = "macos")]
    use apple_native_keyring_store::keychain::Store;
    use keyring_core::{Entry, Error, api::CredentialStoreApi};
    #[cfg(target_os = "windows")]
    use windows_native_keyring_store::Store;
    #[cfg(target_os = "linux")]
    use zbus_secret_service_keyring_store::Store;

    use super::{KeychainError, SERVICE};

    /// Connects anew each time, so that a keychain that wasn't ready can be tried again.
    fn entry(name: &str) -> Result<Entry, KeychainError> {
        let entry = Store::new().and_then(|store| store.build(SERVICE, name, None));
        entry.map_err(|e| reason(&e))
    }

    fn reason(error: &Error) -> KeychainError {
        KeychainError(error.to_string())
    }

    pub(super) fn get(name: &str) -> Result<Option<String>, KeychainError> {
        match entry(name)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(reason(&e)),
        }
    }

    pub(super) fn set(name: &str, secret: &str) -> Result<(), KeychainError> {
        entry(name)?.set_password(secret).map_err(|e| reason(&e))
    }

    pub(super) fn remove(name: &str) -> Result<(), KeychainError> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(reason(&e)),
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod system {
    use super::KeychainError;

    fn missing() -> KeychainError {
        KeychainError(format!(
            "{} doesn't know the one of this device yet",
            chesson_identity::NAME
        ))
    }

    pub(super) fn get(_: &str) -> Result<Option<String>, KeychainError> {
        Err(missing())
    }

    pub(super) fn set(_: &str, _: &str) -> Result<(), KeychainError> {
        Err(missing())
    }

    pub(super) fn remove(_: &str) -> Result<(), KeychainError> {
        Err(missing())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keeps_a_secret_until_it_is_removed(keychain: &Keychain, name: &str) {
        keychain.remove(name).unwrap();
        assert_eq!(keychain.get(name), Ok(None));
        keychain.set(name, "first").unwrap();
        keychain.set(name, "second").unwrap();
        assert_eq!(keychain.get(name).unwrap().as_deref(), Some("second"));
        keychain.remove(name).unwrap();
        assert_eq!(keychain.get(name), Ok(None));
    }

    // Verifies: NFR-SEC-03
    #[test]
    #[cfg_attr(
        target_os = "linux",
        ignore = "needs a desktop with a keychain, which CI's Linux doesn't have"
    )]
    fn the_system_keeps_a_secret_until_it_is_removed() {
        keeps_a_secret_until_it_is_removed(&Keychain::new(), "test");
    }

    #[test]
    fn the_keychain_in_memory_works_like_the_system() {
        let keychain = Keychain::in_memory();
        keeps_a_secret_until_it_is_removed(&keychain, "test");
        keychain.set_broken(true);
        assert_eq!(
            keychain.get("test").unwrap_err().to_string(),
            "The system's keychain can't be used: it is locked"
        );
    }
}
