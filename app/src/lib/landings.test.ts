import { describe, expect, it } from "vitest";
import { lastGood, type Landing } from "./landings";
import type { Dormer } from "./types";

/** A dormer standing at `x`; only its place matters here. */
const dormer = (x: number) => ({ edges: [{ start: { x, y: 1 } }], end: { x: x + 2, y: 1 } }) as unknown as Dormer;
const landing = (index: number, place: Dormer, good: Dormer, gone = false): Landing => ({
  hold: { list: "dormers", index, gone, loose: false },
  place,
  step: 1,
  good: Promise.resolve(good),
});

describe("where a refused dormer goes back to", () => {
  const O = dormer(4);
  const P1 = dormer(6);
  const P2 = dormer(8);

  it("is where it was dragged from when no drop is judged", async () => {
    expect(await lastGood([], 0, O)).toEqual(O);
  });

  it("is what the drop it was dragged on from is judged to", async () => {
    expect(await lastGood([landing(0, P1, P1)], 0, dormer(6))).toEqual(P1);
    expect(await lastGood([landing(0, P1, O)], 0, dormer(6))).toEqual(O);
  });

  it("is not the place of a drop undone before the next drag", async () => {
    expect(await lastGood([landing(0, P1, P1)], 0, O)).toEqual(O);
  });

  it("is what the first drop is judged to when only the second was undone", async () => {
    expect(await lastGood([landing(0, P1, O), landing(0, P2, P2)], 0, P1)).toEqual(O);
  });

  it("does not follow another dormer's drop nor one an outside save took over", async () => {
    expect(await lastGood([landing(1, P1, O), landing(0, P1, O, true)], 0, P1)).toEqual(P1);
  });
});
