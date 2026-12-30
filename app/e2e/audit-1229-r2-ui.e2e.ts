// Guards for the second review of 2026-12-29, the editor's half: the bar of a
// hand-drawn line or face edits in the queue of the other bars (issue #130),
// the reason of a refused place is in a live region outside the plan's svg
// (issue #131), the legend names a code only another covering has, and a
// tower dialog that is closed says nothing (issue #133).
// Waits are on a held route, the saved file or a shown value; no sleeps.
import type { Locator, Page, Request } from "@playwright/test";
import { bar, clickPlan, firstArea, openEditor, planMap, planXY, setField, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject } from "./fixtures";
import { LOCALES, cs, tr } from "./i18n";
import { hold } from "./review";

/** Two frames: what the page does with an answer is on the screen. */
const settled = (page: Page) => page.evaluate(() => new Promise<void>((ok) => requestAnimationFrame(() => requestAnimationFrame(() => ok()))));
const endsAsk = (body: any) => body.request?.op === "ends_for_code";

test.describe("issue 130: edits of a hand-drawn line and face run in the edit queue", () => {
  /** The gable example (its eave 3 m high, 40 degrees) with a tower whose eave lies at 8 m, over its foot. */
  async function jobWith(name: string, more: Record<string, unknown>) {
    const id = await createExample("gable", name);
    const project = await loadProject(id);
    const tower = { center: { x: 6, y: 2 }, shape: "polygon", sides: 4, width: 2, base_height: 8, tiers: [{ rise: 2, top_width: 0 }] };
    const { project: saved } = await bridge<any>("set_tower", { project, index: null, tower });
    await bridge("save_project", { id, project: { ...saved, ...more } });
    return id;
  }
  const onEave = { a: [5, 1, 8], b: [7, 1, 8], code: "T" };
  const beside = { a: [9, 4, 6], b: [11, 4, 6], code: "M" };

  /** Opens the job with its first line selected; the line at the tower's eave runs from (5, 1) to (7, 1). */
  async function lineBar(page: Page, app: any, name: string) {
    await openEditor(app, name);
    await firstArea(page);
    await clickPlan(page, 5.5, 1);
    const b = bar(page, "manual.line");
    await expect(b).toContainText(cs("manual.lineN", { n: 1 }));
    return { b, type: b.locator("select").first(), length: b.getByLabel(cs("manual.length")), label: b.getByTestId("manual-label"), material: b.getByTestId("manual-material") };
  }

  for (const other of ["F", "WV"]) {
    test(`issue 130: the type switched T, ${other}, T while the core answers ends as T with T's ends`, async ({ app, page }) => {
      const id = await jobWith(`Typ ${other}`, { manual_lines: [onEave] });
      const before = (await loadProject(id)).manual_lines[0];
      const { type, label } = await lineBar(page, app, `Typ ${other}`);
      const gate = await hold(page, "item_geometry", endsAsk);
      await type.selectOption(other);
      await expect.poll(gate.held).toBe(1);
      await type.selectOption("T");
      await expect(type).toHaveValue("T");
      const answer = page.waitForEvent("requestfinished", (r) => r.url().endsWith("/item_geometry") && endsAsk(JSON.parse(r.postData() ?? "{}")));
      gate.release();
      await answer;
      await settled(page);
      // An edit after them: once it is stored, both types had their turn.
      await label.fill("konec");
      await label.press("Enter");
      const line = (await waitForProject(id, (p) => p.manual_lines[0].label === "konec")).manual_lines[0];
      expect(line).toMatchObject({ code: "T", a: before.a, b: before.b });
      await expect(type).toHaveValue("T");
      await expect(app.toasts()).toHaveCount(0);
    });
  }

  test("issue 130: a type and four edits typed while the core answers are all stored, each with its line", async ({ app, page }) => {
    const id = await jobWith("Vše naráz", { manual_lines: [onEave, beside] });
    const f = await lineBar(page, app, "Vše naráz");
    const gate = await hold(page, "item_geometry", endsAsk);
    await f.type.selectOption("F");
    await expect.poll(gate.held).toBe(1);
    await setField(f.length, "5");
    // A label typed and typed over: the last one is the user's.
    await f.label.fill("první");
    await f.label.press("Enter");
    await f.label.fill("hřeben");
    await f.label.press("Enter");
    await f.material.selectOption("2");
    await f.b.getByRole("button", { name: cs("opening.next") }).click();
    await expect(f.b).toContainText(cs("manual.lineN", { n: 2 }));
    await expect(f.label).toHaveValue("");
    await f.label.fill("druhá");
    await f.label.press("Enter");
    gate.release();
    const p = await waitForProject(id, (p) => p.manual_lines[1].label === "druhá" && p.manual_lines[0].code === "F");
    expect(p.manual_lines[0]).toMatchObject({ code: "F", length: 5, label: "hřeben", material: 2 });
    expect(p.manual_lines[1]).toMatchObject({ code: "M" });
    expect(p.manual_lines[1].length ?? null).toBeNull();
    await expect(app.toasts()).toHaveCount(0);
  });

  test("issue 130: a value put back while the one before is not stored yet is the one stored", async ({ app, page }) => {
    const id = await jobWith("Zpět", { manual_lines: [{ ...onEave, label: "okap" }] });
    const f = await lineBar(page, app, "Zpět");
    const gate = await hold(page, "item_geometry", endsAsk);
    await f.type.selectOption("F");
    await expect.poll(gate.held).toBe(1);
    await f.label.fill("jinak");
    await f.label.press("Enter");
    await f.label.fill("okap");
    await f.label.press("Enter");
    await setField(f.length, "5");
    await setField(f.length, "2");
    gate.release();
    await waitForProject(id, (p) => p.manual_lines[0].code === "F" && p.manual_lines[0].length === 2);
    await app.saved();
    expect((await loadProject(id)).manual_lines[0]).toMatchObject({ code: "F", label: "okap", length: 2 });
  });

  test("issue 130: four edits, one before each answer of the core, do not drop the type", async ({ app, page }) => {
    const id = await jobWith("Čtyři", { manual_lines: [onEave] });
    const f = await lineBar(page, app, "Čtyři");
    // Every answer about the ends is held on its own.
    const gates: (() => void)[] = [];
    await page.route("**/item_geometry", async (route) => {
      if (!endsAsk(JSON.parse(route.request().postData() ?? "{}"))) return route.continue();
      const res = await route.fetch();
      await new Promise<void>((ok) => gates.push(ok));
      await route.fulfill({ response: res }).catch(() => {});
    });
    await f.type.selectOption("F");
    await expect.poll(() => gates.length).toBe(1);
    const edits = [() => setField(f.length, "5"), () => f.material.selectOption("2"), () => setField(f.length, "6"), () => f.material.selectOption("3")];
    for (const [i, edit] of edits.entries()) {
      await edit();
      if (!gates[i]) continue;
      const answer = page.waitForEvent("requestfinished", (r) => r.url().endsWith("/item_geometry") && endsAsk(JSON.parse(r.postData() ?? "{}")));
      gates[i]();
      await answer;
      await settled(page);
    }
    await waitForProject(id, (p) => p.manual_lines[0].length === 6 && p.manual_lines[0].material === 3);
    await app.saved();
    expect((await loadProject(id)).manual_lines[0].code).toBe("F");
    await expect(app.toasts()).toHaveCount(0);
  });

  for (const [how, clear] of [
    ["emptied", async (f: Awaited<ReturnType<typeof lineBar>>) => setField(f.length, "")],
    ["put back to the measured one by its link", async (f: Awaited<ReturnType<typeof lineBar>>) => f.b.getByRole("button", { name: cs("manual.measured") }).click()],
  ] as const) {
    test(`issue 130: a length typed, ${how} and typed again while the core answers is stored`, async ({ app, page }) => {
      const id = await jobWith("Délka", { manual_lines: [onEave] });
      const f = await lineBar(page, app, "Délka");
      const gate = await hold(page, "item_geometry", endsAsk);
      await f.type.selectOption("F");
      await expect.poll(gate.held).toBe(1);
      await setField(f.length, "5");
      await clear(f);
      // The line measures 2 m.
      await expect(f.length).toHaveValue("2");
      await setField(f.length, "5");
      await expect(f.length).toHaveValue("5");
      gate.release();
      await waitForProject(id, (p) => p.manual_lines[0].code === "F" && p.manual_lines[0].length === 5);
      await expect(f.length).toHaveValue("5");
      await expect(app.toasts()).toHaveCount(0);
    });
  }

  test("issue 130: a line left and selected again shows the type still waiting, also after another line was deleted", async ({ app, page }) => {
    const id = await jobWith("Znovu", { manual_lines: [beside, onEave, { ...beside, a: [9, 6, 5], b: [11, 6, 5] }] });
    await openEditor(app, "Znovu");
    await firstArea(page);
    const b = bar(page, "manual.line");
    const type = b.locator("select").first();
    const select = async (x: number, y: number, n: number) => {
      await clickPlan(page, x, y);
      await expect(b).toContainText(cs("manual.lineN", { n }));
    };
    await select(5.5, 1, 2);
    const gate = await hold(page, "item_geometry", endsAsk);
    await type.selectOption("F");
    await expect.poll(gate.held).toBe(1);
    await clickPlan(page, 3, 0);
    await expect(b).toHaveCount(0);
    await select(5.5, 1, 2);
    await expect(type).toHaveValue("F");
    // The line before it goes: the type goes with its line, not with its number.
    await select(10.5, 4, 1);
    // The bar ignores Delete for FRESH_BUTTON_MS after it appears (dblclick.ts,
    // pressTooSoon) and shows no sign of it, so the press is repeated until it
    // takes. A press that takes closes the bar at once: no second line can go.
    await expect(async () => {
      if (await b.isVisible()) await b.getByRole("button", { name: cs("manual.deleteLine") }).click({ timeout: 1000 });
      await expect(b).toHaveCount(0, { timeout: 500 });
    }).toPass({ timeout: 8000 });
    await select(10.5, 6, 2);
    await expect(type).toHaveValue("M");
    await select(5.5, 1, 1);
    await expect(type).toHaveValue("F");
    gate.release();
    const p = await waitForProject(id, (p) => p.manual_lines.length === 2 && p.manual_lines[0].code === "F");
    expect(p.manual_lines[1].code).toBe("M");
    await expect(app.toasts()).toHaveCount(0);
  });

  test("issue 130: a face's values typed one after the other while an edit before them waits are all stored", async ({ app, page }) => {
    const points = [[14, 0], [16, 0], [16, 3], [14, 3]].map(([x, y]) => ({ x, y }));
    const id = await jobWith("Jeden kout", { manual_lines: [onEave], manual_faces: [{ points, pitch_deg: 30 }] });
    const f = await lineBar(page, app, "Jeden kout");
    const gate = await hold(page, "item_geometry", endsAsk);
    await f.type.selectOption("F");
    await expect.poll(gate.held).toBe(1);
    await page.locator("path.manual-face").click();
    const b = bar(page, "manual.face");
    const pitch = b.getByLabel(cs("edge.pitch"));
    await setField(pitch, "40");
    await b.getByTestId("manual-label").fill("pult");
    await b.getByTestId("manual-label").press("Enter");
    await b.getByTestId("manual-material").selectOption("2");
    await expect(pitch).toHaveValue("40");
    gate.release();
    const p = await waitForProject(id, (p) => p.manual_faces[0].material === 2);
    expect(p.manual_faces[0]).toMatchObject({ pitch_deg: 40, label: "pult", material: 2 });
    expect(p.manual_lines[0].code).toBe("F");
    await expect(app.toasts()).toHaveCount(0);
  });
});

