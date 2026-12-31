// PROD-013: a gable past which the roof goes on. The tick in the wall bar,
// the verge that is drawn dashed and is not in the O row, the row that names
// it, Undo, the way back to an eave and the kinds of gable it is not for.
import type { Page } from "@playwright/test";
import { bar, openEditor, plan, planXY, selectWall, tool } from "./editor";
import { createExample, expect, loadProject, test, waitForProject, writeOldJob } from "./fixtures";
import { cs } from "./i18n";

const EAST = 1;
/** The example's gable is 8 m wide at 40 degrees with 0.5 m overhang. */
const VERGE = 4.5 / Math.cos((40 * Math.PI) / 180);

const tick = (page: Page) => bar(page, "def.title").getByLabel(cs("edge.roofContinues"));
const metres = async (l: import("@playwright/test").Locator) => Number(((await l.textContent()) ?? "").replace(/\s|m/g, "").replace(",", "."));
/** The value of the O row of the results. */
const vergeRow = (page: Page) => page.getByTestId("res-lines").getByRole("row").filter({ hasText: cs("res.verge") }).locator("td.v");
const uncountedRow = (page: Page) => page.getByRole("row").filter({ hasText: cs("res.uncounted") });

async function near(l: import("@playwright/test").Locator, want: number) {
  await expect.poll(async () => Math.abs((await metres(l)) - want), { timeout: 8000 }).toBeLessThan(0.011);
}

test.describe("a gable where the roof continues", () => {
  test("the tick draws the verge dashed and takes it out of the O row; Undo restores", async ({ app, page }) => {
    const id = await createExample("gable", "Výřez");
    await openEditor(app, "Výřez");
    await near(vergeRow(page), 4 * VERGE);
    await expect(uncountedRow(page)).toHaveCount(0);
    await selectWall(page, EAST);
    await expect(tick(page)).not.toBeChecked();
    // The real mouse: the tick must not lie under another control.
    await tick(page).click();
    await waitForProject(id, (p) => p.parts[0].edges[EAST].roof_continues === true);

    await near(vergeRow(page), 2 * VERGE);
    await near(uncountedRow(page).locator("td.v"), 2 * VERGE);
    const stretches = plan(page).locator(".roofline.uncounted");
    await expect(stretches).toHaveCount(2);
    const dash = await stretches.first().evaluate((l) => getComputedStyle(l).strokeDasharray);
    expect(dash, "drawn dashed").not.toBe("none");
    await expect(plan(page).locator("g.edge.continues")).toHaveCount(1);

    await tool(page, "editor.undo").click();
    await waitForProject(id, (p) => !p.parts[0].edges[EAST].roof_continues);
    await near(vergeRow(page), 4 * VERGE);
    await expect(uncountedRow(page)).toHaveCount(0);
    await expect(stretches).toHaveCount(0);
    await expect(tick(page)).not.toBeChecked();
  });

  test("Eave clears it, and an eave has no such tick", async ({ app, page }) => {
    const id = await createExample("gable", "Výřez");
    await openEditor(app, "Výřez");
    await selectWall(page, EAST);
    await tick(page).click();
    await waitForProject(id, (p) => p.parts[0].edges[EAST].roof_continues === true);
    const def = bar(page, "def.title");
    await def.getByRole("radio", { name: cs("edge.eave") }).click();
    const p = await waitForProject(id, (p) => p.parts[0].edges[EAST].pitch_deg < 90);
    expect(p.parts[0].edges[EAST].roof_continues ?? false).toBe(false);
    await expect(tick(page)).toHaveCount(0);
    await def.getByRole("radio", { name: cs("edge.gable") }).click();
    await waitForProject(id, (p) => p.parts[0].edges[EAST].pitch_deg >= 90);
    await expect(tick(page)).not.toBeChecked();
  });

  test("it is off limits on a clad gable and with a half-hip, and they while it is on", async ({ app, page }) => {
    const id = await createExample("gable", "Výřez");
    await openEditor(app, "Výřez");
    await selectWall(page, EAST);
    const def = bar(page, "def.title");
    const clad = def.getByLabel(cs("edge.clad"));
    const halfHip = def.getByLabel(cs("edge.halfHip"), { exact: true });
    await expect(tick(page)).toBeEnabled();
    await clad.click();
    await waitForProject(id, (p) => p.parts[0].edges[EAST].clad === true);
    await expect(tick(page)).toBeDisabled();
    await clad.click();
    await waitForProject(id, (p) => !p.parts[0].edges[EAST].clad);
    await expect(tick(page)).toBeEnabled();
    await halfHip.check();
    await waitForProject(id, (p) => !!p.parts[0].edges[EAST].half_hip);
    await expect(tick(page)).toBeDisabled();
    await halfHip.uncheck();
    await waitForProject(id, (p) => !p.parts[0].edges[EAST].half_hip);
    await tick(page).click();
    await waitForProject(id, (p) => p.parts[0].edges[EAST].roof_continues === true);
    await expect(clad).toBeDisabled();
    await expect(halfHip).toBeDisabled();
  });

  test("the same over MCP gives the same wall, shown in the open editor", async ({ app, page, mcp }) => {
    const id = await createExample("gable", "Výřez");
    await openEditor(app, "Výřez");
    await selectWall(page, EAST);
    const r = await mcp.call("update_edges", { id, summary: "Střecha za štítem pokračuje", changes: [{ index: EAST, roof_continues: true }] });
    expect(Math.abs(r.quantities.uncounted_lines_m.total - 2 * VERGE)).toBeLessThan(0.011);
    await expect(tick(page)).toBeChecked();
    await expect(plan(page).locator(".roofline.uncounted")).toHaveCount(2);
    // An AI's edit opens the AI tab (mcp.e2e.ts), so back to the results.
    await page.locator("aside .tabs").getByRole("tab", { name: cs("dock.results") }).click();
    await near(uncountedRow(page).locator("td.v"), 2 * VERGE);
  });
});

