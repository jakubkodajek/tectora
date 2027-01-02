//! Plan outlines of faces and of what the join takes away, by boolean
//! operations on polygons (`geo`).

use std::collections::BTreeMap;

use tectora_roof::{Cells, Piece, V2, plan_box};

use crate::check::clip;
use crate::geom::{Point2, signed_area};

use super::BORDER_EPS;
use super::dormer::{inside_plan, piece_plane};
use super::lines::{JOIN_EPS, below_plane, plane_of};

/// Along an upright under its building's roof: two points, stretches and
/// heights this close are one (m, MODEL-013).
const UPRIGHT_EPS: f64 = 1e-6;

/// How far apart points of one outline may lie, and the relative rounding
/// of the areas of a face put together from its pieces.
pub(super) const OUTLINE_EPS: f64 = 1e-9;

/// One outline of a face put together from its pieces of the joined roof,
/// with the area of those pieces.
#[derive(Debug, Clone)]
pub(super) struct Outline {
    pub(super) polygon: Vec<[f64; 3]>,
    pub(super) area: f64,
}

/// Per face of a building or a dormer (part and face of the join): its
/// outlines without the objects, each with its building's face it becomes.
#[derive(Default)]
pub(super) struct Outlines(pub(super) BTreeMap<(usize, usize), Vec<(Outline, usize)>>);

impl Outlines {
    /// The face of its building the piece `p` of a join lies in. `None`
    /// where no outline is of its face.
    pub(super) fn face_of(&self, p: &Piece) -> Option<usize> {
        let list = self.0.get(&(p.part, p.face))?;
        let at = centroid(&p.polygon);
        (list.iter())
            .find(|(o, _)| inside_plan(&o.polygon, at))
            .or(list.first())
            .map(|(_, face)| *face)
    }
}

/// The plan of what of the face piece `poly` lies under one of the pieces
/// `over` (below its plane by more than `SURFACE_EPS`, within its plan): one
/// polygon or more for each, which may lie over each other.
pub(super) fn hidden_under(poly: &[[f64; 3]], over: &[&[[f64; 3]]]) -> geo::MultiPolygon<f64> {
    let m = plan_box(poly);
    let mut out = geo::MultiPolygon::new(Vec::new());
    for g in over {
        crate::work::tick(g.len());
        let b = plan_box(g);
        if b[0] > m[2] || m[0] > b[2] || b[1] > m[3] || m[1] > b[3] {
            continue;
        }
        let Some(plane) = plane_of(g) else { continue };
        let under = below_plane(poly, plane);
        if under.len() < 3 {
            continue;
        }
        let part = clip::intersection(
            &plan_overlay(std::iter::once(under.as_slice()), std::iter::empty()),
            &plan_overlay(std::iter::once(*g), std::iter::empty()),
        );
        out.0.extend(part.0);
    }
    out
}

/// The middle of a polygon's corners, in plan.
pub(super) fn centroid(polygon: &[[f64; 3]]) -> Point2 {
    let n = polygon.len().max(1) as f64;
    Point2::new(
        polygon.iter().map(|p| p[0]).sum::<f64>() / n,
        polygon.iter().map(|p| p[1]).sum::<f64>() / n,
    )
}

/// A point inside a polygon in plan: the middle of its corners, or where
/// that lies outside (the polygon has inside corners) the middle of the
/// first corner with its two neighbours that lies inside.
pub(super) fn inner_point(polygon: &[[f64; 3]]) -> Point2 {
    let (n, middle) = (polygon.len(), centroid(polygon));
    if inside_plan(polygon, middle) {
        return middle;
    }
    (0..n)
        .map(|i| centroid(&[polygon[(i + n - 1) % n], polygon[i], polygon[(i + 1) % n]]))
        .find(|&p| inside_plan(polygon, p))
        .unwrap_or(middle)
}

