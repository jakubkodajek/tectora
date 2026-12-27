// How often Results and Workings ask the core for the breakdown (PERF-002):
// once per edit, after its calculation, and always for the job as it is now.
// The figures shown are compared with the core's own of the saved job.
import type { Page } from "@playwright/test";
import { bar, firstArea, openEditor, planXY, selectWall } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";

/** The requests to `cmd` sent from now on. */
function count(page: Page, cmd: string): () => number {
  let n = 0;
  page.on("request", (r) => {
    if (r.method() === "POST" && r.url().endsWith(`/${cmd}`)) n++;
  });
  return () => n;
}

const m2 = (v: number) => v.toFixed(2).replace(".", ",");

/** What the core deducts from the saved job's roof, as shown. */
async function deducted(id: string): Promise<string> {
  const b = await bridge<any>("calc_breakdown", { project: await loadProject(id) });
  return m2(b.parts.flatMap((p: any) => p.openings ?? []).reduce((a: number, o: any) => a + o.area, 0));
}

/** A gable roof with a chimney, its Results shown. */
async function chimneyJob(app: any, page: Page, name: string) {
  const id = await createExample("gable", name);
  const p = await loadProject(id);
  p.chimneys = [{ corners: [{ x: 3, y: 2 }, { x: 3.6, y: 2 }, { x: 3.6, y: 2.6 }, { x: 3, y: 2.6 }], height: 0 }];
  await bridge("save_project", { id, project: p });
  await openEditor(app, name);
  await firstArea(page);
  const line = page.locator(".results").getByTestId("res-deducted");
  await expect(line).toContainText(await deducted(id));
  await app.saved();
  return { id, line };
}

async function typePitch(page: Page, v: number) {
  const pitch = bar(page, "def.title").getByLabel(cs("edge.pitch")).first();
  await pitch.fill(String(v));
  await pitch.press("Enter");
}

test("PERF-002: an edit asks for one breakdown in Results, and the line shows the new roof's deduction", async ({ app, page }) => {
  const { id, line } = await chimneyJob(app, page, "Postup jednou");
  await selectWall(page, 0);
  const before = (await line.textContent()) ?? "";
  const asked = count(page, "calc_breakdown");
  await typePitch(page, 60);
  await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === 60);
  await expect(line).toBeVisible();
  await expect(line).toContainText(await deducted(id));
  await expect(line).not.toHaveText(before);
  await app.saved();
  expect(asked()).toBe(1);
  expect(app.errors).toEqual([]);
});

test("PERF-002: an edit asks for one breakdown in Workings, and it shows the new roof", async ({ app, page }) => {
  const { id } = await chimneyJob(app, page, "Postup karta");
  await page.getByRole("tab", { name: cs("dock.breakdown") }).click();
  const area = page.getByRole("region", { name: cs("bd.title") }).locator("h4.part b");
  await expect(area).toHaveCount(1);
  await selectWall(page, 0);
  const asked = count(page, "calc_breakdown");
  await typePitch(page, 60);
  await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === 60);
  const b = await bridge<any>("calc_breakdown", { project: await loadProject(id) });
  await expect(area).toContainText(m2(b.parts[0].roof_area));
  await expect(page.getByTestId("bd-stale")).toHaveCount(0);
  await app.saved();
  expect(asked()).toBe(1);
  expect(app.errors).toEqual([]);
});

test("PERF-002: a drag that ends where it began changes no result, and the deducted line still comes back", async ({ app, page }) => {
  const { id, line } = await chimneyJob(app, page, "Postup zpět");
  const before = (await line.textContent()) ?? "";
  const at = await planXY(page, 3.3, 2.3);
  const calcs = count(page, "calc");
  const asked = count(page, "calc_breakdown");
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  for (const d of [8, 16, 24, 16, 8, 0]) {
    await page.mouse.move(at.x + d, at.y);
    await expect(line).toBeVisible();
  }
  await page.mouse.up();
  await expect(line).toHaveText(before);
  await expect(page.locator(".results").getByTestId("res-deducted-waiting")).toHaveCount(0);
  expect(calcs(), "the drag calculated").toBeGreaterThan(1);
  // The drop puts the same job in place once more, without a calculation.
  expect(asked()).toBeLessThanOrEqual(calcs() + 1);
  expect((await loadProject(id)).chimneys[0].corners[0]).toEqual({ x: 3, y: 2 });
});

test("PERF-002: when the calculation fails twice in a row, Workings still ends its waiting and shows the next roof", async ({ app, page }) => {
  const { id } = await chimneyJob(app, page, "Postup chyba");
  await page.getByRole("tab", { name: cs("dock.breakdown") }).click();
  const bd = page.getByRole("region", { name: cs("bd.title") });
  await expect(bd.locator("h4.part b")).toHaveCount(1);
  await selectWall(page, 0);
  const err = { status: 200, contentType: "application/json", body: JSON.stringify({ err: { code: "too_complex", detail: "e2e" } }) };
  await page.route("**/calc", (r) => r.fulfill(err));
  await page.route("**/calc_breakdown", (r) => r.fulfill(err));
  for (const v of [50, 55]) {
    await typePitch(page, v);
    await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === v);
    await expect(bd).toContainText(cs("bd.error"));
    await expect(bd).toHaveAttribute("aria-busy", "false");
  }
  await page.unroute("**/calc");
  await page.unroute("**/calc_breakdown");
  await typePitch(page, 60);
  await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === 60);
  const b = await bridge<any>("calc_breakdown", { project: await loadProject(id) });
  await expect(bd.locator("h4.part b")).toContainText(m2(b.parts[0].roof_area));
  app.errors.length = 0;
});
