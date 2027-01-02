// Hunt 2026-12-31-whole-ui, package F: dialogs, fields and settings.
import fs from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";
import { bar, clickPlan, dormerDialog, openEditor, planXY, selectWall, setField, tool } from "./editor";
import { CONFIG_DIR } from "./env";
import { bridge, createExample, expect, loadProject, test, waitForProject, writeOldJob, type App } from "./fixtures";
import { cs, tr } from "./i18n";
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

test("FIELD-04: a front wall that puts the eave out of range is refused on its field, and every field stays usable", async ({ app, page }) => {
  await createExample("gable", "Vysoké čelo");
  await openEditor(app, "Vysoké čelo");
  const dlg = await newDormer(page);
  const wall = dlg.getByLabel(cs("dormer.wallHeight"));
  const shown = await wall.inputValue();
  await setField(wall, "99999");
  await expect(wall).toHaveAttribute("aria-invalid", "true");
  await expect(wall).toHaveValue(shown);
  await expect(page.getByText(/^Povolený rozsah 0 až 99/)).toBeVisible();
  for (const key of ["dormer.wallHeight", "dormer.depth", "dormer.ridgeLength"]) await expect(dlg.getByLabel(cs(key)), key).toBeEnabled();
  await expect(dlg.getByTestId("place-eave")).toBeVisible();
  await setField(wall, "0,8");
  await expect(wall).toHaveValue("0,8");
  await expect(wall).not.toHaveAttribute("aria-invalid", "true");
});

test.describe("FIELD-01: the two parallels helper after a value that gives no result", () => {
  for (const [key, bad] of [["calc.rafterA", "3"], ["calc.ridge", "2"], ["calc.widthA", "0"]] as const)
    test(`${key} ${bad} is refused on its field, and the next possible value calculates`, async ({ app, page }) => {
      const id = await createExample("gable", "Rovnoběžky");
      await openEditor(app, "Rovnoběžky");
      await selectWall(page, 0);
      await bar(page, "def.title").getByRole("button", { name: cs("calc.button") }).click();
      const dlg = page.getByRole("dialog", { name: cs("calc.title") });
      await dlg.getByRole("tab", { name: cs("calc.parallel") }).click();
      const field = dlg.getByRole("textbox", { name: cs(key) });
      const rafter = dlg.getByRole("textbox", { name: cs("calc.rafterA") });
      const ok = dlg.getByRole("button", { name: cs("common.ok"), exact: true });
      await expect(field).not.toHaveValue("");
      const shown = await field.inputValue();
      await setField(field, bad);
      await expect(page.getByText(cs("calc.noResult"))).toBeVisible();
      await expect(field).toHaveAttribute("aria-invalid", "true");
      await expect(field).toHaveValue(shown);
      await expect(ok).toBeDisabled();
      await setField(rafter, "6");
      await expect(rafter).toHaveValue("6");
      await expect(field).not.toHaveAttribute("aria-invalid", "true");
      await expect(page.getByText(cs("calc.noResult"))).toHaveCount(0);
      await expect(ok).toBeEnabled();
      const project = await loadProject(id);
      const want = await bridge<any>("roof_helper_preview", {
        project,
        part: 0,
        edge: 0,
        request: { tool: "parallel", target: "pitch", steps: [{ field: "rafter_a", value: 6 }], width_includes_overhang: true },
      });
      await ok.click();
      const p = await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg !== project.parts[0].edges[0].pitch_deg);
      for (const [k, patch] of Object.entries<any>(want.patches)) expect(p.parts[0].edges[Number(k)].pitch_deg).toBe(patch.pitch_deg);
    });
});

test("FIELD-05: a hand-drawn line's label takes 200 characters, so the field shows what is stored", async ({ app, page }) => {
  const id = await createExample("gable", "Popisek");
  const p = await loadProject(id);
  p.manual_lines = [{ a: [2, 2, 5], b: [6, 2, 5], code: "WV" }];
  await bridge("save_project", { id, project: p });
  await openEditor(app, "Popisek");
  const at = await planXY(page, 4, 2);
  await page.mouse.click(at.x, at.y);
  const label = page.getByTestId("manual-label");
  await label.click();
  await page.keyboard.insertText("a".repeat(250));
  await expect(label).toHaveValue("a".repeat(200));
  await label.press("Tab");
  await waitForProject(id, (p) => p.manual_lines[0].label === "a".repeat(200));
});

