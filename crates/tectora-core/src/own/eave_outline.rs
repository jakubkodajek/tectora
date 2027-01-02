//! The eave outline of a building for the flat roof (`crate::flat`), from the
//! kernel, which is called from here alone (`INP-004`).

use tectora_roof::V2;

use crate::check::clip;
use crate::geom::{Point2, signed_area};
use crate::model::{EdgeDef, Project, RoofPart, taken_outline};
use crate::planar::to_geo;

use super::rooms::parted;
use super::walls::kernel_walls;
use super::{MARKER_EPS, OwnError};

/// The eave outline of `part`, a straightened building ([`super::straighten`]),
/// as `MODEL-002` has it: the outline counter-clockwise, then the eaves round
/// each courtyard the overhangs close, clockwise. Of two rooms that meet at a
/// corner it is what the outlines of the two cover together. `None` where walls
/// cross or touch each other, which are no outline to the kernel; any other
/// walls without one are an error. Whether the pitched roof on them comes out
/// plays no part.
pub(crate) fn eave_outline(part: &RoofPart) -> Result<Option<Vec<Vec<Point2>>>, OwnError> {
    tectora_roof::work::metered(crate::work::charge, || {
        let mut alone = Project::new("");
        alone.parts.push(level(part));
        let Some(rooms) = parted(&alone) else {
            return of_one(&alone.parts[0]);
        };
        let plans: Result<Option<Vec<_>>, _> = (rooms.job.parts.iter())
            .map(|room| Ok(of_one(room)?.map(|loops| plan(&loops))))
            .collect();
        let Some(plans) = plans? else { return Ok(None) };
        let both = clip::union_all(plans);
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
        Ok(Some(loops.collect()))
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
fn of_one(part: &RoofPart) -> Result<Option<Vec<Vec<Point2>>>, OwnError> {
    let (walls, _) = kernel_walls(part)?;
    match tectora_roof::eaves(&walls) {
        Ok(loops) => {
            let points = |l: &Vec<V2>| l.iter().map(|q| Point2::new(q.x, q.y)).collect();
            Ok(Some(loops.iter().map(points).collect()))
        }
        Err(e) => {
            let sides: Vec<(V2, V2)> = walls.iter().map(|w| (w.a, w.b)).collect();
            match tectora_roof::meets_itself(&sides) {
                Some(_) => Ok(None),
                None => Err(OwnError::Roof(e)),
            }
        }
    }
}

/// What the outline `loops[0]` covers without its courtyards, the others.
fn plan(loops: &[Vec<Point2>]) -> geo::MultiPolygon<f64> {
    (loops.iter().map(|l| clip::one(to_geo(l))))
        .reduce(|roof, yard| clip::difference(&roof, &yard))
        .unwrap_or_else(|| geo::MultiPolygon::new(Vec::new()))
}
