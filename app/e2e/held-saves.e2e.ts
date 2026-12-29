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
