import { describe, expect, it } from "vitest";
import { coveringRowValue, otherCoverings } from "./results";
import type { CalcResult } from "./types";

// PROD-007: on a roof of tiles and sheet metal the Results rows are the
// tiles' lines and the metal has rows of its own (bug report 2026-12-29,
// Batelov 134: the metal lean-to's eave and verges were in the tiles' rows).
const result = {
  covering_lines: {
    tiles: { codes: { F: 25.06, K: 13.61, OL: 23.4, OR: 12.66, OS: 0.96, T: 32.73 }, groups: { O: 37.02, W: 0 } },
    other: [{ material: 2, codes: { OL: 3.3, OR: 3.3, P: 7.15, T: 7.15 }, groups: { O: 6.6, W: 0 } }],
  },
} as unknown as CalcResult;

describe("line rows by covering (PROD-007)", () => {
  it("gives a row the tiles' length, O from the core's group", () => {
    const tiles = result.covering_lines!.tiles;
    expect(coveringRowValue(tiles, "T")).toBe(32.73);
    expect(coveringRowValue(tiles, "O")).toBe(37.02);
    expect(coveringRowValue(tiles, "G")).toBe(0);
    expect(coveringRowValue(tiles, "W")).toBe(0);
  });

  it("lists every other covering with only the rows it has", () => {
    expect(otherCoverings(result)).toEqual([
      {
        material: 2,
        rows: [
          { code: "T", value: 7.15 },
          { code: "O", value: 6.6 },
          { code: "P", value: 7.15 },
        ],
      },
    ]);
  });

  it("has no other covering on a roof of one", () => {
    expect(otherCoverings({ covering_lines: null } as unknown as CalcResult)).toEqual([]);
    expect(otherCoverings(null)).toEqual([]);
  });

  it("reads no inherited member as a code", () => {
    expect(coveringRowValue({ codes: {}, groups: {} }, "constructor")).toBe(0);
  });
});
