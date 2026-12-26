//! Tests for the per-window command grants (NFR-SEC-01).
//!
//! Each test builds the app on Tauri's mock runtime from the real `tauri.conf.json`,
//! `capabilities/` and app manifest, then sends IPC requests the way a page in a webview does.
//!
//! The whole UI in `apps/ui/src` runs in the main window, so the commands the UI calls are the
//! commands the main window uses. A second window will need its own capability, and these tests
//! will need to tell its pages apart from the main window's.

include!("command_names.rs");

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::mpsc::RecvError,
};

use tauri::{
    App, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody, InvokeError, InvokeResponse},
    test::{INVOKE_KEY, MockRuntime, mock_builder},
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
    // No command opens it here: each call either fails on its missing arguments or only touches the memory.
    let library = crate::library::Library::for_test(
        Path::new("not-used"),
        chesson_net::Client::new(),
        chesson_secrets::Keychain::in_memory(),
    );
    let reviewer = chesson_review::Reviewer::new(chesson_review::testing::Scripted::default());
    let store = library.store.clone();
    let (changed, wakes) = crate::watch::Waker::new();
    let reviews = crate::review::Reviews::new(&library, reviewer.clone(), changed, wakes);
    mock_builder()
        .manage(reviews)
        .manage(crate::analyze::Analyze::new(
            store,
            chesson_engine::Program::new("not-used"),
            None,
            reviewer,
            library.training.clone(),
        ))
        .manage(library)
        .invoke_handler(crate::specta_builder().invoke_handler())
        // `test = true` leaves out the Info.plist that `run()`'s context already embeds on
        // macOS; a second copy would define the same symbol twice in the test binary.
        .build(tauri::generate_context!(test = true))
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
    let (answer, answers) = std::sync::mpsc::sync_channel(1);
    window.as_ref().clone().on_message(
        InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin.parse().expect("a valid origin"),
            body: InvokeBody::default(),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        },
        Box::new(move |_, _, response, _, _| {
            // Nobody waits for a second answer.
            let _ = answer.try_send(response);
        }),
    );
    match answers.recv() {
        Ok(InvokeResponse::Ok(_)) => Ok(()),
        Ok(InvokeResponse::Err(InvokeError(error))) => Err(error.to_string()),
        // It was reached, and asked for a dialog of the system, which the app of this test doesn't have.
        Err(RecvError) => Err("it ended without an answer".to_owned()),
    }
}

/// Whether Tauri's ACL refused the call before any handler ran. The message reads
/// "... not allowed ..." in debug builds and "Command ... not allowed by ACL" in release builds.
fn refused(result: &Result<(), String>) -> bool {
    matches!(result, Err(message) if message.contains("not allowed"))
}

/// The permission that grants `command`, as `build.rs` generates it.
fn allow_permission(command: &str) -> String {
    format!("allow-{}", command.replace('_', "-"))
}

/// The registered commands, from a fresh export of the TypeScript bindings: each accessor the UI
/// calls on `commands`, mapped to the command's IPC name.
fn registered_commands() -> BTreeMap<String, String> {
    let dir = tempfile::tempdir().expect("a private temporary folder");
    let path = dir.path().join("bindings.ts");
    crate::specta_builder::<MockRuntime>()
        .export(specta_typescript::Typescript::default(), &path)
        .expect("the bindings export");
    let bindings = std::fs::read_to_string(&path).expect("the exported bindings");
    // Each command is one line: `<accessor>: (<params>) => __TAURI_INVOKE<<Result>>("<name>", ...`.
    bindings
        .lines()
        .filter_map(|line| {
            let (before, call) = line.split_once("__TAURI_INVOKE<")?;
            let accessor = before.trim_start().split_once(':')?.0;
            let name = call.split_once(">(\"")?.1.split_once('"')?.0;
            Some((accessor.to_owned(), name.to_owned()))
        })
        .collect()
}

/// The command accessors the shipped UI uses: every `commands.<accessor>` in `apps/ui/src`,
/// leaving out the bindings themselves, tests and Storybook stories.
fn accessors_the_ui_uses() -> BTreeSet<String> {
    fn visit(dir: &Path, found: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).expect("a readable UI folder") {
            let path = entry.expect("a readable UI entry").path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if path.is_dir() {
                if name != "stories" {
                    visit(&path, found);
                }
                continue;
            }
            let source_file = matches!(
                path.extension().and_then(|extension| extension.to_str()),
                Some("ts" | "svelte")
            );
            let shipped = source_file
                && name != "bindings.ts"
                && ![".test.", ".spec.", ".stories."]
                    .iter()
                    .any(|part| name.contains(part));
            if shipped {
                let source = std::fs::read_to_string(&path).expect("a readable UI file");
                found.extend(member_accesses(&source, "commands"));
            }
        }
    }
    let mut found = BTreeSet::new();
    visit(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src"),
        &mut found,
    );
    found
}

