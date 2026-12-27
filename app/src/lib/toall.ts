// The wall bar's "to all" buttons right after a value typed into the wall:
// the press commits the field, and the core may refuse that value before the
// click arrives. The old value must not go to the other walls then
// (audit r26 HUNT-2502, review UI-001).
import type { EdgeDef } from "./types";

type Start = { x: number; y: number };

/** The last wall edit the core refused: which wall, which values, and when (`performance.now()`). */
export type RefusedWall = { part: number; start: Start; keys: string[]; at: number };

/**
 * Whether a "to all" of `patch` pressed at `pressAt` follows a refusal of
 * one of its values on the same wall that the user had not seen at the press:
 * the value they meant is not the wall's, so nothing is applied.
 */
export function refusedBeforeAll(
  refused: RefusedWall | null,
  all: { part: number; start: Start; patch: Partial<EdgeDef>; pressAt: number },
): boolean {
  return (
    refused !== null &&
    refused.at >= all.pressAt &&
    refused.part === all.part &&
    refused.start.x === all.start.x &&
    refused.start.y === all.start.y &&
    refused.keys.some((k) => k in all.patch)
  );
}

/** When a button was pressed: the pointer-down of a click, or now for the keyboard. */
export function pressClock(now: () => number = () => performance.now()) {
  let downAt: number | null = null;
  return {
    down: () => void (downAt = now()),
    take(e: { detail: number }): number {
      const at = e.detail > 0 && downAt !== null ? downAt : now();
      downAt = null;
      return at;
    },
  };
}
