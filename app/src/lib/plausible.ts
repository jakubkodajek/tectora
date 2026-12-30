// Values a roofer typed that are allowed but unlikely: a lost decimal comma
// ("5" for 0,5 m of overhang) is taken without a word otherwise. The value
// stays; the field gets a small mark and the Results panel a line
// (review UX-009). Also a half-hip or pitch break at or above the roof's
// ridge, which the roof calculation leaves without effect (review UX-003).
// Input checks only: the ridge height comes from the core's result. The core
// computes the same (`tectora_core::notices`, which the MCP server reports as
// `input_notices`); `editparity.test.ts` checks both agree.

import { objectNoticeText } from "./badvalues";
import { num } from "./format";
import { roundTo } from "./rounding";
import { t } from "./i18n.svelte";
import { partLabel } from "./partname";
import type { CalcResult, EdgeDef, ManualLine, Project } from "./types";
import { isGable, isMarker } from "./types";

/** Above these a value is marked as unusual, m [no source: a few times what TERRAN's roofs have]. */
export const UNUSUAL = {
  /** Overhangs are well under 1,5 m; 3 m catches "5" typed for 0,5. */
  overhang: 3,
  /** Eave and building heights of family houses and halls stay under 30 m. */
  height: 30,
  /** A wall over 200 m is a lost comma in a length. */
  length: 200,
  /** Degrees (core `model::UNUSUAL_PITCH_DEG`): 35 typed as 85; the lower slope of a mansard stays under it. */
  pitch: 75,
} as const;

/** Degrees from which an eave without a break may be percent typed as degrees (core `model::STEEP_PITCH_DEG`). */
const STEEP_PITCH = 60;
/** Metres under which a building's shorter side is unusual (core `notices::UNUSUAL_SIDE`). */
const UNUSUAL_SIDE = 1;

export type UnusualField = "overhang" | "height" | "length" | "pitch";

/** Whether a typed value of `field` is unusually large (it is still stored). */
export function isUnusual(field: UnusualField, v: number | null | undefined): boolean {
  return typeof v === "number" && Number.isFinite(v) && v > UNUSUAL[field];
}

export interface UnusualValue {
  part: number;
  edge: number;
  field: UnusualField | "steep";
  value: number;
  /** The pitch break the pitch is of. */
  brk?: number;
}

/** A wall with this many pitch breaks is a curve drawn in short planes (a round roof), not typed pitches (core `CURVE_BREAKS`). */
const CURVE_BREAKS = 4;

/** Whether a pitch is of an unusually steep roof plane; 90° is an upright wall. */
export const steepPitch = (deg: number | null | undefined) => isUnusual("pitch", deg) && Math.abs(deg! - 90) > 0.001;

/** The steepest unusual plane of a wall: its pitch and the pitch break it is (core `notices::steep`). */
function steep(e: EdgeDef): { value: number; brk?: number } | null {
  const breaks = e.breaks ?? [];
  if (breaks.length >= CURVE_BREAKS) return null;
  const first = isGable(e) ? e.half_hip?.pitch_deg : e.pitch_deg;
  if (first === undefined) return null;
  // A half-hip of 90° does nothing: it is told, an upright wall is not.
  const steepFirst = isGable(e) ? isUnusual("pitch", first) : steepPitch(first);
  let found: { value: number; brk?: number } | null = steepFirst ? { value: first } : null;
  breaks.forEach((b, brk) => {
    if (steepPitch(b.pitch_deg) && (!found || b.pitch_deg > found.value)) found = { value: b.pitch_deg, brk };
  });
  return found;
}

/** Whether an eave without a break is so steep that its percent may have been typed as degrees (core `steep_pitch`). */
export const maybePercent = (e: EdgeDef) => !isGable(e) && !(e.breaks ?? []).length && e.pitch_deg >= STEEP_PITCH && e.pitch_deg <= UNUSUAL.pitch;

/** The core's notice kind of an unusual value. */
export const unusualKind = (u: Pick<UnusualValue, "field">) => (u.field === "steep" ? "steep_pitch" : `unusual_${u.field}`);

