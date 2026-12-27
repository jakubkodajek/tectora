// What the editor shows is what it stores (PROD-006, GEO-012): the bugs a
// roofer meets with the mouse and the keyboard (nonsense hunt 2026-12-26,
// UI-01 to UI-10). The gable example is 12 x 8 m, 40 degrees, eave 3 m,
// overhang 0.5 m: its ridge runs along y = 4 from x = -0.5 to 12.5.
import type { Locator, Page } from "@playwright/test";
import { bar, clickPlan, manualTool, openEditor, plan, planXY, selectWall, setField, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";

const dialog = (page: Page) => page.getByRole("dialog");
const ok = (page: Page) => dialog(page).getByRole("button", { name: cs("common.ok"), exact: true });
/** A dialog's or bar's field by the start of its label. */
const field = (box: Locator, label: string) => box.locator("label").filter({ hasText: label }).locator("input").first();
const wall0 = async (id: string) => (await loadProject(id)).parts[0].edges[0];

async function openWall(page: Page) {
  await selectWall(page, 0);
  const def = bar(page, "def.title");
  await expect(def.locator("#def-more-row")).toBeVisible();
  return def;
}

test.describe("undo after leaving a field (UI-01)", () => {
  test("Ctrl+Z with the focus on a checkbox or a dropdown undoes the roof", async ({ app, page }) => {
    const id = await createExample("gable", "Zpět");
    await openEditor(app, "Zpět");
    const def = await openWall(page);
    const eave = def.getByLabel(cs("edge.eaveHeight"));
    await eave.click({ clickCount: 3 });
    await page.keyboard.type("7");
    await page.keyboard.press("Tab");
    await waitForProject(id, (p) => p.parts[0].edges[0].eave_height === 7);
    // Tab went to the Priority checkbox.
    expect(await page.evaluate(() => (document.activeElement as HTMLInputElement).type)).toBe("checkbox");
    await page.keyboard.press("Control+z");
    await waitForProject(id, (p) => p.parts[0].edges[0].eave_height === 3);
    await expect(eave).toHaveValue("3");
    await page.keyboard.press("Control+Shift+z");
    await waitForProject(id, (p) => p.parts[0].edges[0].eave_height === 7);
    await expect(eave).toHaveValue("7");

    const material = def.locator("select").first();
    await material.focus();
    await page.keyboard.press("ArrowDown");
    await waitForProject(id, (p) => p.parts[0].edges[0].material === 2);
    await page.keyboard.press("Control+z");
    await waitForProject(id, (p) => (p.parts[0].edges[0].material ?? 1) === 1);
    expect((await wall0(id)).eave_height).toBe(7);
  });

  test("a stored number never comes back joined from the browser's own undo", async ({ app, page }) => {
    const id = await createExample("gable", "Vloženo");
    await openEditor(app, "Vloženo");
    const def = await openWall(page);
    const eave = def.getByLabel(cs("edge.eaveHeight"));
    // From a sheet, with spaces around: 7 is stored, the text is tidied.
    await eave.click({ clickCount: 3 });
    await page.keyboard.insertText(" 7 ");
    await page.keyboard.press("Tab");
    await waitForProject(id, (p) => p.parts[0].edges[0].eave_height === 7);
    // While the title holds typed text, Ctrl+Z is the browser's: once that
    // text is gone, it reaches for the text typed in the field before.
    await page.locator("header input.title").focus();
    await page.keyboard.press("End");
    await page.keyboard.type("x");
    for (let i = 0; i < 3; i++) await page.keyboard.press("Control+z");
    // Either the browser had nothing left or the editor took one back; the
    // field shows what the job holds, and leaving it stores nothing.
    await expect.poll(async () => (await eave.inputValue()) === String((await wall0(id)).eave_height)).toBe(true);
    const held = (await wall0(id)).eave_height;
    expect([3, 7]).toContain(held);
    await selectWall(page, 2);
    await page.waitForTimeout(900);
    expect((await wall0(id)).eave_height).toBe(held);
  });
});

test.describe("a hand-drawn line lies on the roof (UI-02, GEO-012)", () => {
  async function line(page: Page, id: string, from: [number, number], to: [number, number], code: string) {
    const n = (await loadProject(id)).manual_lines?.length ?? 0;
    await manualTool(page, "line");
    await clickPlan(page, ...from);
    await clickPlan(page, ...to);
    await waitForProject(id, (p) => p.manual_lines?.length === n + 1);
    await bar(page, "manual.line").locator("select").first().selectOption(code);
    const p = await waitForProject(id, (q) => q.manual_lines[n].code === code);
    const { a, b } = p.manual_lines[n];
    return Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
  }

  test("3.5 m of ridge count 3.5 m, a rafter its true length", async ({ app, page }) => {
    const id = await createExample("gable", "Čáry");
    await openEditor(app, "Čáry");
    await expect(page.locator(".results .hero strong")).not.toHaveText("—");
    expect(await line(page, id, [12.5, 4], [9, 4], "F")).toBeCloseTo(3.5, 3);
    expect(await line(page, id, [3, -0.5], [3, 4], "WS")).toBeCloseTo(4.5 / Math.cos((40 * Math.PI) / 180), 2);
    // Beside the roof there is no height.
    expect(await line(page, id, [3, -3], [6, -3], "M")).toBeCloseTo(3, 3);
  });
});

test("the plan stands still while a corner is dragged over a wall (UI-03)", async ({ app, page }) => {
  const id = await createExample("gable", "Tažení");
  await openEditor(app, "Tažení");
  await selectWall(page, 0);
  const from = await planXY(page, 0, 0);
  const to = await planXY(page, 6, 8.3);
  const top = (await plan(page).boundingBox())!.y;
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 10 });
  // The roof of this outline is worked out and is none.
  await expect(page.locator(".results")).toContainText(cs("res.notCalculated"));
  const held = await page.locator(".statusbar .coords").textContent();
  await page.mouse.move(to.x + 1, to.y);
  await page.mouse.move(to.x, to.y);
  expect((await plan(page).boundingBox())!.y).toBe(top);
  expect(await page.locator(".statusbar .coords").textContent()).toBe(held);
  // Back to a sound place: judged and stored there.
  const safe = await planXYHeld(page, to, 1, 1);
  await page.mouse.move(safe.x, safe.y, { steps: 5 });
  await page.mouse.up();
  const p = await waitForProject(id, (q) => q.parts[0].edges[0].start.x === 1);
  expect(p.parts[0].edges[0].start).toEqual({ x: 1, y: 1 });
});

