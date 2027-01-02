// Turns errors from the Rust commands (and anything else that throws) into
// a translated message for the user plus the original text for "Details".

import { badValueFromDetail, badValueReason, badValueText } from "./badvalues";
import { KNOWN_ERRORS } from "./bugreport";
import { parseWallRefusal, wallRuleText } from "./wallrules";
import { numberLocale, t } from "./i18n.svelte";
import { num } from "./format";
import { isDefaultPartName } from "./partname";
import type { CalcError, CoreItem, Problem, Project } from "./types";
import type { PartRemoval } from "./api";

/** An error as the Tauri commands return it (see app/src-tauri/src/error.rs). */
export interface AppError {
  code: string;
  id?: string;
  detail?: string;
  /** The jobs folder in use in place of the one `id` names (`projects_dir_unreachable`). */
  in_use?: string;
}

/** What a failed action did, for the message title. */
export type Action =
  | "load"
  | "save"
  | "list"
  | "create"
  | "delete"
  | "duplicate"
  | "import"
  | "revert"
  | "revertAll"
  | "undo"
  | "redo"
  | "restoreOffer"
  | "accept"
  | "check"
  | "calc"
  | "preview"
  | "files"
  | "folder"
  | "export"
  | "update"
  | "connect"
  | "restore"
  | "status"
  | "storeResult"
  | "settings"
  | "move"
  | "report"
  | "reportSave"
  | "reportShow"
  | "reportDiscard";

export interface Described {
  /** One sentence: what failed. */
  title: string;
  /** Why it failed and what to do, in the user's language. */
  message: string;
  /** The original (English) error text, shown under "Details". */
  detail?: string;
  code: string;
}

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && typeof (e as AppError).code === "string";
}

/** Normalizes anything thrown into an AppError. */
export function toAppError(e: unknown): AppError {
  if (isAppError(e)) return e;
  // The settings commands reject with a bare code ("not_writable"): keep it
  // as the code, not as the detail of an unknown error (ERRU-002).
  if (typeof e === "string" && (KNOWN.has(e) || SETTINGS_CODES.has(e))) return { code: e };
  const text = e instanceof Error ? e.message : typeof e === "string" ? e : JSON.stringify(e);
  // Tauri rejects arguments it cannot deserialize (an emptied number field
  // sends null) before our command runs.
  if (/^invalid args|invalid type: null|expected f64/i.test(text)) return { code: "invalid_input", detail: text };
  if (/not allowed|permission/i.test(text) && /plugin|command/i.test(text)) return { code: "not_allowed", detail: text };
  return { code: "unknown", detail: text || undefined };
}

const KNOWN = new Set([
  "invalid_id",
  "dormer_in_tower",
  "wall_rule",
  "not_buildable",
  "not_found",
  "unreadable",
  "newer_format",
  "library_changed",
  "permission_denied",
  "disk_full",
  "foreign_entry",
  "io",
  "nothing_to_revert",
  "revert_created",
  "no_such_change",
  "revert_conflict",
  "revert_stale",
  "review_stale",
  "revert_out_of_limits",
  "revert_out_of_limits_damaged",
  "revert_outside",
  "check_open",
  "fix_rounds_used",
  "check_file_limit",
  "file_job_in_trash",
  "file_not_linked",
  "no_such_finding",
  "no_such_reading",
  "check_none",
  "check_newer_format",
  "not_handed_over",
  "fix_round_limit",
  "unsure_limit",
  "busy",
  "busy_edits",
  "busy_open",
  "left_before_action",
  "save_conflict",
  "not_saved",
  "unknown_example",
  "open_failed",
  "out_of_range",
  "file_not_found",
  "invalid_input",
  "not_allowed",
  "watcher",
  "internal",
  "update_failed",
  "no_update",
  "ai_not_installed",
  "ai_config_invalid",
  "ai_config_io",
  "too_large",
  "not_a_file",
  "unsupported_type",
  "invalid_name",
  "not_attachable",
  "too_many",
  "too_complex",
  "not_calculated",
  "cut_exceeds_face",
  "no_building",
  "figures_too_large",
  "settings_unreadable",
  "inbox_not_allowed",
  "projects_dir_unreachable",
  "result_dropped",
  "labels_cut",
  "tower_over_object",
  "objects_overlap",
  "refused",
]);

/** Codes of the settings commands, with their messages under `settings.err.<code>`. */
const SETTINGS_CODES = new Set(["not_absolute", "not_a_folder", "not_writable", "folder_not_allowed", "invalid_value", "io", "settings_unreadable", "busy"]);

/** The core's detail says a file is not UTF-8 text (store/fsio.rs `read_text`), not that it is damaged. */
export function notUtf8(detail: string | null | undefined): boolean {
  return /not UTF-8 text/.test(detail ?? "");
}

