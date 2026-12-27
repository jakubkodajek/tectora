// Plan maps for what is dragged with the pointer: the plan draws the moved
// part or object at once, on every pointer move, so these stay here as
// presentation (ADR-0005). What is committed (the transform dialog, a
// duplicated part, the part a drag ends on) is the core's `transform_part`
// (`api.transformPart`); wall shift, regular polygon and part centre are the
// core's too.

import type { Chimney, Dormer, EdgeDef, ManualFace, ManualLine, PlanMapSpec, Point2, Project, RoofPart, RoofWindow, Tower } from "./types";
import { roundTo } from "./rounding";
import { pushAll } from "./extent";

export type TransformMode = "move" | "rotate" | "mirror" | "wall";
/** What the transform dialog asks for: a map of the part (with copies) or a wall shift. */
export type TransformOp =
  | { kind: "map"; map: PlanMapSpec; copies: number }
  | { kind: "wall"; edge: number; dist: number };

/** An affine plan map; `flips` tells whether it reverses orientation. */
export interface PlanMap {
  apply: (p: Point2) => Point2;
  /** Maps a direction angle (radians). */
  angle: (a: number) => number;
  flips: boolean;
}

/** Deep copy that also works on reactive (proxied) project state. */
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));

const r3 = (v: number) => roundTo(v, 3);
const pt = (p: Point2): Point2 => ({ x: r3(p.x), y: r3(p.y) });

export function translation(dx: number, dy: number): PlanMap {
  return { apply: (p) => pt({ x: p.x + dx, y: p.y + dy }), angle: (a) => a, flips: false };
}

/** Rotation by `deg` degrees (counter-clockwise) about `c`. */
export function rotation(c: Point2, deg: number): PlanMap {
  const a = (deg * Math.PI) / 180;
  const [cos, sin] = [Math.cos(a), Math.sin(a)];
  return {
    apply: (p) => pt({ x: c.x + (p.x - c.x) * cos - (p.y - c.y) * sin, y: c.y + (p.x - c.x) * sin + (p.y - c.y) * cos }),
    angle: (t) => t + a,
    flips: false,
  };
}

/** Mirror at the line through `c` with direction `deg` degrees. */
export function mirror(c: Point2, deg: number): PlanMap {
  const t = (deg * Math.PI) / 180;
  const [cos2, sin2] = [Math.cos(2 * t), Math.sin(2 * t)];
  return {
    apply: (p) => {
      const [x, y] = [p.x - c.x, p.y - c.y];
      return pt({ x: c.x + x * cos2 + y * sin2, y: c.y + x * sin2 - y * cos2 });
    },
    angle: (a) => 2 * t - a,
    flips: true,
  };
}

/** `m` applied `k` times (for the k-th copy). */
export function power(m: PlanMap, k: number): PlanMap {
  let out: PlanMap = { apply: (p) => p, angle: (a) => a, flips: false };
  for (let i = 0; i < k; i++) {
    const prev = out;
    out = { apply: (p) => m.apply(prev.apply(p)), angle: (a) => m.angle(prev.angle(a)), flips: prev.flips !== m.flips };
  }
  return out;
}

const normAngle = (a: number) => {
  const t = 2 * Math.PI;
  return ((a % t) + t) % t;
};

/**
 * Maps a chain of walls: edge i runs from `pts[i]` to `pts[i + 1]`, where
 * `pts` are the edge starts followed by `end` (the first start for a closed
 * outline). A map that flips orientation also reverses the chain, so the
 * roof stays on the same side of each wall; a direction marker then turns
 * by 180°, as the engine does when it reverses an outline.
 */
function mapChain(edges: EdgeDef[], end: Point2, m: PlanMap): { edges: EdgeDef[]; end: Point2 } {
  const mapEdge = (e: EdgeDef, start: Point2, turn: number): EdgeDef => ({
    ...clone(e),
    start: m.apply(start),
    ...(e.direction_rad != null ? { direction_rad: normAngle(m.angle(e.direction_rad) + turn) } : {}),
  });
  if (!m.flips) {
    return { edges: edges.map((e) => mapEdge(e, e.start, 0)), end: m.apply(end) };
  }
  const pts = [...edges.map((e) => e.start), end];
  const n = edges.length;
  const out: EdgeDef[] = [];
  for (let j = 0; j < n; j++) {
    const k = n - 1 - j;
    out.push(mapEdge(edges[k], pts[k + 1], Math.PI));
  }
  return { edges: out, end: m.apply(pts[0]) };
}

export function mapPart(part: RoofPart, m: PlanMap, name = part.name): RoofPart {
  const first = part.edges[0]?.start ?? { x: 0, y: 0 };
  const { edges } = mapChain(part.edges, first, m);
  return { ...clone(part), name, edges };
}

