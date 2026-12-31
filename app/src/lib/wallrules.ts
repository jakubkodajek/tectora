// The core's wall write rules as the app shows them (audit r25 design a):
// a write that would newly put a pitch break on a plain gable, a break or a
// half-hip below the eave, two breaks at one height or a break at or below
// the half-hip, or "Roof continues" on anything but a plain gable, is refused, by the core (`edit::wallrules`), for the bar's
// "apply to all", the merge with an outside save and every save. The rule
// is the core's; this file only reads its answer and words it. The same for
// what no edit may introduce because it cannot be a roof (`INP-007`, core
// `edit::buildable`): an outline that crosses itself or is too thin, a value
// out of its bounds.

import { t } from "./i18n.svelte";
import { isDefaultPartName } from "./partname";
import type { Project } from "./types";

/** What a write refused and the rule it would break (core `WallRefusal`, `BuildRefusal`). */
export interface WallRefusal {
  owner: "part" | "dormer" | "tower" | "manual_line" | "manual_face";
  index: number;
  /** The wall; null when the whole building, dormer, tower, hand-drawn line or face is refused. */
  edge: number | null;
  code: string;
}

/** The rule codes the core judges, with the key of their words in the app. */
const REASON = new Map<string, string>(
  ["break_on_gable", "break_below_eave", "break_duplicate", "half_hip_below_eave", "break_below_half_hip", "roof_continues_not_plain_gable"].map((c) => [c, `wall.rule.${c}`]),
);

/** What cannot be a roof (core `edit::buildable`), with the key of its words: its own rules, then the job's problems no edit may add. */
const BUILD = new Map<string, string>([
  ...["outline_too_thin", "walls_touch", "wall_past_opposite", "eave_range", "overhang_range", "height_range", "material_unknown", "priority_range", "direction_change"].map((c) => [c, `build.rule.${c}`] as const),
  ...["too_few_edges", "walls_cross", "zero_length_wall", "start_nan", "pitch_range", "eave_nan", "eave_negative", "overhang_negative", "overhang_nan", "direction_nan", "stacked_nan"].map((c) => [c, `prob.${c}`] as const),
]);

/** True for a rule code of the core's wall rules. */
export const isWallRule = (code: string) => REASON.has(code);

/** The core's names of what is refused: in its refusal text (`BuildRefusal::text`) and as the field `owner`. */
const OWNERS = new Map<unknown, WallRefusal["owner"]>([
  ["dormer", "dormer"],
  ["tower", "tower"],
  ["hand-drawn line", "manual_line"],
  ["manual_line", "manual_line"],
  ["hand-drawn face", "manual_face"],
  ["manual_face", "manual_face"],
]);
const OWNER = (s: unknown): WallRefusal["owner"] => OWNERS.get(s) ?? "part";

/** Reads `walls_cross: part 0, edge 2: …`, `outline_too_thin: part 1: …`, also inside a longer message. */
function parseBuildRefusal(text: string): WallRefusal | null {
  const m = /\b([a-z_]+): (part|dormer|tower|hand-drawn line|hand-drawn face) (\d+)(?:, edge (\d+))?:/.exec(text);
  if (!m || !BUILD.has(m[1])) return null;
  return { owner: OWNER(m[2]), index: Number(m[3]), edge: m[4] ? Number(m[4]) : null, code: m[1] };
}

/**
 * Reads the core's refusal text (`edge 0: break_below_eave: …`,
 * `part 1, edge 2: …`, `dormer 0, edge 1: …`, also inside a longer
 * message) or that of what cannot be a roof, or null for any other text.
 */
export function parseWallRefusal(text: string): WallRefusal | null {
  const m = /(?:(part|dormer) (\d+), )?edge (\d+): ([a-z_]+):/.exec(text);
  if (!m || !isWallRule(m[4])) return parseBuildRefusal(text);
  return { owner: m[1] === "dormer" ? "dormer" : "part", index: m[2] ? Number(m[2]) : 0, edge: Number(m[3]), code: m[4] };
}

/** An answer of the core's wall check (an object, the refusal text, or nothing) as a refusal or null. */
export function wallRefusalOf(answer: unknown): WallRefusal | null {
  if (answer == null) return null;
  if (typeof answer === "string") return parseWallRefusal(answer);
  if (answer instanceof Error) return parseWallRefusal(answer.message);
  const a = answer as Partial<WallRefusal> & { message?: unknown; detail?: unknown };
  if (typeof a.code === "string" && isWallRule(a.code) && Number.isInteger(a.edge)) {
    return { owner: a.owner === "dormer" ? "dormer" : "part", index: Number.isInteger(a.index) ? (a.index as number) : 0, edge: a.edge as number, code: a.code };
  }
  if (typeof a.code === "string" && BUILD.has(a.code) && Number.isInteger(a.index)) {
    return { owner: OWNER(a.owner), index: a.index as number, edge: Number.isInteger(a.edge) ? (a.edge as number) : null, code: a.code };
  }
  if (typeof a.detail === "string") return parseWallRefusal(a.detail);
  if (typeof a.message === "string") return parseWallRefusal(a.message);
  return null;
}

/** The rule alone, without the building ("the walls cross"), for a label on the drawing. */
export const wallRuleReason = (r: WallRefusal): string => t(REASON.get(r.code) ?? BUILD.get(r.code) ?? "wallrule.other");

/** "Building 1, wall 2: a pitch break lies below the eave", in the user's language. */
export function wallRuleText(r: WallRefusal, project: Pick<Project, "parts"> | null): string {
  let where = t(`prob.item.${r.owner}`, { n: r.index + 1 });
  if (r.owner === "part" && (project?.parts.length ?? 0) > 1) {
    const name = project?.parts[r.index]?.name;
    if (name && !isDefaultPartName(name)) where += ` „${name}“`;
  }
  if (r.edge !== null) where += `, ${t("prob.edge", { n: r.edge + 1 })}`;
  return `${where}: ${wallRuleReason(r)}`;
}
