// Hunt 2026-12-31-whole-ui, package H: the library screen and New job.
// Waits are on a held answer, a shown state or the stored jobs; no sleeps.
import fs from "node:fs";
import path from "node:path";
import type { Page } from "@playwright/test";
import { LIBRARY_DIR } from "./env";
import { bridge, createExample, expect, listProjects, loadProject, scratchFile, test, type Locale } from "./fixtures";
import { cs, LOCALES, tr } from "./i18n";
import { hold } from "./review";

const row = (page: Page, name: string) => page.locator("tbody tr").filter({ hasText: name });
const names = (page: Page) => page.locator("tbody tr td.c-name strong").allTextContents();
const search = (page: Page) => page.getByPlaceholder(cs("lib.search"));
const nav = (page: Page, label: string) => page.locator("nav").getByRole("button", { name: label });
const newJob = (page: Page, l: Locale = "cs") => page.getByRole("dialog", { name: tr(l, "new.title") });
const openNewJob = (page: Page) => page.locator("header .btn.primary").click();
const windowFocus = (page: Page) => page.evaluate(() => window.dispatchEvent(new Event("focus")));

async function setJob(id: string, job: Record<string, string>) {
  const p = await loadProject(id);
  p.job = { ...p.job, ...job };
  await bridge("save_project", { id, project: p });
}

/** Dates the job's file to `year` (the library's year is the last change). */
function dateFile(id: string, year: number) {
  const d = new Date(year, 5, 15);
  fs.utimesSync(path.join(LIBRARY_DIR, `${id}.tectora`), d, d);
}

/** How far the scrolled part of the library is wider than its view. */
const sideways = (page: Page) => page.locator("main").evaluate((m) => m.scrollWidth - m.clientWidth);

// ---- The trash (HOME-01).

for (const [w, h] of [[600, 420], [1024, 700], [1360, 860]] as const) {
  test(`HOME-01: Restore stays inside the window beside a very long job name at ${w} px`, async ({ app, page }) => {
    const long = "Rodinný dům pana Nováka, rekonstrukce střechy ".repeat(5).trim();
    for (const n of [long, "Krátká"]) await bridge("delete_project", { id: await createExample("gable", n) });
    await page.setViewportSize({ width: w, height: h });
    await app.open();
    await page.getByTestId("lib-trash").click();
    const items = page.getByTestId("trash-list").getByRole("listitem");
    await expect(items).toHaveCount(2);
    for (const b of await items.getByRole("button").all()) {
      const box = (await b.boundingBox())!;
      expect(box.x + box.width).toBeLessThanOrEqual(w);
    }
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    await expect(items.filter({ hasText: long }).locator("strong")).toHaveAttribute("title", long);
  });
}

// ---- The year filter (HOME-02).

test("HOME-02: the year filter goes back to all years when the chosen year's only job is deleted", async ({ app, page }) => {
  await createExample("gable", "Letošní");
  dateFile(await createExample("hip", "Stará"), 2024);
  await app.open();
  await page.locator(".year select").selectOption({ label: "2024" });
  await expect.poll(() => names(page)).toEqual(["Stará"]);
  await row(page, "Stará").click();
  await page.locator("aside.detail").getByRole("button", { name: cs("card.delete") }).click();
  await expect.poll(() => names(page)).toEqual(["Letošní"]);
});

test("HOME-02: the year filter goes back to all years when another program changes the chosen year's only job", async ({ app, page, mcp }) => {
  await createExample("gable", "Letošní");
  const old = await createExample("hip", "Stará");
  dateFile(old, 2024);
  await app.open({ prefs: { followAi: false } });
  await page.locator(".year select").selectOption({ label: "2024" });
  await expect.poll(() => names(page)).toEqual(["Stará"]);
  await mcp.call("update_job", { id: old, customer: "Novák", summary: "Customer." });
  await expect.poll(async () => (await names(page)).sort()).toEqual(["Letošní", "Stará"]);
});

// ---- A jobs folder that cannot be read (HOME-07, ERRUI-01).

const AWAY = `${LIBRARY_DIR}-away`;
function folderBack() {
  if (!fs.existsSync(AWAY)) return;
  fs.rmSync(LIBRARY_DIR, { recursive: true, force: true });
  fs.renameSync(AWAY, LIBRARY_DIR);
}
test.afterEach(folderBack);

