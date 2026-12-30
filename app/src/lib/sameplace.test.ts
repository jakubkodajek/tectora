// Two roof objects in one place (`INP-005`): what the user reads when the
// core refuses an edit, a dormer or a whole calculation for it.
import { beforeEach, describe, expect, it } from "vitest";
import { describeError, dormerRefusal, offRoofFromDetail, offRoofReason, offRoofShort, towerRefusal, transformRefusal } from "./errors";
import { LOCALES, i18n } from "./i18n.svelte";
import { following } from "./latest";
import { warningText } from "./results";

const detail = "objects_overlap: roof window 1 would lie on chimney 0 (0.250 m²); delete or move one of them first";
const refused = { kind: "window", index: 1, over: { kind: "chimney", index: 0 } } as const;

describe("a refusal for two objects in one place", () => {
  beforeEach(() => (i18n.locale = "cs"));

  it("is read back from the core's text, towers too", () => {
    expect(offRoofFromDetail(detail)).toEqual(refused);
    expect(offRoofFromDetail("objects_overlap: tower 2 would lie on tower 0 (1.000 m²); delete or move one of them first")).toEqual({ kind: "tower", index: 2, over: { kind: "tower", index: 0 } });
  });

  it("names both objects by their numbers in the list, in every language", () => {
    const want = { cs: ["střešní okno 2", "komín 1"], sk: ["strešné okno 2", "komín 1"], en: ["roof window 2", "chimney 1"], de: ["Dachfenster 2", "Schornstein 1"] };
    for (const { id: l } of LOCALES) {
      i18n.locale = l;
      const text = offRoofReason(refused);
      for (const name of want[l]) expect(text).toContain(name);
      expect(text).not.toMatch(/[{}]|objects_overlap/);
      // Beside the pointer: only what is there already.
      expect(offRoofShort(refused).toLowerCase()).toContain(want[l][1].toLowerCase());
      expect(offRoofShort(refused).length).toBeLessThan(40);
    }
  });

  it("reaches the save, the building dialog and the tower dialog as that text", () => {
    const text = offRoofReason(refused);
    expect(describeError({ code: "out_of_range", detail }, "save").message).toBe(text);
    expect(transformRefusal({ code: "out_of_range", detail })?.text).toBe(text);
    expect(towerRefusal({ code: "objects_overlap", detail })?.text).toBe(text);
  });

  // Two objects that overlapped before, one of them moved: nobody can say that
  // the overlap did not grow (review round 4, R4-3).
  it("that could not be compared is told as that, not as two objects in one place, in every language", () => {
    const text = "objects_too_complex: chimney 0 and chimney 1 have too many corners to compare; delete or move one of them first";
    for (const { id: l } of LOCALES) {
      i18n.locale = l;
      const { message } = describeError({ code: "out_of_range", detail: text }, "save");
      const pair = { kind: "chimney", index: 0, over: { kind: "chimney", index: 1 } } as const;
      expect(message, l).not.toBe(offRoofReason(pair));
      expect(message, `${l}: no general text`).not.toBe(describeError({ code: "out_of_range", detail: "" }, "save").message);
      expect(message, `${l}: names both`).toMatch(/1.*2/s);
      expect(message).not.toMatch(/[{}]|objects_/);
    }
  });

  it("tells a dormer's field which object is in its place", () => {
    const e = { code: "objects_overlap", detail: "objects_overlap: dormer 0 would lie on chimney 2 (0.250 m²); delete or move one of them first" };
    expect(dormerRefusal(e)).toBe("Tady už je komín 3");
    expect(dormerRefusal({ ...e, detail: "objects_overlap: chimney 2 would lie on dormer 0 (0.250 m²); delete or move one of them first" })).toBe("Tady už je komín 3");
  });

  it("names what a dormer carries onto another object or off the roof, in every language", () => {
    const onto = { code: "objects_overlap", detail: "objects_overlap: chimney 1 would lie on chimney 0 (0.160 m²); delete or move one of them first" };
    const off = { code: "object_off_roof", detail: "object_off_roof: chimney 1 would lie 0.06 m² off the roof; place it within the roof's outline" };
    const want = { cs: ["komín 2", "komín 1"], sk: ["komín 2", "komín 1"], en: ["chimney 2", "chimney 1"], de: ["schornstein 2", "schornstein 1"] };
    for (const { id: l } of LOCALES) {
      i18n.locale = l;
      for (const name of want[l]) expect(dormerRefusal(onto)?.toLowerCase()).toContain(name);
      expect(dormerRefusal(off)?.toLowerCase()).toContain(want[l][0]);
    }
  });

  it("names both in the warning of a job saved with an overlap, in every language", () => {
    const w = { kind: "objects_overlap", value: 2, objects: [{ kind: "window", index: 1 }, { kind: "tower", index: 0 }] } as const;
    const want = { cs: ["střešní okno 2", "věž 1"], sk: ["strešné okno 2", "veža 1"], en: ["roof window 2", "tower 1"], de: ["Dachfenster 2", "Turm 1"] };
    for (const { id: l } of LOCALES) {
      i18n.locale = l;
      const text = warningText({ ...w, objects: [...w.objects] });
      for (const name of [...want[l], ": 2)"]) expect(text).toContain(name);
      expect(text).not.toMatch(/[{}]|res\.warn/);
    }
  });

  it("says that a window is deducted whole and chimneys on each other once, in every language", () => {
    const once = { cs: "jen jednou", sk: "len raz", en: "cut out once", de: "nur einmal" };
    for (const { id: l } of LOCALES) {
      i18n.locale = l;
      const named = [{ kind: "chimney", index: 0 }, { kind: "chimney", index: 1 }] as { kind: "chimney"; index: number }[];
      for (const objects of [undefined, named]) expect(warningText({ kind: "objects_overlap", value: 1, objects })).toContain(once[l]);
    }
  });

  it("says off the roof and in a shaft as briefly", () => {
    expect(offRoofShort({ kind: "chimney", index: 0, off_area: 0.2 })).toBe("Mimo střechu");
    expect(offRoofShort({ kind: "chimney", index: 0, off_area: 0.2, tower: 1 })).toBe("Tady už je věž 2");
    expect(offRoofShort({ kind: "window", index: 3, off_area: 0.2, tower: 1, by_tower: true })).toBe("Tady už je střešní okno 4");
  });
});

describe("following: the core is asked while the pointer moves", () => {
  it("has one question out, asks the newest next and drops the answer after a stop", async () => {
    const asked: number[] = [];
    const seen: number[] = [];
    const answers: ((n: number) => void)[] = [];
    const f = following(
      (n: number) => {
        asked.push(n);
        return new Promise<number>((done) => answers.push(done));
      },
      (n) => seen.push(n),
    );
    for (const n of [1, 2, 3]) f.ask(n);
    expect(asked).toEqual([1]);
    answers[0](1);
    await new Promise((r) => setTimeout(r));
    expect([asked, seen]).toEqual([[1, 3], [1]]);
    f.ask(4);
    f.stop();
    answers[1](3);
    await new Promise((r) => setTimeout(r));
    expect([asked, seen]).toEqual([[1, 3], [1]]);
    f.ask(5);
    expect(asked).toEqual([1, 3, 5]);
  });

  it("goes on after a question that failed", async () => {
    const seen: number[] = [];
    const f = following(async (n: number) => (n === 1 ? Promise.reject(new Error("x")) : n), (n) => seen.push(n));
    f.ask(1);
    f.ask(2);
    await new Promise((r) => setTimeout(r));
    expect(seen).toEqual([2]);
  });
});
