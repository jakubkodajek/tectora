import { afterEach, describe, expect, it } from "vitest";
import { badValueFromDetail, badValueReason, badValueShort, badValueText, badValueTitle, objectNoticeText } from "./badvalues";
import { buildDormer, defaultParams, fitHalfHip, halfHipMax } from "./dormers";
import { describeError, dormerRefusal } from "./errors";
import { i18n, t } from "./i18n.svelte";
import { inputWarnings } from "./plausible";
import type { CalcResult } from "./types";

const locale = i18n.locale;
afterEach(() => (i18n.locale = locale));

const CODES = ["dormer_below_roof", "dormer_pitch", "dormer_segments", "dormer_width", "dormer_overhang", "dormer_half_hip", "dormer_direction", "dormer_too_high", "object_too_small", "chimney_height"];

describe("a value no roof has (INP-007)", () => {
  it("is read back from the core's text and said in every language with its object", () => {
    for (const l of ["cs", "sk", "en", "de"] as const) {
      i18n.locale = l;
      for (const code of CODES) {
        const b = badValueFromDetail(`${code}: ${code.startsWith("dormer") ? "dormer" : "roof opening"} 1: the English reason`);
        expect(b).toEqual({ code, kind: code.startsWith("dormer") ? "dormer" : "roof_opening", index: 1 });
        const text = badValueReason(b!);
        expect(text).toContain("2: ");
        expect(text).not.toMatch(/[{}_]|English/);
        expect(badValueTitle(b!)).not.toMatch(/\./);
      }
    }
  });

  it("names an input the calculation leaves out", () => {
    const b = badValueFromDetail("eave_negative: dormer 0: edge index 1: eave height must be zero or positive")!;
    expect(badValueReason(b)).toBe(`${t("prob.item.dormer", { n: 1 })}: ${t("prob.eave_negative")}`);
    expect(badValueFromDetail("bad_size: roof window 2: x")).toEqual({ code: "bad_size", kind: "window", index: 2 });
    expect(badValueFromDetail("line_length: hand-drawn line 0: x")).toEqual({ code: "line_length", kind: "manual_line", index: 0 });
    expect(badValueReason(badValueFromDetail("face_pitch: hand-drawn face 1: x")!)).toBe(`${t("prob.item.manual_face", { n: 2 })}: ${t("prob.face_pitch")}`);
  });

  it("is one short sentence beside the pointer", () => {
    for (const code of CODES) expect(badValueShort({ kind: "dormer", index: 0, code })).not.toMatch(/\.( |$)/);
  });

  it("does not take other refusals for one", () => {
    for (const d of [null, "", "objects_overlap: chimney 1 would lie on chimney 0", "object_off_roof: chimney 1 would lie 0.06 m²", "constructor: dormer 1: x"]) {
      expect(badValueFromDetail(d)).toBeNull();
    }
    expect(badValueText("constructor")).toBeNull();
  });

  it("names the object in a refused save, a refused revert and a refused dormer edit", () => {
    const detail = "chimney_height: chimney 0: its top at 60 m stands 55.66 m above the roof under it";
    const want = badValueReason({ code: "chimney_height", kind: "chimney", index: 0 });
    for (const code of ["out_of_range", "not_buildable"]) expect(describeError({ code, detail }, "save").message).toBe(want);
    expect(dormerRefusal({ code: "out_of_range", detail })).toBe(want);
    expect(dormerRefusal({ code: "dormer_direction", detail: "x" })).toBe(t("dormer.err.direction"));
    // A wall rule a revert breaks names the wall (`parseWallRefusal`).
    expect(describeError({ code: "not_buildable", detail: "edge 0: break_below_eave: x" }).message).toContain(t("wall.rule.break_below_eave"));
    // The wall of a dormer that cannot be one is said the same way.
    expect(describeError({ code: "not_buildable", detail: "eave_negative: dormer 0, edge 2: x" }).message).toContain(t("prob.eave_negative"));
  });
});

describe("the notices of the objects", () => {
  it("stand in the Results with the object, in every language", () => {
    for (const l of ["cs", "sk", "en", "de"] as const) {
      i18n.locale = l;
      for (const kind of ["unusual_object_size", "chimney_below_roof", "dormer_below_roof", "dormer_direction", "object_on_taller_building", "unusual_pitch"]) {
        const n = { kind, object: { kind: "window", index: 2 }, part: 0, value: 1.5 };
        const text = objectNoticeText(n)!;
        expect(text.startsWith(t("prob.item.window", { n: 3 }))).toBe(true);
        expect(text).not.toMatch(/[{}]/);
        const listed = inputWarnings({ parts: [], manual_lines: [] }, { parts: [], object_notices: [n] } as unknown as CalcResult);
        expect(listed).toEqual([{ part: null, text }]);
      }
    }
  });
  it("name a chimney far too high, in every language", () => {
    for (const l of ["cs", "sk", "en", "de"] as const) {
      i18n.locale = l;
      const text = objectNoticeText({ kind: "chimney_too_high", object: { kind: "chimney", index: 0 }, value: 25 })!;
      expect(text.startsWith(t("prob.item.chimney", { n: 1 }))).toBe(true);
      expect(text).toContain("25");
      expect(text).not.toMatch(/[{}]/);
    }
  });
  it("of a kind this version does not know are left out", () => {
    expect(objectNoticeText({ kind: "toString", object: { kind: "dormer", index: 0 }, value: 1 })).toBeNull();
  });
});

describe("the half-hip of a dormer", () => {
  const p = (width: number, pitch = 45) => ({ ...defaultParams("half_hip", { x: 0, y: 0 }, 0, 4), width, pitch_deg: pitch });
  it("starts below the ridge, as in the core", () => {
    expect(fitHalfHip(p(2)).half_hip_height).toBe(0.6);
    // 0.4 m of rise.
    expect(fitHalfHip(p(0.8)).half_hip_height).toBe(0.24);
    expect(buildDormer(fitHalfHip(p(0.8))).edges.find((e) => e.half_hip)?.half_hip?.height).toBe(4.24);
    expect(fitHalfHip({ ...p(0.8), kind: "gable" }).half_hip_height).toBe(0.6);
  });
  it("has the ridge as its bound", () => {
    expect(halfHipMax(p(2))).toBeCloseTo(0.998, 6);
    expect(halfHipMax(p(2))!).toBeLessThan(1);
  });
});