/// The plan of the polygons as one area.
pub(super) fn plan_union<'a>(
    polygons: impl Iterator<Item = &'a [[f64; 3]]>,
) -> geo::MultiPolygon<f64> {
    let mut all = geo::MultiPolygon::<f64>::new(Vec::new());
    for poly in polygons {
        let pts: Vec<Point2> = poly.iter().map(|p| Point2::new(p[0], p[1])).collect();
        if pts.len() < 3 || signed_area(&pts).abs() <= OUTLINE_EPS {
            continue;
        }
        let one = geo::MultiPolygon::new(vec![crate::check::to_geo(&pts)]);
        all = clip::union(&all, &one);
    }
    all
}

/// An outline the boolean operations gave, with every corner put back on
/// the corner of `near` it rounds (they work on a grid) and the corners
/// on a straight side left out; counter-clockwise.
fn clean_ring(ring: &geo::LineString<f64>, near: &[Point2]) -> Vec<Point2> {
    let mut pts: Vec<Point2> = ring
        .0
        .iter()
        .map(|c| {
            let q = Point2::new(c.x, c.y);
            near.iter()
                .copied()
                .filter(|p| p.distance(q) <= BORDER_EPS)
                .min_by(|a, b| a.distance(q).total_cmp(&b.distance(q)))
                .unwrap_or(q)
        })
        .collect();
    if pts.len() > 1 && pts.first().map(|p| (p.x, p.y)) == pts.last().map(|p| (p.x, p.y)) {
        pts.pop();
    }
    pts.dedup_by(|a, b| a.distance(*b) <= OUTLINE_EPS);
    while pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) <= OUTLINE_EPS {
        pts.pop();
    }
    // Corners on a straight side.
    let mut i = 0;
    while pts.len() > 3 && i < pts.len() {
        let n = pts.len();
        let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if cross.abs() <= OUTLINE_EPS * a.distance(c).max(1.0) {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    pts
}

/// How close two corners of the pieces of one face are one corner, m.
const CORNER_EPS: f64 = 1e-7;

/// The pieces of one face as outlines: the sides two pieces share drop
/// out (a side of one piece that another's corner splits is split first),
/// and what is left is walked round, every outline counter-clockwise with
/// the face on its left, keeping to the piece it came from at a corner
/// where two outlines touch (`MODEL-011`: pieces that touch in a point
/// are two faces). Each outline is lifted into the face's plane. Pieces
/// round a hole (another building standing through the face) stay as they
/// are, since a face has one outline.
pub(super) fn merged(pieces: &[&tectora_roof::Piece]) -> Vec<Outline> {
    let single = |p: &tectora_roof::Piece| Outline {
        polygon: p.polygon.clone(),
        area: p.area,
    };
    let as_they_are = || pieces.iter().map(|p| single(p)).collect::<Vec<_>>();
    if pieces.len() < 2 {
        return as_they_are();
    }
    // The plane of the largest piece.
    let Some(plane) = pieces
        .iter()
        .max_by(|a, b| a.area.total_cmp(&b.area))
        .and_then(|p| piece_plane(&p.polygon))
    else {
        return as_they_are();
    };
    // Every corner once.
    let mut corners: Vec<Point2> = Vec::new();
    let mut corner = |q: Point2| {
        corners
            .iter()
            .position(|c| c.distance(q) <= CORNER_EPS)
            .unwrap_or_else(|| {
                corners.push(q);
                corners.len() - 1
            })
    };
    let rings: Vec<Vec<usize>> = pieces
        .iter()
        .map(|p| {
            let mut r: Vec<usize> = p
                .polygon
                .iter()
                .map(|q| corner(Point2::new(q[0], q[1])))
                .collect();
            r.dedup();
            if r.len() > 1 && r.first() == r.last() {
                r.pop();
            }
            r
        })
        .collect();
    // Every side, split at the corners on it.
    let mut sides: Vec<(usize, usize)> = Vec::new();
    for r in rings.iter().filter(|r| r.len() >= 3) {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let (pa, pb) = (corners[a], corners[b]);
            let len = pa.distance(pb);
            if len <= CORNER_EPS {
                continue;
            }
            let dir = Point2::new((pb.x - pa.x) / len, (pb.y - pa.y) / len);
            let mut on: Vec<(f64, usize)> = (0..corners.len())
                .filter(|&c| c != a && c != b)
                .filter_map(|c| {
                    let q = corners[c];
                    let t = (q.x - pa.x) * dir.x + (q.y - pa.y) * dir.y;
                    let off = ((q.x - pa.x) * dir.y - (q.y - pa.y) * dir.x).abs();
                    (t > CORNER_EPS && t < len - CORNER_EPS && off <= CORNER_EPS).then_some((t, c))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut from = a;
            for (_, c) in on {
                sides.push((from, c));
                from = c;
            }
            sides.push((from, b));
        }
    }
    // A side two pieces share runs both ways and is no outline.
    let mut count: std::collections::BTreeMap<(usize, usize), i64> =
        std::collections::BTreeMap::new();
    for &(a, b) in &sides {
        *count.entry((a, b)).or_default() += 1;
    }
    let mut left: Vec<(usize, usize)> = Vec::new();
    for (&(a, b), &n) in &count {
        let back = count.get(&(b, a)).copied().unwrap_or(0);
        for _ in 0..(n - back).max(0) {
            left.push((a, b));
        }
    }
    // Walk the outlines: at a corner with more than one way on, the one
    // that turns furthest left keeps the face on the left tight.
    let mut used = vec![false; left.len()];
    let mut loops: Vec<Vec<usize>> = Vec::new();
    for start in 0..left.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut ring = vec![left[start].0];
        let (mut from, mut at) = left[start];
        let mut closed = false;
        for _ in 0..=left.len() {
            if at == ring[0] {
                closed = true;
                break;
            }
            ring.push(at);
            let (pf, pa) = (corners[from], corners[at]);
            let turn = |&i: &usize| {
                let pn = corners[left[i].1];
                let (dx, dy) = (pa.x - pf.x, pa.y - pf.y);
                let (ex, ey) = (pn.x - pa.x, pn.y - pa.y);
                (dx * ey - dy * ex).atan2(dx * ex + dy * ey)
            };
            let Some(next) = (0..left.len())
                .filter(|&i| !used[i] && left[i].0 == at)
                .max_by(|x, y| turn(x).total_cmp(&turn(y)))
            else {
                break;
            };
            used[next] = true;
            (from, at) = left[next];
        }
        if !closed {
            return as_they_are();
        }
        loops.push(ring);
    }
    let mut out = Vec::new();
    let mut taken = vec![false; pieces.len()];
    for ring in &loops {
        let mut pts: Vec<Point2> = ring.iter().map(|&i| corners[i]).collect();
        if signed_area(&pts) < 0.0 {
            // A hole: the face has no one outline.
            return as_they_are();
        }
        // Corners on a straight side.
        let mut i = 0;
        while pts.len() > 3 && i < pts.len() {
            let n = pts.len();
            let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross.abs() <= CORNER_EPS * a.distance(c) {
                pts.remove(i);
            } else {
                i += 1;
            }
        }
        let lifted: Vec<[f64; 3]> = pts
            .iter()
            .map(|p| [p.x, p.y, plane[0] * p.x + plane[1] * p.y + plane[2]])
            .collect();
        let mine: Vec<usize> = (0..pieces.len())
            .filter(|&i| !taken[i] && inside_plan(&lifted, inner_point(&pieces[i].polygon)))
            .collect();
        if lifted.len() < 3 || mine.is_empty() {
            continue;
        }
        for &i in &mine {
            taken[i] = true;
        }
        out.push(Outline {
            polygon: lifted,
            area: mine.iter().map(|&i| pieces[i].area).sum(),
        });
    }
    // A piece no outline took stays as it is.
    out.extend(
        pieces
            .iter()
            .zip(&taken)
            .filter(|(_, t)| !**t)
            .map(|(p, _)| single(p)),
    );
    out
}

/// What of the buildings' roof (parts below `parts`) `before` has and
/// `after` no longer has, in plan: the outline a dormer added between the
/// two takes away.
pub(super) fn plan_lost(
    before: &tectora_roof::Joined,
    after: &tectora_roof::Joined,
    parts: usize,
) -> Vec<Vec<Point2>> {
    let of = |j: &tectora_roof::Joined| {
        plan_union(
            j.pieces
                .iter()
                .filter(|p| p.part < parts)
                .map(|p| p.polygon.as_slice()),
        )
    };
    let corners: Vec<Point2> = before
        .pieces
        .iter()
        .chain(&after.pieces)
        .flat_map(|p| p.polygon.iter().map(|q| Point2::new(q[0], q[1])))
        .collect();
    lost_outlines(&of(before), &of(after), &corners)
}

/// The plan of the polygons `of` less that of the polygons `less`, in one
/// overlay.
pub(super) fn plan_overlay<'a>(
    of: impl Iterator<Item = &'a [[f64; 3]]>,
    less: impl Iterator<Item = &'a [[f64; 3]]>,
) -> geo::MultiPolygon<f64> {
    let polygons = |list: &mut dyn Iterator<Item = &'a [[f64; 3]]>| {
        geo::MultiPolygon::new(
            list.filter_map(|poly| {
                let mut pts: Vec<Point2> = poly.iter().map(|p| Point2::new(p[0], p[1])).collect();
                let a = signed_area(&pts);
                if pts.len() < 3 || a.abs() <= OUTLINE_EPS {
                    return None;
                }
                if a < 0.0 {
                    pts.reverse();
                }
                Some(crate::check::to_geo(&pts))
            })
            .collect(),
        )
    };
    let (mut of, mut less) = (of, less);
    clip::overlay(&polygons(&mut of), &polygons(&mut less))
}

