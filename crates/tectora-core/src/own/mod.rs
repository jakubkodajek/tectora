//! Tectora's own roof core (`tectora-roof`, ADR-0013) on a project: turns
//! a building's walls into the kernel's walls and profiles
//! (`docs/spec/model.md`) and its roof back into a [`RoofGeometry`] with
//! DACAD's line codes (MODEL-010).
//!
//! Not the engine that ships yet: [`crate::calc::generate_project`] still
//! calculates by the port. This module is what the comparison with the port,
//! the tests of the model and [`crate::calc::Engine::Own`] call, and it
//! refuses by name everything the model does not cover (MODEL-015) instead
//! of guessing.

mod dormer;
mod joined;
mod lines;
mod part;
mod walls;

use tectora_roof::{RoofError, V2};

use crate::geom::{Point2, signed_area};
use crate::model::{EdgeDef, Project};
use crate::result::RoofGeometry;

use dormer::{Run, inside_plan, piece_plane};
use joined::generate_joined;
use lines::{JOIN_EPS, below_plane, plane_of, whole_and_drawn};
use walls::{generate_part, leans};

/// Why the own core gives no roof for a building.
#[derive(Debug, Clone, PartialEq)]
pub enum OwnError {
    /// The model does not cover this input yet (MODEL-015).
    NotCovered(&'static str),
    /// The kernel refused the outline or stopped.
    Roof(RoofError),
}

impl std::fmt::Display for OwnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OwnError::NotCovered(what) => write!(f, "not covered by the own core: {what}"),
            OwnError::Roof(e) => write!(f, "own core: {e:?}"),
        }
    }
}

/// A pitch this close to 90° is a gable.
const GABLE_EPS: f64 = 1e-9;
/// Walls shorter than this have no length (the kernel's point tolerance).
const MARKER_EPS: f64 = 1e-7;
/// Two lines are parallel where the cross product of their directions is
/// no more than this against the lengths it comes from; a quadratic whose
/// leading coefficient is that small against the others is linear
/// (relative, MODEL-013).
const CROSS_EPS: f64 = 1e-12;
/// Float noise: two breaks along a line, or two points of a ring, this
/// close are one; a crossing this far past a side's end is on it; a face
/// with no more plan than this is upright (m, a fraction or m², MODEL-013).
const NOISE_EPS: f64 = 1e-12;
/// A crossing this fraction of a side past its end lies on it; a dormer's
/// run is followed to this fraction short of where it leaves its walls
/// (MODEL-013, MODEL-020).
const ALONG_EPS: f64 = 1e-9;
/// A side of what is kept of a dormer's roof lies on a side of the plan it
/// is kept in; a wall's corner is the corner a dormer's wall names; a
/// corner of a footprint is put back on a corner this near (m, MODEL-013).
const BORDER_EPS: f64 = 1e-6;
/// Along an upright under its building's roof: two points, stretches and
/// heights this close are one (m, MODEL-013).
const UPRIGHT_EPS: f64 = 1e-6;

impl Run {
    fn dir(&self, s: f64) -> V2 {
        if s <= 0.0 {
            self.d0
        } else if s >= 1.0 {
            self.d1
        } else {
            self.d0 + (self.d1 - self.d0) * s
        }
    }

    fn foot(&self, s: f64) -> V2 {
        if s < 0.0 {
            self.f - self.out0 * s
        } else if s > 1.0 {
            self.l + self.out1 * (s - 1.0)
        } else {
            self.f + (self.l - self.f) * s
        }
    }

    fn at(&self, s: f64, t: f64) -> V2 {
        self.foot(s) + self.dir(s) * t
    }

    /// The lines through `p`, by their `s`, into `out`.
    fn through(&self, p: V2, out: &mut Vec<f64>) {
        let s = -(p - self.f).dot(self.out0);
        if s < 0.0 {
            out.push(s);
        }
        let s = 1.0 + (p - self.l).dot(self.out1);
        if s > 1.0 {
            out.push(s);
        }
        // Between the cheeks `p - f = s a + t (d0 + s e)`; crossed with the
        // line's direction: `(a x e) s² + (a x d0 - w x e) s - w x d0 = 0`.
        let (a, e, w) = (self.l - self.f, self.d1 - self.d0, p - self.f);
        let (qa, qb, qc) = (a.cross(e), a.cross(self.d0) - w.cross(e), -w.cross(self.d0));
        let roots = if qa.abs() <= CROSS_EPS * (qb.abs() + qc.abs()) {
            if qb == 0.0 {
                [f64::NAN, f64::NAN]
            } else {
                [-qc / qb, f64::NAN]
            }
        } else {
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < 0.0 {
                [f64::NAN, f64::NAN]
            } else {
                let q = -0.5 * (qb + qb.signum() * disc.sqrt());
                [q / qa, if q == 0.0 { f64::NAN } else { qc / q }]
            }
        };
        out.extend(roots.into_iter().filter(|s| (0.0..=1.0).contains(s)));
    }
}

