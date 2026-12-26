//! Says what is missing on a system that is too old for the app, instead of a window that looks broken (NFR-FLEX-04).
//! macOS does this by itself, because its web view is part of it: it doesn't open an app that asks for a newer version
//! (`minimumSystemVersion` in `tauri.conf.json`).

use chesson_identity::NAME;
use rfd::{MessageDialog, MessageLevel};

/// The oldest web views that know all of the styling. Tailwind asks for the same.
const WEBKIT_GTK: [u32; 2] = [2, 40];
const WEBVIEW2: [u32; 2] = [111, 0];
/// Windows 10 22H2 (NFR-FLEX-01).
const WINDOWS_BUILD: [u32; 2] = [19_045, 0];

/// Whether the app can run here. If it can't, the player has read why when this returns.
pub(crate) fn is_new_enough() -> bool {
    let web_view = tauri::webview_version().ok();
    let missing = if cfg!(windows) {
        let build = sysinfo::System::kernel_version().ok();
        missing_on_windows(build.as_deref(), web_view.as_deref())
    } else if cfg!(target_os = "linux") {
        missing_on_linux(web_view.as_deref())
    } else {
        None
    };
    let Some(missing) = missing else {
        return true;
    };
    MessageDialog::new()
        .set_level(MessageLevel::Error)
        .set_title(NAME)
        .set_description(missing)
        .show();
    false
}

/// What the player needs on Windows. `build` is that of Windows, and nothing is known to be wrong with one that can't
/// be read.
fn missing_on_windows(build: Option<&str>, web_view: Option<&str>) -> Option<String> {
    if build.is_some_and(|build| is_older(build, WINDOWS_BUILD)) {
        return Some(format!(
            "{NAME} needs Windows 10 version 22H2 or later. Open Settings, choose Windows Update and install all \
             updates. Then start {NAME} again."
        ));
    }
    let found = match web_view {
        Some(version) if !is_older(version, WEBVIEW2) => return None,
        Some(version) => format!("version {version}"),
        None => "none".to_owned(),
    };
    let [oldest, _] = WEBVIEW2;
    Some(format!(
        "{NAME} needs Microsoft Edge WebView2, version {oldest} or later. This computer has {found}. Get it from \
         https://developer.microsoft.com/microsoft-edge/webview2 and start {NAME} again."
    ))
}

/// What the player needs on Linux.
fn missing_on_linux(web_view: Option<&str>) -> Option<String> {
    let version = web_view.filter(|version| is_older(version, WEBKIT_GTK))?;
    let [major, minor] = WEBKIT_GTK;
    Some(format!(
        "{NAME} needs WebKitGTK {major}.{minor} or later. This computer has {version}. Install the updates of your \
         system, or take the AppImage of {NAME}, which brings its own. Then start {NAME} again."
    ))
}

/// Whether a version such as `2.38.6` or `110.0.1587.69 beta` comes before this one. Not if it can't be read.
fn is_older(version: &str, oldest: [u32; 2]) -> bool {
    let mut numbers = version
        .split(|c: char| !c.is_ascii_digit())
        .map(|number| number.parse().ok());
    let Some(Some(major)) = numbers.next() else {
        return false;
    };
    [major, numbers.next().flatten().unwrap_or(0)] < oldest
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: NFR-FLEX-04
    #[test]
    fn an_old_linux_is_told_which_web_view_it_needs() {
        for new in ["2.40.0", "2.48.1", "3.0", "unknown"] {
            assert_eq!(missing_on_linux(Some(new)), None, "{new}");
        }
        assert_eq!(missing_on_linux(None), None);
        let missing = missing_on_linux(Some("2.38.6")).unwrap();
        for part in ["WebKitGTK 2.40", "has 2.38.6", "updates"] {
            assert!(missing.contains(part), "{missing}");
        }
    }

    // Verifies: NFR-FLEX-04
    #[test]
    fn an_old_windows_is_told_what_it_needs() {
        let web_view = Some("131.0.2903.86");
        for new in [Some("19045"), Some("26100"), None] {
            assert_eq!(missing_on_windows(new, web_view), None, "{new:?}");
        }
        let missing = missing_on_windows(Some("19044"), web_view).unwrap();
        assert!(missing.contains("Windows 10 version 22H2"), "{missing}");
    }

    // Verifies: NFR-FLEX-04
    #[test]
    fn windows_is_told_when_its_web_view_is_old_or_missing() {
        let windows = Some("19045");
        assert_eq!(missing_on_windows(windows, Some("111.0.1661.41")), None);
        let old = missing_on_windows(windows, Some("110.0.1587.69 beta")).unwrap();
        assert!(old.contains("version 111 or later. This computer has version 110"));
        let none = missing_on_windows(windows, None).unwrap();
        assert!(none.contains("This computer has none"), "{none}");
    }
}
