//! The player's personal token for Lichess, which then sends their games faster (FR-IMP-03).
//!
//! The token itself is only in the system's keychain and in the memory of the running app (NFR-SEC-03). The library
//! only notes that there is one, because the system may ask to unlock the keychain, and nobody should see that who
//! never gave a token.

use std::sync::{Mutex, PoisonError};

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

/// Why a token was not kept.
#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    /// Lichess doesn't take it.
    #[error("Lichess doesn't know this token. Copy the whole token, or make a new one.")]
    Unknown,
    /// Lichess could not be asked.
    #[error(transparent)]
    Online(#[from] OnlineError),
}

/// Keeps the token for Lichess, and lets the client send it.
#[allow(
    missing_debug_implementations,
    reason = "nothing here should be printed"
)]
pub struct LichessToken {
    client: Client,
    keychain: Keychain,
    /// Why the keychain could not be read.
    unreadable: Mutex<Option<String>>,
}

impl LichessToken {
    /// Nothing is read yet.
    pub fn new(client: Client, keychain: Keychain) -> Self {
        Self {
            client,
            keychain,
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

    /// Notes in the library whether there is a token. Do this before [`keep`](Self::keep), and after
    /// [`remove`](Self::remove), so that one in the keychain is never forgotten.
    ///
    /// # Errors
    /// Fails if the library can't be written.
    pub fn note(store: &mut Store, is_there: bool) -> Result<(), StoreError> {
        store.set_setting(SETTING, if is_there { "1" } else { "0" })
    }

    /// Gets the token from the keychain. This waits while the system asks the player to unlock it. Call it only if one
    /// [is noted](Self::is_noted).
    pub fn load(&self) {
        let unreadable = match self.keychain.get(NAME) {
            Ok(token) => {
                // The player may have given another one while the system asked.
                if self.client.token_use(SITE) == TokenUse::None {
                    self.client
                        .set_token(SITE, token.as_deref().and_then(Token::new));
                }
                None
            }
            Err(e) => Some(e.to_string()),
        };
        self.set_unreadable(unreadable);
    }

    /// How it is going with the token.
    pub fn state(&self) -> TokenState {
        match self.client.token_use(SITE) {
            TokenUse::Sent => TokenState::Sent,
            TokenUse::Refused => TokenState::Refused,
            TokenUse::None => {
                let unreadable = self.unreadable.lock();
                let unreadable = unreadable.unwrap_or_else(PoisonError::into_inner);
                unreadable
                    .clone()
                    .map_or(TokenState::None, TokenState::Unreadable)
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
    /// Fails if the keychain can't be written, and then uses the one before.
    pub fn keep(&self, token: Token) -> Result<(), KeychainError> {
        self.keychain.set(NAME, token.secret())?;
        self.client.set_token(SITE, Some(token));
        self.set_unreadable(None);
        Ok(())
    }

    /// Deletes the token from the keychain, and no longer uses it.
    ///
    /// # Errors
    /// Fails if the keychain can't be written. The token is no longer used then either.
    pub fn remove(&self) -> Result<(), KeychainError> {
        self.client.set_token(SITE, None);
        let removed = self.keychain.remove(NAME);
        self.set_unreadable(removed.as_ref().err().map(ToString::to_string));
        removed
    }

    fn set_unreadable(&self, reason: Option<String>) {
        let mut unreadable = self
            .unreadable
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *unreadable = reason;
    }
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
        first.keep(Token::new("lip_good").unwrap()).unwrap();
        assert_eq!(first.state(), TokenState::Sent);

        assert_eq!(start().state(), TokenState::Sent);
        start().remove().unwrap();
        assert_eq!(start().state(), TokenState::None);
        assert_eq!(keychain.get(NAME), Ok(None));
    }

    #[test]
    fn a_keychain_that_is_locked_says_so() {
        let keychain = Keychain::in_memory();
        let token = LichessToken::new(lichess().client(SITE), keychain.clone());
        keychain.set_broken(true);
        token.keep(Token::new("lip_good").unwrap()).unwrap_err();
        assert_eq!(token.state(), TokenState::None);
        token.load();
        assert!(matches!(token.state(), TokenState::Unreadable(_)));

        keychain.set_broken(false);
        token.keep(Token::new("lip_good").unwrap()).unwrap();
        keychain.set_broken(true);
        token.remove().unwrap_err();
        assert!(matches!(token.state(), TokenState::Unreadable(_)));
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