/// The polygons of `groups` in plan with their corners made common: a
/// corner within `CORNER_EPS` of an earlier corner becomes that corner,
/// and a corner within `CORNER_EPS` of a side of another polygon is put
/// into that side, so that pieces that share a side up to rounding share
/// it exactly and their union has no slit along it. Every corner keeps the height
/// its polygon has there.
pub(super) fn seamless<const N: usize>(groups: [Vec<&[[f64; 3]]>; N]) -> [Vec<Vec<[f64; 3]>>; N] {
    // Every corner once, found by the square of side `CELL` it lies in.
    const CELL: f64 = 1e-6;
    let mut corners: Vec<V2> = Vec::new();
    let mut grid = Cells::new();
    let cell = |p: V2| ((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64);
    let mut common = |p: V2| -> usize {
        let (cx, cy) = cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(found) = grid.at((cx + dx, cy + dy)).and_then(|list| {
                    crate::work::tick(list.len() + 1);
                    list.iter()
                        .copied()
                        .find(|&k| (corners[k] - p).dot(corners[k] - p) <= CORNER_EPS * CORNER_EPS)
                }) {
                    return found;
                }
            }
        }
        corners.push(p);
        grid.push((cx, cy), corners.len() - 1);
        corners.len() - 1
    };
    let rings: [Vec<Vec<(usize, f64)>>; N] = groups.map(|group| {
        group
            .iter()
            .map(|poly| {
                let mut ring: Vec<(usize, f64)> =
                    (poly.iter().map(|q| (common(V2::new(q[0], q[1])), q[2]))).collect();
                ring.dedup_by_key(|c| c.0);
                while ring.len() > 1 && ring.first().map(|c| c.0) == ring.last().map(|c| c.0) {
                    ring.pop();
                }
                ring
            })
            .collect()
    });
    // The corners by `x`, to find those near a side.
    let mut by_x: Vec<usize> = (0..corners.len()).collect();
    by_x.sort_by(|&a, &b| corners[a].x.total_cmp(&corners[b].x));
    let xs: Vec<f64> = by_x.iter().map(|&k| corners[k].x).collect();
    rings.map(|group| {
        group
            .iter()
            .map(|ring| {
                let mut out: Vec<[f64; 3]> = Vec::with_capacity(ring.len());
                for i in 0..ring.len() {
                    let ((ka, za), (kb, zb)) = (ring[i], ring[(i + 1) % ring.len()]);
                    let (a, b) = (corners[ka], corners[kb]);
                    out.push([a.x, a.y, za]);
                    let side = b - a;
                    let len2 = side.dot(side);
                    if len2 <= CORNER_EPS * CORNER_EPS {
                        continue;
                    }
                    let lo = xs.partition_point(|&x| x < a.x.min(b.x) - CORNER_EPS);
                    let hi = xs.partition_point(|&x| x <= a.x.max(b.x) + CORNER_EPS);
                    crate::work::tick(hi.saturating_sub(lo) + 1);
                    let mut on: Vec<(f64, usize)> = by_x[lo..hi]
                        .iter()
                        .copied()
                        .filter(|&k| k != ka && k != kb)
                        .filter_map(|k| {
                            let p = corners[k];
                            let t = (p - a).dot(side) / len2;
                            let off = side.cross(p - a).abs() / len2.sqrt();
                            (t > 0.0 && t < 1.0 && off <= CORNER_EPS).then_some((t, k))
                        })
                        .collect();
                    on.sort_by(|x, y| x.0.total_cmp(&y.0));
                    out.extend(
                        (on.iter()).map(|&(t, k)| [corners[k].x, corners[k].y, za + (zb - za) * t]),
                    );
                }
                out
            })
            .collect()
    })
}

