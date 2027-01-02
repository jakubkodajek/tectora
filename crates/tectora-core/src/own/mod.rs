//! Tectora's own roof core (`tectora-roof`, ADR-0013) on a project: turns
//! a building's walls into the kernel's walls and profiles
//! (`docs/spec/model.md`) and its roof back into a [`RoofGeometry`] with
//! DACAD's line codes (MODEL-010).
//!
//! It is the one roof core Tectora has (`DEP-006`, ADR-0015). It refuses
//! by name everything the model does not cover (MODEL-015) instead of
//! guessing; the pipeline shows that as the building's error (`DEP-006`,
//! [`left_out`]).

mod continues;
mod dormer;
mod eave_outline;
mod far;
mod gap;
mod joined;
mod left_out;
mod lines;
mod near_level;
mod one_plane;
mod outlines;
mod part;
pub(crate) mod rooms;
mod straight;
mod walls;

use tectora_roof::{RoofError, V2};

use crate::check::{RoofWarning, WarningKind};
use crate::model::{Dormer, EdgeDef, Project};
use crate::result::RoofGeometry;

pub(crate) use eave_outline::eave_outline;
pub use gap::Gap;
use joined::generate_joined;
pub(crate) use left_out::{dormers_of, generate_or_say_why};
use lines::whole_and_drawn;
use one_plane::wings_in_the_house_plane;
pub(crate) use straight::straighten;
use walls::{PartRoof, generate_part, leans};

/// Why the own core gives no roof for a building.
#[derive(Debug, Clone, PartialEq)]
pub enum OwnError {
    /// The model does not cover this input yet (MODEL-015).
    NotCovered(Gap),
    /// The kernel refused the outline or stopped.
    Roof(RoofError),
}

impl std::fmt::Display for OwnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OwnError::NotCovered(what) => {
                write!(f, "not covered by the own core: {}", what.text())
            }
            OwnError::Roof(e) => write!(f, "own core: {e:?}"),
        }
    }
}

/// The dormers (indices into the project's) that stand beside their
/// building with no roof under them: the roof is calculated without them
/// and says so (MODEL-020).
#[derive(Debug)]
pub(super) struct OffRoof(pub(super) Vec<usize>);

/// A pitch this close to 90° is a gable, as [`EdgeDef::is_gable`] reads it
/// (MODEL-005).
const GABLE_EPS: f64 = 90.0 - crate::model::GABLE_PITCH_DEG;
/// How near the pieces of one line lie to it (MODEL-025).
pub(crate) use tectora_roof::PIECE_EPS;
use tectora_roof::dormer_ends::{ALONG_EPS, CROSS_EPS, MARKER_EPS, NOISE_EPS};
/// How wide two objects' common plan is before they claim one place
/// (`INP-005`), as two points this near are one as drawn (MODEL-002).
pub(crate) use tectora_roof::predicates::DRAWN_EPS;
/// What the last digits of a drawing add to a limit that is met exactly
/// (MODEL-013).
pub(crate) use tectora_roof::predicates::LEVEL_SLACK;
/// How near to a roof's edge a window stands on it, and two directions and two
/// points that are one (MODEL-013, MODEL-019), for what is decided outside the core
/// as the core decides it.
pub(crate) use tectora_roof::{
    WindowPlan,
    predicates::{PARALLEL_EPS, POINT_EPS},
};
/// A side of what is kept of a dormer's roof lies on a side of the plan it
/// is kept in; a wall's corner is the corner a dormer's wall names; a
/// corner of a footprint is put back on a corner this near (m, MODEL-013).
const BORDER_EPS: f64 = 1e-6;

/// What of `project` the own core does not cover, if anything
/// (MODEL-015).
pub fn covers(project: &Project) -> Result<(), OwnError> {
    let not = |what| Err(OwnError::NotCovered(what));
    if project.flat_roof {
        return not(Gap::FlatRoof);
    }
    if project.parts.is_empty() {
        return not(Gap::NoBuilding);
    }
    Ok(())
}

/// The roof of a project the own core covers ([`covers`]), as it is drawn:
/// the entry past the calculation pipeline, for tests and comparisons. It is
/// given a job nobody has straightened yet and does that first
/// ([`straighten`]).
pub fn generate_project(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    covers(project)?;
    let straight = straighten(project).job;
    // Asked before the merge, which may lower an eave under 0 itself
    // ([`sound_as_drawn`]); the pipeline has left such a building out.
    if (straight.parts.iter().flat_map(|p| &p.edges)).any(|e| e.eave_height < 0.0) {
        return Err(OwnError::NotCovered(Gap::NotValid));
    }
    let (mut meant, notices) = wings_in_the_house_plane(&straight);
    // A tower's shaft is cut out like a chimney, and a tower with a
    // problem of its own is no input for the roof (MODEL-019).
    if !meant.towers.is_empty() {
        let mut p = crate::calc::with_tower_shafts(&meant).into_owned();
        p.towers.clear();
        meant = std::borrow::Cow::Owned(p);
    }
    let mut geos = generate_without_towers(&meant)?;
    say(&mut geos, notices);
    Ok(geos)
}

/// The buildings of `project`, a straightened and cleaned job, whose walls
/// touch where the core has no roof for it (`MODEL-002`), each with the first
/// wall that does: a corner on another wall, or two corners on each other
/// that are not the one corner two rooms share.
pub(crate) fn touching(project: &Project) -> Vec<(usize, usize)> {
    let (meant, _) = wings_in_the_house_plane(project);
    (meant.parts.iter().enumerate())
        .filter(|(_, part)| rooms::room_eaves(part).is_none())
        .filter_map(|(k, part)| {
            let pts: Vec<V2> = (crate::model::taken_outline(part).iter())
                .map(|c| V2::new(c.x, c.y))
                .collect();
            let sides: Vec<(V2, V2)> = (0..pts.len())
                .map(|i| (pts[i], pts[(i + 1) % pts.len()]))
                .collect();
            let wall = tectora_roof::work::metered(crate::work::charge, || {
                tectora_roof::meets_itself(&sides)
            })?;
            Some((k, wall))
        })
        .collect()
}

