//! The commands of the first start, which asks a new player a few questions (FR-APP-02, FR-APP-03).

use std::sync::Arc;

use chesson_puzzles::PackName;
use chesson_training::{plan::Settings, rating::Strength};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use crate::{
    commands::{AppError, run_blocking},
    library::Library,
    puzzles::start_download,
};

/// How strong the player says they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StrengthDto {
    /// About 800 to 1200.
    Below1200,
    /// About 1200 to 1600.
    Below1600,
    /// About 1600 to 2000.
    Below2000,
    /// 2000 and more.
    From2000,
}

impl From<StrengthDto> for Strength {
    fn from(strength: StrengthDto) -> Self {
        match strength {
            StrengthDto::Below1200 => Self::Below1200,
            StrengthDto::Below1600 => Self::Below1600,
            StrengthDto::Below2000 => Self::Below2000,
            StrengthDto::From2000 => Self::From2000,
        }
    }
}

/// What the player answered.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoalsDto {
    strength: StrengthDto,
    /// How much time they have a day.
    minutes: u32,
}

/// Whether the player is new here, so that they have to be asked.
#[tauri::command]
pub(crate) async fn needs_first_start(library: State<'_, Library>) -> Result<bool, AppError> {
    let store = library.store.clone();
    Ok(run_blocking(move || store.with(|store| store.needs_first_start())).await??)
}

/// Keeps the answers, or none if the player skipped the questions, and starts to download the puzzles.
#[tauri::command]
pub(crate) async fn finish_first_start(
    library: State<'_, Library>,
    goals: Option<GoalsDto>,
) -> Result<(), AppError> {
    let strength = goals.map(|goals| goals.strength.into());
    let settings = goals.map(|goals| {
        Settings::new(goals.minutes, Settings::default().tasks())
            .ok_or_else(|| AppError::InvalidInput("A day has 15, 30 or 45 minutes.".to_owned()))
    });
    let settings = settings.transpose()?;
    let store = library.store.clone();
    let packs = library.packs.clone();
    let background = Arc::clone(&library.background);
    run_blocking(move || {
        store.with(|store| store.finish_first_start(strength, settings))?;
        if packs.installed().is_empty() {
            start_download(&background, PackName::Starter)?;
        }
        Ok(())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use chesson_net::{
        Site,
        testing::{Reply, Server},
    };
    use chesson_puzzles::testing::{Shop, VERSION};
    use chesson_secrets::Keychain;
    use tauri::{Manager, async_runtime::block_on, test::mock_app};

    use super::*;
    use crate::accounts::{SiteDto, check_player};

    // Verifies: FR-APP-02, FR-APP-03
    #[test]
    fn a_new_player_is_asked_once_and_gets_the_puzzles() {
        let folder = tempfile::tempdir().unwrap();
        let shop = Shop::new();
        shop.offer(PackName::Starter, VERSION);
        let app = mock_app();
        app.manage(Library::with_packs(
            folder.path(),
            shop.server.client_for_files(),
            Keychain::in_memory(),
            shop.packs(&folder.path().join("packs")),
        ));
        let library = app.state::<Library>();
        let needs = || block_on(needs_first_start(app.state())).unwrap();
        let finish = |goals| block_on(finish_first_start(app.state(), goals));
        let goals = |minutes| {
            Some(GoalsDto {
                strength: StrengthDto::Below1200,
                minutes,
            })
        };
        assert!(needs());
        assert!(finish(goals(20)).is_err());
        assert!(needs());
        assert_eq!(library.background.jobs.list().len(), 0);

        finish(goals(15)).unwrap();
        assert!(!needs());
        let (rating, settings) = library
            .store
            .with(|store| Ok((store.puzzle_rating()?, store.plan_settings()?)))
            .unwrap();
        assert!((rating.points() - 1000.0).abs() < f64::EPSILON);
        assert_eq!((settings.minutes(), settings.tasks()), (15, 3));
        while library.background.jobs.list()[0].state.is_active() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(library.packs.installed().len(), 1);

        // They are there now, so nothing is downloaded again.
        library
            .background
            .jobs
            .remove(library.background.jobs.list()[0].id);
        finish(None).unwrap();
        assert_eq!(library.background.jobs.list().len(), 0);
    }

    // Verifies: FR-IMP-01, UF-01
    #[test]
    fn a_name_is_checked_while_it_is_typed() {
        let server = Server::start(|request| match &*request.path {
            "/pub/player/anna" => Reply::new(
                200,
                r#"{"username": "anna", "url": "https://www.chess.com/member/Anna"}"#,
            ),
            _ => Reply::new(404, ""),
        });
        let folder = tempfile::tempdir().unwrap();
        let app = mock_app();
        app.manage(Library::for_test(
            folder.path(),
            server.client(Site::ChessCom),
            Keychain::in_memory(),
        ));
        // The app is offline until it knows from the library that it may not be.
        assert!(block_on(needs_first_start(app.state())).unwrap());
        let check = |name: &str| {
            block_on(check_player(
                app.state(),
                SiteDto::ChessCom,
                name.to_owned(),
            ))
        };
        assert_eq!(check(" anna ").unwrap(), "Anna");
        let AppError::InvalidInput(reason) = check("nobody").unwrap_err() else {
            panic!("the name is wrong, not the connection");
        };
        assert_eq!(reason, "Chess.com has no player named “nobody”.");
        // Nothing is added yet.
        let accounts = app.state::<Library>().store.with(|store| store.accounts());
        assert_eq!(accounts.unwrap().len(), 0);
    }
}
