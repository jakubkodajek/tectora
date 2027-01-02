//! The drawing group: how much of each wall, and of the ridges, hips and
//! valleys of the calculated roof, lies on the drawn lines of a roof plan.
//!
//! A wall has two candidate lines on a roof plan, the wall line and the
//! eave line (the wall pushed out by its overhang; a roof plan often draws
//! only that one): the larger share counts. Roof lines are measured on
//! their plan projection. An `ok` is no proof: any drawn line along a
//! roof line counts (tile hatching), so a `warning` is the signal.
//!
//! Walls on drawn lines are no `ok` by themselves either: on a roof plan the
//! outer line is the roof edge, so walls lying on it while nothing is drawn
//! at their eave lines may have been entered there (`PAR-013`,
//! [`at_the_roof_edge`]).
//!
//! The threshold and the tolerance are starting values taken from
//! `trace_outline`'s own rule (plan A1), to be measured on real drawings.

use std::collections::BTreeMap;

use crate::geom::{Point2, signed_area};
use crate::model::{Project, SheetRole};
use crate::result::{LineKind, RoofGeometry};

use super::{CheckItem, CheckTarget, Checked, CheckedSheet, SheetFit, SheetLines, Status, round};

const GROUP: &str = "drawing";

/// Share under which a line is not on the drawing.
pub const SHARE_THRESHOLD: f64 = 0.5;
/// Smallest tolerance across a line on the sheet, mm.
pub const MIN_LINE_TOL_MM: f64 = 0.5;
/// Tolerance across a line in reality, mm (5 cm).
pub const REAL_LINE_TOL_MM: f64 = 50.0;
/// Shortest wall that is a wall, m (shorter ones are direction markers).
pub const MIN_WALL_M: f64 = 0.01;
/// Largest sheet, mm: a roof lying wholly outside the page (or 0..this
/// when the page size is not known) is off it (a wrong scale or origin),
/// and is not measured.
pub const MAX_SHEET_MM: f64 = 10_000.0;
/// Most roof plans the drawing checks read in one call.
pub const MAX_CHECKED_SHEETS: usize = 4;

/// The tolerance across a line at `scale`: 5 cm in reality, at least
/// 0.5 mm on the sheet.
pub fn line_tolerance_mm(scale: f64) -> f64 {
    (REAL_LINE_TOL_MM / scale).max(MIN_LINE_TOL_MM)
}

/// The sheet point (mm) of model point `p` (m).
pub fn to_sheet(fit: &SheetFit, p: Point2) -> [f64; 2] {
    let k = 1000.0 / fit.scale;
    [
        fit.origin_sheet_mm[0] + p.x * k,
        fit.origin_sheet_mm[1] - p.y * k,
    ]
}

/// The evidence's roof plans with a measured scale and origin, as the app
/// and `check_roof` without a `sheet` take them: index and fit. At most
/// [`MAX_CHECKED_SHEETS`]; a sheet whose numbers are out of range or whose
/// file name is empty (from a file) is left out ([`unchecked_roof_plans`] names both).
pub fn registered_roof_plans(project: &Project) -> Vec<(usize, SheetFit)> {
    fitted_roof_plans(project)
        .filter(|(_, _, ok)| *ok)
        .map(|(i, fit, _)| (i, fit))
        .take(MAX_CHECKED_SHEETS)
        .collect()
}

/// Every roof plan of the evidence with a scale and an origin: index, fit
/// and whether its numbers are in range.
fn fitted_roof_plans(project: &Project) -> impl Iterator<Item = (usize, SheetFit, bool)> + '_ {
    // Evidence over its counts is not read (`super::evidence_over_limit`).
    project
        .evidence
        .iter()
        .filter(|e| e.count_problem().is_none())
        .flat_map(|e| e.sheets.iter().enumerate())
        .filter(|(_, s)| s.role == SheetRole::RoofPlan)
        .filter_map(|(i, s)| {
            Some((
                i,
                SheetFit {
                    scale: s.scale?,
                    origin_sheet_mm: s.origin_sheet_mm?,
                },
                s.in_range() && !s.file.is_empty(),
            ))
        })
}

/// The evidence's sheets the drawing checks do not read, with the reason:
/// `no_file_name` for a sheet whose file name was nothing but control or
/// invisible characters (from a file; cleaned to nothing on load, fix-r2),
/// `out_of_range` for a sheet whose page, scale or origin is out of range
/// (from a file, ERR-005), `too_many_sheets` for a roof plan with a scale
/// and an origin past the first [`MAX_CHECKED_SHEETS`] (ERR-002).
pub fn unchecked_roof_plans(project: &Project) -> Vec<(usize, &'static str)> {
    let mut out: Vec<(usize, &'static str)> = project
        .evidence
        .iter()
        .filter(|e| e.count_problem().is_none())
        .flat_map(|e| e.sheets.iter().enumerate())
        .filter_map(|(i, s)| {
            if s.file.is_empty() {
                Some((i, "no_file_name"))
            } else if !s.in_range() {
                Some((i, "out_of_range"))
            } else {
                None
            }
        })
        .collect();
    out.extend(
        fitted_roof_plans(project)
            .filter(|(_, _, ok)| *ok)
            .skip(MAX_CHECKED_SHEETS)
            .map(|(i, _, _)| (i, "too_many_sheets")),
    );
    out.sort_by_key(|&(i, _)| i);
    out
}

/// Most pieces a wall or eave line is cut into by the other buildings;
/// past it the whole line is measured.
pub const MAX_PIECES: usize = 8;
/// Work budget (edge tests) for cutting the walls by the other buildings;
/// past it the remaining lines are measured whole (hostile files).
const CUT_BUDGET: usize = 20_000_000;

type Seg = (Point2, Point2);

/// One wall to measure: its index, its line and its eave line (model m),
/// and their pieces outside the other buildings.
struct Wall {
    part: usize,
    index: usize,
    line: Seg,
    eave: Option<Seg>,
    /// The unit normal, outwards.
    normal: [f64; 2],
    /// The overhang, m (0 without an eave line).
    overhang: f64,
    gable: bool,
    line_pieces: Vec<Seg>,
    eave_pieces: Vec<Seg>,
}

/// One building's outlines for cutting: walls and eave outline.
struct Outlines {
    part: usize,
    walls: Vec<Point2>,
    eaves: Vec<Point2>,
}

/// The walls of every part, longer than [`MIN_WALL_M`], with their eave
/// lines: each wall pushed out by its overhang, ended where it meets its
/// neighbours' pushed-out lines. Their pieces are empty ([`walls`]).
fn whole_walls(project: &Project) -> (Vec<Wall>, Vec<Outlines>) {
    let mut out = Vec::new();
    let mut outlines: Vec<Outlines> = Vec::new();
    for (pi, part) in project.parts.iter().enumerate() {
        let n = part.edges.len();
        if n < 3 {
            continue;
        }
        let pts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
        if !pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
            continue;
        }
        let ccw = signed_area(&pts) >= 0.0;
        let real: Vec<usize> = (0..n)
            .filter(|&i| seg_len(pts[i], pts[(i + 1) % n]) >= MIN_WALL_M)
            .collect();
        // The pushed-out line of wall `i`: a point on it and its direction.
        let offset = |i: usize| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let len = seg_len(a, b);
            let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
            // Outward normal: right of the direction for a ccw loop.
            let (nx, ny) = if ccw { (uy, -ux) } else { (-uy, ux) };
            let ov = part.edges[i].overhang;
            let ov = if ov.is_finite() { ov.max(0.0) } else { 0.0 };
            (
                Point2::new(a.x + nx * ov, a.y + ny * ov),
                Point2::new(b.x + nx * ov, b.y + ny * ov),
                ov,
            )
        };
        if real.len() < 3 {
            continue;
        }
        // The eave outline: where each pushed-out line meets the one before.
        let eaves: Vec<Point2> = (0..real.len())
            .map(|k| {
                let m = real.len();
                let (a, b, _) = offset(real[k]);
                let (pa, pb, _) = offset(real[(k + m - 1) % m]);
                meet((pa, pb), (a, b)).unwrap_or(a)
            })
            .collect();
        outlines.push(Outlines {
            part: pi,
            walls: real.iter().map(|&i| pts[i]).collect(),
            eaves,
        });
        for (k, &i) in real.iter().enumerate() {
            let line = (pts[i], pts[(i + 1) % n]);
            let (a, b, ov) = offset(i);
            let eave = (ov > 0.0).then(|| {
                let m = real.len();
                let prev = real[(k + m - 1) % m];
                let next = real[(k + 1) % m];
                let (pa, pb, pov) = offset(prev);
                let (na, nb, nov) = offset(next);
                let reach = 10.0 * ov.max(pov).max(nov) + 1.0;
                let start = meet((pa, pb), (a, b))
                    .filter(|q| seg_len(*q, line.0) <= reach)
                    .unwrap_or(a);
                let end = meet((a, b), (na, nb))
                    .filter(|q| seg_len(*q, line.1) <= reach)
                    .unwrap_or(b);
                (start, end)
            });
            out.push(Wall {
                part: pi,
                index: i,
                line,
                eave,
                normal: {
                    let (len, side) = (seg_len(line.0, line.1), if ccw { 1.0 } else { -1.0 });
                    let (dx, dy) = (line.1.x - line.0.x, line.1.y - line.0.y);
                    [dy / len * side, -dx / len * side]
                },
                overhang: ov,
                gable: part.edges[i].is_gable(),
                line_pieces: Vec::new(),
                eave_pieces: Vec::new(),
            });
        }
    }
    (out, outlines)
}

