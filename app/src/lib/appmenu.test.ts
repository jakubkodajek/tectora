import { describe, expect, it } from "vitest";
import { menuTexts } from "./appmenu.svelte";
import { DICTS, i18n, type Locale } from "./i18n.svelte";

const shell = import.meta.glob("../../src-tauri/src/menu.rs", { query: "?raw", import: "default", eager: true }) as Record<string, string>;

describe("the app's menu bar (MENU-01)", () => {
  it("sends the shell a text for each of its names, in every language", () => {
    const struct = Object.values(shell)[0].match(/pub struct MenuTexts \{([\s\S]*?)\n\}/)![1];
    const names = [...struct.matchAll(/^ {4}(\w+): String,/gm)].map((m) => m[1].replace(/_(\w)/g, (_, c) => c.toUpperCase()));
    expect(names.length).toBeGreaterThan(15);
    for (const l of Object.keys(DICTS) as Locale[]) {
      i18n.locale = l;
      const texts = menuTexts();
      expect(Object.keys(texts).sort(), l).toEqual([...names].sort());
      for (const [k, v] of Object.entries(texts)) expect(v, `${l} ${k}`).toBe(DICTS[l][`appmenu.${k}`]);
    }
  });
});