/**
 * Why the core refuses a job's name (`edit::check_job_name`), or null when
 * `detail` is about something else: the refusal shares its code with
 * dimensions over 100 km (review ERR-001).
 */
function jobNameReason(detail: string | undefined): string | null {
  if (!detail?.startsWith("the job name ")) return null;
  const max = detail.match(/^the job name is too long \(at most (\d+) characters\)/)?.[1];
  if (max) return t("err.job_name_long", { max });
  if (detail.startsWith("the job name must not contain ")) return t("err.job_name_chars");
  return detail === "the job name must not be empty" ? t("err.invalid_input") : null;
}

/**
 * A roof window of a size the core refuses (`edit::check_new_window_sizes`),
 * with its bounds; null for another text. The refusal has no code of its own
 * and shares `out_of_range` with coordinates over 100 km (CUT-04).
 */
function windowSizeReason(detail: string | undefined): string | null {
  const m = detail?.match(/^roof window (\d+): width and height must be between ([\d.]+) and ([\d.]+) m$/);
  if (!m) return null;
  const f = (x: string) => new Intl.NumberFormat(numberLocale(), { useGrouping: false, maximumFractionDigits: 3 }).format(+x);
  return t("opening.err.windowSize", { o: t("prob.item.window", { n: +m[1] + 1 }), min: f(m[2]), max: f(m[3]) });
}

/** A translated description of an error from `action`. */
export function describeError(e: unknown, action?: Action): Described {
  const err = toAppError(e);
  const code = KNOWN.has(err.code) ? err.code : "unknown";
  // A settings code says what is wrong with the folder or value (ERRU-002).
  const settings = SETTINGS_CODES.has(err.code) && (action === "settings" || !KNOWN.has(err.code));
  // An export refused for the job's own size, not for its files (bundle.rs, ARCH-205).
  const jobTooLarge = code === "too_large" && /the job is too large to hand over/.test(err.detail ?? "");
  // A save that would make a job file no reader opens (store/save.rs `write_known`), not an attached file.
  const jobFileTooLarge = code === "too_large" && /the job file would be larger than/.test(err.detail ?? "");
  // Refused for its unknown keys (model/limits.rs `check_counts`: their size or depth), not for its buildings or walls.
  const unknownKeys = code === "too_many" && /unknown keys/.test(err.detail ?? "");
  // The edit of a save that failed is only in the editor: no "your data is safe" (PROD-004).
  const saveInside = action === "save" && (code === "internal" || code === "unknown");
  // A job file in another encoding is intact text, not a damaged file (store/fsio.rs `read_text`).
  const notText = code === "unreadable" && notUtf8(err.detail);
  // A report's own codes have their own texts (the queue, its size limit).
  const reportText = (action === "report" || action === "reportSave" || action === "reportDiscard") && KNOWN_ERRORS.includes(err.code);
  const title = t(action === "report" ? "err.ctx.report" : action === "reportDiscard" ? "err.ctx.reportDiscard" : action === "reportSave" ? "err.ctx.reportSave" : action === "reportShow" ? "err.ctx.reportShow" : action ? `err.action.${action}` : "err.title");
  // Over the towers' limits (a tower duplicated, `edit::towers::check_tower_counts`): that limit, not "too many objects".
  const towerLimit = code === "too_many" ? err.detail?.match(/\((tower_limit|tower_tiers_limit)\)\s*$/)?.[1] : undefined;
  if (towerLimit) {
    const text = t(`prob.${towerLimit}`);
    return { code: err.code, title, message: text.charAt(0).toLocaleUpperCase() + text.slice(1) + ".", detail: err.detail };
  }
  // A save that would put a window, chimney or opening off the roof (core edit::onroof);
  // a dormer into a tower's shaft and a tower over an object by name (r23 ARCH-2201, UX-2201).
  const offRoof = code === "out_of_range" && /^object_off_roof/.test(err.detail ?? "");
  const named = (code === "out_of_range" || err.code === "tower_over_object" || err.code === "objects_overlap") ? offRoofFromDetail(err.detail) : null;
  if (named && (named.over || named.by_tower || named.kind === "dormer")) {
    return { code: err.code, title, message: offRoofReason(named), detail: err.detail };
  }
  const windowSize = code === "out_of_range" ? windowSizeReason(err.detail) : null;
  if (windowSize) return { code: err.code, title, message: windowSize, detail: err.detail };
  const jobName = code === "out_of_range" ? jobNameReason(err.detail) : null;
  if (jobName) return { code: err.code, title, message: jobName, detail: err.detail };
  // An object with a value no roof has (`edit::values`), also on a revert.
  const bad = badValueFromDetail(err.detail);
  if (bad) return { code: err.code, title, message: badValueReason(bad), detail: err.detail };
  // An outline or value that cannot be a roof (core `edit::buildable`): which building and why.
  const build = err.code === "not_buildable" ? parseWallRefusal(err.detail ?? "") : null;
  if (build) return { code: err.code, title, message: `${wallRuleText(build, null)}.`, detail: err.detail };
  // A tower or a flat roof's dormer no roof has (core `edit::special`): which and why.
  const special = err.code === "not_buildable" ? specialReason(err.detail ?? "") : null;
  if (special) return { code: err.code, title, message: special, detail: err.detail };
  // A dormer in a tower's shaft is no window, chimney or opening (review 2026-11-30 ERR-001).
  const dormerShaft = offRoof && /^object_off_roof: dormer \d+ would run/.test(err.detail ?? "");
  return {
    code: err.code,
    title,
    message: settings ? t(`settings.err.${err.code}`) : reportText ? t(`report.err.${err.code}`) : jobTooLarge ? t("err.job_too_large") : jobFileTooLarge ? t("err.job_file_too_large") : unknownKeys ? t("err.unknown_keys") : notText ? t("err.unreadable_text") : dormerShaft ? t("err.dormer_in_tower") : offRoof ? t("err.object_off_roof") : saveInside ? t("err.save_internal") : t(`err.${code}`, { id: err.id ?? "", in_use: err.in_use ?? "" }),
    detail: err.detail,
  };
}

