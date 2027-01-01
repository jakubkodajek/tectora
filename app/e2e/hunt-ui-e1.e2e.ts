// Hunt 2026-12-31-whole-ui, package E1: edit sequences in the editor. An AI
// (the `mcp` fixture) or the user changes the job while something else is
// under way: the object window, an edit at the core, an Undo, a save.
import type { Page } from "@playwright/test";
import { bar, clickPlan, openEditor, planMap, selectWall, setField, shownArea, tool } from "./editor";
import { bridge, createExample, expect, loadProject, noToast, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";
import { hold } from "./review";

const sq = (x: number, y = 1.5) => ({ corners: [{ x, y }, { x: x + 0.6, y }, { x: x + 0.6, y: y + 0.6 }, { x, y: y + 0.6 }], height: 6 });
const win = (x: number) => ({ x, y: 1.5, width: 0.78, height: 1.18 });
const XS = [2, 5, 8];
const KINDS = [
  { key: "chimney", list: "chimneys", mcp: "chimney", make: sq, bar: "opening.chimney", name: "opening.chimneyN" },
  { key: "window", list: "windows", mcp: "window", make: win, bar: "opening.window", name: "opening.windowN" },
  { key: "opening", list: "roof_openings", mcp: "roof_opening", make: sq, bar: "opening.hole", name: "opening.holeN" },
] as const;
type Kind = (typeof KINDS)[number];

const x0 = (o: any): number => (o.corners ? Math.min(...o.corners.map((c: any) => c.x)) : o.x);
const xs = (p: any, list: string): number[] => (p[list] ?? []).map((o: any) => +x0(o).toFixed(2));
const width = (o: any): number => +(o.corners ? o.corners[1].x - o.corners[0].x : o.width).toFixed(2);

/** A gable house with three objects of one kind on its front roof, opened in the editor. */
async function open(app: any, name: string, k: Kind | null, more: Record<string, unknown> = {}): Promise<string> {
  const id = await createExample("gable", name);
  await bridge("save_project", { id, project: { ...(await loadProject(id)), ...(k ? { [k.list]: XS.map((x) => k.make(x)) } : {}), ...more } });
  await openEditor(app, name);
  return id;
}

const selected = (page: Page, k: Kind, n: number) => expect(bar(page, k.bar).first().locator(".which strong").first()).toHaveText(cs(k.name, { n }));
const review = (page: Page) => page.locator(".review");
const entries = (id: string) => bridge<any[]>("project_activity", { id });
const windowOf = (page: Page) => page.getByTestId("object-dialog");
const cancelButton = (page: Page) => page.getByRole("dialog").getByRole("button", { name: cs("common.cancel"), exact: true });

/** Opens the Properties window of the object at x = 5. */
async function openWindow(page: Page, k: Kind) {
  await clickPlan(page, 5.3, 1.8);
  await selected(page, k, 2);
  await page.getByTestId("object-properties").click();
  await expect(windowOf(page)).toBeVisible();
}

/** Holds requests of `cmd` before the core sees them, until released. */
async function holdBefore(page: Page, cmd: string) {
  let open!: () => void;
  const gate = new Promise<void>((r) => (open = r));
  let n = 0;
  await page.route(`**/${cmd}`, async (route) => {
    n++;
    await gate;
    await route.continue().catch(() => {});
  });
  return { release: open, held: () => n };
}

/** Makes `window.confirm` wait for `answer`. */
async function manualConfirm(page: Page) {
  await page.evaluate(() => {
    const w = window as any;
    w.__answers = [];
    w.confirm = (m: string) => {
      w.__e2e.dialogs.push({ kind: "confirm", message: String(m) });
      return new Promise((r) => w.__answers.push(r));
    };
  });
  return (v: boolean) => page.evaluate((a) => (window as any).__answers.shift()(a), v);
}

test.describe("SEQ-01: Cancel in the object window and an edit from outside", () => {
  for (const k of KINDS) {
    test(`${k.key}: Cancel takes back the typed width and leaves the AI's pitch, which Undo then reverts in the log`, async ({ app, page, mcp }) => {
      const id = await open(app, `Zrušit ${k.key}`, k);
      const was = width((await loadProject(id))[k.list][1]);
      const pitch = (await loadProject(id)).parts[0].edges[0].pitch_deg;
      await openWindow(page, k);
      await setField(windowOf(page).getByLabel(cs("opening.width")).first(), 0.9);
      await waitForProject(id, (p) => width(p[k.list][1]) === 0.9);
      await mcp.call("update_edges", { id, changes: [{ index: 0, pitch_deg: 33 }], summary: "Pitch 33." });
      await expect(review(page)).toBeVisible();
      await expect(windowOf(page)).toBeVisible();
      await cancelButton(page).click();
      await expect(windowOf(page)).toHaveCount(0);
      const p = await waitForProject(id, (p) => width(p[k.list][1]) === was);
      await app.saved();
      expect(p.parts[0].edges[0].pitch_deg).toBe(33);
      expect((await loadProject(id)).parts[0].edges[0].pitch_deg).toBe(33);
      expect((await entries(id)).filter((a) => a.summary === "Pitch 33." && !a.undone)).toHaveLength(1);
      await expect(review(page)).toBeVisible();
      // The AI's edit is a step of its own: Undo takes it back as a logged revert.
      await page.keyboard.press("Control+z");
      const q = await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === pitch);
      expect(width(q[k.list][1])).toBe(was);
      await expect.poll(async () => (await entries(id)).filter((a) => a.summary === "Pitch 33." && !a.undone).length).toBe(0);
    });
  }

  test("Escape with nothing typed leaves the window the AI added", async ({ app, page, mcp }) => {
    const id = await open(app, "Zrušit nic", KINDS[0]);
    await openWindow(page, KINDS[0]);
    await mcp.call("add_object", { id, kind: "window", x: 6.5, y: 1.5, summary: "Window added." });
    await expect(review(page)).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(windowOf(page)).toHaveCount(0);
    await app.saved();
    // The plan has it, and so has the file after the editor's next save.
    await setField(page.getByRole("banner").getByLabel(cs("editor.name")), "Zrušit nic 2");
    const p = await waitForProject(id, (p) => p.name === "Zrušit nic 2");
    expect(p.windows).toHaveLength(1);
    expect((await entries(id)).find((a) => a.summary === "Window added.").undone).toBeFalsy();
  });

  test("Cancel finds its chimney again after the AI deleted an earlier one", async ({ app, page, mcp }) => {
    const id = await open(app, "Zrušit posun", KINDS[0]);
    await openWindow(page, KINDS[0]);
    await setField(windowOf(page).getByLabel(cs("opening.width")).first(), 0.9);
    await waitForProject(id, (p) => width(p.chimneys[1]) === 0.9);
    await mcp.call("delete_items", { id, items: [{ kind: "chimney", index: 0 }], summary: "Chimney 1 out." });
    await expect(review(page)).toBeVisible();
    await expect(windowOf(page)).toBeVisible();
    await cancelButton(page).click();
    const p = await waitForProject(id, (p) => width(p.chimneys[0]) === 0.6);
    expect(xs(p, "chimneys")).toEqual([5, 8]);
    expect(p.chimneys.map(width)).toEqual([0.6, 0.6]);
    await selected(page, KINDS[0], 1);
  });

  test("an AI save that meets the window's own save stays after Cancel", async ({ app, page, mcp }) => {
    const id = await open(app, "Zrušit při uložení", KINDS[1]);
    await openWindow(page, KINDS[1]);
    const gate = await holdBefore(page, "save_project_checked");
    await setField(windowOf(page).getByLabel(cs("opening.width")).first(), 0.9);
    await expect.poll(gate.held).toBeGreaterThan(0);
    await mcp.call("update_edges", { id, changes: [{ index: 0, pitch_deg: 33 }], summary: "Pitch 33." });
    gate.release();
    await waitForProject(id, (p) => width(p.windows[1]) === 0.9 && p.parts[0].edges[0].pitch_deg === 33);
    await cancelButton(page).click();
    const p = await waitForProject(id, (p) => width(p.windows[1]) === 0.78);
    expect(p.parts[0].edges[0].pitch_deg).toBe(33);
    await app.saved();
    expect((await loadProject(id)).parts[0].edges[0].pitch_deg).toBe(33);
  });
});

