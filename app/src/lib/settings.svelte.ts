// Per-user settings. App-wide ones (folders, language, theme, roof presets,
// AI follow mode) live in the OS settings file shared with the MCP server
// (crates/tectora-core/src/settings.rs) and are cached in localStorage so the
// first paint is right; view state (layout, reviewed AI changes) stays local.

import { api } from "./api";
import { toAppError } from "./errors";
import { LOCALES, i18n, setLocale, systemLocale, type Locale } from "./i18n.svelte";
import { applyTheme } from "./theme.svelte";
import type { AppSettingsView, Presets } from "./types";

function read<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? { ...fallback, ...JSON.parse(raw) } : fallback;
  } catch {
    return fallback;
  }
}

function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Not persisted; the value still applies for this session.
  }
}

export const presets = $state<Presets>(read("tectora.presets", { pitch_deg: 40, eave_height: 3, overhang: 0.5 }));

export const prefs = $state(
  read("tectora.prefs", {
    followAi: true,
    layout: "split" as "split" | "plan" | "3d",
    libraryView: "list" as "list" | "grid",
    /** The wall bar's and the dormer bar's "More" row is open (UX-008). */
    wallMore: false,
    dormerMore: false,
    /** The chimney, window and opening bar's "More" row (position in plan, facts) is open. */
    objectMore: false,
    /** The editor toolbar keeps its button labels in narrow windows too. */
    toolLabels: false,
  }),
);

export function savePrefs() {
  write("tectora.prefs", $state.snapshot(prefs));
}

/**
 * Timestamp of the newest AI change the user accepted, per project, as an
 * older Tectora kept it here: read once to move it into the core's review
 * (Editor `migrateLocalReview`); nothing writes it any more (TEST-1404).
 */
const reviewed = $state<Record<string, number>>(read("tectora.reviewed", {}));

export function reviewedAt(id: string): number {
  // Own keys only: an id such as "constructor" must not read Object.prototype's member (ARCH-1301).
  return Object.hasOwn(reviewed, id) ? reviewed[id] : 0;
}

/** The app-wide settings as last read from / written to the settings file. */
export const app = $state<{ view: AppSettingsView | null }>({ view: null });

type Carried = Partial<Pick<AppSettingsView["settings"], "locale" | "follow_ai">> & { roof_defaults?: Partial<Presets> };

/** What is left to carry over, apart from the values in use: those become the file's own (DATA-011). */
const CARRY = "tectora.settingsCarry";

/**
 * What the browser storage holds of an older Tectora, null once it was carried
 * over. Read and set aside as this module loads: the app writes the values in
 * use over it from then on (CODE-005).
 */
function older(): Carried | null {
  try {
    if (localStorage.getItem("tectora.settingsMigrated") === "1") return null;
    const left = localStorage.getItem(CARRY);
    if (left) return JSON.parse(left) as Carried;
    const patch: Record<string, unknown> = {};
    if (localStorage.getItem("tectora.locale")) patch.locale = i18n.locale;
    if (localStorage.getItem("tectora.presets")) patch.roof_defaults = $state.snapshot(presets);
    // The view state without that value says nothing about it.
    if ("followAi" in read<object>("tectora.prefs", {})) patch.follow_ai = prefs.followAi;
    write(CARRY, patch);
    return patch as Carried;
  } catch {
    return null;
  }
}

/**
 * Values an older Tectora kept in the browser storage that the settings file
 * has not taken yet (another Tectora held it, `busy`): they stay in use over
 * the file's until a later change or start carries them over (ERR-004). Values
 * the settings refuse for good are given up: the file's apply then. A language
 * chosen in the file wins over the older one.
 */
let carry: Carried | null = older();
let carrying: Promise<AppSettingsView> | null = null;

/** Puts them into the file, whose settings are `view`; the settings then. */
function carryOver(view: AppSettingsView): Promise<AppSettingsView> {
  carrying ??= carryEach(view).finally(() => (carrying = null));
  return carrying;
}