/// The plans `groups` with their corners made common as [`seamless`] does: the
/// clipper rounds to a grid, and what it gives no longer shares its sides with
/// what it was given. Sides a hair apart it cuts again and again, for seconds.
pub(super) fn seamless_plans<const N: usize>(
    groups: [geo::MultiPolygon<f64>; N],
) -> [geo::MultiPolygon<f64>; N] {
    let rings = groups.each_ref().map(|m| -> Vec<Vec<[f64; 3]>> {
        (m.iter()
            .flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors())))
        .map(|r| r.0.iter().map(|c| [c.x, c.y, 0.0]).collect())
        .collect()
    });
    let slices = (rings.each_ref()).map(|g| g.iter().map(Vec::as_slice).collect::<Vec<_>>());
    let made = seamless(slices);
    std::array::from_fn(|k| {
        let mut rings = made[k].iter().map(|ring| {
            geo::LineString::from(ring.iter().map(|c| (c[0], c[1])).collect::<Vec<_>>())
        });
        let mut out = Vec::with_capacity(groups[k].0.len());
        for p in &groups[k] {
            let outer = rings.next();
            let holes: Vec<_> = rings.by_ref().take(p.interiors().len()).collect();
            // A sliver may close to a line.
            if let Some(outer) = outer.filter(|r| r.0.len() >= 3) {
                let holes = holes.into_iter().filter(|r| r.0.len() >= 3).collect();
                out.push(geo::Polygon::new(outer, holes));
            }
        }
        geo::MultiPolygon::new(out)
    })
}

