//! Checks between the buildings of a job: plan without roof, roof hidden
//! under a neighbour, a building inside another, doubled roof lines.

use super::clip::{difference, intersection, one, union_all};
use super::*;
use crate::result::{RoofLine, dist3};

/// Per building, the plan area within its eave outline that no sloped
/// roof face of the job covers (dormer faces count), m². Buildings with an
/// error or without faces, and flat-roofed ones, are left out.
pub(super) fn uncovered_plan(
    parts: &[RoofPart],
    geos: &[RoofGeometry],
    cuts: &[Vec<Point2>],
) -> Vec<f64> {
    let mut out = vec![0.0; geos.len()];
    if geos.iter().any(|g| g.error.is_some()) {
        return out;
    }
    let cuts: Vec<(Polygon<f64>, [f64; 4])> = cuts
        .iter()
        .filter(|c| {
            c.len() >= 3
                && c.iter().all(|p| p.x.is_finite() && p.y.is_finite())
                && signed_area(c).abs() > 1e-9
        })
        .map(|c| (to_geo(c), bbox(c)))
        .collect();
    let faces: Vec<(Polygon<f64>, [f64; 4])> = geos
        .iter()
        .flat_map(|g| &g.faces)
        .filter(|f| f.pitch_deg < 89.9 && f.polygon.len() >= 3)
        .map(plan)
        .filter(|pts| signed_area(pts).abs() > 1e-9)
        .map(|pts| (to_geo(&pts), bbox(&pts)))
        .collect();
    for (i, part) in parts.iter().enumerate() {
        let roofed = part.edges.iter().any(|e| !e.is_gable());
        if !roofed || geos.get(i).is_none_or(|g| g.faces.is_empty()) {
            continue;
        }
        let mut pieces = Vec::new();
        let mut bb = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for piece in eave_outline(part) {
            if piece.len() >= 3 && signed_area(&piece).abs() > 1e-9 {
                bb = join_bbox(bb, bbox(&piece));
                pieces.push(one(to_geo(&piece)));
            }
        }
        let over = |of: &[(Polygon<f64>, [f64; 4])]| {
            crate::work::tick(of.len());
            let near = of.iter().filter(|(_, b)| boxes_meet(bb, *b));
            union_all(near.map(|(poly, _)| one(poly.clone())).collect())
        };
        // Only the faces over this building's plan matter.
        let bare = difference(&union_all(pieces), &over(&faces));
        out[i] = difference(&bare, &over(&cuts)).unsigned_area();
    }
    out
}

