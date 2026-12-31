import { describe, expect, it } from "vitest";
import { DICTS, i18n } from "./i18n.svelte";
import { areaListShown, areaRows, failedParts, hasRoofWarning, joinedWith, objectCounts, offRoofWarning, resultWarnings, roofState, warningText } from "./results";
import type { CalcResult, Project, RoofWarning } from "./types";
import { num } from "./format";
import { defaultMaterialName } from "./materials";

const part = (name: string, joined_with?: number[]) => ({
  name,
  geometry: { faces: [], lines: [], gables: [], joined_with },
  quantities: {} as CalcResult["parts"][number]["quantities"],
});

describe("joinedWith", () => {
  it("takes the joins from the calculation, not from the plan", () => {
    // Two buildings 0.8 m apart with 0.5 m overhangs: the plan guess called
    // them joined, the calculation does not join them (ARCH-008).
    const apart = { parts: [part("A"), part("B")] } as unknown as CalcResult;
    expect(joinedWith(apart)).toEqual([[], []]);
    const joined = { parts: [part("A", [1]), part("B", [0])] } as unknown as CalcResult;
    expect(joinedWith(joined)).toEqual([[1], [0]]);
    expect(joinedWith(null)).toEqual([]);
  });
});

describe("areaRows", () => {
  it("lists the hand-drawn faces after the parts, and the rows add up to the total (UX-009)", () => {
    i18n.locale = "cs";
    const withArea = (name: string, roof_area: number) => ({ ...part(name), quantities: { roof_area } as CalcResult["parts"][number]["quantities"] });
    const result = {
      parts: [withArea("Hlavní", 152.73), withArea("Křídlo", 20.5)],
      manual_faces: [
        { label: "Stříška", pitch_deg: 60, area: 6 },
        { label: "", pitch_deg: 0, area: 8 },
      ],
      totals: { roof_area: 187.23 },
    } as unknown as CalcResult;
    const rows = areaRows(result);
    expect(rows.map((r) => r.name)).toEqual(["Hlavní", "Křídlo", "Stříška", "Plocha 2"]);
    expect(rows.map((r) => r.manual)).toEqual([false, false, true, true]);
    const sum = rows.reduce((s, r) => s + r.area, 0);
    expect(sum).toBeCloseTo(result.totals.roof_area, 9);
    // One part and one face: two rows, so the list is shown.
    const one = { parts: [withArea("A", 10)], manual_faces: [{ label: "", pitch_deg: 30, area: 2 }], totals: { roof_area: 12 } } as unknown as CalcResult;
    expect(areaRows(one).length).toBe(2);
    // Older results without the field: the parts only.
    const old = { parts: [withArea("A", 10)], totals: { roof_area: 10 } } as unknown as CalcResult;
    expect(areaRows(old).map((r) => r.name)).toEqual(["A"]);
    expect(areaRows(null)).toEqual([]);
  });
});