/// How far beyond what a dormer cut a piece of the roof is still asked
/// for the plan it took, m.
pub(super) const LOST_NEAR: f64 = 1e-6;

/// What of `before` lies outside `after`, as outlines with their corners
/// put back on `corners`.
fn lost_outlines(
    before: &geo::MultiPolygon<f64>,
    after: &geo::MultiPolygon<f64>,
    corners: &[Point2],
) -> Vec<Vec<Point2>> {
    outlines_of(&clip::difference(before, after), corners)
}

/// The outlines of `lost` with their corners put back on `corners`.
pub(super) fn outlines_of(lost: &geo::MultiPolygon<f64>, corners: &[Point2]) -> Vec<Vec<Point2>> {
    // An outline has no hole: a plan round a hole (a dormer over an
    // earlier one) is cut through each hole into pieces without. A cut
    // upright through a hole's corners' middle in x opens that hole into a
    // notch of both halves, so each half has fewer holes than the plan
    // cut: as many cuts as holes, so the cutting ends. A hole of no more
    // plan than the join's area tolerance (a slit where two buildings'
    // lines meet) is no hole: it is dropped before cutting, as the
    // outlines are filtered at the end.
    let solid = |p: geo::Polygon<f64>| -> geo::Polygon<f64> {
        let (outer, holes) = p.into_inner();
        let holes = holes
            .into_iter()
            .filter(|r| geo::Area::unsigned_area(&geo::Polygon::new(r.clone(), vec![])) > JOIN_EPS)
            .collect();
        geo::Polygon::new(outer, holes)
    };
    let mut whole: Vec<geo::Polygon<f64>> = Vec::new();
    let mut todo: Vec<geo::Polygon<f64>> = lost.0.iter().cloned().map(solid).collect();
    while let Some(p) = todo.pop() {
        crate::work::tick(p.exterior().0.len() + p.interiors().len() + 1);
        let holes = p.interiors().len();
        let hole = p.interiors().first().map(|r| {
            let n = r.0.len().max(1) as f64;
            r.0.iter().map(|c| c.x).sum::<f64>() / n
        });
        let Some(cut) = hole else {
            whole.push(p);
            continue;
        };
        let Some(rect) = geo::BoundingRect::bounding_rect(&p) else {
            continue;
        };
        let (lo, hi) = (rect.min(), rect.max());
        let side = |a: f64, b: f64| {
            geo::Polygon::new(
                geo::LineString::from(vec![
                    (a, lo.y - 1.0),
                    (b, lo.y - 1.0),
                    (b, hi.y + 1.0),
                    (a, hi.y + 1.0),
                ]),
                vec![],
            )
        };
        for half in [side(lo.x - 1.0, cut), side(cut, hi.x + 1.0)] {
            for q in clip::intersection(&p.clone().into(), &half.into()).0 {
                let q = solid(q);
                if q.interiors().len() >= holes {
                    // The cut did not open its hole: no half of a hole
                    // with area does that (none of 200,000 thin holes
                    // tried, and no job found that reaches here). Should
                    // one, the outline is taken round its holes rather
                    // than the roof refused or the cutting left without an
                    // end: the footprint, a figure the job reports, then
                    // counts the plan of those holes too.
                    whole.push(geo::Polygon::new(q.exterior().clone(), vec![]));
                    continue;
                }
                todo.push(q);
            }
        }
    }
    whole
        .iter()
        .filter(|p| geo::Area::unsigned_area(*p) > JOIN_EPS)
        .map(|p| clean_ring(p.exterior(), corners))
        .filter(|r| r.len() >= 3)
        .collect()
}

