import { describe, expect, it } from "vitest";
import { deletePartQuestion, deleteDormerQuestion, describeBroken, describeCalcError, describeError, describeProblem, describeRefusal, dormerRefusal, refusalReason, toAppError, transformRefusal } from "./errors";
import { DICTS, i18n, t, type Locale } from "./i18n.svelte";

const setLocale = (l: Locale) => (i18n.locale = l);
import { emptyProject } from "./types";

describe("translations", () => {
  it("every locale has every key", () => {
    const cs = Object.keys(DICTS.cs);
    for (const [loc, dict] of Object.entries(DICTS)) {
      const missing = cs.filter((k) => !(k in dict));
      expect(missing, loc).toEqual([]);
    }
  });

  it("never names DACAD in the UI", () => {
    for (const [loc, dict] of Object.entries(DICTS)) {
      const hits = Object.entries(dict).filter(([, v]) => /dacad/i.test(v)).map(([k]) => k);
      expect(hits, loc).toEqual([]);
    }
  });
});

describe("describeError", () => {
  it("translates a backend error code and keeps the detail", () => {
    setLocale("en");
    const d = describeError({ code: "not_found", id: "dum", detail: "dum: project not found" }, "load");
    expect(d.title).toBe("Could not open the job");
    expect(d.message).toContain("no longer in the folder");
    expect(d.detail).toBe("dum: project not found");
  });

  // PROD-004 (review 2026-12-27 GAP-ERR-003): the edit of a failed save is
  // only in the editor; "your data is safe" was said of it.
  it("a save that failed inside says that the edit is not saved, in every language", () => {
    const claims: Record<Locale, RegExp> = { cs: /v pořádku/i, sk: /v poriadku/i, en: /\bsafe\b/i, de: /sicher/i };
    const notSaved: Record<Locale, RegExp> = { cs: /není uložena/, sk: /nie je uložená/, en: /not saved/, de: /nicht gespeichert/ };
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      for (const e of [{ code: "internal", detail: "the check failed" }, new Error("something else")]) {
        const d = describeError(e, "save");
        expect(d.message, l).toBe(DICTS[l]["err.save_internal"]);
        expect(d.message, l).toMatch(notSaved[l]);
        expect(d.message, l).not.toMatch(claims[l]);
        expect(d.title, l).toBe(DICTS[l]["err.action.save"]);
        expect(d.detail, l).toBe(e instanceof Error ? e.message : e.detail);
      }
      // Reading a job changes none: the texts of the other actions stay.
      expect(describeError({ code: "internal" }, "load").message, l).toBe(DICTS[l]["err.internal"]);
      expect(describeError(new Error("something else"), "load").message, l).toBe(DICTS[l]["err.unknown"]);
    }
    setLocale("en");
  });

  it("settings held by another Tectora say so and to try again, in every language (ARCH-001)", () => {
    const seen = new Set<string>();
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      // The settings commands reject with the bare code.
      const d = describeError("busy", "settings");
      expect(d.message, l).toBe(DICTS[l]["settings.err.busy"]);
      expect(d.message, l).not.toBe(DICTS[l]["err.busy"]);
      seen.add(d.message);
      expect(describeError({ code: "busy" }, "revert").message, l).toBe(DICTS[l]["err.busy"]);
    }
    expect(seen.size).toBe(4);
    setLocale("en");
  });

  it("revert_out_of_limits says the job is fine, not damaged, in every language (audit 2026-11-23 HUNT-1402)", () => {
    const detail = "dum: the earlier version is outside the current limits and cannot be restored; the job itself is unchanged (value 1000000000 at `parts[0].edges[0].start.x` is out of range)";
    const seen = new Set<string>();
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const d = describeError({ code: "revert_out_of_limits", id: "dum", detail }, "revert");
      expect(d.code).toBe("revert_out_of_limits");
      expect(d.message, l).toBe(DICTS[l]["err.revert_out_of_limits"]);
      expect(d.message, l).not.toBe(DICTS[l]["err.unreadable"]);
      expect(d.detail).toBe(detail);
      seen.add(d.message);
    }
    expect(seen.size).toBe(4);
    setLocale("en");
    expect(describeError({ code: "revert_out_of_limits", detail }, "revert").message).not.toMatch(/damaged|backup/i);
  });

  it("revert_out_of_limits_damaged does not call a job whose file cannot be read fine, in every language (audit 2026-11-23 ARCH-1503)", () => {
    const detail = "dum: the earlier version is outside the current limits and cannot be restored; the job file itself cannot be read (value 1000000000 at `parts[0].edges[0].start.x` is out of range)";
    const seen = new Set<string>();
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const d = describeError({ code: "revert_out_of_limits_damaged", id: "dum", detail }, "revert");
      expect(d.code).toBe("revert_out_of_limits_damaged");
      expect(d.message, l).toBe(DICTS[l]["err.revert_out_of_limits_damaged"]);
      expect(d.message, l).not.toBe(DICTS[l]["err.revert_out_of_limits"]);
      expect(d.detail).toBe(detail);
      seen.add(d.message);
    }
    expect(seen.size).toBe(4);
    setLocale("en");
    const m = describeError({ code: "revert_out_of_limits_damaged", detail }, "revert").message;
    expect(m).not.toMatch(/is fine|not changed/i);
    expect(m).toMatch(/cannot be read/);
  });

  it("too_complex says the job is too complex and what to remove, in every language (HUNTIO-004)", () => {
    const detail = "the design is too complex to calculate: its buildings overlap too much";
    const seen = new Set<string>();
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const d = describeError({ code: "too_complex", detail }, "calc");
      expect(d.code).toBe("too_complex");
      expect(d.message, l).not.toBe(DICTS[l]["err.unknown"]);
      expect(d.message, l).toBe(DICTS[l]["err.too_complex"]);
      expect(d.detail).toBe(detail);
      seen.add(d.message);
    }
    expect(seen.size).toBe(4);
  });

  it("too_many names the pitch break and dormer limits and points to the details (DR-004)", () => {
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const d = describeError({ code: "too_many", detail: "too many pitch breaks of one wall: 65 (at most 64)" }, "load");
      expect(d.message, l).toContain("64");
      const text = d.message.toLocaleLowerCase(l);
      expect(text, l).toContain(DICTS[l]["tool.dormer"].toLocaleLowerCase(l).slice(0, 4));
      expect(text, l).toContain(DICTS[l]["err.details"].toLocaleLowerCase(l).slice(0, 6));
      expect(d.detail).toBe("too many pitch breaks of one wall: 65 (at most 64)");
    }
  });

  it("too_many for unknown keys names them, not buildings or walls (audit 2026-11-23 ARCH-1201)", () => {
    for (const detail of [
      "deep: the job cannot be opened (unknown keys nested too deep: 40 levels (at most 32))",
      "too much data in unknown keys: 70000 bytes (at most 65536)",
    ]) {
      for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
        setLocale(l);
        const d = describeError({ code: "too_many", detail }, "load");
        expect(d.code).toBe("too_many");
        expect(d.message, l).toBe(DICTS[l]["err.unknown_keys"]);
        expect(d.message, l).toContain("32");
        expect(d.detail).toBe(detail);
      }
    }
    setLocale("en");
    expect(describeError({ code: "too_many", detail: "too many parts: 201 (at most 200)" }, "load").message).toBe(DICTS.en["err.too_many"]);
  });

  it("not_calculated says the result cannot be stored for the offer", () => {
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const d = describeError({ code: "not_calculated" }, "save");
      expect(d.message, l).toBe(DICTS[l]["err.not_calculated"]);
      expect(d.message, l).not.toBe(DICTS[l]["err.unknown"]);
    }
  });

  it("a file type a job does not carry is refused with its own message (HUNTIO-001)", () => {
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const d = describeError({ code: "not_attachable", detail: "mail.msg: only drawings, photos and documents can be attached" }, "files");
      expect(d.message, l).toBe(DICTS[l]["err.not_attachable"]);
      expect(d.message, l).not.toBe(DICTS[l]["err.unknown"]);
      expect(d.message, l).toContain("PDF");
      expect(d.detail).toContain("mail.msg");
    }
  });

  it("recognises Tauri's argument errors as an empty field", () => {
    const e = toAppError("invalid args `project` for command `calc`: invalid type: null, expected f64");
    expect(e.code).toBe("invalid_input");
  });

  it("falls back to a generic message for unknown codes and plain errors", () => {
    setLocale("cs");
    expect(describeError({ code: "something_new" }).message).toBe("Nastala neočekávaná chyba.");
    const d = describeError(new Error("boom"));
    expect(d.code).toBe("unknown");
    expect(d.detail).toBe("boom");
  });
});