test.describe("EDUI-09: the object of the open window changed from outside", () => {
  for (const k of KINDS) {
    test(`${k.key}: deleted by the AI, the window closes with a notice naming it`, async ({ app, page, mcp }) => {
      const id = await open(app, `Smazán ${k.key}`, k);
      await openWindow(page, k);
      await mcp.call("delete_items", { id, items: [{ kind: k.mcp, index: 1 }], summary: "Out." });
      await expect(windowOf(page)).toHaveCount(0);
      await expect(app.toasts().filter({ hasText: cs("editor.objectWindowStale", { name: cs(k.name, { n: 2 }) }) })).toHaveCount(1);
      await app.saved();
      expect(xs(await loadProject(id), k.list)).toEqual([2, 8]);
    });
  }

  test("changed by the AI, the window closes and the AI's state stands", async ({ app, page, mcp }) => {
    const id = await open(app, "Změněn zvenku", KINDS[1]);
    await openWindow(page, KINDS[1]);
    await mcp.call("transform_items", { id, items: [{ kind: "window", index: 1 }], op: "move", dx: 0.5, dy: 0, summary: "Window moved." });
    await expect(windowOf(page)).toHaveCount(0);
    await expect(app.toasts().filter({ hasText: cs("editor.objectWindowStale", { name: cs("opening.windowN", { n: 2 }) }) })).toHaveCount(1);
    await app.saved();
    expect(xs(await loadProject(id), "windows")).toEqual([2, 5.5, 8]);
  });
});

