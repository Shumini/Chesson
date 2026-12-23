//! What Settings says about the app itself (FR-APP-15): versions, the source code, and the licences of everything in it.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::{AppError, open_outside, run_blocking};

/// Where `pnpm notices` puts the list, and where the installers do (`tauri.bundle.conf.json`).
const LICENCES: &str = "licences/third-party.json";

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppInfo {
    version: String,
    /// Of the formulas behind accuracy and labels (`docs/spec/scoring.md`).
    scoring_version: u32,
}

#[tauri::command]
pub(crate) fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        scoring_version: chesson_analysis::SCORING_VERSION,
    }
}

/// A page on the web that the app can open. The UI names one of these and never an address.
#[derive(Debug, Clone, Copy, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WebPageDto {
    SourceCode,
}

impl WebPageDto {
    const fn address(self) -> &'static str {
        match self {
            Self::SourceCode => "https://github.com/Shumini/Chesson",
        }
    }
}

/// Opens a page in the player's browser.
#[tauri::command]
pub(crate) async fn open_web_page(page: WebPageDto) -> Result<(), AppError> {
    run_blocking(move || {
        let address = page.address();
        open_outside(address.as_ref()).map_err(|e| {
            AppError::Internal(format!(
                "The browser could not be opened for {address}: {e}"
            ))
        })
    })
    .await?
}

/// A part of the app that has a licence.
#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NoticeDto {
    name: String,
    /// Pictures and sounds have none.
    version: Option<String>,
    /// As an SPDX expression, such as `MIT OR Apache-2.0`.
    licence: String,
    /// Empty where the package names nobody.
    authors: String,
    /// The address of its source or home page.
    source: Option<String>,
    /// Which of the texts belong to it.
    texts: Vec<u32>,
}

/// Everything in the app with its licence. `tools/supply-chain/src/notices.ts` writes it when the app is built.
#[derive(Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LicencesDto {
    /// Chesson itself, then pictures, sounds and programs.
    parts: Vec<NoticeDto>,
    /// The Rust crates and npm packages.
    packages: Vec<NoticeDto>,
    /// Every licence text once.
    texts: Vec<String>,
}

/// The licences of everything in the app.
#[tauri::command]
pub(crate) async fn licences<R: Runtime>(app: AppHandle<R>) -> Result<LicencesDto, AppError> {
    run_blocking(move || {
        read_licences(&licences_file(&app)?)
            .map_err(|e| AppError::Internal(format!("The licences could not be read: {e}")))
    })
    .await?
}

fn licences_file<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, AppError> {
    let resources = app
        .path()
        .resource_dir()
        .map_err(|e| AppError::Internal(format!("The licences could not be read: {e}")))?;
    let file = resources.join(LICENCES);
    // Without an installer, the app runs from where `pnpm notices` put the list.
    #[cfg(debug_assertions)]
    let file = if file.exists() {
        file
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(LICENCES)
    };
    Ok(file)
}

fn read_licences(file: &Path) -> std::io::Result<LicencesDto> {
    Ok(serde_json::from_slice(&std::fs::read(file)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-APP-15
    #[test]
    fn info_has_the_versions_of_the_app_and_of_the_scoring() {
        let info = app_info();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.scoring_version, chesson_analysis::SCORING_VERSION);
    }

    // Verifies: FR-APP-15, NFR-LEG-01
    #[test]
    fn the_source_code_is_where_the_list_of_licences_says() {
        // The same address stands in `tools/supply-chain/src/notices-cli.ts`.
        let cli = include_str!("../../../tools/supply-chain/src/notices-cli.ts");
        assert!(cli.contains(WebPageDto::SourceCode.address()));
    }

    // Verifies: FR-APP-15
    #[test]
    fn reads_the_list_that_the_build_writes() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("third-party.json");
        let list = r#"{
            "parts": [{ "name": "Sounds", "version": null, "licence": "CC0-1.0", "authors": "Ann",
                "source": null, "texts": [0] }],
            "packages": [{ "name": "serde", "version": "1.0.0", "licence": "MIT", "authors": "",
                "source": "https://example.org", "texts": [0, 1] }],
            "texts": ["CC0", "MIT"]
        }"#;
        std::fs::write(&file, list).unwrap();
        let read = read_licences(&file).unwrap();
        assert_eq!(read.parts[0].name, "Sounds");
        assert_eq!(read.packages[0].texts, [0, 1]);
        assert_eq!(read.texts, ["CC0", "MIT"]);
    }

    #[test]
    fn says_when_there_is_no_list_or_a_broken_one() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("third-party.json");
        assert!(read_licences(&file).is_err());
        std::fs::write(&file, "{").unwrap();
        assert!(read_licences(&file).is_err());
    }

    /// The installers carry the list from where it is written to where the app looks for it.
    // Verifies: FR-APP-15
    #[test]
    fn installers_carry_the_list() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.bundle.conf.json")).unwrap();
        assert_eq!(config["bundle"]["resources"][LICENCES], LICENCES);
    }
}