/// The member names read from `object` in `source`, such as `legalMoves` in
/// `commands\n  .legalMoves(fen)`.
fn member_accesses(source: &str, object: &str) -> Vec<String> {
    let is_identifier = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    source
        .match_indices(object)
        .filter(|(start, _)| !source[..*start].ends_with(is_identifier))
        .filter_map(|(start, _)| {
            // A line break may come before the dot (a chained call), not after it (the end of a
            // sentence in a comment).
            let rest = source[start + object.len()..]
                .trim_start()
                .strip_prefix('.')?
                .trim_start_matches([' ', '\t']);
            let end = rest.find(|c: char| !is_identifier(c)).unwrap_or(rest.len());
            (end > 0).then(|| rest[..end].to_owned())
        })
        .collect()
}

/// The permissions `capabilities/default.json` grants, after checking it names only the main
/// window.
fn main_window_grants() -> BTreeSet<String> {
    let capability: serde_json::Value =
        serde_json::from_str(include_str!("../capabilities/default.json"))
            .expect("capabilities/default.json is JSON");
    assert_eq!(capability["windows"], serde_json::json!([MAIN_WINDOW]));
    capability["permissions"]
        .as_array()
        .expect("a permissions list")
        .iter()
        .map(|permission| {
            permission
                .as_str()
                .expect("a permission identifier")
                .to_owned()
        })
        .collect()
}

/// The IPC names of the commands `capabilities/default.json` grants the main window.
fn commands_granted_to_main() -> Vec<&'static str> {
    let grants = main_window_grants();
    COMMAND_NAMES
        .iter()
        .copied()
        .filter(|command| grants.contains(&allow_permission(command)))
        .collect()
}

// Verifies: NFR-SEC-01
#[test]
fn the_declared_commands_are_the_registered_ones() {
    let declared: BTreeSet<String> = COMMAND_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let registered: BTreeSet<String> = registered_commands().into_values().collect();
    assert_eq!(
        declared, registered,
        "src/command_names.rs must list exactly the commands registered in specta_builder()"
    );
}

// Verifies: NFR-SEC-01
#[test]
fn the_main_window_is_granted_exactly_the_commands_the_ui_calls() {
    let registered = registered_commands();
    let used: BTreeSet<String> = accessors_the_ui_uses()
        .iter()
        .filter_map(|accessor| registered.get(accessor))
        .map(|command| allow_permission(command))
        .collect();
    assert!(!used.is_empty(), "no command calls found in apps/ui/src");
    assert_eq!(
        main_window_grants(),
        used,
        "capabilities/default.json must grant the main window exactly the commands apps/ui calls"
    );
}

// Verifies: NFR-SEC-01
#[test]
fn the_main_window_reaches_the_commands_it_is_granted() {
    let app = app();
    let main = window(&app, MAIN_WINDOW);
    let granted = commands_granted_to_main();
    assert_ne!(granted, Vec::<&str>::new(), "the main window has no grant");
    for command in granted {
        let result = invoke(&main, APP_ORIGIN, command);
        assert!(!refused(&result), "{command} was refused: {result:?}");
        // The whole sentence of Tauri. A command that is registered may not find something either, such as a program.
        let unknown = format!("Command {command} not found");
        assert!(
            !matches!(&result, Err(message) if message.contains(&unknown)),
            "{command} is granted but not registered: {result:?}"
        );
    }
}

// Verifies: NFR-SEC-01
#[test]
fn the_main_window_is_refused_everything_it_is_not_granted() {
    let app = app();
    let main = window(&app, MAIN_WINDOW);
    let granted = commands_granted_to_main();
    let app_commands = COMMAND_NAMES
        .iter()
        .filter(|command| !granted.contains(command));
    let others = CORE_COMMANDS.iter().chain(&["not_a_command"]);
    for command in app_commands.chain(others) {
        let result = invoke(&main, APP_ORIGIN, command);
        assert!(refused(&result), "{command} was not refused: {result:?}");
    }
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

#[test]
fn member_accesses_follow_line_breaks_and_skip_other_names() {
    let source = "commands\n\t.legalMoves(fen); await commands.playMove(a, b);\n\
                  // No matching commands.\n mycommands.x; commands . appInfo()";
    assert_eq!(
        member_accesses(source, "commands"),
        ["legalMoves", "playMove", "appInfo"]
    );
}
