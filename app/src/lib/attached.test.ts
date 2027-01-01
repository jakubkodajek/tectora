import { describe, expect, it } from "vitest";
import { refusedFiles } from "./attached";
import { DICTS, i18n, type Locale } from "./i18n.svelte";

describe("files that were not attached (HOME-08, ERRUI-07)", () => {
  it("are each named with their own reason, in every language", () => {
    const refused = [
      { path: "C:\\Zakázky\\setup.exe", error: { code: "not_attachable", detail: "setup.exe: only drawings" } },
      { path: "/home/jan/p2.pdf", error: { code: "file_not_found" } },
    ];
    for (const l of Object.keys(DICTS) as Locale[]) {
      i18n.locale = l;
      const { title, message, detail } = refusedFiles(refused);
      expect(title, l).toMatch(/: 2$/);
      expect(message.split("\n"), l).toEqual([`setup.exe: ${DICTS[l]["err.not_attachable"]}`, `p2.pdf: ${DICTS[l]["err.file_not_found"]}`]);
      expect(detail).toContain("C:\\Zakázky\\setup.exe: setup.exe: only drawings");
    }
  });
});
