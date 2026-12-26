//! What the player chose on the page, and where they were in it, such as the colours of the board and the screen that was
//! open last. The library keeps it with everything else of the player (FR-DAT-09), and only the page knows what it means.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::State;

use crate::{
    commands::{AppError, run_blocking},
    library::Library,
};

/// The most bytes that a choice can have. The longest are the shortcuts, with some thousand.
const MAX_BYTES: usize = 64 * 1024;

/// What there is to choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ChoiceNameDto {
    /// Light, dark, high contrast or as the system.
    ColourTheme,
    TextSize,
    Density,
    /// How boards look and take moves.
    Board,
    Sounds,
    Shortcuts,
    /// How the engine is shown beside a board.
    EngineView,
    /// The width of the panel beside a board.
    PanelWidth,
    /// The screen that was open last.
    Screen,
    /// The section of Settings that was open last.
    SettingsSection,
}

impl ChoiceNameDto {
    const ALL: [Self; 10] = [
        Self::ColourTheme,
        Self::TextSize,
        Self::Density,
        Self::Board,
        Self::Sounds,
        Self::Shortcuts,
        Self::EngineView,
        Self::PanelWidth,
        Self::Screen,
        Self::SettingsSection,
    ];

    /// Its name in the library.
    fn as_str(self) -> &'static str {
        match self {
            Self::ColourTheme => "colour_theme",
            Self::TextSize => "text_size",
            Self::Density => "density",
            Self::Board => "board",
            Self::Sounds => "sounds",
            Self::Shortcuts => "shortcuts",
            Self::EngineView => "engine_view",
            Self::PanelWidth => "panel_width",
            Self::Screen => "screen",
            Self::SettingsSection => "settings_section",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChoiceDto {
    name: ChoiceNameDto,
    /// JSON.
    pub(crate) value: String,
}

/// Everything that the player chose so far. The page asks for it before it draws anything.
#[tauri::command]
pub(crate) async fn choices(library: State<'_, Library>) -> Result<Vec<ChoiceDto>, AppError> {
    let store = library.store.clone();
    let saved = run_blocking(move || store.with(|store| store.page_choices())).await??;
    // A later version may have had more of them.
    let known = |(name, value): (String, String)| {
        let name = ChoiceNameDto::ALL
            .into_iter()
            .find(|known| known.as_str() == name)?;
        Some(ChoiceDto { name, value })
    };
    Ok(saved.into_iter().filter_map(known).collect())
}

/// Keeps a choice for the next start.
#[tauri::command]
pub(crate) async fn keep_choice(
    library: State<'_, Library>,
    name: ChoiceNameDto,
    value: String,
) -> Result<(), AppError> {
    if value.len() > MAX_BYTES {
        return Err(AppError::InvalidInput(
            "This choice is too long to be kept.".to_owned(),
        ));
    }
    let store = library.store.clone();
    run_blocking(move || store.with(|store| store.set_page_choice(name.as_str(), &value)))
        .await??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use chesson_net::Client;
    use chesson_secrets::Keychain;
    use tauri::{Manager, async_runtime::block_on, test::mock_app};

    use super::*;

    // Verifies: FR-DAT-09, FR-APP-09, FR-APP-11
    #[test]
    fn a_choice_is_in_the_library_for_the_next_start() {
        let folder = tempfile::tempdir().unwrap();
        let start = || {
            let app = mock_app();
            let (client, keychain) = (Client::new(), Keychain::in_memory());
            app.manage(Library::for_test(folder.path(), client, keychain));
            app
        };
        let app = start();
        assert_eq!(block_on(choices(app.state())).unwrap(), []);
        let mut kept = Vec::new();
        for name in ChoiceNameDto::ALL {
            let value = format!("\"{}\"", name.as_str());
            block_on(keep_choice(app.state(), name, value.clone())).unwrap();
            kept.push(ChoiceDto { name, value });
        }
        let library = app.state::<Library>();
        let from_later = library
            .store
            .with(|store| store.set_page_choice("smell", "1"));
        from_later.unwrap();
        drop(app);

        let app = start();
        let mut after = block_on(choices(app.state())).unwrap();
        let place = |choice: &ChoiceDto| kept.iter().position(|other| other == choice);
        after.sort_by_key(place);
        assert_eq!(after, kept);

        let long = "x".repeat(MAX_BYTES + 1);
        let refused = block_on(keep_choice(app.state(), ChoiceNameDto::Board, long));
        assert!(matches!(refused, Err(AppError::InvalidInput(_))));
    }
}