describe("calculation errors", () => {
  it("explains the calculation error in the user's language only", () => {
    setLocale("de");
    const d = describeCalcError({
      kind: "open_faces",
      code: "E00002",
      message_id: 0xa0f,
      message: "E00002 : Nicht geschlossene Fläche(n) vorhanden",
    });
    expect(d.title).toContain("Flächen sind nicht geschlossen");
    expect(d.code).toBe("open_faces");
    expect(JSON.stringify(d)).not.toContain("DACAD");
  });

  it("names the building whose roof fails on its own", () => {
    // One core error stops every roof of the job; the bar says which building to fix.
    setLocale("cs");
    const p = emptyProject("x");
    p.parts = [
      { name: "Main", edges: [] },
      { name: "Garáž", edges: [] },
    ] as never;
    const e = { kind: "open_faces", message: "x", parts: [1] } as const;
    const d = describeCalcError({ ...e, parts: [1] }, p);
    expect(d.title.startsWith("Budova 2 „Garáž“ – ")).toBe(true);
    expect(d.hint).toContain("Ostatní budovy");
    // One building, or no culprit: as before.
    expect(describeCalcError({ ...e, parts: [] }, p).title).toBe("Střechu nelze spočítat: plochy se neuzavírají");
  });

  it("adds the parallel walls to the kind's own hint, numbered from 1 (TEST-007, ARCH-006)", () => {
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const plain = describeCalcError({ kind: "cut", message: "x" });
      expect(plain.hint, l).toBe(DICTS[l]["calc.hint.cut"]);
      const d = describeCalcError({ kind: "cut", message: "x", edges: [0, 2] });
      // The kind's hint stays, the walls follow it.
      expect(d.hint.startsWith(DICTS[l]["calc.hint.cut"] + " "), l).toBe(true);
      const walls = d.hint.slice(DICTS[l]["calc.hint.cut"].length);
      expect(walls, l).toMatch(/\b1\b/);
      expect(walls, l).toMatch(/\b3\b/);
      expect(walls, l).not.toMatch(/\b[02]\b/);
      expect(walls, l).not.toContain("{");
      // One wall is no pair: the kind's hint alone.
      expect(describeCalcError({ kind: "cut", message: "x", edges: [4] }).hint, l).toBe(DICTS[l]["calc.hint.cut"]);
      expect(describeCalcError({ kind: "cut", message: "x", edges: [] }).hint, l).toBe(DICTS[l]["calc.hint.cut"]);
    }
    // With several buildings the three sentences add up.
    setLocale("cs");
    const p = emptyProject("x");
    p.parts = [
      { name: "Main", edges: [] },
      { name: "Garáž", edges: [] },
    ] as never;
    const d = describeCalcError({ kind: "open_faces", message: "x", parts: [0], edges: [0, 2] }, p);
    expect(d.hint).toContain(DICTS.cs["calc.hint.open_faces"]);
    expect(d.hint).toContain("Roviny stěn 1 a 3");
    expect(d.hint).toContain("Ostatní budovy");
  });

  it("says why the own core gives no roof and names the walls at fault (DEP-006)", () => {
    const reasons = ["overhang", "lean", "courtyard", "clad_gable", "no_roof_plane", "open", "input", "too_complex", "internal"] as const;
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const titles = reasons.map((reason) => describeCalcError({ kind: "not_covered", reason, message: "x" }).title);
      expect(new Set(titles).size, l).toBe(reasons.length);
      for (const title of titles) expect(title, l).not.toContain("not_covered");
      // No reason (an answer of another version): the general text.
      expect(describeCalcError({ kind: "not_covered", message: "x" }).title, l).toBe(DICTS[l]["calc.err.not_covered"]);
    }
    setLocale("cs");
    const p = emptyProject("x");
    p.parts = [{ name: "Main", edges: [] }] as never;
    const lean = { kind: "not_covered", reason: "lean", message: "x", edges: [1, 2] } as const;
    const d = describeCalcError({ ...lean, edges: [1, 2] }, p);
    // Two walls at fault are no pair of parallel planes.
    expect(d.hint).toBe(`${DICTS.cs["calc.hint.not_covered.lean"]} Stěny: 2, 3.`);
    expect(d.code).toBe("not_covered: lean");
    expect(d.show).toEqual({ part: 0, edge: 1 });
    p.parts = [{ name: "Main", edges: [] }, { name: "Garáž", edges: [] }, { name: "Main", edges: [] }] as never;
    const two = describeCalcError({ ...lean, edges: [1], parts: [1] }, p);
    expect(two.title.startsWith("Budova 2 „Garáž“ – Střechu nelze spočítat: stěna")).toBe(true);
    expect(two.hint).toContain("Stěny: 2.");
    expect(two.show).toEqual({ part: 1, edge: 1 });
    // With two buildings named, the walls of the first are not said as both's.
    expect(describeCalcError({ ...lean, edges: [1], parts: [1, 2] }, p).hint).not.toContain("Stěny:");
  });

  it("names the part and wall of an input problem", () => {
    setLocale("cs");
    const p = emptyProject("x");
    p.parts = [
      { name: "Dům", edges: [] },
      { name: "Garáž", edges: [] },
    ] as never;
    expect(describeProblem({ item: "part", index: 1, edge: 2, code: "pitch_range" }, p)).toBe(
      "Budova 2 „Garáž“, stěna 3: sklon musí být od 2° do 178°",
    );
  });

  it("names the chimney or opening whose outline crosses itself, in every language (MODEL-019)", () => {
    const p = emptyProject("x");
    const want: Record<Locale, [string, string]> = {
      cs: ["Komín 2", "obrys se kříží, nepočítá se"],
      sk: ["Komín 2", "obrys sa kríži, nepočíta sa"],
      en: ["Chimney 2", "the outline crosses itself; it is not counted"],
      de: ["Schornstein 2", "der Umriss kreuzt sich; er wird nicht gerechnet"],
    };
    for (const l of Object.keys(want) as Locale[]) {
      setLocale(l);
      const [where, what] = want[l];
      expect(describeProblem({ item: "chimney", index: 1, code: "outline_crosses" }, p), l).toBe(`${where}: ${what}`);
      expect(describeProblem({ item: "opening", index: 0, code: "outline_crosses" }, p), l).toContain(what);
    }
  });

  it("shows wall 1 of the failing building and says that the others wait for it", () => {
    i18n.locale = "en";
    expect(describeCalcError({ kind: "cut", message: "x" }).hint).toBe(DICTS.en["calc.hint.cut"]);
    expect(describeCalcError({ kind: "cut", message: "x" }).show).toBeNull();
    const p = emptyProject("x");
    p.parts = [
      { name: "Main", edges: [] },
      { name: "Garage", edges: [] },
    ] as never;
    expect(describeCalcError({ kind: "cut", message: "x", parts: [1] }, p).show).toEqual({ part: 1, edge: 0 });
    expect(describeCalcError({ kind: "cut", message: "x", parts: [1] }, p).hint).toContain(DICTS.en["calc.hint.othersWait"]);
    // A building index the project does not have is not shown.
    expect(describeCalcError({ kind: "cut", message: "x", parts: [5] }, p).show).toBeNull();
  });
});

