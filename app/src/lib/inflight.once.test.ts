// Delete pressed twice asks once (hunt 2026-12-31-whole-ui EDUI-05).
import { describe, expect, it } from "vitest";
import { oncePerKind } from "./inflight";

describe("oncePerKind", () => {
  it("a second call of the kind does nothing while the first is open, another kind runs", async () => {
    const once = oncePerKind();
    let answer!: (v: boolean) => void;
    const first = once("delete", () => new Promise<boolean>((r) => (answer = r)));
    let ran = 0;
    expect(await once("delete", async () => ++ran)).toBeUndefined();
    expect(await once("clear", async () => ++ran)).toBe(1);
    answer(true);
    expect(await first).toBe(true);
    expect(await once("delete", async () => ++ran)).toBe(2);
  });
  it("is free again after the action threw", async () => {
    const once = oncePerKind();
    await expect(once("delete", () => Promise.reject(new Error("x")))).rejects.toThrow("x");
    expect(await once("delete", async () => 1)).toBe(1);
  });
});
