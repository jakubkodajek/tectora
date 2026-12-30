// The states the editor went through since the job it last read or wrote. A
// save the core refuses as one write goes out once more with them and is
// judged edit by edit (`INP-007`, `commands::check_write_stepwise`): what
// could be saved one edit at a time is not refused because the saves came
// together. A state is the editor's snapshot, a string.

/** Most states a save may bring along (`commands::MAX_SAVE_STEPS`). */
export const MAX_SAVE_STEPS = 32;

export function createSaveSteps() {
  let states: string[] = [];
  /** The lists `pending` answered with, each with the state that was being saved. */
  const asked = new WeakMap<string[], string>();
  return {
    /** The editor is in state `s` now. Over the limit the oldest goes, which only makes the first step coarser. */
    note(s: string) {
      if (states.at(-1) === s) return;
      // One more than a save may bring: the state that is saved is no step.
      states = [...states, s].slice(-MAX_SAVE_STEPS - 1);
    },
    /** The states to send with a save of `saved`, oldest first. */
    pending(saved: string): string[] {
      if (states.at(-1) !== saved) states = states.slice(-MAX_SAVE_STEPS);
      const list = states.at(-1) === saved ? states.slice(0, -1) : [...states];
      asked.set(list, saved);
      return list;
    },
    /** The save sent with `sent` is on disk: its states go, those that came during it stay. */
    written(sent: string[]) {
      // The oldest may have fallen out meanwhile: what is left of them is in front.
      let n = Math.min(sent.length, states.length);
      while (n > 0 && !states.slice(0, n).every((s, i) => s === sent[sent.length - n + i])) n--;
      if (states[n] !== undefined && states[n] === asked.get(sent)) n++;
      states = states.slice(n);
    },
    /** The states with `change` made to each (a dormer the core refused goes back in all of them). */
    rewrite(change: (s: string) => string) {
      const old = states;
      states = [];
      for (const s of old) this.note(change(s));
    },
    /** The job came from outside, or from the undo history by the steps `way`: those before it lead nowhere. */
    reset(way: string[] = []) {
      states = way;
    },
  };
}

/**
 * The states the store held while the editor was open: read from the file,
 * answered by a revert, or written by a save that went through. What Undo and
 * Redo put back is excused by the save's rules only for what one of them holds
 * (`INP-007`), so an edit the core refused stays refused when it comes back.
 */
export function createStoredStates() {
  const held = new Set<string>();
  /** The newest stored step of `history` from `at` backwards, else -1. */
  const newest = (history: string[], at: number) => {
    let i = Math.min(at, history.length - 1);
    while (i >= 0 && !held.has(history[i])) i--;
    return i;
  };
  return {
    mark(s: string) {
      held.add(s);
    },
    /** The state that may excuse what step `at` of `history` holds: the newest stored one from there backwards, else null. */
    excuse(history: string[], at: number): string | null {
      return history[newest(history, at)] ?? null;
    },
    /**
     * The way to step `at` from the stored state that excuses it, without the
     * step itself: the core judges a step between two saves as the single saves
     * would have been. Over what a save may bring, the oldest steps after that
     * state go. Empty for a step that was stored, or with none before it.
     */
    path(history: string[], at: number): string[] {
      const from = newest(history, at);
      if (from < 0) return [];
      const way = history.slice(from, at);
      return way.length > MAX_SAVE_STEPS ? [way[0], ...way.slice(1 - MAX_SAVE_STEPS)] : way;
    },
  };
}