test.describe("SEQ-02: an edit waiting for the place check belongs to its object", () => {
  for (const k of [KINDS[0], KINDS[2]]) {
    for (const who of ["the AI", "the user"] as const) {
      test(`${k.key}: a typed corner goes to its object when ${who} deletes an earlier one`, async ({ app, page, mcp }) => {
        const id = await open(app, `Roh ${k.key} ${who}`, k);
        await clickPlan(page, 5.3, 1.8);
        await selected(page, k, 2);
        await bar(page, k.bar).getByTestId("object-more").click();
        const first = await planMap(page).then((m) => m(2.3, 1.8));
        const gate = await hold(page, "object_off_roof");
        await setField(bar(page, k.bar).getByLabel(cs("place.cornerX")), 6.5);
        await expect.poll(gate.held).toBeGreaterThan(0);
        if (who === "the AI") {
          await mcp.call("delete_items", { id, items: [{ kind: k.mcp, index: 0 }], summary: "First out." });
          await expect(review(page)).toBeVisible();
          await selected(page, k, 1);
        } else {
          await page.mouse.click(first.x, first.y);
          await selected(page, k, 1);
          await page.keyboard.press("Delete");
          await expect(bar(page, k.bar)).toHaveCount(0);
        }
        gate.release();
        const p = await waitForProject(id, (p) => p[k.list].length === 2 && xs(p, k.list).includes(6.5));
        expect(xs(p, k.list)).toEqual([6.5, 8]);
        await app.saved();
        expect(xs(await loadProject(id), k.list)).toEqual([6.5, 8]);
      });
    }

    test(`${k.key}: a typed corner is dropped when the AI deletes the object itself`, async ({ app, page, mcp }) => {
      const id = await open(app, `Roh pryč ${k.key}`, k);
      await clickPlan(page, 5.3, 1.8);
      await selected(page, k, 2);
      await bar(page, k.bar).getByTestId("object-more").click();
      const gate = await hold(page, "object_off_roof");
      await setField(bar(page, k.bar).getByLabel(cs("place.cornerX")), 6.5);
      await expect.poll(gate.held).toBeGreaterThan(0);
      await mcp.call("delete_items", { id, items: [{ kind: k.mcp, index: 1 }], summary: "Second out." });
      await expect(review(page)).toBeVisible();
      gate.release();
      await expect(app.toasts().filter({ hasText: cs("editor.actionStale") })).toHaveCount(1);
      await app.saved();
      const p = await loadProject(id);
      expect(xs(p, k.list)).toEqual([2, 8]);
      expect(p[k.list].map(width)).toEqual([0.6, 0.6]);
    });
  }

  for (const who of ["the AI", "the user"] as const) {
    test(`arrow steps stay with their window when ${who} deletes an earlier one`, async ({ app, page, mcp }) => {
      const id = await open(app, `Šipky ${who}`, KINDS[1]);
      const first = await planMap(page).then((m) => m(2.3, 1.8));
      await clickPlan(page, 5.3, 1.8);
      await selected(page, KINDS[1], 2);
      const gate = await hold(page, "object_off_roof");
      await page.keyboard.press("Shift+ArrowUp");
      await page.keyboard.press("ArrowUp");
      await expect.poll(gate.held).toBeGreaterThan(0);
      if (who === "the AI") {
        await mcp.call("delete_items", { id, items: [{ kind: "window", index: 0 }], summary: "First out." });
        await expect(review(page)).toBeVisible();
      } else {
        await page.mouse.click(first.x, first.y);
        await selected(page, KINDS[1], 1);
        await page.keyboard.press("Delete");
        await expect(bar(page, "opening.window")).toHaveCount(0);
      }
      gate.release();
      const p = await waitForProject(id, (p) => p.windows.length === 2 && p.windows.some((w: any) => Math.abs(w.y - 2.05) < 1e-6));
      expect(p.windows.map((w: any) => [w.x, +w.y.toFixed(2)])).toEqual([[5, 2.05], [8, 1.5]]);
    });
  }
});

