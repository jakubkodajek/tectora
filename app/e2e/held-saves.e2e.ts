// Saves that carry several edits, and what Tectora says when it cannot read
// or write a job's change log, review or check (review 2026-12-27 ERR-007,
// ERR-002, DATA-004, GAP-ERR-003; hunt 2026-12-29-ban-point-walls BAN-01).
import fs from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";
import { bar, openEditor, planMap, selectWall, setField, tool } from "./editor";
import { LIBRARY_DIR } from "./env";
import { type App, bridge, createExample, expect, loadProject, scratchFile, test, waitForProject, writeOldJob } from "./fixtures";
import { cs } from "./i18n";

const review = (page: Page) => page.locator(".review");
const saveFailed = (page: Page) => page.locator(".statusbar .save-failed");
const def = (page: Page) => bar(page, "def.title");

/** What a save sent: the walls of building 1 and how many steps came with it. */
type Sent = { walls: number; steps: number };

/** Answers every save with `err()`, or lets it through where that is null; keeps what was sent. */
async function gateSaves(page: Page, err: (sent: Sent) => { code: string; detail: string } | null): Promise<Sent[]> {
  const all: Sent[] = [];
  await page.route(/\/save_project(_checked)?$/, async (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}");
    const sent = { walls: body.project.parts[0].edges.length, steps: body.steps?.length ?? 0 };
    all.push(sent);
    const e = err(sent);
    await (e ? route.fulfill({ json: { err: e } }) : route.continue());
  });
  return all;
}

/** The errors of the answers a test made up are logged; nothing else is. */
function onlyErrorsOf(app: App, text: string) {
  expect(app.errors.filter((e) => !e.includes(text))).toEqual([]);
  app.errors.length = 0;
}

/** Moves the building of wall `wall` (over all buildings) by the transform dialog. */
async function moveBuilding(page: Page, wall: number, label: number, dx: number) {
  await selectWall(page, wall, label);
  await tool(page, "tool.transform").click();
  const dlg = page.getByRole("dialog", { name: cs("xf.title") });
  await setField(dlg.getByLabel(cs("xf.dx")), dx);
  await dlg.getByRole("button", { name: cs("common.ok") }).click();
  await expect(dlg).toHaveCount(0);
}

async function dragCorner(page: Page, from: { x: number; y: number }, dx: number, dy: number) {
  const at = await planMap(page);
  const [a, b] = [at(from.x, from.y), at(from.x + dx, from.y + dy)];
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2);
  await page.mouse.move(b.x, b.y);
  await page.mouse.up();
}

const DISK = { code: "io", detail: "e2e: disk unavailable" };

/** An L, 10 x 10 m, with a roof window near its corner (10, 0): with that corner deleted half of it is off the roof. */
async function windowByTheCorner(name: string): Promise<string> {
  const id = await createExample("hip", name);
  const p = await loadProject(id);
  const wall = p.parts[0].edges[0];
  p.parts[0].edges = [[0, 0], [10, 0], [10, 6], [6, 6], [6, 10], [0, 10]].map(([x, y]) => ({ ...wall, start: { x, y }, pitch_deg: 35, eave_height: 3, overhang: 0.5 }));
  p.windows = [{ x: 4, y: 1.45, width: 0.8, height: 0.8 }];
  await bridge("save_project", { id, project: p });
  return id;
}

