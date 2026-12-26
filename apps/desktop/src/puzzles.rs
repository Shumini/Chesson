//! The commands of the puzzle packs (FR-DAT-01, FR-DAT-02).

use std::sync::Arc;

use chesson_jobs::{Work, WorkReport};
use chesson_puzzles::{Installed, Offer, PackError, PackName};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use crate::{
    background::Background,
    commands::{AppError, run_blocking},
    library::Library,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PackNameDto {
    /// The best of every theme and strength.
    Starter,
    /// All that Lichess has.
    Full,
}

impl From<PackName> for PackNameDto {
    fn from(pack: PackName) -> Self {
        match pack {
            PackName::Starter => Self::Starter,
            PackName::Full => Self::Full,
        }
    }
}

impl From<PackNameDto> for PackName {
    fn from(pack: PackNameDto) -> Self {
        match pack {
            PackNameDto::Starter => Self::Starter,
            PackNameDto::Full => Self::Full,
        }
    }
}

impl From<PackError> for AppError {
    fn from(error: PackError) -> Self {
        let message = error.to_string();
        match error {
            PackError::Disk(_) | PackError::NoRoom(_) | PackError::Unreadable(_) => {
                Self::Library(message)
            }
            _ => Self::Online(message),
        }
    }
}

/// A puzzle pack on this computer.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstalledPackDto {
    pub(crate) pack: PackNameDto,
    /// The day of the Lichess database that it was made from, such as `2026-12-01`.
    pub(crate) version: String,
    pub(crate) puzzles: u32,
    /// How much room it takes.
    #[specta(type = specta_typescript::Number)]
    pub(crate) bytes: u64,
}

impl From<Installed> for InstalledPackDto {
    fn from(installed: Installed) -> Self {
        Self {
            pack: installed.pack.into(),
            version: installed.version.into(),
            puzzles: installed.puzzles,
            bytes: installed.bytes,
        }
    }
}

/// A puzzle pack that can be downloaded.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PackOfferDto {
    pub(crate) pack: PackNameDto,
    pub(crate) version: String,
    pub(crate) puzzles: u32,
    /// How much is downloaded.
    #[specta(type = specta_typescript::Number)]
    pub(crate) download_bytes: u64,
    /// How much room it takes then.
    #[specta(type = specta_typescript::Number)]
    pub(crate) bytes: u64,
}

impl From<Offer> for PackOfferDto {
    fn from(offer: Offer) -> Self {
        Self {
            pack: offer.pack.into(),
            version: offer.version.into(),
            puzzles: offer.puzzles,
            download_bytes: offer.size,
            bytes: offer.unpacked_size,
        }
    }
}

/// The puzzle packs that are ready for use.
#[tauri::command]
pub(crate) async fn installed_packs(
    library: State<'_, Library>,
) -> Result<Vec<InstalledPackDto>, AppError> {
    let packs = library.packs.clone();
    run_blocking(move || packs.installed().into_iter().map(Into::into).collect()).await
}

/// The puzzle packs that can be downloaded. Asks GitHub.
#[tauri::command]
pub(crate) async fn offered_packs(
    library: State<'_, Library>,
) -> Result<Vec<PackOfferDto>, AppError> {
    let packs = library.packs.clone();
    let background = Arc::clone(&library.background);
    run_blocking(move || {
        // The library knows whether the player has the app offline.
        background.store.with(|_| Ok(()))?;
        let offers = packs.offers(&background.client, &|| false)?;
        Ok(offers.into_iter().map(Into::into).collect())
    })
    .await?
}

/// Downloads the newest version of a puzzle pack in the background.
#[tauri::command]
pub(crate) async fn download_pack(
    library: State<'_, Library>,
    pack: PackNameDto,
) -> Result<(), AppError> {
    let background = Arc::clone(&library.background);
    run_blocking(move || start_download(&background, pack.into())).await?
}

pub(crate) fn start_download(background: &Background, pack: PackName) -> Result<(), AppError> {
    let job = background
        .jobs
        .add(Work::Download { pack }, WorkReport::Nothing)?;
    // It may be there already, paused.
    background.jobs.resume(job);
    Ok(())
}

/// Removes a puzzle pack from this computer, and a download of it that isn't finished.
#[tauri::command]
pub(crate) async fn delete_pack(
    library: State<'_, Library>,
    pack: PackNameDto,
) -> Result<(), AppError> {
    let background = Arc::clone(&library.background);
    let packs = library.packs.clone();
    run_blocking(move || {
        let work = Work::Download { pack: pack.into() };
        for job in background.jobs.list() {
            if *job.task == work {
                background.jobs.remove(job.id);
            }
        }
        Ok(packs.delete(pack.into())?)
    })
    .await?
}

#[cfg(test)]
mod tests {
    use chesson_puzzles::testing::{Shop, VERSION};
    use chesson_secrets::Keychain;
    use tauri::{Manager, async_runtime::block_on, test::mock_app};

    use super::*;

    // Verifies: FR-DAT-01, FR-DAT-02
    #[test]
    fn a_pack_is_offered_downloaded_and_deleted() {
        let folder = tempfile::tempdir().unwrap();
        let shop = Shop::new();
        let offer = shop.offer(PackName::Starter, VERSION);
        let app = mock_app();
        app.manage(Library::with_packs(
            folder.path(),
            shop.server.client_for_files(),
            Keychain::in_memory(),
            shop.packs(&folder.path().join("packs")),
        ));
        let installed = || block_on(installed_packs(app.state())).unwrap();
        let background = &app.state::<Library>().background;

        let offers = block_on(offered_packs(app.state())).unwrap();
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].pack, PackNameDto::Starter);
        assert_eq!(offers[0].download_bytes, offer.size);
        assert_eq!(offers[0].bytes, offer.unpacked_size);
        assert_eq!(installed().len(), 0);

        block_on(download_pack(app.state(), PackNameDto::Starter)).unwrap();
        while background.jobs.list()[0].state.is_active() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let packs = installed();
        assert_eq!(packs.len(), 1);
        assert_eq!((packs[0].version.as_str(), packs[0].puzzles), (VERSION, 4));
        assert_eq!(packs[0].bytes, offer.unpacked_size);

        block_on(delete_pack(app.state(), PackNameDto::Starter)).unwrap();
        assert_eq!(installed().len(), 0);
        assert_eq!(background.jobs.list().len(), 0);
    }
}
