import { describe, expect, it } from "vitest";
import { pressClock, refusedBeforeAll, type RefusedWall } from "./toall";

const start = { x: 0, y: 0 };
const refused = (keys: RefusedWall["keys"], at: number): RefusedWall => ({ part: 0, start, keys, at });

describe("a \"to all\" press right after a refused value of the wall (HUNT-2502, UI-001)", () => {
  it("applies nothing when the refusal of the same value came after the press", () => {
    expect(refusedBeforeAll(refused(["pitch_deg"], 120), { part: 0, start, patch: { pitch_deg: 40 }, pressAt: 100 })).toBe(true);
    expect(refusedBeforeAll(refused(["eave_height"], 120), { part: 0, start, patch: { eave_height: 3, overhang: 0.5 }, pressAt: 100 })).toBe(true);
    expect(refusedBeforeAll(refused(["overhang"], 120), { part: 0, start, patch: { eave_height: 3, overhang: 0.5 }, pressAt: 100 })).toBe(true);
  });

  it("applies the stored value on a press made after the refusal was on screen", () => {
    expect(refusedBeforeAll(refused(["pitch_deg"], 90), { part: 0, start, patch: { pitch_deg: 40 }, pressAt: 100 })).toBe(false);
    expect(refusedBeforeAll(null, { part: 0, start, patch: { pitch_deg: 40 }, pressAt: 100 })).toBe(false);
  });

  it("is not stopped by the refusal of another value, wall or building", () => {
    const press = { part: 0, start, patch: { material: 2 }, pressAt: 100 };
    expect(refusedBeforeAll(refused(["pitch_deg"], 120), press)).toBe(false);
    const pitch = { ...press, patch: { pitch_deg: 40 } };
    expect(refusedBeforeAll({ ...refused(["pitch_deg"], 120), part: 1 }, pitch)).toBe(false);
    expect(refusedBeforeAll({ ...refused(["pitch_deg"], 120), start: { x: 5, y: 0 } }, pitch)).toBe(false);
  });
});

describe("when a button was pressed", () => {
  it("is the pointer-down of a click, once, and the moment itself for the keyboard", () => {
    let now = 100;
    const clock = pressClock(() => now);
    clock.down();
    now = 900;
    expect(clock.take({ detail: 1 })).toBe(100);
    expect(clock.take({ detail: 1 })).toBe(900);
    clock.down();
    now = 950;
    expect(clock.take({ detail: 0 })).toBe(950);
  });
});
