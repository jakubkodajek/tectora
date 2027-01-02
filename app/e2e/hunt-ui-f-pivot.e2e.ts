// Hunt 2026-12-31-whole-ui ERRUI-04: Rotate building offered point 0, 0 until the core gave the building's centre.
import { bar, openEditor, selectWall, tool } from "./editor";
import { bridge, createExample, expect, loadProject, test, waitForProject } from "./fixtures";
import { cs } from "./i18n";
import { hold } from "./review";

for (const fails of [false, true])
  test(`Rotate building waits for the building's centre (${fails ? "it fails: an error, no 0, 0" : "it comes late"})`, async ({ app, page }) => {
    const id = await createExample("gable", "Otočení");
    const p = await loadProject(id);
    for (const e of p.parts[0].edges) (e.start.x += 30), (e.start.y += 20);
    await bridge("save_project", { id, project: p });
    await openEditor(app, "Otočení");
    await selectWall(page, 0);
    await expect(bar(page, "def.title")).toBeVisible();
    const centre = (b: any) => b.request?.op === "part_centre";
    const gate = fails ? null : await hold(page, "item_geometry", centre);
    if (fails) await page.route("**/item_geometry", (r) => (centre(r.request().postDataJSON()) ? r.fulfill({ json: { err: { code: "internal" } } }) : r.fallback()));
    await tool(page, "tool.transform").click();
    const dlg = page.getByRole("dialog", { name: cs("xf.title") });
    await dlg.getByRole("radio", { name: cs("xf.rotate"), exact: true }).click();
    const x = dlg.getByRole("textbox", { name: cs("xf.cx") });
    const ok = dlg.getByRole("button", { name: cs("common.ok"), exact: true });
    if (gate) await expect.poll(gate.held).toBeGreaterThan(0);
    await expect(x).toHaveValue("");
    await expect(ok).toBeDisabled();
    if (fails) {
      await expect(app.toasts()).toHaveCount(1);
      app.errors.length = 0;
      return;
    }
    gate!.release();
    await expect(x).toHaveValue("36");
    await expect(ok).toBeEnabled();
    await ok.click();
    const q = await waitForProject(id, (q) => q.parts[0].edges[0].start.x !== p.parts[0].edges[0].start.x);
    expect(Math.min(...q.parts[0].edges.map((e: any) => e.start.x))).toBeGreaterThan(25);
  });
