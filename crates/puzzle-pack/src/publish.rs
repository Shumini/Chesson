//! Adds a pack to the signed list that the app reads.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use chesson_puzzles::{CATALOGUE, CatalogueError, Offer, PublicKey, SigningKey, read_all, sign};
use rustls_pki_types::{PrivatePkcs8KeyDer, pem::PemObject};
use thiserror::Error;

use crate::hashed::Hashed;

/// Why the list was not signed.
#[derive(Debug, Error)]
pub enum PublishError {
    /// The key can't be read, or the list from before can't be trusted.
    #[error(transparent)]
    Catalogue(#[from] CatalogueError),
    /// The key is not the other half of the one in the app, which would refuse what it signs.
    #[error("the app doesn't take what this key signs")]
    OtherKey,
    /// The folder has no manifest, or more than one.
    #[error("{0} should have one pack with its manifest")]
    Manifest(PathBuf),
    /// The pack is not what its manifest says.
    #[error("{0} is not what its manifest says")]
    Pack(PathBuf),
    /// A newer version of the pack is in the list already.
    #[error("the list has {0}, which is newer")]
    Older(String),
    /// The same version of the pack is in the list with other contents. Nobody who has it would get this one.
    #[error("the list has another {0}. Publish it once Lichess has a newer database")]
    Changed(String),
    /// A file can't be read or written.
    #[error("{path}: {error}")]
    File {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        error: io::Error,
    },
}

/// Writes `catalogue.json` into the folder of a pack that [`build`](crate::build) made. The list has this pack, and
/// besides it the others of `before`, the list that is published now.
///
/// `key` is the private key as PEM, and `public` the half that the app has. Returns the file.
///
/// # Errors
/// Fails if the app couldn't take the result, and if a file can't be read or written.
pub fn publish(
    folder: &Path,
    before: Option<&[u8]>,
    key: &str,
    public: &PublicKey,
) -> Result<PathBuf, PublishError> {
    let key = PrivatePkcs8KeyDer::from_pem_slice(key.as_bytes())
        .map_err(|_| CatalogueError::Key)
        .and_then(|key| SigningKey::from_pkcs8(key.secret_pkcs8_der()))?;
    if key.public()? != *public {
        return Err(PublishError::OtherKey);
    }
    let offer = offer(folder)?;
    let mut offers = before.map_or(Ok(Vec::new()), |list| read_all(list, public))?;
    // Versions of the app that know only an older format keep their pack.
    let is_same = |old: &Offer| (old.pack, old.format) == (offer.pack, offer.format);
    if let Some(old) = offers.iter().find(|old| is_same(old)) {
        if old.version > offer.version {
            return Err(PublishError::Older(old.file.clone()));
        }
        if old.version == offer.version && old.sha256 != offer.sha256 {
            return Err(PublishError::Changed(old.file.clone()));
        }
    }
    offers.retain(|old| !is_same(old));
    offers.push(offer);
    let list = sign(&offers, &key);
    let path = folder.join(CATALOGUE);
    fs::write(&path, list).map_err(failed(&path))?;
    Ok(path)
}

/// Reads the one manifest in the folder, and checks the pack against it.
fn offer(folder: &Path) -> Result<Offer, PublishError> {
    let files = fs::read_dir(folder).map_err(failed(folder))?;
    let mut offers = files.filter_map(|file| {
        let path = file.ok()?.path();
        let is_manifest = path.extension()? == "json" && path.file_name()? != CATALOGUE;
        serde_json::from_slice::<Offer>(&fs::read(is_manifest.then_some(path)?).ok()?).ok()
    });
    let (Some(offer), None) = (offers.next(), offers.next()) else {
        return Err(PublishError::Manifest(folder.to_owned()));
    };
    let path = folder.join(&offer.file);
    let mut file = Hashed::new(File::open(&path).map_err(failed(&path))?);
    let size = io::copy(&mut file, &mut io::sink()).map_err(failed(&path))?;
    if (size, file.finish().1) != (offer.size, offer.sha256.clone()) {
        return Err(PublishError::Pack(path));
    }
    Ok(offer)
}

fn failed(path: &Path) -> impl FnOnce(io::Error) -> PublishError {
    let path = path.to_owned();
    move |error| PublishError::File { path, error }
}
