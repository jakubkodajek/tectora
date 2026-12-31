// What the Results panel says about a calculation besides its figures: the
// warnings of each part and the parts each roof is joined with. Both come
// from the core (`check/mod.rs`, the Modellverschnitt's own join); nothing here
// guesses from the plan.

import { towerNames, twoNames } from "./errors";
import { num } from "./format";
import { t } from "./i18n.svelte";
import { partLabel } from "./partname";
import type { CalcResult, CoveringShare, LineSums, Project, RoofWarning, RoofWindow } from "./types";
import { hasBuilding } from "./offer";
import { lineName } from "./linecodes";
import { materialName } from "./materials";

/** The translated sentence of one plausibility warning; `result` (or the job) names the towers, `project` the coverings. */
export function warningText(w: RoofWarning, result: { towers?: { label?: string }[] } | null = null, project: Project | null = null): string {
  switch (w.kind) {
    case "tower_base_below_roof":
    case "tower_eave_below_roof":
    case "unusual_tower_height":
    case "unusual_tower_size":
    case "tower_tier_on_point":
    case "tower_without_building":
      // The core's warnings for a tower roof sunk into the roof (UX-002) or its eave under it (r3 MATH-005), by the tower's name.
      return t(`res.warn.${w.kind}`, { name: (w.towers ?? []).map((i) => result?.towers?.[i]?.label || t("tower.n", { n: i + 1 })).join(", "), v: num(w.value) });
    case "tower_roof_blocked": {
      // Into another tower's shaft, by both names, or into a building beside it (INP-007).
      const name = (i: number | undefined) => result?.towers?.[i ?? 0]?.label || t("tower.n", { n: (i ?? 0) + 1 });
      const [a, b] = w.towers ?? [];
      return b === undefined
        ? t("res.warn.tower_roof_blocked", { name: name(a), v: num(w.value) })
        : t("res.warn.tower_roof_blocked_tower", { name: name(a), other: name(b), v: num(w.value) });
    }
    case "object_partly_off_roof": {
      const o = w.objects?.[0];
      const what = t(o?.kind === "window" ? "opening.window" : o?.kind === "chimney" ? "opening.chimney" : "opening.hole");
      return t("res.warn.object_partly_off_roof", { what, n: (o?.index ?? 0) + 1, v: num(w.value) });
    }
    case "window_past_face":
      // Past its face, or with `no_face` on none, its foot on the ridge or the top edge of the roof (GEO-005).
      return t(w.code === "no_face" ? "res.warn.window_no_face" : "res.warn.window_past_face", { n: (w.item ?? 0) + 1, v: num(w.value) });
    case "unusual_face_size":
      // Its area, or with `distance` how far it lies from every building.
      return t(w.code === "distance" ? "res.warn.unusual_face_far" : "res.warn.unusual_face_size", { n: (w.face ?? 0) + 1, v: num(w.value) });
    case "unusual_face_pitch":
      return t("res.warn.unusual_face_pitch", { n: (w.face ?? 0) + 1, v: num(w.value) });
    case "line_not_level":
      // From the roof down to an end at height 0, whatever its code (GEO-012).
      if (w.code === "on_ground") return t("res.warn.line_on_ground", { n: (w.line ?? 0) + 1, v: num(w.value) });
      return t("res.warn.line_not_level", { n: (w.line ?? 0) + 1, v: num(w.value) });
    case "line_below_ground":
    case "line_typed_length":
      return t(`res.warn.${w.kind}`, { n: (w.line ?? 0) + 1, v: num(w.value) });
    case "doubled_line":
      // A line drawn by hand is named (INP-007); else the lines of joined roofs.
      return w.line != null ? t("res.warn.doubled_line_manual", { n: w.line + 1, v: num(w.value) }) : t("res.warn.doubled_line", { v: num(w.value) });
    case "merged_materials": {
      const [a, b] = w.edges ?? [0, 0];
      if (w.code === "flat_roof") return t("res.warn.merged_materials_flat", { a: a + 1, b: b + 1 });
      return t("res.warn.merged_materials", { a: a + 1, b: b + 1 });
    }
    case "plane_over_wall": {
      const [a, b] = w.edges ?? [0, 0];
      return t("res.warn.plane_over_wall", { a: a + 1, b: b + 1, v: num(w.value) });
    }
    case "merged_planes": {
      const [a, b] = w.edges ?? [0, 0];
      return t("res.warn.merged_planes", { a: a + 1, b: b + 1, v: num(w.value * 100) });
    }
    case "dormer_off_roof":
    case "dormer_not_calculated":
    case "flat_roof_dormer":
      return t(`res.warn.${w.kind}`, { n: (w.dormer ?? 0) + 1 });
    case "window_off_roof":
    case "chimney_off_roof":
    case "opening_off_roof":
      return t(`res.warn.${w.kind}`, { n: (w.item ?? 0) + 1 });
    case "cut_exceeds_face":
      // The own core names the window and takes off only what lies on the face (GEO-005).
      return w.item != null
        ? t("res.warn.cut_exceeds_face_window", { n: w.item + 1, v: num(w.value) })
        : t("res.warn.cut_exceeds_face", { v: num(w.value) });
    case "manual_face_crosses":
      return t("res.warn.manual_face_crosses", { n: (w.face ?? 0) + 1 });
    case "manual_face_too_few_corners":
      return t("res.warn.manual_face_too_few_corners", { n: (w.face ?? 0) + 1, c: Math.round(w.value) });
    case "break_on_gable":
      // A break sits on one wall: one wall is named in the singular (audit r25 UX-2406).
      return (w.edges ?? []).length === 1
        ? t("res.warn.break_on_gable_one", { n: (w.edges ?? [0])[0] + 1 })
        : t("res.warn.break_on_gable", { walls: (w.edges ?? []).map((e) => e + 1).join(", ") });
    case "walls_near_line": {
      // The other wall of the pair may stand on another building, which names it itself.
      const [a, b] = w.edges ?? [0];
      const cm = w.value * 100;
      const v = num(cm);
      // Eaves near one height, not walls near one line (MODEL-017, MODEL-018).
      if (w.code === "eave_height") {
        const v = cm < 0.01 ? `<\u00a0${num(0.01)}` : num(cm); // a gap is never told as none
        return b === undefined
          ? t("res.warn.eaves_near_level_one", { n: a + 1, v })
          : t("res.warn.eaves_near_level", { a: a + 1, b: b + 1, v });
      }
      return b === undefined
        ? t("res.warn.walls_near_line_one", { n: a + 1, v })
        : t("res.warn.walls_near_line", { a: a + 1, b: b + 1, v });
    }
    case "overhang_left_out": {
      // The own core's notice (MODEL-024): a dormer's wall by its dormer, one wall in the singular.
      const walls = w.edges ?? [];
      if (w.dormer !== undefined && walls.length === 0) return t("res.warn.overhang_left_out_dormer", { n: w.dormer + 1, v: num(w.value) });
      return walls.length === 1
        ? t("res.warn.overhang_left_out_one", { n: walls[0] + 1, v: num(w.value) })
        : t("res.warn.overhang_left_out", { walls: walls.map((e) => e + 1).join(", "), v: num(w.value) });
    }
    case "layer_left_out": {
      // A roof missing over or under another one, not a bare overhang: the area is too small (MODEL-024).
      const walls = w.edges ?? [];
      if (w.dormer !== undefined && walls.length === 0) return t("res.warn.layer_left_out_dormer", { n: w.dormer + 1 });
      return walls.length === 1
        ? t("res.warn.layer_left_out_one", { n: walls[0] + 1 })
        : t("res.warn.layer_left_out", { walls: walls.map((e) => e + 1).join(", ") });
    }
    case "dormer_beside_building":
      return t("res.warn.dormer_beside_building", { n: (w.dormer ?? 0) + 1, v: num(w.value) });
    case "dormer_without_roof":
      return t("res.warn.dormer_without_roof", { n: (w.dormer ?? 0) + 1, v: num(w.value) });
    case "dormer_above_roof":
      // The own core names the dormer and builds it as it is (MODEL-020, review own-core-43 CODE-001);
      // the other text is for a roof without a dormer named.
      return w.dormer != null
        ? t("res.warn.dormer_above_roof_dormer", { n: w.dormer + 1, v: num(w.value) })
        : t("res.warn.dormer_above_roof", { v: num(w.value) });
    case "dormer_end_above_roof":
      return t("res.warn.dormer_end_above_roof", { n: (w.dormer ?? 0) + 1, v: num(w.value) });
    case "break_below_half_hip":
      return t(`res.warn.${w.kind}`, { walls: (w.edges ?? []).map((e) => e + 1).join(", ") });
    case "manual_faces_overlap":
      return t("res.warn.manual_faces_overlap", { a: (w.face ?? 0) + 1, b: (w.other_face ?? 0) + 1, v: num(w.value) });
    case "manual_face_over_roof":
      return t("res.warn.manual_face_over_roof", { n: (w.face ?? 0) + 1, v: num(w.value) });
    case "manual_without_building":
    case "manual_only":
      // A job of hand-drawn faces alone has no calculated roof (PROD-011).
      return t(`res.warn.${w.kind}`, { v: Math.round(w.value) });
    case "manual_line_material": {
      // Lines round a face of another covering (PROD-012): theirs, then the face's.
      const [a, b] = (w.materials ?? []).map((m) => materialName(project, m));
      const lines = w.lines ?? [];
      return t(lines.length === 1 ? "res.warn.manual_line_material_one" : "res.warn.manual_line_material", { lines: lines.map((l) => l + 1).join(", "), n: (w.face ?? 0) + 1, a: a ?? "", b: b ?? "" });
    }
    case "area_mismatch":
      return t("res.warn.area_mismatch", { v: num(w.value * 100) });
    case "far_from_origin":
      return t("res.warn.far_from_origin", { v: num(w.value / 1000) });
    case "line_length_negative":
      // A line code's total below zero (r22 MATH-2104): the code with its name.
      return t("res.warn.line_length_negative", { code: w.code ? `${w.code} ${lineName(w.code)}` : "", v: num(w.value) });
    case "objects_overlap":
      // The first two by name, as the refusal of an edit names them (INP-005).
      return w.objects?.length === 2
        ? t("res.warn.objects_overlap_named", { ...twoNames(w.objects[0], w.objects[1]), k: Math.round(w.value) })
        : t("res.warn.objects_overlap", { n: Math.round(w.value) });
    case "no_roof_area":
      // A tower's shaft took the roof: name it, not a chimney (ERR-005).
      if (w.towers?.length) return t("res.warn.no_roof_area_tower", { names: towerNames(w.towers, result) });
      return t("res.warn.no_roof_area", { v: num(w.value) });
    default:
      return t(`res.warn.${w.kind}`, { v: num(w.value) });
  }
}

