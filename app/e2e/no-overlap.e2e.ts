// No edit puts two roof objects in one place (`INP-005`, owner 2026-12-24): what
// the plan shows while an object is over a place the core refuses (red alone,
// the reason only for screen readers, owner 2026-12-29, `INP-006`), and that
// nothing lands there. TECTORA_SHOTS=<folder>/ keeps a screenshot of the red
// states in both themes.
import type { Page } from "@playwright/test";
import { bar, clickPlan, dormerDialog, openEditor, planMap, setField, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject, writeOldJob, type App } from "./fixtures";
import { cs } from "./i18n";
import { buildDormer, defaultParams } from "../src/lib/dormers";

const refused = (page: Page) => page.getByTestId("plan-refused");
/** The refused place is red without words: its reason is there for screen readers, not seen (owner 2026-12-29). */
const unsaid = (page: Page) => expect(refused(page).locator("text")).toHaveCSS("opacity", "0");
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
  test(`an object over another one is only red, and a drop there changes nothing and says nothing (${theme})`, async ({ app, page }) => {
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
    await unsaid(page);
    await expect(page.locator("path.opening.window.refused")).toHaveCount(1);
    // Nor do the Results say it: their warnings are those from before the drag
    // (the drawn place is calculated meanwhile, which had listed the overlap).
    await page.waitForTimeout(600);
    await expect(page.locator(".results .warn")).toHaveCount(0);
    expect(await stroke(page, "path.opening.window.refused")).toBe(await danger(page));
    await shot(page, `drag-window-on-chimney-${theme}`);
    // Free again beside it, red again over it: the answer follows the pointer.
    await page.mouse.move(from.x + by.x / 2, from.y, { steps: 5 });
    await expect(refused(page)).toHaveCount(0);
    // Below the eave: no roof there.
    await page.mouse.move(from.x + by.x / 2, at(0, -4).y, { steps: 5 });
    await expect(refused(page)).toHaveText(cs("opening.offRoof.title"));
    await unsaid(page);
    await shot(page, `drag-window-off-roof-${theme}`);
    await page.mouse.move(from.x + by.x, from.y, { steps: 5 });
    await expect(refused(page)).toBeVisible();
    await page.mouse.up();

    await expect(refused(page)).toHaveCount(0);
    // Back where it was: 3.5 m from the drop (its outline is thicker now).
    await expect.poll(async () => Math.abs((await page.locator("path.opening.window").boundingBox())!.x - box.x)).toBeLessThan(4);
    expect(await app.dialogs()).toEqual([]);
    expect((await loadProject(id)).windows).toEqual(before.windows);
    await expect(app.toasts()).toHaveCount(0);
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
    await unsaid(page);
    await expect(refused(page).locator("path")).toHaveCount(1);
    await shot(page, `place-window-on-chimney-${theme}`);
    await page.mouse.click(on.x, on.y);
    await expect(refused(page)).toHaveCount(0);
    expect((await loadProject(id)).windows).toHaveLength(1);

    // Beside it the same tool places the window: an edit that waits for the
    // refused one, so by now its notice would have come.
    await tool(page, "tool.window").click();
    await clickPlan(page, 2, 1.7);
    await waitForProject(id, (p) => p.windows.length === 2);
    await expect(app.toasts()).toHaveCount(0);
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

/** The gable example with a gable dormer 2.5 m wide from (2, 1), a chimney and a window on the dormer's own roof. */
async function withDormer(name: string) {
  const id = await stage(name);
  const p = await loadProject(id);
  p.dormers = [buildDormer({ ...defaultParams("gable", { x: 2, y: 1 }, 0, 5), width: 2.5 })];
  p.chimneys = [square(2.4, 1.1, 0.3, 9)];
  p.windows = [{ x: 3.3, y: 1.3, width: 0.3, height: 0.3 }];
  await bridge("save_project", { id, project: p });
  return id;
}

/** Where the chimney and the window of `p` stand, seen from the start of dormer `dormer`, in mm. */
const onDormer = (p: any, chimney = 0, win = 0, dormer = 0) => {
  const s = p.dormers[dormer].edges[0].start;
  const mm = (v: number) => Math.round(v * 1000);
  return [p.chimneys[chimney].corners[0].x - s.x, p.chimneys[chimney].corners[0].y - s.y, p.windows[win].x - s.x, p.windows[win].y - s.y].map(mm);
};

test("a window with its middle on a dormer and a corner on the house is red, and the click places nothing", async ({ app, page }) => {
  const id = await withDormer("Overlap dormer edge");
  await openEditor(app, "Overlap dormer edge");
  const at = await planMap(page);
  await tool(page, "tool.window").click();
  // The dormer ends at x = 4.5; the new window, 0.78 m wide, reaches 4.78.
  const on = at(4.0, 1.3);
  await page.mouse.move(on.x, on.y, { steps: 3 });
  await expect(refused(page)).toHaveText(cs("opening.taken", { over: cs("tower.over.dormer"), m: 1 }));
  await unsaid(page);
  await shot(page, "place-window-on-dormer-edge");
  await page.mouse.click(on.x, on.y);
  await expect(refused(page)).toHaveCount(0);
  expect((await loadProject(id)).windows).toHaveLength(1);
  // A window placed next waits for the refused one: by then its notice would have come.
  await tool(page, "tool.window").click();
  await clickPlan(page, 8, 1.5);
  await waitForProject(id, (p) => p.windows.length === 2);
  await expect(app.toasts()).toHaveCount(0);
});

test("a dormer dragged off the roof is only red, and its drop goes back without a notice", async ({ app, page }) => {
  const id = await withDormer("Dormer off the roof");
  const before = await loadProject(id);
  await openEditor(app, "Dormer off the roof");
  const at = await planMap(page);
  const area = page.locator("g.dormer path.dormer-area").first();
  await expect(area).toBeVisible();
  const drawn = (await area.boundingBox())!;
  const from = at(2.2, 1.15);
  const below = at(2.2, -5);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(below.x, below.y, { steps: 8 });
  await expect(page.locator("g.dormer.refused")).toHaveCount(1);
  await expect(refused(page)).toHaveCount(1);
  await unsaid(page);
  await page.mouse.up();
  // Back where it stood: the notice, were there one, comes with that.
  await expect.poll(async () => Math.abs((await area.boundingBox())!.y - drawn.y)).toBeLessThan(4);
  await expect(page.locator("g.dormer.refused")).toHaveCount(0);
  expect((await loadProject(id)).dormers).toEqual(before.dormers);
  await expect(app.toasts()).toHaveCount(0);
});

test("a dormer dragged, nudged, placed or copied takes the chimney and the window on its own roof along", async ({ app, page }) => {
  const id = await withDormer("Dormer carries");
  let p = await loadProject(id);
  const was = onDormer(p);
  await openEditor(app, "Dormer carries");
  const at = await planMap(page);
  const area = page.locator("g.dormer path.dormer-area").first();
  await expect(area).toBeVisible();
  const chimney = page.locator("path.opening.chimney");
  const drawn = (await chimney.boundingBox())!;
  // The front's left half, clear of both objects.
  const from = at(2.2, 1.15);
  const by = at(4.2, 1.15).x - from.x;

  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + by / 2, from.y, { steps: 6 });
  await page.mouse.move(from.x + by, from.y, { steps: 6 });
  await page.waitForTimeout(400);
  await page.mouse.move(from.x + by + 1, from.y);
  // The chimney is drawn on the dormer while it moves, and nothing is red.
  await expect.poll(async () => Math.abs((await chimney.boundingBox())!.x - drawn.x - by)).toBeLessThan(4);
  await expect(refused(page)).toHaveCount(0);
  await shot(page, "drag-dormer-with-its-chimney");
  await page.mouse.up();
  await waitForProject(id, (q) => q.dormers[0].edges[0].start.x > 3.5);
  p = await loadProject(id);
  expect(onDormer(p)).toEqual(was);

  const start = p.dormers[0].edges[0].start.x;
  await page.keyboard.press("ArrowRight");
  await waitForProject(id, (q) => q.dormers[0].edges[0].start.x > start + 0.04);
  p = await loadProject(id);
  expect(onDormer(p)).toEqual(was);

  // The distance from the left in the dormer's bar, then a copy.
  const db = bar(page, "dormer.title");
  await setField(db.getByLabel(cs("place.fromLeft")).first(), "1.5");
  await waitForProject(id, (q) => q.dormers[0].edges[0].start.x < start - 0.5);
  p = await loadProject(id);
  for (const [i, v] of onDormer(p).entries()) expect(Math.abs(v - was[i])).toBeLessThanOrEqual(1);
  await db.locator(".which").click();
  await page.keyboard.press("Control+d");
  await waitForProject(id, (q) => q.dormers.length === 2);
  p = await loadProject(id);
  expect([p.chimneys.length, p.windows.length]).toEqual([2, 2]);
  for (const [i, v] of onDormer(p, 1, 1, 1).entries()) expect(Math.abs(v - was[i])).toBeLessThanOrEqual(2);
  expect(await app.dialogs()).toEqual([]);
  await expect(app.toasts().filter({ hasText: cs("opening.overlap.title") })).toHaveCount(0);

  // One Undo takes the copy back with its objects.
  await page.keyboard.press("Control+z");
  await waitForProject(id, (q) => q.dormers.length === 1 && q.chimneys.length === 1 && q.windows.length === 1);
});

test("a new start in the dormer's bar and window, and a turn, take the objects on its roof along", async ({ app, page }) => {
  const id = await withDormer("Dormer start");
  let p = await loadProject(id);
  const was = onDormer(p);
  await openEditor(app, "Dormer start");
  const front = (await planMap(page))(2.2, 1.15);
  await page.mouse.click(front.x, front.y);
  const db = bar(page, "dormer.title");
  await setField(db.getByLabel(/^X/), "4.5");
  await waitForProject(id, (q) => q.dormers[0].edges[0].start.x === 4.5);
  expect(onDormer(await loadProject(id))).toEqual(was);

  await db.getByRole("button", { name: cs("dormer.edit") }).click();
  const dlg = page.getByRole("dialog");
  await setField(dlg.getByLabel(/^X/), "6");
  await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
  await expect(dlg).toHaveCount(0);
  await waitForProject(id, (q) => q.dormers[0].edges[0].start.x === 6);
  expect(onDormer(await loadProject(id))).toEqual(was);

  // Turned about its start by 10 degrees, and they with it.
  await setField(db.getByLabel(cs("edge.direction")), "10");
  await waitForProject(id, (q) => q.dormers[0].end.y > 1.4);
  const now = onDormer(await loadProject(id));
  const [sin, cos] = [Math.sin(Math.PI / 18), Math.cos(Math.PI / 18)];
  const turned = [0, 2].flatMap((i) => [was[i] * cos - was[i + 1] * sin, was[i] * sin + was[i + 1] * cos]);
  for (const [i, v] of turned.entries()) expect(Math.abs(now[i] - v)).toBeLessThanOrEqual(2);
});

test("a dormer moved in its bar or window so that its chimney lands on another one or past the verge is refused there, and nothing is stored", async ({ app, page }) => {
  const id = await withDormer("Dormer carries onto");
  let p = await loadProject(id);
  p.windows = [];
  p.chimneys = [square(3.9, 1.1, 0.3, 9), square(9.9, 1.1, 0.3, 9)];
  await bridge("save_project", { id, project: p });
  p = await loadProject(id);
  await openEditor(app, "Dormer carries onto");
  const front = (await planMap(page))(2.2, 1.15);
  await page.mouse.click(front.x, front.y);
  const chimney = cs("opening.chimney");
  const both = cs("opening.overlap", { what: chimney.toLowerCase(), n: 1, over: chimney.toLowerCase(), m: 2 });
  const inBar = bar(page, "dormer.title").getByLabel(/^X/);
  await setField(inBar, "8");
  await expect(inBar).toHaveAttribute("title", both);
  await expect(app.toasts().filter({ hasText: cs("dormer.refusedTitle") })).toHaveCount(1);
  expect(await loadProject(id)).toEqual(p);

  await bar(page, "dormer.title").getByRole("button", { name: cs("dormer.edit") }).click();
  const dlg = page.getByRole("dialog");
  const ok = dlg.getByRole("button", { name: cs("common.ok"), exact: true });
  await setField(dlg.getByLabel(/^X/), "8");
  await ok.click();
  await expect(dlg.getByTestId("dormer-ok-blocked")).toHaveText(both);
  await expect(ok).toBeDisabled();
  // The chimney 1.9 m from the dormer's start, the verge at 12.5.
  await setField(dlg.getByLabel(/^X/), "10.4");
  await ok.click();
  await expect(dlg.getByTestId("dormer-ok-blocked")).toContainText(`${chimney} 1`);
  await expect(ok).toBeDisabled();
  await setField(dlg.getByLabel(/^X/), "5");
  await expect(ok).toBeEnabled();
  await ok.click();
  await expect(dlg).toHaveCount(0);
  await waitForProject(id, (q) => q.dormers[0].edges[0].start.x === 5);
  p = await loadProject(id);
  expect(p.chimneys.map((c: any) => c.corners[0].x)).toEqual([6.9, 9.9]);
});
