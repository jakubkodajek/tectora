// Where the 3D view puts roof windows and chimneys on a dormer (PROD-009,
// GAP-UI-001): a window's height and slope are of the one face it lies on;
// it took its height from the main roof and its slope from the dormer.

import { describe, expect, it } from "vitest";
import { hostParts } from "./dormers";
import { chimneyTop, dormerRoofs, windowSeat, type Poly3 } from "./scene3d";
import type { CalcResult } from "./types";

/** The core's number of a dormer's face (usize::MAX as JSON reads it). */
const DORMER = 18446744073709552000;

/**
 * A house 10 x 8 m, eaves at 3 m, both slopes 45 degrees (z = 3 + y in
 * front), and on its front slope a gable dormer from x = 4 to 6 with its
 * front at y = 1: eaves at 5 m, ridge x = 5 at 6 m, 45 degrees to the sides.
 */
const face = (edge: number, polygon: Poly3) => ({ edge, pitch_deg: 45, polygon, area: 1 });
const result = {
  parts: [
    {
      geometry: {
        faces: [
          face(0, [[0, 0, 3], [10, 0, 3], [10, 4, 7], [0, 4, 7]]),
          face(2, [[10, 8, 3], [0, 8, 3], [0, 4, 7], [10, 4, 7]]),
          face(DORMER, [[4, 1, 5], [5, 1, 6], [5, 3, 6], [4, 2, 5]]),
          face(DORMER, [[5, 1, 6], [6, 1, 5], [6, 2, 5], [5, 3, 6]]),
        ],
      },
    },
  ],
} as unknown as CalcResult;

const dormer = (r: CalcResult) => dormerRoofs(r.parts[0].geometry.faces.filter((f) => f.edge === DORMER).map((f) => f.polygon));

/**
 * The same house with a dormer 0.6 m wider on every side but the back: walls
 * from x = 4 to 6 at y = 1, its roof from x = 3.4 to 6.6 from y = 0.4, eaves
 * at 5.2 m, ridge x = 5 at 6.8 m.
 */
const wide = {
  parts: [
    {
      geometry: {
        faces: [
          ...result.parts[0].geometry.faces.slice(0, 2),
          face(DORMER, [[3.4, 0.4, 5.2], [5, 0.4, 6.8], [5, 3.8, 6.8], [3.4, 2.2, 5.2]]),
          face(DORMER, [[5, 0.4, 6.8], [6.6, 0.4, 5.2], [6.6, 2.2, 5.2], [5, 3.8, 6.8]]),
        ],
      },
    },
  ],
} as unknown as CalcResult;

const window = (x: number, y: number, width = 0.3, height = 0.4) => ({ x, y, width, height });
const square = (x: number, y: number, s: number) => [{ x, y }, { x: x + s, y }, { x: x + s, y: y + s }, { x, y: y + s }];

describe("a roof window lies in one face", () => {
  it("on a dormer: the dormer's height and slope", () => {
    const { z } = windowSeat(result, dormer(result), window(4.3, 1.2))!;
    // The west slope is z = 5 + (x - 4); the main roof is at 4.2 m there.
    for (const p of [{ x: 4.3, y: 1.2 }, { x: 4.6, y: 1.2 }, { x: 4.3, y: 1.6 }]) expect(z(p)).toBeCloseTo(5 + (p.x - 4), 9);
    const east = windowSeat(result, dormer(result), window(5.4, 1.2))!;
    expect(east.z({ x: 5.7, y: 1.4 })).toBeCloseTo(6 - 0.7, 9);
  });

  it("across a dormer's ridge: still the dormer's, by the face at its corner", () => {
    const { z } = windowSeat(result, dormer(result), window(4.8, 1.2))!;
    expect(z({ x: 4.8, y: 1.2 })).toBeCloseTo(5.8, 9);
  });

  it("flush with a dormer's side, a strip of 5 mm aside at most: the dormer's", () => {
    const side = (x: number) => windowSeat(result, dormer(result), window(x, 1.2))!.z({ x: 4.3, y: 1.2 });
    expect(side(4)).toBeCloseTo(5.3, 9);
    expect(side(3.996)).toBeCloseTo(5.3, 9);
    expect(side(3.98)).toBeCloseTo(4.2, 9);
  });

  it("on the main roof beside a dormer: the main roof's", () => {
    const { z } = windowSeat(result, dormer(result), window(2, 1))!;
    for (const p of [{ x: 2, y: 1 }, { x: 2.3, y: 1.3 }]) expect(z(p)).toBeCloseTo(3 + p.y, 9);
  });

  it("begun under a dormer's side overhang: the house's, plan and height", () => {
    const seat = windowSeat(wide, dormer(wide), window(6.2, 1, 0.8, 0.6))!;
    // Level along the house's eave, 0.6 m up its slope of 45 degrees.
    const up = 0.6 * Math.SQRT1_2;
    const want = [[6.2, 1], [7, 1], [7, 1 + up], [6.2, 1 + up]];
    seat.outline.forEach((p, k) => {
      expect(p.x).toBeCloseTo(want[k][0], 9);
      expect(p.y).toBeCloseTo(want[k][1], 9);
      expect(seat.z(p)).toBeCloseTo(3 + p.y, 9);
    });
  });

  it("wholly on the overhang: the dormer's", () => {
    const { z } = windowSeat(wide, dormer(wide), window(6.1, 1))!;
    expect(z({ x: 6.1, y: 1 })).toBeCloseTo(5.7, 9);
  });

  it("off the roof: none", () => {
    expect(windowSeat(result, dormer(result), window(20, 1))).toBeNull();
    expect(windowSeat(null, [], window(4.3, 1.2))).toBeNull();
  });
});

