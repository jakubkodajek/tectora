import { describe, expect, it } from "vitest";
import { DICTS, i18n, t } from "./i18n.svelte";
import { parseWallRefusal, wallRefusalOf, wallRuleText } from "./wallrules";

describe("the core's wall-rule refusals in the app (audit r25 HUNT-2402, ERR-2403)", () => {
  it("reads the core's refusal texts", () => {
    expect(parseWallRefusal("edge 0: break_below_eave: pitch break lies below the eave")).toEqual({ owner: "part", index: 0, edge: 0, code: "break_below_eave" });
    expect(parseWallRefusal("part 1, edge 2: break_on_gable: pitch breaks apply …")).toEqual({ owner: "part", index: 1, edge: 2, code: "break_on_gable" });
    expect(parseWallRefusal("design `x` was changed …: dormer 0, edge 1: half_hip_below_eave: …")).toEqual({ owner: "dormer", index: 0, edge: 1, code: "half_hip_below_eave" });
    expect(parseWallRefusal("edge 0: pitch_range: …")).toBeNull();
    expect(parseWallRefusal("Tower 1 would stand over chimney 1")).toBeNull();
  });

  it("takes an object, a text or nothing as the answer", () => {
    expect(wallRefusalOf(null)).toBeNull();
    expect(wallRefusalOf(undefined)).toBeNull();
    expect(wallRefusalOf({ owner: "part", index: 0, edge: 3, code: "break_duplicate" })).toEqual({ owner: "part", index: 0, edge: 3, code: "break_duplicate" });
    expect(wallRefusalOf({ code: "refused", message: "edge 1: break_below_half_hip: …" })?.code).toBe("break_below_half_hip");
    expect(wallRefusalOf({ code: "out_of_range", detail: "edge 2: break_below_eave: …" })?.edge).toBe(2);
    expect(wallRefusalOf({ code: "nope" })).toBeNull();
    expect(parseWallRefusal("edge 0: toString: x")).toBeNull();
  });

  it("names the building and the wall in every language, without a raw code", () => {
    const p = { parts: [{ name: "Dům", edges: [] }, { name: "Garáž", edges: [] }] } as never;
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      for (const code of ["break_on_gable", "break_below_eave", "break_duplicate", "half_hip_below_eave", "break_below_half_hip"]) {
        const text = wallRuleText({ owner: "part", index: 1, edge: 2, code }, p);
        expect(text, `${locale} ${code}`).toContain("„Garáž“");
        expect(text, `${locale} ${code}`).toContain(" 3: ");
        expect(text, `${locale} ${code}`).not.toMatch(/_|wallrule|prob\./);
      }
    }
    i18n.locale = "cs";
  });
});

describe("what cannot be a roof is refused with its reason (INP-007)", () => {
  const p = { parts: [{ name: "Dům", edges: [] }, { name: "Garáž", edges: [] }] } as never;

  it("reads the core's refusal texts and objects", () => {
    expect(parseWallRefusal("walls_cross: part 0, edge 2: …")).toEqual({ owner: "part", index: 0, edge: 2, code: "walls_cross" });
    expect(parseWallRefusal("the job changed: outline_too_thin: part 1: …")).toEqual({ owner: "part", index: 1, edge: null, code: "outline_too_thin" });
    expect(wallRefusalOf({ owner: "tower", index: 1, code: "height_range" })).toEqual({ owner: "tower", index: 1, edge: null, code: "height_range" });
    expect(wallRefusalOf({ code: "not_buildable", detail: "outline_too_thin: part 0: …; nothing was reverted" })?.code).toBe("outline_too_thin");
    expect(parseWallRefusal("toString: part 0: x")).toBeNull();
  });

  it("names the wall that was moved past the opposite one", () => {
    const r = parseWallRefusal("wall_past_opposite: part 1, edge 3: the wall would go past the opposite one");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      expect(wallRuleText(r!, p), locale).toMatch(/ 4: /);
    }
    i18n.locale = "cs";
  });

  it("names a hand-drawn line or face of an unknown covering (PROD-008)", () => {
    const line = wallRefusalOf("not_buildable: material_unknown: hand-drawn line 1: no material");
    expect(line).toEqual({ owner: "manual_line", index: 1, edge: null, code: "material_unknown" });
    expect(wallRefusalOf({ owner: "manual_face", index: 0, code: "material_unknown" })?.owner).toBe("manual_face");
    expect(wallRuleText(line!, p)).toBe(`${t("prob.item.manual_line", { n: 2 })}: ${t("build.rule.material_unknown")}`);
  });

  it("names the building in every language, with no raw code", () => {
    const codes = ["outline_too_thin", "walls_touch", "wall_past_opposite", "eave_range", "overhang_range", "height_range", "material_unknown", "priority_range", "walls_cross", "too_few_edges", "pitch_range"];
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      for (const code of codes) {
        const text = wallRuleText({ owner: "part", index: 1, edge: null, code }, p);
        expect(text, locale).toContain("Garáž");
        expect(text, `${locale} ${code}`).not.toMatch(/rule\.|prob\.|_/);
      }
    }
    i18n.locale = "cs";
  });
});

describe("a roof that would continue past no plain gable (PROD-013)", () => {
  const code = "roof_continues_not_plain_gable";
  it("is read from the core's refusal and worded in every language", () => {
    const r = parseWallRefusal(`part 1, edge 2: ${code}: the roof can continue only past a gable`);
    expect(r).toEqual({ owner: "part", index: 1, edge: 2, code });
    expect(wallRefusalOf({ owner: "dormer", index: 0, edge: 1, code })).toEqual({ owner: "dormer", index: 0, edge: 1, code });
    const p = { parts: [{ name: "Dům", edges: [] }, { name: "Garáž", edges: [] }] } as never;
    const seen = new Set<string>();
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = wallRuleText(r!, p);
      expect(text, locale).toContain("„Garáž“");
      expect(text, locale).not.toMatch(/_|wall\.rule|wallrule/);
      expect(text, `${locale}: no words of its own`).not.toContain(t("wallrule.other"));
      seen.add(text);
    }
    expect(seen.size).toBe(4);
    i18n.locale = "cs";
  });
});