test("HOME-07: a jobs folder that disappears is named with Try again instead of the old list, until it reads again", async ({ app, page }) => {
  await createExample("gable", "Ve složce");
  await app.open();
  await row(page, "Ve složce").click();
  await expect(page.locator("aside.detail")).toBeVisible();
  fs.renameSync(LIBRARY_DIR, AWAY);
  await windowFocus(page);
  const state = page.getByTestId("library-unreadable");
  await expect(state).toContainText(cs("lib.unreadable"));
  await expect(state).toContainText(LIBRARY_DIR);
  await expect(page.locator("main")).not.toContainText("Ve složce");
  await expect(page.locator("aside.detail")).toHaveCount(0);
  await expect(nav(page, cs("lib.all"))).not.toContainText("1");
  const retry = state.getByRole("button", { name: cs("err.retry") });
  // Still gone: the state stays.
  const answer = page.waitForResponse("**/list_projects");
  await retry.click();
  await answer;
  await expect(state).toBeVisible();
  folderBack();
  // The preview's poll may read the folder first; then there is nothing left to press.
  await retry.click({ timeout: 2000 }).catch(() => {});
  await expect(row(page, "Ve složce")).toBeVisible();
  await expect(state).toHaveCount(0);
  app.errors.length = 0;
});

test("ERRUI-01: started without its jobs folder the library says so in every language, never that there are no jobs", async ({ app, page }) => {
  await createExample("gable", "Ve složce");
  fs.renameSync(LIBRARY_DIR, AWAY);
  await app.open();
  const state = page.getByTestId("library-unreadable");
  for (const l of LOCALES) {
    await page.evaluate((v) => localStorage.setItem("tectora.locale", v), l);
    await bridge("update_settings", { patch: { locale: l } }).catch(() => {});
    await page.reload();
    await expect(state).toContainText(tr(l, "lib.unreadable"));
    await expect(page.locator("main")).not.toContainText(tr(l, "home.empty"));
    await expect(state.getByRole("button", { name: tr(l, "err.retry") })).toBeVisible();
    await page.getByTestId("lib-trash").click();
    await expect(state).toContainText(tr(l, "lib.unreadable"));
    await expect(page.locator("main")).not.toContainText(tr(l, "home.trashEmpty"));
  }
  app.errors.length = 0;
});

test("ERRUI-01: a trash that cannot be read is not shown as empty and is read again on Try again", async ({ app, page }) => {
  await bridge("delete_project", { id: await createExample("gable", "V koši") });
  await createExample("gable", "V seznamu");
  await page.route("**/list_deleted", (r) => r.fulfill({ json: { err: { code: "io", detail: "read failed" } } }));
  await app.open();
  await expect(row(page, "V seznamu")).toBeVisible();
  await page.getByTestId("lib-trash").click();
  const state = page.getByTestId("library-unreadable");
  await expect(state).toContainText(cs("lib.trashUnreadable"));
  await expect(page.locator("main")).not.toContainText(cs("home.trashEmpty"));
  await page.unroute("**/list_deleted");
  await state.getByRole("button", { name: cs("err.retry") }).click();
  await expect(page.getByTestId("trash-list")).toContainText("V koši");
  await expect(state).toHaveCount(0);
  app.errors.length = 0;
});

// ---- Back from a job (HOME-09).

test("HOME-09: Back from a job shows the library as it was left", async ({ app, page }) => {
  for (let i = 1; i <= 24; i++) await setJob(await createExample("gable", `Dům ${String(i).padStart(2, "0")}`), { status: "ordered" });
  await createExample("gable", "Jiná");
  dateFile(await createExample("gable", "Dům z roku 2024"), 2024);
  await app.open();
  await search(page).fill("dum");
  await nav(page, cs("status.ordered")).click();
  const year = page.locator(".year select");
  await year.selectOption({ index: 1 });
  const chosen = await year.inputValue();
  await page.locator("thead").getByRole("button", { name: cs("lib.colName") }).click();
  await expect(page.locator("tbody tr")).toHaveCount(24);
  const last = row(page, "Dům 20");
  await last.click();
  const main = page.locator("main");
  await last.scrollIntoViewIfNeeded();
  const scroll = await main.evaluate((m) => m.scrollTop);
  expect(scroll).toBeGreaterThan(100);
  await last.dblclick();
  await expect(page.locator(".editor .statusbar")).toBeVisible();
  await page.getByRole("button", { name: cs("editor.back") }).click();
  await expect(search(page)).toHaveValue("dum");
  await expect(nav(page, cs("status.ordered"))).toHaveAttribute("aria-pressed", "true");
  await expect(year).toHaveValue(chosen);
  await expect(page.locator("thead th.c-name")).toHaveAttribute("aria-sort", "ascending");
  await expect(page.locator("tbody tr")).toHaveCount(24);
  await expect(last).toHaveClass(/\bsel\b/);
  await expect(last).toBeInViewport();
  await expect.poll(() => main.evaluate((m) => m.scrollTop)).toBe(scroll);
});

