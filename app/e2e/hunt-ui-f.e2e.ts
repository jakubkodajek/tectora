// Hunt 2026-12-31-whole-ui, package F: dialogs, fields and settings.
import type { Page } from "@playwright/test";
import { bar, clickPlan, dormerDialog, openEditor, setField, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";
import { hold } from "./review";

/** A new dormer's window with its distances shown. */
async function newDormer(page: Page) {
  await tool(page, "tool.dormer").click();
  await clickPlan(page, 6, 1.5);
  const dlg = dormerDialog(page);
  await expect(dlg.getByTestId("place-eave")).not.toHaveValue("");
  return dlg;
}

/** Where the job's last dormer lies on its roof face, as the core says it. */
async function lastPlacement(id: string, count: number) {
  const project = await waitForProject(id, (p) => p.dormers.length === count);
  return bridge<any>("item_placement", { project, kind: "dormer", index: count - 1 });
}

test.describe("ERRUI-05: every value typed quickly in the dormer window lands", () => {
  test("a second distance typed while the first is out: both are applied and stored", async ({ app, page }) => {
    const id = await createExample("gable", "Dvě vzdálenosti");
    await openEditor(app, "Dvě vzdálenosti");
    const dlg = await newDormer(page);
    const gate = await hold(page, "place_item");
    const eave = dlg.getByTestId("place-eave");
    const left = dlg.getByTestId("place-left");
    await setField(eave, "1,2");
    await expect.poll(gate.held).toBeGreaterThan(0);
    await setField(left, "2,5");
    gate.release();
    await expect(left).toHaveValue("2,500");
    await expect(eave).toHaveValue("1,200");
    await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
    await expect(dlg).toBeHidden();
    const at = await lastPlacement(id, 1);
    expect(at.from_eave).toBeCloseTo(1.2, 2);
    expect(at.from_left).toBeCloseTo(2.5, 2);
  });

  test("a width accepted while a distance is out: both are applied and stored", async ({ app, page }) => {
    const id = await createExample("gable", "Šířka a okap");
    await openEditor(app, "Šířka a okap");
    const dlg = await newDormer(page);
    const gate = await hold(page, "place_item");
    const check = await hold(page, "check_dormer");
    const shaped = page.waitForResponse((r) => r.url().endsWith("/item_geometry") && (r.request().postData() ?? "").includes("dormer_shape"));
    const width = dlg.getByLabel(cs("dormer.width"), { exact: true });
    const eave = dlg.getByTestId("place-eave");
    await setField(width, "2,2");
    await setField(eave, "1,2");
    // Gate: the width is taken only once the distance is typed, and before its answer.
    await expect.poll(check.held).toBeGreaterThan(0);
    check.release();
    await shaped;
    await expect.poll(gate.held).toBeGreaterThan(0);
    gate.release();
    await expect(eave).toHaveValue("1,200");
    await expect(width).toHaveValue("2,2");
    await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
    await expect(dlg).toBeHidden();
    const at = await lastPlacement(id, 1);
    expect(at.from_eave).toBeCloseTo(1.2, 2);
  });

  test("a coordinate typed while a distance is out comes after it", async ({ app, page }) => {
    const id = await createExample("gable", "Okap a X");
    await openEditor(app, "Okap a X");
    const dlg = await newDormer(page);
    const gate = await hold(page, "place_item");
    await setField(dlg.getByTestId("place-eave"), "1,2");
    await expect.poll(gate.held).toBeGreaterThan(0);
    await setField(dlg.locator("label").filter({ hasText: /^\s*X/ }).locator("input"), "4");
    gate.release();
    await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
    await expect(dlg).toBeHidden();
    const at = await lastPlacement(id, 1);
    expect(at.from_eave).toBeCloseTo(1.2, 2);
    expect((await loadProject(id)).dormers[0].edges.some((e: any) => Math.abs(e.start.x - 4) < 1e-6)).toBe(true);
  });

  test("twelve windows filled with no pause store what was typed", async ({ app, page }) => {
    test.setTimeout(120_000);
    const id = await createExample("gable", "Bez pauzy");
    await openEditor(app, "Bez pauzy");
    const empty = await loadProject(id);
    const lost: string[] = [];
    for (let i = 0; i < 12; i++) {
      const dlg = await newDormer(page);
      const second = i % 2 ? dlg.getByTestId("place-left") : dlg.getByLabel(cs("dormer.width"), { exact: true });
      // The pairs of the finding: two distances; a width, then the distance.
      if (i % 2) {
        await setField(dlg.getByTestId("place-eave"), "1,2");
        await setField(second, "2,5");
      } else {
        await setField(second, "2,2");
        await setField(dlg.getByTestId("place-eave"), "1,2");
      }
      await dlg.getByRole("button", { name: cs("common.ok"), exact: true }).click();
      await expect(dlg).toBeHidden();
      const at = await lastPlacement(id, 1);
      if (Math.abs(at.from_eave - 1.2) > 0.01 || (i % 2 && Math.abs(at.from_left - 2.5) > 0.01)) lost.push(`${i}: ${at.from_eave} / ${at.from_left}`);
      // The job without the dormer again, for the next window.
      await app.saved();
      await page.keyboard.press("Control+z");
      await waitForProject(id, (p) => p.dormers.length === empty.dormers.length);
    }
    expect(lost, "windows whose first value was lost").toEqual([]);
  });
});