/**
 * Why the library cannot read one of its files (store/summary.rs `scan`), in the
 * user's language: the same text the editor gives when it opens that file
 * (a job refused for its unknown keys, a file in another encoding, ...),
 * not the operating system's refusal (ARCH-1303). A code this file does
 * not know is an input / output error.
 */
export function describeBroken(b: { id: string; code: string; detail?: string | null }): string {
  if (!KNOWN.has(b.code)) return t("err.io");
  return describeError({ code: b.code, id: b.id, detail: b.detail ?? undefined }).message;
}

/** Towers by their names, else their numbers ("Věž 1, Lucerna"). */
export function towerNames(towers: number[], project?: { towers?: { label?: string }[] } | null): string {
  return towers.map((i) => project?.towers?.[i]?.label || t("tower.n", { n: i + 1 })).join(", ");
}

/** The building's dormers, chimneys, windows or openings go with it (toolbar check C2 / U8). */
export function removesObjects(r: PartRemoval): boolean {
  return r.dormers.length + r.chimneys.length + r.windows.length + r.roof_openings.length > 0;
}

/**
 * The "Delete building" question for building `name` and what goes with
 * it: counts as "Label: n" (no plural forms to get wrong) and the towers
 * by name, as the towers-only question names them.
 */
export function deletePartQuestion(name: string, r: PartRemoval, project?: Pick<Project, "towers"> | null): string {
  if (!removesObjects(r)) return r.towers.length ? t("editor.confirmDeletePartTowers", { name, towers: towerNames(r.towers, project) }) : t("editor.confirmDeletePart", { name });
  return t("editor.confirmDeletePartObjects", { name, what: removalText(r, project) });
}

/** What a removal takes along, as "Label: n", the towers by name. */
function removalText(r: PartRemoval, project?: Pick<Project, "towers"> | null): string {
  return [
    r.dormers.length ? t("res.obj.dormers", { n: r.dormers.length }) : "",
    r.windows.length ? t("res.obj.windows", { n: r.windows.length }) : "",
    r.chimneys.length ? t("res.obj.chimneys", { n: r.chimneys.length }) : "",
    r.roof_openings.length ? t("res.obj.holes", { n: r.roof_openings.length }) : "",
    r.towers.length ? towerNames(r.towers, project) : "",
  ]
    .filter(Boolean)
    .join(", ");
}

/** The question before dormer `index` (from 0) is deleted, with the objects on its own roof that go with it (`INP-005`). */
export function deleteDormerQuestion(index: number, r: PartRemoval): string {
  return removesObjects(r) ? t("dormer.confirmDeleteObjects", { n: index + 1, what: removalText(r) }) : t("dormer.confirmDelete", { n: index + 1 });
}

/**
 * The roof calculation's error in the user's language. With several
 * buildings, the title names the ones without a roof and the hint says the
 * others are calculated and the export waits. Where the core names two
 * walls with parallel planes, the hint adds them.
 */