test("HOME-09: a job deleted while it was open is not selected on Back, and the search is kept", async ({ app, page, mcp }) => {
  const id = await createExample("gable", "Dům pryč");
  await createExample("gable", "Dům zůstal");
  await app.open({ prefs: { followAi: false } });
  await search(page).fill("dum");
  await app.openJob("Dům pryč");
  await app.saved();
  await mcp.call("delete_project", { id, summary: "Smazat" });
  await page.getByRole("button", { name: cs("editor.back") }).first().click();
  await expect.poll(() => names(page)).toEqual(["Dům zůstal"]);
  await expect(search(page)).toHaveValue("dum");
  await expect(page.locator("tbody tr.sel")).toHaveCount(0);
  await expect(page.locator("aside.detail")).toHaveCount(0);
  app.errors.length = 0;
});

// ---- The detail pane follows the list (HOME-10).

test("HOME-10: the detail pane closes when the filter or the search hides the selected job", async ({ app, page }) => {
  await setJob(await createExample("gable", "Objednaná"), { status: "ordered" });
  await createExample("hip", "Rozpracovaná");
  await app.open();
  const detail = page.locator("aside.detail");
  await row(page, "Objednaná").click();
  await expect(detail).toContainText("Objednaná");
  await nav(page, cs("status.draft")).click();
  await expect.poll(() => names(page)).toEqual(["Rozpracovaná"]);
  await expect(detail).toHaveCount(0);
  await nav(page, cs("lib.all")).click();
  await expect(page.locator("tbody tr")).toHaveCount(2);
  await expect(detail).toHaveCount(0);
  await row(page, "Objednaná").click();
  await search(page).fill("rozprac");
  await expect(detail).toHaveCount(0);
  // Still selected when the search keeps it in the list.
  await row(page, "Rozpracovaná").click();
  await search(page).fill("rozpracov");
  await expect(detail).toContainText("Rozpracovaná");
});

// ---- New job (HOME-11 to HOME-14).