/// Per building, the area of its sloped roof faces that lie in plan
/// inside another building's walls and more than [`HIDDEN_BELOW`] under
/// that building's roof, m².
pub(super) fn hidden_under_neighbour(
    parts: &[RoofPart],
    geos: &[RoofGeometry],
    cuts: &[Vec<Point2>],
) -> Vec<f64> {
    let mut out = vec![0.0; geos.len()];
    // Plan cut out on purpose (chimneys, roof openings, tower shafts): the
    // join can book a hidden piece as part of such a cut and keep the
    // face's outline whole, so that piece is not counted and not hidden
    // (release audit 2026-11-28 MATH-002). Only a cut that meets the hidden
    // piece takes it off: a window anywhere, or a cut elsewhere on the
    // face, leaves the hidden figure as it is (review 2026-11-30 MATH-001).
    let cut_plan = union_all(
        cuts.iter()
            .filter(|c| c.len() >= 3 && signed_area(c).is_finite())
            .map(|c| one(to_geo(c)))
            .collect(),
    );
    let ok = |g: &RoofGeometry| g.error.is_none() && !g.faces.is_empty();
    // Per building: its walls and its sloped faces with their planes, each
    // with its box.
    type Over = (MultiPolygon<f64>, [f64; 4], [f64; 3]);
    type Host = (MultiPolygon<f64>, [f64; 4], Vec<Over>);
    let hosts: Vec<Option<Host>> = parts
        .iter()
        .zip(geos)
        .map(|(part, h)| {
            let pts = part.outline();
            if !ok(h) || pts.len() < 3 || !signed_area(&pts).is_finite() {
                return None;
            }
            let faces = roof_faces(h)
                .filter_map(|f| {
                    let shape = plan_box(f.polygon.iter().map(|p| (p[0], p[1])));
                    Some((one(to_geo(&plan(f))), shape, plane_of(&f.polygon)?))
                })
                .collect();
            Some((one(to_geo(&pts)), bbox(&pts), faces))
        })
        .collect();
    for (k, g) in geos.iter().enumerate() {
        if !ok(g) {
            continue;
        }
        let ids: Vec<usize> = (0..g.faces.len())
            .filter(|&i| roof_faces_ok(&g.faces[i]))
            .collect();
        for fi in ids {
            let f = &g.faces[fi];
            let Some(plane) = plane_of(&f.polygon) else {
                continue;
            };
            let cos = f.pitch_deg.to_radians().cos();
            if cos.is_nan() || cos <= 1e-6 {
                continue;
            }
            let pts = plan(f);
            let face = one(to_geo(&pts));
            let fb = bbox(&pts);
            let face_box = plan_box(pts.iter().map(|p| (p.x, p.y)));
            crate::work::tick(hosts.len());
            // One union per face over every other building, so buildings
            // lying on top of each other do not count a piece twice.
            let mut pieces = Vec::new();
            for (j, host) in hosts.iter().enumerate() {
                let Some((walls, wb, over)) = host.as_ref().filter(|_| j != k) else {
                    continue;
                };
                if !boxes_meet(fb, *wb) {
                    continue;
                }
                let inside = intersection(&face, walls);
                if inside.unsigned_area() <= MIN_PIECE {
                    continue;
                }
                // Over each face of the other roof both are planes, so the
                // height between them is linear and the hidden part is the
                // piece cut by one straight line: exact, wherever the faces
                // cross (judging a piece at one point booked whole pieces
                // the other roof covers only in part).
                crate::work::tick(over.len());
                for (poly, shape, h) in over {
                    if boxes_apart(&face_box, shape) {
                        continue;
                    }
                    let d = [
                        h[0] - plane[0],
                        h[1] - plane[1],
                        h[2] - plane[2] - HIDDEN_BELOW,
                    ];
                    for piece in &intersection(&inside, poly).0 {
                        let cut = above_line(piece, d);
                        if cut.unsigned_area() > 1e-9 {
                            pieces.push(cut);
                        }
                    }
                }
            }
            let hidden = union_all(pieces);
            let mut counted = hidden.unsigned_area() / cos;
            if counted > 0.0 && intersection(&hidden, &cut_plan).unsigned_area() > MIN_PIECE {
                // What the face lost to cuts, windows aside (they never
                // change its outline): the piece booked with the cut.
                let windows: f64 = g
                    .window_cuts
                    .iter()
                    .filter(|w| w.face == fi)
                    .map(|w| (w.width * w.height).max(0.0))
                    .sum();
                counted -= (f.deducted - windows).max(0.0);
            }
            out[k] += counted.max(0.0);
        }
        // A roof whose faces fold over each other covers less than its
        // faces' outlines: never say more is hidden than it counts.
        let counted: f64 = area_faces(g).map(|f| f.area).sum();
        out[k] = out[k].min(counted.max(0.0));
    }
    out
}

