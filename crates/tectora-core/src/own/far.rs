//! A job far from the origin of its drawing is calculated near one
//! (`MODEL-012`): a coordinate of 50 km has five digits fewer behind the
//! point, and the areas, sums of products of two coordinates, ten.

use crate::check::FAR_ORIGIN;
use crate::geom::Point2;
use crate::model::Project;
use crate::result::RoofGeometry;

/// The corners of the buildings of `project`: the least x and y and the
/// greatest.
fn span(project: &Project) -> Option<[Point2; 2]> {
    let mut corners = (project.parts.iter()).flat_map(|p| p.edges.iter().map(|e| e.start));
    let first = corners.next()?;
    let [a, b] = corners.fold([first; 2], |[a, b], c| {
        [
            Point2::new(a.x.min(c.x), a.y.min(c.y)),
            Point2::new(b.x.max(c.x), b.y.max(c.y)),
        ]
    });
    [a.x, a.y, b.x, b.y]
        .iter()
        .all(|v| v.is_finite())
        .then_some([a, b])
}

/// Whether the buildings of `project` stand so far from each other that no
/// place is near all of them.
pub(super) fn spread(project: &Project) -> bool {
    span(project).is_some_and(|[a, b]| (b.x - a.x).max(b.y - a.y) >= 2.0 * FAR_ORIGIN)
}

/// Where the origin is put for `project`: the middle of its buildings to
/// whole metres. None where none of them reaches out to [`FAR_ORIGIN`]: its
/// figures keep every digit they had.
pub(super) fn offset(project: &Project) -> Option<Point2> {
    let [a, b] = span(project)?;
    let far = |lo: f64, hi: f64| lo.abs().max(hi.abs()) >= FAR_ORIGIN;
    (far(a.x, b.x) || far(a.y, b.y))
        .then(|| Point2::new(((a.x + b.x) / 2.0).round(), ((a.y + b.y) / 2.0).round()))
}

/// `project`, which has no towers, with the origin put at `to`.
pub(super) fn moved_near(project: &Project, to: Point2) -> Project {
    let mut p = project.clone();
    let near = |c: &mut Point2| *c = Point2::new(c.x - to.x, c.y - to.y);
    for e in p.parts.iter_mut().flat_map(|p| &mut p.edges) {
        near(&mut e.start);
    }
    for d in &mut p.dormers {
        d.edges.iter_mut().for_each(|e| near(&mut e.start));
        near(&mut d.end);
        d.host_wall.iter_mut().flatten().for_each(near);
    }
    for c in p.chimneys.iter_mut().chain(&mut p.roof_openings) {
        c.corners.iter_mut().for_each(near);
    }
    for w in &mut p.windows {
        w.x -= to.x;
        w.y -= to.y;
    }
    p
}

/// Puts the roofs of a job [`moved_near`] back where it stands.
pub(super) fn put_back(geos: &mut [RoofGeometry], to: Point2) {
    let back = |v: &mut [f64; 3]| {
        v[0] += to.x;
        v[1] += to.y;
    };
    for g in geos {
        let faces = g.faces.iter_mut().map(|f| &mut f.polygon);
        let clad = g.clad_faces.iter_mut().flat_map(|c| &mut c.pieces);
        (faces.chain(&mut g.gables).chain(clad))
            .flatten()
            .for_each(back);
        for l in &mut g.lines {
            back(&mut l.a);
            back(&mut l.b);
        }
        for (a, b) in g.minus_at.iter_mut().flatten() {
            back(a);
            back(b);
        }
        for c in g.footprints.iter_mut().flatten() {
            *c = Point2::new(c.x + to.x, c.y + to.y);
        }
    }
}
