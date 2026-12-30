import { legend, sheetNames } from "./linecodes";
import { defaultMaterialName } from "./materials";
import { describe, expect, it } from "vitest";
import { coveringNames, coveringRowValue, coveringSharesText, legendLengths, otherCoverings } from "./results";
import type { CalcResult } from "./types";
import tabSource from "./Breakdown.svelte?raw";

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
        codes: { OL: 3.3, OR: 3.3, P: 7.15, T: 7.15 },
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

// PROD-007: the Calculation tab's line totals are of every covering; on a
// roof of tiles and sheet metal each says how much is whose (bug report
// 2026-12-29: "T Okapy 39,88 m" there, 32,73 m in the Results).
describe("line totals by covering in the Calculation tab (PROD-007)", () => {
  const name = (m: number) => ({ 1: "Taška", 2: "Plech" })[m] ?? `M${m}`;
  const length = (v: number) => `${v.toFixed(2).replace(".", ",")} m`;

  it("names each covering's part of a total", () => {
    const shares = [
      { material: 1, total: 32.73 },
      { material: 2, total: 7.15 },
    ];
    expect(coveringSharesText(shares, name, length)).toBe("Taška 32,73 m · Plech 7,15 m");
  });

  it("names the coverings of a line", () => {
    const both = [
      { material: 1, total: 5 },
      { material: 2, total: 5 },
    ];
    expect(coveringNames(both, 5, name, length)).toBe("Taška, Plech");
    expect(coveringNames([{ material: 2, total: 5 }], 5, name, length)).toBe("Plech");
  });

  it("says how much of a line is along each covering", () => {
    const shares = [
      { material: 1, total: 4 },
      { material: 2, total: 8 },
    ];
    expect(coveringNames(shares, 12, name, length)).toBe("Taška 4,00 m, Plech 8,00 m");
  });

  it("says nothing on a roof of one covering", () => {
    expect(coveringSharesText(undefined, name, length)).toBe("");
    expect(coveringSharesText([], name, length)).toBe("");
    expect(coveringNames(undefined, 5, name, length)).toBe("");
  });

  it("shows the shares and the lines' coverings in the tab", () => {
    const src = tabSource;
    expect(src).toMatch(/data-testid="bd-line-coverings"[^>]*>\{coveringSharesText\(g\.coverings/);
    expect(src.match(/coveringNames\(l\.coverings/g)?.length).toBe(2);
  });
});

// PROD-007: an own material past the five default ones, never named, has a
// name on the plan sheet too, not the bare "material 6".
it("names every material a job can hold on the plan sheet", () => {
  const names = sheetNames();
  expect(names["material.6"]).toBe(defaultMaterialName(6));
  expect(names["material.255"]).toBe(defaultMaterialName(255));
});

// PROD-007 (issue 133, GAP-UI-003): 0,00 m under the tiles hid the metal's length.
describe("the codes the Results legend names (PROD-007)", () => {
  const metal = (codes: { [code: string]: number }) => ({ codes });

  it("names a code that is 0 under the tiles and has a length under another covering", () => {
    const of = legendLengths({ O: 0, OS: 0 }, [metal({ OS: 5 })]);
    expect(of.OS).toBe(5);
    expect(legend(["O"], of)).toContain("(OS ");
    // The other way round, and of two other coverings, too.
    expect(legendLengths({ OS: 5 }, [metal({ OS: 0 })]).OS).toBe(5);
    expect(legendLengths({}, [metal({ OS: 5 }), metal({ OS: 0 })]).OS).toBe(5);
  });

  it("does not name a code that is 0 under every covering", () => {
    expect(legend(["O"], legendLengths({ OS: 0 }, [metal({ OS: 0 }), metal({ OS: 0.001 })]))).not.toContain("OS");
  });

  it("keeps the legend of a roof of one covering and of a roof of two, in its order", () => {
    const codes = { WS: 4.72, OR: 13, OL: 13, T: 40 };
    expect(legendLengths(codes, [])).toEqual(codes);
    const { tiles, other } = result.covering_lines!;
    const rows = ["T", "F", "K", "O", "P"];
    const before = Object.assign({}, ...other.map((o) => o.codes), tiles.codes);
    expect(legend(rows, legendLengths(tiles.codes, other))).toBe(legend(rows, before));
  });

  it("reads no inherited member as a code", () => {
    expect(legendLengths({ constructor: 2 } as unknown as { [code: string]: number }, [])).toEqual({ constructor: 2 });
  });
});
