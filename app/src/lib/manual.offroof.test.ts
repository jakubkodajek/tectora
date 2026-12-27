import { describe, expect, it } from "vitest";
import { num } from "./format";
import { t } from "./i18n.svelte";
import { linesOffRoofText } from "./manual";

describe("the message about lines an edit left off the roof (GEO-012, R2-UI-04)", () => {
  const lines = (n: number) => Array.from({ length: n }, (_, line) => ({ line, value: 0.5 }));
  it("is one for all of them, with their number and the first names", () => {
    expect(linesOffRoofText([])).toBeNull();
    expect(linesOffRoofText(lines(1))).toBe(t("editor.lineOffRoof", { n: 1, v: num(0.5) }));
    expect(linesOffRoofText(lines(6))).toBe(t("editor.linesOffRoof", { n: 6, names: "1, 2, 3, 4, 5, 6" }));
    expect(linesOffRoofText(lines(12))).toBe(t("editor.linesOffRoof", { n: 12, names: "1, 2, 3, 4, 5, 6, …" }));
  });
  it("says of one line beside every roof that its tower is gone", () => {
    expect(linesOffRoofText([{ line: 2, value: 7, beside_roof: true }])).toBe(t("editor.lineBesideRoof", { n: 3 }));
  });
});
