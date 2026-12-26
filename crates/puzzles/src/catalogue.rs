//! The list of the packs that can be downloaded. It is signed, so only the owner of the project's key can offer a pack
//! (NFR-SEC-06), and it has the hash of each pack, so what it says about them holds for the files.

use std::fmt;

use aws_lc_rs::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use chesson_identity::NAME;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::format::{FORMAT, PackName, Version};

/// The name of its file.
pub const CATALOGUE: &str = "catalogue.json";

/// Signed together with the list, so that a signature for something else never fits.
const CONTEXT: &str = "Chesson puzzle packs\n";

/// A pack that can be downloaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    /// Which pack it is.
    pub pack: PackName,
    /// Its version.
    pub version: Version,
    /// The version of its tables ([`FORMAT`]).
    pub format: i32,
    /// How many puzzles it has.
    pub puzzles: u32,
    /// The name of the file to download: the pack, compressed with Zstandard.
    pub file: String,
    /// The size of that file in bytes.
    pub size: u64,
    /// The SHA-256 of that file.
    pub sha256: String,
    /// The size in bytes once unpacked.
    pub unpacked_size: u64,
}

/// Why a list is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CatalogueError {
    /// The key is not an Ed25519 key.
    #[error("the key is not an Ed25519 key")]
    Key,
    /// It isn't signed, or with another key, or it was changed afterwards.
    #[error("the list of puzzle packs is not signed by {NAME}")]
    Signature,
    /// It is signed, but has another form.
    #[error("the list of puzzle packs has a form that this version doesn't know")]
    Form,
}

/// Checks signatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicKey(pub [u8; 32]);

impl PublicKey {
    /// The key of this project. The owner keeps the other half, which signs packs (docs/specs/rated-puzzles.md).
    pub const CHESSON: Self = Self([
        0xcb, 0x85, 0x61, 0xa5, 0xf1, 0x4f, 0xa8, 0xf3, 0x48, 0x53, 0x66, 0x14, 0x88, 0x14, 0x74,
        0xb8, 0xdd, 0x63, 0x0b, 0xab, 0x4e, 0x6d, 0x2b, 0x7b, 0xf5, 0xa2, 0xb6, 0x7a, 0x84, 0xee,
        0xe0, 0xd4,
    ]);
}

/// Makes signatures. Only the maintainer's tool and tests have one.
pub struct SigningKey(Ed25519KeyPair);

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SigningKey")
    }
}

impl SigningKey {
    /// Reads the private key from PKCS#8, as in what `openssl genpkey -algorithm ed25519` writes.
    ///
    /// # Errors
    /// Fails if it is another kind of key.
    pub fn from_pkcs8(key: &[u8]) -> Result<Self, CatalogueError> {
        let pair = Ed25519KeyPair::from_pkcs8(key).map_err(|_| CatalogueError::Key)?;
        Ok(Self(pair))
    }

    /// The key that checks what this one signs.
    ///
    /// # Errors
    /// Never fails for an Ed25519 key.
    pub fn public(&self) -> Result<PublicKey, CatalogueError> {
        let key = self.0.public_key().as_ref().try_into();
        key.map(PublicKey).map_err(|_| CatalogueError::Key)
    }
}

/// The file. The list is a text in it, so that the signature is of exactly these bytes.
#[derive(Serialize, Deserialize)]
struct Signed {
    signature: String,
    catalogue: String,
}

/// Writes the list with its signature.
pub fn sign(offers: &[Offer], key: &SigningKey) -> String {
    let catalogue = serde_json::json!({ "packs": offers }).to_string();
    let signature = key.0.sign(format!("{CONTEXT}{catalogue}").as_bytes());
    let signed = Signed {
        signature: to_hex(signature.as_ref()),
        catalogue,
    };
    // Two texts can always be written as JSON.
    serde_json::to_string_pretty(&signed).unwrap_or_default() + "\n"
}

