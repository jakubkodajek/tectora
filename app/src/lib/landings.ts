// A dormer's drop lands in the job at once and is judged by the core while
// the user goes on (`dormerLanded` in Editor.svelte): which place the core
// allowed a refused one goes back to.

import type { Hold } from "./jobedits";
import type { Dormer } from "./types";

/** A drop the core judges now: the dormer, where it was dropped, its undo step, and where it stands once it is judged. */
export type Landing = { hold: Hold; place: Dormer; step: number; good: Promise<Dormer> };

/**
 * The place a drop of dormer `index` from `from` goes back to when the core
 * refuses it: `from`, or what the drop that put it there is judged to when
 * it is still out. A drop the user undid meanwhile is not that one: the
 * dormer was dragged from the place before it.
 */
export async function lastGood(landings: readonly Landing[], index: number, from: Dormer): Promise<Dormer> {
  const at = JSON.stringify(from);
  const put = landings.filter((l) => !l.hold.gone && l.hold.index === index && JSON.stringify(l.place) === at).at(-1);
  return put ? put.good : from;
}