/// The part of `piece` where `d[0] x + d[1] y + d[2] > 0`, holes included.
pub(super) fn above_line(piece: &Polygon<f64>, d: [f64; 3]) -> MultiPolygon<f64> {
    let clip = |ring: &LineString<f64>| -> Vec<Coord<f64>> {
        let v = |c: &Coord<f64>| d[0] * c.x + d[1] * c.y + d[2];
        let pts: Vec<Coord<f64>> = ring.0.to_vec();
        let n = pts.len().saturating_sub(1);
        let mut out = Vec::new();
        for i in 0..n {
            let (a, b) = (pts[i], pts[i + 1]);
            let (va, vb) = (v(&a), v(&b));
            if va > 0.0 {
                out.push(a);
            }
            if (va > 0.0) != (vb > 0.0) {
                let t = va / (va - vb);
                out.push(Coord {
                    x: a.x + (b.x - a.x) * t,
                    y: a.y + (b.y - a.y) * t,
                });
            }
        }
        out
    };
    let outer = clip(piece.exterior());
    if outer.len() < 3 {
        return MultiPolygon::new(vec![]);
    }
    let mut out = MultiPolygon::new(vec![Polygon::new(LineString::new(outer), vec![])]);
    for hole in piece.interiors() {
        let h = clip(hole);
        if h.len() >= 3 {
            out = difference(&out, &one(Polygon::new(LineString::new(h), vec![])));
        }
    }
    out
}

/// A whole roof line of a job, however the calculation cut it.
struct JobLine {
    /// The roof its first piece is booked to.
    roof: usize,
    /// From its one end to its other.
    ends: [[f64; 3]; 2],
    /// Its pieces.
    pieces: Vec<[[f64; 3]; 2]>,
    /// Its bounding box in plan, [`NEAR`] wider.
    bbox: [f64; 4],
}

/// The lines of one roof in the list of the job's, with the box of its lines
/// and faces.
type RoofLines = (usize, std::ops::Range<usize>, [f64; 4]);

/// Sine of the angle between two roof lines from which they are two lines,
/// however near: within a few centimetres of where they meet, a valley and a
/// hip of a small box lie as near as a line and its double (`GEO-010`).
const AT_AN_ANGLE: f64 = 0.1;
/// A side of a face this close to a line is bounded by it, m.
const BOUNDS: f64 = 1e-3;

/// Where the points `of` lie along the line `a`-`b`, m from `a`, and its length.
fn along([a, b]: [[f64; 3]; 2], of: [[f64; 3]; 2]) -> ([f64; 2], f64) {
    let ab = sub3(b, a);
    let len = norm3(ab);
    let at = |p: [f64; 3]| {
        let q = sub3(p, a);
        (q[0] * ab[0] + q[1] * ab[1] + q[2] * ab[2]) / len
    };
    let (c, d) = (at(of[0]), at(of[1]));
    ([c.min(d), c.max(d)], len)
}

/// Whether both ends of `m` lie within `tol` of the line through `a` and `b`.
fn beside([a, b]: [[f64; 3]; 2], m: [[f64; 3]; 2], tol: f64) -> bool {
    let ab = sub3(b, a);
    let len = norm3(ab);
    (m.iter()).all(|&p| norm3(cross3(sub3(p, a), ab)) / len <= tol)
}

/// The length `m` shares with `l` where both its ends lie within `tol` of
/// that line, 0 where it does not lie on it.
fn lies_on(l: [[f64; 3]; 2], m: [[f64; 3]; 2], tol: f64) -> f64 {
    if !beside(l, m, tol) {
        return 0.0;
    }
    let ([lo, hi], len) = along(l, m);
    (hi.min(len) - lo.max(0.0)).max(0.0)
}

/// The length two roof lines share, 0 for two lines of their own: the same
/// whichever of them comes first and however either is cut into pieces
/// (`GEO-010`). Whether they lie on each other is asked of the whole lines;
/// what they share is measured on their pieces.
fn doubled(l: &JobLine, m: &JobLine) -> f64 {
    let (u, v) = (sub3(l.ends[1], l.ends[0]), sub3(m.ends[1], m.ends[0]));
    if norm3(cross3(u, v)) > AT_AN_ANGLE * norm3(u) * norm3(v) {
        return 0.0;
    }
    let shared = |x: &JobLine, y: &JobLine| -> f64 {
        if !beside(x.ends, y.ends, NEAR) {
            return 0.0;
        }
        crate::work::tick(x.pieces.len() * y.pieces.len());
        (x.pieces.iter())
            .flat_map(|&p| y.pieces.iter().map(move |&q| (p, q)))
            .map(|(p, q)| {
                let ([a, b], _) = along(x.ends, p);
                let ([c, d], _) = along(x.ends, q);
                (b.min(d) - a.max(c)).max(0.0)
            })
            .sum()
    };
    shared(l, m).max(shared(m, l))
}

