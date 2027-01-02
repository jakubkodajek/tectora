//! The eave outline of a building for the flat roof (`crate::flat`), from the
//! kernel, which is called from here alone (`INP-004`).

use crate::check::clip;
use crate::geom::{Point2, signed_area};
use crate::model::{EdgeDef, Project, RoofPart, taken_outline};
use crate::planar::to_geo;

use super::MARKER_EPS;
use super::rooms::parted;
use super::walls::kernel_walls;

/// The eave outline of `part`, a straightened building ([`super::straighten`]),
/// as `MODEL-002` has it: the outline counter-clockwise, then the eaves round
/// each courtyard the overhangs close, clockwise. Of two rooms that meet at a
/// corner it is what the outlines of the two cover together. `None` where the
/// walls are no outline to the kernel: some cross or touch each other.
pub(crate) fn eave_outline(part: &RoofPart) -> Option<Vec<Vec<Point2>>> {
    tectora_roof::work::metered(crate::work::charge, || {
        let mut alone = Project::new("");
        alone.parts.push(level(part));
        let Some(rooms) = parted(&alone) else {
            return of_one(&alone.parts[0]);
        };
        let plans: Option<Vec<_>> = (rooms.job.parts.iter())
            .map(|room| Some(plan(&of_one(room)?)))
            .collect();
        let both = clip::union_all(plans?);
        let rings = both.iter().map(|p| (p.exterior(), true));
        let holes = both.iter().flat_map(|p| p.interiors()).map(|r| (r, false));
        let loops = rings.chain(holes).map(|(ring, outer)| {
            let mut ring: Vec<Point2> = ring.0.iter().map(|c| Point2::new(c.x, c.y)).collect();
            ring.pop();
            if (signed_area(&ring) > 0.0) != outer {
                ring.reverse();
            }
            ring
        });
        Some(loops.collect())
    })
}

/// `part` with one eave and one pitch all round, so that no wall of it stands
/// back and its eave outline is that of the overhangs alone; the walls without
/// length mark a direction a flat roof does not have.
fn level(part: &RoofPart) -> RoofPart {
    let at = taken_outline(part);
    let ends = at.iter().skip(1).chain(at.first());
    let edges = (part.edges.iter().zip(&at).zip(ends))
        .filter(|((_, a), b)| a.distance(**b) > MARKER_EPS)
        .map(|((e, a), _)| EdgeDef {
            start: *a,
            pitch_deg: 45.0,
            eave_height: 0.0,
            half_hip: None,
            breaks: Vec::new(),
            priority: 0,
            direction_rad: None,
            ..e.clone()
        })
        .collect();
    RoofPart {
        edges,
        ..part.clone()
    }
}

/// The eave outline of the building `part` of one room, as [`eave_outline`].
fn of_one(part: &RoofPart) -> Option<Vec<Vec<Point2>>> {
    let (walls, _) = kernel_walls(part).ok()?;
    let roof = tectora_roof::roof(&walls).ok()?;
    let loops = std::iter::once(roof.outline).chain(roof.courtyards);
    let points = |l: Vec<tectora_roof::V2>| l.iter().map(|q| Point2::new(q.x, q.y)).collect();
    Some(loops.map(points).collect())
}

/// What the outline `loops[0]` covers without its courtyards, the others.
fn plan(loops: &[Vec<Point2>]) -> geo::MultiPolygon<f64> {
    (loops.iter().map(|l| clip::one(to_geo(l))))
        .reduce(|roof, yard| clip::difference(&roof, &yard))
        .unwrap_or_else(|| geo::MultiPolygon::new(Vec::new()))
}