test.describe("several edits in one save (ERR-007)", () => {
  test("a corner deleted and the building moved after a failed save are saved together", async ({ app, page }) => {
    const id = await windowByTheCorner("Dva zásahy");
    await openEditor(app, "Dva zásahy");
    let broken = true;
    const sent = await gateSaves(page, () => (broken ? DISK : null));
    await selectWall(page, 1);
    await def(page).getByRole("button", { name: cs("edge.deleteVertex"), exact: true }).click();
    await expect(saveFailed(page)).toBeVisible();
    onlyErrorsOf(app, DISK.detail);
    expect((await loadProject(id)).parts[0].edges).toHaveLength(6);
    broken = false;
    await moveBuilding(page, 0, 1, 7);
    const p = await waitForProject(id, (p) => p.parts[0].edges.length === 5);
    expect(p.parts[0].edges[0].start.x).toBeCloseTo(7, 6);
    expect(p.windows[0].x).toBeCloseTo(11, 6);
    await app.saved();
    await expect(saveFailed(page)).toHaveCount(0);
    onlyErrorsOf(app, DISK.detail);
    // The next save starts from this one.
    const before = sent.length;
    await selectWall(page, 0);
    await setField(def(page).getByLabel(cs("edge.overhang")), 0.6);
    await waitForProject(id, (p) => p.parts[0].edges[0].overhang === 0.6);
    expect(sent.slice(before)).toEqual([{ walls: 5, steps: 0 }]);
  });

  test("an edit no save takes alone still shows the refusal with Undo, judged once with its steps", async ({ app, page }) => {
    const id = await createExample("hip", "Odmítnuto");
    await openEditor(app, "Odmítnuto");
    const refusal = { code: "out_of_range", detail: "objects_overlap: e2e: two objects on one place" };
    let answer: typeof DISK | null = DISK;
    const sent = await gateSaves(page, () => answer);
    const overhang = def(page).getByLabel(cs("edge.overhang"));
    await selectWall(page, 0);
    await setField(overhang, 0.8);
    await expect(saveFailed(page)).toBeVisible();
    onlyErrorsOf(app, DISK.detail);
    // A save that failed for the disk is not sent again with steps.
    expect(sent.map((s) => s.steps)).toEqual([0]);
    await app.toasts().getByRole("button", { name: cs("common.close") }).click();
    await expect(app.toasts()).toHaveCount(0);
    answer = refusal;
    await setField(overhang, 0.9);
    const undo = page.getByTestId("save-failed-undo");
    await expect(undo).toBeVisible();
    // Once as one write, then with the state between the two edits.
    await expect.poll(() => sent.map((s) => s.steps > 0)).toEqual([false, false, true]);
    await expect(app.toasts().filter({ hasText: cs("err.action.save") })).toHaveCount(1);
    onlyErrorsOf(app, refusal.detail);
    answer = null;
    await undo.click();
    await app.saved();
    expect((await loadProject(id)).parts[0].edges[0].overhang).toBe(0.8);
  });

  test("a direction change put back with Undo stays when the building is moved and a corner dragged in the same save (BAN-01)", async ({ app, page }) => {
    const id = await createExample("hip", "Zpět a dál");
    const p0 = await loadProject(id);
    p0.parts[0].edges.splice(1, 0, { ...structuredClone(p0.parts[0].edges[1]), direction_rad: Math.PI / 4 });
    writeOldJob(id, p0);
    await openEditor(app, "Zpět a dál");
    await selectWall(page, 1);
    await def(page).getByRole("button", { name: cs("edge.deleteMarker") }).click();
    await waitForProject(id, (p) => p.parts[0].edges.length === 4);
    await app.saved();
    // Undo and the move wait for the last edit's save.
    let broken = true;
    await gateSaves(page, () => (broken ? DISK : null));
    await tool(page, "editor.undo").click();
    await expect(page.locator(".view .wrap > svg g.edge")).toHaveCount(5);
    await moveBuilding(page, 0, 1, 1);
    await expect(saveFailed(page)).toBeVisible();
    onlyErrorsOf(app, DISK.detail);
    broken = false;
    const c = p0.parts[0].edges[3].start;
    await dragCorner(page, { x: c.x + 1, y: c.y }, 1, 0.5);
    const p = await waitForProject(id, (p) => p.parts[0].edges.length === 5);
    const es = p.parts[0].edges;
    expect(es[1].direction_rad).toBe(Math.PI / 4);
    expect(es[0].start.x).toBeCloseTo(p0.parts[0].edges[0].start.x + 1, 6);
    expect(es[3].start.x).toBeCloseTo(c.x + 2, 1);
    expect(es[3].start.y).toBeCloseTo(c.y + 0.5, 1);
    await app.saved();
    onlyErrorsOf(app, DISK.detail);
  });
});

/** The save state once no save is on its way: saved or not. */
const settled = (page: Page) => expect(page.locator(".statusbar .save")).toHaveText(new RegExp(`${cs("editor.saved")}|${cs("editor.saveFailed")}`));