/** Each value by itself: one the settings refuse takes no other with it. */
async function carryEach(view: AppSettingsView): Promise<AppSettingsView> {
  // Not into a damaged file: a change writes a new one, which is the user's
  // to decide in Settings (ERR-005, HOME-06). Their own change carries them.
  if (!carry || view.effective?.settings_error) return view;
  if (view.settings.locale) delete carry.locale;
  write(CARRY, carry);
  for (let key; (key = (Object.keys(carry) as (keyof Carried)[])[0]); ) {
    const value = carry[key];
    try {
      view = await api.updateSettings({ [key]: value });
    } catch (e) {
      const { code } = toAppError(e);
      // Held by another Tectora or not writable now: the next start tries again.
      if (code !== "out_of_range" && code !== "invalid_value") return view;
    }
    // Unless the user changed it meanwhile: then that is sent too.
    if (carry[key] === value) delete carry[key];
    write(CARRY, carry);
  }
  carry = null;
  try {
    localStorage.setItem("tectora.settingsMigrated", "1");
    localStorage.removeItem(CARRY);
  } catch {
    // Migrates again next time; harmless.
  }
  return view;
}

/** Applies settings from the file to the running UI. */
export function applySettings(read: AppSettingsView) {
  let view = read;
  if (carry && !read.effective?.settings_error) {
    const own = read.settings;
    const settings = { ...own, ...carry, roof_defaults: { ...own.roof_defaults, ...carry.roof_defaults } };
    if (own.locale) settings.locale = own.locale;
    view = { ...read, settings };
  }
  const had = app.view?.settings.locale;
  app.view = view;
  // A file that cannot be read changes nothing in use: its defaults are no
  // choice of the user's (ERR-401); Settings shows the state.
  if (view.effective?.settings_error) return;
  const s = view.settings;
  if (s.locale && s.locale !== i18n.locale && LOCALES.some((l) => l.id === s.locale)) setLocale(s.locale as Locale);
  // Back to the system language (a reverted AI change, UX-003).
  else if (!s.locale && had && systemLocale() !== i18n.locale) setLocale(systemLocale());
  applyTheme(s.theme);
  Object.assign(presets, s.roof_defaults);
  write("tectora.presets", $state.snapshot(presets));
  if (prefs.followAi !== s.follow_ai) {
    prefs.followAi = s.follow_ai;
    savePrefs();
  }
}

/**
 * Loads the settings file. The first time, values chosen before the
 * settings file existed (localStorage) are carried over into it.
 */
export async function loadSettings(): Promise<void> {
  applySettings(await carryOver(await api.getSettings()));
}

/** Saves a partial change; rejects with an error code (`settings.err.<code>`). */
export async function updateSettings(patch: Record<string, unknown>): Promise<AppSettingsView> {
  // An older value still on its way must not arrive after this one.
  await carrying;
  let view = await api.updateSettings(patch);
  if (carry) {
    // What the user chose now is not written over by the older value.
    const without = (old: object, now: object) => Object.fromEntries(Object.entries(old).filter(([k]) => !(k in now)));
    const { roof_defaults = {}, ...rest } = carry;
    carry = without(rest, patch);
    const roof = without(roof_defaults, (patch.roof_defaults as object | undefined) ?? {});
    if (Object.keys(roof).length) carry.roof_defaults = roof;
    write(CARRY, carry);
    view = await carryOver(view);
  }
  applySettings(view);
  return view;
}

/**
 * Changes one default for new roofs (the draw bar's presets): stored in
 * the settings file first, and in `presets` only once the file took it, so
 * a value the core refuses (a pitch under 2°, an eave below 0) never
 * reaches the next building (UI-003, UX-004). Rejects with the settings
 * error.
 */
export async function setPreset(key: keyof Presets, value: number): Promise<void> {
  await updateSettings({ roof_defaults: { [key]: value } });
}
