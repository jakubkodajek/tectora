// Guards for the audit of 2026-12-29, the editor's half: a breakdown asked
// for by a Workings tab that is gone (UI-001, issue #111), a chimney's top
// and its box typed one after the other (UI-002, issue #112), and the round
// roof's segment count out of range (issue #120).
// Waits are on a held route, the saved file or a shown value; no sleeps.
import type { Page } from "@playwright/test";
import { bar, clickPlan, openEditor, selectWall } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";
import { hold } from "./review";

const m2 = (v: number) => v.toFixed(2).replace(".", ",");
const pitchOf = (p: any) => p?.parts?.[0]?.edges?.[0]?.pitch_deg;
/** The core asked for a box's new corners (`reshape_opening`). */
const reshapes = (body: any) => body.request?.op === "reshape_opening";
const askedAt = (pitch: number) => (body: any) => pitchOf(body.project) === pitch;

/** Two frames after the page got the answer: what it does with it is on the screen. */
const settled = (page: Page) => page.evaluate(() => new Promise<void>((ok) => requestAnimationFrame(() => requestAnimationFrame(() => ok()))));

/** The answer to the breakdown asked for with `pitch`, once it is back in the page. */
const answered = (page: Page, pitch: number) =>
  page.waitForEvent("requestfinished", (r) => r.url().endsWith("/calc_breakdown") && askedAt(pitch)(JSON.parse(r.postData() ?? "{}")));

test.describe("UI-001: the answer a closed Workings tab still waits for changes nothing", () => {
  /** Opens Workings, whose breakdown is held, leaves it and gives the roof another pitch. */
  async function leftWaiting(page: Page, app: any, name: string) {
    const id = await createExample("gable", name);
    const was = pitchOf(await loadProject(id));
    expect(was).not.toBe(60);
    await openEditor(app, name);
    const first = await hold(page, "calc_breakdown", askedAt(was));
    await page.getByRole("tab", { name: cs("dock.job") }).click();
    await page.getByRole("tab", { name: cs("dock.breakdown") }).click();
    await expect.poll(first.held).toBe(1);
    await page.getByRole("tab", { name: cs("dock.job") }).click();
    await selectWall(page, 0);
    const pitch = bar(page, "def.title").getByLabel(cs("edge.pitch")).first();
    await pitch.fill("60");
    await pitch.press("Enter");
    const p = await waitForProject(id, (p) => pitchOf(p) === 60);
    const b = await bridge<any>("calc_breakdown", { project: p });
    return { was, first, area: m2(b.parts[0].roof_area), region: page.getByRole("region", { name: cs("bd.title") }) };
  }

  test("UI-001: it comes after the new tab's answer: the new roof's figures stay", async ({ app, page }) => {
    const { was, first, area, region } = await leftWaiting(page, app, "Pozdní postup");
    await page.getByRole("tab", { name: cs("dock.breakdown") }).click();
    await expect(region.locator("h4.part b")).toContainText(area);
    await expect(region).toHaveAttribute("aria-busy", "false");
    const late = answered(page, was);
    first.release();
    await late;
    await settled(page);
    await expect(region.locator("h4.part b")).toContainText(area);
    expect(app.errors).toEqual([]);
  });

  test("UI-001: it comes before the new tab's answer: the tab still waits, the plan has no old face numbers", async ({ app, page }) => {
    const { was, first, area, region } = await leftWaiting(page, app, "Časný postup");
    const second = await hold(page, "calc_breakdown", askedAt(60));
    await page.getByRole("tab", { name: cs("dock.breakdown") }).click();
    await expect.poll(second.held).toBe(1);
    const late = answered(page, was);
    first.release();
    await late;
    await settled(page);
    expect(await region.getAttribute("aria-busy")).toBe("true");
    expect(await page.locator("text.face-no").count()).toBe(0);
    second.release();
    await expect(region).toHaveAttribute("aria-busy", "false");
    await expect(region.locator("h4.part b")).toContainText(area);
    await expect(page.locator("text.face-no")).not.toHaveCount(0);
    expect(app.errors).toEqual([]);
  });
});

test.describe("UI-002: a chimney's top and its box typed one after the other both land", () => {
  async function chimney(page: Page, app: any, name: string) {
    const id = await createExample("gable", name);
    const p = await loadProject(id);
    p.chimneys = [{ corners: [{ x: 8, y: 5.5 }, { x: 8.6, y: 5.5 }, { x: 8.6, y: 6.1 }, { x: 8, y: 6.1 }], height: 6.5 }];
    await bridge("save_project", { id, project: p });
    await openEditor(app, name);
    await clickPlan(page, 8.3, 5.8);
    const ob = bar(page, "opening.chimney");
    return { id, width: ob.getByLabel(cs("opening.width")), top: ob.getByLabel(cs("opening.top")) };
  }
  const widthOf = (p: any) => +(p.chimneys[0].corners[1].x - p.chimneys[0].corners[0].x).toFixed(3);

  async function bothLand(page: Page, app: any, id: string, f: { width: any; top: any }) {
    await expect.poll(async () => {
      const p = await loadProject(id);
      return { width: widthOf(p), top: p.chimneys[0].height };
    }).toEqual({ width: 0.8, top: 7 });
    await app.saved();
    await expect(f.width).toHaveValue("0,8");
    await expect(f.top).toHaveValue("7");
    await expect(app.toasts()).toHaveCount(0);
  }

  test("UI-002: the top typed while the box is being stored keeps the new box", async ({ app, page }) => {
    const { id, width, top } = await chimney(page, app, "Výška po šířce");
    const gate = await hold(page, "object_off_roof");
    await width.fill("0,8");
    await width.press("Tab");
    await expect.poll(gate.held).toBe(1);
    await top.fill("7");
    await top.press("Tab");
    gate.release();
    await bothLand(page, app, id, { width, top });
  });

  test("UI-002: the top typed while the core reshapes the box is not written back", async ({ app, page }) => {
    const { id, width, top } = await chimney(page, app, "Výška při tvaru");
    const shape = await hold(page, "item_geometry", reshapes);
    const check = await hold(page, "object_bad_value");
    await width.fill("0,8");
    await width.press("Tab");
    await expect.poll(shape.held).toBe(1);
    await top.fill("7");
    await top.press("Tab");
    const shaped = page.waitForEvent("requestfinished", (r) => r.url().endsWith("/item_geometry") && reshapes(JSON.parse(r.postData() ?? "{}")));
    shape.release();
    await shaped;
    await settled(page);
    await expect.poll(check.held).toBeGreaterThan(0);
    check.release();
    await bothLand(page, app, id, { width, top });
  });
});

test("issue 120: OK of the round roof with a segment count out of range shows the mistake and changes no wall", async ({ app, page }) => {
  const id = await createExample("gable", "Oblá mimo rozsah");
  const before = (await loadProject(id)).parts;
  await openEditor(app, "Oblá mimo rozsah");
  await selectWall(page, 0);
  await bar(page, "def.title").getByRole("button", { name: cs("round.button") }).click();
  const dlg = page.getByRole("dialog", { name: cs("round.title") });
  const ok = dlg.getByRole("button", { name: cs("common.ok"), exact: true });
  await expect(ok).toBeEnabled();
  await dlg.getByTestId("round-segments").locator("input").fill("5000");
  // The real mouse: the press itself commits the field.
  const at = (await ok.boundingBox())!;
  await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2);
  await expect(dlg).toBeVisible();
  await expect(dlg.locator(".err")).toBeVisible();
  await app.saved();
  expect((await loadProject(id)).parts).toEqual(before);
});