describe("warningText", () => {
  const kinds: RoofWarning[] = [
    { kind: "cut_exceeds_face", value: 27.34, edges: [0] },
    { kind: "dormer_off_roof", value: 0, dormer: 1 },
    { kind: "window_off_roof", value: 0, item: 0 },
    { kind: "chimney_off_roof", value: 0, item: 2 },
    { kind: "opening_off_roof", value: 0, item: 1 },
  ];
  it("names the window, chimney or opening left out, numbered from 1", () => {
    i18n.locale = "en";
    expect(warningText(kinds[2])).toContain("Roof window 1 ");
    expect(warningText(kinds[3])).toContain("Chimney 3 ");
    expect(warningText(kinds[4])).toContain("Opening 2 ");
    i18n.locale = "cs";
    expect(warningText(kinds[2])).toContain("Střešní okno 1 ");
  });
  it("names a window larger than its face, whose roof area is right (GEO-005)", () => {
    const own: RoofWarning = { kind: "cut_exceeds_face", value: 27.34, edges: [0], item: 1 };
    i18n.locale = "en";
    expect(warningText(own)).toContain("Roof window 2,");
    expect(warningText(own)).toContain("27.34 m² larger than the face");
    // True as well of a window lying in a chimney, deducted all the same (MODEL-019).
    expect(warningText(own)).toContain("What lies beyond the face is not taken off");
    expect(warningText(own)).not.toContain("too small");
    expect(warningText(kinds[0])).toContain("(27.34 m² below zero)");
    i18n.locale = "cs";
    expect(warningText(own)).toContain("Střešní okno 2 ");
    i18n.locale = "sk";
    expect(warningText(own)).toContain("Strešné okno 2 ");
    i18n.locale = "de";
    expect(warningText(own)).toContain("Dachfenster 2 ");
    i18n.locale = "cs";
  });
  it("says how far planes lie apart: cm, m and walls from 1 (TEST-007)", () => {
    const merged: RoofWarning = { kind: "merged_planes", value: 0.0225, edges: [0, 2] };
    const over: RoofWarning = { kind: "plane_over_wall", value: 2.0977, edges: [0, 2] };
    i18n.locale = "cs";
    expect(warningText(merged)).toContain("stěn 1 a 3");
    expect(warningText(merged)).toContain("2,25 cm");
    expect(warningText(over)).toContain("stěny 1");
    expect(warningText(over)).toContain("stěny 3");
    expect(warningText(over)).toContain("2,10 m");
    i18n.locale = "en";
    expect(warningText(merged)).toContain("walls 1 and 3");
    expect(warningText(merged)).toContain("2.25 cm");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      for (const w of [merged, over]) {
        const text = warningText(w);
        expect(text, `${locale} ${w.kind}`).not.toContain("{");
        expect(text, `${locale} ${w.kind}`).not.toMatch(/dacad|res\.warn/i);
        expect(text.length, `${locale} ${w.kind}`).toBeGreaterThan(30);
      }
    }
  });

  it("names the dormer without a roof from 1 with its width (MODEL-020)", () => {
    const w: RoofWarning = { kind: "dormer_without_roof", value: 2, dormer: 1 };
    i18n.locale = "cs";
    expect(warningText(w)).toContain("Vikýř 2");
    expect(warningText(w)).toContain("2,00 m");
    i18n.locale = "en";
    expect(warningText(w)).toContain("Dormer 2");
    expect(warningText(w)).toContain("2.00 m");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = warningText(w);
      expect(text, locale).not.toContain("{");
      expect(text, locale).not.toMatch(/dacad|res\.warn/i);
    }
    i18n.locale = "cs";
  });

  it("names the dormer whose top stands above its building's roof from 1, as built, under the own core (MODEL-020, CODE-001)", () => {
    const w: RoofWarning = { kind: "dormer_above_roof", value: 1.5, dormer: 0 };
    i18n.locale = "cs";
    expect(warningText(w)).toContain("Vikýř 1");
    expect(warningText(w)).toContain("1,50 m");
    i18n.locale = "en";
    expect(warningText(w)).toContain("Dormer 1");
    expect(warningText(w)).toContain("1.50 m above the highest point of its building's roof");
    expect(warningText(w)).not.toContain("too large");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = warningText(w);
      expect(text, locale).not.toContain("{");
      expect(text, locale).not.toMatch(/dacad|res\.warn/i);
    }
    // Without a dormer named the text stays.
    i18n.locale = "en";
    expect(warningText({ kind: "dormer_above_roof", value: 1.5 })).toContain("too large");
    i18n.locale = "cs";
  });

  it("names the dormer whose end stands above the roof from 1 with that height, as built (MODEL-020)", () => {
    const w: RoofWarning = { kind: "dormer_end_above_roof", value: 3, dormer: 0 };
    i18n.locale = "cs";
    expect(warningText(w)).toContain("Vikýř 1");
    expect(warningText(w)).toContain("3,00 m");
    i18n.locale = "en";
    expect(warningText(w)).toContain("Dormer 1");
    expect(warningText(w)).toContain("3.00 m above the roof under it");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = warningText(w);
      expect(text, locale).not.toContain("{");
      expect(text, locale).not.toMatch(/dacad|res\.warn/i);
    }
    i18n.locale = "cs";
  });

  it("names the dormer partly beside its building from 1 with the width along its front, never as a height (MODEL-020)", () => {
    const w: RoofWarning = { kind: "dormer_beside_building", value: 0.6, dormer: 1 };
    i18n.locale = "cs";
    expect(warningText(w)).toContain("Vikýř 2");
    expect(warningText(w)).toContain("0,60 m");
    i18n.locale = "en";
    expect(warningText(w)).toContain("Dormer 2");
    expect(warningText(w)).toContain("0.60 m");
    expect(warningText(w)).not.toMatch(/above|pitch/);
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = warningText(w);
      expect(text, locale).not.toContain("{");
      expect(text, locale).not.toMatch(/dacad|res\.warn/i);
    }
    i18n.locale = "cs";
  });

  it("names the two walls that may be on one line from 1, a wall beside another building alone (MODEL-026)", () => {
    const two: RoofWarning = { kind: "walls_near_line", value: 0.0103, edges: [2, 6] };
    const one: RoofWarning = { kind: "walls_near_line", value: 0.0125, edges: [3] };
    i18n.locale = "cs";
    expect(warningText(two)).toContain("Stěny 3 a 7");
    expect(warningText(two)).toContain("1,03 cm");
    expect(warningText(one)).toContain("Stěna 4");
    i18n.locale = "en";
    expect(warningText(two)).toContain("Walls 3 and 7 are offset from each other by 1.03 cm");
    expect(warningText(one)).toContain("Wall 4 is offset by 1.25 cm");
    i18n.locale = "cs";
  });

  it("tells eaves near one height by their height, not as walls apart in plan (MODEL-017)", () => {
    const near: RoofWarning = { kind: "walls_near_line", value: 0.0051, edges: [1, 2], code: "eave_height" };
    i18n.locale = "cs";
    expect(warningText(near)).toContain("Střechy stěn 2 a 3 se potkávají ve výškách, které se liší jen o 0,51 cm");
    i18n.locale = "en";
    expect(warningText(near)).toContain("The roofs of walls 2 and 3 meet at heights only 0.51 cm apart");
    // A gap of micrometres is none that is told as zero (MODEL-008).
    expect(warningText({ ...near, value: 2e-6 })).toContain("only <\u00a00.01 cm apart");
    expect(warningText({ ...near, value: 1.2e-4 })).toContain("only 0.01 cm apart");
    // The other wall stands on another building, which names it (MODEL-018).
    const one: RoofWarning = { ...near, edges: [3] };
    expect(warningText(one)).toContain("The eave of wall 4 and that of the neighbouring building are only 0.51 cm apart");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      expect(warningText(near), locale).not.toMatch(/\{|res\.warn/);
      expect(warningText(one), locale).not.toMatch(/\{|res\.warn/);
    }
    i18n.locale = "cs";
  });

  it("tells a wall missing under another roof as area that is missing, not as a bare overhang (MODEL-024)", () => {
    const two: RoofWarning = { kind: "layer_left_out", value: 1, edges: [6, 7] };
    const one: RoofWarning = { kind: "layer_left_out", value: 0.85, edges: [7] };
    const dormer: RoofWarning = { kind: "layer_left_out", value: 0.3, dormer: 1 };
    i18n.locale = "cs";
    expect(warningText(two)).toContain("Stěny 7, 8");
    expect(warningText(one)).toContain("Stěna 8");
    expect(warningText(dormer)).toContain("Vikýř 2");
    for (const w of [two, one, dormer]) expect(warningText(w)).toContain("Plocha střechy je menší, než má být");
    i18n.locale = "en";
    expect(warningText(two)).toContain("Walls 7, 8");
    expect(warningText(one)).toContain("Wall 8");
    expect(warningText(dormer)).toContain("Dormer 2");
    for (const w of [two, one, dormer]) expect(warningText(w)).toContain("The roof area is too small");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      for (const w of [two, one, dormer]) {
        expect(warningText(w), locale).not.toMatch(/\{|res\.warn/);
        expect(warningText(w), locale).not.toBe(warningText({ ...w, kind: "overhang_left_out" }));
      }
    }
    i18n.locale = "cs";
  });

  it("names the walls taken without their overhang from 1, one wall in the singular, a dormer's by its dormer (MODEL-024)", () => {
    const two: RoofWarning = { kind: "overhang_left_out", value: 0.5, edges: [2, 5] };
    const one: RoofWarning = { kind: "overhang_left_out", value: 0.45, edges: [3] };
    const dormer: RoofWarning = { kind: "overhang_left_out", value: 0.3, dormer: 1 };
    i18n.locale = "cs";
    expect(warningText(two)).toContain("Stěny 3, 6");
    // Part of the overhang may be roofed and counted (MATH-003).
    for (const w of [two, one, dormer]) expect(warningText(w)).toContain("není celý zastřešený");
    expect(warningText(two)).toContain("0,50 m");
    expect(warningText(one)).toContain("Stěna 4");
    expect(warningText(one)).toContain("0,45 m");
    expect(warningText(dormer)).toContain("Vikýř 2");
    i18n.locale = "en";
    expect(warningText(two)).toContain("Walls 3, 6");
    for (const w of [two, one, dormer]) expect(warningText(w)).toContain("not fully roofed");
    expect(warningText(one)).toContain("Wall 4");
    expect(warningText(one)).toContain("0.45 m");
    expect(warningText(dormer)).toContain("Dormer 2");
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      for (const w of [two, one, dormer]) {
        const text = warningText(w);
        expect(text, locale).not.toContain("{");
        expect(text, locale).not.toMatch(/dacad|res\.warn/i);
      }
    }
    i18n.locale = "cs";
  });

  it("has every new warning in all four languages", () => {
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      for (const w of kinds) expect(DICTS[locale][`res.warn.${w.kind}`], `${locale} ${w.kind}`).toBeTruthy();
      expect(DICTS[locale]["opening.tooLarge"], locale).toBeTruthy();
    }
  });
  it("fills in the values", () => {
    i18n.locale = "en";
    expect(warningText(kinds[0])).toContain("27.34");
    expect(warningText(kinds[1])).toContain("Dormer 2");
    expect(warningText(kinds[2])).not.toMatch(/DACAD|core/i);
  });
});