/** What the saves brought back from Undo and Redo, and how many the core refused; every save goes to the core. */
async function watchSaves(page: Page) {
  const seen = { restored: [] as any[], refused: 0, answered: 0 };
  await page.route("**/save_project_checked", async (route) => {
    seen.restored.push(JSON.parse(route.request().postData() ?? "{}").restored);
    const answer = await route.fetch();
    if ((await answer.json()).err) seen.refused++;
    await route.fulfill({ response: answer });
    seen.answered++;
  });
  return seen;
}

/** Runs `act` and waits until the save it starts is answered and the editor has settled. */
async function saves(page: Page, seen: { answered: number }, act: () => Promise<void>) {
  const before = seen.answered;
  await act();
  await expect.poll(() => seen.answered).toBeGreaterThan(before);
  await settled(page);
}

test.describe("an edit the core refuses stays refused (INP-007, review 2026-12-30 ARCH-001)", () => {
  const OFF = "object_off_roof";

  /**
   * The L with its window made 9 m wide. The checks before the edit do not
   * answer, so it is made and the save judges it: the core refuses it.
   */
  async function refusedEdit(app: App, page: Page, name: string) {
    const id = await windowByTheCorner(name);
    await openEditor(app, name);
    const before = await loadProject(id);
    await page.route("**/check_windows", (r) => r.fulfill({ json: { err: { code: "too_complex" } } }));
    await page.route("**/object_off_roof", (r) => r.fulfill({ json: { err: { code: "too_complex" } } }));
    const seen = await watchSaves(page);
    await page.locator("path.opening.window").click();
    const width = bar(page, "opening.window").getByLabel(cs("opening.width"));
    await saves(page, seen, () => setField(width, 9));
    await expect(saveFailed(page)).toBeVisible();
    expect(seen.refused).toBeGreaterThan(0);
    expect((await loadProject(id)).windows).toEqual(before.windows);
    onlyErrorsOf(app, OFF);
    return { id, before, seen };
  }

  /** The save now is refused as the first one was, and the file is as it was. */
  async function stillRefused(app: App, page: Page, id: string, before: any) {
    expect((await loadProject(id)).windows, "the file").toEqual(before.windows);
    await expect(saveFailed(page)).toBeVisible();
    onlyErrorsOf(app, OFF);
  }

  test("after Undo and Redo", async ({ app, page }) => {
    const { id, before, seen } = await refusedEdit(app, page, "Zpět a znovu");
    await saves(page, seen, () => page.getByTestId("save-failed-undo").click());
    await app.saved();
    await saves(page, seen, () => tool(page, "editor.redo").click());
    await stillRefused(app, page, id, before);
    // Undo still frees it.
    await saves(page, seen, () => page.getByTestId("save-failed-undo").click());
    await app.saved();
    expect((await loadProject(id)).windows).toEqual(before.windows);
  });

  test("after one more edit and Undo of that one", async ({ app, page }) => {
    const { id, before, seen } = await refusedEdit(app, page, "Ještě jeden zásah");
    await selectWall(page, 0);
    await saves(page, seen, () => setField(def(page).getByLabel(cs("edge.overhang")), 0.7));
    await expect(saveFailed(page)).toBeVisible();
    await saves(page, seen, () => page.getByTestId("save-failed-undo").click());
    await stillRefused(app, page, id, before);
    expect((await loadProject(id)).parts).toEqual(before.parts);
  });
});

