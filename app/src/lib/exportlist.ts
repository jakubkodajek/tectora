// The price-sheet text list ("text for Excel") as the core writes it
// (tectora_core::export, the MCP tool export_list). The Export dialog and
// the Results tab's "Copy for Excel" both get it here, from the same
// command with the same title and stamp, so the two copies are byte for
// byte the same text (UX-004).
import { api, type ListSummary } from "./api";
import { sheetNames } from "./linecodes";
import type { Project } from "./types";

/** Local time as `dd.mm.yyyy hh:mm`, the stamp the list and sheet carry. */
export function stampNow(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getDate())}.${p(d.getMonth() + 1)}.${d.getFullYear()} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** The title the list and the plan sheet carry: the job's name, else its id. */
export const exportTitle = (project: Project, id: string) => project.name || id;

/** The list and the plan sheet (SVG) for `project`, as the Export dialog shows them. */
export function exportPreview(project: Project, title: string, stamp = stampNow()) {
  return api.exportPreview(project, title, stamp, sheetNames());
}

/** Tries of `exportOfNow` before it gives up on a job that keeps changing. */
const TRIES = 5;
/** Its error then, beside the core's codes of a job without a whole roof. */
const NEVER_RESTS = "job_keeps_changing";
/** The core's refusals of an export (`export::ready`, too complex): the job has no roof to hand on. */
const NO_ROOF = ["no_building", "not_calculated", "cut_exceeds_face", "too_complex", "figures_too_large"];

/**
 * What `make` makes of the job as it is now (`now`) and its plan sheet, for
 * a file written after the save dialog answered: the job may have changed
 * behind it. The preview is asked for afresh, which also refuses a job that
 * can no longer be exported, and all starts again when the job changed
 * meanwhile, so the result is never of a roof before (ERR-02, ERR-03).
 */
export async function exportOfNow<T>(now: () => Project, title: string, stamp: string, make: (project: Project, svg: string) => Promise<T>): Promise<T> {
  for (let i = 0; i < TRIES; i++) {
    const project = now();
    const taken = JSON.stringify(project);
    const same = () => JSON.stringify(now()) === taken;
    try {
      const made = await make(project, (await exportPreview(project, title, stamp)).svg);
      if (same()) return made;
    } catch (e) {
      if (same()) throw e;
    }
  }
  throw { code: NEVER_RESTS };
}

/** Whether `exportOfNow` failed because the roof that was to be exported is gone or still changing, not for a fault. */
export function roofGone(e: unknown): boolean {
  const code = (e as { code?: unknown } | null)?.code;
  return typeof code === "string" && (code === NEVER_RESTS || NO_ROOF.includes(code));
}

/**
 * Whether the core left the faces and lines of other coverings out of the
 * list (UX-002).
 */
export const listsTilesOnly = (summary: ListSummary | null): boolean => summary?.tiles_only ?? false;
