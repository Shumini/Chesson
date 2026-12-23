// `build.rs` includes this file as well, so it holds this one list and nothing else.

/// The IPC name of every command the UI may call.
///
/// Tauri generates an `allow-<name>` and a `deny-<name>` permission for each name (underscores
/// become hyphens), and `capabilities/default.json` grants the `allow-` ones to the main window.
/// Once the app declares its commands this way, Tauri refuses any app command that no capability
/// grants to the calling window. The tests in `command_grants.rs` check that this list, the
/// commands registered in `specta_builder()` and the main window's grants are the same set.
pub(crate) const COMMAND_NAMES: &[&str] = &[
    "app_info",
    "legal_moves",
    "preview_pgn",
    "watch_import",
    "import_report",
    "choose_import_files",
    "offer_import_text",
    "start_import",
    "cancel_import",
    "list_games",
    "delete_game",
    "restore_game",
    "exclude_game",
    "profile",
    "set_profile_name",
    "which_are_mine",
    "mark_my_name",
    "data_file",
    "open_data_folder",
    "watch_analysis",
    "start_analysis",
    "stop_analysis",
    "study",
    "change_study",
    "save_study",
    "study_pgn",
    "suggest_moves",
    "read_position",
    "check_position",
    "engine_settings",
    "set_engine_settings",
    "watch_accounts",
    "add_account",
    "cancel_lookup",
    "change_account",
    "remove_account",
    "sync_account",
    "set_sync_interval",
    "set_lichess_token",
    "retry_lichess_token",
    "remove_lichess_token",
    "watch_jobs",
    "change_job",
    "background_settings",
    "set_offline",
    "set_notifications",
    "take_over_text_scale",
    "set_window_theme",
];
