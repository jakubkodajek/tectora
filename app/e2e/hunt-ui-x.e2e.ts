// Hunt 2026-12-31-whole-ui, package X: what the Export dialog writes when the
// job changes behind the open save dialog. The native dialog is a promise the
// test answers; waits are on the editor's shown state, a held route, a toast.
import fs from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";
import { FILES_DIR } from "./env";
import { openEditor } from "./editor";
import { createExample, expect, test, type App } from "./fixtures";
import { cs } from "./i18n";
import { hold } from "./review";

const GARAGE = { name: "Garáž", points: [[20, 0], [26, 0], [26, 6], [20, 6]] };
const exportDialog = (page: Page) => page.getByRole("dialog", { name: cs("export.title") });
const out = (name: string) => path.join(FILES_DIR, name);

async function openExport(app: App) {
  await app.toolbar(cs("tool.export")).click();
  const dlg = exportDialog(app.page);
  await expect(dlg.getByRole("button", { name: "PNG", exact: true })).toBeEnabled();
  return dlg;
}

async function start(app: App, name: string) {
  const id = await createExample("gable", name);
  // The sheet carries the time: one minute for all files of a test.
  await app.page.clock.setFixedTime(new Date("2026-12-31T10:00:00"));
  await openEditor(app, name);
  await app.saved();
  await openExport(app);
  return id;
}

/** Presses `button`; the save dialog stays open until `answer(path)`. */
async function pressAndHold(page: Page, button: "PNG" | "PDF") {
  await page.evaluate(() => {
    const w = window as any;
    w.__save = undefined;
    w.prompt = () => new Promise((ok) => (w.__save = ok));
  });
  await exportDialog(page).getByRole("button", { name: button, exact: true }).click();
  await page.waitForFunction(() => !!(window as any).__save);
  return (file: string) => page.evaluate((f) => (window as any).__save(f), file);
}

const saved = (app: App, file: string) => app.toasts().filter({ hasText: cs("export.saved") }).filter({ hasText: file });

async function savePng(app: App, name: string): Promise<Buffer> {
  const file = out(name);
  await (await pressAndHold(app.page, "PNG"))(file);
  await expect(saved(app, file)).toHaveCount(1);
  return fs.readFileSync(file);
}

test("ERR-02: a PNG saved while the preview of an AI's change is out shows the changed roof", async ({ app, page, mcp }) => {
  const id = await start(app, "X png");
  const old = await savePng(app, "old.png");
  const answer = await pressAndHold(page, "PNG");
  const held = await hold(page, "export_preview");
  await mcp.call("update_edges", { id, changes: [{ all: true, pitch_deg: 25 }], summary: "Sklon 25°" });
  await expect.poll(() => held.held(), { timeout: 10_000 }).toBeGreaterThan(0);
  await answer(out("during.png"));
  held.release();
  await expect(saved(app, out("during.png"))).toHaveCount(1);
  const during = fs.readFileSync(out("during.png"));
  await expect(exportDialog(page).getByTestId("export-stale")).toHaveCount(0);
  const now = await savePng(app, "now.png");
  expect(now.equals(old), "the change shows on the sheet").toBe(false);
  expect(during.equals(old), "the file is the roof before the change").toBe(false);
  expect(during.equals(now), "the file is the roof as it is").toBe(true);
});

test("ERR-02: a PNG saved after an AI cleared and redrew the roof, which closed the Export dialog, shows the new roof", async ({ app, page, mcp }) => {
  const id = await start(app, "X redrawn");
  const answer = await pressAndHold(page, "PNG");
  await mcp.call("clear_roof", { id, summary: "Smazáno" });
  await expect(exportDialog(page)).toHaveCount(0);
  await mcp.call("add_part", { id, part: GARAGE, summary: "Garáž" });
  await expect(app.toolbar(cs("tool.export"))).toBeEnabled();
  await answer(out("during.png"));
  await expect(saved(app, out("during.png"))).toHaveCount(1);
  const during = fs.readFileSync(out("during.png"));
  await openExport(app);
  const now = await savePng(app, "now.png");
  expect(during.equals(now), "the file is the roof as it is").toBe(true);
});

for (const kind of ["PDF", "PNG"] as const) {
  test(`ERR-03: a ${kind} of a roof an AI removed while the save dialog was open is not written, and the user is told`, async ({ app, page, mcp }) => {
    const id = await start(app, `X gone ${kind}`);
    const file = out(`gone.${kind.toLowerCase()}`);
    const answer = await pressAndHold(page, kind);
    await mcp.call("clear_roof", { id, summary: "Smazáno" });
    await expect(exportDialog(page)).toHaveCount(0);
    await answer(file);
    // Either outcome is a toast that names it.
    const outcome = app.toasts().filter({ hasText: new RegExp(`${cs("export.saved")}|${cs("export.notSaved")}`) });
    await expect(outcome).toHaveCount(1);
    await expect(outcome).toContainText(cs("export.notSaved"));
    await expect(outcome).toContainText(cs("export.roofChanged"));
    if (process.env.TECTORA_SHOTS) await page.screenshot({ path: `${process.env.TECTORA_SHOTS}x-gone-${kind}.png` });
    expect(fs.existsSync(file)).toBe(false);
  });

  test(`ERR-07: a save dialog that fails for the ${kind} is an export error`, async ({ app, page }) => {
    await start(app, `X refused ${kind}`);
    await page.evaluate(() => ((window as any).prompt = () => Promise.reject(new Error("e2e: no dialog"))));
    await exportDialog(page).getByRole("button", { name: kind, exact: true }).click();
    await expect(app.toasts().filter({ hasText: cs("err.action.export") })).toHaveCount(1);
    app.errors.length = 0;
  });
}

test("EXPORT-NOTE-IMG: a sheet the browser cannot draw is said in place of the preview, and a good one shows again", async ({ app, page, mcp }) => {
  const id = await start(app, "X broken");
  const dlg = exportDialog(page);
  await page.route("**/export_preview", async (route) => {
    const res = await route.fetch();
    const body = await res.json();
    body.ok.svg = "<svg xmlns='http://www.w3.org/2000/svg'><g>";
    await route.fulfill({ response: res, json: body });
  });
  await mcp.call("update_edges", { id, changes: [{ all: true, pitch_deg: 25 }], summary: "Sklon 25°" });
  await expect(dlg.getByTestId("export-no-preview")).toContainText(cs("export.noPreview"));
  await expect(dlg.locator(".paper img")).toHaveCount(0);
  // TECTORA_SHOTS=<folder>/ saves a screenshot (fix evidence).
  if (process.env.TECTORA_SHOTS) await page.screenshot({ path: `${process.env.TECTORA_SHOTS}x-no-preview.png` });
  await page.unroute("**/export_preview");
  await mcp.call("update_edges", { id, changes: [{ all: true, pitch_deg: 30 }], summary: "Sklon 30°" });
  await expect(dlg.locator(".paper img")).toBeVisible();
  await expect(dlg.getByTestId("export-no-preview")).toHaveCount(0);
});
