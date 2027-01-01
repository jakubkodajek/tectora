// Ctrl+D pressed again while the copy before it is still with the core
// (EDUI-06): the selection moves to a copy only once it is stored, so the
// second press used to copy the original again, onto the first copy's place.
// Each press here copies what a slow press would: the copy the one before made.

import type { Hold } from "./jobedits";

/** One press of Duplicate, queued. */
export interface Copying {
  /** What to copy, asked at the press's turn; null when the copy it waited for was not made. */
  source(): Hold | null;
  /** The press is over: `copy` is what it made, null for nothing. */
  done(copy: Hold | null): void;
}

export function copyChain(): (pressed: Hold) => Copying {
  /** The presses under way and the item each was for: the original and the copies made from it. */
  let members: Hold[] = [];
  let last: { copy: Hold | null } | null = null;
  return (pressed) => {
    const follows = last && members.some((m) => !m.gone && m.list === pressed.list && m.index === pressed.index) ? last : null;
    const mine: { copy: Hold | null } = { copy: null };
    const chain = follows ? members : (members = [pressed]);
    last = mine;
    return {
      source: () => (follows ? follows.copy : pressed),
      done(copy) {
        mine.copy = copy;
        if (copy) chain.push(copy);
        if (last === mine) {
          last = null;
          members = [];
        }
      },
    };
  };
}
