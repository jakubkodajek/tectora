// Hunt 2026-12-31 (whole UI), package S2: the desktop shell, updates and the
// job's files. The update commands are answered here (the preview installs
// nothing); everything else is the real core behind the bridge.
import fs from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";
import { bridge, createExample, expect, loadProject, scratchFile, test, unzip, waitForProject, type App } from "./fixtures";
import { CONFIG_DIR, FILES_DIR, LIBRARY_DIR } from "./env";
import { openEditor } from "./editor";
import { cs, tr } from "./i18n";

async function openJobTab(app: App, name: string) {
  await openEditor(app, name);
  await app.page.locator("aside .tabs").getByRole("tab", { name: cs("dock.job") }).click();
  return app.page.locator("aside .job");
}

/** The update server has 9.9.0; the download ends when `release` is called. */
async function offerUpdate(page: Page) {
  let release!: () => void;
  const gate = new Promise<void>((r) => (release = r));
  const calls = { install: 0, restart: 0 };
  const answer = (ok: unknown) => ({ status: 200, headers: { "Access-Control-Allow-Origin": "*" }, contentType: "application/json", body: JSON.stringify({ ok }) });
  await page.route("**/update_check", (r) => r.fulfill(answer({ version: "9.9.0", notes: "" })));
  await page.route("**/update_install", async (r) => {
    calls.install++;
    await gate;
    await r.fulfill(answer(null));
  });
  await page.route("**/update_restart", (r) => {
    calls.restart++;
    return r.fulfill(answer(null));
  });
  return { release, calls };
}

