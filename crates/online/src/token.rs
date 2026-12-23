//! The player's personal token for Lichess, which then sends their games faster (FR-IMP-03).
//!
//! The token itself is only in the system's keychain and in the memory of the running app (NFR-SEC-03). The library
//! only notes that there is one, because the system may ask to unlock the keychain, and nobody should see that who
//! never gave a token.

use std::sync::{Mutex, MutexGuard, PoisonError};

use chesson_import::Cancel;
use chesson_net::{Client, Request, Site, Token, TokenUse};
use chesson_secrets::{Keychain, KeychainError};
use chesson_store::{Store, StoreError};

use crate::{OnlineError, ask::ask_once};

const SITE: Site = Site::Lichess;
/// Its name in the keychain.
const NAME: &str = "lichess-token";
/// Notes in the library that the keychain has it.
const SETTING: &str = "lichess_token";

/// How it is going with the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenState {
    /// There is none.
    None,
    /// Lichess gets it with every request.
    Sent,
    /// Lichess no longer takes it, because it ran out or the player withdrew it there. The games come without it.
    Refused,
    /// The keychain has it, but can't be read now, for this reason.
    Unreadable(String),
}

/// Why a token was not taken.
#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    /// Lichess doesn't take it.
    #[error("Lichess doesn't know this token. Copy the whole token, or make a new one.")]
    Unknown,
    /// Lichess could not be asked, or the player no longer wants to add it.
    #[error(transparent)]
    Online(#[from] OnlineError),
    /// The keychain didn't take it.
    #[error(transparent)]
    Keychain(#[from] KeychainError),
}

/// Keeps the token for Lichess, and lets the client send it.
#[allow(
    missing_debug_implementations,
    reason = "nothing here should be printed"
)]
pub struct LichessToken {
    client: Client,
    keychain: Keychain,
    /// Held while the token changes, so that the client and the keychain have the same one in the end.
    turn: Mutex<()>,
    /// Why the keychain could not be read.
    unreadable: Mutex<Option<String>>,
}

impl LichessToken {
    /// Nothing is read yet.
    pub fn new(client: Client, keychain: Keychain) -> Self {
        Self {
            client,
            keychain,
            turn: Mutex::default(),
            unreadable: Mutex::default(),
        }
    }

    /// Whether the player gave a token, as the library remembers it.
    ///
    /// # Errors
    /// Fails if the library can't be read.
    pub fn is_noted(store: &Store) -> Result<bool, StoreError> {
        Ok(store.setting(SETTING)?.as_deref() == Some("1"))
    }

    /// Notes in the library whether there is a token. Do this before [`keep`](Self::keep), so that one in the keychain is
    /// never forgotten.
    ///
    /// # Errors
    /// Fails if the library can't be written.
    pub fn note(store: &mut Store, is_there: bool) -> Result<(), StoreError> {
        store.set_setting(SETTING, if is_there { "1" } else { "0" })
    }

    /// Gets the token from the keychain, if the client has none. This waits while the system asks the player to unlock
    /// it. Call it only if a token [is noted](Self::is_noted).
    pub fn load(&self) {
        let _turn = lock(&self.turn);
        if self.client.token_use(SITE) != TokenUse::None {
            return;
        }
        let unreadable = match self.keychain.get(NAME) {
            Ok(token) => {
                self.client
                    .set_token(SITE, token.as_deref().and_then(Token::new));
                None
            }
            Err(e) => Some(e.to_string()),
        };
        *lock(&self.unreadable) = unreadable;
    }

    /// How it is going with the token.
    pub fn state(&self) -> TokenState {
        match self.client.token_use(SITE) {
            TokenUse::Sent => TokenState::Sent,
            TokenUse::Refused => TokenState::Refused,
            TokenUse::None => {
                let unreadable = lock(&self.unreadable).clone();
                unreadable.map_or(TokenState::None, TokenState::Unreadable)
            }
        }
    }

    /// Asks Lichess whether it knows what the player pasted.
    ///
    /// # Errors
    /// Fails if it doesn't, or can't be reached.
    pub fn check(&self, text: &str, cancel: &Cancel) -> Result<Token, TokenError> {
        let token = Token::new(text).ok_or(TokenError::Unknown)?;
        let request = Request::new(SITE, "/api/account", "application/json");
        let answer = ask_once(&self.client, request.with_token(token.clone()), cancel)?;
        match answer.status {
            200 => Ok(token),
            401 | 403 => Err(TokenError::Unknown),
            status => Err(OnlineError::Site {
                site: SITE,
                reason: format!("it answered with error {status}"),
            }
            .into()),
        }
    }

    /// Puts a token in the keychain, in place of the one before, and uses it from now on.
    ///
    /// # Errors
    /// Fails if the keychain can't be written, or if the player cancelled while the system asked them to unlock it. Then
    /// everything is as before.
    pub fn keep(&self, token: Token, cancel: &Cancel) -> Result<(), TokenError> {
        let _turn = lock(&self.turn);
        let before = self.keychain.get(NAME)?;
        if !cancel.is_cancelled() {
            self.keychain.set(NAME, token.secret())?;
        }
        if cancel.is_cancelled() {
            match before {
                Some(before) => self.keychain.set(NAME, &before),
                None => self.keychain.remove(NAME),
            }?;
            return Err(OnlineError::Cancelled.into());
        }
        self.client.set_token(SITE, Some(token));
        *lock(&self.unreadable) = None;
        Ok(())
    }

