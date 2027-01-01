// The plan, its bars and the notices of the editor (hunt 2026-12-31-whole-ui,
// package E2): Enter on a focused button while drawing, the object bar in low
// windows, face labels beside objects, long names in a notice, the rotation
// field's steps, a window with its foot on a north or east eave.
// TECTORA_SHOTS=<folder>/ keeps a picture of each layout (fix evidence).
import type { Locator, Page } from "@playwright/test";
import { bar, clickPlan, openEditor, plan, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject, writeOldJob, type App, type Locale } from "./fixtures";
import { cs, LOCALES, tr } from "./i18n";

const xy = (pts: [number, number][]) => pts.map(([x, y]) => ({ x, y }));
const wall = (x: number, y: number, pitch_deg: number) => ({ start: { x, y }, pitch_deg, eave_height: 3, overhang: 0.5 });
const WINDOW = { x: 8, y: 2, width: 0.78, height: 1.18 };

/** A gable house 14 x 9 m (`turned`: its eaves are the east and west walls) with the objects of `extra`. */
async function house(name: string, extra: Record<string, unknown>, turned = false) {
  const id = await createExample("gable", name);
  const p = await loadProject(id);
  const [a, b] = turned ? [90, 35] : [35, 90];
  p.parts = [{ ...p.parts[0], edges: [wall(0, 0, a), wall(14, 0, b), wall(14, 9, a), wall(0, 9, b)] }];
  Object.assign(p, { dormers: [], chimneys: [], windows: [], roof_openings: [], towers: [], manual_lines: [], manual_faces: [] }, extra);
  await bridge("save_project", { id, project: p });
  return id;
}

const CHIMNEY = { corners: xy([[9.4, 4.9], [10, 4.9], [10, 5.5], [9.4, 5.5]]), height: 7.01 };
const HOLE = { corners: xy([[4, 6], [5, 6], [5, 7], [4, 7]]), height: 0 };
const objects = { chimneys: [CHIMNEY], windows: [WINDOW], roof_openings: [HOLE] };

async function shot(page: Page, name: string) {
  const dir = process.env.TECTORA_SHOTS;
  if (dir) await page.screenshot({ path: `${dir}${name}.png`, scale: "css" });
}

async function openAt(app: App, name: string, locale: Locale, width: number, height: number, prefs: Record<string, unknown> = {}) {
  await app.page.setViewportSize({ width, height });
  await app.open({ locale, prefs });
  await app.openJob(name);
  await expect(plan(app.page)).toBeVisible();
}

// ---------------------------------------------------------------- EDUI-01

/** Three corners placed by mouse in the empty job `name`, which starts in the drawing tool. */
async function threeCorners(app: App, name: string) {
  const id = await createExample("gable", name);
  await bridge("save_project", { id, project: { ...(await loadProject(id)), parts: [] } });
  await openEditor(app, name);
  const draw = bar(app.page, "draw.title");
  await expect(draw).toBeVisible();
  await clickPlan(app.page, 0, 0);
  await clickPlan(app.page, 6, 0);
  await clickPlan(app.page, 6, 4);
  await expect(draw).toContainText(cs("draw.points", { n: 3 }));
  return { id, draw };
}

/** Moves the focus to `target` with the Tab key alone. */
async function tabTo(page: Page, target: Locator) {
  for (let i = 0; i < 80; i++) {
    await page.keyboard.press("Tab");
    if (await target.evaluate((el) => el === document.activeElement)) return;
  }
  throw new Error("the control is not reached with Tab");
}