/// [`whole_walls`] with their pieces outside the other buildings.
fn walls(project: &Project) -> Vec<Wall> {
    let (mut out, outlines) = whole_walls(project);
    let mut budget = CUT_BUDGET;
    for w in &mut out {
        let others = || outlines.iter().filter(|o| o.part != w.part);
        let walls: Vec<&[Point2]> = others().map(|o| o.walls.as_slice()).collect();
        let eaves: Vec<&[Point2]> = others().map(|o| o.eaves.as_slice()).collect();
        w.line_pieces = outside(w.line, &walls, &mut budget);
        w.eave_pieces = w
            .eave
            .map_or_else(Vec::new, |e| outside(e, &eaves, &mut budget));
    }
    out
}

/// How far the roof edge of building `part` (of the whole job for `None`)
/// reaches past its walls, both ends together, m: along x and along y.
/// `None` without a wall.
pub(crate) fn overhang_past_walls(project: &Project, part: Option<usize>) -> Option<[f64; 2]> {
    let (walls, _) = whole_walls(project);
    let mine = || walls.iter().filter(|w| part.is_none_or(|p| p == w.part));
    let size = |points: &mut dyn Iterator<Item = Point2>| {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in points {
            for (k, v) in [p.x, p.y].into_iter().enumerate() {
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
        [hi[0] - lo[0], hi[1] - lo[1]]
    };
    let line = size(&mut mine().flat_map(|w| [w.line.0, w.line.1]));
    let edge = size(&mut mine().flat_map(|w| {
        let (a, b) = w.eave.unwrap_or(w.line);
        [a, b]
    }));
    let past = [edge[0] - line[0], edge[1] - line[1]];
    past.iter().all(|v| v.is_finite()).then_some(past)
}

/// The pieces of `seg` outside every polygon of `polys` (a point on a
/// polygon's edge is inside), each at least [`MIN_WALL_M`] long. The whole
/// segment when it would be cut into more than [`MAX_PIECES`] or the work
/// `budget` runs out.
fn outside(seg: Seg, polys: &[&[Point2]], budget: &mut usize) -> Vec<Seg> {
    let whole = vec![seg];
    let (a, b) = seg;
    let len = seg_len(a, b);
    if !(len.is_finite() && len > 0.0) {
        return whole;
    }
    let near = |poly: &&&[Point2]| {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in poly.iter() {
            lo = [lo[0].min(p.x), lo[1].min(p.y)];
            hi = [hi[0].max(p.x), hi[1].max(p.y)];
        }
        a.x.min(b.x) <= hi[0] + EPS
            && a.x.max(b.x) >= lo[0] - EPS
            && a.y.min(b.y) <= hi[1] + EPS
            && a.y.max(b.y) >= lo[1] - EPS
    };
    let polys: Vec<&&[Point2]> = polys.iter().filter(|p| p.len() >= 3).filter(near).collect();
    if polys.is_empty() {
        return whole;
    }
    let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
    let along = |p: Point2| ((p.x - a.x) * ux + (p.y - a.y) * uy) / len;
    let across = |p: Point2| ((p.x - a.x) * uy - (p.y - a.y) * ux).abs();
    // Where the segment may enter or leave a polygon: its crossings with
    // the edges and the vertices on it.
    let mut ts = vec![0.0, 1.0];
    for poly in &polys {
        let n = poly.len();
        if *budget < n {
            return whole;
        }
        *budget -= n;
        for j in 0..n {
            let (p, q) = (poly[j], poly[(j + 1) % n]);
            if across(p) <= EPS {
                ts.push(along(p));
            }
            if let Some(x) = meet((a, b), (p, q)) {
                let on_edge = {
                    let l = seg_len(p, q);
                    let t = ((x.x - p.x) * (q.x - p.x) + (x.y - p.y) * (q.y - p.y)) / (l * l);
                    (-1e-9..=1.0 + 1e-9).contains(&t)
                };
                if on_edge {
                    ts.push(along(x));
                }
            }
        }
    }
    let mut ts: Vec<f64> = ts
        .into_iter()
        .filter(|t| t.is_finite())
        .map(|t| t.clamp(0.0, 1.0))
        .collect();
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() * len < 1e-6);
    let at = |t: f64| Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
    let mut pieces: Vec<(f64, f64)> = Vec::new();
    for pair in ts.windows(2) {
        let (t0, t1) = (pair[0], pair[1]);
        let mid = at(0.5 * (t0 + t1));
        let work: usize = polys.iter().map(|p| p.len()).sum();
        if *budget < work {
            return whole;
        }
        *budget -= work;
        if polys.iter().any(|p| inside_or_on(mid, p)) {
            continue;
        }
        match pieces.last_mut() {
            Some(last) if (last.1 - t0).abs() * len < 1e-6 => last.1 = t1,
            _ => pieces.push((t0, t1)),
        }
    }
    let pieces: Vec<Seg> = pieces
        .into_iter()
        .filter(|(t0, t1)| (t1 - t0) * len >= MIN_WALL_M)
        .map(|(t0, t1)| (at(t0), at(t1)))
        .collect();
    if pieces.len() > MAX_PIECES {
        return whole;
    }
    pieces
}

/// Distance under which a point is on a line, m.
const EPS: f64 = 1e-6;

/// Whether `p` lies inside `poly` or on one of its edges.
fn inside_or_on(p: Point2, poly: &[Point2]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for j in 0..n {
        let (u, v) = (poly[j], poly[(j + 1) % n]);
        // On the edge.
        let (dx, dy) = (v.x - u.x, v.y - u.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((p.x - u.x) * dx + (p.y - u.y) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if (p.x - (u.x + t * dx)).hypot(p.y - (u.y + t * dy)) <= EPS {
            return true;
        }
        if (u.y > p.y) != (v.y > p.y) && p.x < u.x + (p.y - u.y) / (v.y - u.y) * (v.x - u.x) {
            inside = !inside;
        }
    }
    inside
}

fn seg_len(a: Point2, b: Point2) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

/// Where the lines through `p` and `q` meet; none when (nearly) parallel.
fn meet(p: (Point2, Point2), q: (Point2, Point2)) -> Option<Point2> {
    let (d1x, d1y) = (p.1.x - p.0.x, p.1.y - p.0.y);
    let (d2x, d2y) = (q.1.x - q.0.x, q.1.y - q.0.y);
    let den = d1x * d2y - d1y * d2x;
    let scale = d1x.hypot(d1y) * d2x.hypot(d2y);
    // Also refused when `den` is no number.
    if den.abs().partial_cmp(&(1e-9 * scale)) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let t = ((q.0.x - p.0.x) * d2y - (q.0.y - p.0.y) * d2x) / den;
    let r = Point2::new(p.0.x + t * d1x, p.0.y + t * d1y);
    (r.x.is_finite() && r.y.is_finite()).then_some(r)
}

/// The ridges, hips and valleys of every part, plan ends and part.
fn roof_lines(geos: &[RoofGeometry]) -> Vec<(usize, LineKind, Point2, Point2)> {
    geos.iter()
        .enumerate()
        .flat_map(|(pi, g)| {
            g.lines
                .iter()
                .filter(|l| matches!(l.kind, LineKind::Ridge | LineKind::Hip | LineKind::Valley))
                .map(move |l| {
                    (
                        pi,
                        l.kind,
                        Point2::new(l.a[0], l.a[1]),
                        Point2::new(l.b[0], l.b[1]),
                    )
                })
        })
        .filter(|(_, _, a, b)| {
            [a.x, a.y, b.x, b.y].iter().all(|v| v.is_finite()) && seg_len(*a, *b) >= MIN_WALL_M
        })
        .collect()
}

fn kind_name(k: LineKind) -> &'static str {
    match k {
        LineKind::Ridge => "ridge",
        LineKind::Hip => "hip",
        _ => "valley",
    }
}

/// The share `lines` gives a model segment, clamped to 0..=1 (anything
/// that is no number is 0).
fn share(lines: &dyn super::DrawnLines, fit: &SheetFit, a: Point2, b: Point2, tol: f64) -> f64 {
    let s = lines.share(to_sheet(fit, a), to_sheet(fit, b), tol);
    if s.is_finite() {
        s.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The share of `pieces` on the drawing, weighted by length (0 for none).
fn pieces_share(lines: &dyn super::DrawnLines, fit: &SheetFit, pieces: &[Seg], tol: f64) -> f64 {
    let (mut on, mut total) = (0.0, 0.0);
    for &(a, b) in pieces {
        let len = seg_len(a, b);
        on += share(lines, fit, a, b, tol) * len;
        total += len;
    }
    if total > 0.0 { on / total } else { 0.0 }
}

pub(super) fn items(
    project: &Project,
    geos: Option<&[RoofGeometry]>,
    sheets: &[(usize, SheetFit, SheetLines)],
    no_sheet: &'static str,
    out: &mut Vec<CheckItem>,
    checked: &mut Checked,
) {
    let one = |reason: &'static str, sheet: Option<usize>| CheckItem {
        target: sheet.map(|s| CheckTarget {
            sheet: Some(s),
            ..Default::default()
        }),
        ..CheckItem::cannot("drawing_not_checked", GROUP, reason)
    };
    let ev_sheets = project.evidence.as_ref().map(|e| e.sheets.as_slice());
    // The roof plans not read, each said (ERR-002, ERR-005).
    for (idx, reason) in unchecked_roof_plans(project) {
        out.push(CheckItem {
            file: ev_sheets.and_then(|s| s.get(idx)).map(|s| s.file.clone()),
            ..one(reason, Some(idx))
        });
    }
    if sheets.is_empty() {
        out.push(one(no_sheet, None));
        return;
    }
    let walls = walls(project);
    let lines = geos.map(roof_lines).unwrap_or_default();
    for (idx, fit, sheet_lines) in sheets.iter().take(MAX_CHECKED_SHEETS) {
        let idx = *idx;
        let known = ev_sheets.and_then(|s| s.get(idx));
        checked.sheets.push(CheckedSheet {
            sheet: idx,
            file: known.map(|s| s.file.clone()),
            page: known.map(|s| s.page),
            lines_read: matches!(sheet_lines, SheetLines::Lines(_)),
        });
        let lines_of = match sheet_lines {
            SheetLines::Unavailable(reason) => {
                out.push(one(reason, Some(idx)));
                continue;
            }
            SheetLines::Lines(l) => *l,
        };
        if !(fit.scale.is_finite()
            && fit.scale > 0.0
            && fit.origin_sheet_mm.iter().all(|v| v.is_finite()))
        {
            out.push(one("roof_off_sheet", Some(idx)));
            continue;
        }
        if off_sheet(fit, lines_of.page_mm(), &walls, &lines) {
            out.push(one("roof_off_sheet", Some(idx)));
            continue;
        }
        let tol = line_tolerance_mm(fit.scale);
        // Only a sheet the evidence calls a roof plan: on a floor plan the
        // outer line is the wall.
        let roof_plan = known.is_some_and(|s| s.role == SheetRole::RoofPlan);
        let tol_m = tol * fit.scale / 1000.0;
        let mut measured: Vec<Measured> = Vec::new();
        for (place, w) in walls.iter().enumerate() {
            if w.line_pieces.is_empty() && w.eave_pieces.is_empty() {
                // Wholly under the other buildings (MATH-001).
                continue;
            }
            let on_wall = pieces_share(lines_of, fit, &w.line_pieces, tol);
            let on_eave = pieces_share(lines_of, fit, &w.eave_pieces, tol);
            measured.push(Measured {
                wall: place,
                on_wall,
                on_eave,
            });
            let (actual, on) = if on_eave > on_wall {
                (on_eave, "eave")
            } else {
                (on_wall, "wall")
            };
            // The status follows the printed share (MATH-004).
            let actual = round(actual, 2);
            out.push(CheckItem {
                target: Some(CheckTarget {
                    part: Some(w.part),
                    wall: Some(w.index),
                    sheet: Some(idx),
                    ..Default::default()
                }),
                actual: Some(actual),
                threshold: Some(SHARE_THRESHOLD),
                on: Some(on),
                unit: Some("share"),
                ..CheckItem::new("outline_on_drawing", GROUP, status(actual))
            });
        }
        if geos.is_none() {
            out.push(one("not_calculated", Some(idx)));
            continue;
        }
        // Per building: its roof lines on the drawing and in all, m, each
        // looked for as far off as walls at the roof edge push it.
        let mut roof_of: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        let mut pushed: BTreeMap<usize, f64> = BTreeMap::new();
        for kind in [LineKind::Ridge, LineKind::Hip, LineKind::Valley] {
            let of_kind: Vec<_> = lines.iter().filter(|l| l.1 == kind).collect();
            if of_kind.is_empty() {
                continue;
            }
            let (mut on, mut total, mut below) = (0.0, 0.0, Vec::new());
            for &&(pi, _, a, b) in &of_kind {
                let len = seg_len(a, b);
                let s = share(lines_of, fit, a, b, tol);
                on += s * len;
                total += len;
                if roof_plan {
                    let by = *(pushed.entry(pi))
                        .or_insert_with(|| project.parts.get(pi).map_or(0.0, roof_lines_pushed));
                    let near = if by > 0.0 {
                        share(lines_of, fit, a, b, tol + by * 1000.0 / fit.scale)
                    } else {
                        s
                    };
                    let of_part = roof_of.entry(pi).or_default();
                    of_part.0 += near * len;
                    of_part.1 += len;
                }
                let s = round(s, 2);
                if s < SHARE_THRESHOLD {
                    below.push(CheckItem {
                        detail: Some(kind_name(kind).into()),
                        target: Some(CheckTarget {
                            part: Some(pi),
                            sheet: Some(idx),
                            ..Default::default()
                        }),
                        actual: Some(s),
                        threshold: Some(SHARE_THRESHOLD),
                        a: Some([round(a.x, 2), round(a.y, 2)]),
                        b: Some([round(b.x, 2), round(b.y, 2)]),
                        length: Some(round(len, 2)),
                        unit: Some("share"),
                        ..CheckItem::new("roof_line_on_drawing", GROUP, Status::Warning)
                    });
                }
            }
            let actual = round(if total > 0.0 { on / total } else { 0.0 }, 2);
            // The status follows the printed share (MATH-004); each line
            // under the threshold is its own warning below.
            out.push(CheckItem {
                detail: Some(kind_name(kind).into()),
                target: Some(CheckTarget {
                    sheet: Some(idx),
                    ..Default::default()
                }),
                actual: Some(actual),
                threshold: Some(SHARE_THRESHOLD),
                lines: Some(of_kind.len()),
                below: Some(below.len()),
                unit: Some("share"),
                ..CheckItem::new("roof_lines_on_drawing", GROUP, status(actual))
            });
            out.extend(below);
        }
        if roof_plan {
            let sheet = Sheet {
                index: idx,
                lines: lines_of,
                fit,
                tol_m,
            };
            at_the_roof_edge(&sheet, project, &walls, &lines, &measured, &roof_of, out);
        }
    }
}

/// How the `detail` of `walls_on_roof_edge` begins.
pub const WALLS_ON_ROOF_EDGE: &str = "on a roof plan the outer drawn line is the roof edge: these walls lie on a drawn line and have an overhang, so they may have been entered at the roof edge and the roof is then bigger by the overhang.";

/// How it goes on when the drawn roof lines end on the walls' line.
const ROOF_LINES_END: &str =
    " The drawn ridges, hips or valleys end on this line, so it is the roof edge.";

/// What it says to do.
const MOVE_THEM_IN: &str = " Where the drawn line is the roof edge, move the walls in by their overhang (ridges and hips that lie beside the drawn ones can come from the same mistake); where the sheet says that it is the wall line, leave them and say so in the notes";

/// How the `detail` of `overhang_off_drawing` begins, before the distances.
pub const OVERHANG_OFF_DRAWING: &str = "these walls lie on drawn lines and the drawn roof edge is not at their overhang: check the overhang on the drawing and leave the walls where they are";

/// The nearest line outside a wall taken for a roof edge where no roof line
/// ends on it, m: a line nearer than this is a gutter's or a fascia's.
pub const MIN_DRAWN_OVERHANG_M: f64 = 0.25;
/// The farthest line outside a wall that is looked for, m: beyond it lie
/// other buildings and the frame.
pub const MAX_DRAWN_OVERHANG_M: f64 = 2.0;
/// Most walls of a sheet that are judged by what is drawn around them, the
/// longest first: each asks some three hundred shares of the drawing.
const MAX_SEARCHED_WALLS: usize = 60;
/// Most walls whose distance a `detail` names.
const MAX_NAMED_WALLS: usize = 8;
/// How far inside the walls a roof line has to be drawn to tell where it
/// ends, m.
const INSIDE_M: f64 = 1.0;
/// Just past a line, mm on the sheet: a roof line that runs on is drawn
/// there, the extension line of a dimension keeps a gap.
const JUST_PAST_MM: [f64; 2] = [0.4, 0.9];
/// The share of a roof line's way outside the walls that has to be drawn.
const RUNS_ON: f64 = 0.75;
/// How far past an eave wall the edge of a flush gable has to run, m.
const VERGE_M: f64 = 0.4;
/// Distance under which a calculated roof line ends on the roof edge, m.
const ENDS_ON_M: f64 = 0.02;

/// A wall with the shares of its wall line and of its eave line on the
/// drawing.
struct Measured {
    /// Its place among the walls.
    wall: usize,
    on_wall: f64,
    on_eave: f64,
}

/// A sheet whose lines are asked for, and the tolerance across a line in m.
struct Sheet<'a> {
    index: usize,
    lines: &'a dyn super::DrawnLines,
    fit: &'a SheetFit,
    tol_m: f64,
}

impl Sheet<'_> {
    /// Whether at least half of `pieces` lies on drawn lines.
    fn drawn(&self, pieces: &[Seg]) -> bool {
        let tol = self.tol_m * 1000.0 / self.fit.scale;
        on(pieces_share(self.lines, self.fit, pieces, tol))
    }

    /// The share of `seg` on lines at most `tol_m` beside it.
    fn part_drawn(&self, seg: Seg, tol_m: f64) -> f64 {
        let tol = tol_m * 1000.0 / self.fit.scale;
        share(self.lines, self.fit, seg.0, seg.1, tol)
    }

    /// Whether the line from `p` along `u` is drawn just past `p`.
    fn just_past(&self, p: Point2, u: [f64; 2], tol_m: f64) -> bool {
        let m = JUST_PAST_MM.map(|mm| mm * self.fit.scale / 1000.0);
        self.part_drawn((ahead(p, u, m[0]), ahead(p, u, m[1])), tol_m) >= 0.7
    }

    /// The distances outside a wall that are looked at, m: bands as wide as
    /// the tolerance that just overlap and cover all from the wall's own
    /// band to [`MAX_DRAWN_OVERHANG_M`], that distance itself too.
    fn distances(&self) -> Vec<f64> {
        let first = 2.01 * self.tol_m;
        let last = (MAX_DRAWN_OVERHANG_M - 0.95 * self.tol_m).max(first);
        let steps = ((last - first) / (1.9 * self.tol_m))
            .ceil()
            .clamp(1.0, 100.0) as usize;
        (0..=steps)
            .map(|k| first + (last - first) * k as f64 / steps as f64)
            .collect()
    }

    /// The line along wall `w` in the band `d` m outside it, measured by the
    /// bands beside that one that hold it as well.
    fn line_at(&self, w: &Wall, d: f64) -> Option<Line> {
        let step = 0.25 * self.tol_m;
        let holds: Vec<i32> = (-4..=4)
            .filter(|&j| self.drawn(&moved_out(w, d + step * f64::from(j))))
            .collect();
        let (first, last) = (*holds.first()?, *holds.last()?);
        // The line lies one tolerance from the last band that holds it.
        let off = if last == 4 { first + 4 } else { last - 4 };
        holds.contains(&0).then_some(Line {
            at: d + step * f64::from(off),
            give: step,
        })
    }
}

/// A line drawn along a wall: its distance and how exact that is, m.
#[derive(Clone, Copy, Default)]
struct Line {
    at: f64,
    give: f64,
}

/// The share as it is printed reaches the threshold (MATH-004).
fn on(share: f64) -> bool {
    round(share, 2) >= SHARE_THRESHOLD
}

fn length_of(pieces: &[Seg]) -> f64 {
    pieces.iter().map(|(a, b)| seg_len(*a, *b)).sum()
}

fn ahead(p: Point2, u: [f64; 2], by: f64) -> Point2 {
    Point2::new(p.x + u[0] * by, p.y + u[1] * by)
}

/// The unit direction from `a` to `b`.
fn towards(a: Point2, b: Point2) -> [f64; 2] {
    let len = seg_len(a, b);
    [(b.x - a.x) / len, (b.y - a.y) / len]
}

fn dot(u: [f64; 2], v: [f64; 2]) -> f64 {
    u[0] * v[0] + u[1] * v[1]
}

/// Wall `w`'s line moved `out` m outwards.
fn line_out(w: &Wall, out: f64) -> Seg {
    (
        ahead(w.line.0, w.normal, out),
        ahead(w.line.1, w.normal, out),
    )
}

/// The pieces of wall `w`'s line moved `out` m outwards.
fn moved_out(w: &Wall, out: f64) -> Vec<Seg> {
    (w.line_pieces.iter())
        .map(|&(p, q)| (ahead(p, w.normal, out), ahead(q, w.normal, out)))
        .collect()
}

/// How far the roof edge of wall `w` runs past its two ends, m. `None` at an
/// end where it does not (a recess, a neighbour with no overhang that can be
/// told, a wall in line) or where the corner lies in another building.
fn past_the_ends(w: &Wall, tol_m: f64) -> [Option<f64>; 2] {
    let Some(eave) = w.eave else {
        return [None, None];
    };
    let u = towards(w.line.0, w.line.1);
    let past = |foot: Point2, corner: Point2, way: f64| {
        let past = dot([corner.x - foot.x, corner.y - foot.y], u) * way;
        (past > tol_m + EPS && ends_at(&w.eave_pieces, corner)).then_some(past)
    };
    [past(w.line.0, eave.0, -1.0), past(w.line.1, eave.1, 1.0)]
}

/// Whether a line `out` m outside wall `w` is drawn `by` m past its ends,
/// all but `left` of it; at no end to judge by, `None`.
fn drawn_past(sheet: &Sheet, w: &Wall, out: f64, by: [Option<f64>; 2], left: f64) -> Option<bool> {
    let u = towards(w.line.0, w.line.1);
    let end = |foot: Point2, by: Option<f64>, way: f64| {
        let at = ahead(foot, w.normal, out);
        by.map(|by| sheet.part_drawn((at, ahead(at, u, by * way)), sheet.tol_m) >= 1.0 - left)
    };
    let ends = [end(w.line.0, by[0], -1.0), end(w.line.1, by[1], 1.0)];
    let known: Vec<bool> = ends.into_iter().flatten().collect();
    (!known.is_empty()).then(|| known.iter().all(|&e| e))
}

/// Whether one of `pieces` ends at `p`.
fn ends_at(pieces: &[Seg], p: Point2) -> bool {
    (pieces.iter()).any(|(a, b)| seg_len(*a, p).min(seg_len(*b, p)) < 1e-4)
}

/// How far walls entered at the roof edge can push a ridge, hip or valley of
/// `part` off its place, m. Over a fixed point the plane of an eave with
/// pitch `p` and overhang `o` rises by `o tan p`, and where two planes meet
/// moves by the difference of their rises over the difference of their
/// slopes, which is at least the steeper one's for walls at a right angle or
/// facing each other (an obtuse corner can push a hip farther; it then
/// counts as not drawn). Nothing for equal pitches and overhangs.
fn roof_lines_pushed(part: &crate::model::RoofPart) -> f64 {
    let mut planes: Vec<(f64, f64)> = (part.edges.iter())
        .filter(|e| !e.is_gable() && e.pitch_deg > 0.0 && e.overhang.is_finite())
        .map(|e| (e.overhang.max(0.0), e.pitch_deg.to_radians().tan()))
        .filter(|(_, t)| t.is_finite() && *t > 0.0)
        .collect();
    planes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    planes.dedup();
    planes.truncate(50);
    let mut most = 0.0_f64;
    for (i, &(o, t)) in planes.iter().enumerate() {
        for &(p, u) in &planes[i + 1..] {
            most = most.max((o * t - p * u).abs() / t.max(u));
        }
    }
    most
}

/// The place in `walls` of the wall before and of the wall after each wall
/// in its building.
fn neighbours(walls: &[Wall]) -> Vec<[usize; 2]> {
    let mut out = Vec::new();
    while out.len() < walls.len() {
        let from = out.len();
        let n = (walls[from..].iter())
            .take_while(|w| w.part == walls[from].part)
            .count();
        out.extend((0..n).map(|k| [from + (k + n - 1) % n, from + (k + 1) % n]));
    }
    out
}

/// Where the drawn roof lines end that run to a wall.
#[derive(Clone, Copy, PartialEq)]
enum Ends {
    /// On the wall's own line: the wall lies on the roof edge.
    On,
    /// Outside it.
    Outside,
}

/// A drawn roof line looked at from the walls outwards: where it ends, and
/// at which of [`Sheet::distances`] it is drawn up to.
struct Run {
    ends: Ends,
    up_to: Vec<bool>,
}

/// Where the drawn hip or valley ends that the calculation runs to the
/// corner of the walls `v` and `w`; `line` is the calculated one, its end at
/// the corner of the roof first. None when it is not drawn.
fn corner_run(sheet: &Sheet, v: &Wall, w: &Wall, line: Seg, distances: &[f64]) -> Option<Run> {
    let tol = sheet.tol_m;
    let u = towards(line.1, line.0);
    let back = INSIDE_M.min(0.5 * seg_len(line.0, line.1));
    let corner = |out: f64| meet(line_out(v, out), line_out(w, out));
    let at = corner(0.0)?;
    let inside = on(sheet.part_drawn((ahead(at, u, -back), at), tol));
    // The calculated line itself, outside the walls: right walls with
    // overhangs that differ do not send it over their corner.
    let past = seg_len(at, line.0);
    let as_calculated =
        past > 2.0 * tol && sheet.part_drawn((ahead(line.0, u, -past), line.0), tol) >= RUNS_ON;
    let up_to: Vec<bool> = (distances.iter())
        .map(|&d| {
            corner(d).is_some_and(|c| {
                let long = seg_len(at, c);
                let whole = sheet.part_drawn((ahead(c, u, -long), c), tol) >= RUNS_ON;
                reaches(sheet, c, u, long / d, tol) && whole
            })
        })
        .collect();
    // Overhangs that differ put the corner on neither: the line just goes on.
    let goes_on = sheet.part_drawn((at, ahead(at, u, 2.5 * tol)), tol) >= RUNS_ON && inside;
    let (ends, drawn) = if as_calculated || goes_on || up_to.contains(&true) {
        (Ends::Outside, true)
    } else {
        (Ends::On, inside)
    };
    drawn.then_some(Run { ends, up_to })
}

/// Whether the line that comes along `u` is drawn up to `c`, to the
/// tolerance across the edge there; `slant` is its length per distance from
/// the wall.
fn reaches(sheet: &Sheet, c: Point2, u: [f64; 2], slant: f64, tol: f64) -> bool {
    let t = sheet.tol_m * slant;
    sheet.part_drawn((ahead(c, u, -3.0 * t), ahead(c, u, -t)), tol) >= 0.6
}

/// Where the drawn ridge ends that the calculation runs over the gable wall
/// `w`; `line` is the calculated one, its end at the gable first. `pushed`
/// is how far the mistake can move it aside.
fn ridge_run(sheet: &Sheet, w: &Wall, line: Seg, pushed: f64, distances: &[f64]) -> Option<Run> {
    let tol = sheet.tol_m + pushed;
    let u = towards(line.1, line.0);
    let slant = 1.0 / dot(u, w.normal);
    let at = meet(line, w.line)?;
    let back = INSIDE_M.min(0.5 * seg_len(line.0, line.1));
    let inside = on(sheet.part_drawn((ahead(at, u, -back), at), tol));
    let runs = sheet.just_past(at, u, tol);
    let up_to: Vec<bool> = (distances.iter())
        .map(|&d| {
            let c = ahead(at, u, d * slant);
            let whole = sheet.part_drawn((at, c), tol) >= RUNS_ON;
            reaches(sheet, c, u, slant, tol) && whole && runs
        })
        .collect();
    let ends = if runs { Ends::Outside } else { Ends::On };
    inside.then_some(Run { ends, up_to })
}

/// What is drawn of the edge of a gable where it meets an eave wall.
struct Verge {
    /// It is drawn beside the wall and runs on past the eave wall.
    runs_on: bool,
    /// It is drawn beside the wall and ends at the eave wall's line.
    ends: bool,
    /// It runs on past it as far as an eave does ([`VERGE_M`]).
    to_an_eave: bool,
}

/// The edge of the gable `v`, drawn `out` m outside it, at the wall `w`
/// beside it.
fn verge(sheet: &Sheet, v: &Wall, w: &Wall, out: f64) -> Option<Verge> {
    let at = meet(line_out(v, out), w.line)?;
    let mut u = towards(v.line.0, v.line.1);
    if dot(u, w.normal) < 0.0 {
        u = [-u[0], -u[1]];
    }
    let slant = 1.0 / dot(u, w.normal);
    if !slant.is_finite() || slant > 2.0 {
        return None;
    }
    let tol = sheet.tol_m;
    let back = INSIDE_M.min(0.5 * seg_len(v.line.0, v.line.1));
    let beside = on(sheet.part_drawn((ahead(at, u, -back), at), tol));
    let past = sheet.just_past(at, u, tol);
    let far = sheet.part_drawn((at, ahead(at, u, VERGE_M * slant)), tol) >= 0.9;
    Some(Verge {
        runs_on: beside && past,
        ends: beside && !past,
        to_an_eave: beside && past && far,
    })
}

/// What the drawing says around one wall.
#[derive(Clone, Default)]
struct Around {
    /// Whether it was looked at ([`MAX_SEARCHED_WALLS`]).
    searched: bool,
    /// The lines along it, by distance looked at.
    along: Vec<Option<Line>>,
    /// Which of them also run past its ends.
    past: Vec<bool>,
    /// How many drawn roof lines end on it, and outside it.
    votes: [usize; 2],
    ends: Option<Ends>,
    /// The roof edge its roof lines end on.
    edge: Option<Line>,
}

impl Around {
    fn decided(&self) -> Option<Ends> {
        match self.votes[0].cmp(&self.votes[1]) {
            std::cmp::Ordering::Greater => Some(Ends::On),
            std::cmp::Ordering::Less => Some(Ends::Outside),
            std::cmp::Ordering::Equal => None,
        }
    }

    /// A roof line that runs to it ends as `run` says.
    fn count(&mut self, run: &Run) {
        self.votes[usize::from(run.ends == Ends::Outside)] += 1;
        let up_to = (self.along.iter().zip(&run.up_to)).filter(|(_, up)| **up);
        self.edge = self.edge.or(up_to.filter_map(|(l, _)| *l).next_back());
    }

    /// The nearest line outside it that is no gutter's, and where `corners`
    /// runs past its ends as well.
    fn line(&self, corners: bool) -> Option<Line> {
        (self.along.iter().zip(&self.past))
            .filter(|(_, past)| **past || !corners)
            .filter_map(|(l, _)| *l)
            .find(|l| l.at > MIN_DRAWN_OVERHANG_M - 0.5 * l.give)
    }
}

/// The calculated line of one of `kinds` of building `part` with one end
/// where `end` holds, that end first.
fn calculated(
    lines: &[(usize, LineKind, Point2, Point2)],
    part: usize,
    kinds: &[LineKind],
    end: &dyn Fn(Point2) -> bool,
) -> Option<Seg> {
    (lines.iter())
        .filter(|l| l.0 == part && kinds.contains(&l.1))
        .find_map(|l| match (end(l.2), end(l.3)) {
            (true, false) => Some((l.2, l.3)),
            (false, true) => Some((l.3, l.2)),
            _ => None,
        })
}

/// Looks around `walls` (`PAR-013`). Every share is asked whatever the
/// others are (the caller may only record them).
fn around(
    sheet: &Sheet,
    project: &Project,
    walls: &[Wall],
    lines: &[(usize, LineKind, Point2, Point2)],
) -> Vec<Around> {
    let distances = sheet.distances();
    let beside = neighbours(walls);
    let mut out = vec![Around::default(); walls.len()];
    let mut longest: Vec<usize> = (0..walls.len())
        .filter(|&k| !walls[k].line_pieces.is_empty())
        .collect();
    longest.sort_by(|&a, &b| {
        length_of(&walls[b].line_pieces).total_cmp(&length_of(&walls[a].line_pieces))
    });
    longest.truncate(MAX_SEARCHED_WALLS);
    for &k in &longest {
        let w = &walls[k];
        // Only a little way: how far the neighbour's overhang goes is not
        // known from what was entered.
        let short = 2.0 * sheet.tol_m;
        let by = past_the_ends(w, sheet.tol_m).map(|p| p.map(|p| p.min(short)));
        out[k].searched = true;
        for &d in &distances {
            out[k].along.push(sheet.line_at(w, d));
            let past = drawn_past(sheet, w, d, by, 0.5);
            out[k].past.push(past == Some(true));
        }
    }
    corners_around(sheet, walls, &beside, lines, &longest, &distances, &mut out);
    // Ridges at the gables.
    for &k in longest.iter().filter(|&&k| walls[k].gable) {
        let w = &walls[k];
        let pieces = if w.eave.is_some() {
            &w.eave_pieces
        } else {
            &w.line_pieces
        };
        let near = |p: Point2| {
            pieces.iter().any(|&(a, b)| {
                let (u, to) = (towards(a, b), [p.x - a.x, p.y - a.y]);
                let off = to[0] * u[1] - to[1] * u[0];
                (0.0..=seg_len(a, b)).contains(&dot(to, u)) && off.abs() <= ENDS_ON_M
            })
        };
        let Some(l) = calculated(lines, w.part, &[LineKind::Ridge], &near) else {
            continue;
        };
        if dot(towards(l.1, l.0), w.normal) < 0.5 {
            continue;
        }
        let pushed = project.parts.get(w.part).map_or(0.0, roof_lines_pushed);
        if let Some(run) = ridge_run(sheet, w, l, pushed, &distances) {
            out[k].count(&run);
        }
    }
    verges_around(sheet, walls, &beside, &longest, &distances, &mut out);
    for a in &mut out {
        a.ends = a.decided();
    }
    // A wall no roof line runs to follows the others of its building where
    // these agree.
    let known: Vec<(usize, Option<Ends>)> = (walls.iter().zip(&out))
        .map(|(w, a)| (w.part, a.ends))
        .collect();
    for (w, a) in walls.iter().zip(&mut out) {
        if a.votes == [0, 0] {
            let mut of_part = (known.iter())
                .filter(|(part, _)| *part == w.part)
                .filter_map(|k| k.1);
            let first = of_part.next();
            a.ends = first
                .filter(|&f| of_part.all(|e| e == f))
                .filter(|&f| f == Ends::On || a.line(true).is_some());
        }
        if a.ends == Some(Ends::Outside) && a.edge.is_none() {
            // An eave between gables: the nearest line outside it.
            a.edge = a.along.iter().copied().flatten().next();
        }
    }
    out
}

/// [`around`] for the hips and valleys, at the corner before each wall.
fn corners_around(
    sheet: &Sheet,
    walls: &[Wall],
    beside: &[[usize; 2]],
    lines: &[(usize, LineKind, Point2, Point2)],
    longest: &[usize],
    distances: &[f64],
    out: &mut [Around],
) {
    for &k in longest {
        let (v, w) = (&walls[beside[k][0]], &walls[k]);
        let roof = meet(line_out(v, v.overhang), line_out(w, w.overhang));
        let (Some(roof), Some(at)) = (roof, meet(v.line, w.line)) else {
            continue;
        };
        // Not where another building covers the corner.
        let seen = |w: &Wall| {
            ends_at(&w.line_pieces, at) && (w.eave.is_none() || ends_at(&w.eave_pieces, roof))
        };
        if !seen(v) || !seen(w) {
            continue;
        }
        let near = |p: Point2| seg_len(p, roof) <= ENDS_ON_M;
        let kinds = [LineKind::Hip, LineKind::Valley];
        let Some(l) = calculated(lines, w.part, &kinds, &near) else {
            continue;
        };
        if let Some(run) = corner_run(sheet, v, w, l, distances) {
            out[beside[k][0]].count(&run);
            out[k].count(&run);
        }
    }
}

/// [`around`] for the edges of the gables where they meet the eaves: an eave
/// lies where the edge of the gable beside it ends.
fn verges_around(
    sheet: &Sheet,
    walls: &[Wall],
    beside: &[[usize; 2]],
    longest: &[usize],
    distances: &[f64],
    out: &mut [Around],
) {
    let by_ridge: Vec<Option<Ends>> = out.iter().map(Around::decided).collect();
    for &k in longest.iter().filter(|&&k| !walls[k].gable) {
        let w = &walls[k];
        let mut flush: Vec<bool> = Vec::new();
        for g in beside[k] {
            let v = &walls[g];
            if !v.gable {
                continue;
            }
            let own = out[g].edge.map_or(v.overhang, |l| l.at);
            let nearest = (distances.iter().enumerate())
                .min_by(|a, b| (a.1 - own).abs().total_cmp(&(b.1 - own).abs()))
                .map(|(i, _)| i);
            let mut to_an_eave = false;
            // Every distance is asked for; the gable's own is used.
            for d in [0.0, 0.9 * sheet.tol_m] {
                to_an_eave |= verge(sheet, v, w, d).is_some_and(|t| t.to_an_eave);
            }
            for (i, &d) in distances.iter().enumerate() {
                let Some(there) = verge(sheet, v, w, d) else {
                    continue;
                };
                to_an_eave |= d < MIN_DRAWN_OVERHANG_M && there.to_an_eave;
                if by_ridge[g] == Some(Ends::Outside) && Some(i) == nearest {
                    out[k].votes[1] += usize::from(there.runs_on);
                    out[k].votes[0] += usize::from(there.ends);
                }
            }
            if by_ridge[g] != Some(Ends::Outside) {
                flush.push(to_an_eave);
            }
        }
        // At both ends: the dimensions of one side can pass for one. And to a
        // line there.
        let meets = out[k].line(false).is_some();
        if meets && !flush.is_empty() && flush.iter().all(|&f| f) {
            out[k].votes[1] += flush.len();
        }
    }
}

/// A wall of the message: index, the line drawn for it and its overhang, m.
type Told = (usize, Line, f64);

/// What the drawing says of the walls of one building.
#[derive(Default)]
struct Building {
    /// The roof lines end on these walls' line.
    on_edge: Vec<usize>,
    /// The same, and a line is drawn all along their eave line.
    on_edge_with_line: Vec<usize>,
    /// Nothing tells where their roof edge is and nothing is drawn at their
    /// eave lines: index and place among the walls.
    unknown: Vec<(usize, usize)>,
    /// The roof edge is drawn at another distance than their overhang.
    off: Vec<Told>,
    /// A wall of it is on a drawn line and placed right.
    placed: bool,
    /// The same, shown by a drawn roof line that runs on past it.
    shown_right: bool,
    /// A wall of it is drawn at its eave line alone: its place is right, and
    /// the others can have no overhang.
    eave_only: bool,
    /// By wall: its length and, of it, the length on a line at the eave, m.
    eaves: BTreeMap<usize, (f64, f64)>,
}

/// Warns of the buildings whose walls seem to stand on the drawn roof edge
/// of `sheet`, and of walls whose roof edge is drawn at another distance
/// than their overhang (`PAR-013`). Judged are the walls on a drawn line
/// with an overhang over the tolerance (a smaller one cannot be told from
/// its wall on the sheet) whose wall and eave line both have a piece outside
/// the other buildings.
///
/// Where the drawn ridges, hips, valleys and gable edges end tells the roof
/// edge from every other line ([`around`]): dimension lines, a pavement or a
/// gutter outside it change nothing. Where they say nothing, walls with no
/// line at their eave lines are told, with both readings when another line
/// lies outside. And most of the building's ridges, hips and valleys
/// (`roof_of`: on the drawing and in all, m) lie on drawn lines or as far
/// beside them as the mistake can push them ([`roof_lines_pushed`]), or it
/// has none: a sheet that does not draw them is no roof plan of this roof.
fn at_the_roof_edge(
    sheet: &Sheet,
    project: &Project,
    walls: &[Wall],
    lines: &[(usize, LineKind, Point2, Point2)],
    measured: &[Measured],
    roof_of: &BTreeMap<usize, (f64, f64)>,
    out: &mut Vec<CheckItem>,
) {
    let around = around(sheet, project, walls, lines);
    let mut parts: BTreeMap<usize, Building> = BTreeMap::new();
    for m in measured {
        let (w, near) = (&walls[m.wall], &around[m.wall]);
        // Whether the line at the eave line goes up to the roof's corners.
        let all_along =
            drawn_past(sheet, w, w.overhang, past_the_ends(w, sheet.tol_m), 0.05) != Some(false);
        let judged = near.searched
            && w.overhang > sheet.tol_m + EPS
            && !w.eave_pieces.is_empty()
            && on(m.on_wall);
        if near.searched && !on(m.on_wall) && on(m.on_eave) {
            parts.entry(w.part).or_default().eave_only = true;
        }
        if !judged {
            continue;
        }
        let b = parts.entry(w.part).or_default();
        let length = length_of(&w.line_pieces);
        b.eaves.insert(w.index, (length, m.on_eave * length));
        let at_eave = on(m.on_eave);
        match near.ends {
            Some(Ends::On) if at_eave && all_along => b.on_edge_with_line.push(w.index),
            Some(Ends::On) => b.on_edge.push(w.index),
            Some(Ends::Outside) => {
                b.placed = true;
                b.shown_right |= near.votes != [0, 0];
                let edge = near.edge.filter(|_| !at_eave);
                b.off.extend(edge.map(|l| (w.index, l, w.overhang)));
            }
            None if at_eave => b.placed = true,
            None => b.unknown.push((w.index, m.wall)),
        }
    }
    for (part, mut b) in parts {
        let roof_drawn = (roof_of.get(&part)).is_none_or(|&(on_m, all)| on(on_m / all));
        // Walls its drawn roof lines show to stand right need no such proof:
        // a wrong overhang can push the other ones far off.
        if !roof_drawn && !b.shown_right {
            continue;
        }
        let over = |i: usize| project.parts[part].edges[i].overhang;
        if b.placed {
            // One wall stands right: the others have another overhang.
            let here = Line {
                at: 0.0,
                give: sheet.tol_m,
            };
            let flush = b.on_edge.drain(..).map(|i| (i, here, over(i)));
            b.off.extend(flush);
            let found = (b.unknown.drain(..))
                .filter_map(|(i, k)| Some((i, around[k].line(true)?, over(i))));
            b.off.extend(found);
        } else if b.on_edge.is_empty() {
            b.on_edge.append(&mut b.on_edge_with_line);
        }
        b.off.sort_by_key(|o| o.0);
        let item = |code: &'static str, detail: String, mut walls: Vec<usize>| {
            walls.sort_unstable();
            CheckItem {
                detail: Some(detail),
                target: Some(CheckTarget {
                    part: Some(part),
                    walls: Some(walls),
                    sheet: Some(sheet.index),
                    ..Default::default()
                }),
                ..CheckItem::new(code, GROUP, Status::Warning)
            }
        };
        if !b.off.is_empty() {
            let detail = format!("{OVERHANG_OFF_DRAWING} ({})", distances_of(&b.off));
            let walls = b.off.iter().map(|o| o.0).collect();
            out.push(item("overhang_off_drawing", detail, walls));
        }
        let of_unknown = b.unknown.iter().map(|u| u.0);
        let named: Vec<usize> = (b.on_edge.iter().copied()).chain(of_unknown).collect();
        if named.is_empty() {
            continue;
        }
        let (length, eave) = (named.iter())
            .map(|i| b.eaves[i])
            .fold((0.0, 0.0), |s, e| (s.0 + e.0, s.1 + e.1));
        let share = round(eave / length, 2);
        let outside: Vec<Told> = (b.unknown.iter())
            .filter_map(|&(i, k)| Some((i, around[k].line(false)?, over(i))))
            .collect();
        out.push(CheckItem {
            // Not where a line at the eave lines is none of the roof edge: a
            // share over the threshold is no warning.
            actual: (share < SHARE_THRESHOLD).then_some(share),
            threshold: (share < SHARE_THRESHOLD).then_some(SHARE_THRESHOLD),
            on: Some("wall"),
            unit: (share < SHARE_THRESHOLD).then_some("share"),
            ..item(
                "walls_on_roof_edge",
                why_on_the_edge(&b, share, &outside),
                named,
            )
        });
    }
}