/** Where (x, y) lies on screen while the pointer is held at `at` = (6, 8.3): from two reads around it, without letting go. */
async function planXYHeld(page: Page, at: { x: number; y: number }, x: number, y: number) {
  const read = async () => {
    const m = ((await page.locator(".statusbar .coords").textContent()) ?? "").match(/X\s*([-−\d\s,.]+?)\s+Y\s*([-−\d\s,.]+)/)!;
    return [m[1], m[2]].map((s) => Number(s.replace(/−/g, "-").replace(/\s/g, "").replace(",", ".")));
  };
  await page.keyboard.down("Alt");
  await page.mouse.move(at.x, at.y);
  const [x0, y0] = await read();
  await page.mouse.move(at.x - 60, at.y + 60);
  const [x1, y1] = await read();
  await page.keyboard.up("Alt");
  return { x: at.x + ((x - x0) * -60) / (x1 - x0), y: at.y + ((y - y0) * 60) / (y1 - y0) };
}

test("a triangle of three measures that disagree is not taken (UI-04)", async ({ app, page }) => {
  const id = await createExample("gable", "Trojúhelník");
  await openEditor(app, "Trojúhelník");
  const def = await openWall(page);
  await def.getByRole("button", { name: cs("calc.button") }).click();
  const dlg = dialog(page);
  await setField(field(dlg, cs("calc.width")), "4");
  await setField(field(dlg, cs("calc.ridge")), "9");
  await expect(ok(page)).toBeEnabled();
  await setField(field(dlg, cs("calc.rafter")), "5");
  await expect(dlg.getByTestId("calc-refused")).toHaveText(cs("calc.rafterDisagrees", { fits: "7,5", given: "5" }));
  await expect(ok(page)).toBeDisabled();
  await setField(field(dlg, cs("calc.rafter")), "7,5");
  await expect(dlg.getByTestId("calc-refused")).toHaveCount(0);
  await expect(ok(page)).toBeEnabled();
  await ok(page).click();
  await waitForProject(id, (p) => Math.abs(p.parts[0].edges[0].pitch_deg - 53.1301) < 0.001);
});

