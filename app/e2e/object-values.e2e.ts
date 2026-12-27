// A dormer or chimney no roof has is refused in the editor with the reason
// (`INP-007`): typed in the bar, or dragged over the ridge.
import fs from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";
import { bar, clickPlan, dormerDialog, openEditor, planMap, selectWall, setField, tool } from "./editor";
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

test("a dormer made a shed one on a shallow roof gets a pitch the roof carries, in the dialog and in the bar", async ({ app, page }) => {
  const id = await createExample("gable", "Mírná střecha");
  const p = await loadProject(id);
  for (const e of p.parts[0].edges) if (e.pitch_deg < 90) e.pitch_deg = 15;
  p.dormers = [];
  p.chimneys = [];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Mírná střecha");
  await tool(page, "tool.dormer").click();
  await clickPlan(page, 4, 1);
  const dlg = dormerDialog(page);
  await dlg.getByRole("radio", { name: cs("dormer.shed") }).click();
  await expect(dlg.getByLabel(cs("dormer.frontPitch"))).toHaveValue("7,5");
  await shot(page, "shed-dormer-shallow-roof");
  await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
  await expect.poll(async () => (await loadProject(id)).dormers[0]?.edges[1].pitch_deg).toBe(7.5);
  // In the bar: to a gable dormer and back; a typed pitch stays as typed.
  const kind = bar(page, "dormer.title").getByLabel(cs("dormer.kind")).first();
  await kind.selectOption("gable");
  await expect.poll(async () => (await loadProject(id)).dormers[0].edges[1].pitch_deg).toBe(90);
  await kind.selectOption("shed");
  await expect.poll(async () => (await loadProject(id)).dormers[0].edges[1].pitch_deg).toBe(7.5);
  await setField(page.getByLabel(cs("dormer.frontPitch")).first(), "6");
  await expect.poll(async () => (await loadProject(id)).dormers[0].edges[1].pitch_deg).toBe(6);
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

test("a line drawn on the roof is named when a new pitch takes the roof away from it", async ({ app, page }) => {
  const id = await createExample("gable", "Čára na střeše");
  const p = await loadProject(id);
  p.dormers = [];
  await bridge("save_project", { id, project: p });
  // Up the slope from the wall, on the roof of 40 degrees.
  const { pitch_deg, eave_height, overhang } = p.parts[0].edges[0];
  const z = (y: number) => eave_height + (y + overhang) * Math.tan((pitch_deg * Math.PI) / 180);
  p.manual_lines = [{ a: [2, 0, z(0)], b: [5, 3, z(3)], code: "K" }];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Čára na střeše");
  await selectWall(page, 0);
  await setField(bar(page, "def.title").getByLabel(cs("edge.pitch")), "25");
  await expect(app.toasts().filter({ hasText: "Střešní čára 1: jeden konec leží" }).first()).toBeVisible();
  await shot(page, "line-off-roof");
  await expect.poll(async () => (await loadProject(id)).parts[0].edges[0].pitch_deg).toBe(25);
});

test("deleting the only building says which hand-drawn faces stay", async ({ app, page }) => {
  const id = await createExample("gable", "Zůstane plocha");
  const p = await loadProject(id);
  p.manual_faces = [{ points: [{ x: 14, y: 0 }, { x: 18, y: 0 }, { x: 18, y: 4 }, { x: 14, y: 4 }], pitch_deg: 20 }];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Zůstane plocha");
  await selectWall(page, 0);
  await app.answerConfirm(true);
  await page.getByRole("button", { name: cs("tool.deletePart") }).first().click();
  await expect.poll(async () => (await loadProject(id)).parts.length).toBe(0);
  expect((await app.dialogs()).map((d) => d.message).join("\n")).toContain(cs("editor.stays", { what: cs("editor.staysFaces", { n: 1 }) }));
  expect((await loadProject(id)).manual_faces).toHaveLength(1);
});

test("a line drawn on a dormer is named when the dormer is deleted", async ({ app, page }) => {
  const id = await createExample("gable", "Čára na vikýři");
  const p = await loadProject(id);
  p.dormers = [];
  await bridge("save_project", { id, project: p });
  p.dormers = [buildDormer({ ...defaultParams("gable", { x: 4, y: 1 }, 0, 5.3) })];
  // Along the dormer's ridge, 1 m above its eave.
  p.manual_lines = [{ a: [5, 1.1, 6.3], b: [5, 1.6, 6.3], code: "F" }];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Čára na vikýři");
  await clickPlan(page, 4.4, 1.4);
  await app.answerConfirm(true);
  await bar(page, "dormer.title").getByRole("button", { name: cs("dormer.delete"), exact: true }).click();
  await expect.poll(async () => (await loadProject(id)).dormers.length).toBe(0);
  await expect(app.toasts().filter({ hasText: "Střešní čára 1: jeden konec leží" }).first()).toBeVisible();
  expect((await loadProject(id)).manual_lines).toHaveLength(1);
});
