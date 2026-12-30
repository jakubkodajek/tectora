// Where the 3D view puts roof windows and chimneys on a dormer (PROD-009,
// GAP-UI-001): height and slope are of the one face the object lies on. A
// window took its height from the main roof and its slope from the dormer.

import { describe, expect, it } from "vitest";
import { hostParts } from "./dormers";
import { chimneyTop, windowPlane, type Poly3 } from "./scene3d";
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

const window = (x: number, y: number) => ({ x, y, width: 0.3, height: 0.4 });
const square = (x: number, y: number, s: number) => [{ x, y }, { x: x + s, y }, { x: x + s, y: y + s }, { x, y: y + s }];

describe("a roof window lies in the face it is seen on", () => {
  it("on a dormer: the dormer's height and slope", () => {
    const z = windowPlane(result, window(4.3, 1.2))!;
    // The west slope is z = 5 + (x - 4); the main roof is at 4.2 m there.
    for (const p of [{ x: 4.3, y: 1.2 }, { x: 4.6, y: 1.2 }, { x: 4.3, y: 1.6 }]) expect(z(p)).toBeCloseTo(5 + (p.x - 4), 9);
    const east = windowPlane(result, window(5.4, 1.2))!;
    expect(east({ x: 5.7, y: 1.4 })).toBeCloseTo(6 - 0.7, 9);
  });

  it("on the main roof beside a dormer: the main roof's", () => {
    const z = windowPlane(result, window(2, 1))!;
    for (const p of [{ x: 2, y: 1 }, { x: 2.3, y: 1.3 }]) expect(z(p)).toBeCloseTo(3 + p.y, 9);
  });

  it("off the roof: none", () => {
    expect(windowPlane(result, window(20, 1))).toBeNull();
    expect(windowPlane(null, window(4.3, 1.2))).toBeNull();
  });
});

describe("a chimney without a height stands on the roof it is seen on", () => {
  const roof = hostParts(result, undefined, true).top;

  it("on a dormer: from the dormer's roof, 1 m above it", () => {
    const h = chimneyTop({ corners: square(4.2, 1.2, 0.4), height: 0 }, roof);
    expect(h.bottom).toBeCloseTo(5.2 - 0.3, 9);
    expect(h.top).toBeCloseTo(5.6 + 1, 9);
  });

  it("on the main roof: from the main roof", () => {
    const h = chimneyTop({ corners: square(1, 1, 0.5), height: 0 }, roof);
    expect(h.bottom).toBeCloseTo(4 - 0.3, 9);
    expect(h.top).toBeCloseTo(4.5 + 1, 9);
  });

  it("a height of its own stays", () => {
    expect(chimneyTop({ corners: square(4.2, 1.2, 0.4), height: 8 }, roof).top).toBe(8);
  });

  it("the roof of the walls alone is without the dormer, as before", () => {
    expect(hostParts(result).top({ x: 4.5, y: 1.5 })).toBeCloseTo(4.5, 9);
    expect(roof({ x: 4.5, y: 1.5 })).toBeCloseTo(5.5, 9);
  });
});
