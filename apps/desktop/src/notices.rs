//! Tells the player through the system when long work has ended while they do something else (FR-APP-08).

use std::{
    sync::{Arc, Weak, mpsc::Receiver},
    thread,
};

use chesson_jobs::{Notice, wants_notices};
use notify_rust::Notification;
use tauri::{AppHandle, Manager, Runtime};

use crate::background::Background;

/// Shows the notices, as long as the app runs. Leaves out those that come while a window is in front, and all of them
/// if the player turned them off.
pub(crate) fn show_all<R: Runtime>(
    app: AppHandle<R>,
    background: Weak<Background>,
    notices: Receiver<Notice>,
) {
    thread::spawn(move || {
        // Some Linux desktops take a message away together with the connection that sent it, so the last one is kept.
        #[cfg(target_os = "linux")]
        let mut _shown = None;
        while let Ok(notice) = notices.recv()
            && let Some(background) = background.upgrade()
        {
            if is_in_front(&app) || !is_wanted(&background) {
                continue;
            }
            // Without a service that shows messages there is nobody to tell.
            let shown = message(&app.config().identifier, &notice).show().ok();
            #[cfg(target_os = "linux")]
            {
                _shown = shown;
            }
            #[cfg(not(target_os = "linux"))]
            drop(shown);
        }
    });
}

fn is_in_front<R: Runtime>(app: &AppHandle<R>) -> bool {
    let mut windows = app.webview_windows().into_values();
    windows.any(|window| window.is_focused().unwrap_or(false))
}

fn is_wanted(background: &Arc<Background>) -> bool {
    background
        .store
        .with(|store| wants_notices(store))
        .unwrap_or(false)
}

/// The message as the system wants it. `app` is the app's identifier, by which it finds the name and the icon. The
/// systems only know it once the app is installed.
fn message(app: &str, notice: &Notice) -> Notification {
    let mut message = Notification::new();
    message.summary(&notice.title).body(&body(&notice.body));
    #[cfg(target_os = "linux")]
    {
        let _ = app;
        message.appname(chesson_identity::NAME).auto_icon();
    }
    #[cfg(target_os = "windows")]
    if !tauri::is_dev() {
        message.app_id(app);
    }
    #[cfg(target_os = "macos")]
    {
        let sender = if tauri::is_dev() {
            "com.apple.Terminal"
        } else {
            app
        };
        // Fails from the second time on, when it is set already.
        let _ = notify_rust::set_application(sender);
    }
    message
}

/// On Linux the text may have markup in it, so signs that would start some are written out.
fn body(text: &str) -> String {
    if cfg!(target_os = "linux") {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use chesson_identity::IDENTIFIER;

    use super::*;

    #[test]
    fn a_message_has_the_words_of_the_notice() {
        let notice = Notice {
            title: "Import stopped".to_owned(),
            body: "The disk is full.".to_owned(),
        };
        let message = message(IDENTIFIER, &notice);
        assert_eq!(message.summary, "Import stopped");
        assert_eq!(message.body, "The disk is full.");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_reason_is_never_read_as_markup() {
        assert_eq!(body("<b>1 & 2</b>"), "&lt;b&gt;1 &amp; 2&lt;/b&gt;");
    }
}
