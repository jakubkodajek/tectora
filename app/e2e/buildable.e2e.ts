// What cannot be a roof is refused in the editor before it is stored
// (INP-007): a corner that makes the walls cross, a wall of no width and a
// drawn footprint that crosses itself. The gable example is 12 x 8 m.
import { bar, clickPlan, openEditor, planXY, selectWall, setField, tool } from "./editor";
import { createExample, expect, listProjects, loadProject, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";

const more = async (page: import("@playwright/test").Page) => {
  if (!(await page.locator("#def-more-row").isVisible())) await page.getByTestId("def-more").click();
};

test("a corner dragged or typed across the building goes back with the reason", async ({ app, page }) => {
  const id = await createExample("gable", "Rohy");
  const before = (await loadProject(id)).parts;
  await openEditor(app, "Rohy");
  const from = await planXY(page, 12, 0);
  const over = await planXY(page, 6, 12);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  for (let i = 1; i <= 10; i++) await page.mouse.move(from.x + ((over.x - from.x) * i) / 10, from.y + ((over.y - from.y) * i) / 10);
  await expect(page.getByTestId("plan-refused")).toContainText(cs("prob.walls_cross").split(";")[0]);
  await page.mouse.up();
  const toast = app.toasts().filter({ hasText: cs("editor.notMade") });
  await expect(toast).toContainText(cs("prob.walls_cross"));
  await expect(page.getByTestId("plan-refused")).toHaveCount(0);

  await selectWall(page, 1);
  await more(page);
  const def = page.locator("#def-more-row");
  await setField(def.getByLabel(cs("edge.startX")), "-3");
  await setField(def.getByLabel(cs("edge.length")), "0,02");
  await page.waitForTimeout(800);
  expect((await loadProject(id)).parts).toEqual(before);
  // A sound value is taken after it.
  await setField(def.getByLabel(cs("edge.startX")), "14");
  await waitForProject(id, (p) => p.parts[0].edges[1].start.x === 14);
});

test("a footprint that crosses itself is not made and stays open", async ({ app, page }) => {
  await app.open();
  await page.locator("header").getByRole("button", { name: cs("lib.new") }).click();
  const dlg = page.getByRole("dialog", { name: cs("new.title") });
  await dlg.getByLabel(cs("job.name")).fill("Motýl");
  await dlg.getByRole("tab", { name: cs("new.draw") }).click();
  await dlg.getByRole("button", { name: cs("new.create") }).click();
  const draw = bar(page, "draw.title");
  await expect(draw).toBeVisible();
  const id = (await listProjects())[0].id as string;
  for (const [x, y] of [[0, 0], [6, 0], [0, 4], [6, 4]]) await clickPlan(page, x, y);
  await expect(draw).toContainText(cs("draw.points", { n: 4 }));
  await draw.getByRole("button", { name: cs("draw.close") }).click();
  await expect(app.toasts().filter({ hasText: cs("prob.walls_cross") })).toBeVisible();
  await expect(draw).toContainText(cs("draw.points", { n: 4 }));
  expect((await loadProject(id)).parts).toEqual([]);
});

test("a very steep pitch is marked beside its field", async ({ app, page }) => {
  await createExample("gable", "Strmá");
  await openEditor(app, "Strmá");
  await selectWall(page, 0);
  const def = bar(page, "def.title");
  await setField(def.getByLabel(cs("edge.pitch")).first(), "70");
  await expect(def.getByTestId("unusual-pitch")).toBeVisible();
  await setField(def.getByLabel(cs("edge.pitch")).first(), "40");
  await expect(def.getByTestId("unusual-pitch")).toHaveCount(0);
});

test("a wall shifted past the opposite one is named itself", async ({ app, page }) => {
  const id = await createExample("gable", "Posun");
  const before = (await loadProject(id)).parts;
  await openEditor(app, "Posun");
  for (const [wall, dist] of [[0, -9], [1, -13], [3, -13]]) {
    await selectWall(page, wall);
    await tool(page, "tool.transform").click();
    const dlg = page.getByRole("dialog", { name: cs("xf.title") });
    await dlg.getByRole("radio", { name: cs("xf.wall") }).click();
    await setField(dlg.getByLabel(cs("xf.dist")), dist);
    await dlg.getByRole("button", { name: cs("common.ok") }).click();
    await expect(page.getByText(`${wall + 1}: ${cs("build.rule.wall_past_opposite")}`).first()).toBeVisible();
    if (await dlg.isVisible()) await dlg.getByRole("button", { name: cs("common.cancel") }).click();
  }
  expect((await loadProject(id)).parts).toEqual(before);
});
