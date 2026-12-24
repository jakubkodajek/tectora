// No edit puts two roof objects in one place (`INP-005`, owner 2026-12-24): what
// the plan shows while an object is over a place the core refuses, and that
// nothing lands there. TECTORA_SHOTS=<folder>/ keeps a screenshot of the red
// states in both themes.
import type { Page } from "@playwright/test";
import { bar, clickPlan, dormerDialog, openEditor, planMap, setField, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject, writeOldJob, type App } from "./fixtures";
import { cs } from "./i18n";

const refused = (page: Page) => page.getByTestId("plan-refused");
const square = (x: number, y: number, side: number, height: number) => ({
  corners: [[x, y], [x + side, y], [x + side, y + side], [x, y + side]].map(([a, b]) => ({ x: a, y: b })),
  height,
});

/** The gable example with a chimney from (4, 1.5) to (5, 2.5) and a window at (8, 1.5). */
async function stage(name: string) {
  const id = await createExample("gable", name);
  const p = await loadProject(id);
  p.dormers = [];
  p.towers = [];
  p.roof_openings = [];
  p.chimneys = [square(4, 1.5, 1, 9)];
  p.windows = [{ x: 8, y: 1.5, width: 0.78, height: 1.18 }];
  await bridge("save_project", { id, project: p });
  return id;
}

async function shot(page: Page, name: string) {
  const dir = process.env.TECTORA_SHOTS;
  if (dir) await page.screenshot({ path: `${dir}${name}.png` });
}

type Theme = "light" | "dark";
const THEMES: Theme[] = ["light", "dark"];

/** Opens job `name` in `theme`, which the settings file holds. */
async function openIn(theme: Theme, app: App, name: string) {
  if (theme === "dark") await bridge("update_settings", { patch: { theme } });
  await openEditor(app, name);
  if (theme === "dark") await expect(app.page.locator("html")).toHaveAttribute("data-theme", theme);
}

/** The danger colour of the theme on the page, as the browser resolves it. */
const danger = (page: Page) =>
  page.evaluate(() => {
    const el = document.createElement("i");
    el.style.color = "var(--danger)";
    document.body.append(el);
    const c = getComputedStyle(el).color;
    el.remove();
    return c;
  });
const stroke = (page: Page, sel: string) => page.locator(sel).first().evaluate((e) => getComputedStyle(e).stroke);

for (const theme of THEMES) {
  test(`an object over another one is red with the reason, and a drop there changes nothing (${theme})`, async ({ app, page }) => {
    const id = await stage(`Overlap ${theme}`);
    const before = await loadProject(id);
    await openIn(theme, app, `Overlap ${theme}`);
    await expect(page.locator("path.opening.window")).toBeVisible();
    const at = await planMap(page);
    const box = (await page.locator("path.opening.window").boundingBox())!;
    const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    const by = { x: at(4.3, 0).x - at(8, 0).x, y: 0 };

    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(from.x + by.x / 2, from.y, { steps: 5 });
    await expect(refused(page)).toHaveCount(0);
    await page.mouse.move(from.x + by.x, from.y, { steps: 5 });
    await expect(refused(page)).toHaveText(cs("opening.taken", { over: cs("opening.chimney").toLowerCase(), m: 1 }));
    await expect(page.locator("path.opening.window.refused")).toHaveCount(1);
    expect(await stroke(page, "path.opening.window.refused")).toBe(await danger(page));
    await shot(page, `drag-window-on-chimney-${theme}`);
    // Free again beside it, red again over it: the answer follows the pointer.
    await page.mouse.move(from.x + by.x / 2, from.y, { steps: 5 });
    await expect(refused(page)).toHaveCount(0);
    // Below the eave: no roof there.
    await page.mouse.move(from.x + by.x / 2, at(0, -4).y, { steps: 5 });
    await expect(refused(page)).toHaveText(cs("opening.offRoof.title"));
    await shot(page, `drag-window-off-roof-${theme}`);
    await page.mouse.move(from.x + by.x, from.y, { steps: 5 });
    await expect(refused(page)).toBeVisible();
    await page.mouse.up();

    await expect(refused(page)).toHaveCount(0);
    await expect(app.toasts().filter({ hasText: cs("opening.overlap.title") })).toHaveCount(1);
    // Back where it was: 3.5 m from the drop (its outline is thicker now).
    await expect.poll(async () => Math.abs((await page.locator("path.opening.window").boundingBox())!.x - box.x)).toBeLessThan(4);
    expect(await app.dialogs()).toEqual([]);
    expect((await loadProject(id)).windows).toEqual(before.windows);
  });
}