test.describe("files of the job", () => {
  test("a refused file does not keep the others out, and is named with its reason (HOME-08, ERRUI-07)", async ({ app, page }) => {
    const id = await createExample("gable", "S2 přílohy");
    const job = await openJobTab(app, "S2 přílohy");
    // The preview's file dialog gives one path: the choice of four is made here.
    const chosen = [scratchFile("a.pdf", "%PDF"), scratchFile("setup.exe", "x"), path.join(FILES_DIR, "gone.pdf"), scratchFile("c.pdf", "%PDF")];
    await page.evaluate((paths) => {
      window.prompt = () => paths as unknown as string;
    }, chosen);
    await job.getByRole("button", { name: cs("files.add") }).click();
    await expect(job.locator("ul.files li")).toHaveCount(2);
    await expect(job.locator("ul.files")).toContainText("a.pdf");
    await expect(job.locator("ul.files")).toContainText("c.pdf");
    const toast = app.toasts().filter({ hasText: cs("files.refused", { n: 2 }) });
    await expect(toast).toContainText(`setup.exe: ${cs("err.not_attachable")}`);
    await expect(toast).toContainText(`gone.pdf: ${cs("err.file_not_found")}`);
    expect((await bridge<any[]>("list_attachments", { id })).map((f) => f.name)).toEqual(["a.pdf", "c.pdf"]);
  });

  test("files that cannot be listed are not shown as none, and Try again reads them (ERRUI-08)", async ({ app, page }) => {
    const id = await createExample("gable", "S2 nečitelné");
    await bridge("attach_files", { id, paths: [scratchFile("plan.pdf", "%PDF")] });
    const folder = path.join(LIBRARY_DIR, ".files", id);
    fs.renameSync(folder, `${folder}.aside`);
    fs.writeFileSync(folder, "x");
    const job = await openJobTab(app, "S2 nečitelné");
    const unread = page.getByTestId("files-unread");
    await expect(unread).toContainText(cs("files.unread"));
    await expect(job.getByText(cs("files.empty"))).toHaveCount(0);
    fs.rmSync(folder);
    fs.renameSync(`${folder}.aside`, folder);
    await unread.getByRole("button", { name: cs("err.retry") }).click();
    await expect(job.locator("ul.files li")).toHaveText(/plan\.pdf/);
    await expect(unread).toHaveCount(0);
  });

  test("a bug report says that the job's files cannot be read and holds none of them (ERRUI-10)", async ({ app, page }) => {
    const id = await createExample("gable", "S2 hlášení");
    await bridge("attach_files", { id, paths: [scratchFile("cena.pdf", "%PDF")] });
    // The dialog's listing fails, the core could read the files.
    await page.route("**/list_attachments", (r) =>
      r.fulfill({ status: 200, headers: { "Access-Control-Allow-Origin": "*" }, contentType: "application/json", body: JSON.stringify({ err: { code: "io" } }) }),
    );
    await openEditor(app, "S2 hlášení");
    await page.getByRole("button", { name: cs("report.button") }).click();
    const dialog = page.getByRole("dialog", { name: cs("report.title") });
    await expect(dialog).toContainText(cs("report.filesUnread"));
    const out = path.join(FILES_DIR, "hlaseni.zip");
    await app.answerFileDialog(out);
    await dialog.getByRole("button", { name: cs("report.saveAs") }).click();
    await expect(dialog).toHaveCount(0);
    const names = [...unzip(fs.readFileSync(out)).keys()];
    expect(names.length).toBeGreaterThan(1);
    expect(names.filter((n) => n.startsWith("job/files/"))).toEqual([]);
  });

  test("an exported job says Saved with its file (ERRUI-13)", async ({ app }) => {
    await createExample("gable", "S2 export");
    const job = await openJobTab(app, "S2 export");
    const out = path.join(FILES_DIR, "S2 export.tectorajob");
    await app.answerFileDialog(out);
    await job.getByRole("button", { name: cs("files.export") }).click();
    await expect(app.toasts().filter({ hasText: cs("export.saved") })).toContainText("S2 export.tectorajob");
    expect(fs.existsSync(out)).toBe(true);
  });

  test("a file dialog that fails is told as a failed export or attachment (ERR-07)", async ({ app, page }) => {
    await createExample("gable", "S2 dialog");
    const job = await openJobTab(app, "S2 dialog");
    await page.evaluate(() => {
      window.prompt = () => {
        throw new Error("no dialog");
      };
    });
    await job.getByRole("button", { name: cs("files.export") }).click();
    await expect(app.toasts().filter({ hasText: cs("err.action.export") })).toHaveCount(1);
    await job.getByRole("button", { name: cs("files.add") }).click();
    await expect(app.toasts().filter({ hasText: cs("err.action.files") })).toHaveCount(1);
    // The failures were asked for.
    app.errors.length = 0;
  });

  test("a covering's name takes at most 200 characters, typed or pasted, and is stored as shown (FIELD-05)", async ({ app, page }) => {
    const id = await createExample("gable", "S2 krytina");
    const job = await openJobTab(app, "S2 krytina");
    const field = job.getByLabel(cs("job.materialName", { n: 1 }), { exact: true });
    await field.focus();
    // As a paste does: the whole text at once.
    await page.keyboard.insertText("x".repeat(198));
    await page.keyboard.insertText("y".repeat(50));
    await page.keyboard.type("zz");
    const kept = "x".repeat(198) + "yy";
    await expect(field).toHaveValue(kept);
    await field.press("Tab");
    await waitForProject(id, (p) => p.material_names?.[0] === kept);
  });
});

