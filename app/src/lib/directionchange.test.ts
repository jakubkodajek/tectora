// No wall without length in a building (owner decision 2026-12-29, INP-007):
// the editor offers nothing that makes or turns a direction change, names the
// rule when the core refuses one, and shows a stored one as text. What a
// click does is in app/e2e/editor.e2e.ts; the repo has no component harness.
import { describe, expect, it } from "vitest";
import { badValueText } from "./badvalues";
import { DICTS, i18n } from "./i18n.svelte";
import { parseWallRefusal, wallRefusalOf, wallRuleText } from "./wallrules";

const sources = import.meta.glob(["../**/*.svelte", "../**/*.ts", "!../**/*.test.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const LOCALES = Object.keys(DICTS) as (keyof typeof DICTS)[];

describe("a direction change in the editor", () => {
  it("is made by no button, menu entry or call", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    for (const gone of ["edge.addMarker", "insert_direction_change", "insertDirectionChange", "onmarker"]) {
      const files = Object.entries(sources).filter(([, s]) => s.includes(gone)).map(([f]) => f);
      expect(files, gone).toEqual([]);
    }
  });

  it("has no words left for making or turning one", () => {
    for (const l of LOCALES) {
      const left = ["edge.addMarker", "edge.addMarkerHint", "edge.flip"].filter((k) => k in DICTS[l]);
      expect(left, l).toEqual([]);
    }
  });

  it("shows the direction of a stored one as text, without a field", () => {
    const bar = Object.entries(sources).find(([f]) => f.endsWith("/RoofDefBar.svelte"))![1];
    // From the wall's kind to the fields of an ordinary wall.
    const from = bar.indexOf('t("edge.markerHint")');
    const shown = bar.slice(from, bar.indexOf("{:else}", from));
    expect(from).toBeGreaterThan(0);
    expect(shown).toContain('t("edge.direction")');
    expect(shown).not.toMatch(/<input|<button|setDirection/);
    expect(bar).toContain('t("edge.deleteMarker")');
  });

  it("is refused by the core with its building and wall named in every language", () => {
    const refusal = { owner: "part", index: 1, edge: 2, code: "direction_change" } as const;
    const text = "direction_change: part 1, edge 2: …";
    expect(parseWallRefusal(text)).toEqual(refusal);
    expect(wallRefusalOf({ code: "not_buildable", detail: text })).toEqual(refusal);
    const p = { parts: [{ name: "Dům", edges: [] }, { name: "Garáž", edges: [] }] } as never;
    const seen = new Set<string>();
    for (const l of LOCALES) {
      i18n.locale = l;
      const said = wallRuleText(refusal, p);
      expect(said, l).toContain("Garáž");
      expect(said, l).toContain(" 3: ");
      expect(said, l).toContain(DICTS[l]["build.rule.direction_change"]);
      expect(said, l).not.toMatch(/rule\.|prob\.|_/);
      expect(badValueText("direction_change"), l).toBe(DICTS[l]["build.rule.direction_change"]);
      seen.add(DICTS[l]["build.rule.direction_change"]);
    }
    expect(seen.size).toBe(4);
    i18n.locale = "cs";
  });
});

describe("a wall without length and without a direction", () => {
  it("is refused by the core with its building and wall named in every language (BAN-02)", () => {
    const refusal = { owner: "part", index: 1, edge: 2, code: "zero_length_wall" } as const;
    const text = "zero_length_wall: part 1, edge 2: …";
    expect(parseWallRefusal(text)).toEqual(refusal);
    expect(wallRefusalOf(refusal)).toEqual(refusal);
    expect(wallRefusalOf({ code: "not_buildable", detail: text })).toEqual(refusal);
    const p = { parts: [{ name: "Dům", edges: [] }, { name: "Garáž", edges: [] }] } as never;
    const seen = new Set<string>();
    for (const l of LOCALES) {
      i18n.locale = l;
      const said = wallRuleText(refusal, p);
      expect(said, l).toContain("Garáž");
      expect(said, l).toMatch(/ 3: .*1 cm/);
      expect(said, l).not.toMatch(/rule\.|prob\.|_/);
      seen.add(said);
    }
    expect(seen.size).toBe(4);
    i18n.locale = "cs";
  });
});
