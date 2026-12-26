//! Tauri shell. Commands here are thin adapters: they validate input, call a
//! core crate, and map results into the DTOs the UI receives. No chess logic
//! lives in this crate.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod about;
mod accounts;
mod analyze;
mod background;
mod backup;
mod choices;
#[cfg(test)]
mod command_grants;
mod commands;
#[cfg(all(feature = "devtools", debug_assertions))]
mod devtools;
mod erase;
mod explanation;
mod export;
mod first_start;
mod library;
mod log;
#[cfg(desktop)]
mod main_window;
mod menu_bar;
mod move_library;
#[cfg(desktop)]
mod notices;
#[cfg(desktop)]
mod old_system;
mod puzzles;
mod report;
mod review;
mod store;
mod text_scale;
mod training;
mod updates;
mod watch;

use tauri_specta::{Builder, collect_commands};

/// Command registry shared by the app and the bindings exporter. Generic over the runtime so
/// tests can use Tauri's mock runtime.
///
/// A command registered here must also be listed in `src/command_names.rs` and granted in
/// `capabilities/default.json`, or Tauri refuses it.
#[allow(clippy::too_many_lines, reason = "it is one list")]
pub fn specta_builder<R: tauri::Runtime>() -> Builder<R> {
    Builder::<R>::new().commands(collect_commands![
        about::app_info,
        about::open_web_page,
        about::licences::<R>,
        report::look_at_report::<R>,
        report::save_report::<R>,
        commands::legal_moves,
        commands::preview_pgn,
        library::watch_import,
        library::import_report,
        library::choose_import_files::<R>,
        library::offer_import_text,
        library::start_import,
        library::cancel_import,
        library::list_games,
        library::delete_game,
        library::restore_game,
        library::exclude_game,
        library::profile,
        library::set_profile_name,
        library::which_are_mine,
        library::mark_my_name,
        library::data_file,
        library::open_data_folder,
        backup::library_state,
        backup::check_library,
        backup::backups,
        backup::back_up_now::<R>,
        backup::choose_backup::<R>,
        backup::look_at_backup,
        backup::restore_backup::<R>,
        backup::start_with_empty_library::<R>,
        backup::rescue_games::<R>,
        export::export_data::<R>,
        erase::erase_everything::<R>,
        move_library::choose_library_folder::<R>,
        move_library::first_library_folder,
        move_library::move_library::<R>,
        updates::watch_updates,
        updates::set_automatic_updates,
        updates::set_update_channel,
        updates::look_for_update,
        updates::restart_to_update::<R>,
        updates::news_seen,
        choices::choices,
        choices::keep_choice,
        analyze::watch_analysis,
        analyze::start_analysis,
        analyze::stop_analysis,
        analyze::study,
        analyze::look_at_move,
        analyze::change_study,
        analyze::save_study,
        analyze::study_pgn,
        analyze::suggest_moves,
        analyze::read_position,
        analyze::check_position,
        analyze::engine_name,
        analyze::engine_settings,
        analyze::set_engine_settings,
        review::watch_review,
        review::open_review,
        review::last_review,
        review::review_pgn,
        review::deep_review_choices,
        review::request_deep_review,
        review::offered_reviews,
        review::request_reviews,
        review::cancel_deep_review,
        review::show_review,
        review::save_picture::<R>,
        accounts::watch_accounts,
        accounts::add_account,
        accounts::cancel_lookup,
        accounts::change_account,
        accounts::remove_account,
        accounts::sync_account,
        accounts::check_player,
        first_start::needs_first_start,
        first_start::finish_first_start,
        accounts::set_sync_interval,
        accounts::set_lichess_token,
        accounts::retry_lichess_token,
        accounts::remove_lichess_token,
        background::watch_jobs,
        background::change_job,
        background::network_hosts,
        background::background_settings,
        background::set_offline,
        background::set_notifications,
        background::set_automatic_reviews,
        puzzles::installed_packs,
        puzzles::offered_packs,
        puzzles::download_pack,
        puzzles::delete_pack,
        training::open_training,
        training::leave_training,
        training::act_on_puzzle,
        training::choose_puzzle_themes,
        training::puzzle_progress,
        training::open_puzzle_game,
        training::plan::open_today,
        training::plan::open_daily_puzzle,
        training::plan::start_task,
        training::plan::leave_task,
        training::plan::look_at_task,
        training::plan::finish_review_task,
        training::plan::replace_task,
        training::plan::latest_game,
        training::plan::plan_settings,
        training::plan::set_plan_settings,
        training::mistakes::open_mistakes,
        training::mistakes::leave_mistakes,
        training::mistakes::act_on_mistake,
        training::rush::open_rush,
        training::rush::leave_rush,
        training::rush::start_rush,
        training::rush::play_in_rush,
        training::rush::stop_rush,
        commands::take_over_text_scale::<R>,
        commands::set_window_theme::<R>,
        commands::copy_text::<R>,
        menu_bar::watch_menu_bar::<R>,
        menu_bar::show_menu_bar::<R>,
    ])
}

