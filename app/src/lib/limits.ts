// The bounds of the roof values a person types, one set for every place
// that takes them (New job form, draw bar presets, wall bar), so a typo such
// as 50 m of overhang is refused the same way everywhere (review UX-001).
// Plausibility bounds of the UI, narrower than what the core takes
// (`model::MAX_ABS_VALUE`); the core keeps its own checks.

import { formatNumber } from "./numeric.svelte";
import { numberLocale, t } from "./i18n.svelte";

export interface Bounds {
  min: number;
  max: number;
}

/** Pitch of an eave plane, degrees: the core calculates no roof under 2° (`model::MIN_PITCH_DEG`, UI-010); 90° is a gable. */
export const PITCH: Bounds = { min: 2, max: 89.9 };
/** Overhang, m. */
export const OVERHANG: Bounds = { min: 0, max: 20 };
/** Eave height of the presets and the New job form, m: the core takes no eave below 0 (`model/problems.rs`, settings `RoofDefaults::EAVE`, UI-003). */
export const EAVE_HEIGHT: Bounds = { min: 0, max: 1000 };
/** Default pitch for new roofs (draw bar presets), degrees: the settings' range (`RoofDefaults::PITCH`, UX-004). */
export const PRESET_PITCH: Bounds = { min: 2, max: 89 };
/** Building height, eave height, pitch-break and half-hip heights of a wall, m. */
export const WALL_HEIGHT: Bounds = { min: 0, max: 1000 };

/** Shortest side of a chimney, roof window or opening, m (core `model::MIN_OBJECT_SIDE`). */
export const OBJECT_SIDE = { min: 0.05 };
/** Narrowest dormer front, m (core `model::MIN_DORMER_WIDTH`). */
export const DORMER_WIDTH = { min: 0.1 };
/** A dormer's front and side overhang, m (core `model::MAX_DORMER_OVERHANG`). */
export const DORMER_OVERHANG: Bounds = { min: 0, max: 3 };
/** Largest side of a chimney, roof window, roof opening or dormer, m [no source: far beyond any real one, so a typo is said with a range a person can use]. */
export const OBJECT_SIZE_MAX = 100;

/** How far a tower's tier may reach out from the shaft, m (core `tower::MAX_REACH`), and the widest a tier may be, m. */
const TIER_REACH = 20;
const TIER_WIDTH = 200;

/** The widest a tier of a tower may end, m, measured as the shaft's width (core `Tower::reach`): cut, not rounded, to the centimetres of the field. */
export function tierWidthMax(tower: { shape?: string | null; width: number; depth?: number | null }): number {
  const longer = Math.max(tower.width, (tower.shape ?? "rectangle") === "rectangle" ? (tower.depth ?? tower.width) : tower.width);
  const widest = tower.width * (1 + (2 * TIER_REACH) / longer);
  return Number.isFinite(widest) ? Math.min(TIER_WIDTH, Math.floor(widest * 100 + 1e-6) / 100) : TIER_WIDTH;
}

/** Most characters of a covering's name (core `edit::MAX_LABEL_CHARS`): MCP refuses a longer one, reading the job cuts it (FIELD-05). */
export const COVERING_NAME_MAX = 200;
/** Longest label of a hand-drawn line or face, characters: the core cuts what is longer (`edit::clean_line`), MCP refuses it. */
export const LABEL_MAX = 200;

/** Copies one transform adds, as the core takes them (`edit::transform::MAX_COPIES`). */
export const COPIES: Bounds = { min: 0, max: 50 };
/** A mirror adds at most one copy (a second mirror image is the part itself). */
export const MIRROR_COPIES: Bounds = { min: 0, max: 1 };

/** The bounds of the transform dialog's "Number of copies" field for a mode (review UI-009). */
export function copiesBounds(mode: string): Bounds {
  return mode === "mirror" ? MIRROR_COPIES : COPIES;
}

/**
 * True when `v` lies in `b`; otherwise the field's refusal ("Allowed range
 * 0 to 20"), the same sentence `numeric` shows for its own bounds.
 */
export function within(v: number, b: Bounds): true | string {
  if (Number.isFinite(v) && v >= b.min && v <= b.max) return true;
  const f = (x: number) => formatNumber(x, numberLocale());
  return t("num.range", { min: f(b.min), max: f(b.max) });
}
