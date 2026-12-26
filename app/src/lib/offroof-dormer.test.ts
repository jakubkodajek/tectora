import { afterEach, describe, expect, it } from "vitest";
import { dormerRefusal, offRoofFromDetail, offRoofReason, offRoofShort } from "./errors";
import { i18n } from "./i18n.svelte";

/** The core's refusal of a dormer beside its building's roof (`edit::onroof`, `INP-006`). */
const detail = "object_off_roof: dormer 0 would stand 0.80 m beside its building's roof; place it on the roof";

describe("a dormer off the roof (INP-006)", () => {
  afterEach(() => (i18n.locale = "cs"));

  it("is read back from the core's text with how far it stands beside", () => {
    expect(offRoofFromDetail(detail)).toEqual({ kind: "dormer", index: 0, beside: 0.8 });
  });

  it("is said as a dormer off the roof, not as one in a tower's shaft", () => {
    i18n.locale = "en";
    const off = { kind: "dormer" as const, index: 0, beside: 0.8 };
    expect(offRoofReason(off)).toMatch(/^Dormer 1 would stand 0[.,]8\d? m beside its building's roof/);
    expect(offRoofShort(off)).toBe("Dormer off the roof");
    expect(offRoofReason(off)).not.toMatch(/tower/i);
  });

  it("is the dormer dialog's reason", () => {
    i18n.locale = "cs";
    const why = dormerRefusal({ code: "object_off_roof", detail });
    expect(why).toMatch(/^Vikýř 1 by stál 0,8\d? m mimo střechu své budovy/);
  });
});
