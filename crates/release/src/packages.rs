//! Which file of a release updates which copies of the app.

use std::{collections::BTreeMap, fs, path::Path};

use crate::ReleaseError;

/// The ends of the names that Tauri gives the packages, and the copies that each one is for. A copy knows its own name:
/// `target` in `apps/desktop/src/updates.rs`. The Mac's package is for both kinds of processors.
const KINDS: [(&str, &[&str]); 11] = [
    ("_x64-setup.exe", &["windows-x86_64-nsis"]),
    ("_arm64-setup.exe", &["windows-aarch64-nsis"]),
    ("_x64_en-US.msi", &["windows-x86_64-msi"]),
    ("_arm64_en-US.msi", &["windows-aarch64-msi"]),
    (
        "_universal.app.tar.gz",
        &["darwin-x86_64-app", "darwin-aarch64-app"],
    ),
    ("_amd64.AppImage", &["linux-x86_64-appimage"]),
    ("_aarch64.AppImage", &["linux-aarch64-appimage"]),
    ("_amd64.deb", &["linux-x86_64-deb"]),
    ("_arm64.deb", &["linux-aarch64-deb"]),
    (".x86_64.rpm", &["linux-x86_64-rpm"]),
    (".aarch64.rpm", &["linux-aarch64-rpm"]),
];

/// A package of a release.
#[derive(Debug, PartialEq, Eq)]
pub struct Package {
    /// The name of its file.
    pub name: String,
    /// The copies of the app that it is for.
    pub targets: &'static [&'static str],
}

/// The packages in this folder, sorted by their names.
///
/// # Errors
/// Fails if the folder can't be read, or if there isn't exactly one package of each kind.
pub fn packages(folder: &Path) -> Result<Vec<Package>, ReleaseError> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    // By name, so that the same files make the same list.
    let mut found = BTreeMap::new();
    for (end, targets) in KINDS {
        let mut of_this_kind = names.iter().filter(|name| name.ends_with(end));
        let (Some(name), None) = (of_this_kind.next(), of_this_kind.next()) else {
            return Err(ReleaseError::Packages(end));
        };
        found.insert(name.clone(), targets);
    }
    let packages = found.into_iter();
    Ok(packages
        .map(|(name, targets)| Package { name, targets })
        .collect())
}
