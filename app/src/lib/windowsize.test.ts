// Hunt 2026-12-31-whole-ui CUT-04: a save refused for a roof window's size
// said "a value is out of range (over 100 km)".
import { afterEach, describe, expect, it } from "vitest";
import { describeError } from "./errors";
import { DICTS, i18n, t, type Locale } from "./i18n.svelte";
import core from "../../../crates/tectora-core/src/edit/mod.rs?raw";

afterEach(() => {
  i18n.locale = "cs";
});

describe("a save refused for a roof window's size (CUT-04)", () => {
  const detail = "roof window 1: width and height must be between 0.05 and 100 m";
  it("names the window and the sizes it may have, in every language", () => {
    for (const loc of Object.keys(DICTS) as Locale[]) {
      i18n.locale = loc;
      const d = describeError({ code: "out_of_range", detail }, "save");
      expect(d.message, loc).toContain(t("prob.item.window", { n: 2 }));
      expect(d.message, loc).toContain(loc === "en" ? "0.05" : "0,05");
      expect(d.message, loc).toContain("100 m");
      expect(d.message, loc).not.toContain("km");
      expect(d.detail, loc).toBe(detail);
    }
  });
  it("is read from the sentence the core writes", () => {
    expect(core).toContain('"roof window {i}: width and height must be between {MIN_WINDOW_SIDE} and {MAX_WINDOW_SIDE} m"');
  });
  it("leaves coordinates over 100 km their own text", () => {
    expect(describeError({ code: "out_of_range", detail: "windows[1].width = 200000" }, "save").message).toBe(t("err.out_of_range"));
  });
});
