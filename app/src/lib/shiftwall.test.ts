// A shifted wall the core refuses (`edit::transform::shift_wall`): the real reason, in every language.
import { afterEach, describe, expect, it } from "vitest";
import { i18n } from "./i18n.svelte";
import { transformRefusal } from "./errors";

const refusal = (code: string) => transformRefusal({ code: "refused", detail: `wall 0 beside it … (${code})` });

describe("a wall that cannot be shifted", () => {
  afterEach(() => {
    i18n.locale = "cs";
  });
  it("names the wall in line with it, the arc or the direction change", () => {
    const seen = new Set<string>();
    for (const locale of ["cs", "sk", "en", "de"] as const) {
      i18n.locale = locale;
      for (const code of ["shift_in_line", "shift_arc", "shift_no_length"]) {
        const r = refusal(code)!;
        expect(r.detail, `${locale} ${code}`).toBeNull();
        seen.add(r.text);
      }
    }
    expect(seen.size).toBe(12);
    i18n.locale = "en";
    expect(refusal("shift_in_line")!.text).toContain("lies in the same line");
  });
});