test.describe("Enter while drawing presses the focused button (EDUI-01)", () => {
  test("on Cancel it cancels the drawing and stores no building", async ({ app, page }) => {
    const { id, draw } = await threeCorners(app, "Enter Cancel");
    await tabTo(page, draw.getByRole("button", { name: cs("draw.cancel"), exact: true }));
    await page.keyboard.press("Enter");
    await expect(draw).toHaveCount(0);
    await expect(page.locator(".view .wrap > svg g.edge")).toHaveCount(0);
    expect((await loadProject(id)).parts).toHaveLength(0);
  });

  test("on Remove last point it removes one corner", async ({ app, page }) => {
    const { draw } = await threeCorners(app, "Enter Undo");
    await tabTo(page, draw.getByRole("button", { name: cs("draw.undo"), exact: true }));
    await page.keyboard.press("Enter");
    await expect(draw).toContainText(cs("draw.points", { n: 2 }));
  });

  test("on a direction arrow nobody used yet it adds that wall", async ({ app, page }) => {
    const { draw } = await threeCorners(app, "Enter Arrow");
    await tabTo(page, draw.getByRole("button", { name: cs("draw.dirLeft"), exact: true }));
    await page.keyboard.press("Enter");
    await expect(draw).toContainText(cs("draw.points", { n: 4 }));
  });

  test("on a dock tab and on Back it presses them", async ({ app, page }) => {
    const { id, draw } = await threeCorners(app, "Enter Back");
    const tab = page.locator("aside [role=tab][aria-selected=false]").first();
    const name = (await tab.textContent())!;
    await tab.focus();
    await page.keyboard.press("Enter");
    await expect(page.locator("aside [role=tab][aria-selected=true]")).toHaveText(name);
    await expect(draw).toContainText(cs("draw.points", { n: 3 }));
    await page.getByRole("button", { name: cs("editor.back") }).first().focus();
    await page.keyboard.press("Enter");
    // Back asks before it drops corners, or leaves: either way nothing is built.
    await expect.poll(async () => (await app.dialogs()).length + (await page.locator("header .brand").count())).toBeGreaterThan(0);
    expect((await loadProject(id)).parts).toHaveLength(0);
  });

  test("after a direction arrow was clicked it still closes the building", async ({ app, page }) => {
    const { id, draw } = await threeCorners(app, "Enter closes");
    await draw.getByRole("button", { name: cs("draw.dirLeft"), exact: true }).click();
    await expect(draw).toContainText(cs("draw.points", { n: 4 }));
    await page.keyboard.press("Enter");
    const p = await waitForProject(id, (p) => p.parts.length === 1);
    expect(p.parts[0].edges).toHaveLength(4);
  });

  test("after an arrow key was used it still closes the building, whatever button has the focus", async ({ app, page }) => {
    const { id, draw } = await threeCorners(app, "Enter key closes");
    await tool(page, "tool.dims").focus();
    await page.keyboard.press("ArrowLeft");
    await expect(draw).toContainText(cs("draw.points", { n: 4 }));
    await page.keyboard.press("Enter");
    await waitForProject(id, (p) => p.parts.length === 1);
  });

  test("with the focus on the plan it closes the building", async ({ app, page }) => {
    const { id } = await threeCorners(app, "Enter plan");
    await page.keyboard.press("Enter");
    await waitForProject(id, (p) => p.parts.length === 1);
  });
});

// ------------------------------------------------------- EDUI-02, EDUI-03

const KINDS = [["chimney", "chimneys"], ["window", "windows"], ["hole", "roof_openings"]] as const;

/** Selects the only object of `kind` as a press on it does, and waits for its bar. */
async function selectObject(page: Page, kind: string) {
  await page.locator(`path.opening.${kind}`).first().dispatchEvent("pointerdown", { button: 0 });
  await page.mouse.move(1, 1);
  const ob = page.getByRole("toolbar").filter({ has: page.getByTestId("object-more") });
  await expect(ob.getByTestId("place-right")).toBeVisible();
  return ob;
}

/** What of the bar's controls lies outside its visible box, and units that stand off their field, px. */
const barFaults = (ob: Locator) =>
  ob.evaluate((el) => {
    const foot = Math.min(el.getBoundingClientRect().bottom, document.querySelector(".statusbar")!.getBoundingClientRect().top);
    const top = el.getBoundingClientRect().top;
    const right = el.getBoundingClientRect().right;
    const out: string[] = [];
    for (const c of el.querySelectorAll<HTMLElement>("input, button:not(.num-spin button)")) {
      const r = c.getBoundingClientRect();
      const name = c.closest("label")?.querySelector("span")?.textContent ?? c.getAttribute("aria-label") ?? c.textContent;
      if (r.bottom > foot + 0.5) out.push(`${name}: ${(r.bottom - foot).toFixed(1)} px below`);
      if (r.top < top - 0.5) out.push(`${name}: above`);
      if (r.right > right + 0.5) out.push(`${name}: right of the bar`);
      const em = c.tagName === "INPUT" ? c.parentElement!.querySelector("em") : null;
      const u = em?.getBoundingClientRect();
      if (u && (u.right > r.right - 2 || u.left < r.left || u.bottom > r.bottom || u.top < r.top)) out.push(`${name}: unit ${(u.right - r.right).toFixed(1)} px off`);
    }
    return out;
  });

