// Audit 2026-12-14 r4: wording of notices in all four languages.
import { describe, expect, it } from "vitest";
import { DICTS, i18n } from "./i18n.svelte";

const LOCALES = Object.keys(DICTS) as (keyof typeof DICTS)[];
const each = (f: (l: keyof typeof DICTS) => void) => {
  for (const l of LOCALES) {
    i18n.locale = l;
    f(l);
  }
  i18n.locale = "cs";
};

describe("a folder that cannot be opened (UI-403)", () => {
  it("is said as a folder, not as attached files, in every language", async () => {
    const { describeError } = await import("./errors");
    const { t } = await import("./i18n.svelte");
    each((l) => {
      expect(DICTS[l]["err.action.folder"], l).toBeTruthy();
      for (const code of ["not_writable", "io", "invalid_value"]) {
        const d = describeError({ code }, "folder");
        expect(d.title, `${l} ${code}`).toBe(t("err.action.folder"));
        expect(d.title, `${l} ${code}`).not.toBe(t("err.action.files"));
      }
    });
  });
});