/**
 * The core's notices: a hint about the input or what the calculation did
 * with it, not a sign that the roof is wrong (core
 * `WarningKind::is_notice`).
 */
const NOTICES = new Set<RoofWarning["kind"]>(["plane_over_wall", "merged_planes", "far_from_origin", "manual_face_over_roof", "overhang_left_out", "walls_near_line", "unusual_face_size", "unusual_face_pitch", "line_not_level", "line_below_ground", "line_typed_length", "unusual_tower_height", "unusual_tower_size", "tower_tier_on_point", "manual_only", "manual_line_material"]);

/**
 * Whether the calculation holds a warning that is not a notice: the Results tab is marked (UX-1401). Also the
 * warnings that belong to no building (a job of hand-drawn faces only, ERR-1901; audit 2026-11-24 UI-2002).
 */
export function hasRoofWarning(result: CalcResult | null): boolean {
  const warned = (ws: RoofWarning[] | undefined) => (ws ?? []).some((w) => !NOTICES.has(w.kind));
  return (result?.parts ?? []).some((p) => warned(p.geometry.warnings)) || warned(result?.warnings);
}

/** How many towers the core cut out of a roof (their shafts are deducted with the chimneys, MATH-005). */
export function towersOnRoof(result: CalcResult | null): number {
  return (result?.towers ?? []).filter((tw) => tw.result && tw.shaft?.on_roof).length;
}

