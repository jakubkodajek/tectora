// Chimneys, roof windows and roof openings (DACAD: Schornstein,
// Dachfenster, Öffnung) as the editor places and edits them.

import type { CalcResult, Chimney, Point2, Project, RoofWindow } from "./types";
import { maxOf, minOf } from "./extent";
import { inside, isDormerFace, slopeOf, type RoofSlope } from "./dormers";

export type OpeningKind = "chimney" | "window" | "hole";
export type OpeningSel = { kind: OpeningKind; index: number } | null;

/** The project's list of openings of a kind. */
export function openingList(project: Project, kind: OpeningKind): (Chimney | RoofWindow)[] {
  return kind === "chimney" ? project.chimneys : kind === "window" ? (project.windows ?? []) : (project.roof_openings ?? []);
}

/** Position and size of a chimney or roof opening as the object bar shows
 *  them: the smallest box around its plan polygon that lines up with its
 *  first side. Presentation only, so the fields follow a chimney while it is
 *  dragged (ARCH-004, docs/adr): editing a field, and creating a chimney, go
 *  through the core (`api.reshapeOpening`, `api.chimneyFromRect`). */
export interface OpeningBox {
  x: number;
  y: number;
  width: number;
  depth: number;
  rotation: number;
}

const r3 = (v: number) => Math.round(v * 1e3) / 1e3;
const r4 = (v: number) => Math.round(v * 1e4) / 1e4;

interface Frame {
  origin: Point2;
  u: Point2;
  v: Point2;
  width: number;
  depth: number;
  unit: [number, number][];
}

function frame(k: Point2[]): Frame | null {
  const n = k.length;
  if (n < 3 || !k.every((c) => Number.isFinite(c.x) && Number.isFinite(c.y))) return null;
  let u: Point2 | null = null;
  for (let i = 0; i < n && !u; i++) {
    const dx = k[(i + 1) % n].x - k[i].x, dy = k[(i + 1) % n].y - k[i].y;
    const len = Math.hypot(dx, dy);
    if (len > 1e-6) u = { x: dx / len, y: dy / len };
  }
  if (!u) return null;
  const v = { x: -u.y, y: u.x };
  const o = k[0];
  const st = k.map((c) => {
    const x = c.x - o.x, y = c.y - o.y;
    return [x * u.x + y * u.y, x * v.x + y * v.y] as [number, number];
  });
  const s0 = minOf(st, (p) => p[0]), s1 = maxOf(st, (p) => p[0]);
  const t0 = minOf(st, (p) => p[1]), t1 = maxOf(st, (p) => p[1]);
  const width = s1 - s0, depth = t1 - t0;
  if (width <= 1e-6 || depth <= 1e-6) return null;
  return {
    origin: { x: o.x + u.x * s0 + v.x * t0, y: o.y + u.y * s0 + v.y * t0 },
    u,
    v,
    width,
    depth,
    unit: st.map(([s, t]) => [(s - s0) / width, (t - t0) / depth]),
  };
}

/** The box of a chimney or roof opening; null when it has no area. */
export function openingBox(corners: Point2[]): OpeningBox | null {
  const f = frame(corners);
  if (!f) return null;
  let { width, depth } = f;
  // A turned rectangle whose corners the core rounded to the millimetre: its
  // sides differ from what was typed by up to a millimetre each way, and the
  // extent along the first side takes the longer one (0,801 for 0,8 at 40°,
  // r23 UI-2204). The mean of opposite sides is the size typed.
  if (corners.length === 4) {
    const side = (i: number) => Math.hypot(corners[(i + 1) % 4].x - corners[i].x, corners[(i + 1) % 4].y - corners[i].y);
    const [a, b, c, d] = [0, 1, 2, 3].map(side);
    const near = (x: number, y: number) => Math.abs(x - y) < 2e-3;
    if (near(a, c) && near(b, d) && near(width, (a + c) / 2) && near(depth, (b + d) / 2)) {
      width = (a + c) / 2;
      depth = (b + d) / 2;
    }
  }
  return { x: r3(f.origin.x), y: r3(f.origin.y), width: r3(width), depth: r3(depth), rotation: r4((Math.atan2(f.u.y, f.u.x) * 180) / Math.PI) };
}

/**
 * The angle one step of the rotation field turns to: `v` (the shown angle
 * and a whole number of degrees) moved to the nearest angle a whole number
 * of degrees from the one asked for last (`asked`), or from a whole degree.
 * The corners are rounded to the millimetre, so an object asked for 1° has
 * 0.95° or 1.1°; a step from there would never come back to where the user
 * began (FIELD-02). An angle further off than that rounding explains (typed
 * elsewhere, undone, set over MCP) is a new start.
 */
export function turnTo(v: number, box: Pick<OpeningBox, "width" | "rotation">, asked: number | null): number {
  // Both ends of the first side up to half a millimetre off in x and in y, and the shown decimal.
  const slack = (Math.atan(1.5e-3 / box.width) * 180) / Math.PI + 0.05;
  const off = (from: number) => box.rotation - from - Math.round(box.rotation - from);
  const from = asked !== null && Math.abs(off(asked)) <= slack ? asked : Math.abs(off(0)) <= slack ? 0 : +box.rotation.toFixed(1);
  return +(from + Math.round(v - from)).toFixed(4);
}

