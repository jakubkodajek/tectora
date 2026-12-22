import { describe, expect, it } from "vitest";
import { nonConvexOpenings, openingBox, outlineCrosses } from "./openings";
import { emptyProject, type CalcResult } from "./types";

// The editor makes chimneys through the core (`chimney_from_rect`); the same
// rounding here builds the input. The core's own tests of `reshape_opening`
// and `chimney_from_rect` (edit/openings.rs) carry the former reshapeOpening
// cases.
function chimneyFromRect(r: { x: number; y: number; width: number; depth: number; rotation: number; height: number }) {
  const a = (r.rotation * Math.PI) / 180;
  const u = { x: Math.cos(a), y: Math.sin(a) };
  const p = (s: number, t: number) => ({ x: +(r.x + u.x * s - u.y * t).toFixed(3), y: +(r.y + u.y * s + u.x * t).toFixed(3) });
  return { corners: [p(0, 0), p(r.width, 0), p(r.width, r.depth), p(0, r.depth)], height: r.height };
}

describe("openingBox", () => {
  it("reads a chimney placed along a wall at any angle", () => {
    // Corners rounded to mm used to fail the old rectangle test at most
    // angles, which left the chimney without size fields.
    for (let deg = 0; deg < 360; deg++) {
      const c = chimneyFromRect({ x: 3.217, y: 1.433, width: 0.62, depth: 0.45, rotation: deg, height: 8 });
      const b = openingBox(c.corners)!;
      expect(b, `${deg}`).not.toBeNull();
      expect(Math.abs(b.width - 0.62)).toBeLessThan(2e-3);
      expect(Math.abs(b.depth - 0.45)).toBeLessThan(2e-3);
      const r = (((b.rotation - deg) % 360) + 360) % 360;
      expect(r < 0.2 || r > 359.8, `${deg}: ${b.rotation}`).toBe(true);
    }
  });

  it("reads a chimney turned to 40° as typed, 0,8 x 0,6, not 0,801 (r23 UI-2204)", () => {
    // The corners the core wrote for 0,8 x 0,6 at 40° (sides 0.79921, 0.59985, 0.80074, 0.60114).
    const corners = [
      { x: 0.8, y: 4.606 },
      { x: 1.412, y: 5.12 },
      { x: 1.027, y: 5.58 },
      { x: 0.413, y: 5.066 },
    ];
    const b = openingBox(corners)!;
    expect(b.width).toBe(0.8);
    expect(b.depth).toBe(0.6);
    // At every angle the size reads within a millimetre of what was typed.
    for (let deg = 0; deg < 360; deg++) {
      const c = chimneyFromRect({ x: 3.217, y: 1.433, width: 0.62, depth: 0.45, rotation: deg, height: 8 });
      const box = openingBox(c.corners)!;
      expect(Math.abs(box.width - 0.62), `${deg}`).toBeLessThanOrEqual(1.0001e-3);
      expect(Math.abs(box.depth - 0.45), `${deg}`).toBeLessThanOrEqual(1.0001e-3);
    }
  });

  it("gives no box for a polygon without area", () => {
    expect(openingBox([{ x: 0, y: 0 }, { x: 1, y: 0 }, { x: 2, y: 0 }])).toBeNull();
  });
});

describe("openingBox: only a rounded rectangle is read as typed (r24 TEST-2308 V6)", () => {
  it("a shape whose opposite sides differ by a centimetre keeps its extent, not their mean", () => {
    // Sides 0,80 and 0,81: no millimetre rounding of a typed rectangle, so the extent (0,81) stands.
    const b = openingBox([{ x: 0, y: 0 }, { x: 0.8, y: 0 }, { x: 0.81, y: 1 }, { x: 0, y: 1 }])!;
    expect(b.width).toBe(0.81);
    expect(b.depth).toBe(1);
  });
});

describe("an outline that crosses itself (MODEL-019)", () => {
  // An L-shaped chimney, one that crosses itself and an opening that does.
  const at = (...c: [number, number][]) => ({ corners: c.map(([x, y]) => ({ x, y })), height: 9 });
  const project = {
    ...emptyProject("x"),
    chimneys: [at([1, 1], [3, 1], [3, 2], [2, 2], [2, 3], [1, 3]), at([5, 1], [7, 1], [5.5, 2.5], [6, 2.5])],
    roof_openings: [at([5, 1], [7, 1], [7, 3], [6, 0.5], [5, 3])],
  };
  const result = {
    problems: [
      { item: "chimney", index: 1, code: "outline_crosses" },
      { item: "opening", index: 0, code: "outline_crosses" },
      { item: "part", index: 0, edge: 1, code: "walls_cross" },
    ],
  } as unknown as CalcResult;

  it("is told by the core's problem, by kind and index", () => {
    expect(outlineCrosses(result, "chimney", 1)).toBe(true);
    expect(outlineCrosses(result, "hole", 0)).toBe(true);
    expect(outlineCrosses(result, "chimney", 0)).toBe(false);
    expect(outlineCrosses(result, "hole", 1)).toBe(false);
    expect(outlineCrosses(result, "window", 0)).toBe(false);
    expect(outlineCrosses(null, "chimney", 1)).toBe(false);
  });

  it("does not stop the calculation as a non-convex one does", () => {
    expect(nonConvexOpenings(project, result)).toEqual([{ kind: "chimney", index: 0 }]);
  });
});
