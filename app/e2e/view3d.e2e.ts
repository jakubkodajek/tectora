// The 3D view through a lost WebGL context, and what it leaves on the graphics
// card when it is closed (PROD-010, GAP-UI-002). The context is lost and given
// back with WEBGL_lose_context, as a driver restart does. No sleeps: waits are
// on the line shown, the picture drawn and the view's test data.
import type { Page } from "@playwright/test";
import { openEditor, tool } from "./editor";
import { createExample, expect, test } from "./fixtures";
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

    await context(page, "restore");
    await expect(line(page)).toHaveText("");
    await expect(canvas(page)).toBeVisible();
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