describe("refusals of the core (ERR-003)", () => {
  const below = "at a building height of 0.500 m an eave would be -0.500 m, below the ground";

  it("a refused building height is a refusal with the core's reason, in every language", () => {
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      setLocale(l);
      const d = describeRefusal({ code: "refused", detail: below }, "height");
      expect(d, l).not.toBeNull();
      expect(d!.title, l).toBe(DICTS[l]["refuse.title.height"]);
      expect(d!.message, l).toBe(DICTS[l]["refuse.belowGround"]);
      expect(d!.message, l).not.toBe(DICTS[l]["err.invalid_input"]);
      expect(d!.title, l).not.toBe(DICTS[l]["err.action.calc"]);
      expect(d!.detail).toBe(below);
      expect(d!.code).toBe("refused");
    }
  });

  it("names the range and the face the core gives", () => {
    setLocale("cs");
    expect(refusalReason("from_eave 600.000 is out of range (0 to 500 m from the edge of its roof face)")).toBe("Povolený rozsah 0 až 500");
    expect(refusalReason("height 1e9 is out of range (0.5 to 1000 m)")).toBe("Povolený rozsah 0,5 až 1000");
    expect(refusalReason("the object would leave its roof face (from the eave); give a smaller distance")).toBe(DICTS.cs["place.refused"]);
    expect(refusalReason("the object stands on no roof face, so it has no distances to set")).toBe(DICTS.cs["refuse.noFace"]);
    expect(refusalReason("hand-drawn face 3 has fewer than 3 corners")).toBe(DICTS.cs["refuse.other"]);
    expect(describeRefusal({ code: "refused", detail: "x" }, "face")!.title).toBe(DICTS.cs["refuse.title.face"]);
  });

  it("other errors are not refusals; the code itself has a message", () => {
    expect(describeRefusal({ code: "out_of_range", detail: "x" }, "height")).toBeNull();
    expect(describeRefusal(new Error("boom"), "place")).toBeNull();
    setLocale("en");
    expect(describeError({ code: "refused" }).message).toBe(DICTS.en["err.refused"]);
  });
});