test("a save after Undo brings along the state that comes back, whole (INP-005, INP-007, #128, #129)", async ({ app, page }) => {
  const id = await windowByTheCorner("Celý stav");
  const p0 = await loadProject(id);
  p0.material_names = ["", "", "", "", "", "Zinek"];
  writeOldJob(id, p0);
  const opened = await loadProject(id);
  await openEditor(app, "Celý stav");
  const seen = await watchSaves(page);
  await page.locator("path.opening.window").click();
  await saves(page, seen, () => page.keyboard.press("Delete"));
  expect((await loadProject(id)).windows ?? []).toEqual([]);
  expect(seen.restored).toEqual([null]);
  await saves(page, seen, () => tool(page, "editor.undo").click());
  await app.saved();
  const back = seen.restored.at(-1);
  expect(back.states).toHaveLength(1);
  expect(back.states[0]).toMatchObject({ parts: opened.parts, windows: opened.windows, material_names: opened.material_names });
  expect((await loadProject(id)).windows).toEqual(opened.windows);
  // Saved: the next save brings nothing.
  await selectWall(page, 0);
  await saves(page, seen, () => setField(def(page).getByLabel(cs("edge.overhang")), 0.7));
  expect(seen.restored.at(-1)).toBeNull();
});

test("Undo to a step between two saves is saved with the object the file held before (INP-005)", async ({ app, page }) => {
  const id = await windowByTheCorner("Mezi uloženími");
  const old = await loadProject(id);
  // Half off the roof, as a job saved before that rule.
  old.windows = [{ x: 4, y: -0.9, width: 0.8, height: 0.8 }];
  writeOldJob(id, old);
  await openEditor(app, "Mezi uloženími");
  let broken = true;
  await gateSaves(page, () => (broken ? DISK : null));
  await selectWall(page, 3);
  await setField(def(page).getByLabel(cs("edge.overhang")), 0.8);
  await expect(saveFailed(page)).toBeVisible();
  onlyErrorsOf(app, DISK.detail);
  // The window deleted: both edits go out in one save.
  broken = false;
  await page.locator("path.opening.window").click();
  await page.keyboard.press("Delete");
  await waitForProject(id, (p) => !p.windows?.length && p.parts[0].edges[3].overhang === 0.8);
  await app.saved();
  await tool(page, "editor.undo").click();
  await waitForProject(id, (p) => p.windows?.length === 1);
  await app.saved();
  const p = await loadProject(id);
  expect(p.windows).toEqual(old.windows);
  expect(p.parts[0].edges[3].overhang).toBe(0.8);
});

test("Undo to a step between two saves brings back an object that went along with its building (INP-007, R2-5)", async ({ app, page }) => {
  const id = await windowByTheCorner("Okno zpět");
  await openEditor(app, "Okno zpět");
  let broken = true;
  await gateSaves(page, () => (broken ? DISK : null));
  await selectWall(page, 1);
  await def(page).getByRole("button", { name: cs("edge.deleteVertex"), exact: true }).click();
  await expect(saveFailed(page)).toBeVisible();
  await moveBuilding(page, 0, 1, 7);
  await settled(page);
  onlyErrorsOf(app, DISK.detail);
  // The window deleted: the three edits go out in one save.
  await page.locator("path.opening.window").click();
  broken = false;
  await page.keyboard.press("Delete");
  await waitForProject(id, (p) => !p.windows?.length && p.parts[0].edges.length === 5);
  await app.saved();
  await tool(page, "editor.undo").click();
  await expect(page.locator("path.opening.window")).toHaveCount(1);
  await settled(page);
  expect(app.errors, "the save of Undo").toEqual([]);
  const p = await waitForProject(id, (p) => p.windows?.length === 1);
  await app.saved();
  expect(p.windows[0].x).toBeCloseTo(11, 6);
  expect(p.parts[0].edges).toHaveLength(5);
  expect(p.parts[0].edges[0].start.x).toBeCloseTo(7, 6);
});