test.describe("an empty field of a dialog is no value (UI-05)", () => {
  test("an emptied angle turns nothing", async ({ app, page }) => {
    const id = await createExample("gable", "Úhel");
    const before = (await loadProject(id)).parts;
    await openEditor(app, "Úhel");
    await selectWall(page, 0);
    await tool(page, "tool.transform").click();
    await dialog(page).getByRole("radio", { name: cs("xf.rotate") }).click();
    const angle = field(dialog(page), cs("xf.angle"));
    await expect(ok(page)).toBeEnabled();
    await angle.fill("30");
    await angle.fill("");
    await expect(ok(page)).toBeDisabled();
    await expect(angle).toHaveAttribute("title", cs("num.nan"));
    // Leaving it does not bring the last value back.
    await angle.press("Tab");
    await expect(angle).toHaveValue("");
    await expect(ok(page)).toBeDisabled();
    const at = (await ok(page).boundingBox())!;
    await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2);
    await expect(dialog(page)).toBeVisible();
    await angle.fill("180");
    await expect(ok(page)).toBeEnabled();
    await dialog(page).getByRole("button", { name: cs("common.cancel") }).click();
    expect((await loadProject(id)).parts).toEqual(before);
  });

  test("the round roof, the dormer and the new job wait for their numbers too", async ({ app, page }) => {
    await createExample("gable", "Prázdno");
    await openEditor(app, "Prázdno");
    const def = await openWall(page);
    await def.getByRole("button", { name: cs("round.button") }).click();
    await expect(ok(page)).toBeEnabled();
    await setField(field(dialog(page), cs("edge.overhang")), "");
    await expect(ok(page)).toBeDisabled();
    await dialog(page).getByRole("button", { name: cs("common.cancel") }).click();

    await tool(page, "tool.dormer").click();
    await clickPlan(page, 6, 2);
    await expect(ok(page)).toBeEnabled();
    const width = dialog(page).getByLabel(cs("dormer.width"), { exact: true }).first();
    const was = await width.inputValue();
    await setField(width, "");
    await expect(width).toHaveValue("");
    await expect(ok(page)).toBeDisabled();
    await setField(width, was);
    await expect(ok(page)).toBeEnabled();
    await dialog(page).getByRole("button", { name: cs("common.cancel") }).click();

    await tool(page, "tool.standard").click();
    await expect(ok(page)).toBeEnabled();
    await setField(field(dialog(page), cs("std.length")), "");
    await expect(ok(page)).toBeDisabled();
  });
});

test("a footprint that crosses itself or runs back is red while it is drawn (UI-07)", async ({ app, page }) => {
  await createExample("gable", "Motýl");
  await openEditor(app, "Motýl");
  await tool(page, "tool.draw").click();
  for (let i = 0; i < 4; i++) await page.keyboard.press("-");
  const bad = page.getByTestId("draft-refused");
  for (const [x, y] of [[14, -6], [24, -6], [24, 2]] as const) await clickPlan(page, x, y);
  await expect(bad).toHaveCount(0);
  // The next wall goes over the first one.
  const across = await planXY(page, 18, -10);
  await page.mouse.move(across.x, across.y);
  await expect(bad).toContainText(cs("draw.crosses"));
  await expect(bad.locator("line")).toHaveCount(1);
  const sound = await planXY(page, 14, 2);
  await page.mouse.move(sound.x, sound.y);
  await expect(bad).toHaveCount(0);
  // 10 m to the right and back by the arrow keys.
  await page.getByRole("button", { name: cs("draw.undo") }).click();
  await page.getByRole("button", { name: cs("draw.undo") }).click();
  const len = bar(page, "draw.title").getByLabel(cs("draw.length"));
  await len.fill("10");
  await len.press("ArrowRight");
  await expect(bad).toHaveCount(0);
  await len.fill("4");
  await len.press("ArrowLeft");
  await expect(bad).toContainText(cs("draw.overlaps"));
});

