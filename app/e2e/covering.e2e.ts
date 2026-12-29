// PROD-007: on a roof of tiles and another covering the Results show the
// tiles' lines and the other covering's apart, the Calculation tab says
// how much of each line total is whose, and both follow an edit and its
// undo (bug report 2026-12-29: sheet metal's eave and verges were counted
// with the tiles').
import { bar, openEditor, selectWall } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject, writeOldJob } from "./fixtures";
import { cs } from "./i18n";

const m = (v: number) => `${v.toFixed(2).replace(".", ",")} m`;

test("a wall in sheet metal splits the line rows, and undo joins them again", async ({ app, page }) => {
  const id = await createExample("gable", "Sedlo");
  await openEditor(app, "Sedlo");
  const tabs = page.locator("aside .tabs");
  const others = page.getByTestId("res-lines-other");
  const shares = page.getByTestId("bd-line-coverings");
  const all = await bridge<any>("calc", { project: await loadProject(id) });
  expect(all.covering_lines).toBeNull();
  await expect(page.getByTestId("res-lines")).toContainText(m(all.codes.T));
  await expect(others).toHaveCount(0);

  await selectWall(page, 0);
  await bar(page, "def.title").getByLabel(cs("edge.material")).selectOption("2");
  await waitForProject(id, (p) => p.parts[0].edges[0].material === 2);
  const split = (await bridge<any>("calc", { project: await loadProject(id) })).covering_lines;
  const metal = split.other[0];
  expect(metal.material).toBe(2);
  // One of the two eaves is the metal's now, and the ridge is both's.
  expect(split.tiles.codes.T + metal.codes.T).toBeCloseTo(all.codes.T, 2);
  expect(metal.codes.F).toBe(all.codes.F);
  await expect(others).toHaveCount(1);
  await expect(others).toContainText(cs("material.2"));
  await expect(page.getByTestId("res-lines")).toContainText(m(split.tiles.codes.T));
  await expect(page.getByTestId("res-lines")).not.toContainText(m(all.codes.T));
  await expect(page.getByTestId("res-lines-other-2")).toContainText(m(metal.codes.T));

  // The Calculation tab keeps the total of both and names each share.
  await tabs.getByRole("tab", { name: cs("dock.breakdown") }).click();
  const eave = shares.filter({ hasText: m(metal.codes.T) }).filter({ hasText: m(split.tiles.codes.T) });
  await expect(eave.first()).toContainText(`${cs("material.1")} ${m(split.tiles.codes.T)} · ${cs("material.2")} ${m(metal.codes.T)}`);

  await page.keyboard.press("ControlOrMeta+z");
  await waitForProject(id, (p) => (p.parts[0].edges[0].material ?? 1) === 1);
  await expect(shares).toHaveCount(0);
  await tabs.getByRole("tab", { name: cs("dock.results") }).click();
  await expect(others).toHaveCount(0);
  await expect(page.getByTestId("res-lines")).toContainText(m(all.codes.T));
});

// Review of PROD-007: the metal's rows vanished with the tiles' table when
// no tile line had a length, and the legend left the metal's codes out.
test("a sheet-metal tower beside a hand-drawn face keeps its line rows, each code in the legend", async ({ app, page }) => {
  const id = await createExample("gable", "Věž");
  const old = await loadProject(id);
  writeOldJob(id, {
    ...old,
    parts: [],
    manual_faces: [{ points: [{ x: 0, y: 0 }, { x: 4, y: 0 }, { x: 4, y: 3 }, { x: 0, y: 3 }], pitch_deg: 30 }],
    towers: [{ center: { x: 20, y: 20 }, width: 2, base_height: 5, tiers: [{ rise: 2, top_width: 0, material: 2 }] }],
  });
  await openEditor(app, "Věž");
  const metal = page.getByTestId("res-lines-other-2");
  await expect(metal).toContainText(m(8));
  await expect(page.getByTestId("res-lines")).toHaveCount(0);
  const legend = page.getByTestId("res-legend");
  for (const code of await metal.locator("td.code").allInnerTexts()) await expect(legend).toContainText(new RegExp(`[ ,]${code.trim()} `));
});

// PROD-008: a hand-drawn face in sheet metal leaves the tiles' area, and
// the choice survives undo and redo.
test("a hand-drawn face takes its covering in its bar", async ({ app, page }) => {
  const id = await createExample("gable", "Ruční");
  const old = await loadProject(id);
  writeOldJob(id, { ...old, manual_faces: [{ points: [{ x: 20, y: 0 }, { x: 24, y: 0 }, { x: 24, y: 3 }, { x: 20, y: 3 }], pitch_deg: 0 }] });
  await openEditor(app, "Ruční");
  await page.locator(".manual-face").click();
  const pick = page.getByTestId("manual-material");
  await expect(pick).toHaveValue("1");
  await pick.selectOption("2");
  await waitForProject(id, (p) => p.manual_faces[0].material === 2);
  const areas = (await bridge<any>("calc", { project: await loadProject(id) })).totals.area_by_material;
  expect(areas.find((a: [number, number]) => a[0] === 2)[1]).toBeCloseTo(12, 6);
  await expect(page.locator(".results")).toContainText(cs("material.2"));
  await page.keyboard.press("ControlOrMeta+z");
  await waitForProject(id, (p) => (p.manual_faces[0].material ?? 1) === 1);
  await expect(pick).toHaveValue("1");
});

// DATA-009: the covering of a hand-drawn line alone is told as a change
// since the offer, with the covering's name and the line's.
test("a hand-drawn line moved to sheet metal is told as a change since the offer", async ({ app, page, mcp }) => {
  const id = await createExample("gable", "Nabídka");
  const line = (material: number) => [{ a: [20, 0, 0], b: [24, 0, 0], code: "T", material }];
  await mcp.call("set_manual", { id, summary: "Okap.", lines: line(1) });
  await mcp.call("update_job", { id, status: "offer", summary: "Nabídka." });
  await mcp.call("set_manual", { id, summary: "Plech.", lines: line(2) });
  await app.open({ prefs: { followAi: false } });
  await app.openJob("Nabídka");
  await page.locator("aside .tabs").getByRole("tab", { name: cs("dock.results") }).click();
  const results = page.locator(".results");
  await expect(results).toContainText(`${cs("material.2")}: T ${cs("res.eave")}`);
});