describe("settings command errors (ERRU-002)", () => {
  it("keeps a bare settings code as the code, not as an unknown error", () => {
    expect(toAppError("not_writable")).toEqual({ code: "not_writable" });
    expect(toAppError("io")).toEqual({ code: "io" });
    // Any other text stays an unknown error with the text as its detail.
    expect(toAppError("boom").code).toBe("unknown");
  });

  it("says what is wrong with the folder, under the settings title", () => {
    const d = describeError("not_writable", "settings");
    expect(d.code).toBe("not_writable");
    expect(d.title).toBe(t("err.action.settings"));
    expect(d.message).toBe(t("settings.err.not_writable"));
    // From another action the reason is the same.
    expect(describeError("not_writable", "save").message).toBe(t("settings.err.not_writable"));
  });

  it("says a change over a damaged settings file was not saved, and keeps the start notice (audit r3 ERR-301)", () => {
    expect(toAppError("settings_unreadable")).toEqual({ code: "settings_unreadable" });
    expect(describeError("settings_unreadable", "settings").message).toBe(t("settings.err.settings_unreadable"));
    expect(describeError("settings_unreadable").message).toBe(t("err.settings_unreadable"));
  });
});

describe("round-3 audit: a job too large to export (ARCH-205)", () => {
  it("names the job's own size, not the attachment limits", () => {
    setLocale("en");
    const job = describeError({ code: "too_large", detail: "job bundle: the job is too large to hand over (17 MB, at most 16 MB); shorten its notes" }, "export");
    expect(job.message).toBe(t("err.job_too_large"));
    expect(job.message).not.toMatch(/256/);
    const file = describeError({ code: "too_large", detail: "x.pdf: larger than 256 MB" }, "files");
    expect(file.message).toBe(t("err.too_large"));
  });
  it("titles a refused stored result as a refusal, not as a failed save (UI-206)", () => {
    setLocale("cs");
    const d = describeError({ code: "no_building" }, "storeResult");
    expect(DICTS.cs["err.action.storeResult"]).toBeTruthy();
    expect(d.title).toBe(DICTS.cs["err.action.storeResult"]);
    expect(d.title).not.toBe(t("err.action.save"));
  });
});

