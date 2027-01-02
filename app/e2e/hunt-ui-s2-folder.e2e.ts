// HOME-05 (hunt 2026-12-31): a chosen jobs folder that could not be opened at
// start is told, with the folder used instead, at start and in Settings.
import fs from "node:fs";
import path from "node:path";
import { CONFIG_DIR, FILES_DIR, LIBRARY_DIR } from "./env";
import { bridge, expect, test } from "./fixtures";
import { LOCALES, tr } from "./i18n";

for (const locale of LOCALES) {
  test(`the start says that the chosen jobs folder could not be opened, and Settings too (HOME-05, ${locale})`, async ({ app, page }) => {
    const chosen = path.join(FILES_DIR, "disk", "Jobs");
    fs.writeFileSync(path.join(CONFIG_DIR, "settings.json"), JSON.stringify({ projects_dir: chosen }));
    await bridge("__folder", { unreachable: chosen });
    await app.open({ locale });
    const toast = app.toasts().filter({ hasText: tr(locale, "err.projects_dir_unreachable", { id: chosen, in_use: LIBRARY_DIR }) });
    await expect(toast).toHaveCount(1);
    await toast.getByRole("button", { name: tr(locale, "settings.damaged.open") }).click();
    await expect(page.getByTestId("folder-unreachable")).toHaveText(tr(locale, "settings.projectsDirUnreachable", { path: chosen }));
  });
}
