import fs from "node:fs";
import path from "node:path";
import { LIBRARY_DIR } from "./env";
import { createExample, expect, test } from "./fixtures";

import { cs } from "./i18n";
// Hunt 2026-12-31 JOBS-R4-01 (DATA-003): a damaged job came back from the trash as if all were well.
test("a job restored from the trash whose file is damaged is said to be back but not openable", async ({ app, page }) => {
  await createExample("gable", "Koš poškozený");
  await app.open();
  const row = page.getByRole("row").filter({ hasText: "Koš poškozený" });
  await row.first().click();
  await app.answerConfirm(true);
  await page.locator("aside.detail").getByRole("button", { name: cs("card.delete") }).click();
  await expect(row).toHaveCount(0);
  const trash = path.join(LIBRARY_DIR, ".trash");
  const entry = fs.readdirSync(trash).find((d) => JSON.parse(fs.readFileSync(path.join(trash, d, "deleted.json"), "utf8")).name === "Koš poškozený")!;
  const file = fs.readdirSync(path.join(trash, entry)).find((f) => f.endsWith(".tectora"))!;
  fs.writeFileSync(path.join(trash, entry, file), "{ x");
  await page.getByTestId("lib-trash").click();
  await page.getByTestId("trash-list").getByRole("listitem").filter({ hasText: "Koš poškozený" }).getByRole("button", { name: cs("home.restore") }).click();
  const told = app.toasts().filter({ hasText: cs("home.restoredUnreadable", { name: "Koš poškozený" }) });
  await expect(told).toBeVisible();
  await expect(told).toContainText(cs("err.unreadable"));
  await expect(app.toasts().filter({ hasText: cs("home.restored", { name: "Koš poškozený" }) })).toHaveCount(0);
  // The file is back in the library, among the broken ones.
  expect(fs.readFileSync(path.join(LIBRARY_DIR, file), "utf8")).toBe("{ x");
  await page.getByRole("button", { name: cs("lib.all") }).first().click();
  await page.getByRole("button", { name: cs("lib.brokenShow") }).click();
  await expect(page.locator("code").filter({ hasText: file })).toBeVisible();
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
  fs.rmSync(path.join(LIBRARY_DIR, file));
});
