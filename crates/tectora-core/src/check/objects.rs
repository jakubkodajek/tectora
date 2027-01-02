//! Checks of the objects on a roof: windows, chimneys, openings, towers
//! and dormers that lie off the roof, overlap or stand out of it.

use super::*;

/// [`WarningKind::TowerBaseBelowRoof`] for the towers of `project` whose
/// base lies under the roofs `geos` (in the order of `project.parts`), as
/// `(building, warning)`: the building whose roof face rises highest over
/// the base; [`WarningKind::TowerEaveBelowRoof`] for those whose base is
/// clear but whose overhang's eave is not.
pub fn towers_below_roof(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    let mut out = Vec::new();
    for (k, t) in project.towers.iter().enumerate() {
        if !t.problems().is_empty() {
            continue;
        }
        let shaft = crate::tower::shaft(t, project, geos);
        if !shaft.base_below_roof {
            // The base clear, the eave of its overhang under the roof
            // around (audit r3 MATH-005): on the building whose roof rises
            // highest over it.
            if shaft.eave_below_roof {
                let best = geos
                    .iter()
                    .enumerate()
                    .map(|(i, g)| (i, crate::tower::eave_below(t, std::slice::from_ref(g))))
                    .filter(|(_, d)| *d > 0.0)
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((i, d)) = best {
                    out.push((
                        i,
                        RoofWarning {
                            towers: vec![k],
                            ..RoofWarning::new(WarningKind::TowerEaveBelowRoof, d)
                        },
                    ));
                }
            }
            continue;
        }
        // The building whose roof over the shaft is highest.
        let fp = t.footprint();
        let best = geos
            .iter()
            .enumerate()
            .filter_map(|(i, g)| {
                let z = fp
                    .iter()
                    .chain([&t.center])
                    .filter_map(|&q| crate::tower::roof_height_at(std::slice::from_ref(g), q))
                    .fold(f64::NEG_INFINITY, f64::max);
                (z.is_finite()).then_some((i, z))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, z)) = best {
            out.push((
                i,
                RoofWarning {
                    towers: vec![k],
                    ..RoofWarning::new(
                        WarningKind::TowerBaseBelowRoof,
                        (z - t.base_height).max(0.0),
                    )
                },
            ));
        }
    }
    out
}

/// Height a roof may rise over a tower's before the two meet, m: rounding of
/// typed heights.
const MEETS: f64 = 0.02;

/// [`WarningKind::TowerRoofBlocked`]: the towers whose roof runs into the
/// shaft of another one that goes on above it, or into a building beside it
/// whose roof is higher there (`INP-007`), as `(building, warning)`. A tower
/// whose base or eave is under a roof has its warning ([`towers_below_roof`]).
pub(crate) fn tower_roofs_blocked(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    let mut out: Vec<(usize, RoofWarning)> = Vec::new();
    // Each tower that can be calculated with the level lines of its roof.
    let towers: Vec<(usize, Vec<Level>, Vec<Point2>)> = (project.towers.iter().enumerate())
        .filter_map(|(k, t)| {
            let r = t.calculate()?;
            Some((k, levels(t, &r), t.footprint()))
        })
        .collect();
    let sunk: Vec<usize> = (towers_below_roof(project, geos).iter())
        .flat_map(|(_, w)| w.towers.clone())
        .collect();
    let mut add = |k: usize, others: Vec<usize>, part: Option<usize>, by: f64| {
        let part = part.or_else(|| nearest_part(project, geos, project.towers[k].center));
        if let Some(part) = part {
            let w = RoofWarning {
                towers: std::iter::once(k).chain(others).collect(),
                ..RoofWarning::new(WarningKind::TowerRoofBlocked, by)
            };
            out.push((part, w));
        }
    };
    for (k, rings, _) in &towers {
        for (j, _, shaft) in towers.iter().filter(|(j, ..)| j != k) {
            let top = project.towers[*j].base_height;
            let at = bbox(shaft);
            crate::work::tick(rings.len());
            let by = (rings.iter())
                .filter(|(ring, z)| top > z + MEETS && boxes_meet(at, bbox(ring)))
                .filter(|(ring, _)| {
                    let both =
                        clip::intersection(&clip::one(to_geo(ring)), &clip::one(to_geo(shaft)));
                    both.unsigned_area() > MIN_PIECE
                })
                .map(|(_, z)| top - z)
                .fold(0.0, f64::max);
            if by > 0.0 {
                add(*k, vec![*j], None, by);
            }
        }
        if sunk.contains(k) {
            continue;
        }
        for (i, (part, geo)) in project.parts.iter().zip(geos).enumerate() {
            if geo.error.is_some() || geo.faces.is_empty() {
                continue;
            }
            let walls = part.outline();
            let own = std::slice::from_ref(geo);
            let at = bbox(&walls);
            let mut by: f64 = 0.0;
            for (n, (ring, z)) in rings.iter().enumerate() {
                if !boxes_meet(at, bbox(ring)) {
                    continue;
                }
                let over = |p: Point2, z: f64| {
                    let roof = crate::tower::roof_height_at(own, p).filter(|_| inside(&walls, p));
                    roof.map_or(0.0, |r| r - z)
                };
                for q in along(ring) {
                    by = by.max(over(q, *z));
                }
                // A building between two level lines of the roof, wholly
                // under it in plan: its corners stand through it.
                if let Some((next, z1)) = rings.get(n + 1) {
                    let within = |p: &Point2| inside(ring, *p) != inside(next, *p);
                    let c = centre_of(&walls);
                    for q in walls.iter().filter(|p| within(p)) {
                        // Just inside the wall, where the roof has a height.
                        let q = Point2::new(q.x + (c.x - q.x) * 1e-3, q.y + (c.y - q.y) * 1e-3);
                        by = by.max(over(q, z.max(*z1)));
                    }
                }
            }
            if by > MEETS {
                add(*k, Vec::new(), Some(i), by);
            }
        }
    }
    out
}

