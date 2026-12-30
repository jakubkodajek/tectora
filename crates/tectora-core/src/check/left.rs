//! What an edit leaves behind (`INP-007`): dormers on a roof made flat, and
//! towers and hand-drawn items that no building is left for; and what a roof
//! entered by hand lacks (`PROD-011`, `PROD-012`). Asked with the
//! job as it is stored, so that an item at a building the calculation leaves
//! out is not told to stand alone.

use geo::{Distance, Euclidean};

use super::*;

fn coord(p: Point2) -> geo::Coord<f64> {
    geo::Coord { x: p.x, y: p.y }
}

/// How far off the eaves a shaft still stands at its building, m.
const AT: f64 = 1.0;
/// From this far off every building a tower stands free, as it may
/// (`MODEL-019`): what a wall edit leaves behind is nearer, m.
const FREE: f64 = 20.0;

/// The warnings of this module, each with the plan point it is at.
pub(super) fn left_behind(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(Point2, RoofWarning)> {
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
    out.extend(manual_only(project));
    out.extend(manual_line_material(project, geos));
    out
}

/// [`left_behind`], each on the building nearest to it.
pub(crate) fn left_behind_by_part(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    (left_behind(project, geos).into_iter())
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
/// A job without a building may be of hand-drawn faces alone and has a notice
/// of its own ([`manual_only`]).
fn manual_alone(project: &crate::Project) -> Option<(Point2, RoofWarning)> {
    if project.parts.is_empty() {
        return None;
    }
    // Each building by its walls, its overhang and its box.
    let walls: Vec<(Polygon<f64>, f64, [f64; 4])> = (project.parts.iter())
        .map(|p| (p.outline(), overhang(p)))
        .filter(|(o, _)| !o.is_empty() && o.iter().all(|c| c.x.is_finite() && c.y.is_finite()))
        .map(|(o, by)| (to_geo(&o), by, bbox(&o)))
        .collect();
    let alone = |points: &[Point2], face: bool| {
        if !points.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
            return false;
        }
        let own = bbox(points);
        crate::work::tick(points.len() * points.len());
        // As large as its corners lie apart, whichever way it is turned.
        let size = (points.iter())
            .flat_map(|a| points.iter().map(|b| a.distance(*b)))
            .fold(0.0, f64::max);
        let boxes = walls.iter().map(|(_, _, b)| boxes_away(b, &own));
        let far = boxes.fold(f64::INFINITY, f64::min);
        if face && far.is_finite() && far > FAR_FACE {
            return false;
        }
        let item = (!face).then(|| geo::Line::new(coord(points[0]), coord(points[1])));
        let plan = to_geo(points);
        walls.iter().all(|(w, by, b)| {
            // The box is never farther than the walls in it.
            if boxes_away(b, &own) - by > size {
                return true;
            }
            crate::work::tick(points.len() * w.exterior().0.len());
            let away = match &item {
                Some(l) => Euclidean.distance(l, w),
                None => Euclidean.distance(&plan, w),
            };
            away - by > size
        })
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

/// How far over or under the roof an end of a hand-drawn line may lie and
/// still lie on it, m: a step of the plan's grid, with the rounding of both to
/// millimetres.
const ON_ROOF: f64 = 0.05 + 1e-3;

/// A hand-drawn line an edit of the walls, a dormer or a tower took the roof away from
/// (`line_off_roof`, `GEO-012`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LineOffRoof {
    /// Its index in `project.manual_lines`.
    pub line: usize,
    /// How far over or under the roof its farther end lies now, m; with
    /// `beside_roof` its height over the ground.
    pub value: f64,
    /// The end lay on a tower's roof and lies beside every roof now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub beside_roof: bool,
}

/// The lines of `after` that count by their ends, stood in `before` as they
/// stand now, and have an end that lay on the roof of `before` and lies over
/// or under the one of `after`: their length is still that of the old roof.
/// The roofs of the towers count too. An end that is beside every roof now is
/// told only where it lay on a tower's; a line drawn off the roof from the
/// start is not. Nothing where no wall, dormer or tower changed. `was` and
/// `is` are the calculated roofs of the buildings of the two.
pub fn lines_off_roof(
    before: &crate::Project,
    was: &[RoofGeometry],
    after: &crate::Project,
    is: &[RoofGeometry],
) -> Vec<LineOffRoof> {
    use crate::edit::probe::{height_off_faces, height_off_roof, tower_roofs};
    if before.parts == after.parts
        && before.flat_roof == after.flat_roof
        && before.dormers == after.dormers
        && before.towers == after.towers
    {
        return Vec::new();
    }
    let (towers_were, towers_are) = (tower_roofs(before), tower_roofs(after));
    let all = was.iter().chain(is).chain(&towers_were).chain(&towers_are);
    let faces: usize = all.map(|g| g.faces.len()).sum();
    let mut out = Vec::new();
    for (line, l) in after.manual_lines.iter().enumerate() {
        let stood = |o: &crate::model::ManualLine| (o.a, o.b) == (l.a, l.b);
        if !l.counted() || l.length.is_some() || !before.manual_lines.iter().any(stood) {
            continue;
        }
        crate::work::tick(2 * faces + before.manual_lines.len());
        let on = |off: Option<f64>| off.is_some_and(|off| off <= ON_ROOF);
        let off = |q: [f64; 3]| -> Option<(bool, f64)> {
            let on_house = on(height_off_roof(was, q));
            if !on_house && !on(height_off_faces(&towers_were, q)) {
                return None;
            }
            let now = [height_off_roof(is, q), height_off_faces(&towers_are, q)];
            match now.into_iter().flatten().reduce(f64::min) {
                Some(off) => (off > ON_ROOF).then_some((false, off)),
                None => (!on_house).then_some((true, q[2])),
            }
        };
        let ends = [off(l.a), off(l.b)].into_iter().flatten();
        // An end over a roof says how far off it is.
        if let Some((beside_roof, value)) =
            ends.reduce(|a, b| if (!b.0, b.1) > (!a.0, a.1) { b } else { a })
        {
            out.push(LineOffRoof {
                line,
                value,
                beside_roof,
            });
        }
    }
    out
}