test("HOME-11: while the job is being created New job says so and stays open; then the job opens", async ({ app, page }) => {
  await app.open();
  await openNewJob(page);
  const dlg = newJob(page);
  await dlg.getByLabel(cs("job.name")).fill("Pomalá");
  const create = dlg.getByRole("button", { name: cs("new.create") });
  await expect(create).toBeEnabled();
  const held = await hold(page, "save_project");
  await create.click();
  await expect.poll(() => held.held()).toBe(1);
  await expect(dlg).toContainText(cs("new.creating"));
  await expect(dlg.getByRole("button", { name: cs("common.cancel") })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(dlg).toBeVisible();
  await dlg.getByRole("button", { name: cs("common.close") }).click();
  await expect(dlg).toBeVisible();
  await page.mouse.click(5, 5);
  await expect(dlg).toBeVisible();
  held.release();
  await expect(page.locator(".editor input.title")).toHaveValue("Pomalá");
  expect(await listProjects()).toHaveLength(1);
});

test("HOME-12: a second double click on a past job while the first copy is made makes no second copy", async ({ app, page }) => {
  await createExample("gable", "Zdroj");
  await app.open();
  await openNewJob(page);
  const dlg = newJob(page);
  await dlg.getByRole("tab", { name: cs("new.past") }).click();
  const held = await hold(page, "duplicate_project");
  const asked: string[] = [];
  page.on("request", (r) => r.url().endsWith("/duplicate_project") && asked.push(r.url()));
  const past = dlg.getByRole("option").filter({ hasText: "Zdroj" });
  await past.dblclick();
  await expect.poll(() => held.held()).toBe(1);
  await past.dblclick();
  await dlg.getByLabel(cs("job.name")).press("Enter");
  held.release();
  await expect(page.locator(".editor .statusbar")).toBeVisible();
  expect(asked).toHaveLength(1);
  expect(await listProjects()).toHaveLength(2);
});

test("HOME-13: an example job that could not be finished is taken out of the library, so a retry leaves one job", async ({ app, page }) => {
  await app.open();
  await openNewJob(page);
  const dlg = newJob(page);
  await dlg.getByLabel(cs("job.name")).fill("Novák");
  await dlg.getByLabel(cs("job.customer")).fill("Jan Novák");
  await dlg.getByRole("tab", { name: cs("new.example") }).click();
  await page.route("**/save_project", (r) => r.fulfill({ json: { err: { code: "disk_full" } } }));
  const create = dlg.getByRole("button", { name: cs("new.create") });
  await create.click();
  await expect(app.toasts().filter({ hasText: cs("err.action.create") })).toBeVisible();
  await expect.poll(async () => (await listProjects()).length).toBe(0);
  await page.unroute("**/save_project");
  await expect(create).toBeEnabled();
  await create.click();
  await expect(page.locator(".editor input.title")).toHaveValue("Novák");
  const all = await listProjects();
  expect(all.map((p) => [p.name, p.job.customer])).toEqual([["Novák", "Jan Novák"]]);
  app.errors.length = 0;
});

test("HOME-14: New job finds the past jobs the library search finds", async ({ app, page }) => {
  await setJob(await createExample("gable", "Dům Łódź"), { customer: "Weiß" });
  await createExample("gable", "Jiná");
  await app.open();
  for (const q of ["lodz", "weiss"]) {
    await search(page).fill(q);
    await expect.poll(() => names(page)).toEqual(["Dům Łódź"]);
  }
  await openNewJob(page);
  const dlg = newJob(page);
  await dlg.getByRole("tab", { name: cs("new.past") }).click();
  for (const q of ["lodz", "weiss"]) {
    await dlg.getByPlaceholder(cs("new.pastSearch")).fill(q);
    await expect(dlg.getByRole("option")).toHaveCount(1);
    await expect(dlg.getByRole("option")).toContainText("Dům Łódź");
  }
});

// ---- The keyboard focus after an action (HOME-15).

test.describe("HOME-15: the focus after an action", () => {
  const three = async () => {
    for (const n of ["Dům A", "Dům B", "Dům C"]) await createExample("gable", n);
  };
  const byName = (page: Page) => page.locator("thead").getByRole("button", { name: cs("lib.colName") }).click();
  const press = async (page: Page, key: string) => {
    await page.locator("aside.detail").getByRole("button", { name: cs(key) }).focus();
    await page.keyboard.press("Enter");
  };

  test("HOME-15: after Duplicate the copy's row has the focus", async ({ app, page }) => {
    await three();
    await app.open();
    await byName(page);
    await row(page, "Dům B").click();
    await press(page, "card.duplicate");
    const copy = row(page, cs("lib.copyName", { name: "Dům B" }));
    await expect(copy).toBeFocused();
    await expect(copy).toHaveClass(/\bsel\b/);
  });

  test("HOME-15: after Delete the next row has the focus, then the previous, then the search field", async ({ app, page }) => {
    await three();
    await app.open();
    await byName(page);
    await row(page, "Dům B").click();
    await press(page, "card.delete");
    await expect(row(page, "Dům B")).toHaveCount(0);
    await expect(row(page, "Dům C")).toBeFocused();
    await page.keyboard.press("ArrowDown");
    await expect(row(page, "Dům C")).toHaveClass(/\bsel\b/);
    await press(page, "card.delete");
    await expect(row(page, "Dům A")).toBeFocused();
    await page.keyboard.press("Home");
    await press(page, "card.delete");
    await expect(page.locator("main .empty")).toBeVisible();
    await expect(search(page)).toBeFocused();
  });

  test("HOME-15: a Delete answered with No gives the focus back to its button", async ({ app, page }) => {
    await three();
    await app.open();
    await row(page, "Dům B").click();
    // The question stays open until the button, disabled meanwhile, has lost the focus.
    await page.evaluate(() => {
      window.confirm = (() => new Promise((r) => ((window as any).__no = () => r(false)))) as any;
    });
    const button = page.locator("aside.detail").getByRole("button", { name: cs("card.delete") });
    await press(page, "card.delete");
    await expect(button).toBeDisabled();
    await expect(button).not.toBeFocused();
    await page.evaluate(() => (window as any).__no());
    await expect(button).toBeFocused();
  });

  test("HOME-15: after Restore in the trash the next entry has the focus, at the end the Trash filter", async ({ app, page }) => {
    for (const n of ["Dům A", "Dům B"]) await bridge("delete_project", { id: await createExample("gable", n) });
    await app.open();
    await page.getByTestId("lib-trash").click();
    const items = page.getByTestId("trash-list").getByRole("listitem");
    await expect(items).toHaveCount(2);
    await items.first().getByRole("button").focus();
    await page.keyboard.press("Enter");
    await expect(items).toHaveCount(1);
    await expect(items.first().getByRole("button")).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(items).toHaveCount(0);
    await expect(page.getByTestId("lib-trash")).toBeFocused();
  });

  test("HOME-15: Restore in the delete notice puts the focus on the restored row", async ({ app, page }) => {
    await three();
    await app.open();
    await row(page, "Dům B").click();
    await press(page, "card.delete");
    await expect(row(page, "Dům B")).toHaveCount(0);
    await app.toasts().getByRole("button", { name: cs("home.restore") }).focus();
    await page.keyboard.press("Enter");
    await expect(row(page, "Dům B")).toBeFocused();
    await expect(row(page, "Dům B")).toHaveClass(/\bsel\b/);
  });

  test("HOME-15: the focus the user moved meanwhile is not taken away", async ({ app, page }) => {
    await three();
    await app.open();
    await row(page, "Dům B").click();
    const held = await hold(page, "duplicate_project");
    await press(page, "card.duplicate");
    await expect.poll(() => held.held()).toBe(1);
    await search(page).focus();
    held.release();
    await expect(row(page, cs("lib.copyName", { name: "Dům B" }))).toHaveClass(/\bsel\b/);
    await expect(search(page)).toBeFocused();
  });

  test("HOME-15: a card's menu gives the focus back to its button, and after Delete the next card has it", async ({ app, page }) => {
    await three();
    await app.open({ prefs: { libraryView: "grid" } });
    const cards = page.locator("article.card");
    await expect(cards).toHaveCount(3);
    const more = (n: number) => cards.nth(n).getByRole("button", { name: cs("card.more") });
    const choose = async (n: number, key: string) => {
      await more(n).focus();
      await page.keyboard.press("Enter");
      const item = cards.nth(n).getByRole("menuitem", { name: cs(key) });
      await expect(cards.nth(n).getByRole("menuitem").first()).toBeFocused();
      await item.focus();
      await page.keyboard.press("Enter");
    };
    const first = cards.filter({ hasText: "Dům A" });
    const at = (await cards.locator("h3").allTextContents()).indexOf("Dům A");
    await choose(at, "card.duplicate");
    await expect(cards).toHaveCount(4);
    await expect(first.filter({ hasNotText: cs("lib.copyName", { name: "Dům A" }) }).getByRole("button", { name: cs("card.more") })).toBeFocused();
    const next = await cards.nth(1).locator("h3").textContent();
    await choose(0, "card.delete");
    await expect(cards).toHaveCount(3);
    await expect(cards.filter({ has: page.getByRole("heading", { name: next!, exact: true }) }).locator("button.thumb")).toBeFocused();
  });
});

// ---- The list and the tiles (HOME-17 to HOME-19).

for (const [w, h] of [[1360, 860], [600, 420]] as const) {
  test(`HOME-17: the column headers stay on top of the scrolled list and hide no focused row at ${w} px`, async ({ app, page }) => {
    for (let i = 1; i <= 24; i++) await createExample("gable", `Řádek ${i}`);
    await page.setViewportSize({ width: w, height: h });
    await app.open();
    await expect(page.locator("tbody tr")).toHaveCount(24);
    await page.locator("tbody tr").first().focus();
    await page.keyboard.press("End");
    await expect(page.locator("tbody tr").last()).toBeFocused();
    const at = () =>
      page.evaluate(() => {
        const main = document.querySelector("main")!;
        const m = main.getBoundingClientRect();
        const head = document.querySelector("thead th")!.getBoundingClientRect();
        const row = document.activeElement!.getBoundingClientRect();
        return { scrolled: main.scrollTop, gap: Math.round(head.top - m.top), under: Math.round(head.bottom - row.top) };
      });
    const end = await at();
    expect(end.scrolled).toBeGreaterThan(200);
    // At the very top: no row shows above the headers.
    expect(end.gap).toBe(0);
    for (let i = 0; i < 20; i++) await page.keyboard.press("ArrowUp");
    expect((await at()).under).toBeLessThanOrEqual(1);
  });
}

test("HOME-18: opening one card's menu closes the other card's", async ({ app, page }) => {
  for (const n of ["A", "B", "C"]) await createExample("gable", `Karta ${n}`);
  await app.open({ prefs: { libraryView: "grid" } });
  const more = page.getByRole("button", { name: cs("card.more") });
  await expect(more).toHaveCount(3);
  for (let i = 0; i < 3; i++) {
    await more.nth(i).click();
    await expect(more.nth(i)).toHaveAttribute("aria-expanded", "true");
    await expect(page.getByRole("menu")).toHaveCount(1);
  }
});

test("HOME-19: a long search text without a space is shortened and never widens the library", async ({ app, page }) => {
  await createExample("gable", "Jedna");
  for (const [w, h] of [[1360, 860], [600, 420]]) {
    await page.setViewportSize({ width: w, height: h });
    await app.open();
    await search(page).fill("x".repeat(5000));
    await expect(page.locator("main .empty")).toContainText("xxx…");
    expect(await sideways(page)).toBeLessThanOrEqual(0);
  }
});

// ---- Texts that must fit (HOME-22).

for (const l of LOCALES) {
  test(`HOME-22: the detail pane's buttons fit from 961 px up in ${l}`, async ({ app, page }) => {
    await createExample("gable", "Sedlo");
    await app.open({ locale: l });
    await row(page, "Sedlo").click();
    for (const w of [961, 1024, 1180, 1181, 1360]) {
      await page.setViewportSize({ width: w, height: 700 });
      const out = await page.locator("aside.detail").evaluate((d) => {
        const box = d.getBoundingClientRect();
        const pad = parseFloat(getComputedStyle(d).paddingRight);
        return [...d.querySelectorAll<HTMLElement>(".detail-actions button")]
          .filter((b) => b.getBoundingClientRect().right > box.right - pad + 0.5 || b.scrollWidth > b.clientWidth || b.scrollHeight > b.clientHeight)
          .map((b) => b.innerText);
      });
      expect(out, `${w} px`).toEqual([]);
    }
  });

  test(`HOME-22: New job's tab names fit their tabs at 600x420 and 680 px in ${l}`, async ({ app, page }) => {
    await page.setViewportSize({ width: 600, height: 420 });
    await app.open({ locale: l });
    await openNewJob(page);
    await expect(newJob(page, l)).toBeVisible();
    for (const [w, h] of [[600, 420], [680, 430]]) {
      await page.setViewportSize({ width: w, height: h });
      const out = await page.locator(".modal .tabs").evaluate((s) => {
        const strip = s.getBoundingClientRect();
        return [...s.querySelectorAll<HTMLElement>("button")]
          .filter((b) => {
            const r = b.getBoundingClientRect();
            return b.scrollHeight > b.clientHeight || b.scrollWidth > b.clientWidth || r.right > strip.right || r.bottom > strip.bottom;
          })
          .map((b) => b.innerText);
      });
      expect(out, `${w} px`).toEqual([]);
    }
  });
}

// ---- Import (HOME-23).

test("HOME-23: a second press on Import while one import runs asks for no second file", async ({ app, page }) => {
  const id = await createExample("t-shape", "Na import");
  const file = scratchFile("import.tectorajob", "");
  await bridge("export_job", { id, path: file });
  await bridge("delete_project", { id });
  await app.open();
  const held = await hold(page, "import_job");
  await app.answerFileDialog(file, file);
  const button = page.getByRole("button", { name: cs("home.importJob") });
  await button.dblclick();
  await expect.poll(() => held.held()).toBe(1);
  await button.click();
  held.release();
  await expect(page.locator(".editor input.title")).toHaveValue("Na import");
  expect((await app.dialogs()).filter((d) => d.kind === "prompt")).toHaveLength(1);
  expect(await listProjects()).toHaveLength(1);
});