test.describe("SEQ-03: Undo and Redo keep the selection on its object", () => {
  for (const k of KINDS) {
    test(`${k.key}: after Undo of another one's delete, Delete removes the one selected`, async ({ app, page }) => {
      const id = await open(app, `Zpět ${k.key}`, k);
      await clickPlan(page, 2.3, 1.8);
      await selected(page, k, 1);
      await page.keyboard.press("Delete");
      await waitForProject(id, (p) => p[k.list].length === 2);
      await clickPlan(page, 5.3, 1.8);
      await selected(page, k, 1);
      await page.keyboard.press("Control+z");
      await waitForProject(id, (p) => p[k.list].length === 3);
      await selected(page, k, 2);
      await page.keyboard.press("Delete");
      const p = await waitForProject(id, (p) => p[k.list].length === 2);
      expect(xs(p, k.list)).toEqual([2, 8]);
    });
  }

  test("after Redo of another one's delete, a typed width goes to the one selected", async ({ app, page }) => {
    const id = await open(app, "Znovu", KINDS[1]);
    await clickPlan(page, 2.3, 1.8);
    await selected(page, KINDS[1], 1);
    await page.keyboard.press("Delete");
    await waitForProject(id, (p) => p.windows.length === 2);
    await page.keyboard.press("Control+z");
    await waitForProject(id, (p) => p.windows.length === 3);
    await clickPlan(page, 5.3, 1.8);
    await selected(page, KINDS[1], 2);
    await page.keyboard.press("Control+Shift+z");
    await waitForProject(id, (p) => p.windows.length === 2);
    await selected(page, KINDS[1], 1);
    await setField(bar(page, "opening.window").getByLabel(cs("opening.width")).first(), 1);
    const p = await waitForProject(id, (p) => p.windows.some((w: any) => w.width === 1));
    expect(p.windows.map((w: any) => [w.x, w.width])).toEqual([[5, 1], [8, 0.78]]);
  });

  test("a wall of another building stays selected when Undo brings a building back", async ({ app, page }) => {
    const id = await createExample("gable", "Dvě budovy");
    const p = await loadProject(id);
    const b = JSON.parse(JSON.stringify(p.parts[0]));
    b.name = "B";
    b.edges.forEach((e: any) => (e.start.x += 20));
    p.parts.push(b);
    await bridge("save_project", { id, project: p });
    await openEditor(app, "Dvě budovy");
    await selectWall(page, 0);
    await tool(page, "tool.deletePart").click();
    await waitForProject(id, (p) => p.parts.length === 1);
    await selectWall(page, 0);
    const startX = bar(page, "def.title").getByLabel(cs("edge.startX"));
    const x = await startX.inputValue();
    await page.keyboard.press("Control+z");
    await waitForProject(id, (p) => p.parts.length === 2);
    await expect(startX).toHaveValue(x);
  });
});

