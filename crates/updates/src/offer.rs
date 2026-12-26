//! What a channel offers.
//!
//! Its file has the form that Tauri's updater reads, because that installs the package. The file isn't signed. All that
//! somebody who changes it can do is to keep an update back: a package is checked against the signature that is in here,
//! and that against the key in the app.

use std::collections::HashMap;

use chesson_identity::REPOSITORY;
use chesson_net::ProjectFile;
use semver::Version;
use serde::Deserialize;
use serde_json::Value;

use crate::{Key, UpdateError};

/// More than any package has. Whoever changes the file could fill the disk otherwise.
const MAX_SIZE: u64 = 1 << 30;

#[derive(Deserialize)]
struct Manifest {
    version: Version,
    platforms: HashMap<String, Platform>,
}

#[derive(Deserialize)]
struct Platform {
    url: String,
    signature: String,
    size: u64,
}

/// The file of a channel can't be read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Senseless;

/// An update for this copy of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) version: Version,
    pub(crate) signature: String,
    pub(crate) size: u64,
    release: String,
    name: String,
    /// The whole file, for Tauri's updater.
    pub(crate) manifest: Value,
}

impl Offer {
    /// Reads what a channel offers for this kind of copy. `None` if it has nothing for it.
    ///
    /// # Errors
    /// Fails if the file makes no sense.
    pub(crate) fn read(file: &[u8], target: &str) -> Result<Option<Self>, Senseless> {
        let manifest: Value = serde_json::from_slice(file).map_err(|_| Senseless)?;
        let mut parsed: Manifest =
            serde_json::from_value(manifest.clone()).map_err(|_| Senseless)?;
        let Some(platform) = parsed.platforms.remove(target) else {
            return Ok(None);
        };
        let place = platform.url.strip_prefix(REPOSITORY);
        let (release, name) = place
            .and_then(|place| place.strip_prefix("/releases/download/"))
            .and_then(|place| place.split_once('/'))
            .filter(|(release, name)| is_name(release) && is_name(name))
            .ok_or(Senseless)?;
        if !(1..=MAX_SIZE).contains(&platform.size) {
            return Err(Senseless);
        }
        Ok(Some(Self {
            version: parsed.version,
            size: platform.size,
            release: release.to_owned(),
            name: name.to_owned(),
            signature: platform.signature,
            manifest,
        }))
    }

    pub(crate) fn file(&self) -> ProjectFile<'_> {
        ProjectFile {
            release: &self.release,
            name: &self.name,
        }
    }
}

/// What a copy of the app makes of the file of a channel and the package that it offers. For the tool that makes
/// releases, so that it asks the app itself.
///
/// # Errors
/// Fails if the app would refuse the package, or gets none.
pub fn check(file: &[u8], target: &str, package: &[u8], key: &Key) -> Result<(), UpdateError> {
    let offer = Offer::read(file, target).map_err(|_| UpdateError::Unreadable)?;
    let offer = offer.ok_or(UpdateError::Unreadable)?;
    let is_whole = offer.size == package.len() as u64;
    if is_whole && key.has_signed(package, &offer.signature, &offer.version) {
        Ok(())
    } else {
        Err(UpdateError::NotOurs)
    }
}

/// Whether it is one plain name, which can't lead to another place.
fn is_name(text: &str) -> bool {
    let is_plain = |b: u8| b.is_ascii_alphanumeric() || b"._-+~".contains(&b);
    text.bytes().all(is_plain) && text.bytes().any(|b| b != b'.')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(url: &str, size: u64) -> Result<Option<Offer>, Senseless> {
        let platform = json!({ "url": url, "signature": "s", "size": size });
        let manifest = json!({ "version": "1.2.3", "platforms": { "linux": platform } });
        Offer::read(manifest.to_string().as_bytes(), "linux")
    }

    #[test]
    fn a_package_is_one_of_the_project() {
        let good = format!("{REPOSITORY}/releases/download/v1.2.3/app_1.2.3.AppImage");
        let offer = read(&good, 5).unwrap().unwrap();
        assert_eq!(offer.version, Version::new(1, 2, 3));
        let (release, name) = ("v1.2.3", "app_1.2.3.AppImage");
        assert_eq!(offer.file(), ProjectFile { release, name });
        for bad in [
            "https://example.org/releases/download/v1.2.3/app",
            &format!("{REPOSITORY}x/releases/download/v1.2.3/app"),
            &format!("{REPOSITORY}/releases/download/v1.2.3/../../app"),
            &format!("{REPOSITORY}/releases/download/../app"),
            &format!("{REPOSITORY}/releases/download/v1.2.3/a%2Fb"),
            &format!("{REPOSITORY}/releases/download/v1.2.3/"),
            &format!("{REPOSITORY}/releases/download/v1.2.3"),
        ] {
            assert_eq!(read(bad, 5), Err(Senseless), "{bad}");
        }
        assert_eq!(read(&good, 0), Err(Senseless));
        assert_eq!(read(&good, MAX_SIZE + 1), Err(Senseless));
    }

    #[test]
    fn a_channel_may_have_nothing_for_this_copy() {
        let manifest = json!({ "version": "1.2.3", "platforms": {} }).to_string();
        assert_eq!(Offer::read(manifest.as_bytes(), "linux"), Ok(None));
        assert_eq!(Offer::read(b"{}", "linux"), Err(Senseless));
        assert_eq!(Offer::read(b"<html>", "linux"), Err(Senseless));
    }
}
