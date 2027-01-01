// An outside save (an AI over MCP, the CLI) that lands while a chimney,
// window or opening has its Properties window open. The window's Cancel goes
// back to the undo step it opened on, so that step moves on with the outside
// save: the save is put in right after it, and the window's own steps are
// made again on top. Cancel then takes back the window's edits and nothing
// else, and Undo meets the outside save as a step of its own (SEQ-01).

import { follow, type ListName } from "./jobedits";
import { merge3, sameJob } from "./merge";
import type { Project } from "./types";

const LISTS: ListName[] = ["parts", "dormers", "chimneys", "windows", "roof_openings", "manual_faces", "manual_lines", "towers"];

/**
 * The state `step` with the outside save (file `base` became `remote`) taken
 * in. As `merge3`, but what the step changed of an item follows that item in
 * its list: `merge3` compares lists by place, so with an earlier item deleted
 * outside it lost the change, or mixed two items.
 */
export function ontoOutside(base: Project, step: Project, remote: Project): Project {
  const out = { ...merge3(base, step, remote) };
  for (const name of LISTS) {
    const b = (base[name] ?? []) as unknown[];
    const s = (step[name] ?? []) as unknown[];
    const r = (remote[name] ?? []) as unknown[];
    if (s.length !== b.length || sameJob(s, b) || sameJob(r, b)) continue;
    const list = [...r];
    s.forEach((item, i) => {
      if (sameJob(item, b[i])) return;
      const at = follow(b, r, i);
      if (at !== null) list[at] = item;
      // Changed in its place outside too: value by value, the outside one wins.
      else if (r.length === b.length && follow(r, b, i) === null) list[i] = merge3(b[i], item, r[i]);
    });
    (out as Record<string, unknown>)[name] = list;
  }
  return out;
}

/**
 * The undo steps `history` (the last one is the editor's job before the save)
 * after an outside save, when the window opened on step `from`: that step, the
 * save on it alone, the window's steps on top of the save (left out with
 * `keep` false: they were not taken), and `now`, the job the editor holds
 * from now on. `from` is the step Cancel goes back to then.
 */
export function rebaseSteps(history: readonly string[], from: number, base: Project, remote: Project, now: string, keep = true): { history: string[]; from: number } {
  const onto = (s: string) => JSON.stringify(ontoOutside(base, JSON.parse(s) as Project, remote));
  const out = history.slice(0, from + 1);
  const add = (s: string) => {
    if (out.at(-1) !== s) out.push(s);
  };
  const clean = onto(history[from]);
  // The same job as before the save, in another form at most, is no step.
  if (!sameJob(JSON.parse(clean), JSON.parse(history[from]))) add(clean);
  const at = out.length - 1;
  if (keep) for (const s of history.slice(from + 1, -1)) add(onto(s));
  // The window changed nothing: the save on its first step is the job itself.
  if (out.length - 1 === at && sameJob(JSON.parse(out[at]), JSON.parse(now))) out[at] = now;
  else add(now);
  return { history: out, from: at };
}