/// A level line of a tower's roof in plan, and its height.
type Level = (Vec<Point2>, f64);

/// The level lines of the roof `r` of `t`, from its eave up.
fn levels(t: &crate::tower::Tower, r: &crate::tower::TowerResult) -> Vec<Level> {
    let mut out: Vec<Level> = Vec::new();
    // The eave its overhang carries out, at its highest: what is over that
    // is over all of it.
    let eave = t.eave_samples();
    if let Some(z) = eave.iter().map(|e| e.1).reduce(f64::max) {
        out.push((eave.iter().map(|e| e.0).collect(), z));
    }
    for ring in r.tiers.iter().flat_map(|t| &t.rings) {
        if ring.len() >= 3 {
            let pts = ring.iter().map(|p| Point2::new(p[0], p[1])).collect();
            out.push((pts, ring[0][2]));
        }
    }
    out
}

/// Points on the closed line `ring`, a quarter of a metre apart or a
/// sixty-fourth of a side.
fn along(ring: &[Point2]) -> Vec<Point2> {
    let n = ring.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let k = ((a.distance(b) / 0.25).ceil() as usize).clamp(1, 64);
        out.extend((0..k).map(|m| {
            let s = m as f64 / k as f64;
            Point2::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s)
        }));
    }
    out
}

fn centre_of(pts: &[Point2]) -> Point2 {
    let n = pts.len().max(1) as f64;
    let sum = |of: fn(&Point2) -> f64| pts.iter().map(of).sum::<f64>() / n;
    Point2::new(sum(|p| p.x), sum(|p| p.y))
}