describe("dormerRoofs", () => {
  const beside = (dx: number): Poly3[] => [
    [[dx, 0, 5], [dx + 1, 0, 6], [dx + 1, 3, 6], [dx, 2, 5]],
    // Its ridge in two pieces: no corner in common with the other face there.
    [[dx + 1, 0.5, 6], [dx + 2, 0, 5], [dx + 2, 2, 5], [dx + 1, 2.5, 6]],
  ];

  it("faces along one ridge are one roof, two dormers side by side are two", () => {
    expect(dormerRoofs([...beside(0), ...beside(4)]).map((r) => r.length)).toEqual([2, 2]);
    // Overhangs that touch in plan, one lower than the other.
    const low = beside(2).map((f) => f.map(([x, y, z]) => [x, y, z - 0.4] as [number, number, number]));
    expect(dormerRoofs([...beside(0), ...low]).map((r) => r.length)).toEqual([2, 2]);
  });

  it("faces that share one corner are not one roof", () => {
    expect(dormerRoofs([[[0, 0, 5], [1, 0, 5], [1, 1, 5]], [[1, 1, 5], [2, 1, 5], [2, 2, 5]]])).toHaveLength(2);
    expect(dormerRoofs([])).toEqual([]);
  });
});

describe("a chimney stands through every roof and ends above the one seen", () => {
  const range = (r: CalcResult, corners: { x: number; y: number }[], height = 0) => chimneyTop({ corners, height }, hostParts(r, undefined, true).top, hostParts(r).top);

  it("on a dormer: out of the main roof, 1 m above the dormer's", () => {
    const h = range(result, square(4.2, 1.2, 0.4));
    expect(h.bottom).toBeCloseTo(4.2 - 0.3, 9);
    expect(h.top).toBeCloseTo(5.6 + 1, 9);
  });

  it("under a dormer's overhang, before its front and half beside it: from the main roof, not in the air", () => {
    const front = range(wide, square(4.2, 0.5, 0.3));
    expect(front.bottom).toBeCloseTo(3.5 - 0.3, 9);
    expect(front.top).toBeCloseTo(6.3 + 1, 9);
    const side = range(wide, square(6.1, 1.8, 0.3));
    expect(side.bottom).toBeCloseTo(4.8 - 0.3, 9);
    const half = range(wide, square(6.5, 1, 0.3));
    expect(half.bottom).toBeCloseTo(4 - 0.3, 9);
    expect(half.top).toBeCloseTo(5.3 + 1, 9);
  });

  it("on the main roof: from the main roof", () => {
    const h = range(result, square(1, 1, 0.5));
    expect(h.bottom).toBeCloseTo(4 - 0.3, 9);
    expect(h.top).toBeCloseTo(4.5 + 1, 9);
  });

  it("where no main roof is: from the dormer's", () => {
    const h = chimneyTop({ corners: square(4.2, 1.2, 0.4), height: 0 }, hostParts(result, undefined, true).top, () => null);
    expect(h.bottom).toBeCloseTo(5.2 - 0.3, 9);
  });

  it("a height of its own stays", () => {
    expect(range(result, square(4.2, 1.2, 0.4), 8).top).toBe(8);
  });

  it("the roof of the walls alone is without the dormer, as before", () => {
    expect(hostParts(result).top({ x: 4.5, y: 1.5 })).toBeCloseTo(4.5, 9);
    expect(hostParts(result, undefined, true).top({ x: 4.5, y: 1.5 })).toBeCloseTo(5.5, 9);
  });
});