    /// Deletes the token from the keychain, and no longer uses it.
    ///
    /// # Errors
    /// Fails if the keychain can't be written. The token is no longer used then either, but may still be there.
    pub fn remove(&self) -> Result<(), KeychainError> {
        let _turn = lock(&self.turn);
        self.client.set_token(SITE, None);
        *lock(&self.unreadable) = None;
        self.keychain.remove(NAME)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use chesson_net::testing::{Reply, Server};

    use super::*;

    fn lichess() -> Server {
        Server::start(|request| match request.header("authorization") {
            Some("Bearer lip_good") | None => Reply::new(200, "{}"),
            Some("Bearer lip_broken") => Reply::new(500, ""),
            Some(_) => Reply::new(401, r#"{"error": "No such token"}"#),
        })
    }

    fn keep(token: &LichessToken, text: &str) -> Result<(), TokenError> {
        token.keep(Token::new(text).unwrap(), &Cancel::default())
    }

    // Verifies: FR-IMP-03
    #[test]
    fn only_a_token_that_lichess_knows_is_taken() {
        let server = lichess();
        let token = LichessToken::new(server.client(SITE), Keychain::in_memory());
        let check = |text| token.check(text, &Cancel::default());
        assert_eq!(
            check(" lip_good ").unwrap(),
            Token::new("lip_good").unwrap()
        );
        assert!(matches!(check("lip_old"), Err(TokenError::Unknown)));
        assert!(matches!(check("lip_broken"), Err(TokenError::Online(_))));
        let asked = server.received();
        assert!(asked.iter().all(|request| request.path == "/api/account"));
        assert!(matches!(check("two words"), Err(TokenError::Unknown)));
        assert_eq!(server.received().len(), 3);
        assert_eq!(token.state(), TokenState::None);
    }

    // Verifies: FR-IMP-03, NFR-SEC-03
    #[test]
    fn the_token_is_kept_in_the_keychain_until_it_is_removed() {
        let server = lichess();
        let keychain = Keychain::in_memory();
        let start = || {
            let token = LichessToken::new(server.client(SITE), keychain.clone());
            token.load();
            token
        };
        let first = start();
        assert_eq!(first.state(), TokenState::None);
        keep(&first, "lip_good").unwrap();
        assert_eq!(first.state(), TokenState::Sent);

        assert_eq!(start().state(), TokenState::Sent);
        start().remove().unwrap();
        assert_eq!(start().state(), TokenState::None);
        assert_eq!(keychain.get(NAME), Ok(None));
    }

    #[test]
    fn a_keychain_that_is_locked_says_so_and_can_be_tried_again() {
        let keychain = Keychain::in_memory();
        let client = lichess().client(SITE);
        let start = || LichessToken::new(client.clone(), keychain.clone());
        keychain.set_broken(true);
        let token = start();
        let failed = keep(&token, "lip_good");
        assert!(matches!(failed, Err(TokenError::Keychain(_))));
        assert_eq!(token.state(), TokenState::None);

        keychain.set_broken(false);
        keep(&token, "lip_good").unwrap();
        client.set_token(SITE, None);
        keychain.set_broken(true);
        let token = start();
        token.load();
        assert!(matches!(token.state(), TokenState::Unreadable(_)));
        keychain.set_broken(false);
        token.load();
        assert_eq!(token.state(), TokenState::Sent);

        keychain.set_broken(true);
        token.remove().unwrap_err();
        assert_eq!(token.state(), TokenState::None);
    }

    #[test]
    fn a_token_that_is_cancelled_is_not_kept() {
        let keychain = Keychain::in_memory();
        let token = LichessToken::new(lichess().client(SITE), keychain.clone());
        let cancelled = Cancel::default();
        cancelled.cancel();
        let keep_cancelled = || token.keep(Token::new("lip_good").unwrap(), &cancelled);
        keep_cancelled().unwrap_err();
        assert_eq!(keychain.get(NAME), Ok(None));
        keep(&token, "lip_first").unwrap();
        keep_cancelled().unwrap_err();
        assert_eq!(keychain.get(NAME).unwrap().as_deref(), Some("lip_first"));
        assert_eq!(token.state(), TokenState::Sent);
    }

    #[test]
    fn the_library_notes_only_that_there_is_one() {
        let mut store = Store::open_in_memory().unwrap();
        assert!(!LichessToken::is_noted(&store).unwrap());
        LichessToken::note(&mut store, true).unwrap();
        assert!(LichessToken::is_noted(&store).unwrap());
        LichessToken::note(&mut store, false).unwrap();
        assert!(!LichessToken::is_noted(&store).unwrap());
    }
}