/// Runs this process as the guard of an engine if the app started it as one. `main` calls this before anything else.
pub use chesson_engine::guard_if_asked;
pub use entry::run;

/// Where the app starts. `run` has a module of its own because on iOS, `tauri::mobile_entry_point` adds a
/// `start_app` function beside it without a doc comment, which `missing_docs` would reject.
#[cfg_attr(
    target_os = "ios",
    allow(
        missing_docs,
        reason = "tauri::mobile_entry_point generates an undocumented `start_app`"
    )
)]
pub mod entry {
    /// Start the desktop (or mobile) app.
    ///
    /// # Panics
    /// Panics if Tauri cannot create the main window, which leaves nothing to recover.
    #[cfg_attr(mobile, tauri::mobile_entry_point)]
    pub fn run() {
        #[cfg(desktop)]
        if !super::old_system::is_new_enough() {
            return;
        }
        let builder = super::specta_builder();
        let tauri_builder = tauri::Builder::default()
            .manage(super::report::Shown::default())
            // First, because the others read files that this may delete.
            .plugin(super::erase::plugin())
            .plugin(super::log::plugin());
        // Before anything else, because an update takes the place of the app.
        #[cfg(desktop)]
        let tauri_builder = tauri_builder.plugin(tauri_plugin_updater::Builder::new().build());
        let tauri_builder = tauri_builder
            .plugin(super::updates::plugin())
            .plugin(tauri_plugin_clipboard_manager::init())
            .plugin(tauri_plugin_dialog::init())
            .on_window_event(super::library::on_window_event);
        #[cfg(desktop)]
        let tauri_builder = tauri_builder
            .plugin(super::main_window::remember())
            .on_page_load(super::main_window::on_page_load);
        #[cfg(target_os = "macos")]
        let tauri_builder = tauri_builder
            .manage(super::menu_bar::mac::MenuBar::<tauri::Wry>::default())
            .on_menu_event(super::menu_bar::mac::on_menu_event);
        #[cfg(all(feature = "devtools", debug_assertions))]
        let tauri_builder = tauri_builder.plugin(super::devtools::plugin());
        #[allow(clippy::expect_used)]
        tauri_builder
            .invoke_handler(builder.invoke_handler())
            .setup(move |app| {
                builder.mount_events(app)?;
                super::library::set_up(app)?;
                #[cfg(all(feature = "devtools", debug_assertions))]
                super::devtools::grant_permissions(app)?;
                Ok(())
            })
            .build(tauri::generate_context!())
            .expect("failed to run the app")
            .run(|app, event| {
                if let tauri::RunEvent::Exit = event {
                    super::analyze::close(app);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    /// Regenerates the TypeScript bindings. CI fails if the committed file is stale.
    #[test]
    fn export_typescript_bindings() {
        super::specta_builder::<tauri::Wry>()
            .export(
                specta_typescript::Typescript::default()
                    .header("// @ts-nocheck\n/* eslint-disable */"),
                concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/src/lib/bindings.ts"),
            )
            .unwrap();
    }

    /// Tauri writes this into the Mac app, and macOS then refuses to open it on anything older. Tauri's default is
    /// 10.13, where the styling would be broken.
    // Verifies: NFR-FLEX-01
    #[test]
    fn mac_app_asks_for_the_oldest_supported_macos() {
        let config: tauri::Config =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(
            config.bundle.macos.minimum_system_version.as_deref(),
            Some("13.3")
        );
    }
}