for (const locale of LOCALES) {
  test(`every control of the chimney, window and opening bar is whole and its unit in its field at every window size (${locale}) (EDUI-02, EDUI-03)`, async ({ app, page }) => {
    await house(`Bar ${locale}`, objects);
    await openAt(app, `Bar ${locale}`, locale, 600, 420);
    const faults: string[] = [];
    for (const [kind] of KINDS) {
      const ob = await selectObject(page, kind);
      for (const [w, h] of [[600, 420], [700, 420], [760, 420], [900, 420], [600, 520], [1024, 700], [1360, 860]]) {
        await page.setViewportSize({ width: w, height: h });
        await ob.evaluate((el) => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(el.scrollTop)))));
        for (const f of await barFaults(ob)) faults.push(`${kind} ${w}x${h} ${f}`);
        if (locale === "de" || w <= 700) await shot(page, `bar-${kind}-${locale}-${w}x${h}`);
      }
      await page.setViewportSize({ width: 600, height: 420 });
    }
    expect(faults).toEqual([]);
  });
}

// ---------------------------------------------------------------- EDUI-04

const side = (x: number, y: number, pitch_deg: number, direction_rad?: number) => ({ start: { x, y }, pitch_deg, eave_height: 5.4, overhang: 0, ...(direction_rad === undefined ? {} : { direction_rad }) });
/** Everything a plan may hold beside the openings, which also sets the scale of the fitted view. */
const around = {
  dormers: [{ edges: [side(3, 1.5, 45, -Math.PI / 2), side(3, 1.5, 90), side(5, 1.5, 45, Math.PI / 2)], end: { x: 5, y: 1.5 } }],
  towers: [{ label: "Věž", center: { x: 13, y: 8 }, shape: "rectangle", width: 2.5, base_height: 5, tiers: [{ rise: 1.875, top_width: 0, material: 2 }] }],
  manual_lines: [{ a: [16, 0, 3], b: [20, 0, 3], code: "T" }],
  manual_faces: [{ points: xy([[16, 2], [20, 2], [20, 5], [16, 5]]), pitch_deg: 20 }],
};

for (const locale of LOCALES) {
  for (const [w, h, layout] of [[600, 420, "plan"], [1024, 700, "split"]] as const) {
    test(`no opening, chimney or window hides a part of a face's label in the plan at ${w}x${h} (${locale}) (EDUI-04)`, async ({ app, page }) => {
      await house(`Labels ${locale}`, { ...objects, ...around });
      await openAt(app, `Labels ${locale}`, locale, w, h, { layout, wallMore: false });
      await expect(page.locator("g.face-tag text.area").first()).toBeVisible();
      const r = await page.evaluate(() => {
        const texts = [...document.querySelectorAll("g.face-tag text")];
        const hidden: string[] = [];
        for (const t of texts) {
          const a = t.getBoundingClientRect();
          for (const o of document.querySelectorAll("path.opening")) {
            const b = o.getBoundingClientRect();
            const [dx, dy] = [Math.min(a.right, b.right) - Math.max(a.left, b.left), Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)];
            // Drawn before the object, the text is under its fill.
            if (dx > 0 && dy > 0 && t.compareDocumentPosition(o) & Node.DOCUMENT_POSITION_FOLLOWING) hidden.push(`${t.textContent} under ${o.getAttribute("aria-label")}: ${dx.toFixed(1)} x ${dy.toFixed(1)} px`);
          }
        }
        return { hidden, areas: texts.filter((t) => t.classList.contains("area")).map((t) => t.textContent) };
      });
      await shot(page, `labels-${locale}-${w}x${h}`);
      expect(r.hidden).toEqual([]);
      expect(r.areas.length, "both large faces still say their area").toBeGreaterThanOrEqual(2);
    });
  }
}

// ---------------------------------------------------------------- EDUI-10

for (const [w, h] of [[600, 420], [1024, 700]]) {
  test(`the notice of shortened names stays small with very long names at ${w}x${h} (EDUI-10)`, async ({ app, page }) => {
    const name = "Rodinný dům s garáží a zimní zahradou, varianta střechy B ".repeat(7).trim();
    const id = await house("Dlouhý název", {});
    const p = await loadProject(id);
    p.name = name;
    p.parts[0].name = "Hlavní budova ".repeat(20).trim();
    writeOldJob(id, p);
    await page.setViewportSize({ width: w, height: h });
    await app.open({ locale: "de" });
    await page.getByRole("row").filter({ hasText: "Rodinný dům" }).first().dblclick();
    const toast = app.toasts().filter({ hasText: tr("de", "err.labels_cut.title") });
    await expect(toast).toHaveCount(1);
    const box = (await toast.boundingBox())!;
    await shot(page, `notice-${w}x${h}`);
    expect(box.height, "at most 45 % of the window's height").toBeLessThanOrEqual(h * 0.45);
    // The whole name is there on hover, and what happened is said in sight.
    await expect(toast.locator("strong")).toHaveAttribute("title", new RegExp(tr("de", "err.labels_cut.title")));
    const seen = await toast.locator("strong").evaluate((el) => el.scrollHeight - el.clientHeight);
    expect(seen, "the shortened title is not cut again").toBeLessThanOrEqual(1);
    await toast.locator(".close").click();
    await expect(toast).toHaveCount(0);
  });
}