describe("round-5 audit: a result too large to keep (HUNT-405)", () => {
  it("says the roof is too large, not that the stored result is damaged", () => {
    for (const locale of ["cs", "sk", "en", "de"] as const) {
      setLocale(locale);
      const d = describeError(
        { code: "figures_too_large", detail: "the figures are too large to keep: a figure is not a number of a real roof (at most 1000000000)" },
        "storeResult",
      );
      expect(d.message).toBe(DICTS[locale]["err.figures_too_large"]);
      expect(d.message).not.toBe(t("err.unknown"));
    }
  });
});

describe("a job file in another encoding (round 5)", () => {
  it("is called not readable text, not damaged, in every language", () => {
    const was = i18n.locale;
    try {
      for (const loc of ["cs", "sk", "en", "de"] as Locale[]) {
        i18n.locale = loc;
        const d = describeError({ code: "unreadable", detail: "cp1250.tectora: not UTF-8 text (saved in another encoding?), at byte 58" }, "load");
        expect(d.message).toBe(t("err.unreadable_text"));
        expect(d.message).not.toBe(t("err.unreadable"));
        expect(describeError({ code: "unreadable", detail: "expected value at line 1 column 1" }, "load").message).toBe(t("err.unreadable"));
      }
    } finally {
      i18n.locale = was;
    }
    expect(DICTS.en["err.unreadable_text"]).not.toMatch(/damaged/i);
    expect(DICTS.cs["err.unreadable_text"]).not.toMatch(/poškozen/i);
    expect(DICTS.sk["err.unreadable_text"]).not.toMatch(/poškoden/i);
    expect(DICTS.de["err.unreadable_text"]).not.toMatch(/beschädigt/i);
  });
});

