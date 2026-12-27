// What an edit does to the objects on the roof (`INP-007`, `INP-005`): a new
// dormer looks down the face it is placed on, a dormer keeps its host wall
// only where it still stands on it, a wall value refused for an overlap leaves
// the field, and a dormer refused after the drop goes back whatever was done
// before the answer came.
import fs from "node:fs";
import path from "node:path";
import type { Locator, Page } from "@playwright/test";
import { bar, clickPlan, dormerDialog, openEditor, planMap, selectWall, setField, tool } from "./editor";
import { LIBRARY_DIR } from "./env";
import { bridge, createExample, expect, loadProject, test } from "./fixtures";
import { cs } from "./i18n";
import { buildDormer, defaultParams, parseDormer } from "../src/lib/dormers";
import type { Project } from "../src/lib/types";

async function shot(page: Page, name: string) {
  const dir = process.env.TECTORA_SHOTS;
  if (dir) await page.screenshot({ path: `${dir}${name}.png` });
}

/** The gable example (12 x 8 m, 40 degrees) with nothing on it but what `make` puts there. */
async function job(name: string, make: (p: Project) => void): Promise<string> {
  const id = await createExample("gable", name);
  const p = await loadProject(id);
  p.dormers = [];
  p.chimneys = [];
  p.windows = [];
  await bridge("save_project", { id, project: p });
  make(p);
  await bridge("save_project", { id, project: p });
  return id;
}

/** The plan coordinate field of a bar or window ("X", "Y"; the label holds the unit too). */
const coord = (box: Locator, axis: "X" | "Y") => box.locator("label").filter({ hasText: new RegExp(`^\\s*${axis}\\b`) }).locator("input");

const roofArea = async (project: Project) => {
  const r = await bridge<{ totals: { roof_area: number } }>("calc", { project });
  return r.totals.roof_area;
};

test("a new dormer looks down the face it is placed on, also far from that face's wall", async ({ app, page }) => {
  const id = await job("Nestejné sklony", (p) => {
    p.parts[0].edges[0].pitch_deg = 30;
    p.parts[0].edges[2].pitch_deg = 48;
  });
  await openEditor(app, "Nestejné sklony");
  await tool(page, "tool.dormer").click();
  // On the 30 degree face, nearer to the wall of the 48 degree one.
  await clickPlan(page, 5, 4.5);
  const dlg = dormerDialog(page);
  await expect(dlg.getByLabel(cs("edge.direction"))).toHaveValue("0");
  await shot(page, "dormer-default-direction");
  await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
  await expect(dlg).toBeHidden();
  await expect.poll(async () => (await loadProject(id)).dormers.length).toBe(1);
  await expect(app.toasts()).toHaveCount(0);
});

test("a dormer with a host wall put on another slope in its window is one made there", async ({ app, page }) => {
  const id = await job("Vikýř s vlastní stěnou", (p) => {
    p.dormers = [{ ...buildDormer({ ...defaultParams("shed", { x: 4, y: 0.5 }, 0, 4.8), width: 4 }), host_wall: [{ x: 0, y: 0 }, { x: 12, y: 0 }] }];
  });
  const before = await roofArea(await loadProject(id));
  await openEditor(app, "Vikýř s vlastní stěnou");
  await clickPlan(page, 6, 0.8);
  await bar(page, "dormer.title").getByRole("button", { name: cs("dormer.edit") }).click();
  const dlg = page.getByRole("dialog");
  await setField(coord(dlg, "X"), "8");
  await setField(coord(dlg, "Y"), "7,5");
  await setField(dlg.getByLabel(cs("edge.direction")), "180");
  await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
  await expect(dlg).toBeHidden();
  await expect.poll(async () => (await loadProject(id)).dormers[0].edges[1].start.y).toBe(7.5);
  const after = await loadProject(id);
  // The house is symmetrical: as made there, without a record too.
  expect(await roofArea(after)).toBeCloseTo(before, 3);
  after.dormers[0].host_wall = null;
  expect(await roofArea(after)).toBeCloseTo(before, 3);
});