/**
 * The core's warning that window, chimney or roof opening `index` lies on
 * no roof face (`check::off_roof`), or null. Nothing is guessed from the
 * plan here: the test is the core's (UX-1401).
 */
export function offRoofWarning(result: CalcResult | null, kind: "window" | "chimney" | "opening", index: number): RoofWarning | null {
  const want = `${kind}_off_roof`;
  for (const p of result?.parts ?? []) {
    const w = (p.geometry.warnings ?? []).find((w) => w.kind === want && w.item === index);
    if (w) return w;
  }
  return null;
}

/** Windows, chimneys, openings and dormers of a job, split by whether the calculation placed them on the roof. */
export interface ObjectCounts {
  /** The windows on the roof (their sizes are listed). */
  windows: RoofWindow[];
  chimneys: number;
  holes: number;
  dormers: number;
  /** Per kind, how many the core reported on no roof face. */
  off: { windows: number; chimneys: number; holes: number; dormers: number };
  /** Per kind, how many are left out for a problem of their own, e.g. an outline that crosses itself (MODEL-019). */
  leftOut: { windows: number; chimneys: number; holes: number };
  /** Dormers on the roof the calculation could not include, counted apart from `off` (audit r25 UX-2405). */
  uncalculated: number;
}

/**
 * What the Results panel lists as on the roof: every object of the job but
 * the ones the core counts as off the roof or left out (`result.objects`),
 * which are counted apart (audit 2026-11-23 UX-1503). Nothing is judged
 * here; only an index the job no longer has (an older result) is dropped.
 */
