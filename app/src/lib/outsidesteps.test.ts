// An outside save under the steps of an open object window (hunt
// 2026-12-31-whole-ui SEQ-01).
import { describe, expect, it } from "vitest";
import { ontoOutside, rebaseSteps } from "./outsidesteps";
import type { Project } from "./types";

const ch = (x: number, h = 6) => ({ corners: [{ x, y: 1 }], height: h });
const job = (chimneys: unknown[], pitch = 40, more: Record<string, unknown> = {}): Project =>
  ({ name: "J", parts: [{ name: "A", edges: [{ start: { x: 0, y: 0 }, pitch_deg: pitch }] }], dormers: [], chimneys, ...more }) as unknown as Project;
const S = (p: unknown) => JSON.stringify(p);
const P = (s: string) => JSON.parse(s) as Project;

describe("ontoOutside", () => {
  it("keeps the step's change and takes the outside one", () => {
    expect(ontoOutside(job([ch(2)]), job([ch(2, 9)]), job([ch(2)], 33))).toEqual(job([ch(2, 9)], 33));
  });
  it("follows the changed item past one deleted or added before it", () => {
    const base = job([ch(2), ch(5), ch(8)]);
    const step = job([ch(2), ch(5, 9), ch(8)]);
    expect(ontoOutside(base, step, job([ch(5), ch(8)])).chimneys).toEqual([ch(5, 9), ch(8)]);
    expect(ontoOutside(base, step, job([ch(1), ch(2), ch(5), ch(8)])).chimneys).toEqual([ch(1), ch(2), ch(5, 9), ch(8)]);
  });
  it("never mixes two items when one was deleted and another added", () => {
    const base = job([ch(2), ch(5), ch(8)]);
    expect(ontoOutside(base, job([ch(2), ch(5, 9), ch(8)]), job([ch(5), ch(8), ch(11)])).chimneys).toEqual([ch(5, 9), ch(8), ch(11)]);
    // The changed one itself is gone, and a neighbour has its number.
    expect(ontoOutside(base, job([ch(2), ch(5, 9), ch(8)]), job([ch(2), ch(8), ch(11)])).chimneys).toEqual([ch(2), ch(8), ch(11)]);
  });
  it("an item changed on both sides keeps the outside value where both changed it", () => {
    expect(ontoOutside(job([ch(2)]), job([ch(2, 9)]), job([ch(2, 7)])).chimneys).toEqual([ch(2, 7)]);
    expect(ontoOutside(job([ch(2)]), job([ch(2, 9)]), job([ch(3)])).chimneys).toEqual([ch(3, 9)]);
  });
});

describe("rebaseSteps: Cancel's step after an outside save", () => {
  const h0 = S(job([ch(1)]));
  const open = job([ch(2), ch(5)]);
  it("nothing typed: the save is the newest step and Cancel's", () => {
    const now = S(job([ch(2), ch(5)], 33));
    expect(rebaseSteps([h0, S(open)], 1, open, P(now), now)).toEqual({ history: [h0, S(open), now], from: 2 });
  });
  it("typed and saved: the save alone comes first, the window's steps on top", () => {
    const u1 = job([ch(2), ch(5, 7)]);
    const u2 = job([ch(2), ch(5, 9)]);
    const now = job([ch(2), ch(5, 9)], 33);
    const r = rebaseSteps([h0, S(open), S(u1), S(u2)], 1, u2, now, S(now));
    expect(r.from).toBe(2);
    expect(r.history.map(P)).toEqual([P(h0), open, job([ch(2), ch(5)], 33), job([ch(2), ch(5, 7)], 33), now]);
    expect(r.history.at(-1)).toBe(S(now));
  });
  it("two outside saves are two steps under the window's", () => {
    const u = job([ch(2), ch(5, 9)]);
    const one = job([ch(2), ch(5, 9)], 33);
    const a = rebaseSteps([S(open), S(u)], 0, u, one, S(one));
    const two = job([ch(2), ch(5, 9)], 33, { name: "K" });
    const b = rebaseSteps(a.history, a.from, one, two, S(two));
    expect(b.from).toBe(2);
    expect(P(b.history[2])).toEqual(job([ch(2), ch(5)], 33, { name: "K" }));
    expect(P(b.history[1])).toEqual(job([ch(2), ch(5)], 33));
    expect(b.history.at(-1)).toBe(S(two));
  });
  it("an earlier chimney deleted outside: Cancel's step has the old value on the right one", () => {
    const u = job([ch(2), ch(5, 9)]);
    const now = job([ch(5, 9)]);
    const r = rebaseSteps([S(open), S(u)], 0, u, now, S(now));
    expect(P(r.history[r.from]).chimneys).toEqual([ch(5)]);
  });
  it("edits that were not taken leave no step", () => {
    const now = job([ch(2), ch(5)], 33);
    const r = rebaseSteps([S(open), S(job([ch(2), ch(5, 9)]))], 0, open, now, S(now), false);
    expect(r).toEqual({ history: [S(open), S(now)], from: 1 });
  });
  it("the same job in another form is no step of its own, and the last step is the editor's job", () => {
    const form = S({ ...open, windows: [] });
    expect(rebaseSteps([h0, S(open)], 1, open, P(form), form)).toEqual({ history: [h0, form], from: 1 });
  });
});