test.describe("held edits and an AI's write in between (INP-007, R2-6)", () => {
  /** The user's corner 2 deleted, then the building moved by 7 m; no save goes through. */
  async function cutAndMove(app: App, page: Page) {
    await selectWall(page, 1);
    await def(page).getByRole("button", { name: cs("edge.deleteVertex"), exact: true }).click();
    await expect(saveFailed(page)).toBeVisible();
    await moveBuilding(page, 0, 1, 7);
    await settled(page);
    onlyErrorsOf(app, DISK.detail);
  }

  /** The disk works again after the AI's write: both are in the file, and nobody is told of an edit that was not made. */
  async function bothSaved(app: App, page: Page, id: string) {
    // The AI tab opens once the outside write is merged. No save goes out by
    // itself after a disk error, so Retry stays there until it is pressed.
    await expect(page.locator("[role=tab]").filter({ hasText: cs("dock.ai") })).toHaveAttribute("aria-selected", "true");
    await expect(review(page)).toBeVisible();
    await page.locator(".statusbar .save").getByRole("button", { name: cs("err.retry") }).click();
    await app.saved();
    await expect(app.toasts().filter({ hasText: cs("merge.notMade.title") })).toHaveCount(0);
    const p = await loadProject(id);
    expect(p.parts[0].edges[0].start.x, "the user's move").toBeCloseTo(7, 6);
    expect(p.windows[0].x, "the window went along").toBeCloseTo(11, 6);
    onlyErrorsOf(app, DISK.detail);
    return p;
  }

  /** The AI's overhang of wall 4, which starts at (6, 6), is on that wall. */
  function hasTheAisOverhang(p: any) {
    const ai = p.parts[0].edges.filter((e: any) => e.overhang === 0.7);
    expect(ai, "the AI's overhang").toHaveLength(1);
    expect(ai[0].start.x).toBeCloseTo(13, 6);
    expect(ai[0].start.y).toBeCloseTo(6, 6);
  }

  test("a corner deleted and the building moved, the AI wrote a note", async ({ app, page, mcp }) => {
    const id = await windowByTheCorner("Poznámka a posun");
    await openEditor(app, "Poznámka a posun");
    let broken = true;
    await gateSaves(page, () => (broken ? DISK : null));
    await cutAndMove(app, page);
    await mcp.call("update_job", { id, notes: "Od AI", summary: "Poznámka od AI" });
    broken = false;
    const p = await bothSaved(app, page, id);
    expect(p.parts[0].edges, "the user's deleted corner").toHaveLength(5);
    expect(p.notes).toBe("Od AI");
  });

  // Not both: where the number of walls changed on one side the outside list
  // of walls is taken whole (merge.ts), and the user is told to make the edit
  // again (decision of 2026-12-30).
  test("a corner deleted while the AI changed another wall is not made: said, and nothing half-merged", async ({ app, page, mcp }) => {
    const id = await windowByTheCorner("Bez rohu a posun");
    const opened = await loadProject(id);
    await openEditor(app, "Bez rohu a posun");
    let broken = true;
    await gateSaves(page, () => (broken ? DISK : null));
    await cutAndMove(app, page);
    await expect(page.locator(".view .wrap > svg g.edge")).toHaveCount(5);
    await mcp.call("update_edges", { id, changes: [{ index: 3, overhang: 0.7 }], summary: "Přesah stěny 4" });
    const outside = await loadProject(id);
    const walls = structuredClone(opened.parts[0].edges);
    walls[3].overhang = 0.7;
    expect(outside.parts[0].edges, "the stored walls with the AI's change").toEqual(walls);
    // The outside write alone settles it, with no save: the disk is still broken.
    await expect(app.toasts().filter({ hasText: cs("merge.notMade.title") })).toHaveCount(1);
    await expect(review(page)).toBeVisible();
    await app.saved();
    broken = false;
    expect(await loadProject(id), "the file").toEqual(outside);
    // The editor shows the file, and its next save starts from there.
    await expect(page.locator(".view .wrap > svg g.edge")).toHaveCount(6);
    await expect(page.locator("path.opening.window")).toHaveCount(1);
    await selectWall(page, 3);
    const overhang = def(page).getByLabel(cs("edge.overhang"));
    await expect(overhang).toHaveValue("0,7");
    await setField(overhang, 0.8);
    walls[3].overhang = 0.8;
    const p = await waitForProject(id, (p) => p.parts[0].edges[3].overhang === 0.8);
    await app.saved();
    expect(p.parts[0].edges, "no move or deleted corner comes back").toEqual(walls);
    expect(p.windows).toEqual(opened.windows);
    onlyErrorsOf(app, DISK.detail);
  });

  test("a corner dragged and the building moved, the AI changed another wall", async ({ app, page, mcp }) => {
    const id = await windowByTheCorner("Roh a posun");
    await openEditor(app, "Roh a posun");
    let broken = true;
    await gateSaves(page, () => (broken ? DISK : null));
    await dragCorner(page, { x: 10, y: 0 }, 0, 5);
    await expect(saveFailed(page)).toBeVisible();
    await moveBuilding(page, 0, 1, 7);
    await settled(page);
    onlyErrorsOf(app, DISK.detail);
    await mcp.call("update_edges", { id, changes: [{ index: 3, overhang: 0.7 }], summary: "Přesah stěny 4" });
    broken = false;
    const p = await bothSaved(app, page, id);
    expect(p.parts[0].edges).toHaveLength(6);
    expect(p.parts[0].edges[1].start.y, "the user's corner").toBeCloseTo(5, 1);
    hasTheAisOverhang(p);
  });
});