export function describeCalcError(
  e: CalcError,
  project?: Project,
): { title: string; hint: string; code: string; show: { part: number; edge: number } | null } {
  // A tower's shaft reaches the core as a chimney: when the core names the
  // towers to blame, say so instead of sending the user to a chimney (ERR-005).
  const shafts = e.kind === "non_convex_opening" ? (e.towers ?? []) : [];
  // Any other kind the core blames on towers' shafts (`calc::blame_by_result`)
  // names them too, as MCP's `calc_error` does (audit r3 errors To check 2).
  const blamed = e.kind !== "non_convex_opening" ? (e.towers ?? []) : [];
  // Why the own core gives a building no roof has its own text (`DEP-006`).
  const kind = e.kind === "not_covered" && e.reason ? `not_covered.${e.reason}` : e.kind;
  const code = e.reason ? `${e.kind}: ${e.reason}` : e.kind;
  const title = shafts.length
    ? t("calc.err.tower_shaft", { names: towerNames(shafts, project) })
    : blamed.length
      ? `${t(`calc.err.${kind}`)} (${t("calc.err.towersBlamed", { names: towerNames(blamed, project) })})`
      : t(`calc.err.${kind}`);
  // The kind's own hint always; the parallel walls the core names for this
  // error come on top of it, never instead of it.
  const [a, b] = e.kind === "not_covered" ? [] : (e.edges ?? []);
  const own = shafts.length
    ? t("calc.hint.tower_shaft")
    : blamed.length
      ? `${t(`calc.hint.${kind}`)} ${t("calc.hint.towersBlamed")}`
      : t(`calc.hint.${kind}`);
  const parts = e.parts ?? [];
  // The own core's walls at fault are those of the building the error is
  // on, the first of `parts`; with several buildings named they would be
  // read as all of theirs.
  const fault = e.kind === "not_covered" ? (e.edges ?? []) : [];
  const hint = a !== undefined && b !== undefined
    ? `${own} ${t("calc.hint.parallel", { a: a + 1, b: b + 1 })}`
    : fault.length && parts.length < 2
      ? `${own} ${t("calc.hint.walls", { walls: fault.map((i) => i + 1).join(", ") })}`
      : own;
  // "Show": the first wall at fault, else wall 1, of the first building that
  // fails on its own.
  const show = (parts.length || fault.length) && project?.parts[parts[0] ?? 0]
    ? { part: parts[0] ?? 0, edge: fault[0] ?? 0 }
    : null;
  if (!project || project.parts.length < 2 || parts.length === 0) return { title, hint, code, show };
  const names = parts.map((i) => {
    const name = project.parts[i]?.name;
    const where = t("prob.item.part", { n: i + 1 });
    return name && !isDefaultPartName(name) ? `${where} „${name}“` : where;
  });
  return { title: `${names.join(", ")} – ${title}`, hint: `${hint} ${t("calc.hint.othersWait")}`, code, show };
}

/** One input problem, e.g. "Part 2 „Garage“, wall 3: pitch must be between 2° and 178°". */
export function describeProblem(p: Problem, project: Project): string {
  const n = p.index + 1;
  let where = t(`prob.item.${p.item}`, { n });
  if (p.item === "part" && project.parts.length > 1) {
    const name = project.parts[p.index]?.name;
    // A core default name ("Main") would only repeat "Budova 1".
    if (name && !isDefaultPartName(name)) where += ` „${name}“`;
  }
  if (p.edge !== undefined) where += `, ${t("prob.edge", { n: p.edge + 1 })}`;
  return `${where}: ${t(`prob.${p.code}`)}`;
}

/** What the user tried when the core refused a value (the toast's title). */
export type RefusedAction = "height" | "place" | "face" | "helper" | "transform" | "tower" | "arc";

const REFUSED_TITLE: Record<RefusedAction, string> = {
  height: "refuse.title.height",
  place: "place.refusedTitle",
  face: "refuse.title.face",
  helper: "refuse.title.helper",
  transform: "refuse.title.transform",
  tower: "refuse.title.tower",
  arc: "refuse.title.arc",
};

/**
 * The core's reason for refusing an edit (`code: "refused"`, its English
 * text in `detail`) in the user's language. The core says why in one of a
 * few sentences (`edit/height.rs`, `edit/position.rs`, `edit::face_to_part`);
 * anything else gets a general reason, the original stays under "Details".
 */
