// Undo and Redo keep the selection on its object (hunt 2026-12-31-whole-ui SEQ-03).
import { describe, expect, it } from "vitest";
import { movedWall, selectionAfterStep, type Selected } from "./selection";
import { emptyProject, type Project } from "./types";

const win = (x: number, width = 0.78) => ({ x, y: 1.5, width, height: 1.18 });
const part = (x: number, n = 4) => ({ name: `P${x}`, edges: Array.from({ length: n }, (_, k) => ({ start: { x: x + k, y: k % 2 }, pitch_deg: 30, eave_height: 3, overhang: 0.5 })) });
const job = (over: Partial<Record<keyof Project, unknown>>): Project => ({ ...emptyProject("T"), ...over }) as Project;
const window = (index: number): Selected => ({ wall: null, item: { kind: "window", index } });
const wall = (p: number, edge: number): Selected => ({ wall: { part: p, edge }, item: null });
const none: Selected = { wall: null, item: null };

describe("selectionAfterStep", () => {
  const three = job({ windows: [win(2), win(5), win(8)] });
  const two = job({ windows: [win(5), win(8)] });
  it("follows the object past one brought back or taken away before it", () => {
    expect(selectionAfterStep(two, three, window(0))).toEqual(window(1));
    expect(selectionAfterStep(three, two, window(1))).toEqual(window(0));
  });
  it("stays on an object the step changed in its place", () => {
    expect(selectionAfterStep(job({ windows: [win(2), win(5, 1)] }), job({ windows: [win(2), win(5)] }), window(1))).toEqual(window(1));
  });
  it("lets go of an object the step took away, never taking its neighbour", () => {
    expect(selectionAfterStep(three, two, window(0))).toEqual(none);
    // One gone and another added: the list is as long, the number is another's.
    expect(selectionAfterStep(three, job({ windows: [win(5), win(8), win(11)] }), window(0))).toEqual(none);
  });
  it("goes to the one thing the step brought back when the selected one is gone", () => {
    const face = { points: [], pitch: 0 };
    const drawn = job({ parts: [part(0)], manual_faces: [face] });
    const built = job({ parts: [part(0), part(20)], manual_faces: [] });
    expect(selectionAfterStep(built, drawn, wall(1, 0))).toEqual({ wall: null, item: { kind: "face", index: 0 } });
    expect(selectionAfterStep(drawn, built, { wall: null, item: { kind: "face", index: 0 } })).toEqual(wall(1, 0));
  });
  it("selects nothing when nothing was selected", () => {
    expect(selectionAfterStep(two, three, none)).toEqual(none);
  });
  it("keeps the wall of the same building", () => {
    const [a, b] = [part(0), part(20)];
    expect(selectionAfterStep(job({ parts: [b] }), job({ parts: [a, b] }), wall(0, 2))).toEqual(wall(1, 2));
    expect(selectionAfterStep(job({ parts: [a, b] }), job({ parts: [b] }), wall(0, 2))).toEqual(none);
  });
  it("takes two forms of the same object for one (nulls left out, other key order)", () => {
    const from = job({ dormers: [], windows: [{ height: 1.18, width: 0.78, y: 1.5, x: 5, label: null }] });
    expect(selectionAfterStep(from, three, window(0))).toEqual(window(1));
  });
});

describe("movedWall", () => {
  const four = part(0).edges as any[];
  const five = [...four.slice(0, 2), { ...four[1], start: { x: 1.5, y: 0.5 } }, ...four.slice(2)];
  it("follows a wall past a corner added or taken away before it", () => {
    expect(movedWall(five, four, 3)).toBe(2);
    expect(movedWall(four, five, 2)).toBe(3);
  });
  it("is null for a wall that is gone, and the number while none came or went", () => {
    expect(movedWall(five, four, 2)).toBeNull();
    expect(movedWall(four, four.map((e) => ({ ...e, start: { x: e.start.x + 1, y: e.start.y } })), 1)).toBe(1);
    expect(movedWall(four, four, 9)).toBeNull();
  });
});
