// A dormer or chimney no roof has is refused in the editor with the reason
// (`INP-007`): typed in the bar, or dragged over the ridge.
import type { Page } from "@playwright/test";
import { bar, clickPlan, dormerDialog, openEditor, planMap, selectWall, setField } from "./editor";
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

test("a dormer is deleted with the window on its roof, named in the question, and Undo brings both back", async ({ app, page }) => {
  const id = await createExample("gable", "Vikýř s oknem");
  const p = await loadProject(id);
  p.dormers = [];
  p.windows = [];
  await bridge("save_project", { id, project: p });
  p.dormers = [buildDormer({ ...defaultParams("gable", { x: 3, y: 1 }, 0, 6), width: 4 })];
  p.windows = [{ x: 1, y: 2, width: 0.4, height: 0.4 }, { x: 3.6, y: 1.6, width: 0.4, height: 0.4 }];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Vikýř s oknem");
  await clickPlan(page, 5, 1.6);
  const del = bar(page, "dormer.title").getByRole("button", { name: cs("dormer.delete"), exact: true });
  const question = cs("dormer.confirmDeleteObjects", { n: 1, what: cs("res.obj.windows", { n: 1 }) });
  await app.answerConfirm(false);
  await del.click();
  await expect.poll(async () => (await app.dialogs()).map((d) => d.message)).toContain(question);
  await app.answerConfirm(true);
  await del.click();
  await expect.poll(async () => (await loadProject(id)).dormers.length).toBe(0);
  expect((await loadProject(id)).windows).toEqual([p.windows[0]]);
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(async () => (await loadProject(id)).dormers.length).toBe(1);
  expect((await loadProject(id)).windows).toEqual(p.windows);
});

test("a dormer set on a flat roof is refused with the reason and the next edit is saved", async ({ app, page }) => {
  const id = await createExample("gable", "Plochá bez vikýře");
  const p = await loadProject(id);
  p.dormers = [];
  p.flat_roof = true;
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Plochá bez vikýře");
  await page.getByRole("toolbar").first().getByRole("button", { name: cs("tool.dormer"), exact: true }).click();
  await clickPlan(page, 5, 1.6);
  const dlg = dormerDialog(page);
  await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
  await expect(page.getByTestId("dormer-refusal")).toHaveText(cs("refuse.flatDormer"));
  await shot(page, "flat-dormer-refused");
  // The window stays open with what was typed; closing it sets no dormer.
  await dlg.getByRole("button", { name: cs("common.close"), exact: true }).first().click();
  await expect(dlg).toBeHidden();
  expect((await loadProject(id)).dormers).toHaveLength(0);
  // The next edit is saved: the refused dormer does not hold the job.
  await selectWall(page, 0);
  await setField(bar(page, "def.title").getByLabel(cs("edge.eaveHeight")), "3.5");
  await expect.poll(async () => (await loadProject(id)).parts[0].edges[0].eave_height).toBe(3.5);
});
