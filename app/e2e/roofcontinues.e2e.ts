// PROD-013: a gable past which the roof goes on. The tick in the wall bar,
// the verge that is drawn dashed and is not in the O row, the row that names
// it, Undo, the way back to an eave and the kinds of gable it is not for.
import type { Page } from "@playwright/test";
import { bar, openEditor, plan, selectWall, tool } from "./editor";
import { createExample, expect, test, waitForProject } from "./fixtures";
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
