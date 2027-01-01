// A file is written of the job as it is once the save dialog has answered,
// not as it was when the button was pressed (ERR-02, ERR-03).
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "./types";

const exportPreview = vi.hoisted(() => vi.fn());
vi.mock("./api", () => ({ api: { exportPreview } }));

import { exportOfNow, roofGone } from "./exportlist";

const job = (notes: string) => ({ name: "Dům", notes }) as unknown as Project;
const sheet = async (p: Project, svg: string) => `${p.notes}:${svg}`;

beforeEach(() => {
  exportPreview.mockReset();
  exportPreview.mockImplementation(async (p: Project) => ({ list: "", svg: `svg of ${p.notes}`, summary: null }));
});

describe("an export of the job as it is now (ERR-02)", () => {
  it("draws the sheet from a preview asked for now", async () => {
    expect(await exportOfNow(() => job("A"), "Dům", "s", sheet)).toBe("A:svg of A");
    expect(exportPreview).toHaveBeenCalledTimes(1);
  });

  it("starts again when the job changes while the preview is out", async () => {
    let now = job("A");
    exportPreview.mockImplementationOnce(async () => {
      now = job("B");
      return { list: "", svg: "svg of A", summary: null };
    });
    expect(await exportOfNow(() => now, "Dům", "s", sheet)).toBe("B:svg of B");
  });

  it("starts again when the job changes while the picture is drawn", async () => {
    let now = job("A");
    const drawn = await exportOfNow(() => now, "Dům", "s", async (p, svg) => {
      now = job("B");
      return sheet(p, svg);
    });
    expect(drawn).toBe("B:svg of B");
  });

  it("starts again when the job changes under a preview or a drawing that fails", async () => {
    let now = job("A");
    exportPreview.mockImplementationOnce(async () => {
      now = job("B");
      throw { code: "no_building" };
    });
    expect(await exportOfNow(() => now, "Dům", "s", sheet)).toBe("B:svg of B");
  });

  it("gives up, and says the roof changed, on a job that never rests", async () => {
    let n = 0;
    const e = await exportOfNow(() => job(String(n++)), "Dům", "s", sheet).catch((e) => e);
    expect(roofGone(e)).toBe(true);
    expect(exportPreview.mock.calls.length).toBeLessThan(10);
  });
});

describe("a job that can no longer be exported (ERR-03)", () => {
  it("is told from an export that failed", async () => {
    exportPreview.mockRejectedValue({ code: "no_building", detail: "" });
    const e = await exportOfNow(() => job("A"), "Dům", "s", sheet).catch((e) => e);
    expect(roofGone(e)).toBe(true);
    for (const code of ["not_calculated", "cut_exceeds_face", "too_complex", "figures_too_large"]) expect(roofGone({ code }), code).toBe(true);
    for (const e of [{ code: "io" }, { code: "internal" }, new Error("PNG encoding failed"), "x", null]) expect(roofGone(e)).toBe(false);
  });
});
