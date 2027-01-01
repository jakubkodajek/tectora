// Hunt 2026-12-31-whole-ui, package E2: the pure parts of the fixes.
import { describe, expect, it } from "vitest";
import { buttonTakesEnter } from "./keys";
import { DICTS } from "./i18n.svelte";
import { openingBox, turnTo, windowOutline } from "./openings";
import { middleCut, noticeTitle } from "./partname";
import { tagPlaces, type Box, type TagPlace } from "./planlabels";
import { windowSeat } from "./scene3d";
import type { CalcResult, Point2 } from "./types";

describe("buttonTakesEnter (EDUI-01)", () => {
  const button = { closest: (s: string) => (s.includes("button") ? {} : null) };
  const other = { closest: () => null };
  it("leaves Enter to a focused button, not to the plan or a field", () => {
    expect(buttonTakesEnter({ key: "Enter", target: button }, null)).toBe(true);
    expect(buttonTakesEnter({ key: "Enter", target: other }, null)).toBe(false);
    expect(buttonTakesEnter({ key: "Enter", target: {} }, null)).toBe(false);
    expect(buttonTakesEnter({ key: "Enter", target: null }, null)).toBe(false);
  });
  it("closes the outline from the button the last wall was added from", () => {
    expect(buttonTakesEnter({ key: "Enter", target: button }, button)).toBe(false);
    expect(buttonTakesEnter({ key: "Enter", target: button }, { ...button })).toBe(true);
  });
  it("takes no other key", () => {
    expect(buttonTakesEnter({ key: "Backspace", target: button }, null)).toBe(false);
  });
});

describe("turnTo (FIELD-02)", () => {
  /** The corners the core writes for a rectangle turned by `deg`, to the millimetre. */
  const turned = (deg: number, width: number, depth: number): Point2[] => {
    const a = (deg * Math.PI) / 180;
    const p = (s: number, t: number) => ({ x: +(3 + Math.cos(a) * s - Math.sin(a) * t).toFixed(3), y: +(2 + Math.sin(a) * s + Math.cos(a) * t).toFixed(3) });
    return [p(0, 0), p(width, 0), p(width, depth), p(0, depth)];
  };
  for (const [w, d] of [[0.6, 0.45], [0.3, 0.3], [0.12, 0.12]]) {
    it(`40 steps up and 40 down from any start return to it (${w} x ${d} m)`, () => {
      for (const start of [0, 12.5, -7.25, 88]) {
        let asked: number | null = start;
        const step = (dir: number) => {
          const box = openingBox(turned(asked!, w, d))!;
          asked = turnTo(+box.rotation.toFixed(1) + dir, box, asked);
        };
        const seen = [asked];
        for (let i = 0; i < 40; i++) (step(1), seen.push(asked));
        expect(seen).toEqual(seen.map((_, i) => start + i));
        for (let i = 0; i < 40; i++) step(-1);
        expect(asked).toBe(start);
      }
    });
  }
  it("a quick burst counts on from what was sent, whatever came back meanwhile", () => {
    expect(turnTo(2.9, { width: 0.3, rotation: 0.95 }, 2)).toBe(3);
    expect(turnTo(3.9, { width: 0.3, rotation: 2.05 }, 3)).toBe(4);
  });
  it("an angle set elsewhere is a new start", () => {
    expect(turnTo(31.4, { width: 0.6, rotation: 30.4 }, 5)).toBe(31.4);
    expect(turnTo(1, { width: 0.6, rotation: 0 }, 12.5)).toBe(1);
  });
});

describe("tagPlaces (EDUI-04)", () => {
  const at = (x: number): Box => ({ x0: x, y0: 0, x1: x + 10, y1: 10 });
  const places: TagPlace[] = [
    { spot: 0, full: true, box: at(0) },
    { spot: 0, full: false, box: at(2) },
    { spot: 1, full: true, box: at(20) },
    { spot: 1, full: false, box: at(22) },
    { spot: 2, full: true, box: null },
  ];
  const order = (p: TagPlace[]) => p.map((x) => `${x.spot}${x.full ? "f" : "p"}`);
  it("changes nothing when no object lies under the first place", () => {
    expect(tagPlaces(places, () => false)).toBe(places);
  });
  it("moves clear of the object with the area kept, before it gives the area up", () => {
    expect(order(tagPlaces(places, (b) => b.x0 === 0))).toEqual(["1f", "0f", "0p", "1p"]);
  });
  it("stays at its place, over the objects, when none is clear", () => {
    expect(order(tagPlaces(places, () => true))).toEqual(["0f", "1f", "0p", "1p"]);
  });
  it("takes no unusable place", () => {
    expect(tagPlaces([{ spot: 0, full: true, box: null }], () => true)).toHaveLength(1);
  });
});