test("a dormer moved in the bar takes its host wall along", async ({ app, page }) => {
  const id = await job("Vikýř v liště", (p) => {
    p.dormers = [{ ...buildDormer(defaultParams("gable", { x: 4, y: 1 }, 0, 5.3)), host_wall: [{ x: 0, y: 0 }, { x: 12, y: 0 }] }];
  });
  await openEditor(app, "Vikýř v liště");
  await clickPlan(page, 5, 1.6);
  const b = bar(page, "dormer.title");
  await setField(b.getByLabel(cs("dormer.width")).first(), "2,2");
  await expect.poll(async () => (await loadProject(id)).dormers[0].end.x).toBe(6.2);
  // At its place it keeps the wall it names.
  expect((await loadProject(id)).dormers[0].host_wall).toEqual([{ x: 0, y: 0 }, { x: 12, y: 0 }]);
  if ((await coord(b, "X").count()) === 0) await page.getByTestId("dormer-more").click();
  await setField(coord(b, "X"), "5");
  await expect.poll(async () => (await loadProject(id)).dormers[0].end.x).toBe(7.2);
  expect((await loadProject(id)).dormers[0].host_wall).toEqual([{ x: 1, y: 0 }, { x: 13, y: 0 }]);
});

test("a pitch that would push a dormer over a window is refused in the field", async ({ app, page }) => {
  const id = await job("Vikýř pod oknem", (p) => {
    p.dormers = [buildDormer(defaultParams("gable", { x: 4, y: 1 }, 0, 5.26))];
    p.windows = [{ x: 4.6, y: 3.6, width: 0.6, height: 0.8 }];
  });
  await openEditor(app, "Vikýř pod oknem");
  await selectWall(page, 0);
  const pitch = bar(page, "def.title").getByLabel(cs("edge.pitch")).first();
  await setField(pitch, "35");
  await expect(app.toasts().filter({ hasText: cs("opening.overlap.title") }).first()).toBeVisible();
  await expect(pitch).toHaveValue("40");
  await expect(pitch).toHaveAttribute("aria-invalid", "true");
  await shot(page, "pitch-refused-overlap");
  // The eave height too, and the job is saved as it was: the next edit lands.
  const eave = bar(page, "def.title").getByLabel(cs("edge.eaveHeight")).first();
  await setField(eave, "2,7");
  await expect(eave).toHaveValue("3");
  await setField(pitch, "39");
  await expect.poll(async () => (await loadProject(id)).parts[0].edges[0].pitch_deg).toBe(39);
  expect((await loadProject(id)).parts[0].edges[0].eave_height).toBe(3);
  await bar(page, "def.title").getByRole("button", { name: cs("edge.pitchAll") }).click();
  await expect.poll(async () => (await loadProject(id)).parts[0].edges[2].pitch_deg).toBe(39);
});