/// The roofs among `of` with a face the line bounds; where none has a side
/// along it (the join leaves face outlines whole under another roof), those
/// with a face its middle lies on, else `own`. Which roof a line between two of
/// them is booked to follows their order in the job; on whose faces it lies
/// does not.
fn bounded_by(
    geos: &[RoofGeometry],
    of: impl Iterator<Item = usize> + Clone,
    line: [[f64; 3]; 2],
    own: usize,
) -> Vec<usize> {
    let has_side = |f: &RoofFace| {
        let n = f.polygon.len();
        crate::work::tick(n);
        (0..n).any(|k| {
            let side = [f.polygon[k], f.polygon[(k + 1) % n]];
            norm3(sub3(side[1], side[0])) > DOUBLED_TOL && lies_on(line, side, BOUNDS) > DOUBLED_TOL
        })
    };
    let mid: [f64; 3] = std::array::from_fn(|k| (line[0][k] + line[1][k]) / 2.0);
    let under = |f: &RoofFace| {
        crate::work::tick(f.polygon.len());
        crate::quantities::bounds(f, mid)
    };
    let mut out: Vec<usize> = (of.clone())
        .filter(|&i| geos[i].faces.iter().any(has_side))
        .collect();
    if out.is_empty() {
        out = of.filter(|&i| geos[i].faces.iter().any(under)).collect();
    }
    if out.is_empty() {
        out.push(own);
    }
    out
}

/// Whether two boxes in plan have no point in common.
fn apart(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1]
}

/// The first face of the roof in the plane of face `f` of the same wall: the
/// join parts a face, and a line along it, by the order of the buildings.
fn in_plane_with(geo: &RoofGeometry, f: usize) -> usize {
    let of = &geo.faces[f];
    (geo.faces.iter())
        .position(|g| {
            g.edge == of.edge && g.edge != usize::MAX && (g.pitch_deg - of.pitch_deg).abs() < 1e-6
        })
        .unwrap_or(f)
}

/// The `pieces` on one straight line as the lines they are: each piece goes on
/// from where the one before it ends. One lying over another by more than is
/// told ([`DOUBLED_TOL`]) is no piece of the same line but its double.
fn strands(mut pieces: Vec<[[f64; 3]; 2]>) -> Vec<JobLine> {
    let length = |p: &[[f64; 3]; 2]| dist3(p[0], p[1]);
    let longest = (pieces.iter().copied()).max_by(|p, q| length(p).total_cmp(&length(q)));
    let Some(longest) = longest else {
        return Vec::new();
    };
    let reach = |p: &[[f64; 3]; 2]| along(longest, *p).0;
    crate::work::tick(pieces.len());
    pieces.sort_by(|p, q| {
        let (p, q) = (reach(p), reach(q));
        p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1]))
    });
    let mut out: Vec<(f64, Vec<[[f64; 3]; 2]>)> = Vec::new();
    for p in pieces {
        let [lo, hi] = reach(&p);
        crate::work::tick(out.len());
        match out.iter_mut().find(|(end, _)| *end <= lo + DOUBLED_TOL) {
            Some((end, of)) => {
                *end = end.max(hi);
                of.push(p);
            }
            None => out.push((hi, vec![p])),
        }
    }
    (out.into_iter())
        .filter(|(_, of)| of.iter().map(length).sum::<f64>() > DOUBLED_TOL)
        .map(|(_, pieces)| {
            let at = |p: &[f64; 3]| along(longest, [*p, *p]).0[0];
            let ends = || pieces.iter().flatten().copied();
            let lo = ends().min_by(|p, q| at(p).total_cmp(&at(q)));
            let hi = ends().max_by(|p, q| at(p).total_cmp(&at(q)));
            let ends = [lo.unwrap_or(longest[0]), hi.unwrap_or(longest[1])];
            let bbox = join_bbox(wide(ends[0]), wide(ends[1]));
            JobLine {
                roof: 0,
                ends,
                pieces,
                bbox,
            }
        })
        .collect()
}

