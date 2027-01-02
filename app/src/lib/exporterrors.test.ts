// What the Export dialog says when a plan, a picture or a job bundle cannot be
// written (ERR-05, ERR-06 of the hunt 2026-12-31): the codes of
// `jobcommands::export_plan_file` and `save_png`.
import { describe, expect, it } from "vitest";
import { describeError } from "./errors";
import { DICTS, i18n } from "./i18n.svelte";

describe("a file the Export dialog cannot write", () => {
  const each = (check: (l: "cs" | "sk" | "en" | "de") => void) => {
    for (const l of ["cs", "sk", "en", "de"] as const) {
      i18n.locale = l;
      check(l);
    }
  };

  it("with another ending is told by the endings it may have, not as an empty field or 100 km", () => {
    each((l) => {
      const plan = describeError({ code: "wrong_file_ending", detail: "/a/strecha.txt: the file name must end in .pdf or .svg" }, "export");
      const picture = describeError({ code: "invalid_input", detail: "/a/strecha.jpg: the file name must end in .png" }, "export");
      for (const ending of [".pdf", ".svg", ".png"]) expect(plan.message, l).toContain(ending);
      for (const other of ["err.invalid_input", "err.out_of_range", "err.unknown"]) expect(plan.message, l).not.toBe(DICTS[l][other]);
      expect(picture.message, l).toBe(plan.message);
      // Any other refused input keeps its text.
      expect(describeError({ code: "invalid_input", detail: "not a PNG image" }, "export").message, l).toBe(DICTS[l]["err.invalid_input"]);
    });
  });

  it("in a refused folder or open elsewhere says so without naming the jobs folder", () => {
    each((l) => {
      const e = { code: "permission_denied", detail: "/a/strecha.pdf: Access is denied. (os error 5)" };
      const d = describeError(e, "export");
      expect(d.message, l).toBe(DICTS[l]["err.export_denied"]);
      expect(d.message, l).toBeTruthy();
      // A save into the library keeps its own text.
      expect(describeError(e, "save").message, l).toBe(DICTS[l]["err.permission_denied"]);
    });
  });

  it("in a folder that does not exist says so, not that a file was moved or deleted", () => {
    each((l) => {
      const e = { code: "file_not_found", detail: "/a/strecha.pdf: No such file or directory (os error 2)" };
      const d = describeError(e, "export");
      expect(d.message, l).toBe(DICTS[l]["err.export_no_folder"]);
      expect(d.message, l).toBeTruthy();
      // A file that is read keeps its own text.
      expect(describeError(e, "files").message, l).toBe(DICTS[l]["err.file_not_found"]);
    });
  });
});
