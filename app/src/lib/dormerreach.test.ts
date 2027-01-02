// Hunt 2026-12-31-whole-ui FIELD-04: a front wall height of 99999 m gave an
// eave over 100 km, and the dormer window lost its fields.
import { describe, expect, it } from "vitest";
import { defaultParams, eaveFor, type HostSlope } from "./dormers";
import { eaveOutOfReach } from "./dormerreach";
import { i18n, t } from "./i18n.svelte";
import { MAX_VALUE, formatNumber } from "./numeric.svelte";

const host = { height: 4.25, tan: 1 } as HostSlope;
const p = defaultParams("gable", { x: 0, y: 0 }, 0, 5);

describe("a dormer size whose eave would leave the core's range (FIELD-04)", () => {
  it("is refused with the largest value that stays in it", () => {
    i18n.locale = "cs";
    for (const key of ["wall_height", "depth", "ridge_length"] as const) {
      const why = eaveOutOfReach(p, host, { [key]: 99999 } as never);
      const max = +/(\d+(?:,\d+)?)$/.exec(why ?? "")![1].replace(",", ".");
      expect(why, key).toBe(t("num.range", { min: key === "wall_height" ? "0" : "0,01", max: formatNumber(max, "cs") }));
      expect(eaveOutOfReach(p, host, { [key]: max } as never), `${key} ${max}`).toBeNull();
      expect(eaveFor(p, host, { [key]: max } as never), key).toBeLessThanOrEqual(MAX_VALUE);
      expect(eaveOutOfReach(p, host, { [key]: max + 0.002 } as never), key).not.toBeNull();
    }
  });
  it("leaves every other value to the window's own checks", () => {
    for (const v of [0, 1, 90, 99990]) expect(eaveOutOfReach(p, host, { wall_height: v }), String(v)).toBeNull();
    expect(eaveOutOfReach(p, host, { depth: -1 })).toBeNull();
    expect(eaveOutOfReach(p, host, { wall_height: NaN })).toBeNull();
  });
});
