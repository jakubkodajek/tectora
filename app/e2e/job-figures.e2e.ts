// DATA-006: a job whose price list would come out below zero (a stored roof
// window larger than its face) is neither exported nor offered.
import { bridge, createExample, expect, loadProject, test, writeOldJob } from "./fixtures";
import { cs } from "./i18n";

test("a window larger than its roof face turns the export and the offer off, with the reason", async ({ app, page }) => {
  const id = await createExample("gable", "Okno přes střechu");
  const good = await loadProject(id);
  // No edit makes such a window; an older or received file may hold one.
  writeOldJob(id, { ...good, windows: [{ x: 5, y: 1, width: 30, height: 30 }] });
  await app.open();
  await app.openJob("Okno přes střechu");
  const button = page.getByRole("button", { name: cs("tool.export"), exact: true });
  await expect(button).toBeDisabled();
  await expect(button).toHaveAttribute("title", cs("tool.exportBlockedCut"));
  await page.locator("aside .tabs").getByRole("tab", { name: cs("dock.job") }).click();
  await expect(page.locator('aside select option[value="offer"]')).toHaveAttribute("disabled");
  if (process.env.TECTORA_SHOTS) await page.screenshot({ path: `${process.env.TECTORA_SHOTS}job-figures.png` });

  // The core refuses it too, whoever asks.
  const project = await loadProject(id);
  const names = { title: "t", stamp: "s", lineNames: {} };
  await expect(bridge("export_preview", { project, ...names })).rejects.toThrow(/cut_exceeds_face/);
  await expect(bridge("take_snapshot", { project })).rejects.toThrow(/cut_exceeds_face/);
  expect((await bridge<{ list: string }>("export_preview", { project: good, ...names })).list).toContain("Z1.01");
});