test.describe("an update", () => {
  test("pressing Install twice asks once and installs once (HOME-04)", async ({ app, page }) => {
    const update = await offerUpdate(page);
    await app.open();
    let answer!: () => void;
    await page.exposeFunction("s2Asked", () => new Promise<void>((r) => (answer = r)));
    await page.evaluate(() => {
      const w = window as any;
      w.confirm = async (message: string) => {
        w.__e2e.dialogs.push({ kind: "confirm", message });
        await w.s2Asked();
        return true;
      };
    });
    const install = page.locator(".update").getByRole("button", { name: cs("update.install") });
    await install.dblclick();
    await expect.poll(async () => (await app.dialogs()).length).toBeGreaterThan(0);
    await install.click();
    answer();
    await expect(page.locator(".update")).toContainText(cs("update.downloading", { version: "9.9.0" }));
    expect(await app.dialogs()).toHaveLength(1);
    expect(update.calls.install).toBe(1);
  });

  test("a job opened during the download is saved before the app restarts (HOME-03)", async ({ app, page }) => {
    const id = await createExample("gable", "S2 aktualizace");
    const update = await offerUpdate(page);
    await app.open();
    await page.locator(".update").getByRole("button", { name: cs("update.install") }).click();
    await expect.poll(() => update.calls.install).toBe(1);
    // Back in the library the banner knows that the install runs.
    const job = await openJobTabOf(app, "S2 aktualizace");
    await page.getByRole("button", { name: cs("editor.back") }).click();
    await expect(page.locator(".update")).toContainText(cs("update.downloading", { version: "9.9.0" }));
    await openJobTabOf(app, "S2 aktualizace");
    // A value being typed is never cut off: the restart is offered.
    const customer = job.getByLabel(cs("job.customer"));
    await customer.fill("Jana Nová");
    update.release();
    const ready = app.toasts().filter({ hasText: cs("update.ready", { version: "9.9.0" }) });
    await expect(ready).toHaveCount(1);
    expect(update.calls.restart).toBe(0);
    // Pressed, it stores the value first.
    await ready.getByRole("button", { name: cs("update.restart") }).click();
    await expect.poll(() => update.calls.restart).toBe(1);
    expect((await loadProject(id)).job.customer).toBe("Jana Nová");
  });

  test("edits that cannot be saved hold the restart until the user gives them up (HOME-03)", async ({ app, page }) => {
    await createExample("gable", "S2 neuložené");
    const update = await offerUpdate(page);
    await app.open();
    await page.locator(".update").getByRole("button", { name: cs("update.install") }).click();
    await expect.poll(() => update.calls.install).toBe(1);
    const job = await openJobTabOf(app, "S2 neuložené");
    await page.route("**/save_project_checked", (r) =>
      r.fulfill({ status: 200, headers: { "Access-Control-Allow-Origin": "*" }, contentType: "application/json", body: JSON.stringify({ err: { code: "disk_full" } }) }),
    );
    await job.getByLabel(cs("job.customer")).fill("Jana Nová");
    await job.getByLabel(cs("job.customer")).press("Enter");
    await expect(page.locator(".statusbar .save")).toContainText(cs("editor.saveFailed"));
    update.release();
    const restart = app.toasts().filter({ hasText: cs("update.ready", { version: "9.9.0" }) }).getByRole("button", { name: cs("update.restart") });
    await app.answerConfirm(false);
    await restart.click();
    await expect.poll(async () => (await app.dialogs()).filter((d) => d.message === cs("editor.leaveUnsaved")).length).toBe(1);
    // Postponed: the job is still open and the restart still offered.
    await expect(restart).toBeVisible();
    expect(update.calls.restart).toBe(0);
    await app.answerConfirm(true);
    await restart.click();
    await expect.poll(() => update.calls.restart).toBe(1);
    // The failed saves were made here.
    app.errors.length = 0;
  });
});

async function openJobTabOf(app: App, name: string) {
  await app.openJob(name);
  await app.page.locator("aside .tabs").getByRole("tab", { name: cs("dock.job") }).click();
  return app.page.locator("aside .job");
}

test("the menu bar is named in the app's language and follows it (MENU-01)", async ({ app, page }) => {
  const sent: Record<string, string>[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/set_menu_texts")) sent.push(JSON.parse(r.postData()!).texts);
  });
  await app.open();
  await expect.poll(() => sent.at(-1)?.file).toBe(cs("appmenu.file"));
  await page.getByRole("button", { name: cs("settings.button") }).first().click();
  await page.getByRole("dialog").getByLabel(cs("lang")).selectOption("de");
  await expect.poll(() => sent.at(-1)?.quit).toBe(tr("de", "appmenu.quit"));
});

test("Settings show the jobs folder in use when the chosen one could not be opened (HOME-05)", async ({ app, page }) => {
  const chosen = path.join(FILES_DIR, "odpojeny-disk", "Zakázky");
  fs.writeFileSync(path.join(CONFIG_DIR, "settings.json"), JSON.stringify({ projects_dir: chosen }));
  await bridge("__folder", { unreachable: chosen });
  await app.open();
  await page.getByRole("button", { name: cs("settings.button") }).first().click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.locator(".path").first()).toHaveText(fs.realpathSync(LIBRARY_DIR));
  // Another setting is stored and leaves the library where it is.
  await dialog.getByLabel(cs("lang")).selectOption("en");
  await expect(dialog.getByText(tr("en", "settings.projectsDir"), { exact: true })).toBeVisible();
  await expect(dialog.locator(".path").first()).toHaveText(fs.realpathSync(LIBRARY_DIR));
  expect(JSON.parse(fs.readFileSync(path.join(CONFIG_DIR, "settings.json"), "utf8")).projects_dir).toBe(chosen);
  // The start-up warning is logged.
  app.errors.length = 0;
});
