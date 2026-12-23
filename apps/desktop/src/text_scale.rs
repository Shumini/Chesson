//! The text size that the player chose in the system's settings (FR-APP-09, FR-ACC-06).
//!
//! `WebView2` and `WebKitGTK` enlarge the whole page by it, as if the screen had larger pixels. The app has a text
//! size of its own, so it turns that off and sets the size of the text itself. Otherwise both would add up.

use tauri::{Runtime, Webview};

/// The biggest text size in the app, 200% (NFR-A11Y-05). The webview keeps enlarging the page by what goes past it.
const LARGEST: f64 = 2.0;

/// Stops the webview from enlarging the page by the system's text size, and returns that size, from 1 to 2. `None` where
/// there is none, or where the webview keeps enlarging the page.
pub(crate) fn take_over<R: Runtime>(webview: &Webview<R>) -> Option<f64> {
    let scale = system_text_scale()?.clamp(1.0, LARGEST);
    webview.set_zoom(1.0 / scale).ok()?;
    Some(scale)
}

/// How much bigger than normal the system draws text, such as 1.25. `None` where the system has no such setting for
/// all apps, as on macOS, or doesn't tell.
///
/// `WebKitGTK` enlarges the page by the dots per inch of text. GNOME puts its text size in there, but other desktops also
/// use them for screens with many pixels, and then the whole page has to stay as large. So this is GNOME's setting, as
/// far as it is in the dots per inch.
///
/// Call it on the main thread, which GTK needs.
#[cfg(target_os = "linux")]
fn system_text_scale() -> Option<f64> {
    use gtk::gio::{Settings, SettingsSchemaSource, prelude::SettingsExt};
    use gtk::prelude::GtkSettingsExt;
    const INTERFACE: &str = "org.gnome.desktop.interface";
    const TEXT_SCALE: &str = "text-scaling-factor";

    // GTK panics without this. The mock runtime of the tests doesn't start it.
    if !gtk::is_initialized_main_thread() {
        return None;
    }
    // GLib ends the app when it is asked for settings that aren't installed.
    let schema = SettingsSchemaSource::default()?.lookup(INTERFACE, true)?;
    if !schema.has_key(TEXT_SCALE) {
        return None;
    }
    let dpi = gtk::Settings::default()?.gtk_xft_dpi();
    text_scale(Settings::new(INTERFACE).double(TEXT_SCALE), dpi)
}

/// The text size that the webview applies, of a setting and of GTK's dots per inch, which it gives times 1024. 96 is the
/// normal number of them.
#[cfg(target_os = "linux")]
fn text_scale(setting: f64, dpi: i32) -> Option<f64> {
    (dpi > 0).then(|| setting.min(f64::from(dpi) / (96.0 * 1024.0)))
}

/// How much bigger than normal the system draws text: "Text size" in the accessibility settings of Windows.
///
/// Tracked in #79: trying this on a real Windows desktop.
#[cfg(target_os = "windows")]
fn system_text_scale() -> Option<f64> {
    use windows::UI::ViewManagement::UISettings;
    UISettings::new().and_then(|s| s.TextScaleFactor()).ok()
}

/// The Mac's text size reaches only the apps that are in its list. Phones: they set the page's text size themselves.
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn system_text_scale() -> Option<f64> {
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    // Verifies: FR-ACC-06
    #[test]
    fn follows_the_text_size_and_not_the_screens_scale() {
        // GNOME, with its text at 125%.
        assert_eq!(text_scale(1.25, 120 * 1024), Some(1.25));
        // KDE on a screen with many pixels: the text size is normal, and the webview enlarges the page.
        assert_eq!(text_scale(1.0, 192 * 1024), Some(1.0));
        // A window manager that doesn't tell GTK about the setting, so the webview doesn't apply it either.
        assert_eq!(text_scale(1.5, 96 * 1024), Some(1.0));
        // GTK's way to say that nobody set it.
        assert_eq!(text_scale(1.5, -1), None);
    }
}
