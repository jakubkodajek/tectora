// How the user left the library screen: it is not mounted while a job is
// open, so its search, filters, order, selection and scroll position live
// here and are there again on Back (hunt 2026-12-31 HOME-09). For the run of
// the app only; the list / tiles choice is a stored preference.
import type { JobStatus } from "./types";

export type Filter = "all" | JobStatus | "ai" | "review" | "examples" | "trash";
export type SortKey = "modified" | "name" | "number" | "customer" | "area";

export const libraryView = $state({
  query: "",
  filter: "all" as Filter,
  sort: { key: "modified", desc: true } as { key: SortKey; desc: boolean },
  /** Year of the last change, local time; `null` = all years. */
  year: null as number | null,
  selectedId: null as string | null,
  /** The job opened from the library last: selected on Back. */
  opened: null as string | null,
  scroll: 0,
});

/** The year filter once the library has jobs of `years` only: a year that is gone means all years (HOME-02). */
export const keptYear = (year: number | null, years: number[]): number | null => (year !== null && years.includes(year) ? year : null);

/** Where the focus goes when `id` leaves the list `ids`: the next entry, then the previous one (HOME-15). */
export function neighbours(ids: string[], id: string): string[] {
  const i = ids.indexOf(id);
  return i < 0 ? [] : [ids[i + 1], ids[i - 1]].filter((x) => x !== undefined);
}

/** Longest search text repeated in "nothing found". */
const MAX_SHOWN = 80;

/** A search text as "nothing found" repeats it: a pasted page is cut (HOME-19), never inside a character. */
export function shownQuery(q: string): string {
  const chars = [...q.trim()];
  return chars.length > MAX_SHOWN ? `${chars.slice(0, MAX_SHOWN).join("")}…` : q;
}
