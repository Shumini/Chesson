//! Tests for the per-window command grants (NFR-SEC-01).
//!
//! Each test builds the app on Tauri's mock runtime from the real `tauri.conf.json`,
//! `capabilities/` and app manifest, then sends IPC requests the way a page in a webview does.

include!("command_names.rs");

use std::collections::BTreeSet;

use tauri::{
    App, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder},
    webview::InvokeRequest,
};

/// The window created from `tauri.conf.json`, and the only one `capabilities/default.json` names.
const MAIN_WINDOW: &str = "main";

/// The origin Tauri serves the app's own pages from.
const APP_ORIGIN: &str = if cfg!(any(windows, target_os = "android")) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// Core plugin commands the UI does not use, so no capability grants them.
const CORE_COMMANDS: &[&str] = &[
    "plugin:event|listen",
    "plugin:event|emit",
    "plugin:window|close",
    "plugin:webview|create_webview_window",
    "plugin:path|resolve_directory",
];

fn app() -> App<MockRuntime> {
    mock_builder()
        .invoke_handler(crate::specta_builder().invoke_handler())
        .build(tauri::generate_context!())
        .expect("the app builds on the mock runtime")
}

fn window(app: &App<MockRuntime>, label: &str) -> WebviewWindow<MockRuntime> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .build()
        .expect("the window opens")
}

/// Sends `command` without arguments from a page at `origin` in `window`, and returns the error
/// text if it fails.
fn invoke(window: &WebviewWindow<MockRuntime>, origin: &str, command: &str) -> Result<(), String> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin.parse().expect("a valid origin"),
            body: InvokeBody::default(),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        },
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

/// Whether Tauri's ACL refused the call before any handler ran. The message reads
/// "... not allowed ..." in debug builds and "Command ... not allowed by ACL" in release builds.
fn refused(result: &Result<(), String>) -> bool {
    matches!(result, Err(message) if message.contains("not allowed"))
}

/// The IPC names in a fresh export of the TypeScript bindings: the commands the UI can call.
fn registered_commands() -> BTreeSet<String> {
    let path = std::env::temp_dir().join(format!("chesson-bindings-{}.ts", std::process::id()));
    crate::specta_builder::<MockRuntime>()
        .export(specta_typescript::Typescript::default(), &path)
        .expect("the bindings export");
    let bindings = std::fs::read_to_string(&path).expect("the exported bindings");
    std::fs::remove_file(&path).expect("the exported bindings are removed");
    // Every command reads `__TAURI_INVOKE<Result>("<name>", <args>, options)`.
    bindings
        .split("__TAURI_INVOKE<")
        .skip(1)
        .filter_map(|call| {
            let name = call.split_once(">(\"")?.1;
            Some(name.split_once('"')?.0.to_owned())
        })
        .collect()
}

// Verifies: NFR-SEC-01
#[test]
fn the_main_window_reaches_every_declared_command() {
    let app = app();
    let main = window(&app, MAIN_WINDOW);
    for command in COMMAND_NAMES {
        let result = invoke(&main, APP_ORIGIN, command);
        assert!(!refused(&result), "{command} was refused: {result:?}");
        assert!(
            !matches!(&result, Err(message) if message.contains("not found")),
            "{command} is declared but not registered: {result:?}"
        );
    }
    assert_eq!(invoke(&main, APP_ORIGIN, "app_info"), Ok(()));
}

// Verifies: NFR-SEC-01
#[test]
fn a_window_without_a_grant_is_refused_every_command() {
    let app = app();
    let other = window(&app, "other");
    for command in COMMAND_NAMES {
        let result = invoke(&other, APP_ORIGIN, command);
        assert!(
            refused(&result),
            "{command} ran in a window without a grant: {result:?}"
        );
    }
}

// Verifies: NFR-SEC-01
#[test]
fn a_remote_page_in_the_main_window_is_refused_every_command() {
    let app = app();
    let main = window(&app, MAIN_WINDOW);
    for command in COMMAND_NAMES {
        let result = invoke(&main, "https://example.com", command);
        assert!(
            refused(&result),
            "{command} ran for a remote page: {result:?}"
        );
    }
}

// Verifies: NFR-SEC-01
#[test]
fn the_main_window_is_refused_anything_it_is_not_granted() {
    let app = app();
    let main = window(&app, MAIN_WINDOW);
    for command in CORE_COMMANDS.iter().chain(&["not_a_command"]) {
        let result = invoke(&main, APP_ORIGIN, command);
        assert!(refused(&result), "{command} was not refused: {result:?}");
    }
}

// Verifies: NFR-SEC-01
#[test]
fn the_main_window_is_granted_exactly_the_registered_commands() {
    let declared: BTreeSet<String> = COMMAND_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    assert_eq!(
        declared,
        registered_commands(),
        "src/command_names.rs must list exactly the commands registered in specta_builder()"
    );

    let capability: serde_json::Value =
        serde_json::from_str(include_str!("../capabilities/default.json"))
            .expect("capabilities/default.json is JSON");
    assert_eq!(capability["windows"], serde_json::json!([MAIN_WINDOW]));
    let granted: BTreeSet<String> = capability["permissions"]
        .as_array()
        .expect("a permissions list")
        .iter()
        .map(|permission| {
            permission
                .as_str()
                .expect("a permission identifier")
                .to_owned()
        })
        .collect();
    let expected: BTreeSet<String> = COMMAND_NAMES
        .iter()
        .map(|name| format!("allow-{}", name.replace('_', "-")))
        .collect();
    assert_eq!(
        granted, expected,
        "capabilities/default.json must grant exactly the declared commands"
    );
}