for (const [where, y] of [["another bad place", 6.7], ["a good place", 1.9]] as const) {
  test(`a dormer dropped over the ridge and dragged on to ${where} before the answer comes`, async ({ app, page }) => {
    const id = await job("Pomalá kontrola", (p) => {
      p.dormers = [buildDormer(defaultParams("gable", { x: 4, y: 1 }, 0, 5.3))];
    });
    test.setTimeout(90_000);
    const file = path.join(LIBRARY_DIR, `${id}.tectora`);
    const start = () => (JSON.parse(fs.readFileSync(file, "utf8")) as Project).dormers[0].edges[1].start;
    const first = start();
    await openEditor(app, "Pomalá kontrola");
    let at = await planMap(page);
    let asked = 0;
    let answered = 0;
    await page.route("**/object_bad_value", async (r) => {
      asked++;
      await new Promise((f) => setTimeout(f, 2500));
      await r.continue();
      answered++;
    });
    const drag = async (a: { x: number; y: number }, b: { x: number; y: number }) => {
      await page.mouse.move(a.x, a.y);
      await page.mouse.down();
      await page.mouse.move(a.x + 6, a.y - 6, { steps: 2 });
      await page.mouse.move(b.x, b.y, { steps: 3 });
      await page.mouse.up();
    };
    await drag(at(5, 1.6), at(5, 6.6));
    // The dormer bar opened under the plan.
    at = await planMap(page);
    await drag(at(5, 6.6), at(5.5, y));
    // Judged while the first drop still is.
    expect(answered, "the first answer came too early for this test").toBeLessThan(asked);
    await expect.poll(() => asked).toBeGreaterThanOrEqual(2);
    await expect.poll(() => answered === asked, { timeout: 20_000 }).toBe(true);
    if (y > 4) await expect(app.toasts().filter({ hasText: cs("dormer.err.direction") }).first()).toBeVisible();
    if (y > 4) {
      // Back where it stood, on the screen too, and out of the job's file.
      const b = bar(page, "dormer.title");
      if ((await coord(b, "Y").count()) === 0) await page.getByTestId("dormer-more").click();
      await expect(coord(b, "Y")).toHaveValue("1");
      await shot(page, "dormer-second-drag-taken-back");
    } else await expect.poll(() => start().x, { timeout: 15_000 }).toBeGreaterThan(first.x + 0.2);
    // No step back brings the refused place, and none stores it.
    const over = () => start().y > 4;
    for (let k = 0; k < 4; k++) {
      await page.keyboard.press("ControlOrMeta+z");
      await page.waitForTimeout(4000);
      expect(over(), `after undo ${k + 1}`).toBe(false);
    }
    await expect.poll(() => start()).toEqual(first);
    await page.keyboard.press("ControlOrMeta+Shift+z");
    await page.waitForTimeout(1200);
    expect(over(), "after redo").toBe(false);
    // The autosave that ran before the answer was refused; the next one was not.
    app.errors.splice(0, app.errors.length, ...app.errors.filter((e) => !/save: .*dormer_direction/.test(e)));
  });
}

for (const pitch of [10, 18]) {
  test(`a trapezoid dormer made a shed one on a ${pitch} degree roof gets a pitch the roof carries, in the window and in the bar`, async ({ app, page }) => {
    const id = await job("Lichoběžník na pultový", (p) => {
      for (const e of p.parts[0].edges) if (e.pitch_deg < 90) e.pitch_deg = pitch;
      p.dormers = [];
    });
    // Two trapezoids as they are made: 15 degrees; and one whose pitch suits a shed dormer.
    const p = await loadProject(id);
    const trapezoid = (x: number, front: number) =>
      buildDormer({ ...defaultParams("trapezoid", { x, y: 1 }, 0, +(3 + 1.51 * Math.tan((pitch * Math.PI) / 180) + 1).toFixed(2)), width: 2.4, front_pitch_deg: front });
    p.dormers = [trapezoid(1, 15), trapezoid(4.5, 15), trapezoid(8, 4)];
    await bridge("save_project", { id, project: p });
    const front = async (i: number) => (await loadProject(id)).dormers[i].edges[1].pitch_deg;
    const kindOf = async (i: number) => parseDormer((await loadProject(id)).dormers[i]).kind;
    await openEditor(app, "Lichoběžník na pultový");

    await clickPlan(page, 2.2, 1.3);
    await bar(page, "dormer.title").getByLabel(cs("dormer.kind")).first().selectOption("shed");
    await expect.poll(() => kindOf(0)).toBe("shed");
    expect(await front(0)).toBeLessThan(15);

    await clickPlan(page, 5.7, 1.3);
    await bar(page, "dormer.title").getByRole("button", { name: cs("dormer.edit") }).click();
    const dlg = page.getByRole("dialog");
    await dlg.getByRole("radio", { name: cs("dormer.shed") }).click();
    await expect(dlg.getByLabel(cs("dormer.frontPitch"))).not.toHaveValue("15");
    await shot(page, `trapezoid-to-shed-${pitch}`);
    await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
    await expect(dlg).toBeHidden();
    await expect.poll(() => kindOf(1)).toBe("shed");
    // The same roof, the same answer.
    expect(await front(1)).toBe(await front(0));

    await clickPlan(page, 9.2, 1.3);
    await bar(page, "dormer.title").getByLabel(cs("dormer.kind")).first().selectOption("shed");
    await expect.poll(() => kindOf(2)).toBe("shed");
    expect(await front(2)).toBe(4);
    await expect(app.toasts()).toHaveCount(0);
  });
}
