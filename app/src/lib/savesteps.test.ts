// The states the editor went through since the last good save: a save refused
// as one write is judged edit by edit with them (`INP-007`, review 2026-12-27
// ERR-007). A state is the editor's snapshot, a string.
import { describe, expect, it } from "vitest";
import { MAX_SAVE_STEPS, createSaveSteps, createStoredStates } from "./savesteps";

const names = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => `s${from + i}`);

describe("save steps (ERR-007)", () => {
  it("sends the states in their order, without the one that is saved", () => {
    const steps = createSaveSteps();
    expect(steps.pending("a")).toEqual([]);
    for (const s of ["a", "b", "c"]) steps.note(s);
    expect(steps.pending("c")).toEqual(["a", "b"]);
    // An edit not noted yet, or one older state saved again.
    expect(steps.pending("d")).toEqual(["a", "b", "c"]);
    expect(steps.pending("a")).toEqual(["a", "b", "c"]);
    // Asking changes nothing.
    expect(steps.pending("c")).toEqual(["a", "b"]);
  });

  it("notes a state repeated at once only once, and one come back to again", () => {
    const steps = createSaveSteps();
    for (const s of ["a", "a", "b", "b", "a"]) steps.note(s);
    expect(steps.pending("x")).toEqual(["a", "b", "a"]);
  });

  it("keeps the newest 32, as many as the core takes", () => {
    expect(MAX_SAVE_STEPS).toBe(32);
    const steps = createSaveSteps();
    for (const s of names(1, 32)) steps.note(s);
    expect(steps.pending("x")).toEqual(names(1, 32));
    for (const s of names(33, 40)) steps.note(s);
    expect(steps.pending("x")).toEqual(names(9, 40));
  });

  it("a good save drops the states it carried and keeps those made during it", () => {
    const steps = createSaveSteps();
    for (const s of ["a", "b", "c"]) steps.note(s);
    const sent = steps.pending("c");
    steps.note("d");
    steps.written(sent);
    const left = steps.pending("x");
    expect(left).not.toContain("a");
    expect(left).not.toContain("b");
    expect(left.at(-1)).toBe("d");
    // A state gone back to during the save is a new step.
    const again = createSaveSteps();
    for (const s of ["a", "b"]) again.note(s);
    const all = again.pending("x");
    again.note("a");
    again.written(all);
    expect(again.pending("x")).toEqual(["a"]);
  });

  it("keeps the states made during a save also when the oldest fell out meanwhile", () => {
    const steps = createSaveSteps();
    for (const s of names(1, 32)) steps.note(s);
    const sent = steps.pending("x");
    for (const s of names(33, 37)) steps.note(s);
    steps.written(sent);
    expect(steps.pending("x")).toEqual(names(33, 37));
  });

  it("a refused save keeps them all, a job from outside forgets them", () => {
    const steps = createSaveSteps();
    for (const s of ["a", "b"]) steps.note(s);
    steps.pending("b");
    steps.note("c");
    expect(steps.pending("c")).toEqual(["a", "b"]);
    steps.reset();
    expect(steps.pending("x")).toEqual([]);
    steps.note("c");
    expect(steps.pending("x")).toEqual(["c"]);
  });
});

describe("save steps rewritten", () => {
  it("makes the change to every state and drops the ones that become the one before", () => {
    const steps = createSaveSteps();
    for (const s of ["a", "b!", "b", "c!"]) steps.note(s);
    steps.rewrite((s) => s.replace("!", ""));
    expect(steps.pending("x")).toEqual(["a", "b", "c"]);
  });
});

// What Undo and Redo put back is excused by the save's rules only for what the
// file held once (`INP-007`, review 2026-12-30 ARCH-001). `mark(s)`: the store
// held the state `s` (read from the file, answered by a revert, or written by
// a save that went through). `excuse(history, at)`: the state that may excuse
// what step `at` holds, the newest stored one from there backwards, else null.
describe("states the store held (ARCH-001)", () => {
  it("a refused edit put back with Redo excuses nothing of its own", () => {
    const stored = createStoredStates();
    stored.mark("opened");
    const history = ["opened", "refused"];
    expect(stored.excuse(history, 0)).toBe("opened");
    expect(stored.excuse(history, 1)).toBe("opened");
  });

  it("nor when Undo of one more edit lands on it", () => {
    const stored = createStoredStates();
    stored.mark("opened");
    expect(stored.excuse(["opened", "refused", "one more"], 1)).toBe("opened");
  });

  it("a state a save wrote excuses itself, whichever way it is come back to", () => {
    const stored = createStoredStates();
    stored.mark("opened");
    stored.mark("saved");
    const history = ["opened", "saved", "later"];
    expect(stored.excuse(history, 1)).toBe("saved");
    expect(stored.excuse(history, 0)).toBe("opened");
    expect(stored.excuse(history, 2)).toBe("saved");
    // Refused first, saved by a later try: from then on it counts.
    stored.mark("later");
    expect(stored.excuse(history, 2)).toBe("later");
  });

  it("a step between two saves is excused by the stored one it came from, not by the one after it", () => {
    const stored = createStoredStates();
    for (const s of ["opened", "both"]) stored.mark(s);
    expect(stored.excuse(["opened", "between", "both"], 1)).toBe("opened");
  });

  it("answers null where the store held none of the steps", () => {
    const stored = createStoredStates();
    expect(stored.excuse(["drawn"], 0)).toBeNull();
    stored.mark("another job");
    expect(stored.excuse(["drawn", "more"], 1)).toBeNull();
  });
});