test("SEQ-04: Undo of an AI edit merged in during a save is a logged revert", async ({ app, page, mcp }) => {
  const id = await open(app, "Sloučeno", null);
  const pitch = (await loadProject(id)).parts[0].edges[2].pitch_deg;
  await selectWall(page, 0);
  const gate = await holdBefore(page, "save_project_checked");
  await setField(bar(page, "def.title").getByLabel(cs("edge.overhang")).first(), 0.8);
  await expect.poll(gate.held).toBeGreaterThan(0);
  await mcp.call("update_edges", { id, changes: [{ index: 2, pitch_deg: 33 }], summary: "Pitch 33 on wall 3." });
  gate.release();
  await waitForProject(id, (p) => p.parts[0].edges[0].overhang === 0.8 && p.parts[0].edges[2].pitch_deg === 33);
  await app.saved();
  await page.keyboard.press("Escape");
  await tool(page, "editor.undo").click();
  const p = await waitForProject(id, (p) => p.parts[0].edges[2].pitch_deg === pitch);
  expect(p.parts[0].edges[0].overhang).toBe(0.8);
  await expect.poll(async () => (await entries(id)).filter((a) => a.summary === "Pitch 33 on wall 3." && !a.undone).length).toBe(0);
  await app.saved();
  // And Redo puts it back, logged too.
  await tool(page, "editor.redo").click();
  await waitForProject(id, (p) => p.parts[0].edges[2].pitch_deg === 33 && p.parts[0].edges[0].overhang === 0.8);
});

test("SEQ-04: Undo of an AI value merged over the user's brings the user's back, saved, with the revert logged", async ({ app, page, mcp }) => {
  const id = await open(app, "Sloučeno stejné", null);
  await selectWall(page, 0);
  const gate = await holdBefore(page, "save_project_checked");
  await setField(bar(page, "def.title").getByLabel(cs("edge.pitch")).first(), 30);
  await expect.poll(gate.held).toBeGreaterThan(0);
  await mcp.call("update_edges", { id, changes: [{ index: 0, pitch_deg: 41 }], summary: "Pitch 41." });
  gate.release();
  await expect(bar(page, "def.title").getByLabel(cs("edge.pitch")).first()).toHaveValue("41");
  await app.saved();
  await tool(page, "editor.undo").click();
  await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === 30);
  expect((await entries(id)).filter((a) => a.summary === "Pitch 41." && !a.undone)).toHaveLength(0);
  await app.saved();
  // One more Undo is the user's own step.
  await tool(page, "editor.undo").click();
  await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === 40);
});

test.describe("EDUI-05: Delete asks once", () => {
  test("a building: a second press while the question is open does nothing", async ({ app, page }) => {
    const id = await createExample("gable", "Jedna otázka");
    const p = await loadProject(id);
    const b = JSON.parse(JSON.stringify(p.parts[0]));
    b.edges.forEach((e: any) => (e.start.x += 20));
    p.parts.push(b);
    await bridge("save_project", { id, project: p });
    await openEditor(app, "Jedna otázka");
    await selectWall(page, 0);
    const answer = await manualConfirm(page);
    const asked: string[] = [];
    page.on("request", (r) => (r.postData() ?? "").includes('"op":"towers_removed_by"') && asked.push(r.url()));
    const del = tool(page, "tool.deletePart");
    await del.click();
    await expect.poll(async () => (await app.dialogs()).length).toBe(1);
    await del.click();
    await answer(false);
    // The question is over: a new press asks again, and is the second question.
    await del.click();
    await expect.poll(async () => (await app.dialogs()).length).toBe(2);
    expect(asked).toHaveLength(2);
    await answer(true);
    await waitForProject(id, (p) => p.parts.length === 1);
    expect(await app.dialogs()).toHaveLength(2);
  });

  test("a dormer: a second Delete key while the question is open does nothing", async ({ app, page, mcp }) => {
    const id = await createExample("gable", "Vikýř otázka");
    await openEditor(app, "Vikýř otázka");
    await mcp.call("add_dormer", { id, kind: "gable", start: [4.5, 1], summary: "Dormer." });
    await expect(review(page)).toBeVisible();
    const d = (await loadProject(id)).dormers[0];
    const s = d.edges[0].start;
    await clickPlan(page, (s.x + d.end.x) / 2, (s.y + d.end.y) / 2 + 0.4);
    await expect(bar(page, "dormer.title").first()).toBeVisible();
    const answer = await manualConfirm(page);
    const asked: string[] = [];
    page.on("request", (r) => (r.postData() ?? "").includes('"op":"removed_with_dormer"') && asked.push(r.url()));
    await page.keyboard.press("Delete");
    await expect.poll(async () => (await app.dialogs()).length).toBe(1);
    await page.keyboard.press("Delete");
    await answer(false);
    await page.keyboard.press("Delete");
    await expect.poll(async () => (await app.dialogs()).length).toBe(2);
    expect(asked).toHaveLength(2);
  });
});