/// How far apart points of one outline may lie, and the relative rounding
/// of the areas of a face put together from its pieces.
const OUTLINE_EPS: f64 = 1e-9;

/// One outline of a face put together from its pieces of the joined roof,
/// with the area of those pieces.
#[derive(Debug, Clone)]
struct Outline {
    pub(super) polygon: Vec<[f64; 3]>,
    pub(super) area: f64,
}

/// The plan of what of the face piece `poly` lies under one of the pieces
/// `over` (below its plane by more than `SURFACE_EPS`, within its plan).
fn hidden_under(poly: &[[f64; 3]], over: &[&[[f64; 3]]]) -> geo::MultiPolygon<f64> {
    let m = boxed3(poly);
    let mut out = geo::MultiPolygon::new(Vec::new());
    for g in over {
        crate::work::tick(g.len());
        let b = boxed3(g);
        if b[0] > m[2] || m[0] > b[2] || b[1] > m[3] || m[1] > b[3] {
            continue;
        }
        let Some(plane) = plane_of(g) else { continue };
        let under = below_plane(poly, plane);
        if under.len() < 3 {
            continue;
        }
        let part = geo::BooleanOps::intersection(
            &plan_overlay(std::iter::once(under.as_slice()), std::iter::empty()),
            &plan_overlay(std::iter::once(*g), std::iter::empty()),
        );
        out = geo::BooleanOps::union(&out, &part);
    }
    out
}

/// The middle of a polygon's corners, in plan.
fn centroid(polygon: &[[f64; 3]]) -> Point2 {
    let n = polygon.len().max(1) as f64;
    Point2::new(
        polygon.iter().map(|p| p[0]).sum::<f64>() / n,
        polygon.iter().map(|p| p[1]).sum::<f64>() / n,
    )
}

