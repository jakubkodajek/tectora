// A dormer or chimney no roof has is refused in the editor with the reason
// (`INP-007`): typed in the bar, or dragged over the ridge.
import type { Page } from "@playwright/test";
import { bar, clickPlan, openEditor, planMap, setField } from "./editor";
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
