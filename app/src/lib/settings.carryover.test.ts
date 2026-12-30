// The first start after an update carries the values an older Tectora kept in
// the browser storage over into the settings file, once. While another Tectora
// holds the file the change ends with `busy` (`DATA-011`): nothing is lost, the
// next start carries them over (review 2026-12-30 ERR-004). The command
// `update_settings` rejects with the bare code, no object (CODE-005).
import { beforeEach, describe, expect, it, vi } from "vitest";

const getSettings = vi.fn();
const updateSettings = vi.fn();
vi.mock("./api", () => ({ api: { getSettings: () => getSettings(), updateSettings: (p: unknown) => updateSettings(p) } }));
vi.mock("./theme.svelte", () => ({ applyTheme: () => {} }));

const kept = new Map<string, string>();
Object.defineProperty(globalThis, "localStorage", {
  value: {
    getItem: (k: string) => kept.get(k) ?? null,
    setItem: (k: string, v: string) => void kept.set(k, v),
    removeItem: (k: string) => void kept.delete(k),
  },
  configurable: true,
  writable: true,
});

const FLAG = "tectora.settingsMigrated";
const mine = { pitch_deg: 33, eave_height: 4, overhang: 0.7 };
const view = (roof_defaults: object) => ({ settings: { locale: null, theme: "system", roof_defaults, follow_ai: true }, effective: {} });

/** A start of the app: the modules read the storage anew. */
async function start() {
  vi.resetModules();
  const m = await import("./settings.svelte");
  await m.loadSettings().catch(() => {});
  return m;
}

describe("values of an older Tectora carried over into the settings file (ERR-004)", () => {
  beforeEach(() => {
    kept.clear();
    kept.set("tectora.presets", JSON.stringify(mine));
    getSettings.mockReset().mockResolvedValue(view({ pitch_deg: 40, eave_height: 3, overhang: 0.5 }));
    updateSettings.mockReset();
  });

  it("are carried over once when the file takes them", async () => {
    updateSettings.mockResolvedValue(view(mine));
    const m = await start();
    expect(updateSettings).toHaveBeenCalledWith({ roof_defaults: mine });
    expect({ ...m.presets }).toEqual(mine);
    expect(kept.get(FLAG)).toBe("1");
    getSettings.mockResolvedValue(view(mine));
    await start();
    expect(updateSettings).toHaveBeenCalledTimes(1);
  });

  it("are not called carried over when the save ended with busy", async () => {
    updateSettings.mockRejectedValue("busy");
    await start();
    expect(updateSettings).toHaveBeenCalledTimes(1);
    expect(kept.get(FLAG)).toBeUndefined();
  });

  it("are the user's own at the next start, not the file's defaults", async () => {
    updateSettings.mockRejectedValueOnce("busy");
    const first = await start();
    expect({ ...first.presets }, "in use meanwhile").toEqual(mine);
    updateSettings.mockResolvedValue(view(mine));
    const next = await start();
    expect(updateSettings).toHaveBeenLastCalledWith({ roof_defaults: mine });
    expect(updateSettings).toHaveBeenCalledTimes(2);
    expect({ ...next.presets }).toEqual(mine);
    expect(kept.get(FLAG)).toBe("1");
  });

  // The settings took a pitch of 1 degree once; no later start could carry it over.
  for (const code of ["out_of_range", "invalid_value"]) {
    it(`end with a refusal of their values (${code}): the file's are used from then on (R2-2)`, async () => {
      const file = { pitch_deg: 40, eave_height: 3, overhang: 0.5 };
      kept.set("tectora.presets", JSON.stringify({ ...mine, pitch_deg: 1 }));
      updateSettings.mockRejectedValue(code);
      const first = await start();
      expect(updateSettings).toHaveBeenCalledTimes(1);
      expect({ ...first.presets }, "in use now").toEqual(file);
      expect(kept.get(FLAG)).toBe("1");
      const next = await start();
      expect(updateSettings, "not tried again").toHaveBeenCalledTimes(1);
      expect({ ...next.presets }).toEqual(file);
    });
  }
});