/// Reads the list, if it was signed with the other half of this key. Leaves out packs that this version of the app
/// can't open.
///
/// # Errors
/// Fails if the signature isn't right, whatever else is in the file.
pub fn read(file: &[u8], key: &PublicKey) -> Result<Vec<Offer>, CatalogueError> {
    let mut offers = read_all(file, key)?;
    offers.retain(|offer| offer.format == FORMAT);
    Ok(offers)
}

/// Reads the list with the packs for other versions of the app too, for the maintainer's tool.
///
/// # Errors
/// As for [`read`].
pub fn read_all(file: &[u8], key: &PublicKey) -> Result<Vec<Offer>, CatalogueError> {
    let signed: Signed = serde_json::from_slice(file).map_err(|_| CatalogueError::Signature)?;
    let signature = from_hex(&signed.signature).ok_or(CatalogueError::Signature)?;
    UnparsedPublicKey::new(&ED25519, key.0)
        .verify(
            format!("{CONTEXT}{}", signed.catalogue).as_bytes(),
            &signature,
        )
        .map_err(|_| CatalogueError::Signature)?;
    let mut list: Value =
        serde_json::from_str(&signed.catalogue).map_err(|_| CatalogueError::Form)?;
    let Value::Array(packs) = list["packs"].take() else {
        return Err(CatalogueError::Form);
    };
    // A later version of the app may know packs that this one doesn't.
    let offers = packs
        .into_iter()
        .filter_map(|pack| serde_json::from_value(pack).ok());
    Ok(offers.collect())
}

/// Writes bytes as in the output of `sha256sum`.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    use fmt::Write;
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a text never fails.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u32>> = text.chars().map(|digit| digit.to_digit(16)).collect();
    let pairs = digits?;
    let bytes = pairs.chunks(2).map(|pair| match pair {
        [high, low] => u8::try_from(high * 16 + low).ok(),
        _ => None,
    });
    bytes.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::key;

    fn offer(pack: PackName, format: i32) -> Offer {
        Offer {
            pack,
            version: Version::new("2026-12-01").unwrap(),
            format,
            puzzles: 300_000,
            file: "puzzles-starter-2026-12-01.sqlite.zst".to_owned(),
            size: 21_972_629,
            sha256: "00ff".to_owned(),
            unpacked_size: 85_307_392,
        }
    }

    // Verifies: NFR-SEC-06
    #[test]
    fn only_a_list_with_the_right_signature_is_read() {
        let (key, public) = key();
        let offers = [offer(PackName::Starter, FORMAT)];
        let signed = sign(&offers, &key);
        assert_eq!(read(signed.as_bytes(), &public).unwrap(), offers);

        let changed = signed.replace("21972629", "21972630");
        assert_ne!(changed, signed);
        let (_, other) = crate::testing::key();
        assert_ne!(other, public);
        let refused = Err(CatalogueError::Signature);
        assert_eq!(read(changed.as_bytes(), &public), refused);
        assert_eq!(read(signed.as_bytes(), &other), refused);
        // The list alone, without its signature.
        for file in [
            r#"{"packs": []}"#,
            r#"{"signature": "", "catalogue": "{\"packs\": []}"}"#,
            r#"{"signature": "0", "catalogue": "{\"packs\": []}"}"#,
            "",
        ] {
            assert_eq!(read(file.as_bytes(), &public), refused, "{file}");
        }
    }

    #[test]
    fn a_pack_for_a_later_version_of_the_app_is_left_out() {
        let (key, public) = key();
        let offers = [
            offer(PackName::Starter, FORMAT + 1),
            offer(PackName::Full, FORMAT),
        ];
        let signed = sign(&offers, &key);
        assert_eq!(read(signed.as_bytes(), &public).unwrap(), offers[1..]);
        assert_eq!(read_all(signed.as_bytes(), &public).unwrap(), offers);
    }

    #[test]
    fn a_key_of_another_kind_is_refused() {
        assert_eq!(
            SigningKey::from_pkcs8(b"key").unwrap_err(),
            CatalogueError::Key
        );
    }
}