test.describe("EDUI-06: Ctrl+D pressed twice quickly", () => {
  test("a tower: makes two copies", async ({ app, page, mcp }) => {
    const id = await createExample("gable", "Dvakrát věž");
    await openEditor(app, "Dvakrát věž");
    await mcp.call("set_tower", { id, preset: "pyramid", center: [-6, 4], width: 2, base_height: 0, summary: "Tower." });
    await expect(review(page)).toBeVisible();
    await clickPlan(page, -6, 4.4);
    await expect(page.getByTestId("tower-bar")).toBeVisible();
    await page.keyboard.press("Control+d");
    await page.keyboard.press("Control+d");
    const p = await waitForProject(id, (p) => p.towers.length === 3);
    expect(new Set(p.towers.map((w: any) => w.center.x)).size).toBe(3);
    await app.saved();
    await expect(app.toasts()).toHaveCount(0);
  });

  for (const k of [KINDS[0], KINDS[1]]) {
    test(`${k.key}: makes two copies side by side, without a notice`, async ({ app, page }) => {
      const id = await open(app, `Dvakrát ${k.key}`, null, { [k.list]: [k.make(2)] });
      await clickPlan(page, 2.3, 1.8);
      await selected(page, k, 1);
      const gate = await hold(page, "object_off_roof");
      await page.keyboard.press("Control+d");
      await page.keyboard.press("Control+d");
      await expect.poll(gate.held).toBeGreaterThan(0);
      gate.release();
      const p = await waitForProject(id, (p) => p[k.list].length === 3);
      const [a, b, c] = xs(p, k.list);
      expect(+(b - a).toFixed(2)).toBe(+(c - b).toFixed(2));
      expect(b).toBeGreaterThan(a);
      await app.saved();
      await expect(app.toasts()).toHaveCount(0);
      await selected(page, k, 3);
    });
  }
});

test.describe("ERR-09, ERRUI-12: the notice of a failed calculation", () => {
  /** Holds the calculation of the job with pitch 41 until released; it then fails. */
  async function failing(page: Page) {
    let open!: () => void;
    const gate = new Promise<void>((r) => (open = r));
    let n = 0;
    await page.route("**/calc", async (route) => {
      if (!(route.request().postData() ?? "").includes('"pitch_deg":41')) return route.continue();
      n++;
      await gate;
      await route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ err: { code: "internal", detail: "test" } }) }).catch(() => {});
    });
    return { release: open, held: () => n };
  }
  const failure = (app: any) => app.toasts().filter({ hasText: cs("err.action.calc") });
  const pitchField = (page: Page) => bar(page, "def.title").getByLabel(cs("edge.pitch")).first();

  test("an overtaken calculation that fails says nothing", async ({ app, page }) => {
    await open(app, "Stará chyba", null);
    await selectWall(page, 0);
    const old = await failing(page);
    await setField(pitchField(page), 41);
    await expect.poll(old.held).toBeGreaterThan(0);
    await setField(pitchField(page), 42);
    await expect.poll(() => shownArea(page)).toBeGreaterThan(0);
    await app.saved();
    const answered = page.waitForResponse((r) => r.url().endsWith("/calc"));
    old.release();
    await answered;
    await noToast(failure(app), 800, "the notice of an overtaken calculation");
    app.errors.length = 0;
  });

  test("the notice goes away with the job, and none comes after it was left", async ({ app, page }) => {
    await open(app, "Chyba zakázky", null);
    await selectWall(page, 0);
    const one = await failing(page);
    one.release();
    await setField(pitchField(page), 41);
    await expect(failure(app)).toHaveCount(1);
    await app.saved();
    await page.getByRole("button", { name: cs("editor.back") }).click();
    await expect(page.getByRole("row").filter({ hasText: "Chyba zakázky" }).first()).toBeVisible();
    await expect(failure(app)).toHaveCount(0, { timeout: 1000 });
    // Opened again, its first calculation fails only after the job was left.
    await page.unroute("**/calc");
    const late = await failing(page);
    await app.openJob("Chyba zakázky");
    await expect.poll(late.held).toBeGreaterThan(0);
    await page.getByRole("button", { name: cs("editor.back") }).click();
    await expect(page.getByRole("row").filter({ hasText: "Chyba zakázky" }).first()).toBeVisible();
    late.release();
    await noToast(failure(app), 800, "the notice of a job that was left");
    app.errors.length = 0;
  });
});
