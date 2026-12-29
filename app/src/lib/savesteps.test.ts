// The states the editor went through since the last good save: a save refused
// as one write is judged edit by edit with them (`INP-007`, review 2026-12-27
// ERR-007). A state is the editor's snapshot, a string.
import { describe, expect, it } from "vitest";
import { MAX_SAVE_STEPS, createSaveSteps } from "./savesteps";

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
