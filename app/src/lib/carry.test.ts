import { beforeEach, describe, expect, it, vi } from "vitest";

const carryDormer = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ api: { carryDormer } }));

import { carryAlong } from "./carry";
import type { Chimney, Project } from "./types";

const chimney = (x: number): Chimney => ({ corners: [{ x, y: 0 }], height: 9 });
const job = (chimneys: Chimney[]) => ({ name: "House", parts: [], dormers: [], chimneys }) as unknown as Project;

describe("what a dormer takes along", () => {
  beforeEach(() => {
    carryDormer.mockReset();
  });

  it("puts the core's objects into the job and names them by the editor's kinds", async () => {
    const next = job([chimney(1)]);
    const moved = { ...job([chimney(2)]), name: "other", roof_openings: [chimney(3)] };
    carryDormer.mockResolvedValue({ project: moved, carried: [{ kind: "chimney", index: 0 }, { kind: "roof_opening", index: 0 }] });
    expect(await carryAlong(job([chimney(1)]), next, 0, 1)).toEqual([{ kind: "chimney", index: 0 }, { kind: "hole", index: 0 }]);
    expect(carryDormer.mock.calls[0].slice(2)).toEqual([0, 1]);
    expect(next.chimneys).toEqual([chimney(2)]);
    expect(next.roof_openings).toEqual([chimney(3)]);
    expect(next.name).toBe("House");
  });

  it("asks nothing in a job without objects", async () => {
    expect(await carryAlong(job([]), job([]), 0)).toEqual([]);
    expect(carryDormer).not.toHaveBeenCalled();
  });

  it("leaves the edit as it is when the core cannot say", async () => {
    const next = job([chimney(1)]);
    carryDormer.mockRejectedValue({ code: "too_complex" });
    expect(await carryAlong(job([chimney(1)]), next, 0)).toEqual([]);
    expect(next.chimneys).toEqual([chimney(1)]);
  });
});
