// A dormer or chimney no roof has is refused in the editor with the reason
// (`INP-007`): typed in the bar, or dragged over the ridge.
import fs from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";
import { bar, clickPlan, openEditor, planMap, setField } from "./editor";
import { LIBRARY_DIR } from "./env";
import { bridge, createExample, expect, loadProject, test } from "./fixtures";
import { cs } from "./i18n";
import { buildDormer, defaultParams } from "../src/lib/dormers";

async function shot(page: Page, name: string) {
  const dir = process.env.TECTORA_SHOTS;
  if (dir) await page.screenshot({ path: `${dir}${name}.png` });
}

const chimney = { corners: [{ x: 8, y: 1.5 }, { x: 8.6, y: 1.5 }, { x: 8.6, y: 2.1 }, { x: 8, y: 2.1 }], height: 6.5 };

test("a chimney's top far over the roof or in the ground is refused with the reason", async ({ app, page }) => {
  const id = await createExample("gable", "Vysoký komín");
  const p = await loadProject(id);
  p.chimneys = [chimney];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Vysoký komín");
  await clickPlan(page, 8.3, 1.8);
  const top = bar(page, "opening.chimney").getByLabel(cs("opening.top"));
  for (const v of ["500", "-2"]) {
    await setField(top, v);
    await expect(app.toasts().filter({ hasText: cs("opening.err.top") }).first()).toBeVisible();
    await shot(page, "chimney-top-refused");
  }
  expect((await loadProject(id)).chimneys[0].height).toBe(6.5);
});

test("a dormer dragged over the ridge goes back and says why", async ({ app, page }) => {
  const id = await createExample("gable", "Vikýř přes hřeben");
  const p = await loadProject(id);
  p.dormers = [];
  await bridge("save_project", { id, project: p });
  p.dormers = [buildDormer({ ...defaultParams("gable", { x: 4, y: 1 }, 0, 5.3) })];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Vikýř přes hřeben");
  const at = await planMap(page);
  const [a, b] = [at(5, 1.6), at(5, 6.6)];
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move(a.x, a.y - 20, { steps: 4 });
  await page.mouse.move(b.x, b.y, { steps: 10 });
  await expect(page.getByTestId("plan-refused")).toBeVisible();
  await shot(page, "dormer-over-ridge-refused");
  await page.mouse.up();
  await expect(app.toasts().filter({ hasText: cs("dormer.err.direction") }).first()).toBeVisible();
  expect((await loadProject(id)).dormers[0].edges[0].start).toMatchObject({ x: 4, y: 1 });
});

test("a chimney without a height goes down the slope", async ({ app, page }) => {
  const id = await createExample("gable", "Komín bez výšky");
  const p = await loadProject(id);
  p.chimneys = [{ corners: [{ x: 8, y: 2 }, { x: 8.6, y: 2 }, { x: 8.6, y: 2.6 }, { x: 8, y: 2.6 }], height: 0 }];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Komín bez výšky");
  const at = await planMap(page);
  const [a, b] = [at(8.3, 2.3), at(8.3, 1.3)];
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move(a.x, a.y + 10, { steps: 4 });
  await page.mouse.move(b.x, b.y, { steps: 10 });
  await expect(page.getByTestId("plan-refused")).toHaveCount(0);
  await page.mouse.up();
  await expect.poll(async () => (await loadProject(id)).chimneys[0].height).toBeLessThan(-0.5);
  expect((await loadProject(id)).chimneys[0].corners[0].y).toBeLessThan(1.3);
  await expect(app.toasts()).toHaveCount(0);
  await shot(page, "chimney-without-height-moved");
});

test("a shed dormer steeper than its roof is refused", async ({ app, page }) => {
  const id = await createExample("gable", "Strmý pultový vikýř");
  const p = await loadProject(id);
  p.dormers = [buildDormer({ ...defaultParams("shed", { x: 4, y: 1 }, 0, 5.3) })];
  p.chimneys = [];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Strmý pultový vikýř");
  await clickPlan(page, 5, 1.3);
  await setField(page.getByLabel(cs("dormer.frontPitch")).first(), "80");
  await expect(app.toasts().filter({ hasText: cs("dormer.err.too_high") }).first()).toBeVisible();
  await shot(page, "shed-dormer-too-steep");
  expect((await loadProject(id)).dormers[0].edges[1].pitch_deg).toBeLessThan(40);
});

test("a stored window larger than its face does not lock the one beside it", async ({ app, page }) => {
  const id = await createExample("gable", "Velké okno");
  const p = await loadProject(id);
  // The first as an older file holds it, 77.4 m2 on a slope of 76.37.
  p.windows = [{ x: -0.45, y: -0.45, width: 12.9, height: 6 }, { x: 9, y: 7, width: 0.78, height: 1.18 }];
  fs.writeFileSync(path.join(LIBRARY_DIR, `${id}.tectora`), JSON.stringify(p));
  await openEditor(app, "Velké okno");
  await clickPlan(page, 8.6, 6.6);
  const width = bar(page, "opening.window").getByLabel(cs("opening.width"));
  await expect(width).toHaveValue("0,78");
  await setField(width, "0,9");
  await expect.poll(async () => (await loadProject(id)).windows[1].width).toBe(0.9);
  // One made too large itself is refused.
  await setField(width, "80");
  await expect(width).toHaveValue("0,9");
  expect((await loadProject(id)).windows[1].width).toBe(0.9);
});