test("the red mark goes once the field shows a stored value, and says why while it stands (UI-08)", async ({ app, page }) => {
  const id = await createExample("gable", "Okno");
  await openEditor(app, "Okno");
  await tool(page, "tool.window").click();
  await clickPlan(page, 3, 2);
  await waitForProject(id, (p) => p.windows?.length === 1);
  const win = bar(page, "opening.window");
  const height = field(win, cs("opening.height"));
  const width = field(win, cs("opening.width"));
  // Off the roof, though smaller than its face.
  await setField(height, "9");
  await expect(height).toHaveAttribute("aria-invalid", "true");
  await expect(height).toHaveValue("1,18");
  expect((await height.getAttribute("title"))!.length).toBeGreaterThan(cs("opening.offRoof.title").length + 5);
  // An accepted edit of the window: its fields show what is stored.
  await setField(width, "1");
  await waitForProject(id, (p) => p.windows[0].width === 1);
  await expect(height).not.toHaveAttribute("aria-invalid", "true");
});

test("a refused dormer eave is not red after the width put the dormer right (UI-08)", async ({ app, page }) => {
  await createExample("gable", "Vikýř");
  await openEditor(app, "Vikýř");
  await tool(page, "tool.dormer").click();
  await clickPlan(page, 6, 2);
  await expect(ok(page)).toBeEnabled();
  const eave = field(dialog(page), cs("dormer.eaveAbs"));
  await setField(eave, "1");
  await expect(eave).toHaveAttribute("aria-invalid", "true");
  await expect(ok(page)).toBeDisabled();
  await setField(dialog(page).getByLabel(cs("dormer.width"), { exact: true }).first(), "2,5");
  await expect(ok(page)).toBeEnabled();
  await expect(eave).not.toHaveAttribute("aria-invalid", "true");
});

test("a window on a flat roof is not said to stand on no roof (UI-09)", async ({ app, page }) => {
  const id = await createExample("gable", "Plochá");
  await openEditor(app, "Plochá");
  await tool(page, "tool.window").click();
  await clickPlan(page, 3, 2);
  await waitForProject(id, (p) => p.windows?.length === 1);
  await tool(page, "tool.flat").click();
  const win = bar(page, "opening.window");
  await expect(win.getByTestId("object-flat-roof")).toHaveText(cs("place.flatRoof"));
  await expect(win.getByTestId("object-off-roof")).toHaveCount(0);
});

