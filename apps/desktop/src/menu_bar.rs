//! The menu bar of macOS (FR-APP-17). The page says what is in it, because the page has the actions, their names and
//! their shortcuts. The other systems have no menu bar, and there nothing here does anything.
//!
//! A shortcut that is in the menu bar runs once: the web view gives a key press to the page first, and macOS only looks
//! for it in the menu bar if the page didn't use it.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri commands receive owned arguments"
)]
#![cfg_attr(
    not(target_os = "macos"),
    allow(
        dead_code,
        clippy::unnecessary_wraps,
        reason = "only macOS has a menu bar"
    )
)]

use serde::Deserialize;
use specta::Type;
use tauri::{AppHandle, Runtime, ipc::Channel};

use crate::commands::AppError;

/// A menu of the menu bar.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MenuDto {
    label: String,
    role: MenuRoleDto,
    items: Vec<MenuItemDto>,
}

/// What macOS adds to a menu by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MenuRoleDto {
    Nothing,
    /// The open windows.
    Window,
    /// The field that finds items of all menus.
    Help,
}

/// An item of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum MenuItemDto {
    Separator,
    /// Something that macOS does itself, in every app.
    Standard {
        item: StandardItemDto,
        label: String,
    },
    /// An action of the page.
    Action {
        id: String,
        label: String,
        /// Such as `Mod+Shift+C`. Only for one that works everywhere in the app.
        shortcut: Option<String>,
        enabled: bool,
    },
    /// A menu in the menu.
    Menu {
        label: String,
        items: Vec<MenuItemDto>,
    },
}

/// What every Mac app has in its menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) enum StandardItemDto {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    FullScreen,
    Minimize,
    Zoom,
    BringAllToFront,
}

/// Tells the page which of its actions the player chose in the menu bar, by its id.
#[tauri::command]
pub(crate) fn watch_menu_bar<R: Runtime>(app: AppHandle<R>, chosen: Channel<String>) {
    #[cfg(target_os = "macos")]
    mac::watch(&app, chosen);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, chosen);
}

/// Puts these menus in the menu bar.
#[tauri::command]
pub(crate) fn show_menu_bar<R: Runtime>(
    app: AppHandle<R>,
    menus: Vec<MenuDto>,
) -> Result<(), AppError> {
    #[cfg(target_os = "macos")]
    mac::show(&app, menus)
        .map_err(|e| AppError::Internal(format!("The menu bar could not be made: {e}")))?;
    #[cfg(not(target_os = "macos"))]
    let _ = (app, menus);
    Ok(())
}

/// The actions in all menus, in their order, and whether each can be used now.
fn actions(menus: &[MenuDto]) -> Vec<(&str, bool)> {
    fn collect<'a>(items: &'a [MenuItemDto], actions: &mut Vec<(&'a str, bool)>) {
        for item in items {
            match item {
                MenuItemDto::Action { id, enabled, .. } => actions.push((id, *enabled)),
                MenuItemDto::Menu { items, .. } => collect(items, actions),
                MenuItemDto::Separator | MenuItemDto::Standard { .. } => {}
            }
        }
    }
    let mut actions = Vec::new();
    for menu in menus {
        collect(&menu.items, &mut actions);
    }
    actions
}

/// Whether the menus say the same, apart from what can be used now. Then the open menu can stay open.
fn say_the_same(some: &[MenuDto], others: &[MenuDto]) -> bool {
    fn same(some: &[MenuItemDto], others: &[MenuItemDto]) -> bool {
        some.len() == others.len()
            && some.iter().zip(others).all(|items| match items {
                (
                    MenuItemDto::Action {
                        id,
                        label,
                        shortcut,
                        ..
                    },
                    MenuItemDto::Action {
                        id: other_id,
                        label: other_label,
                        shortcut: other_shortcut,
                        ..
                    },
                ) => (id, label, shortcut) == (other_id, other_label, other_shortcut),
                (
                    MenuItemDto::Menu { label, items },
                    MenuItemDto::Menu {
                        label: other_label,
                        items: other_items,
                    },
                ) => label == other_label && same(items, other_items),
                (some, other) => some == other,
            })
    }
    some.len() == others.len()
        && some.iter().zip(others).all(|(some, other)| {
            (&some.label, some.role) == (&other.label, other.role)
                && same(&some.items, &other.items)
        })
}