describe("warningText for every kind", () => {
  // A Record over the union: `npm run check` fails when types.ts gains a kind
  // this list lacks (the core test ui_texts.rs ties types.ts to check/mod.rs).
  const every: Record<RoofWarning["kind"], RoofWarning> = {
    outside_outline: { kind: "outside_outline", value: 0.31 },
    overlapping_faces: { kind: "overlapping_faces", value: 1.25 },
    area_mismatch: { kind: "area_mismatch", value: 0.034 },
    plane_over_wall: { kind: "plane_over_wall", value: 2.1, edges: [0, 2] },
    merged_planes: { kind: "merged_planes", value: 0.02, edges: [0, 2] },
    dormer_not_calculated: { kind: "dormer_not_calculated", value: 0, dormer: 1 },
    covered: { kind: "covered", value: 0 },
    cut_exceeds_face: { kind: "cut_exceeds_face", value: 3.5, edges: [0] },
    dormer_off_roof: { kind: "dormer_off_roof", value: 0, dormer: 0 },
    window_off_roof: { kind: "window_off_roof", value: 0, item: 0 },
    chimney_off_roof: { kind: "chimney_off_roof", value: 0, item: 0 },
    opening_off_roof: { kind: "opening_off_roof", value: 0, item: 0 },
    doubled_line: { kind: "doubled_line", value: 0.82 },
    far_from_origin: { kind: "far_from_origin", value: 30010 },
    no_roof_area: { kind: "no_roof_area", value: 0 },
    objects_overlap: { kind: "objects_overlap", value: 2 },
    dormer_above_roof: { kind: "dormer_above_roof", value: 9.65 },
    inside_another: { kind: "inside_another", value: 0 },
    buildings_coincide: { kind: "buildings_coincide", value: 84.6 },
    merged_materials: { kind: "merged_materials", value: 0, edges: [0, 1] },
    hidden_under_neighbour: { kind: "hidden_under_neighbour", value: 2.4 },
    uncovered_plan: { kind: "uncovered_plan", value: 15.3 },
    manual_face_crosses: { kind: "manual_face_crosses", value: 0, face: 1 },
    manual_faces_overlap: { kind: "manual_faces_overlap", value: 36, face: 0, other_face: 2 },
    manual_face_over_roof: { kind: "manual_face_over_roof", value: 8.25, face: 1 },
    tower_base_below_roof: { kind: "tower_base_below_roof", value: 1.2, towers: [0] },
    tower_eave_below_roof: { kind: "tower_eave_below_roof", value: 1.2, towers: [0] },
    line_length_negative: { kind: "line_length_negative", value: -0.006, code: "F" },
    break_on_gable: { kind: "break_on_gable", value: 0, edges: [1, 3] },
    no_eave_wall: { kind: "no_eave_wall", value: 0 },
    manual_face_too_few_corners: { kind: "manual_face_too_few_corners", value: 2, face: 1 },
    break_below_half_hip: { kind: "break_below_half_hip", value: 0, edges: [1, 3] },
    overhang_left_out: { kind: "overhang_left_out", value: 0.5, edges: [2, 5] },
    layer_left_out: { kind: "layer_left_out", value: 0.5, edges: [2, 5] },
    walls_near_line: { kind: "walls_near_line", value: 0.0103, edges: [2, 6] },
    dormer_beside_building: { kind: "dormer_beside_building", value: 0.6, dormer: 1 },
    dormer_without_roof: { kind: "dormer_without_roof", value: 2, dormer: 1 },
    dormer_end_above_roof: { kind: "dormer_end_above_roof", value: 3, dormer: 0 },
    object_partly_off_roof: { kind: "object_partly_off_roof", value: 0.4, objects: [{ kind: "chimney", index: 1 }] },
    window_past_face: { kind: "window_past_face", value: 0.6, item: 1 },
    tower_roof_blocked: { kind: "tower_roof_blocked", value: 2, towers: [1, 0] },
    unusual_face_size: { kind: "unusual_face_size", value: 12000, face: 1 },
    unusual_face_pitch: { kind: "unusual_face_pitch", value: 89.9, face: 1 },
    line_not_level: { kind: "line_not_level", value: 30, line: 1 },
    line_below_ground: { kind: "line_below_ground", value: -50, line: 1 },
    line_typed_length: { kind: "line_typed_length", value: 150, line: 1 },
    unusual_tower_height: { kind: "unusual_tower_height", value: 500, towers: [1] },
    tower_tier_on_point: { kind: "tower_tier_on_point", value: 1, towers: [1] },
    unusual_tower_size: { kind: "unusual_tower_size", value: 8, towers: [1] },
    flat_roof_dormer: { kind: "flat_roof_dormer", value: 0, dormer: 1 },
    manual_without_building: { kind: "manual_without_building", value: 3, face: 0, line: 1 },
    tower_without_building: { kind: "tower_without_building", value: 3.5, towers: [1] },
    manual_only: { kind: "manual_only", value: 5, face: 0 },
    manual_line_material: { kind: "manual_line_material", value: 2, face: 2, line: 9, lines: [9, 11], materials: [1, 2] },
  };
  it("gives a filled-in sentence for all 54 kinds in all four languages (TEST-003)", () => {
    expect(Object.keys(every)).toHaveLength(54);
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      for (const w of Object.values(every)) {
        expect(DICTS[locale][`res.warn.${w.kind}`], `${locale} ${w.kind}`).toBeTruthy();
        const text = warningText(w);
        expect(text, `${locale} ${w.kind}`).not.toContain("{");
        expect(text, `${locale} ${w.kind}`).not.toMatch(/dacad|res\.warn/i);
        expect(text.length, `${locale} ${w.kind}`).toBeGreaterThan(20);
      }
    }
    i18n.locale = "cs";
  });
  it("says of a window on the ridge that nothing books it, not that the list does (GEO-005)", () => {
    const list = { cs: "odečítá celé okno", sk: "odpočítava celé okno", en: "deducts the whole window", de: "zieht aber das ganze Fenster ab" };
    const both = { cs: "ani v seznamu pro ceník", sk: "ani v zozname pre cenník", en: "nor in the price-sheet list", de: "noch in der Liste für die Preistabelle" };
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const over = warningText(every.window_past_face);
      const on = warningText({ ...every.window_past_face, code: "no_face" });
      expect(over, locale).toContain(list[locale]);
      expect(on, locale).not.toContain(list[locale]);
      expect(on, locale).toContain(both[locale]);
      expect(on, locale).toContain(" 2 ");
      expect(on, locale).not.toContain("{");
    }
    i18n.locale = "cs";
  });
  it("says that hand-drawn faces give no roof and no 3D, and how many they are (PROD-011)", () => {
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = warningText(every.manual_only);
      expect(text, locale).toContain("5");
      expect(text, locale).toContain("3D");
      // The way out, by the name of the face's own button.
      expect(text, locale).toContain(DICTS[locale]["manual.toPart"]);
    }
    i18n.locale = "cs";
  });
  it("names the lines, the face and both coverings of lines round another covering (PROD-012)", () => {
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = warningText(every.manual_line_material);
      expect(text, locale).toContain("10, 12");
      expect(text, locale).toMatch(/\b3\b/);
      expect(text, locale).toContain(defaultMaterialName(1));
      expect(text, locale).toContain(defaultMaterialName(2));
    }
    i18n.locale = "cs";
  });
  it("claims nothing beyond the hand-drawn faces, as a tower may stand beside them (PROD-011)", () => {
    const only = { cs: /\bjen\b/i, sk: /\blen\b/i, en: /\bonly\b/i, de: /\bnur\b/i };
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      expect(warningText(every.manual_only), locale).not.toMatch(only[locale]);
    }
    i18n.locale = "cs";
  });
  it("words one line round another covering without a plural before its number (PROD-012)", () => {
    const plural = { cs: /^Střešní čáry \d/, sk: /^Strešné čiary \d/, en: /^Roof lines \d/, de: /^(Die )?Dachlinien \d/ };
    const one: RoofWarning = { ...every.manual_line_material, value: 1, line: 0, lines: [0] };
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const text = warningText(one);
      expect(text, locale).toMatch(/\b1\b/);
      expect(text, locale).not.toMatch(/\{|res\.warn/);
      expect(text, locale).not.toMatch(plural[locale]);
    }
    i18n.locale = "cs";
  });
  it("names the coverings as the job does, by default where it has no name (PROD-012)", () => {
    const project = { parts: [], material_names: ["Bobrovka", "Titanzinc", "", "", "", "Copper"] } as unknown as Project;
    const said = (materials: number[]) => {
      const warnings = [{ ...every.manual_line_material, materials }];
      return resultWarnings({ parts: [], warnings } as unknown as CalcResult, project)[0].text;
    };
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      expect(said([1, 2]), locale).toContain("Bobrovka");
      expect(said([1, 2]), locale).toContain("Titanzinc");
      expect(said([1, 2]), locale).not.toContain(defaultMaterialName(2));
      expect(said([6, 3]), locale).toContain("Copper");
      expect(said([6, 3]), locale).toContain(defaultMaterialName(3));
    }
    i18n.locale = "cs";
  });
  it("names the gable walls with a break and the face with too few corners (audit r24)", () => {
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      expect(warningText(every.break_on_gable), locale).toContain("2, 4");
      expect(warningText(every.break_below_half_hip), locale).toContain("2, 4");
      const few = warningText(every.manual_face_too_few_corners);
      expect(few, locale).toContain(" 2 ");
      expect(few, locale).toContain("(2)");
    }
    i18n.locale = "cs";
  });
  it("names one gable wall with a break in the singular (audit r25 UX-2406)", () => {
    const one: RoofWarning = { kind: "break_on_gable", value: 0, edges: [1] };
    const want = { cs: "Štít na stěně 2 ", sk: "Štít na stene 2 ", en: "The gable on wall 2 ", de: "Der Giebel an Wand 2 " };
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      expect(warningText(one), locale).toContain(want[locale]);
      expect(warningText(every.break_on_gable), locale).not.toContain(want[locale].trim());
    }
    i18n.locale = "cs";
  });
  it("names the hand-drawn face whose outline crosses itself by its number (HUNT-1801)", () => {
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      expect(warningText(every.manual_face_crosses), locale).toContain(" 2 ");
    }
    i18n.locale = "cs";
  });
  it("names both hand-drawn faces lying on each other and the shared area (HUNT-2002)", () => {
    for (const locale of Object.keys(DICTS) as (keyof typeof DICTS)[]) {
      i18n.locale = locale;
      const both = warningText(every.manual_faces_overlap);
      expect(both, locale).toMatch(/ 1 .* 3 /);
      expect(both, locale).toContain("36");
      const over = warningText(every.manual_face_over_roof);
      expect(over, locale).toContain(" 2 ");
      expect(over, locale).toMatch(/8[,.]25/);
    }
    i18n.locale = "cs";
  });
  it("puts the value into the sentences that report one", () => {
    i18n.locale = "en";
    expect(warningText(every.outside_outline)).toContain("0.31");
    expect(warningText(every.overlapping_faces)).toContain("1.25");
    expect(warningText(every.area_mismatch)).toContain("3.4");
    expect(warningText(every.merged_materials)).toMatch(/1\b[\s\S]*2\b/);
    expect(warningText(every.object_partly_off_roof)).toMatch(/2\b/);
    // The texts that say more with a code, a line or a second tower (INP-007).
    expect(warningText({ ...every.merged_materials, code: "flat_roof" })).not.toBe(warningText(every.merged_materials));
    expect(warningText({ ...every.unusual_face_size, code: "distance" })).not.toBe(warningText(every.unusual_face_size));
    expect(warningText({ ...every.doubled_line, line: 4 })).toMatch(/5\b/);
    expect(warningText({ ...every.tower_roof_blocked, towers: [1] })).not.toBe(warningText(every.tower_roof_blocked));
    i18n.locale = "cs";
  });
});