test.describe("held edits whose own save meets an AI's write (INP-007)", () => {
  /**
   * The corner deleted and the building moved with the disk broken, then
   * `ai` writes. The editor cannot read that write yet (its reading is held),
   * so Retry sends the edits over it and the save answers with the conflict.
   * Resolves once that save has settled; `read` lets the editor read the file.
   */
  async function retryBeforeReading(app: App, page: Page, id: string, ai: () => Promise<unknown>) {
    let broken = true;
    const answers: string[] = [];
    await page.route("**/save_project_checked", async (route) => {
      if (broken) return route.fulfill({ json: { err: DISK } });
      const answer = await route.fetch();
      const body = await answer.json();
      answers.push(body.ok?.status ?? body.err.code);
      await route.fulfill({ response: answer });
    });
    await selectWall(page, 1);
    await def(page).getByRole("button", { name: cs("edge.deleteVertex"), exact: true }).click();
    await expect(saveFailed(page)).toBeVisible();
    await moveBuilding(page, 0, 1, 7);
    await settled(page);
    onlyErrorsOf(app, DISK.detail);
    let read = () => {};
    const readable = new Promise<void>((done) => (read = done));
    let asked = 0;
    await page.route("**/load_project", async (route) => {
      asked++;
      await readable;
      await route.continue();
    });
    await ai();
    await expect.poll(() => asked, "the editor asks for the AI's write").toBeGreaterThan(0);
    broken = false;
    await page.locator(".statusbar .save").getByRole("button", { name: cs("err.retry") }).click();
    await expect.poll(() => answers, "the save met the AI's write").toContain("conflict");
    await app.saved();
    return { read, answers, file: await loadProject(id) };
  }

  const notMade = (app: App) => app.toasts().filter({ hasText: cs("merge.notMade.title") });

  test("both are saved where they go together", async ({ app, page, mcp }) => {
    const id = await windowByTheCorner("Konflikt s poznámkou");
    await openEditor(app, "Konflikt s poznámkou");
    const { read, answers, file } = await retryBeforeReading(app, page, id, () => mcp.call("update_job", { id, notes: "Od AI", summary: "Poznámka od AI" }));
    const both = (p: any) => {
      expect(p.notes, "the AI's note").toBe("Od AI");
      expect(p.parts[0].edges, "the user's deleted corner").toHaveLength(5);
      expect(p.parts[0].edges[0].start.x, "the user's move").toBeCloseTo(7, 6);
      expect(p.windows[0].x, "the window went along").toBeCloseTo(11, 6);
    };
    both(file);
    expect(answers.at(-1)).toBe("saved");
    // What the editor reads then changes nothing.
    read();
    await expect(review(page)).toBeVisible();
    await app.saved();
    await expect(notMade(app)).toHaveCount(0);
    await expect(page.locator(".view .wrap > svg g.edge")).toHaveCount(5);
    expect(await loadProject(id)).toEqual(file);
    onlyErrorsOf(app, "object_off_roof");
  });

  test("the user is told where they do not, and the AI's file stays whole", async ({ app, page, mcp }) => {
    const id = await windowByTheCorner("Konflikt se stěnou");
    await openEditor(app, "Konflikt se stěnou");
    let outside: any;
    const { read, file } = await retryBeforeReading(app, page, id, async () => {
      await mcp.call("update_edges", { id, changes: [{ index: 3, overhang: 0.7 }], summary: "Přesah stěny 4" });
      outside = await loadProject(id);
    });
    await expect(notMade(app)).toHaveCount(1);
    expect(file, "the file").toEqual(outside);
    read();
    await expect(review(page)).toBeVisible();
    await app.saved();
    await expect(notMade(app), "said once").toHaveCount(1);
    await expect(page.locator(".view .wrap > svg g.edge")).toHaveCount(6);
    expect(await loadProject(id)).toEqual(outside);
    onlyErrorsOf(app, "object_off_roof");
  });
});