export function mapDormer(d: Dormer, m: PlanMap): Dormer {
  const { edges, end } = mapChain(d.edges, d.end, m);
  const out: Dormer = { ...clone(d), edges, end };
  // The host wall moves with the dormer (as tectora-core edit::transform);
  // a mirror reverses the building's walls, so its ends swap.
  if (d.host_wall) {
    const [a, b] = [m.apply(d.host_wall[0]), m.apply(d.host_wall[1])];
    out.host_wall = m.flips ? [b, a] : [a, b];
  }
  return out;
}

export function mapChimney(c: Chimney, m: PlanMap): Chimney {
  const corners = c.corners.map(m.apply);
  if (m.flips) corners.reverse();
  return { ...clone(c), corners };
}

/**
 * A tower moves with its axis and turns with the map; a mirror maps its
 * turn, and half a turn more for a regular polygon with an odd number of
 * sides, symmetric about its y axis only (tectora-core
 * `edit::transform::map_tower`).
 */
export function mapTower(t: Tower, m: PlanMap): Tower {
  let deg = (m.angle(((t.rotation_deg ?? 0) * Math.PI) / 180) * 180) / Math.PI;
  if (m.flips && t.shape === "polygon" && (t.sides ?? 8) % 2 === 1) deg += 180;
  return { ...clone(t), center: m.apply(t.center), rotation_deg: r3(((deg % 360) + 360) % 360) };
}

/**
 * A roof window is placed by its lower corner at the start of the eave;
 * `along` is the direction its width runs in on its face (tectora-core
 * `window_alongs`). A mirror turns the window over: the corner at the other
 * end of its width becomes the start (tectora-core `edit::transform::map_window`).
 */
export function mapWindow(w: RoofWindow, m: PlanMap, along: Point2 | null = null): RoofWindow {
  if (m.flips && !along) {
    // On no sloped face a window is a level rectangle: its centre goes onto
    // the image of its centre (tectora-core `map_window`, review MATH-002).
    const c = m.apply({ x: w.x + w.width / 2, y: w.y + w.height / 2 });
    return { ...w, x: roundTo(c.x - w.width / 2, 3) + 0, y: roundTo(c.y - w.height / 2, 3) + 0 };
  }
  const anchor = m.flips && along ? { x: w.x + w.width * along.x, y: w.y + w.width * along.y } : { x: w.x, y: w.y };
  const p = m.apply(anchor);
  return { ...w, x: p.x, y: p.y };
}

/** The codes of the left and the right side, which a mirror turns over (tectora-core `map_line`). */
const OTHER_SIDE = new Map([
  ["OL", "OR"],
  ["OR", "OL"],
]);

export function mapManualLine(l: ManualLine, m: PlanMap): ManualLine {
  const a = m.apply({ x: l.a[0], y: l.a[1] });
  const b = m.apply({ x: l.b[0], y: l.b[1] });
  const code = (m.flips && OTHER_SIDE.get(l.code)) || l.code;
  return { ...clone(l), code, a: [a.x, a.y, l.a[2]], b: [b.x, b.y, l.b[2]] };
}

export function mapManualFace(f: ManualFace, m: PlanMap): ManualFace {
  const points = f.points.map(m.apply);
  if (m.flips) points.reverse();
  return { ...clone(f), points };
}

/** `base (n)` with the smallest n >= 2 no part uses yet. */
function uniqueName(project: Project, base: string): string {
  const root = base.replace(/ \(\d+\)$/, "");
  const used = new Set(project.parts.map((p) => p.name));
  for (let n = 2; ; n++) if (!used.has(`${root} (${n})`)) return `${root} (${n})`;
}

/** Even-odd point-in-polygon test on the part's wall outline. */
export function insideOutline(part: RoofPart, p: Point2): boolean {
  return insidePolygon(part.edges.map((e) => e.start), p);
}

function insidePolygon(o: Point2[], p: Point2): boolean {
  let inside = false;
  for (let i = 0, j = o.length - 1; i < o.length; j = i++) {
    const [a, b] = [o[i], o[j]];
    if (a.y > p.y !== b.y > p.y && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x) inside = !inside;
  }
  return inside;
}

/** How far beside a wall a tower's centre may lie and still be on it, m (tectora-core `ON_WALL`). */
const ON_WALL = 0.05;

/** How far `p` lies from the side from `a` to `b`, m. */
function offSide(a: Point2, b: Point2, p: Point2): number {
  const [x, y] = [b.x - a.x, b.y - a.y];
  const t = Math.min(1, Math.max(0, ((p.x - a.x) * x + (p.y - a.y) * y) / (x * x + y * y || 1)));
  return Math.hypot(p.x - a.x - t * x, p.y - a.y - t * y);
}