describe("roofState (ERRU-003)", () => {
  const failing = (name: string) => ({ ...part(name), geometry: { ...part(name).geometry, error: { kind: "open_faces" } } });
  it("is partial when only some buildings have no roof, so the others keep their figures", () => {
    const r = { parts: [part("A"), failing("B")] } as unknown as CalcResult;
    expect(roofState(r)).toBe("partial");
    expect(failedParts(r)).toEqual([1]);
  });
  it("is none when no building has a roof, ok when all have one", () => {
    expect(roofState({ parts: [failing("A")] } as unknown as CalcResult)).toBe("none");
    expect(roofState({ parts: [part("A"), part("B")] } as unknown as CalcResult)).toBe("ok");
    expect(roofState(null)).toBe("ok");
  });
  it("counts a building left out for its input as without roof (ERR-001, UI-004)", () => {
    // A pitch of 1° or a doubled corner: the core leaves the part out, so
    // it has no error, only problems, and its zeros are no figures.
    const left = { parts: [part("A"), part("B")], problems: [{ item: "part", index: 1, edge: 0, code: "pitch_range" }] };
    expect(roofState(left as unknown as CalcResult)).toBe("partial");
    expect(failedParts(left as unknown as CalcResult)).toEqual([1]);
    const alone = { parts: [part("A")], problems: [{ item: "part", index: 0, code: "too_few_edges" }] };
    expect(roofState(alone as unknown as CalcResult)).toBe("none");
    // A refused chimney leaves no building without its roof.
    const chimney = { parts: [part("A")], problems: [{ item: "chimney", index: 0, code: "bad_size" }] };
    expect(roofState(chimney as unknown as CalcResult)).toBe("ok");
  });
});