/** Every wall value of the job that is unusually large, in wall order. */
export function unusualValues(project: Pick<Project, "parts">): UnusualValue[] {
  const out: UnusualValue[] = [];
  project.parts.forEach((p, pi) => {
    const n = p.edges.length;
    p.edges.forEach((e, ei) => {
      // A direction change has a plane of its own: what it does not share with the wall after it is told.
      const next = p.edges[(ei + 1) % n];
      const news = (same: boolean) => !isMarker(e) || !same;
      if (isUnusual("overhang", e.overhang) && news(e.overhang === next.overhang)) out.push({ part: pi, edge: ei, field: "overhang", value: e.overhang });
      if (isUnusual("height", e.eave_height) && news(e.eave_height === next.eave_height)) out.push({ part: pi, edge: ei, field: "height", value: e.eave_height });
      if (!news(e.pitch_deg === next.pitch_deg)) return;
      const s = steep(e);
      if (s) out.push({ part: pi, edge: ei, field: "pitch", ...s });
      else if (maybePercent(e)) out.push({ part: pi, edge: ei, field: "steep", value: e.pitch_deg });
      const len = Math.hypot(next.start.x - e.start.x, next.start.y - e.start.y);
      if (isUnusual("length", len)) out.push({ part: pi, edge: ei, field: "length", value: len });
    });
  });
  return out;
}

/**
 * The buildings whose shorter side is under 1 m, or whose longer one is over
 * the wall limit though none of its walls is (core `notices::unusual_sizes`,
 * MCP `input_notices` kind `unusual_size`): metres typed as centimetres.
 */
export function unusualSizes(project: Pick<Project, "parts">): { part: number; value: number }[] {
  return project.parts.flatMap((p, part) => {
    const pts = p.edges.map((e) => e.start);
    const extent = (x: number, y: number) => {
      let [lo, hi] = [Infinity, -Infinity];
      for (const q of pts) {
        const v = q.x * x + q.y * y;
        lo = Math.min(lo, v);
        hi = Math.max(hi, v);
      }
      return hi - lo;
    };
    let [short, long, wall] = [Infinity, 0, false];
    pts.forEach((a, i) => {
      const b = pts[(i + 1) % pts.length];
      const len = Math.hypot(b.x - a.x, b.y - a.y);
      if (isUnusual("length", len)) wall = true;
      // A wall under 1 cm has no direction of its own (core `MIN_WALL_LENGTH`).
      if (!(len > 0.01)) return;
      const [x, y] = [(b.x - a.x) / len, (b.y - a.y) / len];
      const [u, v] = [extent(x, y), extent(-y, x)];
      if (Math.min(u, v) < short) [short, long] = [Math.min(u, v), Math.max(u, v)];
    });
    if (short < UNUSUAL_SIDE) return [{ part, value: short }];
    return isUnusual("length", long) && !wall ? [{ part, value: long }] : [];
  });
}

/** The length a hand-drawn line counts with: the one typed in, else its ends' 3D distance (core `ManualLine::length`). */
export function manualLineLength(l: ManualLine): number {
  if (typeof l.length === "number") return l.length;
  return Math.hypot(l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]);
}

/**
 * Every hand-drawn line whose length is unusually large (over the wall
 * limit, a lost decimal comma), in line order (core `notices::unusual_lines`,
 * MCP `input_notices` kind `unusual_line_length`).
 */
export function unusualLines(project: Pick<Project, "manual_lines">): { line: number; value: number }[] {
  return (project.manual_lines ?? []).flatMap((l, i) => {
    const v = manualLineLength(l);
    return isUnusual("length", v) ? [{ line: i, value: v }] : [];
  });
}

/**
 * The buildings stored with walls without length that say a direction, each
 * at the first of them (core `notices::stored_direction_changes`, MCP
 * `input_notices` kind `direction_change_stored`): no write makes one any more.
 */
export function storedDirectionChanges(project: Pick<Project, "parts">): { part: number; edge: number }[] {
  return project.parts.flatMap((p, part) => {
    const edge = p.edges.findIndex(isMarker);
    return edge < 0 ? [] : [{ part, edge }];
  });
}

/** The highest point of a part's calculated roof (its ridge), m; null without a roof. */
export function ridgeOf(result: CalcResult | null | undefined, part: number): number | null {
  const p = result?.parts[part];
  if (!p || p.geometry.error || !(p.geometry.faces?.length ?? 0)) return null;
  const h = p.quantities.ridge_height;
  return Number.isFinite(h) && h > 0 ? h : null;
}

/** Tolerance for "at the ridge", m (1 cm). */
const AT_RIDGE = 0.01;

/** Whether a height lies at or above the ridge, where a half-hip or break changes nothing. */
export function aboveRidge(height: number, ridge: number | null): boolean {
  return ridge !== null && Number.isFinite(height) && height >= ridge - AT_RIDGE;
}