/// The box of a point in plan, [`NEAR`] wide on every side.
fn wide(p: [f64; 3]) -> [f64; 4] {
    [p[0] - NEAR, p[1] - NEAR, p[0] + NEAR, p[1] + NEAR]
}

/// The whole lines of the job's roofs and the roofs, each with its lines
/// among them. Where a line is cut, and to which roof a piece is booked,
/// follows the order of the buildings in the job; the line does not.
fn whole_lines(geos: &[RoofGeometry]) -> (Vec<JobLine>, Vec<RoofLines>) {
    let mut pieces: Vec<&RoofLine> = Vec::new();
    let mut roofs: Vec<RoofLines> = Vec::new();
    for (i, geo) in geos.iter().enumerate().filter(|(_, g)| g.error.is_none()) {
        let from = pieces.len();
        let finite = |l: &&RoofLine| l.a.iter().chain(&l.b).all(|v| v.is_finite());
        pieces.extend((geo.lines.iter()).filter(|l| finite(l) && dist3(l.a, l.b) > 0.0));
        let ends = pieces[from..].iter().flat_map(|l| [l.a, l.b]);
        let corners = geo.faces.iter().flat_map(|f| f.polygon.iter().copied());
        let around = ends.chain(corners).map(wide).reduce(join_bbox);
        if let Some(all) = around.filter(|_| pieces.len() > from) {
            roofs.push((i, from..pieces.len(), all));
        }
    }
    let of: Vec<usize> = (roofs.iter().enumerate())
        .flat_map(|(k, r)| r.1.clone().map(move |_| k))
        .collect();
    let near: Vec<Vec<usize>> = (roofs.iter().enumerate())
        .map(|(k, r)| {
            crate::work::tick(k);
            (0..=k).filter(|&j| !apart(&r.2, &roofs[j].2)).collect()
        })
        .collect();
    let runs = &roofs;
    let earlier =
        |i: usize| (near[of[i]].iter()).flat_map(move |&j| runs[j].1.start..runs[j].1.end.min(i));
    let line =
        crate::result::lines_of_pieces(&pieces, earlier, geos, |g, f| in_plane_with(&geos[g], f));
    let mut sets: Vec<Vec<usize>> = vec![Vec::new(); pieces.len()];
    for (i, &l) in line.iter().enumerate() {
        sets[l].push(i);
    }
    let mut lines: Vec<JobLine> = Vec::new();
    for r in &mut roofs {
        let from = lines.len();
        for set in &sets[r.1.clone()] {
            let of = set.iter().map(|&i| [pieces[i].a, pieces[i].b]).collect();
            for line in strands(of) {
                // A line may go on past the roof its first piece is booked to.
                r.2 = join_bbox(r.2, line.bbox);
                lines.push(JobLine { roof: r.0, ..line });
            }
        }
        r.1 = from..lines.len();
    }
    (lines, roofs)
}

/// Per roof, the length of roof line at its faces that lies on another roof
/// line of the job (of the same roof or another one), each doubled piece
/// counted once per roof it belongs to.
pub(super) fn doubled_lines(geos: &[RoofGeometry]) -> Vec<f64> {
    let (lines, roofs) = whole_lines(geos);
    let mut out = vec![0.0; geos.len()];
    for own in &roofs {
        // A roof whose box lies apart from this one's is passed over whole.
        crate::work::tick(roofs.len());
        let beside: Vec<&RoofLines> = roofs.iter().filter(|r| !apart(&own.2, &r.2)).collect();
        for k in own.1.clone() {
            let l = &lines[k];
            crate::work::tick(beside.len());
            let later = (beside.iter())
                .filter(|(_, run, all)| run.end > k + 1 && !apart(&l.bbox, all))
                .flat_map(|(_, run, _)| {
                    crate::work::tick(run.len());
                    &lines[run.start.max(k + 1)..run.end]
                });
            for m in later {
                if apart(&l.bbox, &m.bbox) {
                    continue;
                }
                let shared = doubled(l, m);
                if shared <= DOUBLED_TOL {
                    continue;
                }
                // Of the roofs at both lines, so that either may come first.
                let near = || {
                    (beside.iter())
                        .filter(|r| !apart(&l.bbox, &r.2) && !apart(&m.bbox, &r.2))
                        .map(|r| r.0)
                };
                let mut of = bounded_by(geos, near(), l.ends, l.roof);
                of.extend(bounded_by(geos, near(), m.ends, m.roof));
                of.sort_unstable();
                of.dedup();
                for i in of {
                    out[i] += shared;
                }
            }
        }
    }
    out
}