/// The `detail` of `walls_on_roof_edge`: what the sheet says of the walls of
/// `b` whose eave lines are drawn to `share`, with the lines `outside` them.
fn why_on_the_edge(b: &Building, share: f64, outside: &[Told]) -> String {
    let mut detail = WALLS_ON_ROOF_EDGE.to_string();
    if !b.on_edge.is_empty() {
        detail.push_str(ROOF_LINES_END);
        if b.eave_only {
            detail.push_str(" The roof edge of other walls of the building is drawn at their overhang: if these walls stand right as well, the roof has no overhang over them.");
        }
        if !b.on_edge_with_line.is_empty() {
            let walls: Vec<String> = (b.on_edge_with_line.iter()).map(usize::to_string).collect();
            detail.push_str(&format!(
                " A line is drawn at the overhang of wall {} as well: where it is a dimension line, the same is true there.",
                walls.join(", ")
            ));
        }
    } else if share < SHARE_THRESHOLD {
        detail.push_str(" Nothing is drawn along their eave lines.");
    }
    if b.on_edge.is_empty() && !outside.is_empty() {
        detail.push_str(&format!(
            " But another line lies outside them ({}), and no drawn ridge, hip or valley tells which one is the roof edge: if that line is the roof edge, the walls are right and the overhang is its distance; if it is a dimension, gutter or pavement line, the walls lie on the roof edge.",
            distances_of(outside)
        ));
    }
    detail.push_str(MOVE_THEM_IN);
    detail
}

