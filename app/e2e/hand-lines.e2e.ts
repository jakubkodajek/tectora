// Hand-drawn lines and the roof under them (GEO-012, INP-007; nonsense hunt
// round 2, R2-UI-01 to R2-UI-04). The gable example is 12 x 8 m, 40 degrees,
// eave 3 m, overhang 0.5 m: its ridge runs along y = 4.
import type { Page } from "@playwright/test";
import { bar, clickPlan, manualTool, openEditor, planXY, selectWall, setField, firstArea } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";

/** The example with a tower of 2 m without overhang on it, its eave at 8 m. */
async function withTower(name: string, lines: unknown[] = []) {
  const id = await createExample("gable", name);
  const project = await loadProject(id);
  const tower = { center: { x: 6, y: 2 }, shape: "polygon", sides: 4, width: 2, base_height: 8, tiers: [{ rise: 2, top_width: 0 }] };
  const { project: saved } = await bridge<any>("set_tower", { project, index: null, tower });
  await bridge("save_project", { id, project: { ...saved, manual_lines: lines } });
  return id;
}
const told = (page: Page) => page.locator(".toast").filter({ hasText: "line_off_roof" });

test("the type chosen for a line at a tower lays it on the tower's foot or its eave (R2-UI-02)", async ({ app, page }) => {
  const id = await withTower("Pata");
  await openEditor(app, "Pata");
  await firstArea(page);
  await manualTool(page, "line");
  await clickPlan(page, 5, 1);
  await clickPlan(page, 7, 1);
  await waitForProject(id, (p) => p.manual_lines?.length === 1);
  const type = bar(page, "manual.line").locator("select").first();
  await type.selectOption("WV");
  const foot = 3 + 1.5 * Math.tan((40 * Math.PI) / 180);
  let p = await waitForProject(id, (q) => q.manual_lines[0].code === "WV");
  expect(p.manual_lines[0].a[2]).toBeCloseTo(foot, 2);
  await type.selectOption("T");
  p = await waitForProject(id, (q) => q.manual_lines[0].code === "T");
  expect(p.manual_lines[0].a[2]).toBe(8);
  // The type and the place are one step to undo.
  await page.keyboard.press("Control+z");
  p = await waitForProject(id, (q) => q.manual_lines[0].code === "WV");
  expect(p.manual_lines[0].a[2]).toBeCloseTo(foot, 2);
});

test("a steeper roof leaves its ridge drawn over told in the results (R2-UI-01)", async ({ app, page }) => {
  const id = await createExample("gable", "Hřeben");
  await openEditor(app, "Hřeben");
  await firstArea(page);
  await manualTool(page, "line");
  await clickPlan(page, 9, 4);
  await clickPlan(page, 3, 4);
  await waitForProject(id, (p) => p.manual_lines?.length === 1);
  await bar(page, "manual.line").locator("select").first().selectOption("F");
  const results = page.locator(".results");
  const text = cs("res.warn.doubled_line_manual", { n: 1, v: "6,00" });
  await expect(results).toContainText(text);
  for (const wall of [0, 2]) {
    await selectWall(page, wall);
    await setField(bar(page, "def.title").locator("label").filter({ hasText: cs("edge.pitch") }).locator("input").first(), "42");
    await waitForProject(id, (p) => p.parts[0].edges[wall].pitch_deg === 42);
  }
  await expect(results).toContainText(text);
});

test("a tower deleted names the lines it leaves, in one message (R2-UI-03, R2-UI-04)", async ({ app, page }) => {
  const eave = (x: number) => ({ a: [x, 1, 8], b: [x + 0.2, 1, 8], code: "T" });
  const id = await withTower("Věž pryč", [5, 5.2, 5.4, 5.6, 5.8, 6, 6.2, 6.4].map(eave));
  await openEditor(app, "Věž pryč");
  await firstArea(page);
  const at = await planXY(page, 6, 2.5);
  await page.mouse.click(at.x, at.y);
  await app.answerConfirm(true);
  await page.keyboard.press("Delete");
  await waitForProject(id, (p) => (p.towers ?? []).length === 0);
  await expect(told(page)).toHaveCount(1);
  await expect(told(page)).toContainText(cs("editor.linesOffRoof", { n: 8, names: "1, 2, 3, 4, 5, 6, …" }));
  await page.keyboard.press("Control+z");
  await waitForProject(id, (p) => p.towers?.length === 1);
});