/**
 * The height a new half-hip starts at: halfway between the wall's eave and
 * the ridge, so ticking the box changes the roof; without a ridge the old
 * default (2,5 m above the eave).
 */
export function halfHipDefault(edge: Pick<EdgeDef, "eave_height">, ridge: number | null): number {
  if (ridge !== null && ridge > edge.eave_height + 0.1) return roundTo((edge.eave_height + ridge) / 2, 2);
  return roundTo(edge.eave_height + 2.5, 2);
}

/**
 * The height a new pitch break starts at: 1,5 m above the highest one so
 * far, but below the ridge when that would lie at or above it.
 */
export function breakDefault(top: number, ridge: number | null): number {
  const h = top + 1.5;
  if (ridge !== null && ridge > top + 0.1 && h >= ridge - AT_RIDGE) return roundTo((top + ridge) / 2, 2);
  return roundTo(h, 2);
}

/** Whether a pitch break above `top` still fits under the ridge (`breakDefault` puts it at or over the ridge when not, UI-10). */
export const breakFits = (top: number, ridge: number | null) => ridge === null || ridge > top + 0.1;

/** Pitch of a new half-hip, degrees. */
export const HALF_HIP_PITCH = 50;

/** Pitch of a new pitch break: the pitch below it less 20°, within 5..85° (core `notices::break_default_pitch`). */
export const breakDefaultPitch = (below: number) => Math.max(5, Math.min(85, below - 20));

export interface RidgeIssue {
  part: number;
  edge: number;
  /** -1 for the half-hip, else the break's index. */
  brk: number;
  ridge: number;
}

/** Half-hips and pitch breaks at or above their roof's ridge, in wall order. */
export function aboveRidgeIssues(project: Pick<Project, "parts">, result: CalcResult | null | undefined): RidgeIssue[] {
  const out: RidgeIssue[] = [];
  project.parts.forEach((p, pi) => {
    const ridge = ridgeOf(result, pi);
    if (ridge === null) return;
    p.edges.forEach((e, ei) => {
      if (isMarker(e)) return;
      const gable = isGable(e);
      if (gable && e.half_hip && aboveRidge(e.half_hip.height, ridge)) out.push({ part: pi, edge: ei, brk: -1, ridge });
      if (!gable || e.half_hip) {
        (e.breaks ?? []).forEach((b, bi) => {
          if (aboveRidge(b.height, ridge)) out.push({ part: pi, edge: ei, brk: bi, ridge });
        });
      }
    });
  });
  return out;
}

/**
 * The Results lines for the values above, translated: one per unusual value
 * and per half-hip or break above the ridge, with the building's name when
 * the job has several.
 */
export function inputWarnings(project: Pick<Project, "parts" | "manual_lines"> | null | undefined, result: CalcResult | null | undefined): { part: string | null; text: string }[] {
  if (!project) return [];
  const many = project.parts.length > 1;
  const name = (pi: number) => (many ? partLabel(project.parts[pi]?.name ?? "", pi) : null);
  const out = unusualValues(project).map((u) => ({ part: name(u.part), text: t(`res.warn.${unusualKind(u)}`, { n: u.edge + 1, v: num(u.value) }) }));
  for (const u of unusualSizes(project)) out.push({ part: name(u.part), text: t("res.warn.unusual_size", { v: num(u.value) }) });
  // A hand-drawn line belongs to no building (core C5, toolbar check U9).
  for (const u of unusualLines(project)) out.push({ part: null, text: t("res.warn.unusual_line_length", { n: u.line + 1, v: num(u.value) }) });
  for (const u of storedDirectionChanges(project)) out.push({ part: name(u.part), text: t("res.warn.direction_change_stored", { n: u.edge + 1 }) });
  for (const r of aboveRidgeIssues(project, result)) {
    const text =
      r.brk < 0
        ? t("res.warn.half_hip_above_ridge", { n: r.edge + 1, v: num(r.ridge) })
        : t("res.warn.break_above_ridge", { n: r.edge + 1, k: r.brk + 1, v: num(r.ridge) });
    out.push({ part: name(r.part), text });
  }
  // What the core says of the objects on the roof (`INP-007`): each names its object.
  for (const n of result?.object_notices ?? []) {
    const text = objectNoticeText(n);
    if (text) out.push({ part: null, text });
  }
  return out;
}
