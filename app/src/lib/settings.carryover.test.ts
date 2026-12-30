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
/** What is still to be carried over after a busy start. */
const CARRY = "tectora.settingsCarry";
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

// Each old value goes over by itself, against a settings file that keeps what
// it takes (`DATA-011`, review round 3 R3-1).
describe("each value of an older Tectora is carried over by itself (DATA-011)", () => {
  type Values = { locale: string | null; roof_defaults: typeof mine; follow_ai: boolean };
  const theirs = { pitch_deg: 40, eave_height: 3, overhang: 0.5 };
  let file: Values;
  /** The code the settings refuse a change with, or null where they take it. */
  let refuse: (patch: Partial<Values>) => string | null;

  const read = () => ({ settings: { ...structuredClone(file), theme: "system" }, effective: {} });
  const sent = () => updateSettings.mock.calls.map(([patch]) => patch);
  const old = (key: string) => JSON.parse(kept.get(key) ?? "null");
  /** The app's modules anew, the settings not read yet. */
  async function open() {
    vi.resetModules();
    const settings = await import("./settings.svelte");
    const { i18n } = await import("./i18n.svelte");
    const used = () => ({ locale: i18n.locale, roof_defaults: { ...settings.presets }, follow_ai: settings.prefs.followAi });
    return { ...settings, used };
  }

  beforeEach(() => {
    kept.clear();
    kept.set("tectora.locale", "sk");
    kept.set("tectora.presets", JSON.stringify(mine));
    kept.set("tectora.prefs", JSON.stringify({ followAi: false, layout: "3d" }));
    file = { locale: null, roof_defaults: theirs, follow_ai: true };
    refuse = () => null;
    getSettings.mockReset().mockImplementation(async () => read());
    updateSettings.mockReset().mockImplementation(async (patch: Partial<Values>) => {
      const code = refuse(patch);
      if (code) throw code;
      file = { ...file, ...patch, roof_defaults: { ...file.roof_defaults, ...patch.roof_defaults } };
      return read();
    });
  });

  const all: Values = { locale: "sk", roof_defaults: mine, follow_ai: false };
  for (const key of ["locale", "roof_defaults", "follow_ai"] as const)
    for (const code of ["out_of_range", "invalid_value"])
      it(`${key} refused with ${code} takes no other value with it`, async () => {
        const own = structuredClone(file);
        refuse = (patch) => (key in patch ? code : null);
        const m = await open();
        await m.loadSettings();
        expect(file).toEqual({ ...all, [key]: own[key] });
        expect(sent()).toHaveLength(3);
        expect(kept.get(FLAG)).toBe("1");
        // The file's own is used at once; without a language there the one in use stays.
        expect(m.used()).toEqual({ ...all, ...(key === "locale" ? {} : { [key]: own[key] }) });
        await (await open()).loadSettings();
        expect(sent(), "not tried again").toHaveLength(3);
      });

  for (const locale of [null, "en"])
    it(`a settings change that comes before the start takes no old value's place (language in the file: ${locale})`, async () => {
      const m = await open();
      // Another program changes the file; its event is there first.
      file = { locale, roof_defaults: { pitch_deg: 27, eave_height: 2, overhang: 0.3 }, follow_ai: true };
      m.applySettings(read() as never);
      const want = { ...all, locale: locale ?? "sk" };
      expect(m.used(), "in use after the event").toEqual(want);
      expect(kept.get(FLAG), "nothing is carried over yet").toBeUndefined();
      await m.loadSettings();
      expect(file).toEqual(want);
      expect(m.used()).toEqual(want);
      expect(sent().some((p) => "locale" in p), "only an old language is sent").toBe(locale === null);
      expect(kept.get(FLAG)).toBe("1");
    });

  /** The file is held by another Tectora once it took `n` changes more. */
  function busyAfter(n: number) {
    refuse = () => (n-- > 0 ? null : "busy");
  }

  it("busy stops the carry-over, and the next start carries the rest", async () => {
    busyAfter(1);
    const m = await open();
    await m.loadSettings();
    expect(sent(), "nothing after the busy one").toHaveLength(2);
    expect(m.used(), "all stay in use").toEqual(all);
    expect(file).not.toEqual(all);
    expect(kept.get(FLAG)).toBeUndefined();
    // Busy again, one further.
    busyAfter(1);
    await (await open()).loadSettings();
    expect(kept.get(FLAG)).toBeUndefined();
    refuse = () => null;
    const last = await open();
    await last.loadSettings();
    expect(file).toEqual(all);
    expect(last.used()).toEqual(all);
    expect(kept.get(FLAG)).toBe("1");
  });

  it("busy stops the carry-over, and the next change carries the rest but what it sets", async () => {
    busyAfter(0);
    const m = await open();
    await m.loadSettings();
    expect(sent()).toHaveLength(1);
    // The change goes through, what is left does not: still not carried over.
    busyAfter(1);
    await m.updateSettings({ theme: "dark" });
    expect(sent()).toHaveLength(3);
    expect(kept.get(FLAG)).toBeUndefined();
    expect(m.used()).toEqual(all);
    refuse = () => null;
    await m.updateSettings({ roof_defaults: { pitch_deg: 22 } });
    const want = { ...all, roof_defaults: { ...mine, pitch_deg: 22 } };
    expect(file).toMatchObject(want);
    expect(m.used()).toEqual(want);
    expect(kept.get(FLAG)).toBe("1");
  });

  it("a view state that says nothing about follow AI leaves the file's off", async () => {
    kept.set("tectora.prefs", JSON.stringify({ layout: "3d" }));
    file.follow_ai = false;
    const m = await open();
    await m.loadSettings();
    expect(sent().some((p) => "follow_ai" in p)).toBe(false);
    expect(file).toEqual({ ...all, follow_ai: false });
    expect(m.used().follow_ai).toBe(false);
    expect(old("tectora.prefs")).toMatchObject({ layout: "3d", followAi: false });
    expect(kept.get(FLAG)).toBe("1");
  });

  // What the app writes into the storage while it waits is not an old value.
  it("only what the older Tectora kept is carried over after busy, not the file's own values", async () => {
    kept.delete("tectora.presets");
    kept.set("tectora.prefs", JSON.stringify({ layout: "3d" }));
    file.follow_ai = false;
    busyAfter(0);
    await (await open()).loadSettings();
    // Meanwhile another program changes the other two.
    const now = { roof_defaults: { pitch_deg: 27, eave_height: 2, overhang: 0.3 }, follow_ai: true };
    file = { ...file, ...now };
    refuse = () => null;
    await (await open()).loadSettings();
    expect(file).toEqual({ locale: "sk", ...now });
  });

  // Two gaps the review of round 3 found (R4-4).
  it("a value already carried is not sent again, and another program's later change of it stays", async () => {
    refuse = (patch) => ("follow_ai" in patch ? "busy" : null);
    await (await open()).loadSettings();
    expect(file).toEqual({ ...all, follow_ai: true });
    const now = { locale: "en", roof_defaults: { pitch_deg: 25, eave_height: 5, overhang: 0.1 } };
    file = { ...file, ...now };
    refuse = () => null;
    updateSettings.mockClear();
    await (await open()).loadSettings();
    expect(sent()).toEqual([{ follow_ai: false }]);
    expect(file).toEqual({ ...now, follow_ai: false });
    expect(kept.get(FLAG)).toBe("1");
  });

  it("a default the user changed is no longer carried over, the other two are", async () => {
    busyAfter(0);
    const m = await open();
    await m.loadSettings();
    busyAfter(1);
    await m.setPreset("pitch_deg", 22);
    expect(old(CARRY)?.roof_defaults).toEqual({ eave_height: 4, overhang: 0.7 });
    // Another program changes it after the user did.
    file.roof_defaults = { ...file.roof_defaults, pitch_deg: 50 };
    refuse = () => null;
    const next = await open();
    await next.loadSettings();
    const want = { ...mine, pitch_deg: 50 };
    expect(file).toEqual({ ...all, roof_defaults: want });
    expect(next.used().roof_defaults).toEqual(want);
    expect(kept.has(CARRY)).toBe(false);
  });

  it("three defaults changed one by one leave none to carry over", async () => {
    busyAfter(0);
    const m = await open();
    await m.loadSettings();
    for (const [key, value] of [["pitch_deg", 22], ["eave_height", 2], ["overhang", 0.2]] as const) {
      busyAfter(1);
      await m.setPreset(key, value);
    }
    expect(old(CARRY)).toEqual({ locale: "sk", follow_ai: false });
    expect(file.roof_defaults).toEqual({ pitch_deg: 22, eave_height: 2, overhang: 0.2 });
  });
});
