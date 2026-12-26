//! Who an update has to come from.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use minisign_verify::{PublicKey, Signature};
use semver::Version;

/// The public half of the key that updates are signed with.
#[derive(Debug, Clone)]
pub struct Key(PublicKey);

impl Key {
    /// Reads the key in the form that Tauri has it in its configuration. `None` if it isn't one, for example because
    /// there is none yet.
    pub fn new(text: &str) -> Option<Self> {
        Some(Self(PublicKey::decode(&unpacked(text)?).ok()?))
    }

    /// Whether the package was signed as this version of the app. The signature names the version, so that an old
    /// package can't be offered as a new one.
    pub(crate) fn has_signed(&self, package: &[u8], signature: &str, version: &Version) -> bool {
        let Some(signature) = unpacked(signature).and_then(|text| Signature::decode(&text).ok())
        else {
            return false;
        };
        // The comment can only be trusted once the signature was checked.
        self.0.verify(package, &signature, false).is_ok()
            && signature
                .trusted_comment()
                .split('\t')
                .find_map(|field| field.strip_prefix("version:"))
                .is_some_and(|signed| Version::parse(signed).is_ok_and(|signed| signed == *version))
    }
}

/// Tauri keeps the files of minisign in base64.
fn unpacked(text: &str) -> Option<String> {
    String::from_utf8(STANDARD.decode(text.trim()).ok()?).ok()
}
