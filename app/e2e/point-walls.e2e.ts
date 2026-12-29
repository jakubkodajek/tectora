// A job stored with a wall without length in a building (owner decision
// 2026-12-29: no edit brings one in, INP-007) stays editable. Hunt
// 2026-12-29-ban-point-walls: BAN-01 (Undo and an edit in one save), BAN-03
// (the corner under a direction change deleted).
import type { Page } from "@playwright/test";
import { bar, openEditor, selectWall } from "./editor";
import { createExample, expect, loadProject, test, waitForProject, writeOldJob } from "./fixtures";
import { cs } from "./i18n";

/** Job `id` stored with a direction change in the corner before wall 2, and one eave higher. */
async function storeDirectionChange(id: string) {
  const p = await loadProject(id);
  const es = p.parts[0].edges;
  es.splice(1, 0, { ...structuredClone(es[1]), direction_rad: Math.PI / 4 });
  es[2].eave_height = 3.2;
  writeOldJob(id, p);
}

/** The walls of each save the app sends, as [walls, walls that say a direction]. */
function watchSaves(page: Page): [number, number][] {
  const sent: [number, number][] = [];
  page.on("request", (r) => {
    if (!/save_project(_checked)?$/.test(r.url())) return;
    const es = JSON.parse(r.postData() ?? "{}").project?.parts?.[0]?.edges ?? [];
    sent.push([es.length, es.filter((e: any) => e.direction_rad != null).length]);
  });
  return sent;
}

test("an edit right after Undo of a deleted direction change is saved with it (BAN-01)", async ({ app, page }) => {
  const id = await createExample("hip", "Valba");
  await storeDirectionChange(id);
  await openEditor(app, "Valba");
  const def = bar(page, "def.title");
  await selectWall(page, 1);
  await def.getByRole("button", { name: cs("edge.deleteMarker") }).click();
  await waitForProject(id, (p) => p.parts[0].edges.length === 4);
  await expect(page.getByText(cs("editor.saved"), { exact: true }).first()).toBeVisible();
  await selectWall(page, 1);
  const all = def.getByRole("button", { name: cs("edge.heightAll"), exact: true });
  await expect(all).toBeEnabled();
  const sent = watchSaves(page);
  // Undo, and as soon as the plan shows the wall again the edit: both before
  // the save, which waits 0.5 s. "To all" gives the building new walls, where
  // a field changes the wall that Undo has just remembered.
  await all.evaluate(async (button) => {
    const walls = () => document.querySelectorAll(".view .wrap > svg g.edge").length;
    const had = walls();
    document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "z", code: "KeyZ", ctrlKey: true, bubbles: true, cancelable: true }));
    while (walls() === had) await new Promise((r) => requestAnimationFrame(r));
    (button as HTMLElement).click();
  });
  const eaves = (p: any) => new Set(p.parts[0].edges.map((e: any) => e.eave_height)).size;
  const p = await waitForProject(id, (p) => p.parts[0].edges.length === 5 && eaves(p) === 1);
  expect(p.parts[0].edges[1].direction_rad).toBe(Math.PI / 4);
  expect(sent[0], "Undo and the edit went in one save").toEqual([5, 1]);
  expect(sent).toHaveLength(1);
  await expect(app.toasts()).toHaveCount(0);
  await expect(page.getByText(cs("editor.saved"), { exact: true }).first()).toBeVisible();
  // The next edit is saved too.
  await selectWall(page, 3);
  await def.getByRole("radio", { name: cs("edge.gable") }).click();
  await waitForProject(id, (p) => p.parts[0].edges[3].pitch_deg === 90);
});

test("the corner of a direction change deleted takes the direction with it (BAN-03)", async ({ app, page }) => {
  const id = await createExample("hip", "Valba");
  await storeDirectionChange(id);
  await openEditor(app, "Valba");
  const def = bar(page, "def.title");
  // The wall after it starts in the same corner.
  await selectWall(page, 2);
  await expect(def.locator(".kind")).toHaveCount(0);
  await def.getByRole("button", { name: cs("edge.deleteVertex"), exact: true }).click();
  const p = await waitForProject(id, (p) => p.parts[0].edges.length < 5);
  expect(p.parts[0].edges.filter((e: any) => e.direction_rad != null)).toEqual([]);
  await expect(page.locator(".results")).not.toContainText(cs("res.warn.direction_change_stored", { n: 2 }));
  // The wall it leaves is an ordinary one in the bar.
  await selectWall(page, 1);
  await expect(def.locator(".kind")).toHaveCount(0);
});
