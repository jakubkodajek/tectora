// Hunt 2026-12-31-whole-ui HOME-06: at the first start after an upgrade the
// values of the older Tectora were carried over into a damaged settings file,
// which wrote it anew and took its notice away.
import { beforeEach, expect, it, vi } from "vitest";

const getSettings = vi.fn();
const updateSettings = vi.fn();
vi.mock("./api", () => ({ api: { getSettings: () => getSettings(), updateSettings: (p: unknown) => updateSettings(p) } }));
vi.mock("./theme.svelte", () => ({ applyTheme: () => {} }));

const kept = new Map<string, string>();
Object.defineProperty(globalThis, "localStorage", {
  value: { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k) },
  configurable: true,
  writable: true,
});

const file = { pitch_deg: 40, eave_height: 3, overhang: 0.5 };
const mine = { pitch_deg: 33, eave_height: 4, overhang: 0.7 };
const view = (roof_defaults: object, effective: object = {}) => ({ settings: { locale: null, theme: "system", roof_defaults, follow_ai: true }, effective });

beforeEach(() => {
  kept.clear();
  kept.set("tectora.presets", JSON.stringify(mine));
  getSettings.mockReset().mockResolvedValue(view(file, { settings_error: "expected value at line 1" }));
  updateSettings.mockReset().mockResolvedValue(view(mine));
  vi.resetModules();
});

it("nothing is carried over into a damaged settings file at the start (HOME-06)", async () => {
  const m = await import("./settings.svelte");
  await m.loadSettings();
  expect(updateSettings).not.toHaveBeenCalled();
  expect({ ...m.presets }, "the older values stay in use").toEqual(mine);
  expect(kept.get("tectora.settingsMigrated")).toBeUndefined();
  expect(m.app.view?.effective.settings_error).toBeTruthy();
});

it("the user's own change writes the new file and takes the older values along", async () => {
  const m = await import("./settings.svelte");
  await m.loadSettings();
  await m.updateSettings({ theme: "dark" });
  expect(updateSettings.mock.calls.map(([p]) => p)).toEqual([{ theme: "dark" }, { roof_defaults: mine }]);
  expect(kept.get("tectora.settingsMigrated")).toBe("1");
});
