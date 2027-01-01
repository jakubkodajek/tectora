// The user-visible name of a building (a part). Default names that nobody
// typed show as the localized "Budova {n}" (UX-010): the core's English
// defaults from templates and AI clients ("Main", "Part 3", "Part 2.1"),
// the editor's earlier defaults in any language ("Hlavní střecha", "Část 2",
// "Main roof", "Teil 2") and today's defaults saved in another language
// ("Building 2" in a Czech window). A number in the name is kept, so
// deleting a building does not renumber the others; a copy's " (2)" stays.
// A name the user or the AI typed shows as it is; the file keeps whatever
// is stored.
import { t } from "./i18n.svelte";

const FIRST = String.raw`Main|Main roof|Hlavní střecha|Hlavná strecha|Hauptdach`;
const NUMBERED = String.raw`Part|Část|Časť|Teil|Budova|Building|Gebäude`;
const DEFAULT = new RegExp(String.raw`^(?:(${FIRST})|(?:${NUMBERED}) (\d+(?:\.\d+)?))( \(\d+\))?$`);

/** True for a default name that nobody changed. */
export const isDefaultPartName = (name: string | null | undefined) => !!name && DEFAULT.test(name.trim());

/** The name to show for part `index` (from 0) whose stored name is `name`. */
export function partLabel(name: string | null | undefined, index: number): string {
  const m = name ? DEFAULT.exec(name.trim()) : null;
  if (name && !m) return name;
  const n = m?.[2] ?? (m?.[1] ? "1" : String(index + 1));
  return t("editor.partN", { n }) + (m?.[3] ?? "");
}

/** Longest heading of a notice shown whole, characters: about three lines of it [no source: display]. */
const HEADING_MAX = 120;
/** The same for a notice that is one sentence with nothing under it: longer than every sentence of the app's own, so only a long name is shortened. */
const SENTENCE_MAX = 600;

/** A notice's title as shown: whole, unless a long name makes it fill a small window (EDUI-10). `message`: the text under it. */
export const noticeTitle = (title: string, message?: string) => middleCut(title, message ? HEADING_MAX : SENTENCE_MAX);

/**
 * `text` for a small box: one longer than `max` characters keeps its start
 * and its end around "…", so a notice titled with a long job name still says
 * both which job and what happened ("Rodinný dům s … varianta B: Zkrácené
 * názvy", EDUI-10). Whole code points, so no emoji is cut in two.
 */
export function middleCut(text: string, max = HEADING_MAX): string {
  const chars = [...text];
  if (chars.length <= max) return text;
  const tail = Math.floor((max - 1) / 2);
  return `${chars.slice(0, max - 1 - tail).join("").trimEnd()}…${chars.slice(-tail).join("").trimStart()}`;
}