#[cfg(target_os = "macos")]
pub(crate) mod mac {
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use tauri::{
        AppHandle, Manager, Result, Runtime,
        ipc::Channel,
        menu::{
            AboutMetadata, HELP_SUBMENU_ID, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
            WINDOW_SUBMENU_ID,
        },
    };

    use super::{MenuDto, MenuItemDto, MenuRoleDto, StandardItemDto, actions, say_the_same};

    /// The menu bar as the page asked for it.
    pub(crate) struct MenuBar<R: Runtime>(Mutex<Shown<R>>);

    struct Shown<R: Runtime> {
        /// Where the page waits for what the player chooses.
        chosen: Option<Channel<String>>,
        menus: Vec<MenuDto>,
        /// The items of the actions, in the order of [`actions`].
        items: Vec<MenuItem<R>>,
    }

    impl<R: Runtime> Default for MenuBar<R> {
        fn default() -> Self {
            Self(Mutex::new(Shown {
                chosen: None,
                menus: Vec::new(),
                items: Vec::new(),
            }))
        }
    }

    impl<R: Runtime> MenuBar<R> {
        fn lock(&self) -> MutexGuard<'_, Shown<R>> {
            self.0.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    pub(super) fn watch<R: Runtime>(app: &AppHandle<R>, chosen: Channel<String>) {
        app.state::<MenuBar<R>>().lock().chosen = Some(chosen);
    }

    /// Tells the page what the player chose.
    pub(crate) fn on_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
        if let Some(chosen) = &app.state::<MenuBar<R>>().lock().chosen {
            // A page that is gone doesn't want to know.
            let _ = chosen.send(event.id().0.clone());
        }
    }

    pub(super) fn show<R: Runtime>(app: &AppHandle<R>, menus: Vec<MenuDto>) -> Result<()> {
        let bar = app.state::<MenuBar<R>>();
        let mut shown = bar.lock();
        if say_the_same(&shown.menus, &menus) {
            let before = actions(&shown.menus);
            for ((item, before), now) in shown.items.iter().zip(before).zip(actions(&menus)) {
                if before != now {
                    item.set_enabled(now.1)?;
                }
            }
        } else {
            let mut items = Vec::new();
            let bar = Menu::new(app)?;
            for menu in &menus {
                bar.append(&build(app, menu, &mut items)?)?;
            }
            app.set_menu(bar)?;
            shown.items = items;
        }
        shown.menus = menus;
        Ok(())
    }

    fn build<R: Runtime>(
        app: &AppHandle<R>,
        menu: &MenuDto,
        actions: &mut Vec<MenuItem<R>>,
    ) -> Result<Submenu<R>> {
        let label = written(&menu.label);
        let built = match menu.role {
            MenuRoleDto::Nothing => Submenu::new(app, label, true),
            MenuRoleDto::Window => Submenu::with_id(app, WINDOW_SUBMENU_ID, label, true),
            MenuRoleDto::Help => Submenu::with_id(app, HELP_SUBMENU_ID, label, true),
        }?;
        fill(app, &built, &menu.items, actions)?;
        Ok(built)
    }