describe("an empty job shows no zero figures (UX-011)", () => {
  it("is empty with no building and no hand-drawn face", async () => {
    const { emptyRoof } = await import("./results");
    const base = { parts: [], totals: {}, codes: {}, problems: [] } as unknown as CalcResult;
    expect(emptyRoof(null)).toBe(true);
    expect(emptyRoof(base)).toBe(true);
    expect(emptyRoof({ ...base, manual_faces: [{ label: "1", pitch_deg: 30, area: 4 }] })).toBe(false);
    expect(emptyRoof({ ...base, parts: [{}] } as unknown as CalcResult)).toBe(false);
  });
});

describe("no result for a job with buildings is not an empty job (UX-101)", () => {
  it("says the calculation runs or failed, not that there is no building", async () => {
    const { missingResult } = await import("./results");
    const built = { parts: [{}], manual_faces: [] } as never;
    const empty = { parts: [], manual_faces: [] } as never;
    const fail = { code: "too_complex", title: "x", message: "too complex", detail: "" };
    expect(missingResult(built, null, null)).toBe("calculating");
    expect(missingResult(built, null, fail)).toBe("failed");
    expect(missingResult(empty, null, fail)).toBe("empty");
    expect(missingResult(empty, null, null)).toBe("empty");
    const r = { parts: [{}], totals: {}, codes: {}, problems: [] } as unknown as CalcResult;
    expect(missingResult(built, r, null)).toBeNull();
    // Without the job, the result decides as before.
    expect(missingResult(null, null, null)).toBe("empty");
  });
});

