// Hunt 2026-12-31-whole-ui: the library's rules that need no page.
import { describe, expect, it } from "vitest";
import { keptYear, neighbours, shownQuery } from "./libraryView.svelte";

describe("the library's view", () => {
  it("keeps a year that still has jobs and drops one that has none (HOME-02)", () => {
    expect(keptYear(2025, [2026, 2025])).toBe(2025);
    expect(keptYear(2025, [2026])).toBeNull();
    expect(keptYear(2025, [])).toBeNull();
    expect(keptYear(null, [2026])).toBeNull();
  });

  it("goes to the next entry, then the previous one, when an entry leaves the list (HOME-15)", () => {
    expect(neighbours(["a", "b", "c"], "b")).toEqual(["c", "a"]);
    expect(neighbours(["a", "b", "c"], "a")).toEqual(["b"]);
    expect(neighbours(["a", "b", "c"], "c")).toEqual(["b"]);
    expect(neighbours(["a"], "a")).toEqual([]);
    expect(neighbours(["a", "b"], "x")).toEqual([]);
  });

  it("repeats a short search text as typed and cuts a long one between characters (HOME-19)", () => {
    expect(shownQuery("nic takového")).toBe("nic takového");
    expect(shownQuery("x".repeat(80))).toBe("x".repeat(80));
    expect(shownQuery("x".repeat(5000))).toBe(`${"x".repeat(80)}…`);
    expect(shownQuery("🏠".repeat(100))).toBe(`${"🏠".repeat(80)}…`);
  });
});