for (const theme of THEMES) {
  test(`the place a click would take is shown red before the click, which places nothing (${theme})`, async ({ app, page }) => {
    const id = await stage("Overlap click");
    await openIn(theme, app, "Overlap click");
    const at = await planMap(page);
    await tool(page, "tool.window").click();
    const on = at(4.4, 1.7);
    await page.mouse.move(on.x, on.y, { steps: 3 });
    await expect(refused(page)).toHaveText(cs("opening.taken", { over: cs("opening.chimney").toLowerCase(), m: 1 }));
    await expect(refused(page).locator("path")).toHaveCount(1);
    await shot(page, `place-window-on-chimney-${theme}`);
    await page.mouse.click(on.x, on.y);
    await expect(app.toasts().filter({ hasText: cs("opening.overlap.title") })).toHaveCount(1);
    expect((await loadProject(id)).windows).toHaveLength(1);
    await expect(refused(page)).toHaveCount(0);

    // Beside it the same tool places the window.
    await tool(page, "tool.window").click();
    await clickPlan(page, 2, 1.7);
    await waitForProject(id, (p) => p.windows.length === 2);
  });
}

for (const theme of THEMES) {
  test(`a size that would reach another object is not taken (${theme})`, async ({ app, page }) => {
    const id = await stage("Overlap field");
    await openIn(theme, app, "Overlap field");
    await page.locator("path.opening.chimney").click();
    // In the bar: the field names what is in the way, the message both.
    const chimney = bar(page, "opening.chimney");
    const inBar = chimney.getByLabel(cs("opening.width")).first();
    await setField(inBar, "5");
    await expect(inBar).toHaveAttribute("title", cs("opening.taken", { over: cs("opening.window").toLowerCase(), m: 1 }));
    await expect(app.toasts().filter({ hasText: cs("opening.overlap.title") })).toHaveCount(1);
    await chimney.getByTestId("object-properties").click();
    const dlg = page.getByTestId("object-dialog");
    const field = dlg.getByLabel(cs("opening.width")).first();
    await setField(field, "5");
    await expect(field).toHaveAttribute("aria-invalid", "true");
    await expect(field).toHaveAttribute("title", cs("opening.overlap", { what: cs("opening.chimney").toLowerCase(), n: 1, over: cs("opening.window").toLowerCase(), m: 1 }));
    await shot(page, `field-chimney-into-window-${theme}`);
    await page.getByTestId("object-dialog-ok").click();
    await expect(dlg).toHaveCount(0);
    expect((await loadProject(id)).chimneys[0].corners[1].x).toBe(5);
  });
}

for (const theme of THEMES) {
  test(`a job saved with an overlap calculates and names the two until they are apart (${theme})`, async ({ app, page }) => {
    const id = await stage("Overlap old");
    const p = await loadProject(id);
    p.windows[0].x = 4.3;
    writeOldJob(id, p);
    await openIn(theme, app, "Overlap old");
    const said = page.getByText(cs("res.warn.objects_overlap_named", { what: cs("opening.window").toLowerCase(), n: 1, over: cs("opening.chimney").toLowerCase(), m: 1, k: 1 }));
    await expect(said.first()).toBeVisible();
    await expect(page.locator(".results .hero strong")).toContainText("m²");
    await shot(page, `saved-overlap-${theme}`);
    await page.locator("path.opening.chimney").click({ position: { x: 3, y: 3 } });
    await page.keyboard.press("Delete");
    await expect(said).toHaveCount(0);
    await waitForProject(id, (q) => q.chimneys.length === 0 && q.windows.length === 1);
  });
}

for (const theme of THEMES) {
  test(`the dialog of a new dormer over a chimney says what is there, and OK stores nothing (${theme})`, async ({ app, page }) => {
    const id = await stage("Overlap dormer");
    await openIn(theme, app, "Overlap dormer");
    await tool(page, "tool.dormer").click();
    // Its front crosses the chimney, so the chimney is not on the dormer's own roof.
    await clickPlan(page, 4.5, 1.7);
    const dlg = dormerDialog(page);
    const ok = dlg.getByRole("button", { name: cs("common.ok"), exact: true });
    await ok.click();
    await expect(dlg).toContainText(cs("opening.taken", { over: cs("opening.chimney").toLowerCase(), m: 1 }));
    await expect(ok).toBeDisabled();
    await shot(page, `dormer-dialog-over-chimney-${theme}`);
    expect((await loadProject(id)).dormers).toHaveLength(0);
  });
}
