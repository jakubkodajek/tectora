//! What an edit leaves behind (`INP-007`): dormers on a roof made flat, and
//! towers and hand-drawn items that no building is left for. Asked with the
//! job as it is stored, so that an item at a building the calculation leaves
//! out is not told to stand alone.

use geo::{Distance, Euclidean};

use super::*;

/// How far off the eaves a shaft still stands at its building, m.
const AT: f64 = 1.0;
/// From this far off every building a tower stands free, as it may
/// (`MODEL-019`): what a wall edit leaves behind is nearer, m.
const FREE: f64 = 20.0;

/// The warnings of this module, each with the plan point it is at.
pub(super) fn left_behind(project: &crate::Project) -> Vec<(Point2, RoofWarning)> {
    let mut out = Vec::new();
    if project.flat_roof {
        out.extend(project.dormers.iter().enumerate().map(|(i, d)| {
            let w = RoofWarning {
                dormer: Some(i),
                ..RoofWarning::new(WarningKind::FlatRoofDormer, 0.0)
            };
            (d.edges.first().map_or(d.end, |e| e.start), w)
        }));
    }
    out.extend(towers_alone(project));
    out.extend(manual_alone(project));
    out
}

/// [`left_behind`], each on the building nearest to it.
pub(crate) fn left_behind_by_part(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    (left_behind(project).into_iter())
        .filter_map(|(at, w)| Some((nearest_part(project, geos, at)?, w)))
        .collect()
}

/// The widest overhang of the walls of `part`, m.
fn overhang(part: &RoofPart) -> f64 {
    let all = part.edges.iter().map(|e| e.overhang);
    all.filter(|v| v.is_finite()).fold(0.0, f64::max)
}

/// The towers whose shaft stands off the eaves of every building by more
/// than their own overhang and yet are too near to stand free. None in a job
/// without a building.
fn towers_alone(project: &crate::Project) -> Vec<(Point2, RoofWarning)> {
    if project.towers.is_empty() {
        return Vec::new();
    }
    let walls: Vec<(Polygon<f64>, f64)> = (project.parts.iter())
        .map(|p| (p.outline(), overhang(p)))
        .filter(|(o, _)| o.len() >= 3 && o.iter().all(|c| c.x.is_finite() && c.y.is_finite()))
        .map(|(o, by)| (to_geo(&o), by))
        .collect();
    let corners: usize = walls.iter().map(|(w, _)| w.exterior().0.len()).sum();
    let mut out = Vec::new();
    for (k, t) in project.towers.iter().enumerate() {
        if !t.problems().is_empty() {
            continue;
        }
        let shaft = t.footprint();
        if shaft.len() < 3 {
            continue;
        }
        crate::work::tick(corners * shaft.len());
        let shaft = to_geo(&shaft);
        let (mut near, mut at) = (f64::INFINITY, false);
        for (w, by) in &walls {
            let away = Euclidean.distance(&shaft, w);
            near = near.min(away);
            at |= away <= by + t.overhang + AT;
        }
        if !at && near <= FREE {
            let w = RoofWarning {
                towers: vec![k],
                ..RoofWarning::new(WarningKind::TowerWithoutBuilding, near)
            };
            out.push((t.center, w));
        }
    }
    out
}

/// The one warning about the hand-drawn items that count and lie farther from
/// the eaves of every building than they are large. A face over [`FAR_FACE`]
/// away has its notice already.
/// A job without a building may be of hand-drawn faces alone and says nothing
/// (`calc_cli.rs::the_summary_carries_the_job_level_warnings_of_a_job_of_faces_only`).
fn manual_alone(project: &crate::Project) -> Option<(Point2, RoofWarning)> {
    if project.parts.is_empty() {
        return None;
    }
    let eaves: Vec<[f64; 4]> = (project.parts.iter())
        .map(|p| {
            let (b, by) = (bbox(&p.outline()), overhang(p));
            [b[0] - by, b[1] - by, b[2] + by, b[3] + by]
        })
        .collect();
    let alone = |points: &[Point2], face: bool| {
        if !points.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
            return false;
        }
        let own = bbox(points);
        let size = (own[2] - own[0]).hypot(own[3] - own[1]);
        crate::work::tick(eaves.len());
        let away = eaves
            .iter()
            .map(|b| boxes_away(b, &own))
            .fold(f64::INFINITY, f64::min);
        away > size && !(face && away.is_finite() && away > FAR_FACE)
    };
    let (mut at, mut first, mut count) = (None, (None, None), 0usize);
    for (i, f) in project.manual_faces.iter().enumerate() {
        if f.area() > 0.0 && alone(&f.points, true) {
            count += 1;
            first.0 = first.0.or(Some(i));
            at = at.or(f.points.first().copied());
        }
    }
    for (i, l) in project.manual_lines.iter().enumerate() {
        let ends = [Point2::new(l.a[0], l.a[1]), Point2::new(l.b[0], l.b[1])];
        if l.counted() && l.length() > 0.0 && alone(&ends, false) {
            count += 1;
            first.1 = first.1.or(Some(i));
            at = at.or(Some(ends[0]));
        }
    }
    let w = RoofWarning {
        face: first.0,
        line: first.1,
        ..RoofWarning::new(WarningKind::ManualWithoutBuilding, count as f64)
    };
    Some((at?, w))
}