/// Gives every building that has its roof the notices about its walls.
fn say(geos: &mut [RoofGeometry], notices: Vec<(usize, RoofWarning)>) {
    for (k, notice) in notices {
        if let Some(g) = geos.get_mut(k).filter(|g| g.error.is_none()) {
            g.warnings.push(notice);
        }
    }
}

/// The roof of a project without towers (their shafts, if any, among its
/// chimneys). Every step of the kernel is counted in the work bound of
/// the running calculation (`INP-004`, [`crate::work::charge`]): a job
/// over it stops there. A job far from the origin is calculated near it
/// (`MODEL-012`, [`far`]).
fn generate_without_towers(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    let run =
        |p: &Project| tectora_roof::work::metered(crate::work::charge, || generate_metered(p));
    let Some(to) = far::offset(project) else {
        return run(project);
    };
    let mut geos = run(&far::moved_near(project, to))?;
    far::put_back(&mut geos, to);
    Ok(geos)
}

/// Whether `project`, its wings in the house's plane, has no problem but an
/// eave [`wings_in_the_house_plane`] put under 0: it lowers one by less than
/// [`crate::check::MERGE_TOL`], and the building was drawn with it at 0 or
/// above (MODEL-027).
fn sound_as_drawn(project: &Project) -> bool {
    let lowered = |e: &EdgeDef| e.eave_height < 0.0 && e.eave_height > -crate::check::MERGE_TOL;
    if !project.parts.iter().any(|p| p.edges.iter().any(lowered)) {
        return project.roofs_sound();
    }
    let mut drawn = project.clone();
    let edges = drawn.parts.iter_mut().flat_map(|p| &mut p.edges);
    for e in edges.filter(|e| lowered(e)) {
        e.eave_height = 0.0;
    }
    drawn.roofs_sound()
}

/// [`generate_without_towers`] inside the work bound.
fn generate_metered(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    if !sound_as_drawn(project) {
        return Err(OwnError::NotCovered(Gap::NotValid));
    }
    if let Some(rooms) = rooms::parted(project) {
        let geos = generate_metered(&rooms.job).map_err(|e| rooms.why(e))?;
        return Ok(rooms.whole(project, geos));
    }
    let plain = project.dormers.is_empty()
        && project.chimneys.is_empty()
        && project.windows.is_empty()
        && project.roof_openings.is_empty();
    // A building whose planes are one as drawn goes on to the join with
    // the roof found here, not found again.
    let mut alone = None;
    if project.parts.len() == 1 && plain {
        match generate_part(&project.parts[0])? {
            PartRoof::Done(mut geo) => {
                whole_and_drawn(&mut geo);
                return Ok(vec![geo]);
            }
            PartRoof::ToJoin(found) => alone = Some(found),
        }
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
        return Err(OwnError::NotCovered(Gap::GableLeansBeside));
    }
    // The join follows it where every other building, dormer, chimney
    // and opening stands clear of the leaning face (MODEL-023); a roof
    // window is not placed there yet.
    if (project.parts.iter().any(|p| leans(&p.edges)) && !project.windows.is_empty())
        || project.dormers.iter().any(|d| leans(&d.edges))
    {
        return Err(OwnError::NotCovered(Gap::LeansWithWindows));
    }
    match generate_joined(project, alone)? {
        Ok(geos) => Ok(geos),
        Err(OffRoof(off)) => without_dormers_off_roof(project, &off),
    }
}

/// The roof of `project` without its dormers `off`, which stand beside
/// their building with no roof under them (MODEL-020): the building nearest to the start of each
/// one's first wall says so with `DormerOffRoof`, and every finding keeps
/// the job's dormer numbers.
fn without_dormers_off_roof(
    project: &Project,
    off: &[usize],
) -> Result<Vec<RoofGeometry>, OwnError> {
    let kept_ids: Vec<usize> = (0..project.dormers.len())
        .filter(|i| !off.contains(i))
        .collect();
    let mut kept = project.clone();
    kept.dormers = kept_ids
        .iter()
        .map(|&i| project.dormers[i].clone())
        .collect();
    let mut geos = generate_metered(&kept)?;
    for g in &mut geos {
        for w in &mut g.warnings {
            w.dormer = w.dormer.map(|d| kept_ids.get(d).copied().unwrap_or(d));
        }
    }
    for &d in off {
        let Some(dormer) = project.dormers.get(d) else {
            continue;
        };
        let near = nearest_building(project, dormer, 0..project.parts.len());
        if let Some(g) = near.and_then(|k| geos.get_mut(k)) {
            g.warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerOffRoof, 0.0)
            });
        }
    }
    Ok(geos)
}

/// The one of the buildings `among` nearest to the start of the first wall
/// of the dormer `d`.
fn nearest_building(
    project: &Project,
    d: &Dormer,
    among: impl IntoIterator<Item = usize>,
) -> Option<usize> {
    let at = d.edges.first().map_or(d.end, |e| e.start);
    among.into_iter().min_by(|&a, &b| {
        crate::planar::outline_distance(&project.parts[a], at)
            .total_cmp(&crate::planar::outline_distance(&project.parts[b], at))
    })
}

#[cfg(test)]
mod tests;