/** Whether `p` lies on a side of the polygon `o`, up to a grid step beside it. */
const besideOutline = (o: Point2[], p: Point2) => o.some((a, i) => offSide(a, o[(i + 1) % o.length], p) <= ON_WALL + 1e-3);

/** Whether a tower with its centre at `p` stands on `part`: within its walls or on them, a corner included (tectora-core `tower_on`). */
export function towerOn(part: RoofPart, p: Point2): boolean {
  return insideOutline(part, p) || besideOutline(part.edges.map((e) => e.start), p);
}

/** A building's walls and, for every wall, the strip under its overhang (its outer side third to fourth corner): tectora-core `check::eave_outline`. */
function eaveStrips(part: RoofPart): { walls: Point2[]; strips: Point2[][] } {
  const walls = part.edges.map((e) => e.start);
  const area = walls.reduce((s, a, i) => s + a.x * walls[(i + 1) % walls.length].y - walls[(i + 1) % walls.length].x * a.y, 0);
  const side = area < 0 ? -1 : 1;
  const lines = part.edges.flatMap((e, i) => {
    const [a, b] = [e.start, walls[(i + 1) % walls.length]];
    const len = Math.hypot(b.x - a.x, b.y - a.y);
    if (!(len > 1e-6)) return [];
    const u = { x: (b.x - a.x) / len, y: (b.y - a.y) / len };
    return [{ a, b, u, o: { x: a.x + side * u.y * e.overhang, y: a.y - side * u.x * e.overhang } }];
  });
  if (lines.length < 3) return { walls, strips: [] };
  // Where the eave of one wall meets the next one's, or its own foot of the corner `at` between two in line.
  const meet = (l: (typeof lines)[0], n: (typeof lines)[0], at: Point2): Point2 => {
    const den = l.u.x * n.u.y - l.u.y * n.u.x;
    const t = Math.abs(den) < 1e-9 ? (at.x - l.o.x) * l.u.x + (at.y - l.o.y) * l.u.y : ((n.o.x - l.o.x) * n.u.y - (n.o.y - l.o.y) * n.u.x) / den;
    return { x: l.o.x + l.u.x * t, y: l.o.y + l.u.y * t };
  };
  const n = lines.length;
  return { walls, strips: lines.map((l, i) => [l.a, l.b, meet(l, lines[(i + 1) % n], l.b), meet(l, lines[(i + n - 1) % n], l.a)]) };
}

/**
 * Whether a hand-drawn line or face with the corners `points` belongs to
 * building `pi`: the first rule that holds for any building says which, none
 * where it holds for more than one (tectora-core `edit::transform::DrawnOn`).
 */
export function drawnOn(parts: RoofPart[]): (points: Point2[], pi: number) => boolean {
  const eaves = parts.map(eaveStrips);
  type Eaves = (typeof eaves)[0];
  return (points, pi) => {
    if (!points.length) return false;
    const mid = centre(points);
    const rules: ((e: Eaves) => boolean)[] = [
      (e) => points.every((p) => e.strips.some((s) => offSide(s[3], s[2], p) <= ON_WALL + 1e-3)),
      (e) => insidePolygon(e.walls, mid) && !besideOutline(e.walls, mid),
      (e) => [e.walls, ...e.strips].some((o) => insidePolygon(o, mid) || besideOutline(o, mid)),
    ];
    for (const on of rules) {
      const hosts = eaves.flatMap((e, i) => (on(e) ? [i] : []));
      if (hosts.length) return hosts.length === 1 && hosts[0] === pi;
    }
    return false;
  };
}

/**
 * The towers standing on part `pi` (by their centre, the rule move and copy
 * use): deleting the building deletes them with it (UX-003). Indices in the
 * job's tower list, ascending.
 */
export function towersOnPart(project: Project, pi: number): number[] {
  const part = project.parts[pi];
  if (!part) return [];
  return (project.towers ?? []).flatMap((t, i) => (towerOn(part, t.center) ? [i] : []));
}

/** Removes the towers with indices `idx` from the job (any order, duplicates ignored). */
export function removeTowers(project: Project, idx: number[]) {
  if (!project.towers) return;
  for (const i of [...new Set(idx)].sort((a, b) => b - a)) project.towers.splice(i, 1);
}

const centre = (pts: Point2[]): Point2 => ({
  x: pts.reduce((s, p) => s + p.x, 0) / Math.max(pts.length, 1),
  y: pts.reduce((s, p) => s + p.y, 0) / Math.max(pts.length, 1),
});