/** A gable example with its walls changed in the file, as another program or an older hand left it. */
async function storedGable(name: string, change: (walls: any[], project: any) => void) {
  const id = await createExample("gable", name);
  const p = await loadProject(id);
  change(p.parts[0].edges, p);
  writeOldJob(id, p);
  return id;
}

const continues = (id: string) => loadProject(id).then((p) => p.parts[0].edges.map((e: any) => !!e.roof_continues));

test.describe("review round 1 of the continuing roof", () => {
  test("UI-001: the tick of the next wall is its own, also when it is selected before the answer", async ({ app, page }) => {
    // Two chimneys: with objects on the roof the core answers before the tick is stored.
    const chimney = (x: number) => ({ height: 8, corners: [[x, 1.5], [x + 0.5, 1.5], [x + 0.5, 2], [x, 2]].map(([x, y]) => ({ x, y })) });
    const id = await storedGable("Dva komíny", (_, p) => (p.chimneys = [chimney(3), chimney(8)]));
    await openEditor(app, "Dva komíny");
    await selectWall(page, EAST);
    await expect(tick(page)).not.toBeChecked();
    const other = (await plan(page).locator("g.edge line.hit").nth(3).boundingBox())!;
    await tick(page).click();
    await page.mouse.click(other.x + other.width / 2, other.y + other.height * 0.3);
    await expect(bar(page, "def.title").locator(".which strong")).toHaveText(cs("def.wall", { n: 4 }));
    await waitForProject(id, (p) => p.parts[0].edges[EAST].roof_continues === true);
    expect(await continues(id)).toEqual([false, true, false, false]);
    await expect(tick(page), "wall 4 does not continue in the file").not.toBeChecked();
  });

  test("UI-001: ticks pressed together show what is stored after the refusal", async ({ app, page }) => {
    const id = await createExample("gable", "Závod");
    await openEditor(app, "Závod");
    await selectWall(page, EAST);
    const halfHip = bar(page, "def.title").getByLabel(cs("edge.halfHip"), { exact: true });
    await expect(halfHip).toBeEnabled();
    const [a, b] = [await halfHip.elementHandle(), await tick(page).elementHandle()];
    // In one task: no answer of the core lies between the two presses.
    await page.evaluate(([x, y]) => [x, y].forEach((e) => (e as HTMLInputElement).click()), [a, b]);
    // The two exclude each other, so one is stored, and each tick is the file's.
    await expect
      .poll(async () => {
        const e = (await loadProject(id)).parts[0].edges[EAST];
        const file = [!!e.half_hip, !!e.roof_continues];
        const shown = [await halfHip.isChecked(), await tick(page).isChecked()];
        return { oneStored: file[0] !== file[1], shownAsStored: String(shown) === String(file) };
      })
      .toEqual({ oneStored: true, shownAsStored: true });
  });

  test("UI-002: the dashed edge says what it is", async ({ app, page }) => {
    await storedGable("Čárkovaně", (w) => (w[EAST].roof_continues = true));
    await openEditor(app, "Čárkovaně");
    const dashed = plan(page).locator(".roofline.uncounted");
    await expect(dashed).toHaveCount(2);
    const box = (await dashed.first().boundingBox())!;
    const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    // What answers the pointer there names it: by its title, or in the card a press opens.
    const named = await page.evaluate(({ x, y }) => {
      const e = document.elementFromPoint(x, y);
      return [e?.querySelector(":scope > title")?.textContent, e?.getAttribute("aria-label"), e?.getAttribute("title")].join(" ");
    }, at);
    await page.mouse.click(at.x, at.y);
    const card = page.getByTestId("line-info").filter({ hasText: cs("res.uncounted") });
    const told = named.includes(cs("res.uncounted")) || (await card.count()) > 0;
    expect(told, `under the pointer: "${named.trim()}", and no card`).toBe(true);
  });

  test("UI-002: without overhang the wall under the dashed edge is still selected by a press", async ({ app, page }) => {
    await storedGable("Bez přesahu", (w) => w.forEach((e, i) => Object.assign(e, { overhang: 0, roof_continues: i === EAST })));
    await openEditor(app, "Bez přesahu");
    await expect(plan(page).locator(".roofline.uncounted")).toHaveCount(2);
    const p = await planXY(page, 12, 2);
    await page.mouse.click(p.x, p.y);
    await expect(bar(page, "def.title").locator(".which strong")).toHaveText(cs("def.wall", { n: EAST + 1 }));
    await expect(tick(page)).toBeChecked();
  });

  test("UI-003: the legend names the codes that only the uncounted row has", async ({ app, page }) => {
    await storedGable("Oba štíty", (w) => [1, 3].forEach((i) => (w[i].roof_continues = true)));
    await openEditor(app, "Oba štíty");
    await near(uncountedRow(page).locator("td.v"), 4 * VERGE);
    await expect(uncountedRow(page)).toContainText("OL");
    const legend = page.getByTestId("res-legend");
    for (const code of ["OL", "OR"]) await expect(legend).toContainText(new RegExp(`\\b${code}\\b`));
  });

  test("UI-004: a tick that is off limits says why to a screen reader", async ({ app, page }) => {
    const id = await storedGable("Důvod", (w) => (w[EAST].roof_continues = true));
    await openEditor(app, "Důvod");
    await selectWall(page, EAST);
    const def = bar(page, "def.title");
    const clad = def.getByLabel(cs("edge.clad"));
    const halfHip = def.getByLabel(cs("edge.halfHip"), { exact: true });
    const why = cs("edge.roofContinuesAlone");
    for (const [name, l] of [["clad", clad], ["half-hip", halfHip]] as const) {
      await expect(l).toBeDisabled();
      await expect.soft(l, name).toHaveAccessibleDescription(new RegExp(why));
    }
    await tick(page).click();
    await waitForProject(id, (p) => !p.parts[0].edges[EAST].roof_continues);
    await clad.click();
    await waitForProject(id, (p) => p.parts[0].edges[EAST].clad === true);
    await expect(tick(page)).toBeDisabled();
    await expect.soft(tick(page), "continues").toHaveAccessibleDescription(new RegExp(why));
  });

  test("UI-004: on a flat roof the tick says that the roof is flat", async ({ app, page }) => {
    await storedGable("Plochá", (_, p) => (p.flat_roof = true));
    await openEditor(app, "Plochá");
    await selectWall(page, EAST);
    await expect(tick(page)).toBeDisabled();
    await expect(tick(page)).toHaveAccessibleDescription(cs("edge.flatOff"));
  });

  test("UI-005: beside two coverings the uncounted row has a heading of its own", async ({ app, page }) => {
    await storedGable("Dvě krytiny", (w) => {
      w[0].material = 2;
      w[EAST].roof_continues = true;
    });
    await openEditor(app, "Dvě krytiny");
    await near(uncountedRow(page).locator("td.v"), 2 * VERGE);
    await expect(page.getByTestId("res-lines-other")).toHaveCount(1);
    // In reading order: the heading nearest above the row stands below the last covering's table.
    const order = await page.locator(".results").evaluate((r) => {
      const all = [...r.querySelectorAll("h3, h4, h5, h6, [role=heading], table")];
      const row = all.findIndex((e) => e.getAttribute("data-testid") === "res-uncounted");
      const other = all.findLastIndex((e) => /^res-lines-other-/.test(e.getAttribute("data-testid") ?? ""));
      return { row, other, headings: all.slice(other + 1, row).filter((e) => e.tagName !== "TABLE").length };
    });
    expect(order.row, "the uncounted row is in the results").toBeGreaterThan(order.other);
    expect(order.headings, "headings between the last covering and the uncounted row").toBe(1);
  });

  test("UI-006: a wall both clad and continuing is not told that its edge is not counted", async ({ app, page }) => {
    await storedGable("Obojí", (w) => Object.assign(w[EAST], { clad: true, roof_continues: true }));
    await openEditor(app, "Obojí");
    await selectWall(page, EAST);
    await expect(uncountedRow(page)).toHaveCount(0);
    const hint = await tick(page).evaluate((e) => (e.closest("[title]") as HTMLElement | null)?.title ?? "");
    expect(hint).not.toBe(cs("edge.roofContinuesHint"));
  });

  test("a stored tick that meant nothing goes with the cladding or half-hip that stood in its way", async ({ app, page }) => {
    for (const [name, key, stored] of [
      ["Krytý", "edge.clad", { clad: true }],
      ["Polovalba", "edge.halfHip", { half_hip: { height: 5, pitch_deg: 50 } }],
    ] as const) {
      const id = await storedGable(name, (w) => Object.assign(w[EAST], stored, { roof_continues: true }));
      await page.evaluate(() => sessionStorage.clear()).catch(() => {});
      await openEditor(app, name);
      await selectWall(page, EAST);
      await bar(page, "def.title").getByLabel(cs(key), { exact: true }).click();
      const p = await waitForProject(id, (p) => !p.parts[0].edges[EAST].clad && !p.parts[0].edges[EAST].half_hip);
      expect.soft(!!p.parts[0].edges[EAST].roof_continues, name).toBe(false);
    }
  });

  test("the corner beside a continuing half deleted: the wall left does not continue", async ({ app, page }) => {
    const id = await storedGable("Roh", (w) => {
      w[EAST].roof_continues = true;
      w.splice(2, 0, { ...w[EAST], start: { x: 12, y: 4 }, roof_continues: false });
    });
    await openEditor(app, "Roh");
    await near(uncountedRow(page).locator("td.v"), VERGE);
    await selectWall(page, 2);
    await page.getByTestId("def-delete-corner").getByRole("button").click();
    await waitForProject(id, (p) => p.parts[0].edges.length === 4);
    expect(await continues(id)).toEqual([false, false, false, false]);
    await expect(uncountedRow(page)).toHaveCount(0);
  });
});

