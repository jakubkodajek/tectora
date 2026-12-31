//! The app's menu, in the language of the UI.
//!
//! Tauri's default menu has fixed English names, and its Quit (macOS) and
//! Exit (Windows) end the app without a close request, so the window's guard
//! for unsaved edits never ran (ERR-022, MENU-02): macOS sends `terminate:`,
//! Windows posts `WM_QUIT`. The same menu is therefore built here, with an
//! item of Tectora's own for both. The names come from the UI
//! (`set_menu_texts`), which knows the language; until it has started they
//! are English.

use serde::Deserialize;
use tauri::menu::{
    AboutMetadata, HELP_SUBMENU_ID, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu,
    WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Runtime};

/// The id of Tectora's own Quit / Exit item.
pub const QUIT_ID: &str = "tectora-quit";

/// The names of the menus and their items (`appmenu.*` of the UI's texts).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuTexts {
    file: String,
    edit: String,
    view: String,
    window: String,
    help: String,
    about: String,
    services: String,
    hide: String,
    hide_others: String,
    /// macOS.
    quit: String,
    /// Windows.
    exit: String,
    close: String,
    undo: String,
    redo: String,
    cut: String,
    copy: String,
    paste: String,
    select_all: String,
    fullscreen: String,
    minimize: String,
    maximize: String,
    /// macOS's name of Maximize.
    zoom: String,
}

impl Default for MenuTexts {
    fn default() -> Self {
        let s = String::from;
        Self {
            file: s("File"),
            edit: s("Edit"),
            view: s("View"),
            window: s("Window"),
            help: s("Help"),
            about: s("About Tectora"),
            services: s("Services"),
            hide: s("Hide Tectora"),
            hide_others: s("Hide Others"),
            quit: s("Quit Tectora"),
            exit: s("Exit"),
            close: s("Close Window"),
            undo: s("Undo"),
            redo: s("Redo"),
            cut: s("Cut"),
            copy: s("Copy"),
            paste: s("Paste"),
            select_all: s("Select All"),
            fullscreen: s("Toggle Full Screen"),
            minimize: s("Minimize"),
            maximize: s("Maximize"),
            zoom: s("Zoom"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Platform {
    Mac,
    Windows,
    Linux,
}

const HERE: Platform = if cfg!(target_os = "macos") {
    Platform::Mac
} else if cfg!(windows) {
    Platform::Windows
} else {
    Platform::Linux
};

/// What an item does. All but `Quit` are the system's own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Role {
    Separator,
    About,
    Services,
    Hide,
    HideOthers,
    /// Tectora's own: closes the window, which asks about unsaved edits.
    Quit,
    Close,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Fullscreen,
    Minimize,
    Maximize,
}

/// One menu of the bar.
struct Bar<'a> {
    /// The id macOS finds its Window and Help menus by.
    id: Option<&'static str>,
    title: &'a str,
    items: Vec<(Role, &'a str)>,
}

/// The menus of `platform`, as Tauri's default menu has them.
fn layout<'a>(platform: Platform, app_name: &'a str, t: &'a MenuTexts) -> Vec<Bar<'a>> {
    use Role::*;
    let mac = platform == Platform::Mac;
    let line = (Separator, "");
    let mut bars = Vec::new();
    let mut bar = |id, title, items| bars.push(Bar { id, title, items });
    if mac {
        let items = vec![
            (About, t.about.as_str()),
            line,
            (Services, &t.services),
            line,
            (Hide, &t.hide),
            (HideOthers, &t.hide_others),
            line,
            (Quit, &t.quit),
        ];
        bar(None, app_name, items);
    }
    match platform {
        Platform::Mac => bar(None, &t.file, vec![(Close, t.close.as_str())]),
        Platform::Windows => {
            let items = vec![(Close, t.close.as_str()), (Quit, &t.exit)];
            bar(None, &t.file, items);
        }
        Platform::Linux => {}
    }
    let items = vec![
        (Undo, t.undo.as_str()),
        (Redo, &t.redo),
        line,
        (Cut, &t.cut),
        (Copy, &t.copy),
        (Paste, &t.paste),
        (SelectAll, &t.select_all),
    ];
    bar(None, &t.edit, items);
    if mac {
        bar(None, &t.view, vec![(Fullscreen, t.fullscreen.as_str())]);
    }
    let maximize = if mac { &t.zoom } else { &t.maximize };
    let mut items = vec![(Minimize, t.minimize.as_str()), (Maximize, maximize)];
    if mac {
        items.push(line);
    }
    items.push((Close, &t.close));
    bar(Some(WINDOW_SUBMENU_ID), &t.window, items);
    // macOS has About in the app's menu and its search field in Help.
    let items = if mac {
        vec![]
    } else {
        vec![(About, t.about.as_str())]
    };
    bar(Some(HELP_SUBMENU_ID), &t.help, items);
    bars
}

fn item<R: Runtime>(
    app: &AppHandle<R>,
    role: Role,
    text: &str,
) -> tauri::Result<Box<dyn IsMenuItem<R>>> {
    let name = Some(text);
    Ok(Box::new(match role {
        Role::Quit => {
            // Alt+F4 closes the window on Windows already.
            let keys = cfg!(target_os = "macos").then_some("CmdOrCtrl+Q");
            let quit = MenuItem::with_id(app, QUIT_ID, text, true, keys)?;
            return Ok(Box::new(quit));
        }
        Role::Separator => PredefinedMenuItem::separator(app)?,
        Role::About => PredefinedMenuItem::about(app, name, Some(about(app)))?,
        Role::Services => PredefinedMenuItem::services(app, name)?,
        Role::Hide => PredefinedMenuItem::hide(app, name)?,
        Role::HideOthers => PredefinedMenuItem::hide_others(app, name)?,
        Role::Close => PredefinedMenuItem::close_window(app, name)?,
        Role::Undo => PredefinedMenuItem::undo(app, name)?,
        Role::Redo => PredefinedMenuItem::redo(app, name)?,
        Role::Cut => PredefinedMenuItem::cut(app, name)?,
        Role::Copy => PredefinedMenuItem::copy(app, name)?,
        Role::Paste => PredefinedMenuItem::paste(app, name)?,
        Role::SelectAll => PredefinedMenuItem::select_all(app, name)?,
        Role::Fullscreen => PredefinedMenuItem::fullscreen(app, name)?,
        Role::Minimize => PredefinedMenuItem::minimize(app, name)?,
        Role::Maximize => PredefinedMenuItem::maximize(app, name)?,
    }))
}

/// What About shows, as in Tauri's default menu.
fn about<R: Runtime>(app: &AppHandle<R>) -> AboutMetadata<'static> {
    let info = app.package_info();
    let bundle = &app.config().bundle;
    AboutMetadata {
        name: Some(info.name.clone()),
        version: Some(info.version.to_string()),
        copyright: bundle.copyright.clone(),
        authors: bundle.publisher.clone().map(|p| vec![p]),
        ..Default::default()
    }
}

fn build<R: Runtime>(app: &AppHandle<R>, texts: &MenuTexts) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    for bar in layout(HERE, &app.package_info().name, texts) {
        let sub = match bar.id {
            Some(id) => Submenu::with_id(app, id, bar.title, true)?,
            None => Submenu::new(app, bar.title, true)?,
        };
        for (role, text) in bar.items {
            sub.append(&*item(app, role, text)?)?;
        }
        menu.append(&sub)?;
    }
    Ok(menu)
}

/// The menu the app starts with, until the UI gives its texts.
pub fn at_start<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    build(app, &MenuTexts::default())
}

