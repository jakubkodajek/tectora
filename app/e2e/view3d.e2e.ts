// The 3D view through a lost WebGL context, and what it leaves on the graphics
// card when it is closed (PROD-010, GAP-UI-002); where it draws the windows and
// chimneys on and under a dormer (PROD-009, GAP-UI-001). The context is lost and given
// back with WEBGL_lose_context, as a driver restart does. No sleeps: waits are
// on the line shown, the picture drawn and the view's test data.
import type { Page } from "@playwright/test";
import { openEditor, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test } from "./fixtures";
import { LOCALES, cs, tr } from "./i18n";

const canvas = (page: Page) => page.locator(".view canvas");
const host = (page: Page) => page.locator(".view .host");
const line = (page: Page) => host(page).getByRole("status");

/** How many colours the 3D picture has, read in the frame it is drawn in. */
const colours = (page: Page) =>
  canvas(page).evaluate(
    (el) =>
      new Promise<number>((ok) =>
        requestAnimationFrame(() => {
          const c = Object.assign(document.createElement("canvas"), { width: 160, height: 120 }).getContext("2d")!;
          c.drawImage(el as HTMLCanvasElement, 0, 0, 160, 120);
          const px = new Uint32Array(c.getImageData(0, 0, 160, 120).data.buffer);
          ok(new Set(px).size);
        }),
      ),
  );

/** `lose` or `restore` of the view's own context; the extension is taken while the context lives. */
async function context(page: Page, act: "lose" | "restore") {
  await canvas(page).evaluate((el, act) => {
    const w = window as unknown as { ctx?: WEBGL_lose_context };
    if (act === "lose") {
      w.ctx = (el as HTMLCanvasElement).getContext("webgl2")!.getExtension("WEBGL_lose_context")!;
      w.ctx.loseContext();
    } else w.ctx!.restoreContext();
  }, act);
}

/** How many frames the page's own code asks for while five go by: none while the view does not draw. */
const framesAsked = (page: Page) =>
  page.evaluate(async () => {
    const real = window.requestAnimationFrame.bind(window);
    let asked = 0;
    // What was asked for before this counts from its next turn.
    window.requestAnimationFrame = (f) => (asked++, real(f));
    for (let i = 0; i < 5; i++) await new Promise((ok) => real(ok));
    window.requestAnimationFrame = real;
    return asked;
  });

for (const locale of LOCALES) {
  test(`a lost WebGL context shows one line, a restored one draws again (${locale})`, async ({ app, page }) => {
    await createExample("hip", "Valba");
    await app.open({ locale });
    await app.openJob("Valba");
    await expect.poll(() => colours(page)).toBeGreaterThan(20);
    await expect(line(page)).toHaveText("");
    // The user's own view of the roof, which stays.
    await page.getByRole("radio", { name: tr(locale, "view.top"), exact: true }).click();
    const builds = Number(await host(page).getAttribute("data-builds"));

    await context(page, "lose");
    await expect(line(page)).toHaveText(`${tr(locale, "view.contextLost")} webgl_context_lost`);
    await expect(canvas(page)).toBeHidden();
    await expect(app.toasts()).toHaveCount(0);
    expect(await framesAsked(page)).toBe(0);

    await context(page, "restore");
    await expect(line(page)).toHaveText("");
    await expect(canvas(page)).toBeVisible();
    expect(await framesAsked(page)).toBeGreaterThan(0);
    await expect.poll(() => colours(page)).toBeGreaterThan(20);
    expect(Number(await host(page).getAttribute("data-builds"))).toBeGreaterThan(builds);
    await expect(page.getByRole("radio", { name: tr(locale, "view.top"), exact: true })).toHaveAttribute("aria-checked", "true");
  });
}

test("a closed 3D view leaves nothing on the graphics card, also after a lost context", async ({ app, page }) => {
  await createExample("hip", "Valba");
  await openEditor(app, "Valba");
  for (const lose of [false, true]) {
    await expect.poll(() => colours(page)).toBeGreaterThan(20);
    if (lose) {
      await context(page, "lose");
      await expect(line(page)).not.toHaveText("");
      await context(page, "restore");
      await expect.poll(() => colours(page)).toBeGreaterThan(20);
    }
    const view = await host(page).elementHandle();
    await tool(page, "editor.plan").click();
    await expect(canvas(page)).toHaveCount(0);
    // Geometries and textures the renderer still counts at the end.
    expect(await view!.getAttribute("data-left")).toBe("0 0");
    await tool(page, "editor.both").click();
  }
});

