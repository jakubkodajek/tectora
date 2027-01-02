// How far a dormer's front wall, depth or ridge may be typed before the eave
// that follows from it leaves the range the core takes: past it the core
// says nothing about the roof under the dormer and the window lost the very
// fields to correct it with (FIELD-04).

import { eaveFor, type DormerParams, type HostSlope, type SectionTarget } from "./dormers";
import { within } from "./limits";
import { MAX_VALUE } from "./numeric.svelte";

/** The smallest value each of those fields takes, m. */
export const TARGET_MIN = { wall_height: 0, depth: 0.01, ridge_length: 0.01 };
type Key = keyof typeof TARGET_MIN;

/** Why `target` cannot be typed (its field's range), or null when the eave it gives is in range. */
export function eaveOutOfReach(p: DormerParams, host: HostSlope, target: SectionTarget): string | null {
  const [key, v] = Object.entries(target)[0] as [Key, number];
  const eave = (x: number) => eaveFor(p, host, { [key]: x } as unknown as SectionTarget);
  const over = (x: number) => {
    const e = eave(x);
    return typeof e === "number" && e > MAX_VALUE;
  };
  if (!over(v)) return null;
  // The eave rises with each of the three: the last millimetre still in range.
  let lo = 0;
  let hi = Math.ceil(v * 1000);
  while (hi - lo > 1) {
    const mid = Math.floor((lo + hi) / 2);
    if (over(mid / 1000)) hi = mid;
    else lo = mid;
  }
  const why = within(v, { min: TARGET_MIN[key], max: lo / 1000 });
  return why === true ? null : why;
}
