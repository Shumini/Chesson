//! What an update channel offers.

use std::{collections::BTreeMap, fs, io, path::Path};

use chesson_identity::REPOSITORY;
use chesson_updates::{Key, UpdateError};
use serde::{Deserialize, Serialize};

use crate::{Signer, packages};

/// The file beside the packages of a release. A channel offers the release with a copy of it.
pub const FILE: &str = "update.json";

/// Why a release can't be offered as an update.
#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    /// A file can't be read or written.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// A file has no meaning.
    #[error("{FILE} or tauri.conf.json can't be read: {0}")]
    Json(#[from] serde_json::Error),
    /// Holds the end of the names of these packages.
    #[error("there has to be exactly one package *{0}")]
    Packages(&'static str),
    /// Nothing is told about the key, because this gets into a log.
    #[error("the private key can't be used: it isn't one of Tauri's, or the password is wrong")]
    Key,
    /// Copies of the app wouldn't take it.
    #[error("{target}: the app refuses {name}: {reason}")]
    Refused {
        /// Which copies.
        target: &'static str,
        /// The package.
        name: String,
        /// What the app says.
        reason: UpdateError,
    },
    /// The file offers something else than the packages beside it.
    #[error("{FILE} doesn't offer version {0} for exactly the copies that it has packages for")]
    OtherVersion(String),
}

/// The form that Tauri's updater reads, with the size of each package.
#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    version: String,
    platforms: BTreeMap<String, Platform>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Platform {
    url: String,
    signature: String,
    size: usize,
}

/// Where the app downloads a package from.
fn address(version: &str, name: &str) -> String {
    format!("{REPOSITORY}/releases/download/v{version}/{name}")
}

/// The public half of the key for updates, from `tauri.conf.json`. `None` as long as there is no key.
///
/// # Errors
/// Fails if the file can't be read.
pub fn public_key(configuration: &Path) -> Result<Option<String>, ReleaseError> {
    let configuration: serde_json::Value = serde_json::from_slice(&fs::read(configuration)?)?;
    let key = configuration["plugins"]["updater"]["pubkey"].as_str();
    Ok(key.filter(|key| !key.is_empty()).map(str::to_owned))
}

/// Signs the packages in the folder, and writes [`FILE`] beside them.
///
/// # Errors
/// Fails if a package is missing, or if a file can't be read or written.
pub fn write(folder: &Path, version: &str, signer: &Signer) -> Result<(), ReleaseError> {
    let mut platforms = BTreeMap::new();
    for package in packages(folder)? {
        let bytes = fs::read(folder.join(&package.name))?;
        let platform = Platform {
            url: address(version, &package.name),
            signature: signer.sign(&bytes, version)?,
            size: bytes.len(),
        };
        for target in package.targets {
            platforms.insert((*target).to_owned(), platform.clone());
        }
    }
    let version = version.to_owned();
    let manifest = serde_json::to_vec_pretty(&Manifest { version, platforms })?;
    Ok(fs::write(folder.join(FILE), manifest)?)
}

/// Makes sure that every copy of the app takes its package from the folder, as [`FILE`] there offers it.
///
/// # Errors
/// Fails if one doesn't, or if the file offers another version.
pub fn check(folder: &Path, version: &str, public_key: &str) -> Result<(), ReleaseError> {
    let file = fs::read(folder.join(FILE))?;
    let manifest: Manifest = serde_json::from_slice(&file)?;
    let key = Key::new(public_key).ok_or(ReleaseError::Key)?;
    let mut targets = 0;
    for package in packages(folder)? {
        let bytes = fs::read(folder.join(&package.name))?;
        for target in package.targets {
            targets += 1;
            let url = manifest
                .platforms
                .get(*target)
                .map(|platform| &platform.url);
            if url != Some(&address(version, &package.name)) {
                return Err(ReleaseError::OtherVersion(version.to_owned()));
            }
            chesson_updates::check(&file, target, &bytes, &key).map_err(|reason| {
                ReleaseError::Refused {
                    target,
                    name: package.name.clone(),
                    reason,
                }
            })?;
        }
    }
    if manifest.version != version || manifest.platforms.len() != targets {
        return Err(ReleaseError::OtherVersion(version.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use minisign::{KeyAlgorithm, KeyPair};
    use tempfile::TempDir;

    use super::*;

    const NAMES: [&str; 11] = [
        "Chesson_0.2.0_x64-setup.exe",
        "Chesson_0.2.0_arm64-setup.exe",
        "Chesson_0.2.0_x64_en-US.msi",
        "Chesson_0.2.0_arm64_en-US.msi",
        "Chesson_0.2.0_universal.app.tar.gz",
        "Chesson_0.2.0_amd64.AppImage",
        "Chesson_0.2.0_aarch64.AppImage",
        "Chesson_0.2.0_amd64.deb",
        "Chesson_0.2.0_arm64.deb",
        "Chesson-0.2.0-1.x86_64.rpm",
        "Chesson-0.2.0-1.aarch64.rpm",
    ];

    fn release() -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        for name in NAMES {
            fs::write(folder.path().join(name), name).unwrap();
        }
        // Those who download it by hand get these too.
        fs::write(folder.path().join("Chesson_0.2.0_universal.dmg"), "").unwrap();
        folder
    }

    // Verifies: NFR-SEC-04, FR-LIC-05
    #[test]
    fn the_app_takes_what_was_signed_and_nothing_else() {
        let folder = release();
        let signer = Signer::throwaway().unwrap();
        let key = signer.public_key().unwrap();
        write(folder.path(), "0.2.0", &signer).unwrap();
        check(folder.path(), "0.2.0", &key).unwrap();

        let other = Signer::throwaway().unwrap().public_key().unwrap();
        let refused = check(folder.path(), "0.2.0", &other);
        assert!(matches!(refused, Err(ReleaseError::Refused { .. })));
        let other_version = check(folder.path(), "0.2.1", &key);
        assert!(matches!(other_version, Err(ReleaseError::OtherVersion(_))));
        fs::write(folder.path().join(NAMES[7]), "changed").unwrap();
        let refused = check(folder.path(), "0.2.0", &key);
        assert!(matches!(
            refused,
            Err(ReleaseError::Refused {
                target: "linux-x86_64-deb",
                ..
            })
        ));
    }

    #[test]
    fn each_kind_of_package_is_there_once() {
        let folder = release();
        assert_eq!(packages(folder.path()).unwrap().len(), NAMES.len());
        fs::write(folder.path().join("Chesson_0.1.0_amd64.deb"), "").unwrap();
        let twice = packages(folder.path());
        assert!(matches!(twice, Err(ReleaseError::Packages("_amd64.deb"))));
        fs::remove_file(folder.path().join("Chesson_0.1.0_amd64.deb")).unwrap();
        fs::remove_file(folder.path().join(NAMES[1])).unwrap();
        let missing = packages(folder.path());
        assert!(matches!(
            missing,
            Err(ReleaseError::Packages("_arm64-setup.exe"))
        ));
    }

    #[test]
    fn a_key_needs_its_password() {
        let pair =
            KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some("secret".into()));
        let key = pair.unwrap().sk.to_box(None).unwrap().into_string();
        let key = STANDARD.encode(key);
        assert!(Signer::new(&key, "secret".into()).is_ok());
        for (key, password) in [(&*key, "wrong"), ("not a key", "secret"), ("", "")] {
            let failure = Signer::new(key, password.into()).err();
            assert!(matches!(failure, Some(ReleaseError::Key)));
        }
    }

    #[test]
    fn the_configuration_says_which_key_the_app_trusts() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tauri.conf.json");
        let read = |key: &str| {
            fs::write(
                &file,
                format!(r#"{{ "plugins": {{ "updater": {{ "pubkey": "{key}" }} }} }}"#),
            )
            .unwrap();
            public_key(&file).unwrap()
        };
        assert_eq!(read(""), None);
        assert_eq!(read("abc").as_deref(), Some("abc"));
    }
}
