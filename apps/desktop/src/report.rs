//! "Report a problem" (FR-APP-13): what helps to find out what went wrong. The player sees all of it, and only they can
//! take it out of the app, as a file. Nothing is sent.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]

use std::{fmt::Write as _, fs, sync::Mutex};

use chesson_identity::NAME;
use serde::Serialize;
use specta::Type;
use sysinfo::System;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_dialog::DialogExt;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    backup::path,
    commands::{AppError, run_blocking},
    watch::lock,
};

/// How much of the log is in a report, in bytes. Weeks of use, and little enough for GitHub.
const LOG: u64 = 500_000;

/// The report that the page shows. The file is this one, and not a newer one that nobody has seen.
#[derive(Default)]
pub(crate) struct Shown(Mutex<Option<ProblemReportDto>>);

/// A report of a problem.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProblemReportDto {
    parts: Vec<ReportPartDto>,
}

/// One part of the report. The file has them one below the other.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReportPartDto {
    name: String,
    text: String,
}

/// Puts a report together. The page knows what the engine calls itself, or why it doesn't start.
#[tauri::command]
pub(crate) async fn look_at_report<R: Runtime>(
    app: AppHandle<R>,
    shown: State<'_, Shown>,
    engine: String,
) -> Result<ProblemReportDto, AppError> {
    let report = run_blocking(move || {
        let mut parts = vec![ReportPartDto {
            name: "versions.txt".to_owned(),
            text: versions(&engine),
        }];
        let log = app
            .path()
            .app_log_dir()
            .map_err(|e| e.to_string())
            .and_then(|folder| chesson_logs::newest(&folder, LOG).map_err(|e| e.to_string()));
        match log {
            Ok(files) => parts.extend(files.into_iter().map(|file| ReportPartDto {
                name: file.name,
                text: file.text,
            })),
            // The rest may help as well.
            Err(e) => parts.push(ReportPartDto {
                name: "log.txt".to_owned(),
                text: format!("The log can't be read: {e}\n"),
            }),
        }
        ProblemReportDto { parts }
    })
    .await?;
    *lock(&shown.0) = Some(report.clone());
    Ok(report)
}

/// For whoever reads the report, so it is English in every language of the app.
fn versions(engine: &str) -> String {
    let or_unknown = |fact: Option<String>| fact.unwrap_or_else(|| "unknown".to_owned());
    let facts = [
        (NAME, env!("CARGO_PKG_VERSION").to_owned()),
        ("System", or_unknown(System::long_os_version().ok())),
        ("Kernel", or_unknown(System::kernel_version().ok())),
        ("Processor", std::env::consts::ARCH.to_owned()),
        ("Web view", or_unknown(tauri::webview_version().ok())),
        ("Engine", engine.to_owned()),
        ("Scoring", chesson_analysis::SCORING_VERSION.to_string()),
        (
            "Time",
            or_unknown(OffsetDateTime::now_utc().format(&Rfc3339).ok()),
        ),
    ];
    facts.iter().fold(String::new(), |mut text, (name, value)| {
        // Writing to a string can't fail.
        let _ = writeln!(text, "{name}: {value}");
        text
    })
}

/// Writes the report that the page shows to a file that the player chooses. `false` if they chose none.
#[tauri::command]
pub(crate) async fn save_report<R: Runtime>(
    app: AppHandle<R>,
    shown: State<'_, Shown>,
) -> Result<bool, AppError> {
    let Some(report) = lock(&shown.0).clone() else {
        return Err(AppError::Internal("There is no report yet.".to_owned()));
    };
    let dialog = app.dialog().file();
    run_blocking(move || {
        let today = OffsetDateTime::now_utc().date();
        let dialog = dialog
            .add_filter("TXT", &["txt"])
            .set_file_name(format!("{}-report-{today}.txt", NAME.to_lowercase()));
        let Some(file) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        fs::write(path(file)?, whole(&report))
            .map_err(|e| AppError::Internal(format!("The report could not be saved: {e}")))?;
        Ok(true)
    })
    .await?
}

/// All parts, each under its name.
fn whole(report: &ProblemReportDto) -> String {
    let parts = report.parts.iter();
    let parts: Vec<String> = parts
        .map(|part| format!("===== {} =====\n{}", part.name, part.text))
        .collect();
    parts.join("\n")
}

#[cfg(test)]
mod tests {
    use tauri::{async_runtime::block_on, test::mock_app};

    use super::*;

    // Verifies: FR-APP-13
    #[test]
    fn a_report_says_what_the_app_runs_on() {
        let app = mock_app();
        app.manage(Shown::default());
        let report = block_on(look_at_report(
            app.handle().clone(),
            app.state(),
            "Stockfish 19".to_owned(),
        ))
        .unwrap();
        let versions = &report.parts[0];
        assert_eq!(versions.name, "versions.txt");
        for line in [
            &format!("{NAME}: {}\n", env!("CARGO_PKG_VERSION")),
            "System: ",
            "Engine: Stockfish 19\n",
        ] {
            assert!(versions.text.contains(line), "{}", versions.text);
        }
        let file = whole(&report);
        for part in &report.parts {
            assert!(file.contains(&part.name) && file.contains(&part.text));
        }
    }
}
