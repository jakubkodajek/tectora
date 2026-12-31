// Hunt 2026-12-31-whole-ui FIELD-07: the core reads 89.999° as a gable
// (`model::GABLE_PITCH_DEG`, MODEL-005); the app's 0.001 missed it by a
// rounding of floating point and stored it as an eave.
import { describe, expect, it } from "vitest";
import { isGable, isUpright, type EdgeDef } from "./types";

describe("a wall the core reads as a gable (MODEL-005)", () => {
  it("is one in the app from 89.999° to 90.001°, both ends counted", () => {
    for (const deg of [89.999, 89.9995, 90, 90.0005, 90.001]) expect(isUpright(deg), String(deg)).toBe(true);
    expect(isGable({ pitch_deg: 89.999 } as EdgeDef)).toBe(true);
  });
  it("is an eave under it", () => {
    for (const deg of [89.9, 89.99, 89.9989, 90.0012, 120]) expect(isUpright(deg), String(deg)).toBe(false);
  });
});