export function refusalReason(detail: string | undefined, project?: Pick<Project, "towers"> | null): string {
  const d = detail ?? "";
  // A tower's problem ends with its code (`edit::towers::set_tower`, `tower_preview`);
  // read before "below the ground", which an overhang's eave also says.
  const tower = d.match(/\((tower_[a-z_]+)\)\s*$/);
  if (tower && TOWER_CODES.has(tower[1])) {
    const why = towerProblemText(tower[1], d);
    // The building's height would spoil a tower on it (core `edit::height`, audit r3 UX-001).
    const spoiled = d.match(/would leave tower index (\d+) wrong/);
    if (spoiled) return t("refuse.heightTower", { name: towerNames([+spoiled[1]], project), why });
    return why;
  }
  const item = belowGroundReason(d);
  if (item) return item;
  if (/below the ground/.test(d)) return t("refuse.belowGround");
  if (/leave its roof face/.test(d)) return t("place.refused");
  if (/stands on no roof face/.test(d)) return t("refuse.noFace");
  if (/the helper gives values a wall does not take/.test(d)) return t("refuse.helperRange");
  const arc = arcReason(d);
  if (arc) return arc;
  const shift = d.match(/\((shift_[a-z_]+)\)\s*$/)?.[1];
  if (shift && SHIFT_KEYS.has(shift)) return t(SHIFT_KEYS.get(shift)!);
  const range = d.match(/out of range \((-?[\d.]+) to (-?[\d.]+) m/);
  if (range) {
    const f = (x: string) => new Intl.NumberFormat(numberLocale(), { useGrouping: false, maximumFractionDigits: 3 }).format(+x);
    return t("num.range", { min: f(range[1]), max: f(range[2]) });
  }
  return t("refuse.other");
}

/** A refusal as a dialog shows it: the reason, and the core's code and text under it when no reason of ours matched. */
export interface DialogRefusal {
  text: string;
  /** `code: detail` of the core, for a reason we have no text for (else null). */
  detail: string | null;
}

/**
 * A dialog's view of a failed core call: for a refusal (`code: "refused"`)
 * the reason in the user's language, with the core's code and detail when
 * the reason is the general one, so the user has something to report
 * (audit ERR-004). Null for any other error: that goes to `notifyError`.
 */
export function dialogRefusal(e: unknown): DialogRefusal | null {
  const err = toAppError(e);
  if (err.code !== "refused") return null;
  const text = refusalReason(err.detail);
  // A tower's reason is a fragment written to follow "Věž 1:"; in a dialog it starts the sentence.
  return { text: text.charAt(0).toLocaleUpperCase() + text.slice(1), detail: text === t("refuse.other") ? `${err.code}: ${err.detail ?? ""}` : null };
}

/**
 * The Edit building dialog's view of a failed move, turn or copy: a refusal
 * as `dialogRefusal`; also the save's own object rule, which the core's
 * `transform_part` answers with (`tower_over_object`, `out_of_range` with an
 * `object_off_roof` detail; audit r24 ERR-2301): a tower carried over
 * another building's object, or an object carried into a shaft, named beside
 * OK with the core's code under it. Null for a failure of the core.
 */
export function transformRefusal(e: unknown): DialogRefusal | null {
  const r = dialogRefusal(e);
  if (r) return r;
  const err = toAppError(e);
  // A mirror on a job too complex to calculate: the windows' faces are not known (core `transform_part`).
  if (err.code === "too_complex") return { text: t("xf.tooComplex"), detail: err.code };
  const objects = err.code === "not_buildable" || err.code === "tower_over_object" || err.code === "objects_overlap" || (err.code === "out_of_range" && /^(object_off_roof|tower_over_object|objects_overlap|objects_too_complex)/.test(err.detail ?? ""));
  if (!objects) return null;
  return { text: describeError(err).message, detail: err.code };
}

/**
 * A tower dialog's view of a failed core call (the preset buttons and OK):
 * a refusal as `dialogRefusal`; also a tower problem the core answers with
 * another code (`tower_preset` answers `out_of_range` with a `(tower_…)`
 * code, review ERR-004), and a job over its counts (`too_many`: the tiers of
 * all towers, ARCH-002) with the core's text under it, so the reason stays
 * beside OK and is not a "could not calculate the roof" toast. Null for a
 * failure of the core.
 */
export function towerRefusal(e: unknown): DialogRefusal | null {
  const r = dialogRefusal(e);
  if (r) return r;
  const err = toAppError(e);
  // Over a chimney, window, opening or dormer of the job (r23 UX-2201): named beside OK.
  const over = err.code === "tower_over_object" || err.code === "objects_overlap" ? offRoofFromDetail(err.detail) : null;
  const unknown = err.code === "out_of_range" ? offRoofFromDetail(err.detail) : null;
  if (over ?? unknown?.too_complex) return { text: offRoofReason((over ?? unknown)!), detail: null };
  if ((err.code === "out_of_range" || err.code === "too_many") && /\((tower_[a-z_]+)\)\s*$/.test(err.detail ?? "")) return dialogRefusal({ ...err, code: "refused" });
  if (err.code === "too_many") return { text: describeError(err).message, detail: `${err.code}: ${err.detail ?? ""}` };
  return null;
}

/**
 * A tower problem's text by its code; `tower_bulge` with the tier and the
 * largest curve, `tower_overhang` with the condition that failed (the core
 * appends it after a colon, `Tower::overhang_reason`).
 */
function towerProblemText(code: string, d: string): string {
  const f = (x: string, digits = 3) => new Intl.NumberFormat(numberLocale(), { useGrouping: false, maximumFractionDigits: digits }).format(+x);
  // A curve too large names its tier and the largest curve it takes (core `Tower::problems`).
  const most = code === "tower_bulge" ? d.match(/tier (\d+) takes a curve of at most ([\d.]+) m/) : null;
  if (most) return t("prob.tower_bulgeMax", { n: most[1], max: f(most[2]) });
  if (code === "tower_overhang") {
    const why = overhangWhy(d);
    if (why) return `${t("prob.tower_overhang")}: ${why}`;
  }
  // Wider than its shaft allows (core `edit::special`), not a value out of the fields' range.
  if (code === "tower_tier_size" && /out from the shaft/.test(d)) return t("prob.tower_tier_reach");
  return t(`prob.${code}`);
}

/**
 * What a write was refused for because no flat roof or tower has it (core
 * `edit::special`, `INP-007`), in the user's language; null for another text.
 */
function specialReason(detail: string): string | null {
  const m = detail.match(/\b(tower_tier_size|flat_roof_dormer): (?:tower|dormer) (\d+):/);
  if (!m) return null;
  if (m[1] === "flat_roof_dormer") return t("refuse.flatDormer");
  return `${t("tower.n", { n: +m[2] + 1 })}: ${towerProblemText(m[1], detail)}.`;
}

/** The object a lower building would put under the ground (core `edit::height`), by name; null for another text. */
function belowGroundReason(detail: string): string | null {
  const m = detail.match(/would put (dormer|chimney|line) index (\d+) at (-?[\d.]+) m/);
  if (!m) return null;
  const n = +m[2] + 1;
  const what = m[1] === "dormer" ? t("dormer.n", { n }) : m[1] === "line" ? t("ck.obj.manualLine", { n }) : `${t("opening.chimney")} ${n}`;
  return t("refuse.belowGroundItem", { what, z: num(+m[3]) });
}

/** Which condition of an overhang failed, in the user's language; null when the core did not say. */
function overhangWhy(d: string): string | null {
  const f = (x: string, digits: number) => new Intl.NumberFormat(numberLocale(), { useGrouping: false, maximumFractionDigits: digits }).format(+x);
  let m = d.match(/the first tier starts at (-?[\d.]+)° at the shaft, steeper than ([\d.]+)°/);
  if (m) return t("prob.tower_overhangWhy.steep", { deg: f(m[1], 1), max: f(m[2], 1) });
  m = d.match(/the eave would be at (-?[\d.]+) m, below the ground/);
  if (m) return t("prob.tower_overhangWhy.ground", { z: f(m[1], 3).replace("-", "−") });
  if (/the first tier does not slope down outward at the shaft/.test(d)) return t("prob.tower_overhangWhy.slope");
  if (/the shaft has no outline/.test(d)) return t("prob.tower_overhangWhy.outline");
  m = d.match(/: it is (-?[\d.]+) m/);
  if (m) return t("prob.tower_overhangWhy.range", { v: f(m[1], 3).replace("-", "−") });
  return null;
}

const TOWER_CODES = new Set(["tower_limit", "tower_missing", "tower_not_calculated", "tower_nan", "tower_size", "tower_sides", "tower_corner_radius", "tower_base", "tower_no_tiers", "tower_tiers", "tower_tier_size", "tower_flat_bulge", "tower_bulge", "tower_overhang", "tower_tiers_limit", "tower_label", "tower_tier_pitch"]);

/** The text of each arc refusal code of the core (`edit::arcs::ARC_CODES`). */
const ARC_KEYS = new Map<string, string>([
  ["arc_no_wall", "arc.err.noWall"],
  ["arc_no_corner", "arc.err.noCorner"],
  ["arc_no_part", "arc.err.noPart"],
  ["arc_segments", "arc.err.segments"],
  ["arc_too_short", "arc.err.tooShort"],
  ["arc_flat", "arc.err.flat"],
  ["arc_bulge", "arc.err.bulge"],
  ["arc_radius_min", "arc.err.radiusMin"],
  ["arc_radius_max", "arc.err.radiusMax"],
  ["arc_straight", "arc.err.straight"],
  ["arc_no_length", "arc.err.noLength"],
  ["arc_touches", "arc.err.touches"],
  ["arc_invalid", "arc.err.invalid"],
  ["arc_none", "arc.err.none"],
]);

/** The text of each code a shifted wall is refused with (core `edit::transform::SHIFT_CODES`). */
const SHIFT_KEYS = new Map<string, string>([
  ["shift_in_line", "xf.err.inLine"],
  ["shift_arc", "xf.err.arc"],
  ["shift_no_length", "xf.err.noLength"],
]);

/**
 * Why the core refused a rounded corner or a bent wall (`edit::arcs`,
 * `commands::arc_edit`), in the user's language; null for another reason.
 */
export function arcReason(detail: string): string | null {
  const f = (x: string) => new Intl.NumberFormat(numberLocale(), { useGrouping: false, maximumFractionDigits: 3 }).format(+x);
  // Every refusal of the core ends with its code (`edit::arcs::ARC_CODES`): the text is
  // chosen by the code; the figures it names are read from the sentence (ARCH-005).
  const code = detail.match(/\((arc_[a-z_]+)\)\s*$/)?.[1];
  const key = code ? ARC_KEYS.get(code) : undefined;
  if (code && key) {
    const n = (re: RegExp) => {
      const v = detail.match(re)?.[1];
      return v === undefined ? "—" : f(v);
    };
    return t(key, {
      max: code === "arc_segments" ? n(/2 to (\d+) walls/) : code === "arc_bulge" ? n(/half the wall \(([\d.]+) m\)/) : n(/at most ([\d.]+) m/),
      min: n(/shorter than ([\d.]+) m/),
    });
  }
  // Without a code (an older core): by the sentence.
  let m = detail.match(/an arc has 2 to (\d+) walls/);
  if (m) return t("arc.err.segments", { max: m[1] });
  m = detail.match(/the bend must be at least [\d.]+ m and at most half the wall \(([\d.]+) m\)/);
  if (m) return t("arc.err.bulge", { max: f(m[1]) });
  if (/the radius must be at least/.test(detail)) return t("arc.err.radiusMin");
  m = detail.match(/the radius is too large for the walls at the corner \(at most ([\d.]+) m\)/);
  if (m) return t("arc.err.radiusMax", { max: f(m[1]) });
  if (/the walls at the corner run straight on/.test(detail)) return t("arc.err.straight");
  m = detail.match(/the arc's walls would be shorter than ([\d.]+) m/);
  if (m) return t("arc.err.tooShort", { min: f(m[1]) });
  if (/(the wall|a wall at the corner) has no length/.test(detail)) return t("arc.err.noLength");
  if (/the arc would make the outline invalid/.test(detail)) return t("arc.err.invalid");
  return null;
}

/**
 * A value the core refused, described as a refusal (not as a failed
 * calculation); null when `e` is another error.
 */
export function describeRefusal(e: unknown, action: RefusedAction, project?: Pick<Project, "towers"> | null): Described | null {
  const err = toAppError(e);
  if (err.code !== "refused") return null;
  return { code: "refused", title: t(REFUSED_TITLE[action]), message: refusalReason(err.detail, project), detail: err.detail };
}

/**
 * A dormer the core refused to store (`check_dormer`: `dormer_below_roof`,
 * `dormer_pitch`, `dormer_direction`, `dormer_in_tower`, …), as the dormer field's reason in the user's language;
 * null for any other error (MATH-001, MATH-003).
 */
export function dormerRefusal(e: unknown): string | null {
  const code = toAppError(e).code;
  const bad = badValueText(code);
  if (bad) return bad;
  // Into a tower's shaft (r22 UX-2102, refused by Jakub's decision 2026-11-30).
  if (code === "dormer_in_tower") return t("err.dormer_in_tower");
  const detail = toAppError(e).detail;
  // On a flat roof, which has no dormers (`INP-007`).
  if (/\bflat_roof_dormer: dormer \d+:/.test(detail ?? "")) return t("refuse.flatDormer");
  // Another object the edit gives a value no roof has (`INP-007`): named.
  const other = badValueFromDetail(detail);
  if (other) return badValueReason(other);
  // On a chimney, window or opening of the roof (`INP-005`): which one.
  const two = code === "objects_overlap" ? offRoofFromDetail(detail) : null;
  if (two?.over && [two.kind, two.over.kind].includes("dormer")) return takenBy(two.kind === "dormer" ? two.over : two);
  // An object the dormer carries lands on another one or off the roof: both named.
  if (two) return offRoofReason(two);
  const both = offRoofFromDetail(detail);
  if (both?.too_complex) return offRoofReason(both);
  if (code !== "object_off_roof" && code !== "tower_over_object") return null;
  const off = offRoofFromDetail(detail) ?? carriedOffRoof(detail);
  return off ? offRoofReason(off) : t("err.object_off_roof");
}

/** The window, chimney or opening a refused dormer edit takes off the roof, from the core's text. */
function carriedOffRoof(detail: string | null | undefined): OffRoofInfo | null {
  const m = (detail ?? "").match(/^object_off_roof: (roof window|chimney|roof opening) (\d+) would lie ([\d.]+) m²/);
  if (!m) return null;
  return { kind: m[1] === "roof window" ? "window" : m[1] === "chimney" ? "chimney" : "roof_opening", index: +m[2], off_area: +m[3] };
}

/** What the core's on-roof rule refused (`edit::onroof::OffRoof`, also read back from a refusal's text). */
export interface OffRoofInfo {
  kind: CoreItem["kind"];
  index: number;
  /** m² off the roof or in the shaft; not given with `over`. */
  off_area?: number;
  /** The object already in that place (`edit::overlap`). */
  over?: CoreItem;
  /** They overlapped before, and whether deeper now is too much work to tell (`INP-005`). */
  too_complex?: boolean;
  /** The tower whose shaft it concerns. */
  tower?: number;
  /** A tower set over the object, not the object into a shaft. */
  by_tower?: boolean;
  /** A dormer (partly) beside its building's roof: how wide that part of its front is, m (`INP-006`). */
  beside?: number;
}

/** Below this the overlap reads 0,00 m²: said as "touches" instead (r23 UX-2204), m². */
const TOUCH_AREA = 0.005;

/** An object's kind inside a sentence. */
const overName = (it: CoreItem) => t(it.kind === "tower" ? "opening.over.tower" : `tower.over.${it.kind}`);

/** Which object is in the place already, as a sentence of its own. */
function takenBy(it: CoreItem): string {
  const text = t("opening.taken", { over: overName(it), m: it.index + 1 });
  return text.charAt(0).toLocaleUpperCase() + text.slice(1);
}

/** Why the place under the pointer is refused, in a few words beside it. */
export function offRoofShort(off: OffRoofInfo): string {
  if (off.too_complex) return t("opening.tooComplex.title");
  if (off.over) return takenBy(off.over);
  if (off.by_tower) return takenBy(off);
  if (off.beside !== undefined) return t("opening.dormerOffRoof.short");
  return off.tower !== undefined ? takenBy({ kind: "tower", index: off.tower }) : t("opening.offRoof.title");
}

/** The two objects of a refusal by `edit::overlap` (first the one the edit changed) or of the warning about a stored overlap. */
export const twoNames = (a: CoreItem, b: CoreItem) => ({ what: overName(a), n: a.index + 1, over: overName(b), m: b.index + 1 });

/** Why `off` was refused, in the user's language: off the roof, a dormer in a tower's shaft, or a tower over an object. */
export function offRoofReason(off: OffRoofInfo): string {
  if (off.over) {
    const text = t(off.too_complex ? "opening.tooComplex" : "opening.overlap", twoNames(off, off.over));
    return text.charAt(0).toLocaleUpperCase() + text.slice(1);
  }
  const n = off.index + 1;
  const tower = (off.tower ?? 0) + 1;
  const area = off.off_area ?? 0;
  const touch = area < TOUCH_AREA;
  if (off.by_tower) {
    const what = t(`tower.over.${off.kind}`);
    return touch ? t("tower.overObjectTouch", { tower, what, n }) : t("tower.overObject", { tower, what, n, a: num(area) });
  }
  if (off.beside !== undefined) return t("opening.dormerOffRoof", { n, a: num(off.beside) });
  if (off.kind === "dormer") return touch ? t("opening.dormerTouchesShaft", { n, tower }) : t("opening.dormerInShaft", { n, a: num(area), tower });
  const what = t(off.kind === "window" ? "opening.window" : off.kind === "chimney" ? "opening.chimney" : "opening.hole");
  return t("opening.offRoof", { what, n, a: num(area) });
}

/** The refusal the core wrote (`edit::onroof::off_roof_message`) as an `OffRoofInfo`; null for any other text. */
export function offRoofFromDetail(detail: string | null | undefined): OffRoofInfo | null {
  const d = detail ?? "";
  const kind = (w: string): OffRoofInfo["kind"] => (w === "roof window" ? "window" : w === "roof opening" ? "roof_opening" : w === "dormer" || w === "tower" ? w : "chimney");
  const what = "(roof window|chimney|roof opening|dormer|tower) (\\d+)";
  const two = d.match(new RegExp(`^objects_overlap: ${what} would lie on ${what} `));
  if (two) return { kind: kind(two[1]), index: +two[2], over: { kind: kind(two[3]), index: +two[4] } };
  const cannot = d.match(new RegExp(`^objects_too_complex: ${what} and ${what} `));
  if (cannot) return { kind: kind(cannot[1]), index: +cannot[2], over: { kind: kind(cannot[3]), index: +cannot[4] }, too_complex: true };
  let m = d.match(/^tower_over_object: tower (\d+) would stand over (roof window|chimney|roof opening|dormer) (\d+) \(([\d.]+) m²\)/);
  if (m) return { kind: kind(m[2]), index: +m[3], off_area: +m[4], tower: +m[1], by_tower: true };
  m = d.match(/^object_off_roof: dormer (\d+) would stand ([\d.]+) m beside its building's roof/);
  if (m) return { kind: "dormer", index: +m[1], beside: +m[2] };
  m = d.match(/^object_off_roof: dormer (\d+) would run ([\d.]+) m² into the shaft of tower (\d+)/);
  if (m) return { kind: "dormer", index: +m[1], off_area: +m[2], tower: +m[3] };
  return null;
}
