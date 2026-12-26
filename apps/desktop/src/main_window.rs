//! Opens the window where it was, and as big, when the app was closed (FR-APP-11).

use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize, Runtime, Webview, Window};
use tauri_plugin_window_state::StateFlags;

/// The plugin that saves and restores the window. A window whose monitor is gone is placed by the system.
///
/// Tracked in #76: quitting in full screen loses the size that the window had before.
pub(crate) fn remember<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    // Not whether it was visible: an app that is hidden and then quit would never show again.
    tauri_plugin_window_state::Builder::new()
        .with_state_flags(
            StateFlags::SIZE
                | StateFlags::POSITION
                | StateFlags::MAXIMIZED
                | StateFlags::FULLSCREEN,
        )
        .build()
}

/// Makes a window that comes from a bigger monitor fit the one it opens on. The plugin restores the size as it was.
/// This waits for the page, because before that a window on Linux doesn't know its size yet.
pub(crate) fn on_page_load<R: Runtime>(webview: &Webview<R>, payload: &PageLoadPayload<'_>) {
    if payload.event() == PageLoadEvent::Finished {
        // `tools/installers` waits for this.
        tracing::info!("the window shows its page");
        // A window that can't be measured or moved stays as it is.
        let _ = fit_to_monitor(&webview.window());
    }
}

fn fit_to_monitor<R: Runtime>(window: &Window<R>) -> tauri::Result<()> {
    if window.is_maximized()? || window.is_fullscreen()? {
        return Ok(());
    }
    let Some(monitor) = window.current_monitor()?.or(window.primary_monitor()?) else {
        return Ok(());
    };
    let fitted = fit(
        window.inner_size()?,
        window.outer_size()?,
        window.outer_position()?,
        monitor.work_area(),
    );
    if let Some((size, position)) = fitted {
        window.set_size(size)?;
        window.set_position(position)?;
    }
    Ok(())
}

/// The inner size and the outer position of a window that is bigger than the free area of its monitor, once it fits.
/// `None` for a window that isn't, also when it is partly off the screen: the player put it there.
///
/// The inner size decides, because on Windows the outer one has an invisible border, which goes past the monitor's
/// edge when the window is snapped to it.
fn fit(
    inner: PhysicalSize<u32>,
    outer: PhysicalSize<u32>,
    position: PhysicalPosition<i32>,
    area: &PhysicalRect<i32, u32>,
) -> Option<(PhysicalSize<u32>, PhysicalPosition<i32>)> {
    let (width, x) = fit_side(
        inner.width,
        outer.width,
        position.x,
        area.position.x,
        area.size.width,
    );
    let (height, y) = fit_side(
        inner.height,
        outer.height,
        position.y,
        area.position.y,
        area.size.height,
    );
    let size = PhysicalSize::new(width, height);
    (size != inner).then_some((size, PhysicalPosition::new(x, y)))
}

/// One side of [`fit`]: the inner length and the start. A side that is too long fills the area.
fn fit_side(inner: u32, outer: u32, start: i32, area_start: i32, area: u32) -> (u32, i32) {
    if inner <= area {
        return (inner, start);
    }
    let frame = outer.saturating_sub(inner);
    (area.saturating_sub(frame), area_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A laptop's screen with a bar of 40 px at the top.
    const AREA: PhysicalRect<i32, u32> = PhysicalRect {
        position: PhysicalPosition { x: 0, y: 40 },
        size: PhysicalSize {
            width: 1920,
            height: 1040,
        },
    };

    fn fitted(
        inner: (u32, u32),
        outer: (u32, u32),
        at: (i32, i32),
    ) -> Option<((u32, u32), (i32, i32))> {
        fit(inner.into(), outer.into(), at.into(), &AREA)
            .map(|(size, position)| (size.into(), position.into()))
    }

    // Verifies: FR-APP-11
    #[test]
    fn a_window_that_fits_stays_as_it_was() {
        assert_eq!(fitted((1280, 820), (1282, 850), (103, 57)), None);
        // Partly off the screen, and on a monitor to the left.
        assert_eq!(fitted((1280, 820), (1282, 850), (-600, 700)), None);
        // Snapped to the left half on Windows, with its invisible border.
        assert_eq!(fitted((960, 1009), (976, 1048), (-8, 40)), None);
    }

    // Verifies: FR-APP-11
    #[test]
    fn a_window_from_a_bigger_monitor_fills_the_free_area() {
        assert_eq!(
            fitted((3000, 1900), (3002, 1930), (300, 200)),
            Some(((1918, 1010), (0, 40)))
        );
    }

    #[test]
    fn only_the_side_that_is_too_long_changes() {
        assert_eq!(
            fitted((1000, 1900), (1002, 1930), (300, 200)),
            Some(((1000, 1010), (300, 40)))
        );
    }
}
