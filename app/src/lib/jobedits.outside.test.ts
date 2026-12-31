// Where an item is after an outside save, and what holds do with it (hunt
// 2026-12-31-whole-ui SEQ-01, SEQ-02): never on a neighbour's number.
import { describe, expect, it } from "vitest";
import { afterOutside } from "./jobedits";

describe("afterOutside", () => {
  it("follows the item past one deleted or added before it", () => {
    expect(afterOutside(["a", "b", "c"], ["b", "c"], ["a", "b", "c"], 1)).toBe(0);
    expect(afterOutside(["a", "b"], ["x", "a", "b"], ["a", "b"], 1)).toBe(2);
  });
  it("is null for the item deleted or changed outside", () => {
    expect(afterOutside(["a", "b", "c"], ["a", "c"], ["a", "b", "c"], 1)).toBeNull();
    expect(afterOutside(["a", "b"], ["a", "B"], ["a", "b"], 1)).toBeNull();
  });
  it("keeps the editor's number while the save left the list alone, also with an unsaved item in it", () => {
    expect(afterOutside(["a"], ["a"], ["a", "mine"], 1)).toBe(1);
  });
  it("follows nothing when an unsaved edit changed the list's length and the save the list", () => {
    expect(afterOutside(["a", "b"], ["b"], ["a", "b", "mine"], 1)).toBeNull();
  });
});