export function objectCounts(project: Project, result: CalcResult | null): ObjectCounts {
  const kind = (key: "dormers" | "chimneys" | "windows" | "roof_openings") => {
    const total = project[key]?.length ?? 0;
    const within = (list?: number[]) => (list ?? []).filter((i) => i >= 0 && i < total);
    const off = within(result?.objects?.[key]?.off_roof);
    const out = within(result?.objects?.[key]?.left_out);
    return { gone: new Set([...off, ...out]), on: total - off.length - out.length, off: off.length, out: out.length };
  };
  const [d, c, w, h] = [kind("dormers"), kind("chimneys"), kind("windows"), kind("roof_openings")];
  return {
    windows: (project.windows ?? []).filter((_, i) => !w.gone.has(i)),
    chimneys: c.on,
    holes: h.on,
    dormers: d.on,
    off: { windows: w.off, chimneys: c.off, holes: h.off, dormers: d.off },
    leftOut: { windows: w.out, chimneys: c.out, holes: h.out },
    uncalculated: d.out,
  };
}

/** One row of the Results area list: a part, or a face added by hand. */
export interface AreaRow {
  name: string;
  area: number;
  /** Index into `result.parts`, or -1 for a hand-drawn face or a tower. */
  part: number;
  manual: boolean;
  /** A tower's roof (the core's `towers`, already in the total). */
  tower?: boolean;
}

/**
 * The Results area list: every part's area, then every hand-drawn face's
 * (the core's `manual_faces`, which the total already includes), so the
 * rows add up to the total.
 */