test("a strip drawn along the eave and on past the house keeps its corners (R2-UI-09)", async ({ app, page }) => {
  const id = await createExample("gable", "Pruh");
  await openEditor(app, "Pruh");
  await firstArea(page);
  await manualTool(page, "face");
  // The eave runs along y = -0.5 up to x = 12.5: 0.2 m wide, 1 m beyond it.
  // The last corner lies far from the first, on which a click closes the face.
  const corners = [
    [9, -0.5],
    [9, -0.7],
    [13.5, -0.7],
    [13.5, -0.5],
  ] as const;
  // Without the grid, whose lines lie farther apart than the strip is wide.
  for (const [x, y] of corners) {
    const at = await planXY(page, x, y);
    await page.keyboard.down("Alt");
    await page.mouse.click(at.x, at.y);
    await page.keyboard.up("Alt");
  }
  await page.keyboard.press("Enter");
  const p = await waitForProject(id, (q) => q.manual_faces?.length === 1);
  const at = p.manual_faces[0].points.map((q: { x: number; y: number }) => [q.x, q.y]);
  corners.forEach(([x, y], i) => {
    expect(at[i][0]).toBeCloseTo(x, 1);
    expect(at[i][1]).toBeCloseTo(y, 1);
  });
});

test("the grid moves no end of a line along the foot of a tower (R3-UI-03)", async ({ app, page }) => {
  const id = await withTower("Pata mřížka");
  // A second house behind it makes the plan so small that the grid reaches farther than the 25 cm of the roof.
  // The tower's eave lies 30 cm out, so that the foot is a line of its own.
  const { parts, towers, ...rest } = await loadProject(id);
  const behind = { ...parts[0], name: "Behind", edges: parts[0].edges.map((e: any) => ({ ...e, start: { x: e.start.x, y: e.start.y + 12 } })) };
  await bridge("save_project", { id, project: { ...rest, parts: [...parts, behind], towers: [{ ...towers[0], overhang: 0.3 }] } });
  await openEditor(app, "Pata mřížka");
  await firstArea(page);
  await manualTool(page, "line");
  // The grid draws the first click to x = 5, a corner of the foot.
  await clickPlan(page, 5.35, 1);
  await clickPlan(page, 6.65, 1);
  const p = await waitForProject(id, (q) => q.manual_lines?.length === 1);
  const [a, b] = [p.manual_lines[0].a, p.manual_lines[0].b];
  expect(a[0]).toBeCloseTo(5.35, 1);
  expect(b[0]).toBeCloseTo(6.65, 1);
  expect(a[1]).toBeCloseTo(1, 6);
});

test("a house dragged takes the lines on its eave and verge along (R3-UI-01)", async ({ app, page }) => {
  const id = await createExample("gable", "S okapem");
  const project = await loadProject(id);
  const lines = [
    { a: [-0.5, -0.5, 3], b: [12.5, -0.5, 3], code: "T" },
    { a: [-0.5, -0.5, 3], b: [-0.5, 4, 3 + 4.5 * Math.tan((40 * Math.PI) / 180)], code: "OL" },
  ];
  await bridge("save_project", { id, project: { ...project, manual_lines: lines } });
  await openEditor(app, "S okapem");
  await firstArea(page);
  const from = await planXY(page, 6, 2);
  const to = await planXY(page, 9, 4);
  await page.mouse.click(from.x, from.y);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 5 });
  await page.mouse.move(to.x, to.y, { steps: 5 });
  await page.mouse.up();
  const x0 = project.parts[0].edges[0].start.x;
  const p = await waitForProject(id, (q) => q.parts[0].edges[0].start.x > x0 + 1);
  const start = p.parts[0].edges[0].start;
  for (const l of p.manual_lines) {
    expect(l.a[0]).toBeCloseTo(start.x - 0.5, 2);
    expect(l.a[1]).toBeCloseTo(start.y - 0.5, 2);
  }
  await expect(told(page)).toHaveCount(0);
});