test.describe("review round 2 of the continuing roof", () => {
  test("UI-006: the Priority tick of the next wall is its own, also when it is selected before the answer", async ({ app, page }) => {
    // Two chimneys: with objects on the roof the core answers before the tick is stored.
    const chimney = (x: number) => ({ height: 8, corners: [[x, 1.5], [x + 0.5, 1.5], [x + 0.5, 2], [x, 2]].map(([x, y]) => ({ x, y })) });
    const id = await storedGable("Priorita", (_, p) => (p.chimneys = [chimney(3), chimney(8)]));
    await openEditor(app, "Priorita");
    await selectWall(page, 0);
    const priority = bar(page, "def.title").getByLabel(cs("edge.priority"), { exact: true });
    await expect(priority).not.toBeChecked();
    const other = (await plan(page).locator("g.edge line.hit").nth(2).boundingBox())!;
    await priority.click();
    await page.mouse.click(other.x + other.width * 0.3, other.y + other.height / 2);
    await expect(bar(page, "def.title").locator(".which strong")).toHaveText(cs("def.wall", { n: 3 }));
    const p = await waitForProject(id, (p) => p.parts[0].edges[0].priority === 1);
    expect(p.parts[0].edges.map((e: any) => e.priority ?? 0)).toEqual([1, 0, 0, 0]);
    await expect(priority, "wall 3 has no priority in the file").not.toBeChecked();
  });

  test("a step along an eave between two continuing walls is named in the uncounted row", async ({ app, page }) => {
    // The south half has no overhang, the north half 0.5 m: at y = 3 the edge steps by 0.5 m of eave (T).
    await storedGable("Odskok", (w) => {
      Object.assign(w[EAST], { roof_continues: true, overhang: 0 });
      w.splice(2, 0, { ...w[EAST], start: { x: 12, y: 3 }, overhang: 0.5 });
    });
    await openEditor(app, "Odskok");
    await near(uncountedRow(page).locator("td.v"), 2 * VERGE + 0.5);
    await expect(uncountedRow(page)).toContainText(/\bT\s+0,50/);
  });
});