/// The upright `upright` (a gable of a building alone, in a vertical
/// plane) as it stands under the roof `faces` of its building: stretch by
/// stretch along its line, from its foot up to the highest edge of those
/// faces over the line. One polygon per run of stretches with roof over
/// them.
pub(super) fn upright_under(upright: &[[f64; 3]], faces: &[&[[f64; 3]]]) -> Vec<Vec<[f64; 3]>> {
    let plan = |p: &[f64; 3]| V2::new(p[0], p[1]);
    // The line: its two corners furthest apart in plan.
    let mut ends = None;
    let mut far = 0.0;
    for a in upright {
        for b in upright {
            let d = (plan(b) - plan(a)).len();
            if d > far {
                far = d;
                ends = Some((plan(a), plan(b)));
            }
        }
    }
    let Some((a, b)) = ends.filter(|_| far > UPRIGHT_EPS) else {
        return Vec::new();
    };
    let u = (b - a) * (1.0 / far);
    let into = u.left();
    let line = into.dot(a);
    let on = |p: &[f64; 3]| (into.dot(plan(p)) - line).abs() <= UPRIGHT_EPS;
    if !upright.iter().all(on) {
        return Vec::new();
    }
    let along = |p: &[f64; 3]| u.dot(plan(p));
    let from = upright.iter().map(along).fold(f64::INFINITY, f64::min);
    let to = upright.iter().map(along).fold(f64::NEG_INFINITY, f64::max);
    let foot = upright.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    // The faces' edges over the line, as `(s, z)` pairs along it.
    let mut edges: Vec<[(f64, f64); 2]> = Vec::new();
    for f in faces {
        for i in 0..f.len() {
            let (p, q) = (&f[i], &f[(i + 1) % f.len()]);
            let (sp, sq) = (along(p), along(q));
            if on(p) && on(q) && (sp - sq).abs() > UPRIGHT_EPS {
                edges.push(if sp < sq {
                    [(sp, p[2]), (sq, q[2])]
                } else {
                    [(sq, q[2]), (sp, p[2])]
                });
            }
        }
    }
    let mut cuts: Vec<f64> = edges
        .iter()
        .flat_map(|e| [e[0].0, e[1].0])
        .chain([from, to])
        .filter(|s| *s >= from - UPRIGHT_EPS && *s <= to + UPRIGHT_EPS)
        .map(|s| s.clamp(from, to))
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() <= UPRIGHT_EPS);
    let height =
        |e: &[(f64, f64); 2], x: f64| e[0].1 + (e[1].1 - e[0].1) * (x - e[0].0) / (e[1].0 - e[0].0);
    let at = |s: f64, z: f64| {
        let p = u * s + into * line;
        [p.x, p.y, z]
    };
    let mut out = Vec::new();
    // The top of the current run, left to right.
    let mut run: Vec<(f64, f64)> = Vec::new();
    let close = |run: &mut Vec<(f64, f64)>, out: &mut Vec<Vec<[f64; 3]>>| {
        if let (Some(&(s0, _)), Some(&(s1, _))) = (run.first(), run.last()) {
            let mut poly = vec![at(s0, foot), at(s1, foot)];
            poly.extend(run.iter().rev().map(|&(s, z)| at(s, z)));
            let same = |p: &[f64; 3], q: &[f64; 3]| {
                (p[0] - q[0]).hypot(p[1] - q[1]).hypot(p[2] - q[2]) <= UPRIGHT_EPS
            };
            poly.dedup_by(|p, q| same(p, q));
            if poly.len() > 1 && same(&poly[0], &poly[poly.len() - 1]) {
                poly.pop();
            }
            if poly.len() >= 3 {
                out.push(poly);
            }
        }
        run.clear();
    };
    for pair in cuts.windows(2) {
        let (s, t) = (pair[0], pair[1]);
        let mid = (s + t) / 2.0;
        let top = edges
            .iter()
            .filter(|e| e[0].0 <= mid && e[1].0 >= mid)
            .max_by(|x, y| height(x, mid).total_cmp(&height(y, mid)));
        match top.filter(|e| height(e, mid) > foot + UPRIGHT_EPS) {
            Some(e) => {
                let (hs, ht) = (height(e, s).max(foot), height(e, t).max(foot));
                if run.last().is_none_or(|&(ls, lz)| {
                    (ls - s).abs() > UPRIGHT_EPS || (lz - hs).abs() > UPRIGHT_EPS
                }) {
                    run.push((s, hs));
                }
                run.push((t, ht));
            }
            None => close(&mut run, &mut out),
        }
    }
    close(&mut run, &mut out);
    out
}