export function areaRows(result: CalcResult | null): AreaRow[] {
  if (!result) return [];
  const parts = result.parts.map((p, i) => ({ name: partLabel(p.name, i), area: p.quantities.roof_area, part: i, manual: false }));
  const faces = (result.manual_faces ?? []).map((f, i) => ({
    name: f.label || t("manual.faceN", { n: i + 1 }),
    area: f.area,
    part: -1,
    manual: true,
  }));
  const towers = (result.towers ?? []).flatMap((tw, i) =>
    tw.result ? [{ name: tw.label || t("tower.n", { n: i + 1 }), area: tw.roof_area ?? 0, part: -1, manual: false, tower: true }] : [],
  );
  return [...parts, ...faces, ...towers];
}

/** One tier of a tower in Results. */
export interface TowerTierRow {
  n: number;
  /** A vertical tier (a lantern) counts as wall, not as roof. */
  wall: boolean;
  pitch_deg: number;
  area: number;
  material: number;
  /** A rectangle that is not square: the pitch and area of its sides along the depth (part of `area`). */
  depth?: { pitch_deg: number; area: number };
}

/** One tower in Results: what its roof, its lantern and its shaft take (core `report::tower_report`). */
export interface TowerRow {
  name: string;
  /** False for a tower with problems: no figures. */
  calculated: boolean;
  roof_area: number;
  wall_area: number;
  shaft_area: number;
  top_height: number;
  cap: number | null;
  on_ground: boolean;
  /** The building under the tower has no calculated roof: no cladding figure. */
  roof_failed: boolean;
  base_below_roof: boolean;
  tiers: TowerTierRow[];
}

/**
 * The Results tower list: per tower its roof area (already in the total and
 * in the area list), the vertical walls of its lanterns, the cladding of
 * its shaft above the roof and each tier.
 */
export function towerRows(result: CalcResult | null): TowerRow[] {
  return (result?.towers ?? []).map((tw, i) => {
    const r = tw.result;
    return {
      name: tw.label || t("tower.n", { n: i + 1 }),
      calculated: !!r,
      roof_area: tw.roof_area ?? 0,
      wall_area: tw.wall_area ?? 0,
      shaft_area: tw.shaft?.wall_area ?? 0,
      top_height: r?.top_height ?? 0,
      cap: r?.cap ? r.cap.area : null,
      // A building without a roof under it is not "beside the roofs" (ERR-005).
      on_ground: !!tw.shaft && !tw.shaft.on_roof && !tw.shaft.roof_failed,
      roof_failed: !!tw.shaft?.roof_failed,
      base_below_roof: !!tw.shaft?.base_below_roof,
      tiers: (r?.tiers ?? []).map((x) => ({
        n: x.index + 1,
        wall: x.kind === "wall",
        pitch_deg: x.pitch_deg,
        area: x.area,
        material: x.material,
        ...(x.depth_sides ? { depth: { pitch_deg: x.depth_sides.pitch_deg, area: x.depth_sides.area } } : {}),
      })),
    };
  });
}

/**
 * Whether Results lists the areas: with more than one row, and also for the
 * one face of a job without a building, whose area is otherwise
 * unexplained (audit 2026-11-24 UX-1904).
 */
export function areaListShown(rows: AreaRow[], facesOnly: boolean): boolean {
  return rows.length > 1 || (facesOnly && rows.length > 0);
}

/**
 * The calculation's plausibility warnings: each part's, named after the
 * part when there are several, and those that belong to no building (a
 * crossing hand-drawn face in a job without one, ERR-1901), unnamed.
 */
export function resultWarnings(result: CalcResult | null, project: Project | null = null): { part: string | null; text: string }[] {
  if (!result) return [];
  const parts = result.parts.flatMap((p, i) =>
    (p.geometry.warnings ?? []).map((w) => ({
      part: result.parts.length > 1 ? partLabel(p.name, i) : null,
      text: warningText(w, result, project),
    })),
  );
  return parts.concat((result.warnings ?? []).map((w) => ({ part: null, text: warningText(w, result, project) })));
}

/** Per part, the parts its roof is joined with, as the calculation joined them. */
export function joinedWith(result: CalcResult | null): number[][] {
  return (result?.parts ?? []).map((p) => p.geometry.joined_with ?? []);
}