for (const how of ["Retry", "the next edit"] as const) {
  test(`the notice of a failed save goes when ${how} saved the job`, async ({ app, page }) => {
    const id = await createExample("hip", "Oznámení");
    await openEditor(app, "Oznámení");
    let broken = true;
    await gateSaves(page, () => (broken ? DISK : null));
    await selectWall(page, 0);
    const overhang = def(page).getByLabel(cs("edge.overhang"));
    await setField(overhang, 0.8);
    const said = app.toasts().filter({ hasText: cs("err.action.save") });
    await expect(said).toHaveCount(1);
    onlyErrorsOf(app, DISK.detail);
    broken = false;
    if (how === "Retry") await page.locator(".statusbar .save").getByRole("button", { name: cs("err.retry") }).click();
    else await setField(overhang, 0.9);
    await app.saved();
    expect((await loadProject(id)).parts[0].edges[0].overhang).toBe(how === "Retry" ? 0.8 : 0.9);
    // Taken away by the save, long before its own 12 s are over.
    await expect(said).toHaveCount(0, { timeout: 2000 });
  });
}

test("a save whose check failed inside says that the edit is not saved, and offers Undo (GAP-ERR-003)", async ({ app, page }) => {
  const id = await createExample("hip", "Vnitřní chyba");
  await openEditor(app, "Vnitřní chyba");
  const inside = { code: "internal", detail: "e2e: the check failed" };
  let broken = true;
  await gateSaves(page, () => (broken ? inside : null));
  await selectWall(page, 0);
  const overhang = def(page).getByLabel(cs("edge.overhang"));
  const was = await overhang.inputValue();
  await setField(overhang, 0.9);
  await expect(saveFailed(page)).toBeVisible();
  await expect(app.toasts()).toHaveCount(1);
  await expect(app.toasts()).toContainText(cs("err.action.save"));
  await expect(app.toasts()).not.toContainText(cs("err.internal"));
  await expect(app.toasts()).toContainText(cs("err.save_internal"));
  await expect(overhang).toHaveValue("0,9");
  expect((await loadProject(id)).parts[0].edges[0].overhang).not.toBe(0.9);
  onlyErrorsOf(app, inside.detail);
  broken = false;
  await page.getByTestId("save-failed-undo").click();
  await app.saved();
  await selectWall(page, 0);
  await expect(overhang).toHaveValue(was);
});

test("while the change log cannot be read the editor keeps the review and says so once (ERR-002)", async ({ app, page, mcp }) => {
  const id = await createExample("hip", "Historie");
  await openEditor(app, "Historie");
  await mcp.call("update_edges", { id, changes: [{ index: 3, pitch_deg: 44 }], summary: "Strmější stěna 4" });
  await expect(review(page)).toBeVisible();
  // A folder in the log's place, as another program's lock would keep it.
  const log = path.join(LIBRARY_DIR, ".activity", `${id}.jsonl`);
  fs.renameSync(log, `${log}.aside`);
  fs.mkdirSync(log);
  await selectWall(page, 0);
  const overhang = def(page).getByLabel(cs("edge.overhang"));
  await setField(overhang, 0.8);
  await waitForProject(id, (p) => p.parts[0].edges[0].overhang === 0.8);
  // The editor's own save went through; the review is as it was.
  await app.saved();
  await page.locator("[role=tab]").filter({ hasText: cs("dock.ai") }).click();
  await expect(page.getByText(cs("history.unread"), { exact: true })).toBeVisible();
  const said = app.toasts().filter({ hasText: cs("review.unread") });
  await expect(said).toHaveCount(1);
  await setField(overhang, 0.9);
  await waitForProject(id, (p) => p.parts[0].edges[0].overhang === 0.9);
  await app.saved();
  await expect(review(page)).toBeVisible();
  await expect(said).toHaveCount(1);

  // The library does not call the job reviewed.
  await page.getByRole("button", { name: cs("editor.back") }).first().click();
  const row = page.getByRole("row").filter({ hasText: "Historie" });
  await expect(row.getByTestId("review-mark")).toHaveText(cs("lib.reviewUnread"));
  await expect(page.getByTestId("lib-review")).toContainText("1");

  // Readable again: the AI's change still waits, the user's edits are not its own.
  fs.rmdirSync(log);
  fs.renameSync(`${log}.aside`, log);
  app.errors.length = 0;
  const status = await bridge<any>("review_status", { id });
  expect(status).not.toBeNull();
  expect((await loadProject(id)).parts[0].edges[3].pitch_deg).toBe(44);
});

