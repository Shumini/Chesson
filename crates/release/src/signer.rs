//! The private key of the updates.

use std::{fmt, io::Cursor};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use minisign::{KeyAlgorithm, KeyPair, PublicKey, SecretKey, SecretKeyBox};

use crate::ReleaseError;

/// Signs packages like `tauri signer sign`, with a key from `tauri signer generate`.
pub struct Signer {
    public: PublicKey,
    secret: SecretKey,
}

impl fmt::Debug for Signer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Never the key itself.
        f.debug_struct("Signer").finish_non_exhaustive()
    }
}

impl Signer {
    /// Reads a private key as Tauri writes it.
    ///
    /// # Errors
    /// Fails if it isn't one, or the password is wrong.
    pub fn new(key: &str, password: String) -> Result<Self, ReleaseError> {
        let text = STANDARD
            .decode(key.trim())
            .ok()
            .and_then(|text| String::from_utf8(text).ok())
            .ok_or(ReleaseError::Key)?;
        // What minisign says isn't passed on, so that nothing of the key can get into a log.
        let secret = SecretKeyBox::from_string(&text)
            .and_then(|key| key.into_secret_key(Some(password)))
            .map_err(|_| ReleaseError::Key)?;
        let public = PublicKey::from_secret_key(&secret).map_err(|_| ReleaseError::Key)?;
        Ok(Self { public, secret })
    }

    /// A new key that is never used again.
    ///
    /// # Errors
    /// Fails if the system has no random numbers.
    pub fn throwaway() -> Result<Self, ReleaseError> {
        let KeyPair { pk, sk } = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
            .map_err(|_| ReleaseError::Key)?;
        Ok(Self {
            public: pk,
            secret: sk,
        })
    }

    /// The public half, as it is in `tauri.conf.json`.
    ///
    /// # Errors
    /// Fails if it can't be written as text.
    pub fn public_key(&self) -> Result<String, ReleaseError> {
        let key = self.public.to_box().map_err(|_| ReleaseError::Key)?;
        Ok(STANDARD.encode(key.to_string()))
    }

    /// Signs a package as this version of the app.
    pub(crate) fn sign(&self, package: &[u8], version: &str) -> Result<String, ReleaseError> {
        // The app trusts no version that isn't in here.
        let comment = format!("version:{version}");
        let signature = minisign::sign(
            Some(&self.public),
            &self.secret,
            Cursor::new(package),
            Some(&comment),
            None,
        );
        let signature = signature.map_err(|_| ReleaseError::Key)?;
        Ok(STANDARD.encode(signature.into_string()))
    }
}