describe("round 14: the press's own notices (TEST-1303, UX-1301, UI-1301)", () => {
  const LOCALES = ["cs", "sk", "en", "de"] as Locale[];

  it("busy_edits, busy_open and left_before_action give their own text in every language, as warnings", async () => {
    const { notifyError, toasts, dismiss } = await import("./notify.svelte");
    for (const l of LOCALES) {
      setLocale(l);
      const texts = new Set<string>();
      for (const code of ["busy_edits", "busy_open", "left_before_action"]) {
        const d = describeError({ code, id: "x", detail: "d" }, "revert");
        expect(d.code).toBe(code);
        expect(d.message, `${l} ${code}`).toBe(t(`err.${code}`));
        expect(d.message, `${l} ${code} is not the unknown-code text`).not.toBe(t("err.unknown"));
        texts.add(d.message);
        const id = notifyError({ code, id: "x" }, "revert", "Job");
        expect(toasts.find((x) => x.id === id)?.kind, `${l} ${code}`).toBe("warning");
        dismiss(id);
      }
      expect(texts.size, l).toBe(3);
    }
  });

  it("busy_edits speaks of the press, not of a step, and cs / sk have no comma before nebo / alebo (UX-1301)", () => {
    expect(DICTS.cs["err.busy_edits"]).toContain("před stisknutím");
    expect(DICTS.sk["err.busy_edits"]).toContain("pred stlačením");
    expect(DICTS.en["err.busy_edits"]).toContain("before you pressed it");
    expect(DICTS.de["err.busy_edits"]).toContain("vor dem Klick");
    expect(DICTS.cs["err.busy_edits"]).not.toMatch(/, nebo/);
    expect(DICTS.sk["err.busy_edits"]).not.toMatch(/, alebo/);
    for (const l of LOCALES) expect(DICTS[l]["err.busy_edits"], l).not.toMatch(/tímto krokem|týmto krokom|this step|diesem Schritt/);
  });

  it("Revert all refused is titled in the plural, its own key in every language (UI-1301)", () => {
    for (const l of LOCALES) {
      setLocale(l);
      const all = describeError({ code: "busy", id: "x" }, "revertAll").title;
      expect(all, l).toBe(t("err.action.revertAll"));
      expect(all, l).not.toBe(t("err.action.revert"));
    }
    setLocale("en");
    expect(describeError({ code: "busy" }, "revertAll").title).toBe("Could not revert the changes");
  });
});

describe("round 14: the library's list of files that cannot be read (ARCH-1303)", () => {
  const LOCALES = ["cs", "sk", "en", "de"] as Locale[];

  it("a job refused for too-deep unknown keys is explained as such, never as the operating system's refusal", () => {
    for (const l of LOCALES) {
      setLocale(l);
      const text = describeBroken({ id: "deep", code: "too_many", detail: "unknown keys nested too deep: 33 levels (at most 32)" });
      expect(text, l).toBe(t("err.unknown_keys"));
      expect(text, l).not.toBe(t("err.io"));
    }
  });

  it("each code the store's scan gives has its own text; one errors.ts does not know is an io error", () => {
    setLocale("en");
    for (const code of ["unreadable", "newer_format", "permission_denied", "internal", "disk_full", "foreign_entry", "invalid_id", "not_found", "busy", "too_many", "io"]) {
      expect(describeBroken({ id: "j", code, detail: "" }), code).toBe(t(`err.${code}`, { id: "j" }));
    }
    expect(describeBroken({ id: "j", code: "unreadable", detail: "j: not UTF-8 text" })).toBe(t("err.unreadable_text"));
    expect(describeBroken({ id: "j", code: "something_new", detail: "" })).toBe(t("err.io"));
  });
  it("names a save refused for an object off the roof", () => {
    const d = describeError({ code: "out_of_range", detail: "object_off_roof: chimney 0 would lie 0.18 m² off the roof; place it within the roof's outline" }, "save");
    expect(d.message).toBe(t("err.object_off_roof"));
    expect(describeError({ code: "out_of_range", detail: "x 1e9" }).message).toBe(t("err.out_of_range"));
  });
});

