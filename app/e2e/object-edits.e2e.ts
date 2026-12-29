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
import { buildDormer, defaultParams, parseDormer, wallRise } from "../src/lib/dormers";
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
    // The answers wait until both drops are made (a fixed wait was over
    // before the second one on a busy machine), later ones 2.5 s.
    let free = () => {};
    const dropped = new Promise<void>((f) => (free = f));
    let both = false;
    await page.route("**/object_bad_value", async (r) => {
      asked++;
      if (both) await new Promise((f) => setTimeout(f, 2500));
      else await dropped;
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
    both = true;
    free();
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
      await expect.poll(() => answered === asked, { timeout: 20_000 }).toBe(true);
      await app.saved();
      expect(over(), `after undo ${k + 1}`).toBe(false);
    }
    await expect.poll(() => start()).toEqual(first);
    await page.keyboard.press("ControlOrMeta+Shift+z");
    await page.waitForTimeout(1200);
    expect(over(), "after redo").toBe(false);
    // No autosave sent the place before it was judged: the fixture finds no save error.
  });
}

/** INP-006 beside INP-007: the drop past the verge is judged while the next drag goes on. */
test("a dormer dropped past the verge and dragged on to a good place before the answer comes stays there", async ({ app, page }) => {
  test.setTimeout(90_000);
  const id = await job("Pomalý okraj", (p) => {
    p.dormers = [buildDormer(defaultParams("gable", { x: 4, y: 1 }, 0, 5.3))];
  });
  const start = async () => (await loadProject(id)).dormers[0].edges[1].start;
  await openEditor(app, "Pomalý okraj");
  let asked = 0;
  let answered = 0;
  // The answers wait until both drops are made (a fixed wait was over before
  // the second one on a busy machine), later ones 2.5 s.
  let free = () => {};
  const dropped = new Promise<void>((f) => (free = f));
  let both = false;
  for (const op of ["object_off_roof", "object_bad_value"]) {
    await page.route(`**/${op}`, async (r) => {
      asked++;
      if (both) await new Promise((f) => setTimeout(f, 2500));
      else await dropped;
      await r.continue();
      answered++;
    });
  }
  const drag = async (a: { x: number; y: number }, b: { x: number; y: number }) => {
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move(a.x + 6, a.y, { steps: 2 });
    await page.mouse.move(b.x, b.y, { steps: 3 });
    await page.mouse.up();
  };
  let at = await planMap(page);
  await drag(at(5, 1.6), at(12.5, 1.6));
  at = await planMap(page);
  await drag(at(12.5, 1.6), at(6.5, 1.6));
  expect(asked, "the first drop is being judged").toBeGreaterThan(0);
  expect(answered, "the first answer came too early for this test").toBe(0);
  both = true;
  free();
  await expect.poll(async () => (await start()).x, { timeout: 20_000 }).toBeGreaterThan(4.5);
  await expect.poll(() => asked > 1 && answered === asked, { timeout: 20_000 }).toBe(true);
  const title = app.toasts().filter({ hasText: cs("dormer.refusedTitle") });
  await expect(title.first()).toBeVisible();
  expect((await start()).x).toBeLessThan(7);
  // No step back stores the refused place.
  for (let k = 0; k < 3; k++) {
    await page.keyboard.press("ControlOrMeta+z");
    await page.waitForTimeout(3500);
    await expect.poll(() => answered === asked, { timeout: 20_000 }).toBe(true);
    await app.saved();
    expect((await start()).x, `after undo ${k + 1}`).toBeLessThan(7);
  }
  await expect.poll(async () => (await start()).x).toBe(4);
});

