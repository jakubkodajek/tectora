// A dormer given a new kind or pitch, in the bar and in the dormer window: the
// front wall keeps its height and the eave follows, as MCP update_dormer does
// it (tectora-core `edit::dormers::reshaped`, INP-007).

import { api } from "./api";
import { defaultParams, type DormerKind, type DormerParams } from "./dormers";
import type { Project } from "./types";

/** The kinds with a front pitch: between them it carries over where the core says it can. */
export const fronted = (k: DormerKind) => k === "shed" || k === "trapezoid";

/**
 * `next`, which an edit of its shape made of `was`, with the eave and the front
 * pitch the core gives it. `frontTyped`: its front pitch is the user's.
 */
export async function reshaped(project: Project, was: DormerParams, next: DormerParams, frontTyped: boolean): Promise<DormerParams> {
  const asked = { ...next, eave_height: was.eave_height };
  // Made a kind with a front pitch, it starts from the usual one of that kind.
  if (fronted(next.kind) && next.kind !== was.kind && !frontTyped) {
    asked.front_pitch_deg = defaultParams(next.kind, next.start, next.angle, next.eave_height).front_pitch_deg;
  }
  return { ...asked, ...(await api.dormerShape(project, was, asked, frontTyped)) };
}
