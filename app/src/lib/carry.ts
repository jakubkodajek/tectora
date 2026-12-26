// A dormer moved, turned or copied takes the chimneys, windows and openings
// on its own roof along (core `edit::carry`, `INP-005`): which ones and where
// they land is the core's word, as for the MCP tools.

import { api } from "./api";
import type { ItemRef } from "./items";
import type { Project } from "./types";

const KIND = { chimney: "chimney", window: "window", roof_opening: "hole" } as const;

/** Whether `p` has anything a dormer could carry: no question to the core otherwise. */
export const carriesAny = (p: Project) => !!(p.chimneys.length || p.windows?.length || p.roof_openings?.length);

/** `project` with the lists of `from` that a dormer changes by carrying. */
export function takeCarried(project: Project, from: Project) {
  project.chimneys = from.chimneys;
  if (from.windows) project.windows = from.windows;
  if (from.roof_openings) project.roof_openings = from.roof_openings;
}

/**
 * Completes the edit from `before` to `next` that moved, turned or copied
 * dormer `from` (number `to` after it), in `next` itself; returns what went
 * along, by the numbers after. Without an answer nothing does: the check of
 * the edit that follows says what is in the way.
 */
export async function carryAlong(before: Project, next: Project, from: number, to = from): Promise<ItemRef[]> {
  if (!carriesAny(before)) return [];
  try {
    const r = await api.carryDormer(before, next, from, to);
    if (r.carried.length) takeCarried(next, r.project);
    return r.carried.map((c) => ({ kind: KIND[c.kind], index: c.index }));
  } catch {
    return [];
  }
}
