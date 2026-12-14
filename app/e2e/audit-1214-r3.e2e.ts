// Guards for the round-3 audit of 2026-12-14 (5f2d980): a roof window refused
// as too large gives its reason once, under the field (UI-201); the
// breakdown leaves out a deduction that rounds to zero (UX-203).
import fs from "node:fs";
import path from "node:path";
import { APP_DIR } from "./env";
import { clickPlan, openEditor } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject, writeOldJob, type Locale } from "./fixtures";
import { cs, tr } from "./i18n";

test.describe("round-3 audit (2026-12-14): the opening bar", () => {
  for (const loc of ["cs", "de"] as Locale[]) {
    test(`UI-201: a roof window too large says why once, under the field, at 600×420 (${loc})`, async ({ app, page }) => {
      const id = await createExample("hip", "R3 okno");
      await bridge("update_settings", { patch: { locale: loc } });
      await app.open({ locale: loc });
      await app.openJob("R3 okno");
      await page.getByRole("toolbar").first().getByRole("button", { name: tr(loc, "tool.window") }).first().click();
      await clickPlan(page, 3, 1.5);
      await waitForProject(id, (p) => p.windows?.length === 1);
      await page.setViewportSize({ width: 600, height: 420 });
      const ob = page.getByRole("toolbar", { name: tr(loc, "opening.window") });
      const width = ob.getByLabel(tr(loc, "opening.width"));
      await width.scrollIntoViewIfNeeded();
      await width.click();
      await width.press("ControlOrMeta+a");
      await page.keyboard.type("78");
      await width.press("Enter");
      const why = page.getByTestId("num-why");
      await expect(why).toBeVisible();
      // The reason itself, once: no toast repeats it over the bar.
      const reason = tr(loc, "opening.tooLarge", { n: 1, a: "§", f: "§" }).split("§")[0];
      await expect(why).toContainText(reason);
      await expect(page.getByText(reason)).toHaveCount(1);
      await expect(app.toasts()).toHaveCount(0);
      expect((await loadProject(id)).windows[0].width).toBe(0.78);
      await expect(width).not.toHaveValue("78");
    });
  }
});

test.describe("round-3 audit (2026-12-14): the breakdown", () => {
  test("UX-203: a deduction that rounds to zero is left out; one that does not is shown", async ({ app, page }) => {
    // Two joined buildings: face 2.1 loses 3.5e-7 m², face 2.3 loses 1,305 m².
    const fixture = path.join(APP_DIR, "../tests/fixtures/audit_r2/near_plane.tectora");
    const id = await createExample("gable", "R3 postup");
    const p = JSON.parse(fs.readFileSync(fixture, "utf8"));
    p.name = "R3 postup";
    writeOldJob(id, p);
    await openEditor(app, "R3 postup");
    await app.saved();
    await page.locator("aside .tabs").getByRole("tab", { name: cs("dock.breakdown") }).click();
    const bd = page.getByRole("region", { name: cs("bd.title") });
    await expect(bd.locator("h4.part")).toHaveCount(2);
    const calcs = bd.locator(".face .calc");
    await expect(calcs.filter({ hasText: "\u2212 1,305 m²" })).toHaveCount(1);
    await expect(calcs.filter({ hasText: /\u2212 0,0+ m²/ })).toHaveCount(0);
  });
});
