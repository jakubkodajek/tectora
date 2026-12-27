// The export window's note on a roof of mixed coverings: the price-sheet
// list holds the tiles only (UX-002).
import { describe, expect, it } from "vitest";
import type { ListSummary } from "./api";
import { listsTilesOnly } from "./exportlist";
import dialogSource from "./ExportDialog.svelte?raw";

const summary = (...materials: number[]): ListSummary => ({
  decimals: 3,
  windows: [],
  faces: [],
  wall_area: null,
  materials: materials.map((material) => ({ material, area: 10 })),
  lines: [],
});

describe("the note that the list holds the tiles only (UX-002)", () => {
  it("shows with tiles and another covering in the core's area rows", () => {
    expect(listsTilesOnly(summary(1, 2))).toBe(true);
    expect(listsTilesOnly(summary(1, 3, 6))).toBe(true);
  });

  it("stays away where the core leaves nothing out", () => {
    expect(listsTilesOnly(summary(1))).toBe(false);
    expect(listsTilesOnly(summary(2))).toBe(false);
    // Without tiles the core lists every face and line (`tiles_only`).
    expect(listsTilesOnly(summary(2, 3))).toBe(false);
    expect(listsTilesOnly(summary())).toBe(false);
    expect(listsTilesOnly(null)).toBe(false);
  });

  it("is shown by the export window", () => {
    const src = dialogSource;
    expect(src).toMatch(/\{#if listsTilesOnly\(summary\)\}[^{]*\{t\("export\.tilesOnly"\)\}/);
  });
});