test.describe("issue 131: the reason of a refused place is in a live region outside the svg", () => {
  const region = (page: Page) => page.getByTestId("plan-refused-reason");
  for (const locale of LOCALES) {
    test(`issue 131: there and empty before, the translated reason on a refused place, empty after (${locale})`, async ({ app, page }) => {
      const id = await createExample("gable", "Důvod");
      const p = await loadProject(id);
      p.chimneys = [{ corners: [[4, 1.5], [5, 1.5], [5, 2.5], [4, 2.5]].map(([x, y]) => ({ x, y })), height: 9 }];
      await bridge("save_project", { id, project: p });
      await app.open({ locale });
      await app.openJob("Důvod");
      await firstArea(page);
      const live = region(page);
      await expect(live).toHaveCount(1);
      await expect(live).toHaveAttribute("role", "status");
      await expect(live).toHaveAttribute("aria-live", "polite");
      await expect(live).toHaveText("");
      expect(await live.evaluate((e) => e.closest("svg") === null && e.namespaceURI === "http://www.w3.org/1999/xhtml")).toBe(true);
      // The same node all along: a region mounted with its text is not read.
      await live.evaluate((e) => ((e as any).first = true));
      const at = await planMap(page);
      await page.getByRole("button", { name: tr(locale, "tool.window"), exact: true }).first().click();
      await page.mouse.move(at(4.4, 1.7).x, at(4.4, 1.7).y, { steps: 3 });
      // The sentence of the language; how it starts and writes its nouns is that language's.
      const taken = tr(locale, "opening.taken", { over: tr(locale, "opening.chimney"), m: 1 });
      await expect.poll(async () => (await live.textContent())?.toLowerCase()).toBe(taken.toLowerCase());
      await page.mouse.move(at(4.4, -4).x, at(4.4, -4).y, { steps: 3 });
      await expect(live).toHaveText(tr(locale, "opening.offRoof.title"));
      await expect(page.getByTestId("plan-refused").locator("text")).toHaveCSS("opacity", "0");
      await expect(page.locator('svg [role="status"]')).toHaveCount(0);
      // Out of sight and out of the way: a pixel, clipped.
      const box = (await live.boundingBox())!;
      expect(Math.max(box.width, box.height)).toBeLessThanOrEqual(1);
      await page.mouse.move(at(2, 1.7).x, at(2, 1.7).y, { steps: 3 });
      await expect(live).toHaveText("");
      expect(await live.evaluate((e) => (e as any).first)).toBe(true);
      await expect(app.toasts()).toHaveCount(0);
    });
  }

  test("issue 131: a wall drawn across another one is read too", async ({ app, page }) => {
    await createExample("gable", "Kreslení");
    await openEditor(app, "Kreslení");
    await tool(page, "tool.draw").click();
    for (let i = 0; i < 4; i++) await page.keyboard.press("-");
    for (const [x, y] of [[14, -6], [24, -6], [24, 2]] as const) await clickPlan(page, x, y);
    await expect(region(page)).toHaveText("");
    const across = await planXY(page, 18, -10);
    await page.mouse.move(across.x, across.y);
    await expect(region(page)).toHaveText(cs("draw.crosses"));
    const sound = await planXY(page, 14, 2);
    await page.mouse.move(sound.x, sound.y);
    await expect(region(page)).toHaveText("");
  });
});

