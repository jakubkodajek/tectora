// Duplicate pressed again before the copy is stored (hunt 2026-12-31-whole-ui EDUI-06).
import { describe, expect, it } from "vitest";
import { copyChain } from "./copychain";
import type { Hold } from "./jobedits";

const h = (index: number, list: Hold["list"] = "chimneys"): Hold => ({ list, index, gone: false, loose: false });

describe("copyChain", () => {
  it("a press while the copy is out copies that copy, however many there are", () => {
    const press = copyChain();
    const [a, b, c] = [press(h(0)), press(h(0)), press(h(0))];
    expect(a.source()?.index).toBe(0);
    a.done(h(1));
    expect(b.source()?.index).toBe(1);
    b.done(h(2));
    expect(c.source()?.index).toBe(2);
  });
  it("a press on the first copy while the second is out goes after the second", () => {
    const press = copyChain();
    const [a, b] = [press(h(0)), press(h(0))];
    a.done(h(1));
    const c = press(h(1));
    b.done(h(2));
    expect(c.source()?.index).toBe(2);
  });
  it("copies nothing when the copy it waited for was not made, and starts anew after it", () => {
    const press = copyChain();
    const [a, b] = [press(h(0)), press(h(0))];
    a.done(null);
    expect(b.source()).toBeNull();
    b.done(null);
    expect(press(h(0)).source()?.index).toBe(0);
  });
  it("another object, or the same one with nothing out, is copied itself", () => {
    const press = copyChain();
    const a = press(h(0));
    expect(press(h(3)).source()?.index).toBe(3);
    expect(press(h(0, "windows")).source()).toMatchObject({ list: "windows", index: 0 });
    a.done(h(1));
    const q = copyChain();
    q(h(0)).done(h(1));
    expect(q(h(0)).source()?.index).toBe(0);
  });
});