describe("audit r24 ERR-2301: Edit building refused by the object rule", () => {
  it("say beside OK why a mirror of a job too complex to calculate is refused, in every language (core transform_part `too_complex`)", () => {
    for (const loc of ["cs", "sk", "en", "de"] as const) {
      setLocale(loc);
      const r = transformRefusal({ code: "too_complex", detail: "the job is too complex to calculate" });
      expect(r?.text, loc).toBe(t("xf.tooComplex"));
      expect(r?.text, loc).not.toMatch(/too_complex|xf\./);
      expect(r?.detail).toBe("too_complex");
    }
    setLocale("cs");
  });

  it("names a tower carried over another building's chimney, and an object carried into a shaft, beside OK", () => {
    i18n.locale = "en";
    const over = transformRefusal({ code: "tower_over_object", detail: "tower_over_object: tower 0 would stand over chimney 0 (0.36 m²); move the tower or the object" });
    expect(over?.text).toBe(t("tower.overObject", { tower: 1, what: t("tower.over.chimney"), n: 1, a: "0.36" }));
    expect(over?.detail).toBe("tower_over_object");
    const saved = transformRefusal({ code: "out_of_range", detail: "tower_over_object: tower 1 would stand over roof window 2 (1.20 m²); move the tower or the object" });
    expect(saved?.text).toContain("2");
    const shaft = transformRefusal({ code: "out_of_range", detail: "object_off_roof: dormer 0 would run 0.40 m² into the shaft of tower 0" });
    expect(shaft?.text).toBe(describeError({ code: "out_of_range", detail: "object_off_roof: dormer 0 would run 0.40 m² into the shaft of tower 0" }).message);
    const window = transformRefusal({ code: "out_of_range", detail: "object_off_roof: roof window 0 would lie 0.5 m² off the roof" });
    expect(window?.text).toBe(t("err.object_off_roof"));
    // A refusal keeps its reason; anything else is the core's failure, not a refusal.
    expect(transformRefusal({ code: "refused", detail: "x" })).not.toBeNull();
    expect(transformRefusal({ code: "out_of_range", detail: "x = 1e308" })).toBeNull();
    expect(transformRefusal({ code: "calc_failed" })).toBeNull();
    for (const l of ["cs", "sk", "en", "de"] as Locale[]) {
      i18n.locale = l;
      expect(transformRefusal({ code: "tower_over_object", detail: "tower_over_object: tower 0 would stand over chimney 0 (0.36 m²); move the tower or the object" })?.text).not.toMatch(/tower_over_object|\{/);
    }
    i18n.locale = "cs";
  });
});

describe("the user's check acts refused after a repair (check-session b2, ARCH-002)", () => {
  // The core may have written the repair of a lost act before it refused the
  // user's act, so these texts never claim that nothing was saved or changed.
  it("never say that nothing was saved or changed", () => {
    const nothing = /Nic se ne(uložilo|změnilo)|Nič sa ne(uložilo|zmenilo)|Nothing was (saved|changed)|Es wurde nichts (gespeichert|geändert)/;
    for (const key of ["err.no_such_finding", "err.not_handed_over", "err.unsure_limit"]) {
      for (const [loc, dict] of Object.entries(DICTS)) {
        const text = (dict as Record<string, string>)[key];
        expect(text, `${loc} ${key}`).toBeTruthy();
        expect(text, `${loc} ${key}`).not.toMatch(nothing);
      }
    }
  });
});

describe("the Delete building question names what goes with the building (toolbar check U8, core C2)", () => {
  const none = { towers: [], dormers: [], chimneys: [], windows: [], roof_openings: [] };
  it("keeps the plain and the towers-only questions", () => {
    setLocale("cs");
    expect(deletePartQuestion("Garáž", none)).toBe(t("editor.confirmDeletePart", { name: "Garáž" }));
    const p = { towers: [{ label: "Zvonice" }] } as any;
    expect(deletePartQuestion("Garáž", { ...none, towers: [0] }, p)).toBe(t("editor.confirmDeletePartTowers", { name: "Garáž", towers: "Zvonice" }));
  });
  it("counts the dormers, windows, chimneys and openings, and names the towers, in every language", () => {
    for (const loc of ["cs", "sk", "en", "de"] as const) {
      setLocale(loc);
      const q = deletePartQuestion("Garáž", { towers: [1], dormers: [0], chimneys: [0, 2], windows: [1, 3, 4], roof_openings: [] }, { towers: [{}, { label: "" }] } as any);
      const what = [t("res.obj.dormers", { n: 1 }), t("res.obj.windows", { n: 3 }), t("res.obj.chimneys", { n: 2 }), t("tower.n", { n: 2 })].join(", ");
      expect(q, loc).toBe(t("editor.confirmDeletePartObjects", { name: "Garáž", what }));
      expect(q, loc).not.toContain(t("res.obj.holes", { n: 0 }));
    }
    setLocale("cs");
    expect(deletePartQuestion("Garáž", { ...none, roof_openings: [0] })).toBe("Smazat budovu „Garáž“ i s její střechou a s tím, co na ní leží (Střešní otvory: 1)?");
  });
});

describe("the question before a dormer is deleted (INP-007)", () => {
  const none = { towers: [], dormers: [], chimneys: [], windows: [], roof_openings: [] };
  it("names what lies on the dormer, and only then", () => {
    for (const loc of ["cs", "sk", "en", "de"] as const) {
      setLocale(loc);
      expect(deleteDormerQuestion(1, none), loc).toBe(t("dormer.confirmDelete", { n: 2 }));
      const q = deleteDormerQuestion(1, { ...none, windows: [0, 2], chimneys: [1] });
      expect(q, loc).toContain(t("res.obj.windows", { n: 2 }));
      expect(q, loc).toContain(t("res.obj.chimneys", { n: 1 }));
      expect(q, loc).toContain(" 2 ");
    }
    setLocale("cs");
  });
});

describe("what no flat roof or tower has is refused in the user's words (INP-007)", () => {
  const refusal = (detail: string) => describeError({ code: "not_buildable", detail });
  it("names the tower or says that a flat roof has no dormers, in every language", () => {
    for (const loc of ["cs", "sk", "en", "de"] as const) {
      setLocale(loc);
      const wide = refusal("tower_tier_size: tower 1: a tier reaches at most 20 m out from the shaft; check m against cm or mm");
      expect(wide.message, loc).toBe(`${t("tower.n", { n: 2 })}: ${t("prob.tower_tier_reach")}.`);
      expect(refusal("flat_roof_dormer: dormer 0: a flat roof has no dormers").message, loc).toBe(t("refuse.flatDormer"));
      // In the dormer's window and bar it is the dormer's reason, not a failed calculation.
      expect(dormerRefusal({ code: "not_buildable", detail: "flat_roof_dormer: dormer 0: a flat roof has no dormers" }), loc).toBe(t("refuse.flatDormer"));
      expect(refusal("another reason").message, loc).toBe(t("err.not_buildable"));
    }
    setLocale("cs");
  });
  it("names what a lower building would put under the ground", () => {
    for (const loc of ["cs", "sk", "en", "de"] as const) {
      setLocale(loc);
      const at = (what: string) => refusalReason(`below_ground: the building's height would put ${what} index 1 at -1.5 m, below the ground; move or delete it first`);
      expect(at("dormer"), loc).toContain(t("dormer.n", { n: 2 }));
      expect(at("line"), loc).toContain(t("ck.obj.manualLine", { n: 2 }));
      expect(at("chimney"), loc).toContain(`${t("opening.chimney")} 2`);
      expect(at("chimney"), loc).toMatch(/[-−]1[.,]5/);
    }
    setLocale("cs");
  });
});

describe("a job name the core refuses (review ERR-001)", () => {
  const details = {
    chars: "the job name must not contain control or invisible characters (U+200B); use one line of plain text",
    long: "the job name is too long (at most 500 characters)",
    empty: "the job name must not be empty",
  };

  it("is named as the cause, not a dimension over 100 km, in every language", () => {
    const was = i18n.locale;
    try {
      for (const loc of ["cs", "sk", "en", "de"] as Locale[]) {
        setLocale(loc);
        for (const action of ["duplicate", "create"] as const) {
          const chars = describeError({ code: "out_of_range", detail: details.chars }, action);
          expect(chars.message).toBe(DICTS[loc]["err.job_name_chars"]);
          expect(chars.message).toBeTruthy();
          expect(chars.detail).toBe(details.chars);
          expect(chars.code).toBe("out_of_range");
          const long = describeError({ code: "out_of_range", detail: details.long }, action);
          expect(long.message).toBe(t("err.job_name_long", { max: "500" }));
          expect(long.message).toContain("500");
          expect(describeError({ code: "out_of_range", detail: details.empty }, action).message).toBe(t("err.invalid_input"));
        }
        // Any other value out of range keeps its text.
        expect(describeError({ code: "out_of_range", detail: "value 1e9 at `parts[0]` is out of range" }, "duplicate").message).toBe(t("err.out_of_range"));
      }
    } finally {
      i18n.locale = was;
    }
  });

  it("is told by the words the core uses (edit/mod.rs check_job_name)", async () => {
    // The module name is built at run time: the UI has no Node type definitions.
    const fs: { readFileSync(p: URL, enc: "utf8"): string } = await import(/* @vite-ignore */ ["node", "fs"].join(":"));
    const core = fs.readFileSync(new URL("../../../crates/tectora-core/src/edit/mod.rs", import.meta.url), "utf8");
    const rule = core.match(/pub fn check_job_name\([\s\S]*?\n\}/)?.[0] ?? "";
    expect(rule).toContain("the job name must not contain control or invisible characters (U+");
    expect(rule).toContain("the job name is too long (at most {MAX_JOB_TEXT_CHARS} characters)");
    expect(rule).toContain(details.empty);
  });
});

describe("the store's refusals of hunt 2026-12-31", () => {
  it("have a text of their own in every language", () => {
    const before = i18n.locale;
    const said = new Set<string>();
    for (const l of ["cs", "sk", "en", "de"] as const) {
      i18n.locale = l;
      const texts = [
        describeError({ code: "file_job_in_trash", id: "a", detail: "plan.pdf" }, "restore").message,
        describeError({ code: "file_not_linked", id: "a", detail: ".trash/1-a/files/plan.pdf" }, "restore").message,
        // The job's own size, not an attached file's.
        describeError({ code: "too_large", id: "a", detail: "the job file would be larger than 64 MB, which Tectora does not open; the job was not saved" }, "save").message,
      ];
      expect(texts[2], l).not.toBe(describeError({ code: "too_large", detail: "plan.pdf" }).message);
      expect(texts[2], l).toContain("64 MB");
      for (const text of texts) {
        expect(text, l).not.toMatch(/err\.|unknown/);
        said.add(text);
      }
    }
    i18n.locale = before;
    expect(said.size).toBe(12);
  });
});