test("issue 133: the legend names a code that is 0 under the tiles and has a length under another covering", async ({ app, page }) => {
  const id = await createExample("gable", "Legenda");
  const p = await loadProject(id);
  // The probe job of the issue.
  const wall = (x: number, y: number, pitch_deg: number, material: number) => ({ start: { x, y }, pitch_deg, eave_height: 3, overhang: 0.5, material });
  const job = {
    ...p,
    parts: [{ name: "Budova", edges: [wall(0, 0, 35, 1), wall(6, 0, 90, 2), wall(6, 5, 35, 2), wall(0, 5, 90, 2)] }],
    manual_lines: [
      { a: [0, 0, 3], b: [0.001, 0, 3], code: "OS", material: 1 },
      { a: [1, 0, 3], b: [6, 0, 3], code: "OS", material: 2 },
    ],
  };
  await bridge("save_project", { id, project: job });
  await openEditor(app, "Legenda");
  await firstArea(page);
  // The metal's verges: its half of the gables' 14,65 m and the 5 m drawn by hand.
  await expect(page.locator(".results")).toContainText("12,32 m");
  await expect(page.getByTestId("res-legend")).toContainText(`OS ${cs("bd.code.OS")}`);
});

for (const [what, cmd, ask] of [
  ["preview", "tower_preview", null],
  ["preset", "tower_preset", async (dlg: Locator) => dlg.getByTestId("tower-preset-onion").click()],
  ["tier's pitch", "item_geometry", async (dlg: Locator) => setField(dlg.getByTestId("tower-tier-pitch").first(), "50")],
] as const) {
  test(`issue 133: a tower ${what} that fails after the dialog was closed says nothing`, async ({ app, page }) => {
    await createExample("gable", "Věž zavřená");
    await openEditor(app, "Věž zavřená");
    await firstArea(page);
    // The new tower itself comes from a preset: only what the open dialog asks is held.
    let armed = cmd === "tower_preview";
    let asked = 0;
    let open!: () => void;
    const gate = new Promise<void>((ok) => (open = ok));
    const ours = (r: Request) => r.url().endsWith(`/${cmd}`) && (cmd !== "item_geometry" || JSON.parse(r.postData() ?? "{}").request?.op === "tower_tier_rise");
    await page.route(`**/${cmd}`, async (route) => {
      if (!armed || !ours(route.request())) return route.continue();
      asked++;
      await gate;
      await route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ err: { code: "internal", detail: "late" } }) }).catch(() => {});
    });
    await tool(page, "tool.tower").click();
    const at = await planXY(page, 6, 4);
    await page.mouse.click(at.x, at.y);
    const dlg = page.getByRole("dialog", { name: cs("tower.dialogNew") });
    await expect(dlg).toBeVisible();
    armed = true;
    await ask?.(dlg);
    await expect.poll(() => asked).toBeGreaterThan(0);
    await dlg.getByRole("button", { name: cs("common.cancel"), exact: true }).click();
    await expect(dlg).toHaveCount(0);
    const late = page.waitForEvent("requestfinished", ours);
    open();
    await late;
    await settled(page);
    await expect(app.toasts()).toHaveCount(0);
  });
}