describe("a roof of hand-drawn faces only (UX-302)", () => {
  it("is a job with a face and no building", async () => {
    const { isFacesOnly } = await import("./results");
    expect(isFacesOnly({ parts: [], manual_faces: [{ points: [], pitch_deg: 30 }] })).toBe(true);
    expect(isFacesOnly({ parts: [{ name: "A", edges: [] }], manual_faces: [{ points: [], pitch_deg: 30 }] })).toBe(false);
    expect(isFacesOnly({ parts: [] })).toBe(false);
    expect(isFacesOnly(null)).toBe(false);
  });

  it("lists no line rows of zero, and every row for a building", async () => {
    const { lineRowsShown } = await import("./results");
    const rows = [{ code: "T", value: 0 }, { code: "F", value: 0.004 }, { code: "O", value: 6 }];
    expect(lineRowsShown(rows, true).map((r) => r.code)).toEqual(["O"]);
    expect(lineRowsShown(rows, false)).toHaveLength(3);
  });
});

describe("texts fixed in the round-4 wording group (UX-302)", () => {
  const sources = import.meta.glob(["./Results.svelte", "./AiPanel.svelte"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;
  it("the calculation steps' intro names the dormers the face rows deduct", () => {
    for (const [lang, word] of [["cs", "vikýře"], ["sk", "vikiere"], ["en", "dormers"], ["de", "Gauben"]] as const) expect(DICTS[lang]["bd.intro"]).toContain(word);
  });
  it("the doubled-lines hint names no cause the job may not have", () => {
    for (const [lang, word] of [["cs", "různou výškou"], ["sk", "rôznou výškou"], ["en", "different eave heights"], ["de", "unterschiedlicher Traufhöhe"]] as const)
      expect(DICTS[lang]["res.warn.doubled_line"]).not.toContain(word);
  });
  it("the AI tab's settings history has one colon, as the card", () => {
    expect(sources["./AiPanel.svelte"]).not.toContain("{rowLabel(r)}:");
  });
  it("the figure of a recalculation on its way is --text-2 on the hero (UI-305)", () => {
    expect(sources["./Results.svelte"]).toMatch(/\.results\.pending \.hero strong \{\s*color: var\(--text-2\);/);
  });
});

describe("an object placed on no roof face (audit 2026-11-23 UX-1401)", () => {
  const warned = (...warnings: RoofWarning[][]) =>
    ({ parts: warnings.map((w, i) => ({ ...part(`P${i}`), geometry: { ...part(`P${i}`).geometry, warnings: w } })) }) as unknown as CalcResult;
  it("finds the core's off-roof warning of the placed item in any building, nothing else", () => {
    const r = warned([{ kind: "chimney_off_roof", value: 0, item: 0 }], [{ kind: "window_off_roof", value: 0, item: 2 }]);
    expect(offRoofWarning(r, "window", 2)?.kind).toBe("window_off_roof");
    expect(offRoofWarning(r, "window", 1)).toBeNull();
    expect(offRoofWarning(r, "chimney", 0)?.kind).toBe("chimney_off_roof");
    expect(offRoofWarning(r, "opening", 0)).toBeNull();
    expect(offRoofWarning(warned([{ kind: "opening_off_roof", value: 0, item: 3 }]), "opening", 3)?.item).toBe(3);
    expect(offRoofWarning(null, "window", 0)).toBeNull();
  });
  it("marks the Results tab for a warning, not for a notice of the core", () => {
    expect(hasRoofWarning(warned([{ kind: "window_off_roof", value: 0, item: 0 }]))).toBe(true);
    expect(hasRoofWarning(warned([], [{ kind: "overlapping_faces", value: 1 }]))).toBe(true);
    // The area is known to be too small (MODEL-024).
    expect(hasRoofWarning(warned([{ kind: "layer_left_out", value: 1, edges: [7] }]))).toBe(true);
    for (const kind of ["plane_over_wall", "merged_planes", "far_from_origin", "overhang_left_out", "walls_near_line"] as const) {
      expect(hasRoofWarning(warned([{ kind, value: 1 }])), kind).toBe(false);
    }
    expect(hasRoofWarning(warned([]))).toBe(false);
    expect(hasRoofWarning(null)).toBe(false);
  });
});

describe("objectCounts (audit 2026-11-23 UX-1503)", () => {
  const win = (x: number) => ({ x, y: 0, width: 0.78, height: 1.18 });
  const sq = { corners: [{ x: 0, y: 0 }, { x: 1, y: 0 }, { x: 1, y: 1 }], height: 1 };
  const job = { windows: [win(1), win(2)], chimneys: [sq, sq], roof_openings: [sq], dormers: [] } as unknown as Project;
  // The core's counts (`quantities::object_counts`): the indices off the roof and left out, by kind.
  const result = (objects: Partial<Record<"windows" | "chimneys" | "roof_openings" | "dormers", { off_roof?: number[]; left_out?: number[] }>>) =>
    ({ parts: [part("A")], objects }) as unknown as CalcResult;
  it("takes what the core reported off the roof out of the counts on the roof", () => {
    const c = objectCounts(job, result({ windows: { off_roof: [1] }, roof_openings: { off_roof: [0] } }));
    expect(c.windows).toEqual([win(1)]);
    expect([c.chimneys, c.holes, c.dormers]).toEqual([2, 0, 0]);
    expect(c.off).toEqual({ windows: 1, chimneys: 0, holes: 1, dormers: 0 });
    i18n.locale = "en";
    expect(DICTS.en["res.obj.windows"].replace("{n}", String(c.windows.length))).toBe("Roof windows: 1");
    expect(DICTS.en["res.offRoof"].replace("{n}", String(c.off.windows))).toBe("off the roof: 1");
    for (const l of ["cs", "sk", "en", "de"] as const) expect(DICTS[l]["res.offRoof"], l).toContain("{n}");
  });
  it("counts everything on the roof without a result, and ignores an index the job does not have", () => {
    expect(objectCounts(job, null).off).toEqual({ windows: 0, chimneys: 0, holes: 0, dormers: 0 });
    expect(objectCounts(job, result({ chimneys: { off_roof: [7], left_out: [8] } })).chimneys).toBe(2);
  });
  it("counts a chimney, an opening and a dormer off the roof apart, each by its own index (TEST-1607)", () => {
    const withDormers = { ...job, dormers: [{}, {}] } as unknown as Project;
    const c = objectCounts(
      withDormers,
      result({ chimneys: { off_roof: [1] }, roof_openings: { off_roof: [0] }, dormers: { off_roof: [1] } }),
    );
    expect([c.chimneys, c.holes, c.dormers]).toEqual([1, 0, 1]);
    expect(c.off).toEqual({ windows: 0, chimneys: 1, holes: 1, dormers: 1 });
    expect(c.windows).toEqual([win(1), win(2)]);
  });

  it("counts a dormer the calculation left out apart from one off the roof (audit r25 UX-2405)", () => {
    const withDormers = { ...job, dormers: [{}, {}, {}] } as unknown as Project;
    const c = objectCounts(
      withDormers,
      result({ dormers: { off_roof: [2], left_out: [0] } }),
    );
    expect(c.dormers).toBe(1);
    expect(c.off.dormers).toBe(1);
    expect(c.uncalculated).toBe(1);
  });

  it("does not count a chimney, an opening or a window left out for its input as on the roof (MODEL-019)", () => {
    const c = objectCounts(job, result({ chimneys: { left_out: [0] }, roof_openings: { left_out: [0] }, windows: { left_out: [0] } }));
    expect([c.chimneys, c.holes, c.windows]).toEqual([1, 0, [win(2)]]);
    expect(c.leftOut).toEqual({ windows: 1, chimneys: 1, holes: 1 });
    expect(c.off).toEqual({ windows: 0, chimneys: 0, holes: 0, dormers: 0 });
  });
});

describe("a job of hand-drawn faces only (audit 2026-11-24 UX-1904, ERR-1901)", () => {
  const facesOnly = {
    parts: [],
    manual_faces: [{ label: "", pitch_deg: 30, area: 27.71 }],
    totals: { roof_area: 27.71 },
    codes: {},
    warnings: [{ kind: "manual_face_crosses", value: 0, face: 0 }],
  } as unknown as CalcResult;

  it("lists its one face under the areas, and a building's single row stays unlisted", () => {
    i18n.locale = "en";
    expect(areaListShown(areaRows(facesOnly), true)).toBe(true);
    const one = { parts: [{ ...part("A"), quantities: { roof_area: 10 } }], manual_faces: [] } as unknown as CalcResult;
    expect(areaListShown(areaRows(one), false)).toBe(false);
    expect(areaListShown([], true)).toBe(false);
  });

  it("shows the warnings that belong to no building, with no building name", () => {
    i18n.locale = "en";
    const w = resultWarnings(facesOnly);
    expect(w).toHaveLength(1);
    expect(w[0].part).toBeNull();
    expect(w[0].text).toContain(" 1 ");
    expect(resultWarnings(null)).toEqual([]);
  });

  it("marks the Results tab for a warning that belongs to no building, not for a notice (UI-2002)", () => {
    expect(hasRoofWarning(facesOnly)).toBe(true);
    const overlap = { ...facesOnly, warnings: [{ kind: "manual_faces_overlap", value: 36, face: 0, other_face: 1 }] } as unknown as CalcResult;
    expect(hasRoofWarning(overlap)).toBe(true);
    const notice = { ...facesOnly, warnings: [{ kind: "far_from_origin", value: 3000 }] } as unknown as CalcResult;
    expect(hasRoofWarning(notice)).toBe(false);
    // A flat take-off may be meant (PROD-011, PROD-012).
    for (const kind of ["manual_only", "manual_line_material"]) {
      const byHand = { ...facesOnly, warnings: [{ kind, value: 1, face: 0 }] } as unknown as CalcResult;
      expect(hasRoofWarning(byHand), kind).toBe(false);
    }
    expect(hasRoofWarning({ ...facesOnly, warnings: undefined } as unknown as CalcResult)).toBe(false);
  });
});

describe("line_length_negative (r22 MATH-2104)", () => {
  it("names the line code with its name and the negative total", () => {
    i18n.locale = "cs";
    const text = warningText({ kind: "line_length_negative", value: -0.006, code: "F" });
    expect(text).toContain("F Hřebeny");
    expect(text).toContain(num(-0.006));
    i18n.locale = "en";
    expect(warningText({ kind: "line_length_negative", value: -0.006, code: "G" })).toContain("G ");
    i18n.locale = "cs";
  });
});

describe("chimney row (UX-003 r1)", () => {
  it("names no chimneys when there are only tower shafts", async () => {
    const { chimneyRowLabel } = await import("./results");
    for (const loc of ["cs", "sk", "en", "de"] as const) {
      i18n.locale = loc;
      const d = DICTS[loc];
      const only = chimneyRowLabel(0, 1);
      expect(only, loc).toBe(d["res.obj.shafts"].replace("{k}", "1"));
      expect(only, loc).not.toContain(d["res.obj.chimneys"].replace("{n}", "0"));
      expect(chimneyRowLabel(2, 1), loc).toBe(d["res.obj.chimneysShafts"].replace("{n}", "2").replace("{k}", "1"));
      expect(chimneyRowLabel(2, 0), loc).toBe(d["res.obj.chimneys"].replace("{n}", "2"));
    }
  });
});
