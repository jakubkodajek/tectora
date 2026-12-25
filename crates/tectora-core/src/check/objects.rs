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

/// The windows, chimneys and openings of `project` that lie on no face of
/// the calculated roofs `geos` (same order as `project.parts`): the
/// calculation leaves them out, so each is reported on the part nearest
/// to it, as `(part, warning)`. Nothing is reported for a project without
/// a calculated face (the calculation's error says enough). A building
/// that failed cannot be judged: its faces are not looked at and nothing
/// nearest to it is reported, while the other buildings' objects still
/// are (audit 2026-11-23 HUNT-1502).
///
/// Also the hand-drawn faces whose outline crosses itself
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
    out.append(&mut faces);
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
    let sound = |g: &RoofGeometry| g.error.is_none();
    if !geos.iter().any(|g| sound(g) && !g.faces.is_empty()) {
        return Vec::new();
    }
    let plans: Vec<(Vec<Point2>, [f64; 4])> = geos
        .iter()
        .filter(|g| sound(g))
        .flat_map(|g| &g.faces)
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
        .zip(geos)
        .filter(|(_, g)| !sound(g))
        .map(|(p, _)| p.edges.iter().map(|e| e.start).collect())
        .collect();
    let in_failing = |q: Point2| failing.iter().any(|o| o.len() >= 3 && inside(o, q));
    let mut out = Vec::new();
    let mut report = |kind, item, at: Point2| {
        if in_failing(at) {
            return;
        }
        if let Some(part) = nearest_part(project, geos, at).filter(|&p| sound(&geos[p])) {
            out.push((
                part,
                RoofWarning {
                    item: Some(item),
                    ..RoofWarning::new(kind, 0.0)
                },
            ));
        }
    };
    for (i, w) in project.windows.iter().enumerate() {
        if crate::planar::window_face(geos, w).is_none() {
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
/// the largest window of those faces (index into `project.windows`).
pub(crate) fn windows_over_faces(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    let mut out = Vec::new();
    for (part, geo) in geos.iter().enumerate() {
        if geo.calculated_by != crate::calc::Engine::Own || geo.error.is_some() {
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
        let Some(largest) = (geo.window_cuts.iter())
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
        // A cut does not say which window it is: the one of its size on that
        // face, or the first of its size.
        let same = |w: &crate::RoofWindow| w.width == largest.width && w.height == largest.height;
        let on_face = |w: &crate::RoofWindow| {
            crate::planar::window_face(geos, w) == Some((part, largest.face))
        };
        let item = (project.windows.iter())
            .position(|w| same(w) && on_face(w))
            .or_else(|| project.windows.iter().position(same));
        let missing = (left.iter())
            .filter(|a| **a < -OVERCUT_TOL)
            .map(|a| -a)
            .sum();
        out.push((
            part,
            RoofWarning {
                edges,
                item,
                ..RoofWarning::new(WarningKind::CutExceedsFace, missing)
            },
        ));
    }
    out
}

/// [`WarningKind::DormerAboveRoof`] where a dormer face (no wall of the
/// building) reaches above every face of the building's own roof.
pub(crate) fn dormer_above_roof(geo: &RoofGeometry) -> Option<RoofWarning> {
    if geo.error.is_some() {
        return None;
    }
    let top = |dormer: bool| {
        geo.faces
            .iter()
            .filter(|f| (f.edge == usize::MAX) == dormer)
            .flat_map(|f| f.polygon.iter())
            .map(|p| p[2])
            .filter(|z| z.is_finite())
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let above = top(true) - top(false);
    (above.is_finite() && above > DORMER_ABOVE_TOL)
        .then(|| RoofWarning::new(WarningKind::DormerAboveRoof, above))
}