/**
 * The dormers, chimneys, roof windows and roof openings on a building, by
 * index, as the core's delete cascade judges them by the roof
 * (tectora-core `edit::transform::Removal`; its towers are not read).
 */
export interface ObjectsWith {
  dormers?: number[];
  chimneys?: number[];
  windows?: number[];
  roof_openings?: number[];
}

/**
 * Applies `m` to part `pi` and to the dormers, chimneys, openings, windows,
 * hand-drawn lines and faces and towers lying on it. With `copies` > 0 the part
 * stays and that many copies are added, the k-th mapped k times (DACAD's
 * copy functions). Returns the indices of the new or moved parts.
 */
export function transformPart(project: Project, pi: number, m: PlanMap, copies = 0, along: (Point2 | null)[] = [], objectsWith?: ObjectsWith): number[] {
  const part = project.parts[pi];
  if (!part) return [];
  // Within this building's walls and no other building's (tectora-core
  // `only_within`): no object goes with two buildings (review fix80 MATH-001).
  const onlyHere = (p: Point2, holds: (q: RoofPart, at: Point2) => boolean) => {
    const hosts = project.parts.flatMap((q, j) => (holds(q, p) ? [j] : []));
    return hosts.includes(pi) && hosts.length === 1;
  };
  const on = (p: Point2) => onlyHere(p, insideOutline);
  // Each window's direction by its object (the lists below hold the objects);
  // none: the window is on no sloped face.
  const alongOf = new Map((project.windows ?? []).map((w, i) => [w, along[i] ?? null]));
  const mapWin = (w: RoofWindow, mk: PlanMap) => mapWindow(w, mk, alongOf.get(w));
  // The objects on the building by the core's rule (the face they stand on,
  // `objectsWith`); without it (a building dragged, no roof to ask) those
  // whose centre (a window: its corner) lies within its walls only.
  const pick = <T>(list: T[], given: number[] | undefined, at: (x: T) => Point2) =>
    list.filter((x, i) => (objectsWith ? (given ?? []).includes(i) : on(at(x))));
  const dormers = pick(project.dormers, objectsWith?.dormers, (d) => centre([...d.edges.map((e) => e.start), d.end]));
  const chimneys = pick(project.chimneys, objectsWith?.chimneys, (c) => centre(c.corners));
  const holes = pick(project.roof_openings ?? [], objectsWith?.roof_openings, (c) => centre(c.corners));
  const windows = pick(project.windows ?? [], objectsWith?.windows, (w) => ({ x: w.x, y: w.y }));
  const drawn = project.manual_lines?.length || project.manual_faces?.length ? drawnOn(project.parts) : () => false;
  const lines = (project.manual_lines ?? []).filter((l) => drawn([l.a, l.b].map(([x, y]) => ({ x, y })), pi));
  const faces = (project.manual_faces ?? []).filter((f) => drawn(f.points, pi));
  const towers = (project.towers ?? []).filter((t) => onlyHere(t.center, towerOn));

  if (copies <= 0) {
    project.parts[pi] = mapPart(part, m);
    const swap = <T>(list: T[] | undefined, mine: T[], f: (x: T, m: PlanMap) => T) => {
      if (!list) return;
      for (let i = 0; i < list.length; i++) if (mine.includes(list[i])) list[i] = f(list[i], m);
    };
    swap(project.dormers, dormers, mapDormer);
    swap(project.chimneys, chimneys, mapChimney);
    swap(project.roof_openings, holes, mapChimney);
    swap(project.windows, windows, mapWin);
    swap(project.manual_lines, lines, mapManualLine);
    swap(project.manual_faces, faces, mapManualFace);
    swap(project.towers, towers, mapTower);
    return [pi];
  }
  const added: number[] = [];
  for (let k = 1; k <= copies; k++) {
    const mk = power(m, k);
    project.parts.push(mapPart(part, mk, uniqueName(project, part.name)));
    added.push(project.parts.length - 1);
    pushAll(project.dormers, dormers.map((d) => mapDormer(d, mk)));
    pushAll(project.chimneys, chimneys.map((c) => mapChimney(c, mk)));
    if (holes.length) pushAll((project.roof_openings ??= []), holes.map((c) => mapChimney(c, mk)));
    if (windows.length) pushAll((project.windows ??= []), windows.map((w) => mapWin(w, mk)));
    if (lines.length) pushAll((project.manual_lines ??= []), lines.map((l) => mapManualLine(l, mk)));
    if (faces.length) pushAll((project.manual_faces ??= []), faces.map((f) => mapManualFace(f, mk)));
    if (towers.length) pushAll((project.towers ??= []), towers.map((t) => mapTower(t, mk)));
  }
  return added;
}