test("a review state that could not be written is said once, and again after a save that wrote it (DATA-004)", async ({ app, page }) => {
  const id = await createExample("hip", "Stav revize");
  await openEditor(app, "Stav revize");
  let failing = true;
  await page.route("**/save_project_checked", async (route) => {
    const answer = await route.fetch();
    const body = await answer.json();
    if (failing) body.ok.review_not_written = true;
    await route.fulfill({ response: answer, json: body });
  });
  await selectWall(page, 0);
  const save = async (overhang: number) => {
    await setField(def(page).getByLabel(cs("edge.overhang")), overhang);
    await waitForProject(id, (p) => p.parts[0].edges[0].overhang === overhang);
    await app.saved();
  };
  const said = app.toasts().filter({ hasText: cs("ai.live.baseline_not_written", { name: `.activity/${id}.baseline.json` }) });
  await save(0.7);
  await expect(said).toHaveCount(1);
  // The notice is closed by hand; the autosaves after it do not bring it back.
  await said.getByRole("button", { name: cs("common.close") }).click();
  await expect(said).toHaveCount(0);
  await save(0.8);
  await save(0.9);
  await expect(said).toHaveCount(0);
  failing = false;
  await save(0.8);
  await expect(said).toHaveCount(0);
  failing = true;
  await save(0.7);
  await expect(said).toHaveCount(1);
});

test("an imported job whose stored result was left out says so", async ({ app, page }) => {
  const id = await createExample("gable", "Od kolegy");
  const offer = await loadProject(id);
  offer.job = { ...offer.job, status: "offer" };
  // A time no calendar has.
  offer.result_snapshot = { engine_version: "0.9.0", taken_ms: 8_640_000_000_000_001, roof_area: 99, ridge_height: 5, lines_by_code: { T: 20 } };
  const file = scratchFile("Od kolegy.tectora", JSON.stringify(offer));
  await app.open();
  await app.answerFileDialog(file);
  await page.getByRole("button", { name: cs("home.importJob") }).click();
  await expect(app.toasts().filter({ hasText: cs("err.result_dropped") })).toBeVisible();
  // The job itself is in the library and opens.
  await expect(page.locator(".editor .statusbar")).toBeVisible();
});

// The preview has no files from the operating system: what the app's command
// `take_open_warnings` answers is made up here, `[{ name, warning }]`.
test("a file opened from the system whose stored result was left out says so, as an import does (INP-003)", async ({ app, page }) => {
  const id = await createExample("gable", "Poklepáním");
  let warnings: unknown[] = [{ name: "Poklepáním", warning: { code: "result_dropped", detail: "e2e: taken_ms" } }];
  let pending: string | null = id;
  await page.route("**/take_pending_open", async (r) => {
    await r.fulfill({ json: { ok: pending } });
    pending = null;
  });
  await page.route("**/take_open_warnings", async (r) => {
    await r.fulfill({ json: { ok: warnings } });
    warnings = [];
  });
  await app.open();
  await expect(page.locator(".editor .statusbar")).toBeVisible();
  const said = app.toasts().filter({ hasText: cs("err.result_dropped") });
  await expect(said).toHaveCount(1);
  await expect(said).toContainText(cs("snap.titleOf", { name: "Poklepáním" }));
});