/** How far from its corner a window's face is looked for, m: as the core (`planar::window_face`), then over the core's rounding of corners to the millimetre. */
const FACE_PROBES = [1e-4, 1e-3];

/**
 * The slope of the face among `faces` that the window `w` lies in, its
 * height taken at the window's corner; null off the roof. As the core finds
 * it: the face that holds a point just up its own slope from the corner, so
 * a corner on an eave of any direction finds its face (CUT-02), else (a
 * corner on a ridge) a face that has the corner on its edge. Of several,
 * the highest; of equal ones the first.
 */
export function windowSlope(faces: Iterable<[number, number, number][]>, w: Pick<RoofWindow, "x" | "y">): RoofSlope | null {
  const near: { s: RoofSlope; poly: [number, number, number][] }[] = [];
  const reach = 2 * FACE_PROBES[1];
  for (const poly of faces) {
    if (poly.length < 3) continue;
    if (minOf(poly, (p) => p[0]) > w.x + reach || maxOf(poly, (p) => p[0]) < w.x - reach) continue;
    if (minOf(poly, (p) => p[1]) > w.y + reach || maxOf(poly, (p) => p[1]) < w.y - reach) continue;
    const s = slopeOf(poly, w);
    if (s) near.push({ s, poly });
  }
  const highest = (on: typeof near) => on.reduce<RoofSlope | null>((best, { s }) => (best && s.z <= best.z + 1e-6 ? best : s), null);
  for (const d of FACE_PROBES) {
    const up = near.filter(({ s, poly }) =>
      [1, -1].some((k) => inside(poly, { x: w.x + d * (s.up.x + k * s.up.y), y: w.y + d * (s.up.y - k * s.up.x) })),
    );
    const found = highest(up.length ? up : near.filter(({ poly }) => onEdge(poly, w, d)));
    if (found) return found;
  }
  return null;
}

/** Whether `p` lies within `d` of an edge of `poly` in plan. */
function onEdge(poly: [number, number, number][], p: Point2, d: number): boolean {
  return poly.some((a, i) => {
    const b = poly[(i + 1) % poly.length];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const l2 = dx * dx + dy * dy;
    const t = l2 > 0 ? Math.max(0, Math.min(1, ((p.x - a[0]) * dx + (p.y - a[1]) * dy) / l2)) : 0;
    return Math.hypot(a[0] + t * dx - p.x, a[1] + t * dy - p.y) <= d;
  });
}

/** Every roof face of `result`, the dormers' own included unless `dormers` is false. */
export function* roofFaces(result: CalcResult | null, dormers = true): Generator<[number, number, number][]> {
  for (const part of result?.parts ?? []) for (const f of part.geometry.faces) if (dormers || !isDormerFace(f.edge)) yield f.polygon;
}

/** Plan outline of a roof window lying in the face its corner is on. */
export function windowOutline(result: CalcResult | null, w: RoofWindow): Point2[] {
  return windowOn(windowSlope(roofFaces(result), w), w);
}

/** Plan outline of a roof window laid along the eave of a face with the slope `s`; as on a level roof without one. */
export function windowOn(s: { up: Point2; tan: number } | null, w: RoofWindow): Point2[] {
  s ??= { up: { x: 0, y: 1 }, tan: 0 };
  const along = { x: s.up.y, y: -s.up.x };
  // Height runs up the slope in the roof plane; in plan it is shortened.
  const h = w.height / Math.sqrt(1 + s.tan * s.tan);
  const o = { x: w.x, y: w.y };
  return [
    o,
    { x: o.x + along.x * w.width, y: o.y + along.y * w.width },
    { x: o.x + along.x * w.width + s.up.x * h, y: o.y + along.y * w.width + s.up.y * h },
    { x: o.x + s.up.x * h, y: o.y + s.up.y * h },
  ];
}

/** True when a plan polygon turns the same way at every corner: what the 3D
 *  view can clip a roof face with (`clipConvex`). */
export function isConvex(corners: Point2[]): boolean {
  const n = corners.length;
  if (n < 3) return false;
  let sign = 0;
  for (let i = 0; i < n; i++) {
    const a = corners[i], b = corners[(i + 1) % n], c = corners[(i + 2) % n];
    const cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
    if (Math.abs(cross) < 1e-9) continue;
    if (sign === 0) sign = Math.sign(cross);
    else if (Math.sign(cross) !== sign) return false;
  }
  return sign !== 0;
}

/** Whether the core left chimney or roof opening `index` out because its
 *  outline crosses itself (`Project::problems`, MODEL-019). */
export function outlineCrosses(result: CalcResult | null, kind: OpeningKind, index: number): boolean {
  const item = kind === "hole" ? "opening" : kind;
  return (result?.problems ?? []).some((p) => p.code === "outline_crosses" && p.item === item && p.index === index);
}