describe("a window with its foot on an eave lies on that face (CUT-02)", () => {
  // A square hip roof 10 x 10 m, 45 degrees, eaves at 3 m, turned about its middle.
  const roof = (deg: number) => {
    const a = (deg * Math.PI) / 180;
    const turn = (x: number, y: number) => ({ x: 5 + Math.cos(a) * (x - 5) - Math.sin(a) * (y - 5), y: 5 + Math.sin(a) * (x - 5) + Math.cos(a) * (y - 5) });
    const c = [[0, 0], [10, 0], [10, 10], [0, 10]].map(([x, y]) => turn(x, y));
    const faces = c.map((p, i) => ({ edge: i, pitch_deg: 45, area: 1, polygon: [[p.x, p.y, 3], [c[(i + 1) % 4].x, c[(i + 1) % 4].y, 3], [5, 5, 8]] }));
    return { turn, result: { parts: [{ geometry: { faces } }] } as unknown as CalcResult };
  };
  // Feet on the south, east, north and west eave: the lower left corner, seen up the slope.
  const feet = [[4, 0], [10, 4], [6, 10], [0, 6]];
  const names = ["south", "east", "north", "west"];
  it("in the plan and in 3D, on every side, also turned with its corner rounded to the millimetre", () => {
    for (let deg = 0; deg < 90; deg += 5) {
      const { turn, result } = roof(deg);
      feet.forEach(([x, y], i) => {
        const p = turn(x, y);
        const w = { x: +p.x.toFixed(3), y: +p.y.toFixed(3), width: 0.8, height: 1.2 };
        const plan = windowOutline(result, w);
        const h = 1.2 * Math.SQRT1_2;
        const inward = [[0, h], [-h, 0], [0, -h], [h, 0]][i];
        const top = turn(x + inward[0], y + inward[1]);
        const what = `${names[i]} ${deg}°`;
        expect(Math.hypot(plan[3].x - top.x, plan[3].y - top.y), what).toBeLessThan(2e-3);
        const seat = windowSeat(result, [], w);
        expect(seat, what).not.toBeNull();
        expect(seat!.outline).toEqual(plan);
        expect(seat!.z(plan[0]), what).toBeCloseTo(3, 2);
        expect(seat!.z(plan[3]), what).toBeCloseTo(3 + h, 2);
      });
    }
  });
  it("on a ridge or hip it takes a face that has the corner on its edge", () => {
    const { result } = roof(0);
    expect(windowSeat(result, [], { x: 5, y: 5, width: 0.8, height: 1.2 })).not.toBeNull();
  });
  it("off the roof it has none", () => {
    const { result } = roof(0);
    expect(windowSeat(result, [], { x: 5, y: 10.01, width: 0.8, height: 1.2 })).toBeNull();
  });
});

describe("middleCut (EDUI-10)", () => {
  it("keeps a short title and both ends of a long one", () => {
    expect(middleCut("Novák: Zkrácené názvy")).toBe("Novák: Zkrácené názvy");
    const cut = middleCut(`Začátek ${"x".repeat(400)} konec: Zkrácené názvy`);
    expect([...cut].length).toBeLessThanOrEqual(120);
    expect(cut).toMatch(/^Začátek .*….* konec: Zkrácené názvy$/);
  });
  it("a sentence of the app itself is never shortened in a notice, in any language", () => {
    for (const [loc, dict] of Object.entries(DICTS)) {
      for (const [key, text] of Object.entries(dict)) {
        // The sentences shown as a notice's whole text, with a file's or a job's usual name.
        if (!/^(ai\.live|err|home|editor|opening|num|snap)\./.test(key)) continue;
        const said = text.replace(/\{\w+\}/g, "Rodinný dům Novák");
        expect(noticeTitle(said), `${loc} ${key}`).toBe(said);
        // A heading over a text stays whole too.
        if (key.endsWith(".title")) expect(noticeTitle(said, "x"), `${loc} ${key}`).toBe(said);
      }
    }
    const baseline = DICTS.cs["ai.live.baseline_not_written"].replace("{name}", ".activity/stav-revize.baseline.json");
    expect(noticeTitle(baseline)).toBe(baseline);
  });
  it("cuts no emoji in two", () => {
    expect(middleCut("🏠".repeat(200), 11)).toBe("🏠🏠🏠🏠🏠…🏠🏠🏠🏠🏠");
  });
});