test("a 3D view closed while its context is lost opens again with a picture", async ({ app, page }) => {
  await createExample("hip", "Valba");
  await openEditor(app, "Valba");
  await expect.poll(() => colours(page)).toBeGreaterThan(20);
  await context(page, "lose");
  await expect(line(page)).not.toHaveText("");
  await tool(page, "editor.plan").click();
  await expect(canvas(page)).toHaveCount(0);
  await tool(page, "editor.both").click();
  await expect.poll(() => colours(page)).toBeGreaterThan(20);
  await expect(line(page)).toHaveText("");
});

test("a bug report made while the context is lost says there is no 3D picture", async ({ app, page, relay }) => {
  await createExample("hip", "Valba");
  await openEditor(app, "Valba");
  await expect.poll(() => colours(page)).toBeGreaterThan(20);
  await context(page, "lose");
  await expect(line(page)).not.toHaveText("");
  await page.getByRole("button", { name: cs("report.button") }).click();
  const dlg = page.getByRole("dialog", { name: cs("report.title") });
  await dlg.getByLabel(cs("report.what")).fill("3D zmizelo");
  const upload = relay.nextUpload();
  await dlg.getByRole("button", { name: cs("report.send"), exact: true }).click();
  const { zip } = await upload;
  expect([...zip.keys()].filter((f) => f.endsWith(".png"))).toEqual([]);
  expect(JSON.parse(zip.get("report.json")!.toString("utf8")).ui.webgl).toBe(false);
});

test("a window on a dormer, one under its overhang and the chimneys beside it are drawn on their roofs", async ({ app, page }) => {
  // The gable example without overhang: 12 x 8 m, 40 degrees, eaves at 3 m.
  const id = await createExample("gable", "Vikýř");
  const project = await loadProject(id);
  for (const e of project.parts[0].edges) e.overhang = 0;
  const wall = (x: number, pitch: number, dir?: number) => ({ start: { x, y: 1 }, eave_height: 5.2, pitch_deg: pitch, overhang: 0.6, ...(dir === undefined ? {} : { direction_rad: dir }) });
  project.dormers = [{ edges: [wall(4, 45, 1.5 * Math.PI), wall(4, 90), wall(6, 45, 0.5 * Math.PI)], end: { x: 6, y: 1 } }];
  const square = (x: number, y: number) => ({ corners: [{ x, y }, { x: x + 0.3, y }, { x: x + 0.3, y: y + 0.3 }, { x, y: y + 0.3 }], height: 0 });
  project.windows = [
    { x: 4.3, y: 1.6, width: 0.3, height: 0.4 },
    { x: 6.2, y: 1, width: 0.8, height: 0.6 },
  ];
  project.chimneys = [square(4.2, 0.5), square(6.1, 1.8)];
  await bridge("save_project", { id, project });
  await openEditor(app, "Vikýř");
  await expect(host(page)).toHaveAttribute("data-objects", /chimney:1=/);
  const drawn = Object.fromEntries(
    (await host(page).getAttribute("data-objects"))!.split(" ").map((o) => {
      const [key, v] = o.split("=");
      const [x0, y0, z0, x1, y1, z1] = v.split(",").map(Number);
      return [key, { x0, y0, z0, x1, y1, z1 }];
    }),
  );
  const house = (y: number) => 3 + y * Math.tan((40 * Math.PI) / 180);
  // The dormer's west slope rises from 5.2 m at x = 3.4; the house is at 4.3 m there.
  expect(drawn["window:0"].z0).toBeCloseTo(5.2 + 0.9 - 0.02, 1);
  // Under the east overhang: level along the house's eave, in its plane.
  const up = 0.6 * Math.cos((40 * Math.PI) / 180);
  const w = drawn["window:1"];
  expect(w.x0).toBeCloseTo(6.2, 1);
  expect(w.x1).toBeCloseTo(7, 1);
  expect(w.y1).toBeCloseTo(1 + up, 1);
  expect(w.z0).toBeCloseTo(house(1) - 0.02, 1);
  // Glass and frame stand up to 0.1 m proud of the roof.
  expect(w.z1).toBeLessThan(house(1 + up) + 0.12);
  // The chimneys come out of the house's roof under the overhang.
  expect(drawn["chimney:0"].z0).toBeCloseTo(house(0.5) - 0.3, 1);
  expect(drawn["chimney:1"].z0).toBeCloseTo(house(1.8) - 0.3, 1);
  // And end 1 m above the dormer's: its west slope at x = 4.5, its east at 6.1.
  expect(drawn["chimney:0"].z1).toBeCloseTo(5.2 + 1.1 + 1, 1);
  expect(drawn["chimney:1"].z1).toBeCloseTo(5.2 + 0.5 + 1, 1);
});