/**
 * Whether the core refused the roof (a part's calculation ended in an
 * error): its figures are zeros, not a result, so they are shown as "—"
 * (review ERR-004). True when any part failed; see `roofState` for the
 * other parts.
 */
export function notCalculated(result: CalcResult | null): boolean {
  return !!result?.parts.some((p) => p.geometry.error);
}

/**
 * The parts without a roof, by index into `result.parts`: the core gave
 * none, or the part was left out of the calculation for its input (a
 * problem of the part; it then carries no error, only zeros; ERR-001).
 */
export function failedParts(result: CalcResult | null): number[] {
  const leftOut = new Set((result?.problems ?? []).filter((p) => p.item === "part").map((p) => p.index));
  return (result?.parts ?? []).flatMap((p, i) => (p.geometry.error || leftOut.has(i) ? [i] : []));
}

/**
 * "none": no part has a roof, the figures are zeros; "partial": some parts
 * have none and the totals are the other parts' (the core calculates them
 * without the failed ones, ERRU-003); "ok": every part has its roof.
 */
export function roofState(result: CalcResult | null): "none" | "partial" | "ok" {
  const failed = failedParts(result).length;
  if (!result || failed === 0) return "ok";
  return failed >= result.parts.length ? "none" : "partial";
}

/**
 * Whether there is no roof yet: no building and no hand-drawn face (an empty
 * job, or a footprint still being drawn). Its zeros are no figures (UX-011).
 */
export function emptyRoof(result: CalcResult | null): boolean {
  return !result || (result.parts.length === 0 && !(result.manual_faces?.length) && !(result.towers?.length));
}

/**
 * Why Results has no figures to show: "empty" for a job without a building
 * (UX-011), "calculating" while the first result for a job with buildings
 * is on its way, "failed" when the calculation of the whole job failed
 * (too complex, an internal error; UX-101), else null. Without the job
 * (`project` null) only the result decides, as `emptyRoof`.
 */
export function missingResult(
  project: (Pick<Project, "parts" | "manual_faces"> & Partial<Pick<Project, "towers">>) | null,
  result: CalcResult | null,
  failure: unknown,
): "empty" | "calculating" | "failed" | null {
  if (project ? !hasBuilding(project) : emptyRoof(result)) return "empty";
  if (result) return null;
  return failure ? "failed" : "calculating";
}

/** A roof of hand-drawn faces or towers only, no building: it has no ridge and no lines of its own (UX-302). */
export function isFacesOnly(project: (Pick<Project, "parts" | "manual_faces"> & Partial<Pick<Project, "towers">>) | null | undefined): boolean {
  return !!project && project.parts.length === 0 && ((project.manual_faces?.length ?? 0) > 0 || (project.towers?.length ?? 0) > 0);
}

/**
 * The line rows the results list: all of them for a building (a zero says
 * "no hips"), only the ones with a length for a roof of hand-drawn faces
 * only, where rows of 0,00 m would read as calculated lines (UX-302).
 */
export function lineRowsShown<T extends { value: number }>(rows: T[], facesOnly: boolean): T[] {
  return facesOnly ? rows.filter((r) => r.value >= 0.005) : rows;
}

/**
 * A Results row made of several line codes (O = OL + OR + OS, W = WV + WS +
 * WH): the sum of the core's per-code totals, each already rounded to the
 * centimetre as the CLI, MCP `calc`, the breakdown and the export list them,
 * so the row equals the sum of its parts (r23 MATH-2203). `raw` (the core's
 * unrounded sum) where the core gave no code of the row.
 */
export function groupTotal(subs: string[], length: (code: string) => number | undefined, raw: number): number {
  const parts = subs.map(length).filter((v): v is number => typeof v === "number" && Number.isFinite(v));
  if (!parts.length) return raw;
  return Math.round(parts.reduce((a, b) => a + b, 0) * 100) / 100;
}

/** Characters of a name the Results panel shows before it ends it with "…" (r23 HUNT-2203). */
export const SHOWN_NAME_CHARS = 80;