// --------------------------------------------------------------- FIELD-02

test("the rotation field steps by one degree, ArrowDown undoes ArrowUp and it shows the stored angle (FIELD-02)", async ({ app, page }) => {
  const id = await house("Natočení", { chimneys: [{ corners: xy([[9, 2], [9.6, 2], [9.6, 2.45], [9, 2.45]]), height: 7 }] });
  await openAt(app, "Natočení", "cs", 1360, 860, { objectMore: true });
  await page.locator("path.opening.chimney").dispatchEvent("pointerdown", { button: 0 });
  await page.mouse.move(1, 1);
  const field = page.getByRole("toolbar").getByLabel(cs("opening.rotation"));
  await expect(field).toHaveValue("0");
  const stored = (p: any) => {
    const [a, b] = p.chimneys[0].corners;
    return (Math.atan2(b.y - a.y, b.x - a.x) * 180) / Math.PI;
  };
  await field.focus();
  for (const want of [1, 2, 3, 2, 1, 0, -1, 0]) {
    const now = stored(await loadProject(id));
    await field.press(want > now ? "ArrowUp" : "ArrowDown");
    const p = await waitForProject(id, (p) => Math.abs(stored(p) - want) < 0.15);
    // The field says what the object has, to its one decimal.
    await expect.poll(async () => Number((await field.inputValue()).replace(",", "."))).toBeCloseTo(+stored(p).toFixed(1), 5);
  }
  // A quick burst, not waiting for any answer, counts every press.
  for (let i = 0; i < 10; i++) await field.press("ArrowUp");
  await waitForProject(id, (p) => Math.abs(stored(p) - 10) < 0.15);
  for (let i = 0; i < 10; i++) await field.press("ArrowDown");
  await waitForProject(id, (p) => Math.abs(stored(p)) < 0.15);
  // A step right after typing goes on from the number typed, its decimals too.
  await expect(field).toHaveValue("0");
  await field.fill("5,5");
  await field.press("ArrowUp");
  await waitForProject(id, (p) => Math.abs(stored(p) - 6.5) < 0.15);
});

// ----------------------------------------------------------------- CUT-02

for (const [side, turned, w, want] of [
  // The corner is the window's lower left seen up the slope; [x0, y0, x1, y1] in plan.
  ["north", false, { ...WINDOW, x: 8, y: 9.5 }, [7.22, 9.5 - 1.18 * Math.cos((35 * Math.PI) / 180), 8, 9.5]],
  ["east", true, { ...WINDOW, x: 14.5, y: 3 }, [14.5 - 1.18 * Math.cos((35 * Math.PI) / 180), 3, 14.5, 3.78]],
] as const) {
  test(`a window with its foot on the ${side} eave is drawn on the roof in the plan and in 3D (CUT-02)`, async ({ app, page }) => {
    await house(`Okap ${side}`, { windows: [w] }, turned);
    await openEditor(app, `Okap ${side}`);
    await expect(page.locator(".results .hero strong")).toContainText("m²");
    const d3 = page.locator("[data-objects]");
    await expect(d3).toHaveAttribute("data-objects", /window:0=/);
    const seen = (await d3.getAttribute("data-objects"))!.match(/window:0=([-\d.,]+)/)![1].split(",").map(Number);
    [seen[0], seen[1], seen[3], seen[4]].forEach((v, i) => expect(v).toBeCloseTo(want[i], 1));
    // In the plan: its shape spans the same box (measured on the building's own outline).
    const box = await page.evaluate(() => {
      const nums = (el: Element) => el.getAttribute("d")!.match(/-?[\d.]+/g)!.map(Number);
      const span = (n: number[]) => {
        const xs = n.filter((_, i) => i % 2 === 0), ys = n.filter((_, i) => i % 2);
        return [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)];
      };
      const h = span(nums(document.querySelector("path.fill")!));
      const o = span(nums(document.querySelector("path.opening.window")!));
      const k = 14 / (h[2] - h[0]);
      return [(o[0] - h[0]) * k, (h[3] - o[3]) * k, (o[2] - h[0]) * k, (h[3] - o[1]) * k];
    });
    await shot(page, `eave-${side}`);
    box.forEach((v, i) => expect(v).toBeCloseTo(want[i], 1));
  });
}
