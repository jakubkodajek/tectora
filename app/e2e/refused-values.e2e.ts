// Fields and lists show what the job holds, and OK waits for values the core
// takes (nonsense hunt round 2, R2-UI-06 to R2-UI-08 and R2-UI-12).
import type { Page } from "@playwright/test";
import { bar, openEditor, planXY, selectWall, setField, firstArea } from "./editor";
import { buildDormer, defaultParams, type DormerParams } from "../src/lib/dormers";
import { bridge, createExample, expect, loadProject, test, waitForProject, type App } from "./fixtures";
import { cs } from "./i18n";

const okButton = (page: Page) => page.getByRole("dialog").getByRole("button", { name: cs("common.ok"), exact: true });

async function openCalc(page: Page, tab: string) {
  await selectWall(page, 0);
  await bar(page, "def.title").getByRole("button", { name: cs("calc.button") }).click();
  const dlg = page.getByRole("dialog", { name: cs("calc.title") });
  await dlg.getByRole("tab", { name: cs(tab) }).click();
  return dlg;
}

test("a ridge height cleared in the helper is filled again from the rafter (R2-UI-06)", async ({ app, page }) => {
  await createExample("gable", "Krokev");
  await openEditor(app, "Krokev");
  const dlg = await openCalc(page, "calc.parallel");
  const ridge = dlg.getByRole("textbox", { name: cs("calc.ridge") });
  await expect(ridge).not.toHaveValue("");
  await setField(ridge, "6");
  await expect(okButton(page)).toBeEnabled();
  await setField(ridge, "");
  await expect(ridge).toHaveAttribute("aria-invalid", "true");
  await expect(okButton(page)).toBeDisabled();
  await setField(dlg.getByRole("textbox", { name: cs("calc.rafterA") }), "6");
  await expect(ridge).toHaveValue("6");
  await expect(ridge).not.toHaveAttribute("aria-invalid", "true");
  await expect(okButton(page)).toBeEnabled();
});

test("a build-up no wall can have is red before OK (R2-UI-12)", async ({ app, page }) => {
  await createExample("gable", "Skladba");
  await openEditor(app, "Skladba");
  const dlg = await openCalc(page, "calc.buildup");
  const thick = dlg.getByRole("textbox", { name: cs("calc.thickness") });
  await setField(thick, "90");
  await expect(dlg.getByTestId("calc-outside")).toContainText(cs("num.range", { min: "0", max: "20" }));
  await expect(okButton(page)).toBeDisabled();
  await setField(thick, "0,3");
  await expect(dlg.getByTestId("calc-outside")).toHaveCount(0);
  await expect(okButton(page)).toBeEnabled();
});

test("a tower tier 90 m wide is refused by its field, also after the shaft got narrower (R2-UI-12)", async ({ app, page }) => {
  const id = await createExample("gable", "Pás");
  const project = await loadProject(id);
  const tower = { center: { x: 6, y: 4 }, shape: "rectangle", width: 3, base_height: 8, tiers: [{ rise: 2, top_width: 1 }] };
  const { project: saved } = await bridge<any>("set_tower", { project, index: null, tower });
  await bridge("save_project", { id, project: saved });
  await openEditor(app, "Pás");
  await firstArea(page);
  const at = await planXY(page, 6, 4.4);
  await page.mouse.dblclick(at.x, at.y);
  const width = page.getByRole("textbox", { name: `${cs("tower.tierN", { n: 1 })}: ${cs("tower.topWidth")}` });
  await width.fill("90");
  await expect(page.getByTestId("tower-ok")).toBeDisabled();
  await expect(page.getByTestId("tower-ok-blocked")).toContainText(cs("num.range", { min: "0", max: "43" }));
  // The widest there is: 20 m beyond the shaft on each side, as the core takes it.
  await width.fill("43");
  await expect(page.getByTestId("tower-ok")).toBeEnabled();
  const shaft = page.getByRole("textbox", { name: cs("tower.width"), exact: true });
  await shaft.fill("2");
  await expect(page.getByTestId("tower-ok")).toBeDisabled();
  await shaft.fill("3");
  await page.getByTestId("tower-ok").click();
  await waitForProject(id, (p) => p.towers[0].tiers[0].top_width === 43);
});

/** The gable example with one dormer on it, saved as `name`. */
async function withDormer(name: string, params: DormerParams) {
  const id = await createExample("gable", name);
  const project = await loadProject(id);
  await bridge("save_project", { id, project: { ...project, dormers: [buildDormer(params)] } });
  return id;
}

/** Opens the job and selects its dormer: the list of its types. */
async function typeList(app: App, page: Page, name: string) {
  await openEditor(app, name);
  await firstArea(page);
  const box = (await page.locator("g.dormer path.dormer-area").first().boundingBox())!;
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  const dormer = bar(page, "dormer.title");
  await expect(dormer).toBeVisible();
  return dormer.locator("select").first();
}

test("the type list shows the stored type after a refused one (R2-UI-07)", async ({ app, page }) => {
  // As a gable dormer its ridge would stand 7 m over its eave.
  const id = await withDormer("Typ", { ...defaultParams("trapezoid", { x: 4, y: 1 }, 0, 5), width: 4, pitch_deg: 75, front_pitch_deg: 15 });
  const before = (await loadProject(id)).dormers[0];
  const type = await typeList(app, page, "Typ");
  await expect(type).toHaveValue("trapezoid");
  await type.selectOption("gable");
  await expect(page.locator(".toast").filter({ hasText: cs("dormer.refusedTitle") })).toBeVisible();
  await expect(type).toHaveValue("trapezoid");
  expect((await loadProject(id)).dormers[0]).toEqual(before);
});

for (const kind of ["shed", "hip", "round"] as const) {
  test(`a ${kind} dormer made pointed in the bar is the one MCP makes, on the roof (R2-UI-08)`, async ({ app, page, mcp }) => {
    const params = { ...defaultParams(kind, { x: 5, y: 1 }, 0, 5.2), ...(kind === "shed" ? { front_pitch_deg: 15 } : {}) };
    const id = await withDormer("Špice UI", params);
    const other = await withDormer("Špice MCP", params);
    const type = await typeList(app, page, "Špice UI");
    await type.selectOption("pointed");
    const saved = await waitForProject(id, (p) => p.dormers[0].edges[1].eave_height < 5);
    await expect(type).toHaveValue("pointed");
    const answer = await (mcp as any).tryCall("update_dormer", { id: other, index: 0, kind: "pointed", summary: "parity" });
    expect(answer.isError, answer.text).toBe(false);
    expect(saved.dormers).toEqual((await loadProject(other)).dormers);
    // 3 m at the eave line, 1.5 m up a roof of 40 degrees.
    expect(saved.dormers[0].edges[1].eave_height).toBeCloseTo(3 + 1.5 * Math.tan((40 * Math.PI) / 180), 2);
  });
}