/**
 * A building, tower or material name as a Results row shows it: cut with
 * "…" past `SHOWN_NAME_CHARS` (the whole name in the row's title), instead
 * of wrapping it at every character, which with a long label from a file
 * made each layout slow (r23 HUNT-2203).
 */
export function shownName(name: string, max = SHOWN_NAME_CHARS): string {
  const chars = Array.from(name);
  return chars.length > max ? chars.slice(0, max - 1).join("") + "…" : name;
}

/**
 * The label of the chimney row: tower shafts are deducted as chimneys, and
 * a roof with shafts but no chimney names only the shafts, not
 * "Chimneys: 0 · tower shafts: 1" (UX-003 r1).
 */
export function chimneyRowLabel(chimneys: number, shafts: number): string {
  if (!shafts) return t("res.obj.chimneys", { n: chimneys });
  if (!chimneys) return t("res.obj.shafts", { k: shafts });
  return t("res.obj.chimneysShafts", { n: chimneys, k: shafts });
}

/** The codes of the Results line rows, in their order. */
export const LINE_ROW_CODES = ["T", "F", "G", "K", "O", "P", "c", "S", "W"] as const;

/** A Results row's length of one covering (core `covering_lines`): O and W are the core's grouped sums. */
export function coveringRowValue(lines: LineSums, code: string): number {
  const from: Record<string, number> = code === "O" || code === "W" ? lines.groups : lines.codes;
  return Object.hasOwn(from, code) ? from[code] : 0;
}

/** Each covering other than the tiles on a roof of both, with the rows that have a length (PROD-007). */
export function otherCoverings(result: CalcResult | null): { material: number; codes: { [code: string]: number }; rows: { code: string; value: number }[] }[] {
  return (result?.covering_lines?.other ?? [])
    .map((o) => ({
      material: o.material,
      codes: o.codes,
      rows: LINE_ROW_CODES.map((code) => ({ code, value: coveringRowValue(o, code) })).filter((r) => r.value >= 0.005),
    }))
    .filter((c) => c.rows.length > 0);
}

/**
 * The lengths by code the Results legend names its codes from (`linecodes`
 * `legend`): `codes` are the ones of the main rows, `others` the other
 * coverings'. Of a code that several coverings have, the longest: 0,00 m
 * under the tiles does not hide the metal's 5,00 m (PROD-007).
 */
export function legendLengths(codes: { [code: string]: number }, others: { codes: { [code: string]: number } }[]): { [code: string]: number } {
  const longest = new Map<string, number>();
  for (const covering of [codes, ...others.map((o) => o.codes)])
    for (const [code, v] of Object.entries(covering)) if (Math.abs(v) > Math.abs(longest.get(code) ?? 0) || !longest.has(code)) longest.set(code, v);
  return Object.fromEntries(longest);
}

/**
 * "Taška 32,73 m · Plech 7,15 m": each covering's part of a line code's
 * total in the Calculation tab, the figures of the Results' line rows
 * (core `breakdown::LineGroup::coverings`, PROD-007). Empty on a roof of
 * one covering.
 */
export function coveringSharesText(shares: CoveringShare[] | undefined, name: (material: number) => string, length: (m: number) => string): string {
  return (shares ?? []).map((s) => `${name(s.material)} ${length(s.total)}`).join(" · ");
}

/**
 * "Taška, Plech": the coverings whose rows count a line of the Calculation
 * tab, each with its length where the line is not wholly along it
 * ("Taška 4,00 m, Plech 8,00 m"); empty on a roof of one covering.
 */
export function coveringNames(shares: CoveringShare[] | undefined, line: number, name: (material: number) => string, length: (m: number) => string): string {
  const part = (s: CoveringShare) => Math.abs(s.total - line) >= 0.005;
  return (shares ?? []).map((s) => (part(s) ? `${name(s.material)} ${length(s.total)}` : name(s.material))).join(", ");
}