/// The windows, chimneys and openings of `project` that lie on no face of
/// the calculated roofs `geos` (same order as `project.parts`): the
/// calculation leaves them out, so each is reported on the part nearest
/// to it, as `(part, warning)`. Nothing is reported for a project without
/// a calculated face (the calculation's error says enough). A building
/// that failed cannot be judged: its faces are not looked at and nothing
/// nearest to it is reported, while the other buildings' objects still
/// are (audit 2026-11-23 HUNT-1502).
///
/// Also those that lie partly off the roof
/// ([`WarningKind::ObjectPartlyOffRoof`]), and the hand-drawn faces whose outline crosses itself
/// ([`WarningKind::ManualFaceCrosses`]), on the building nearest to the
/// face's first corner, whether or not a roof was calculated.
///
/// And the hand-drawn faces lying on each other
/// ([`WarningKind::ManualFacesOverlap`]) or over the calculated roof
/// ([`WarningKind::ManualFaceOverRoof`], a note), on the building nearest
/// to the (first) face (HUNT-2002). A job without hand-drawn faces gets
/// none of these three.
pub fn off_roof(project: &crate::Project, geos: &[RoofGeometry]) -> Vec<(usize, RoofWarning)> {
    // Each face's crossing test once: it is quadratic in its corners
    // (audit 2026-11-24 TEST-2006, 500 faces of 500 corners).
    let crossing: Vec<bool> = project.manual_faces.iter().map(|f| f.crosses()).collect();
    let mut faces = manual_faces_crossing(project, geos, &crossing);
    let mut out = off_roof_objects(project, geos);
    let mut partly = objects_partly_off(project, geos, &out);
    out.append(&mut partly);
    out.append(&mut faces);
    out.append(&mut odd_items_by_part(project, geos));
    if !project.manual_faces.is_empty() {
        let plans = manual_plans(project, &crossing);
        let mut found = manual_faces_overlap(&plans);
        found.append(&mut manual_faces_over_roof(&plans, geos));
        // The building of each face once: hundreds of faces on each other
        // are a hundred thousand pairs.
        let parts = &project.parts[..project.parts.len().min(geos.len())];
        let mut near: Vec<Option<Option<usize>>> = vec![None; project.manual_faces.len()];
        out.extend(found.into_iter().filter_map(|w| {
            let i = w.face?;
            let at = project.manual_faces.get(i)?.points.first().copied()?;
            Some(((*near[i].get_or_insert_with(|| nearest_of(parts, at)))?, w))
        }));
        // Faces of fewer than three corners, left out of the result.
        out.extend(
            (manual_faces_too_few(project).into_iter())
                .filter_map(|(p, w)| Some((p.filter(|&k| k < geos.len())?, w))),
        );
    }
    out
}

/// The part (of those with a geometry) whose outline is nearest to `at`,
/// the first of equally near ones. Counted by the walls it asks: a caller
/// asks once for an object, not once for each pair it is in.
pub(super) fn nearest_part(
    project: &crate::Project,
    geos: &[RoofGeometry],
    at: Point2,
) -> Option<usize> {
    let parts = &project.parts[..project.parts.len().min(geos.len())];
    crate::work::tick(parts.iter().map(|p| p.edges.len()).sum());
    nearest_of(parts, at)
}

