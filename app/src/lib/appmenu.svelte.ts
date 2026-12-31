// The app's native menu bar speaks the language of the UI (MENU-01). The
// shell builds it (app/src-tauri/src/menu.rs) from the texts sent here.

import { api } from "./api";
import { t } from "./i18n.svelte";

/** The names of the menus and their items, as `menu.rs` `MenuTexts` takes them. */
export function menuTexts(): Record<string, string> {
  return {
    file: t("appmenu.file"),
    edit: t("appmenu.edit"),
    view: t("appmenu.view"),
    window: t("appmenu.window"),
    help: t("appmenu.help"),
    about: t("appmenu.about"),
    services: t("appmenu.services"),
    hide: t("appmenu.hide"),
    hideOthers: t("appmenu.hideOthers"),
    quit: t("appmenu.quit"),
    exit: t("appmenu.exit"),
    close: t("appmenu.close"),
    undo: t("appmenu.undo"),
    redo: t("appmenu.redo"),
    cut: t("appmenu.cut"),
    copy: t("appmenu.copy"),
    paste: t("appmenu.paste"),
    selectAll: t("appmenu.selectAll"),
    fullscreen: t("appmenu.fullscreen"),
    minimize: t("appmenu.minimize"),
    maximize: t("appmenu.maximize"),
    zoom: t("appmenu.zoom"),
  };
}

/** Names the menu bar now and whenever the language changes; returns what ends it. */
export function followMenuLanguage(): () => void {
  return $effect.root(() => {
    // A menu that was not renamed stays usable in the language it had.
    $effect(() => void api.setMenuTexts(menuTexts()).catch(() => {}));
  });
}