test.describe("small messages (UI-10)", () => {
  test("a refused number names the range the field takes", async ({ app, page }) => {
    const id = await createExample("gable", "Rozsah");
    await openEditor(app, "Rozsah");
    const def = await openWall(page);
    await setField(def.getByLabel(cs("edge.overhang")), "1000000000");
    await expect(page.getByTestId("num-why").last()).toHaveText(cs("num.range", { min: "0", max: "20" }));
    await setField(def.getByLabel(cs("edge.eaveHeight")), "1000000000");
    await expect(page.getByTestId("num-why").last()).toHaveText(cs("num.range", { min: "0", max: "1000" }));
    await tool(page, "tool.window").click();
    await clickPlan(page, 3, 2);
    await waitForProject(id, (p) => p.windows?.length === 1);
    await setField(field(bar(page, "opening.window"), cs("opening.width")), "1000000000");
    await expect(page.getByTestId("num-why").last()).toHaveText(cs("num.range", { min: "0,05", max: "100" }));
  });

  test("a move out of the plan says so, not that the roof failed", async ({ app, page }) => {
    await createExample("gable", "Daleko");
    await openEditor(app, "Daleko");
    await selectWall(page, 0);
    await tool(page, "tool.transform").click();
    await field(dialog(page), cs("xf.dx")).fill("99999");
    await ok(page).click();
    await expect(page.getByTestId("xform-refused")).toContainText(cs("xf.tooFar"));
    await expect(app.toasts()).toHaveCount(0);
  });

  test("Delete on a triangle's wall and the button say that three corners must stay", async ({ app, page }) => {
    const id = await createExample("gable", "Troják");
    const p = await loadProject(id);
    p.parts[0].edges.splice(3, 1);
    await (await import("./fixtures")).bridge("save_project", { id, project: p });
    await openEditor(app, "Troják");
    await openWall(page);
    await expect(page.getByTestId("def-delete-corner").getByRole("button")).toHaveAttribute("title", cs("edge.deleteVertexLast"));
    await page.locator(".statusbar").click();
    await page.keyboard.press("Delete");
    await expect(app.toasts().filter({ hasText: cs("edge.deleteVertexLast") })).toHaveCount(1);
    expect((await loadProject(id)).parts[0].edges).toHaveLength(3);
  });

  test("the round roof takes no eave under the ground", async ({ app, page }) => {
    await createExample("gable", "Oblouk");
    await openEditor(app, "Oblouk");
    const def = await openWall(page);
    await def.getByRole("button", { name: cs("round.button") }).click();
    await expect(ok(page)).toBeEnabled();
    const eave = field(dialog(page), cs("edge.eaveHeight"));
    await eave.fill("-50");
    await expect(ok(page)).toBeDisabled();
    await expect(eave).toHaveAttribute("title", cs("num.range", { min: "0", max: "1000" }));
    await eave.fill("4");
    await expect(ok(page)).toBeEnabled();
    await field(dialog(page), cs("edge.overhang")).fill("60");
    await expect(ok(page)).toBeDisabled();
  });

  test("no pitch break is added at or above the ridge", async ({ app, page }) => {
    const id = await createExample("gable", "Zlomy");
    await openEditor(app, "Zlomy");
    const def = await openWall(page);
    const add = def.getByRole("button", { name: cs("edge.addBreak"), exact: true });
    for (let i = 1; i <= 12; i++) {
      await expect(page.getByTestId("calc-pending")).toHaveCount(0);
      if (await add.isDisabled()) break;
      await add.click();
      await waitForProject(id, (p) => p.parts[0].edges[0].breaks?.length === i);
      await expect(def.locator("label").filter({ hasText: cs("edge.breakHeight", { n: i }) })).toHaveCount(1);
      await page.waitForTimeout(300);
    }
    await expect(add).toBeDisabled();
    await expect(add).toHaveAttribute("title", cs("edge.addBreakFull"));
    expect((await wall0(id)).breaks.length).toBeGreaterThan(1);
  });
});