test("a dormer dropped, undone and dragged off the roof before the first answer comes goes back to where it stood", async ({ app, page }) => {
  const id = await job("Pomalý návrat", (p) => {
    p.dormers = [buildDormer(defaultParams("gable", { x: 4, y: 1 }, 0, 5.3))];
  });
  await openEditor(app, "Pomalý návrat");
  // Every answer waits until both drops are made.
  let free = () => {};
  const held = new Promise<void>((f) => (free = f));
  let asked = 0;
  await page.route("**/object_off_roof", async (r) => {
    asked++;
    await held;
    await r.continue();
  });
  const drag = async (a: { x: number; y: number }, b: { x: number; y: number }) => {
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move(a.x + 6, a.y, { steps: 2 });
    await page.mouse.move(b.x, b.y, { steps: 3 });
    await page.mouse.up();
  };
  let at = await planMap(page);
  await drag(at(5, 1.6), at(7.5, 1.6));
  const b = bar(page, "dormer.title");
  if ((await coord(b, "X").count()) === 0) await page.getByTestId("dormer-more").click();
  await expect(coord(b, "X")).not.toHaveValue("4");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(coord(b, "X")).toHaveValue("4");
  at = await planMap(page);
  await drag(at(5, 1.6), at(12.5, 1.6));
  await expect(coord(b, "X")).toHaveValue(/^1\d/);
  expect(asked).toBeGreaterThan(0);
  // Past the 500 ms autosave: nothing is sent while the drop is judged (the fixture finds no save error).
  await page.waitForTimeout(1500);
  await expect(page.locator(".statusbar .save")).not.toHaveText(cs("editor.saved"));
  free();
  await expect(app.toasts().filter({ hasText: cs("dormer.refusedTitle") }).first()).toBeVisible();
  await expect(coord(b, "X")).toHaveValue("4");
  await app.saved();
  expect((await loadProject(id)).dormers[0].edges[1].start.x).toBe(4);
});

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

/** The gable house with a dormer the window lies just above: a shorter roof would push one over the other. */
const reaching = (p: Project) => {
  p.dormers = [buildDormer(defaultParams("gable", { x: 4, y: 1 }, 0, 5.26))];
  p.windows = [{ x: 4.6, y: 3.6, width: 0.6, height: 0.8 }];
};
const outline = async (id: string) => (await loadProject(id)).parts[0].edges.map((e) => [e.start.x, e.start.y]);

for (const how of ["typed length", "typed start", "dragged corner", "deleted corner"] as const) {
  test(`a ${how} that pushes a dormer and a window together goes back with the reason, and the next edit is saved`, async ({ app, page }) => {
    const id = await job("Obrys pod oknem", (p) => {
      reaching(p);
      // A corner on the right gable wall: without the one before it the eave runs slanted towards the dormer.
      const es = p.parts[0].edges;
      if (how === "deleted corner") es.splice(2, 0, { ...es[1], start: { x: 12, y: 2 } });
    });
    const far = how === "deleted corner" ? 3 : 2;
    const was = await outline(id);
    await openEditor(app, "Obrys pod oknem");
    const area = page.locator(".results .hero strong");
    await expect(area).not.toHaveText("–");
    const shown = await area.textContent();
    await selectWall(page, how === "typed length" ? 3 : how === "deleted corner" ? 1 : 0);
    const b = bar(page, "def.title");
    const more = b.getByRole("button", { name: cs("bar.more") }).first();
    if ((await b.getByLabel(cs("edge.length")).count()) === 0) await more.click();
    if (how === "dragged corner") {
      const at = await planMap(page);
      const [from, to] = [at(0, 0), at(0, 0.9)];
      await page.mouse.move(from.x, from.y);
      await page.mouse.down();
      await page.mouse.move(from.x, (from.y + to.y) / 2, { steps: 4 });
      await page.mouse.move(to.x, to.y, { steps: 4 });
      await page.mouse.up();
    } else if (how === "deleted corner") {
      await b.getByRole("button", { name: cs("edge.deleteVertex"), exact: true }).click();
    } else {
      const field = b.getByLabel(cs(how === "typed length" ? "edge.length" : "edge.startY")).first();
      const stored = await field.inputValue();
      await setField(field, how === "typed length" ? "7,3" : "0,6");
      await expect(field).toHaveValue(stored);
      await expect(field).toHaveAttribute("aria-invalid", "true");
    }
    await expect(app.toasts().filter({ hasText: cs("opening.overlap.title") }).first()).toBeVisible();
    await shot(page, `outline-refused-${how.replace(" ", "-")}`);
    await expect(area).toHaveText(shown!);
    expect(await outline(id)).toEqual(was);
    // A sound edit made next is stored, without the refused one.
    await selectWall(page, far);
    await setField(bar(page, "def.title").getByLabel(cs("edge.pitch")).first(), "41");
    await expect.poll(async () => (await loadProject(id)).parts[0].edges[far].pitch_deg).toBe(41);
    expect(await outline(id)).toEqual(was);
  });
}