    fn fill<R: Runtime>(
        app: &AppHandle<R>,
        menu: &Submenu<R>,
        items: &[MenuItemDto],
        actions: &mut Vec<MenuItem<R>>,
    ) -> Result<()> {
        for item in items {
            match item {
                MenuItemDto::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
                MenuItemDto::Standard { item, label } => {
                    menu.append(&standard(app, *item, &written(label))?)?;
                }
                MenuItemDto::Action {
                    id,
                    label,
                    shortcut,
                    enabled,
                } => {
                    let keys = shortcut.as_ref().map(|keys| keys.replace("Mod", "Cmd"));
                    let item = MenuItem::with_id(app, id, written(label), *enabled, keys)?;
                    menu.append(&item)?;
                    actions.push(item);
                }
                MenuItemDto::Menu { label, items } => {
                    let inner = Submenu::new(app, written(label), true)?;
                    fill(app, &inner, items, actions)?;
                    menu.append(&inner)?;
                }
            }
        }
        Ok(())
    }

    fn standard<R: Runtime>(
        app: &AppHandle<R>,
        item: StandardItemDto,
        label: &str,
    ) -> Result<PredefinedMenuItem<R>> {
        let label = Some(label);
        match item {
            StandardItemDto::About => {
                let package = app.package_info();
                let about = AboutMetadata {
                    name: Some(package.name.clone()),
                    version: Some(package.version.to_string()),
                    ..AboutMetadata::default()
                };
                PredefinedMenuItem::about(app, label, Some(about))
            }
            StandardItemDto::Services => PredefinedMenuItem::services(app, label),
            StandardItemDto::Hide => PredefinedMenuItem::hide(app, label),
            StandardItemDto::HideOthers => PredefinedMenuItem::hide_others(app, label),
            StandardItemDto::ShowAll => PredefinedMenuItem::show_all(app, label),
            StandardItemDto::Quit => PredefinedMenuItem::quit(app, label),
            StandardItemDto::CloseWindow => PredefinedMenuItem::close_window(app, label),
            StandardItemDto::Undo => PredefinedMenuItem::undo(app, label),
            StandardItemDto::Redo => PredefinedMenuItem::redo(app, label),
            StandardItemDto::Cut => PredefinedMenuItem::cut(app, label),
            StandardItemDto::Copy => PredefinedMenuItem::copy(app, label),
            StandardItemDto::Paste => PredefinedMenuItem::paste(app, label),
            StandardItemDto::SelectAll => PredefinedMenuItem::select_all(app, label),
            StandardItemDto::FullScreen => PredefinedMenuItem::fullscreen(app, label),
            StandardItemDto::Minimize => PredefinedMenuItem::minimize(app, label),
            StandardItemDto::Zoom => PredefinedMenuItem::maximize(app, label),
            StandardItemDto::BringAllToFront => PredefinedMenuItem::bring_all_to_front(app, label),
        }
    }

    /// A single `&` would mark the next letter, as on Windows.
    fn written(label: &str) -> String {
        label.replace('&', "&&")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menus(label: &str, enabled: bool) -> Vec<MenuDto> {
        let flip = MenuItemDto::Action {
            id: "flip-board".to_owned(),
            label: label.to_owned(),
            shortcut: None,
            enabled,
        };
        let hint = MenuItemDto::Action {
            id: "puzzle-hint".to_owned(),
            label: "Show a hint".to_owned(),
            shortcut: None,
            enabled: false,
        };
        vec![MenuDto {
            label: "Board".to_owned(),
            role: MenuRoleDto::Nothing,
            items: vec![
                flip,
                MenuItemDto::Separator,
                MenuItemDto::Menu {
                    label: "Puzzles".to_owned(),
                    items: vec![hint],
                },
            ],
        }]
    }

    // Verifies: FR-APP-17
    #[test]
    fn a_menu_stays_open_when_only_what_can_be_used_changes() {
        assert!(say_the_same(&menus("Flip", true), &menus("Flip", false)));
        assert!(!say_the_same(&menus("Flip", true), &menus("Turn", true)));
        assert!(!say_the_same(&menus("Flip", true), &[]));
        assert_eq!(
            actions(&menus("Flip", true)),
            [("flip-board", true), ("puzzle-hint", false)]
        );
    }
}