/// A plan outline with its bounding box (min x, min y, max x, max y).
pub(super) type PlanShape = (MultiPolygon<f64>, [f64; 4]);

/// The buildings whose walls lie wholly within another building's walls
/// (99 % of their plan) while both roofs have faces. A building whose
/// roof lies wholly in the planes of the other one's roof is a box in the
/// house's own roof plane, which only splits a face (another material, a
/// solar field): the calculation books its area off the house's faces, so
/// it adds none, and it is not reported (DACAD cases C60, C63 to C65;
/// audit-core-r1 MATH-002).
pub(super) fn inside_another(parts: &[RoofPart], geos: &[RoofGeometry]) -> Vec<usize> {
    if parts.len() < 2 {
        return Vec::new();
    }
    let shown = |i: usize| {
        geos.get(i)
            .is_some_and(|g| g.error.is_none() && !g.faces.is_empty())
    };
    let plans: Vec<Option<(PlanShape, f64)>> = parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            let pts = part.outline();
            let area = signed_area(&pts).abs();
            if !shown(i) || pts.len() < 3 || !area.is_finite() || area < MIN_PIECE {
                return None;
            }
            let mut bbox = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for p in &pts {
                bbox = [
                    bbox[0].min(p.x),
                    bbox[1].min(p.y),
                    bbox[2].max(p.x),
                    bbox[3].max(p.y),
                ];
            }
            Some(((MultiPolygon::new(vec![to_geo(&pts)]), bbox), area))
        })
        .collect();
    let mut out = Vec::new();
    for (i, pi) in plans.iter().enumerate() {
        let Some(((poly, bi), area)) = pi else {
            continue;
        };
        crate::work::tick(plans.len());
        let inside = plans.iter().enumerate().any(|(j, pj)| {
            let Some(((other, bj), _)) = pj else {
                return false;
            };
            // Within the other's bounding box (to the centimetre) first.
            j != i
                && bi[0] >= bj[0] - IN_LINE
                && bi[1] >= bj[1] - IN_LINE
                && bi[2] <= bj[2] + IN_LINE
                && bi[3] <= bj[3] + IN_LINE
                && intersection(poly, other).unsigned_area() >= 0.99 * area
                && !in_host_planes(&geos[i], &geos[j])
        });
        if inside {
            out.push(i);
        }
    }
    out
}

/// Whether every sloped face of `inner` lies in the plane of a face of
/// `host` (within [`Z_TOL`] at each corner), with at least one such face.
pub(super) fn in_host_planes(inner: &RoofGeometry, host: &RoofGeometry) -> bool {
    crate::work::tick(host.faces.len() + inner.faces.len());
    let planes: Vec<[f64; 3]> = host
        .faces
        .iter()
        .filter(|f| f.polygon.len() >= 3)
        .filter_map(|f| plane_of(&f.polygon))
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .collect();
    let mut sloped = inner
        .faces
        .iter()
        .filter(|f| f.pitch_deg < 89.9 && f.polygon.len() >= 3)
        .peekable();
    sloped.peek().is_some()
        && sloped.all(|f| {
            crate::work::tick(planes.len());
            planes.iter().any(|pl| {
                f.polygon
                    .iter()
                    .all(|v| (pl[0] * v[0] + pl[1] * v[1] + pl[2] - v[2]).abs() < Z_TOL)
            })
        })
}
