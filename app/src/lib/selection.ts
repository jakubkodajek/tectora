// What stays selected when the job is replaced under the editor (undo, redo).

import type { ItemKind, ItemRef } from "./items";
import type { ListName } from "./jobedits";
import { canon } from "./merge";
import type { EdgeDef, Project, Selection } from "./types";

/**
 * The wall selection after the job became `project`: kept while that wall
 * still exists, so an undo of a typo leaves the wall in the bar (review
 * UX-005); null when the part or wall is gone.
 */
export function keptSelection(project: Project | null, sel: Selection): Selection {
  if (!project || !sel) return null;
  return project.parts[sel.part]?.edges[sel.edge] ? { part: sel.part, edge: sel.edge } : null;
}

const LIST: Record<ItemKind, ListName> = { dormer: "dormers", chimney: "chimneys", window: "windows", hole: "roof_openings", line: "manual_lines", face: "manual_faces", tower: "towers" };

/** What the editor shows as selected: a wall, an object, or neither. */
export interface Selected {
  wall: Selection;
  item: ItemRef | null;
}

const keys = (list: readonly unknown[] | undefined) => (list ?? []).map((v) => JSON.stringify(canon(v)));

/**
 * Where item `index` of `from` is in `to` (two states of one list, one edit
 * apart, by their `keys`): the same item, found past others added or removed;
 * else the item in its place when the list kept its length and that item is
 * none of the others (it was changed). Null when it is gone, or when it cannot
 * be told from equal items.
 */
function moved(from: string[], to: string[], index: number): number | null {
  const k = from[index];
  if (k === undefined) return null;
  if (to[index] === k && from.length === to.length) return index;
  const all = (list: string[]) => list.flatMap((v, i) => (v === k ? [i] : []));
  const [a, b] = [all(from), all(to)];
  if (b.length) return a.length === b.length ? b[a.indexOf(index)] : null;
  return from.length === to.length && !from.includes(to[index]) ? index : null;
}

/** The wall `edge` of a building changed from `from` to `to`: by its number while the building has as many walls, else by its first corner. */
export function movedWall(from: readonly EdgeDef[], to: readonly EdgeDef[], edge: number): number | null {
  if (from.length === to.length) return to[edge] ? edge : null;
  const s = from[edge]?.start;
  if (!s) return null;
  const at = to.findIndex((e) => e.start.x === s.x && e.start.y === s.y);
  return at < 0 ? null : at;
}

/** The one thing `to` has and `from` has not: what the step brought back; null for none or several. */
function broughtBack(from: Project, to: Project): Selected | null {
  const found: Selected[] = [];
  const news = (name: ListName, make: (i: number) => Selected) => {
    const a = keys(from[name]);
    const b = keys(to[name]);
    // A list as long as before holds changed items, not new ones.
    if (b.length <= a.length) return;
    b.forEach((k, i) => {
      if (!a.includes(k)) found.push(make(i));
    });
  };
  news("parts", (part) => ({ wall: { part, edge: 0 }, item: null }));
  for (const [kind, name] of Object.entries(LIST) as [ItemKind, ListName][]) news(name, (index) => ({ wall: null, item: { kind, index } }));
  return found.length === 1 ? found[0] : null;
}

/**
 * The selection after an undo step took the job from `from` to `to`: on the
 * same wall and object as before, wherever they are now; when neither is
 * there any more, on the one the step brought back; else on nothing. Never on
 * another one that has the old number now (SEQ-03).
 */
export function selectionAfterStep(from: Project, to: Project, sel: Selected): Selected {
  let wall: Selection = null;
  if (sel.wall) {
    const part = moved(keys(from.parts), keys(to.parts), sel.wall.part);
    const edge = part === null ? null : movedWall(from.parts[sel.wall.part].edges, to.parts[part].edges, sel.wall.edge);
    if (part !== null && edge !== null) wall = { part, edge };
  }
  let item: ItemRef | null = null;
  if (sel.item) {
    const name = LIST[sel.item.kind];
    const index = moved(keys(from[name]), keys(to[name]), sel.item.index);
    if (index !== null) item = { kind: sel.item.kind, index };
  }
  if (wall || item || !(sel.wall || sel.item)) return { wall, item };
  return broughtBack(from, to) ?? { wall, item };
}
