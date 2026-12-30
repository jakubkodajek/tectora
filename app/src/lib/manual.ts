// Lines and faces added by hand to the calculated roof (DACAD:
// Nachbearbeitung › Dachlinieneingabe and Neue Dachfläche). Measured in
// DACAD 2026-10-29: a line's ends are the roof points it snaps to, else at
// height 0; Tectora also puts an end between them on the roof (GEO-012, the
// core's `edit::probe::line_end_at`); the default type is a dimension line; a
// line of a roof type counts in that type's totals; a new face asks for its
// pitch (30° by default). DACAD drops these when the roof is recalculated;
// Tectora keeps them in the project. Totals are added by the engine
// (tectora-core quantities::manual_quantities).
import { num } from "./format";
import { t } from "./i18n.svelte";
import type { ManualFace, ManualLine } from "./types";

/** DACAD's line types for hand-drawn lines, in its list order. */
export const MANUAL_CODES = ["M", "T", "F", "G", "K", "P", "OL", "OR", "OS", "c", "S", "WV", "WH", "WS", "X"] as const;
/** Codes counted in the line totals (as tectora-core COUNTED_LINE_CODES). */
export const COUNTED = new Set(["T", "F", "G", "K", "OL", "OR", "OS", "P", "c", "S", "WV", "WH", "WS"]);

/** Plan colour key of a hand-drawn line's code (from the job file), or null: own keys only (TEST-1403). */
export const kindOf = (code: string): string | null => (Object.hasOwn(codeKind, code) ? codeKind[code] : null);

/** Plan colour key (PlanView's line colours) of a code; read it through `kindOf`. */
const codeKind: Record<string, string> = {
  T: "eave",
  F: "ridge",
  G: "hip",
  K: "valley",
  P: "pult",
  OL: "verge",
  OR: "verge",
  OS: "verge",
  c: "knick",
  S: "gorge",
  WV: "abutment",
  WH: "abutment",
  WS: "abutment",
};

export type ManualSel = { kind: "line" | "face"; index: number } | null;

/**
 * `item` with the fields typed for it that are still on their way to the job
 * (`changes`, oldest first): what its bar shows, so that a type chosen or a
 * label typed while the core answers for an earlier edit is not the old value
 * again, and one put back differs from it (PROD-002, PROD-006). `item` itself
 * when nothing is under way.
 */
export function withQueued<T extends object>(item: T, changes: Partial<T>[]): T {
  return changes.length ? Object.assign({}, item, ...changes) : item;
}

/** How many lines [`linesOffRoofText`] names. */
const NAMED = 6;

/** One message about the lines an edit left off the roof (`line_off_roof`): how many there are and the first of them; null for none. */
export function linesOffRoofText(lines: { line: number; value: number; beside_roof?: boolean }[]): string | null {
  const [first] = lines;
  if (!first) return null;
  if (lines.length > 1) {
    const names = lines.slice(0, NAMED).map((l) => l.line + 1).join(", ");
    return t("editor.linesOffRoof", { n: lines.length, names: lines.length > NAMED ? `${names}, …` : names });
  }
  if (first.beside_roof) return t("editor.lineBesideRoof", { n: first.line + 1 });
  return t("editor.lineOffRoof", { n: first.line + 1, v: num(first.value) });
}

export function lineLength(l: ManualLine): number {
  if (l.length != null) return l.length;
  return Math.hypot(l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]);
}