test.describe("FIELD-07: a pitch the core reads as a gable", () => {
  test("is refused by the wall bar with the range, as over MCP", async ({ app, page }) => {
    const id = await createExample("gable", "Skoro štít");
    await openEditor(app, "Skoro štít");
    await selectWall(page, 0);
    const pitch = bar(page, "def.title").getByLabel(cs("edge.pitch"));
    const shown = await pitch.inputValue();
    await setField(pitch, "89,999");
    await expect(pitch).toHaveAttribute("title", cs("edge.pitchRange", { min: "2" }));
    await expect(pitch).toHaveValue(shown);
    // A later edit is stored without it.
    await setField(pitch, "89,99");
    const p = await waitForProject(id, (p) => p.parts[0].edges[0].pitch_deg === 89.99);
    expect(p.parts[0].edges[0].pitch_deg).toBe(89.99);
  });

  test("stored in an older job is shown as a gable", async ({ app, page }) => {
    const id = await createExample("gable", "Starý štít");
    const p = await loadProject(id);
    const at = p.parts[0].edges.findIndex((e: any) => e.pitch_deg === 90);
    p.parts[0].edges[at].pitch_deg = 89.999;
    writeOldJob(id, p);
    await openEditor(app, "Starý štít");
    await selectWall(page, at);
    await expect(bar(page, "def.title").getByRole("radio", { name: cs("edge.gable"), exact: true })).toHaveAttribute("aria-checked", "true");
  });
});

const settingsFile = path.join(CONFIG_DIR, "settings.json");

async function openSettings(app: App) {
  await app.page.getByRole("button", { name: cs("settings.button") }).click();
  const dlg = app.page.getByRole("dialog", { name: cs("settings.title") });
  await expect(dlg).toBeVisible();
  return dlg;
}

/** From now on no settings can be saved: a folder stands where the file should be. */
function blockSettings() {
  fs.rmSync(settingsFile, { recursive: true, force: true });
  fs.mkdirSync(settingsFile, { recursive: true });
}

test("FIELD-06: the refusal under a roof default goes once the stored value is typed again", async ({ app }) => {
  await app.open();
  const dlg = await openSettings(app);
  const pitch = dlg.locator(".grid3").getByLabel(cs("edge.pitch"));
  const stored = await pitch.inputValue();
  await setField(pitch, "95");
  await expect(dlg.locator("#range-pitch_deg")).toBeVisible();
  await expect(dlg.getByRole("alert")).toHaveText(cs("settings.err.invalid_value"));
  await setField(pitch, stored);
  await expect(dlg.locator("#range-pitch_deg")).toHaveCount(0);
  await expect(dlg.getByRole("alert")).toHaveCount(0);
});

test("HOME-20: the reason under a roof default follows the language", async ({ app, page }) => {
  await app.open();
  const dlg = await openSettings(app);
  await setField(dlg.locator(".grid3").getByLabel(cs("edge.pitch")), "99");
  await expect(dlg.locator("#range-pitch_deg")).toHaveText(cs("num.range", { min: 2, max: 89 }));
  await dlg.getByRole("combobox", { name: cs("lang") }).selectOption("en");
  await expect(page.locator("#range-pitch_deg")).toHaveText(tr("en", "num.range", { min: 2, max: 89 }));
});

test("ERRUI-09: a roof default that was not saved goes back to the stored value, with the error", async ({ app }) => {
  await app.open();
  const dlg = await openSettings(app);
  const pitch = dlg.locator(".grid3").getByLabel(cs("edge.pitch"));
  const stored = await pitch.inputValue();
  blockSettings();
  await setField(pitch, "55");
  const why = dlg.getByRole("alert");
  await expect(why).toHaveCount(1);
  await expect(why).not.toHaveText(cs("settings.err.invalid_value"));
  await expect(pitch).toHaveValue(stored);
  await expect(dlg.locator("#range-pitch_deg")).toHaveCount(0);
  app.errors.length = 0;
});

test("HOME-21, ERRUI-02: 'follow the AI' in Connect AI goes back when it was not saved", async ({ app, page }) => {
  await app.open();
  await page.getByRole("button", { name: cs("ai.connect") }).click();
  const follow = page.getByRole("checkbox", { name: cs("conn.follow") });
  const was = await follow.isChecked();
  blockSettings();
  await follow.click();
  await expect(app.toasts().filter({ hasText: cs("err.action.settings") })).toBeVisible();
  await expect(follow).toBeChecked({ checked: was });
  app.errors.length = 0;
});

test("HOME-06: a damaged settings file stays as it is at the first start after an upgrade, and its notice stays", async ({ app, page }) => {
  const damaged = '{ "projects_dir": "/data/zakazky", "locale": "cs", ';
  fs.writeFileSync(settingsFile, damaged);
  const sent: string[] = [];
  page.on("request", (r) => {
    if (r.method() === "POST" && r.url().endsWith("/update_settings")) sent.push(r.postData() ?? "");
  });
  // The browser storage of an older Tectora: `open` keeps a language and no mark of a carry-over.
  await app.open();
  const notice = app.toasts().filter({ hasText: cs("settings.damaged.title") });
  await expect(notice).toBeVisible();
  // Gate: the settings read at the start were applied; opening the dialog reads them again.
  await expect.poll(() => page.evaluate(() => localStorage.getItem("tectora.settingsCarry"))).not.toBeNull();
  const dlg = await openSettings(app);
  await expect(dlg.getByTestId("settings-damaged")).toBeVisible();
  expect(sent, "nothing was written before the user acted").toEqual([]);
  expect(fs.readFileSync(settingsFile, "utf8")).toBe(damaged);
  app.errors.length = 0;
});