// The same rules on houses whose walls and roof edges lie on no grid line:
// the example above has every eave and ridge on the plan's 0.5 m grid.
test.describe("off the grid", () => {
  const [L, W, OH] = [11.37, 7.83, 0.3];
  const rad = (deg: number) => (deg * Math.PI) / 180;
  const RIDGE = 3 + (W / 2 + OH) * Math.tan(rad(40));
  /** The plan point of the house's own (x, y): turned by 37 degrees and moved. */
  const at = (x: number, y: number): [number, number] => [
    1.23 + x * Math.cos(rad(37)) - y * Math.sin(rad(37)),
    -4.56 + x * Math.sin(rad(37)) + y * Math.cos(rad(37)),
  ];

  /** The gable example with an overhang of 0.3 m; `turned`: also 11.37 x 7.83 m, turned and moved. */
  async function house(name: string, turned: boolean) {
    const id = await createExample("gable", name);
    const p = await loadProject(id);
    const corners = [[0, 0], [L, 0], [L, W], [0, W]] as const;
    p.parts[0].edges.forEach((e: any, i: number) => {
      e.overhang = OH;
      if (!turned) return;
      const [x, y] = at(...corners[i]);
      e.start = { x, y };
    });
    await bridge("save_project", { id, project: p });
    return id;
  }

  async function draw(page: Page, id: string, from: readonly [number, number], to: readonly [number, number]) {
    const n = (await loadProject(id)).manual_lines?.length ?? 0;
    await manualTool(page, "line");
    await clickPlan(page, ...from);
    await clickPlan(page, ...to);
    const { a, b } = (await waitForProject(id, (p) => p.manual_lines?.length === n + 1)).manual_lines[n];
    return { a, b, length: Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]) };
  }

  test("an end clicked on an eave between two grid lines stays on it (UI-02)", async ({ app, page }) => {
    const id = await house("Přesah 30", false);
    await openEditor(app, "Přesah 30");
    await expect(page.locator(".results .hero strong")).not.toHaveText("—");
    const l = await draw(page, id, [3, -OH], [3, 4]);
    expect(l.a[1]).toBeCloseTo(-OH, 6);
    expect(l.a[2]).toBeCloseTo(3, 6);
    expect(l.length).toBeCloseTo(4.3 / Math.cos(rad(40)), 3);
    // Beside the roof by more than 25 cm: the ground, and the results say what that does.
    await draw(page, id, [5, -1], [5, 4]);
    await bar(page, "manual.line").locator("select").first().selectOption("WS");
    await expect(page.locator(".results")).toContainText(cs("res.warn.line_on_ground", { n: 2, v: "6,61" }));
  });

  test("lines on a turned house count their true length (UI-02)", async ({ app, page }) => {
    const id = await house("Otočený", true);
    await openEditor(app, "Otočený");
    await expect(page.locator(".results .hero strong")).not.toHaveText("—");
    const ridge = await draw(page, id, at(L + OH, W / 2), at(L + OH - 3.5, W / 2));
    expect(ridge.length).toBeCloseTo(3.5, 1);
    expect([ridge.a[2], ridge.b[2]].map((z) => +z.toFixed(4))).toEqual([+RIDGE.toFixed(4), +RIDGE.toFixed(4)]);
    const rafter = await draw(page, id, at(3.1, -OH), at(3.1, W / 2));
    expect(rafter.length).toBeCloseTo((W / 2 + OH) / Math.cos(rad(40)), 1);
    expect(rafter.a[2]).toBeCloseTo(3, 4);
  });

  test("a face drawn along an eave and a ridge of a turned house reaches both (GEO-012)", async ({ app, page }) => {
    const id = await house("Otočená plocha", true);
    await openEditor(app, "Otočená plocha");
    await expect(page.locator(".results .hero strong")).not.toHaveText("—");
    await manualTool(page, "face");
    const corners = [at(2.1, -OH), at(7.4, -OH), at(7.4, W / 2), at(2.1, W / 2)];
    for (const c of corners) await clickPlan(page, ...c);
    await page.keyboard.press("Enter");
    const [face] = (await waitForProject(id, (p) => p.manual_faces?.length === 1)).manual_faces;
    // The house's own y of each corner: on the eave twice, on the ridge twice.
    const y = face.points.map((q: any) => (q.y + 4.56) * Math.cos(rad(37)) - (q.x - 1.23) * Math.sin(rad(37)));
    [-OH, -OH, W / 2, W / 2].forEach((want, i) => expect(y[i], `corner ${i + 1}`).toBeCloseTo(want, 6));
    // With Alt a corner stays 10 cm beside the ridge.
    await manualTool(page, "face");
    for (const c of [at(3, 1), at(6, 1), at(6, W / 2 - 0.1)]) {
      const q = await planXY(page, ...c);
      await page.keyboard.down("Alt");
      await page.mouse.click(q.x, q.y);
      await page.keyboard.up("Alt");
    }
    // A click on the first corner closes it.
    await clickPlan(page, ...at(3, 1));
    const beside = (await waitForProject(id, (p) => p.manual_faces?.length === 2)).manual_faces[1].points[2];
    expect((beside.y + 4.56) * Math.cos(rad(37)) - (beside.x - 1.23) * Math.sin(rad(37))).toBeCloseTo(W / 2 - 0.1, 1);
    expect(Math.abs((beside.y + 4.56) * Math.cos(rad(37)) - (beside.x - 1.23) * Math.sin(rad(37)) - W / 2)).toBeGreaterThan(0.05);
  });

  test("the plan stands still while a turned house's corner is dragged over a wall (UI-03)", async ({ app, page }) => {
    await house("Otočené tažení", true);
    await openEditor(app, "Otočené tažení");
    await selectWall(page, 0);
    const from = await planXY(page, ...at(0, 0));
    const to = await planXY(page, ...at(6, W + 0.6));
    const top = (await plan(page).boundingBox())!.y;
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(to.x, to.y, { steps: 10 });
    await expect(page.locator(".results")).toContainText(cs("res.notCalculated"));
    const held = await page.locator(".statusbar .coords").textContent();
    await page.mouse.move(to.x + 1, to.y);
    await page.mouse.move(to.x, to.y);
    expect((await plan(page).boundingBox())!.y).toBe(top);
    expect(await page.locator(".statusbar .coords").textContent()).toBe(held);
    await page.keyboard.press("Escape");
    await page.mouse.up();
  });

  test("a footprint drawn at an angle is red where it crosses or runs back (UI-07)", async ({ app, page }) => {
    await house("Šikmý obrys", true);
    await openEditor(app, "Šikmý obrys");
    await tool(page, "tool.draw").click();
    for (let i = 0; i < 4; i++) await page.keyboard.press("-");
    const bad = page.getByTestId("draft-refused");
    // Alt: no grid, the corners lie where they are pressed.
    const alt = async (p: [number, number], press: boolean) => {
      const q = await planXY(page, ...p);
      await page.keyboard.down("Alt");
      await page.mouse.move(q.x, q.y);
      if (press) await page.mouse.click(q.x, q.y);
      await page.keyboard.up("Alt");
    };
    for (const p of [at(0, -14), at(9.3, -14), at(9.3, -8.1)]) await alt(p, true);
    await expect(bad).toHaveCount(0);
    await alt(at(4.1, -16.2), false);
    await expect(bad).toContainText(cs("draw.crosses"));
    await alt(at(0, -8.1), false);
    await expect(bad).toHaveCount(0);
  });

  test("a window of a turned house is refused with its reason, and the mark goes (UI-08, UI-09)", async ({ app, page }) => {
    const id = await house("Otočené okno", true);
    await openEditor(app, "Otočené okno");
    await tool(page, "tool.window").click();
    await clickPlan(page, ...at(4, 1.6));
    await waitForProject(id, (p) => p.windows?.length === 1);
    const win = bar(page, "opening.window");
    const height = field(win, cs("opening.height"));
    await setField(height, "9");
    await expect(height).toHaveAttribute("aria-invalid", "true");
    expect((await height.getAttribute("title"))!.length).toBeGreaterThan(cs("opening.offRoof.title").length + 5);
    await setField(field(win, cs("opening.width")), "1");
    await waitForProject(id, (p) => p.windows[0].width === 1);
    await expect(height).not.toHaveAttribute("aria-invalid", "true");
    await tool(page, "tool.flat").click();
    await expect(win.getByTestId("object-flat-roof")).toHaveText(cs("place.flatRoof"));
  });

  test("breaks end below a ridge between the grid's heights (UI-10)", async ({ app, page }) => {
    const id = await house("Otočené zlomy", true);
    await openEditor(app, "Otočené zlomy");
    const def = await openWall(page);
    const add = def.getByRole("button", { name: cs("edge.addBreak"), exact: true });
    for (let i = 1; i <= 12; i++) {
      await expect(page.getByTestId("calc-pending")).toHaveCount(0);
      if (await add.isDisabled()) break;
      await add.click();
      await waitForProject(id, (p) => p.parts[0].edges[0].breaks?.length === i);
      await expect(def.locator("label").filter({ hasText: cs("edge.breakHeight", { n: i }) })).toHaveCount(1);
      await page.waitForTimeout(300);
    }
    await expect(add).toBeDisabled();
    await expect(def.getByTestId("break-above-ridge")).toHaveCount(0);
  });
});

test("an empty job offers no export and says why (NEW-UI-01)", async ({ app, page }) => {
  const id = await createExample("gable", "Prázdná");
  const p = await loadProject(id);
  p.parts = [];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Prázdná");
  const button = tool(page, "tool.export");
  await expect(button).toBeDisabled();
  await expect(button).toHaveAttribute("title", cs("tool.exportEmpty"));
  // A standard roof put in: there is something to export.
  await page.keyboard.press("Escape");
  await tool(page, "tool.standard").click();
  await expect(ok(page)).toBeEnabled();
  await ok(page).click();
  await expect(button).toBeEnabled();
});