/// The distances of `told` in words.
fn distances_of(told: &[Told]) -> String {
    let mut named: Vec<String> = (told.iter().take(MAX_NAMED_WALLS))
        .map(|(i, l, o)| {
            let (lo, hi) = ((l.at - l.give).max(0.0), l.at + l.give);
            format!("wall {i}: the edge {lo:.2} to {hi:.2} m outside it, overhang {o:.2} m")
        })
        .collect();
    if told.len() > MAX_NAMED_WALLS {
        named.push("…".into());
    }
    named.join("; ")
}

fn status(share: f64) -> Status {
    if share < SHARE_THRESHOLD {
        Status::Warning
    } else {
        Status::Ok
    }
}

/// Whether the walls and roof lines lie wholly outside the page (`page`,
/// mm, when known; at most [`MAX_SHEET_MM`]), or there is nothing to place.
fn off_sheet(
    fit: &SheetFit,
    page: Option<[f64; 2]>,
    walls: &[Wall],
    lines: &[(usize, LineKind, Point2, Point2)],
) -> bool {
    let points = walls
        .iter()
        .flat_map(|w| [w.line.0, w.line.1])
        .chain(
            walls
                .iter()
                .filter_map(|w| w.eave)
                .flat_map(|(a, b)| [a, b]),
        )
        .chain(lines.iter().flat_map(|l| [l.2, l.3]));
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in points {
        let s = to_sheet(fit, p);
        for k in 0..2 {
            lo[k] = lo[k].min(s[k]);
            hi[k] = hi[k].max(s[k]);
        }
    }
    if !(lo.iter().chain(&hi).all(|v| v.is_finite())) {
        // No point at all: nothing is off the sheet.
        return false;
    }
    let size = |k: usize| {
        page.map(|p| p[k])
            .filter(|v| v.is_finite() && *v > 0.0)
            .map_or(MAX_SHEET_MM, |v| v.min(MAX_SHEET_MM))
    };
    (0..2).any(|k| hi[k] < 0.0 || lo[k] > size(k))
}