/// The first of `parts` whose outline is nearest to `at`.
pub(super) fn nearest_of(parts: &[RoofPart], at: Point2) -> Option<usize> {
    let away = |p| crate::planar::outline_distance(p, at);
    (parts.iter().map(away).enumerate())
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

pub(super) fn off_roof_objects(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    let sound = |k: usize| geos.get(k).is_some_and(|g| g.error.is_none());
    if !geos
        .iter()
        .any(|g| g.error.is_none() && !g.faces.is_empty())
    {
        return Vec::new();
    }
    (objects_on_no_face(project, geos, &sound).into_iter())
        .filter_map(|(kind, item, part)| {
            let w = RoofWarning {
                item: Some(item),
                ..RoofWarning::new(kind, 0.0)
            };
            Some((part?, w))
        })
        .collect()
}

/// The windows, chimneys and openings that stand on no face of the buildings
/// `sound` names as calculated, as (kind, index, building): the building
/// nearest to it says so. `None` for one that stands over or nearest to a
/// building without a roof, which has no finding of its own (`DEP-006`).
pub(crate) fn objects_on_no_face(
    project: &crate::Project,
    geos: &[RoofGeometry],
    sound: &dyn Fn(usize) -> bool,
) -> Vec<(WarningKind, usize, Option<usize>)> {
    let plans: Vec<(Vec<Point2>, [f64; 4])> = geos
        .iter()
        .enumerate()
        .filter(|(k, _)| sound(*k))
        .flat_map(|(_, g)| &g.faces)
        .filter(|f| f.polygon.len() >= 3)
        .map(|f| (plan(f), plan_box(f.polygon.iter().map(|p| (p[0], p[1])))))
        .collect();
    let on_roof = |corners: &[Point2]| {
        let n = corners.len().max(1) as f64;
        let c = Point2::new(
            corners.iter().map(|p| p.x).sum::<f64>() / n,
            corners.iter().map(|p| p.y).sum::<f64>() / n,
        );
        let own = plan_box(corners.iter().map(|p| (p.x, p.y)));
        crate::work::tick(plans.len());
        plans.iter().any(|(poly, shape)| {
            if boxes_apart(&own, shape) {
                return false;
            }
            crate::work::tick(poly.len() * corners.len());
            corners.iter().chain([&c]).any(|&q| inside(poly, q))
                || poly.iter().any(|&q| inside(corners, q))
        })
    };
    // An object inside the walls of a building that failed belongs to that
    // building, whose roof is not there to judge it against (HUNT-1603).
    let failing: Vec<Vec<Point2>> = project
        .parts
        .iter()
        .take(geos.len())
        .enumerate()
        .filter(|(k, _)| !sound(*k))
        .map(|(_, p)| p.edges.iter().map(|e| e.start).collect())
        .collect();
    let in_failing = |q: Point2| failing.iter().any(|o| o.len() >= 3 && inside(o, q));
    let mut out = Vec::new();
    let mut report = |kind, item, at: Point2| {
        let part = if in_failing(at) {
            None
        } else {
            nearest_part(project, geos, at).filter(|&p| sound(p))
        };
        out.push((kind, item, part));
    };
    for (i, w) in project.windows.iter().enumerate() {
        if crate::planar::window_face(geos, w).is_none_or(|(k, _)| !sound(k)) {
            report(WarningKind::WindowOffRoof, i, Point2::new(w.x, w.y));
        }
    }
    for (kind, list) in [
        (WarningKind::ChimneyOffRoof, &project.chimneys),
        (WarningKind::OpeningOffRoof, &project.roof_openings),
    ] {
        for (i, c) in list.iter().enumerate() {
            if !c.corners.is_empty() && !on_roof(&c.corners) {
                report(kind, i, c.corners[0]);
            }
        }
    }
    out
}

/// [`WarningKind::CutExceedsFace`] for the roofs of the own core, as
/// `(part, warning)`: the windows of a face, each at its whole
/// `width × height` as the price-sheet list books it, are larger than what
/// the face has left beside its other cuts (GEO-005). The face itself loses
/// only what lies on it (MODEL-019), so its area says nothing of it. Names
/// the largest window of those faces, the first in the job of equal ones
/// (index into the `windows` of the project the roofs are of).
pub(crate) fn windows_over_faces(geos: &[RoofGeometry]) -> Vec<(usize, RoofWarning)> {
    let mut out = Vec::new();
    for (part, geo) in geos.iter().enumerate() {
        if geo.error.is_some() {
            continue;
        }
        // What each face has left with its windows taken whole.
        let mut left: Vec<f64> = geo.faces.iter().map(|f| f.area).collect();
        for cut in &geo.window_cuts {
            // What a face was short of counts there, the rest of what is not
            // taken off lies on no face and counts where the window is booked.
            let short: f64 = cut.short.iter().map(|(_, a)| a).sum();
            let off = cut.width * cut.height - cut.taken - short;
            for (face, a) in cut.short.iter().copied().chain([(cut.face, off)]) {
                if let Some(left) = left.get_mut(face) {
                    *left -= a;
                }
            }
        }
        let over = |k: usize| left.get(k).is_some_and(|a| *a < -OVERCUT_TOL);
        // The first in the job of equally large ones.
        let Some(largest) = (geo.window_cuts.iter().rev())
            .filter(|c| over(c.face) || c.short.iter().any(|(k, _)| over(*k)))
            .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
        else {
            continue;
        };
        let mut edges: Vec<usize> = (geo.faces.iter().enumerate())
            .filter(|(k, f)| over(*k) && f.edge != usize::MAX)
            .map(|(_, f)| f.edge)
            .collect();
        edges.sort_unstable();
        edges.dedup();
        let missing = (left.iter())
            .filter(|a| **a < -OVERCUT_TOL)
            .map(|a| -a)
            .sum();
        out.push((
            part,
            RoofWarning {
                edges,
                item: Some(largest.window),
                ..RoofWarning::new(WarningKind::CutExceedsFace, missing)
            },
        ));
    }
    out
}
