import { describe, expect, it } from "vitest";
import { kindOf, MANUAL_CODES, withQueued } from "./manual";
import type { ManualLine } from "./types";

describe("plan colour of a hand-drawn line (TEST-1403)", () => {
  it("gives the counted codes their kind and every other code, prototype names too, none", () => {
    expect(kindOf("T")).toBe("eave");
    expect(kindOf("WS")).toBe("abutment");
    expect(kindOf("M")).toBeNull();
    expect(MANUAL_CODES.filter((c) => kindOf(c)).length).toBe(13);
    for (const code of ["constructor", "toString", "__proto__", "hasOwnProperty"]) expect(kindOf(code), code).toBeNull();
  });
});

describe("withQueued (issue 130)", () => {
  const line = { a: [0, 0, 3], b: [4, 0, 3], code: "T", label: "okap" } as unknown as ManualLine;
  it("shows the last value chosen of each field, also one put back", () => {
    expect(withQueued(line, [{ code: "F" }, { length: 5 }, { code: "T" }])).toEqual({ ...line, code: "T", length: 5 });
    expect(withQueued(line, [{ length: 5 }, { length: null }]).length).toBeNull();
  });
  it("is the stored item when nothing is under way, and never changes it", () => {
    expect(withQueued(line, [])).toBe(line);
    withQueued(line, [{ label: "jinak" }]);
    expect(line.label).toBe("okap");
  });
});