/// The plan of the polygons as one area.
fn plan_union<'a>(polygons: impl Iterator<Item = &'a [[f64; 3]]>) -> geo::MultiPolygon<f64> {
    let mut all = geo::MultiPolygon::<f64>::new(Vec::new());
    for poly in polygons {
        let pts: Vec<Point2> = poly.iter().map(|p| Point2::new(p[0], p[1])).collect();
        if pts.len() < 3 || signed_area(&pts).abs() <= OUTLINE_EPS {
            continue;
        }
        let one = geo::MultiPolygon::new(vec![crate::check::to_geo(&pts)]);
        all = geo::BooleanOps::union(&all, &one);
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
fn merged(pieces: &[&tectora_roof::Piece]) -> Vec<Outline> {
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
            .filter(|&i| !taken[i] && inside_plan(&lifted, centroid(&pieces[i].polygon)))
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
fn plan_lost(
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
fn plan_overlay<'a>(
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
    geo::BooleanOps::boolean_op_with_fill_rule(
        &polygons(&mut of),
        &polygons(&mut less),
        geo::OpType::Difference,
        geo::algorithm::bool_ops::FillRule::NonZero,
    )
}

/// The polygons of `groups` in plan with their corners made common: a
/// corner within `CORNER_EPS` of an earlier corner becomes that corner,
/// and a corner within `CORNER_EPS` of a side of another polygon is put
/// into that side, so that pieces that share a side up to rounding share
/// it exactly and their union has no slit along it.
fn seamless<const N: usize>(groups: [Vec<&[[f64; 3]]>; N]) -> [Vec<Vec<[f64; 3]>>; N] {
    // Every corner once, found by the square of side `CELL` it lies in.
    const CELL: f64 = 1e-6;
    let mut corners: Vec<V2> = Vec::new();
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> =
        std::collections::HashMap::new();
    let cell = |p: V2| ((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64);
    let mut common = |p: V2| -> usize {
        let (cx, cy) = cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(found) = grid.get(&(cx + dx, cy + dy)).and_then(|list| {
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
        grid.entry((cx, cy)).or_default().push(corners.len() - 1);
        corners.len() - 1
    };
    let rings: [Vec<Vec<usize>>; N] = groups.map(|group| {
        group
            .iter()
            .map(|poly| {
                let mut ring: Vec<usize> =
                    poly.iter().map(|q| common(V2::new(q[0], q[1]))).collect();
                ring.dedup();
                while ring.len() > 1 && ring.first() == ring.last() {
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
                    let (ka, kb) = (ring[i], ring[(i + 1) % ring.len()]);
                    let (a, b) = (corners[ka], corners[kb]);
                    out.push([a.x, a.y, 0.0]);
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
                    out.extend(on.iter().map(|&(_, k)| [corners[k].x, corners[k].y, 0.0]));
                }
                out
            })
            .collect()
    })
}

/// How far beyond what a dormer cut a piece of the roof is still asked
/// for the plan it took, m.
const LOST_NEAR: f64 = 1e-6;

/// The box of a polygon in plan: lowest and highest `x` and `y`.
fn boxed3(poly: &[[f64; 3]]) -> [f64; 4] {
    poly.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |m, q| {
            [
                m[0].min(q[0]),
                m[1].min(q[1]),
                m[2].max(q[0]),
                m[3].max(q[1]),
            ]
        },
    )
}

/// What of `before` lies outside `after`, as outlines with their corners
/// put back on `corners`.
fn lost_outlines(
    before: &geo::MultiPolygon<f64>,
    after: &geo::MultiPolygon<f64>,
    corners: &[Point2],
) -> Vec<Vec<Point2>> {
    outlines_of(&geo::BooleanOps::difference(before, after), corners)
}

/// The outlines of `lost` with their corners put back on `corners`.
fn outlines_of(lost: &geo::MultiPolygon<f64>, corners: &[Point2]) -> Vec<Vec<Point2>> {
    // An outline has no hole: a plan round a hole (a dormer over an
    // earlier one, MATH-005) is cut through each hole into pieces without.
    // A cut upright through a hole's corners' middle in x opens that hole
    // into a notch of both halves, so each half has fewer holes than the
    // plan cut: as many cuts as holes, so the cutting ends.
    // A hole of no more plan than the join's area tolerance (a slit where
    // two buildings' lines meet, MATH-001 of own-core-40) is no hole: it
    // is dropped before cutting, as the outlines are filtered at the end.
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
            for q in geo::BooleanOps::intersection(&p, &half).0 {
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
fn upright_under(upright: &[[f64; 3]], faces: &[&[[f64; 3]]]) -> Vec<Vec<[f64; 3]>> {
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

/// What of `project` the own core does not cover, if anything
/// (MODEL-015).
pub fn covers(project: &Project) -> Result<(), OwnError> {
    let not = |what| Err(OwnError::NotCovered(what));
    if project.flat_roof {
        return not("a flat roof");
    }
    if project.parts.is_empty() {
        return not("no building");
    }
    Ok(())
}

/// The roof of a project the own core covers ([`covers`]).
pub fn generate_project(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    covers(project)?;
    // A tower's shaft is cut out like a chimney, and a tower with a
    // problem of its own is no input for the roof (MODEL-019).
    if project.towers.is_empty() {
        return generate_without_towers(project);
    }
    let mut p = crate::calc::with_tower_shafts(project).into_owned();
    p.towers.clear();
    generate_without_towers(&p)
}

/// [`generate_project`] of a project whose towers' shafts are already
/// among its chimneys ([`crate::calc::with_tower_shafts`], as the
/// calculation pipeline hands it on): the towers are dropped and nothing
/// is added, so no shaft is cut twice.
pub(crate) fn generate_shafted(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    covers(project)?;
    if project.towers.is_empty() {
        return generate_without_towers(project);
    }
    let mut p = project.clone();
    p.towers.clear();
    generate_without_towers(&p)
}

/// The roof of a project without towers (their shafts, if any, among its
/// chimneys). Every step of the kernel is counted in the work bound of
/// the running calculation (`INP-004`, [`crate::work::charge`]): a job
/// over it stops there as it does on the port's path.
fn generate_without_towers(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    tectora_roof::work::metered(crate::work::charge, || generate_metered(project))
}

/// [`generate_without_towers`] inside the work bound.
fn generate_metered(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    if project.validate().is_err() {
        return Err(OwnError::NotCovered("a project that is not valid"));
    }
    let plain = project.dormers.is_empty()
        && project.chimneys.is_empty()
        && project.windows.is_empty()
        && project.roof_openings.is_empty();
    if project.parts.len() == 1
        && plain
        && let Some(mut geo) = generate_part(&project.parts[0])?
    {
        whole_and_drawn(&mut geo);
        return Ok(vec![geo]);
    }
    // Under a wall that leans outward two planes lie over each other;
    // the join and the objects take one roof over every point.
    // A gable that leans from its eave line has nothing of its own
    // building under it, but the join takes a building's solid from its
    // wall outline: beside another building it is not followed yet.
    let from_eave = |edges: &[EdgeDef]| edges.iter().any(|e| e.pitch_deg > 90.0 + GABLE_EPS);
    if project.parts.len() > 1
        && (project.parts.iter().any(|p| from_eave(&p.edges))
            || project.dormers.iter().any(|d| from_eave(&d.edges)))
    {
        return Err(OwnError::NotCovered(
            "a gable leaning outward from its eave line on a roof with several buildings",
        ));
    }
    // The join follows it where every other building, dormer, chimney
    // and opening stands clear of the leaning face (MODEL-023); a roof
    // window is not placed there yet.
    if (project.parts.iter().any(|p| leans(&p.edges)) && !project.windows.is_empty())
        || project.dormers.iter().any(|d| leans(&d.edges))
    {
        return Err(OwnError::NotCovered(
            "a wall leaning outward on a roof with roof windows, or on a dormer",
        ));
    }
    generate_joined(project)
}

#[cfg(test)]
mod tests;
