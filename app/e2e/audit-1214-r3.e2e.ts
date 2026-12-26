// Guards for the round-3 audit of 2026-12-14 (5f2d980): a roof window refused
// as too large gives its reason once, under the field (UI-201).
import { clickPlan } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject, type Locale } from "./fixtures";
import { tr } from "./i18n";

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