/// Puts the menu with these `texts` in place of the one there is.
pub fn rename<R: Runtime>(app: &AppHandle<R>, texts: &MenuTexts) -> tauri::Result<()> {
    app.set_menu(build(app, texts)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles(platform: Platform) -> Vec<Vec<Role>> {
        layout(platform, "Tectora", &MenuTexts::default())
            .iter()
            .map(|b| b.items.iter().map(|(r, _)| *r).collect())
            .collect()
    }

    /// MENU-02, ERR-022: the menu's way out of the app is Tectora's own item
    /// on both systems, never the system's, which skips the close guard.
    #[test]
    fn quit_and_exit_are_the_apps_own_item() {
        let texts = MenuTexts::default();
        for (platform, title, name) in [
            (Platform::Mac, "Tectora", "Quit Tectora"),
            (Platform::Windows, "File", "Exit"),
        ] {
            let bars = layout(platform, "Tectora", &texts);
            let first = &bars[0];
            assert_eq!(first.title, title, "{platform:?}");
            let last = first.items.last();
            assert_eq!(last, Some(&(Role::Quit, name)), "{platform:?}");
        }
        let src = include_str!("menu.rs");
        assert!(!src.contains(concat!("PredefinedMenuItem", "::quit(")));
        assert!(!src.contains(concat!("Menu", "::default(")));
    }

    #[test]
    fn every_platform_has_the_menus_of_tauris_default() {
        use Role::*;
        let edit = vec![Undo, Redo, Separator, Cut, Copy, Paste, SelectAll];
        assert_eq!(
            roles(Platform::Windows),
            [
                vec![Close, Quit],
                edit.clone(),
                vec![Minimize, Maximize, Close],
                vec![About]
            ]
        );
        assert_eq!(
            roles(Platform::Linux),
            [edit.clone(), vec![Minimize, Maximize, Close], vec![About]]
        );
        let app = vec![
            About, Separator, Services, Separator, Hide, HideOthers, Separator, Quit,
        ];
        assert_eq!(
            roles(Platform::Mac),
            [
                app,
                vec![Close],
                edit,
                vec![Fullscreen],
                vec![Minimize, Maximize, Separator, Close],
                vec![]
            ]
        );
    }

    /// The UI's texts name every menu and item: none keeps an English name.
    #[test]
    fn every_name_comes_from_the_texts() {
        let keys = "file edit view window help about services hide hideOthers quit exit close \
                    undo redo cut copy paste selectAll fullscreen minimize maximize zoom";
        let sent: serde_json::Map<_, _> = keys
            .split_whitespace()
            .map(|k| (k.to_string(), format!("cs {k}").into()))
            .collect();
        let texts: MenuTexts = serde_json::from_value(sent.into()).unwrap();
        for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
            for bar in layout(platform, "cs app", &texts) {
                assert!(bar.title.starts_with("cs "), "{platform:?} {}", bar.title);
                for (role, text) in bar.items {
                    assert!(
                        role == Role::Separator || text.starts_with("cs "),
                        "{role:?}"
                    );
                }
            }
        }
    }
}
