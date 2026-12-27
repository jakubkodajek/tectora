// A dormer, chimney or roof opening an edit gives a value no roof has, and
// one that is unusual or lies under the roof: both found by the core
// (`edit::values`, `notices::object_notices`, `INP-007`), named here in the
// user's language.

import { num } from "./format";
import { t } from "./i18n.svelte";
import type { ObjectNotice } from "./types";

/** What the core refuses (Tauri `object_bad_value`), also read back from a refusal's text. */
export interface BadValueInfo {
  kind: "dormer" | "chimney" | "roof_opening" | "window" | "manual_line" | "manual_face";
  index: number;
  code: string;
}

const TEXTS = new Map([
  ["dormer_below_roof", "dormer.err.eave_below_roof"],
  ["dormer_pitch", "dormer.err.bad_pitch"],
  ["dormer_segments", "dormer.err.segments"],
  ["dormer_width", "dormer.err.width"],
  ["dormer_overhang", "dormer.err.overhang"],
  ["dormer_half_hip", "dormer.err.half_hip"],
  ["dormer_direction", "dormer.err.direction"],
  ["dormer_too_high", "dormer.err.too_high"],
  ["object_too_small", "opening.err.tooSmall"],
  ["chimney_height", "opening.err.top"],
]);

/** Why a value with this code is refused; null for another code. */
export function badValueText(code: string | null | undefined): string | null {
  // An input the calculation leaves out (`prob.`) or no building has (`build.rule.`).
  for (const key of [TEXTS.get(code ?? "") ?? `prob.${code}`, `build.rule.${code}`]) {
    const text = t(key);
    if (text !== key) return text;
  }
  return null;
}

const objectName = (kind: string, index: number) => t(`prob.item.${kind === "roof_opening" ? "opening" : kind}`, { n: index + 1 });

/** The refusal with its object named: "Vikýř 2: …". */
export function badValueReason(b: BadValueInfo): string {
  return `${objectName(b.kind, b.index)}: ${badValueText(b.code) ?? t("num.refused")}`;
}

/** The reason beside the pointer while the object is dragged: the start of its first sentence, as the plan has little room. */
export const badValueShort = (b: BadValueInfo) => (badValueText(b.code) ?? badValueTitle(b)).split(/[.,;:(] | \(/)[0].replace(/\.$/, "");

export const badValueTitle = (b: BadValueInfo) => t(b.kind === "dormer" ? "dormer.refusedTitle" : "opening.refusedTitle");

const KINDS = new Map<string, BadValueInfo["kind"]>([
  ["dormer", "dormer"],
  ["chimney", "chimney"],
  ["roof opening", "roof_opening"],
  ["roof window", "window"],
  ["hand-drawn line", "manual_line"],
  ["hand-drawn face", "manual_face"],
]);

/** The refusal a save or a revert gives as text (`edit::values::BadValue::message`). */
export function badValueFromDetail(detail: string | null | undefined): BadValueInfo | null {
  const m = (detail ?? "").match(/^([a-z_]+): (dormer|chimney|roof opening|roof window|hand-drawn line|hand-drawn face) (\d+): /);
  const kind = m && KINDS.get(m[2]);
  if (!m || !kind || !badValueText(m[1])) return null;
  return { code: m[1], kind, index: +m[3] };
}

/** The notice kinds of the objects on the roof. */
const NOTICES = new Set(["unusual_object_size", "chimney_below_roof", "chimney_too_high", "dormer_below_roof", "dormer_direction", "object_on_taller_building", "unusual_pitch"]);

/** What a notice of an object says; null for a kind this version does not know. */
export function objectNoticeText(n: ObjectNotice): string | null {
  if (!NOTICES.has(n.kind)) return null;
  const key = n.kind === "unusual_pitch" ? "res.warn.unusual_pitch_dormer" : `res.warn.${n.kind}`;
  return t(key, { o: objectName(n.object.kind, n.object.index), n: (n.part ?? 0) + 1, v: num(n.value) });
}