test("a new kind or pitch keeps the dormer's front wall, the same in the bar and in the window", async ({ app, page }) => {
  // The roof of 10 degrees: the eave of a gable dormer with overhangs goes from 4.35 to 4.615 as a shed one.
  const id = await job("Stejné čelo", (p) => {
    for (const e of p.parts[0].edges) if (e.pitch_deg < 90) e.pitch_deg = 10;
    const d = (x: number, kind: "gable" | "shed") => buildDormer({ ...defaultParams(kind, { x, y: 1.5 }, 0, 4.35), front_pitch_deg: 5, overhang: 0.4, side_overhang: 0.3, width: 2 });
    p.dormers = [d(1, "gable"), d(5, "gable")];
  });
  const eave = async (i: number) => (await loadProject(id)).dormers[i].edges[1].eave_height;
  const kindOf = async (i: number) => parseDormer((await loadProject(id)).dormers[i]).kind;
  await openEditor(app, "Stejné čelo");
  const list = bar(page, "dormer.title").getByLabel(cs("dormer.kind")).first();
  const dlg = page.getByRole("dialog");
  const inWindow = async (i: number, kind: string) => {
    await clickPlan(page, 2 + 4 * i, 1.7);
    await bar(page, "dormer.title").getByRole("button", { name: cs("dormer.edit") }).click();
    await dlg.getByRole("radio", { name: cs(`dormer.${kind}`), exact: true }).click();
    await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
    await expect(dlg).toBeHidden();
  };
  // The wall top stays at 4.65: the gable eave and the cheek's rise of 0.3 m over its overhang at 45 degrees.
  const round = 4.65 - wallRise({ ...defaultParams("round", { x: 1, y: 1.5 }, 0, 4.35), overhang: 0.4, side_overhang: 0.3, width: 2 });
  for (const [kind, want] of [["shed", 4.615], ["gable", 4.35], ["hip", 4.35], ["round", round]] as const) {
    await clickPlan(page, 2, 1.7);
    await list.selectOption(kind);
    await expect.poll(() => kindOf(0)).toBe(kind);
    await inWindow(1, kind);
    await expect.poll(() => kindOf(1)).toBe(kind);
    expect(await eave(0), kind).toBeCloseTo(want, 2);
    expect(await eave(1), kind).toBeCloseTo(await eave(0), 2);
  }
  // Made a hip one it has the pitch of the round one's first segment, so the same eave holds the wall.
  const first = (await loadProject(id)).dormers[0].edges[0].pitch_deg;
  await clickPlan(page, 2, 1.7);
  await list.selectOption("hip");
  await expect.poll(() => kindOf(0)).toBe("hip");
  expect((await loadProject(id)).dormers[0].edges[0].pitch_deg).toBeCloseTo(first, 3);
  expect(await eave(0)).toBeCloseTo(4.65 - 0.3 * Math.tan((first * Math.PI) / 180), 2);
  // Pointed stays pointed in the list, and takes a flatter pitch.
  await clickPlan(page, 2, 1.7);
  await list.selectOption("pointed");
  await expect.poll(() => eave(0)).toBeLessThan(3.2);
  await expect(list).toHaveValue("pointed");
  await setField(bar(page, "dormer.title").getByLabel(cs("edge.pitch")).first(), "35");
  await expect.poll(async () => (await loadProject(id)).dormers[0].edges[0].pitch_deg).toBe(35);
  await expect(list).toHaveValue("pointed");
  await list.selectOption("shed");
  await expect.poll(() => kindOf(0)).toBe("shed");
  await expect(app.toasts()).toHaveCount(0);
});
